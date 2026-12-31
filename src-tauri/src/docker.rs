//! What Docker holds that no container uses, and its removal through Docker's own API. Files under
//! OrbStack's mount are only ever read, to say what an unnamed volume is (decisions 015, 019).

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Docker 25 (January 2024) and later answer this version.
const API: &str = "/v1.44";
/// Measuring every volume takes Docker seconds, and removing a large one longer.
/// Docker answers this for a volume that a container holds, running or not.
const CONFLICT: u16 = 409;
const TIMEOUT: Duration = Duration::from_secs(120);
const UNIX_SCHEME: &str = "unix://";
/// Sockets under the home folder, OrbStack's before Docker Desktop's.
const HOME_SOCKETS: [&str; 2] = [".orbstack/run/docker.sock", ".docker/run/docker.sock"];
const SYSTEM_SOCKET: &str = "/var/run/docker.sock";
const ORBSTACK_VOLUMES: &str = "OrbStack/docker/volumes";
/// Docker sets it on a volume it named itself.
const ANONYMOUS_LABEL: &str = "com.docker.volume.anonymous";
const UNTAGGED: &str = "<none>:<none>";
const SHORT_ID: usize = 12;
const MYSQL_OWN: [&str; 3] = ["mysql", "performance_schema", "sys"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DockerKind {
    BuildCache,
    Image,
    Volume,
    Container,
}

/// One thing Docker can remove. The window sends it back whole, so removal can tell when a name
/// has come to mean something else since it was listed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerItem {
    pub kind: DockerKind,
    /// An image's or container's id, a volume's name; empty for the build cache.
    pub id: String,
    pub title: String,
    /// An image's tags; removing the last one removes the image.
    pub tags: Vec<String>,
    /// As Docker writes it: seconds for an image, a date for a volume, a status for a container.
    pub created: String,
    /// What removing it alone frees.
    pub size: u64,
    /// A volume Docker named itself.
    pub unnamed: bool,
    /// The database whose files a volume holds, when they could be read.
    pub database: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum DockerUsage {
    /// No socket: Docker is not installed, so there is nothing to say about it.
    Absent,
    Stopped,
    Ready {
        items: Vec<DockerItem>,
    },
}

#[derive(Debug, Serialize)]
pub struct DockerFailed {
    pub item: DockerItem,
    pub error: String,
}

#[derive(Debug, Serialize)]
pub struct DockerReport {
    pub deleted: Vec<DockerItem>,
    pub failed: Vec<DockerFailed>,
    pub freed: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Usage {
    images: Option<Vec<Image>>,
    containers: Option<Vec<Container>>,
    volumes: Option<Vec<VolumeEntry>>,
    build_cache: Option<Vec<CacheEntry>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Image {
    id: String,
    repo_tags: Option<Vec<String>>,
    created: i64,
    size: i64,
    shared_size: i64,
    containers: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Container {
    id: String,
    names: Vec<String>,
    state: String,
    status: String,
    #[serde(default)]
    size_rw: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct VolumeEntry {
    name: String,
    #[serde(default)]
    created_at: String,
    labels: Option<std::collections::HashMap<String, String>>,
    usage_data: Option<VolumeUse>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct VolumeUse {
    ref_count: i64,
    size: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct CacheEntry {
    in_use: bool,
    shared: bool,
    size: i64,
}

pub fn usage(home: &Path) -> Result<DockerUsage> {
    let Some(socket) = find_socket(home, std::env::var("DOCKER_HOST").ok().as_deref()) else {
        return Ok(DockerUsage::Absent);
    };
    // A socket file outlives the program that made it.
    if UnixStream::connect(&socket).is_err() {
        return Ok(DockerUsage::Stopped);
    }
    let body = call(&socket, "GET", "/system/df")?;
    let usage: Usage = serde_json::from_slice(&body)
        .map_err(|e| Error::Msg(format!("Docker's usage could not be read: {e}")))?;
    Ok(DockerUsage::Ready {
        items: unused(usage, &home.join(ORBSTACK_VOLUMES)),
    })
}

/// A remote `DOCKER_HOST` means the user's Docker is not on this Mac, so no local socket is tried.
fn find_socket(home: &Path, docker_host: Option<&str>) -> Option<PathBuf> {
    if let Some(host) = docker_host.filter(|h| !h.is_empty()) {
        return host.strip_prefix(UNIX_SCHEME).map(PathBuf::from);
    }
    HOME_SOCKETS
        .iter()
        .map(|path| home.join(path))
        .chain([PathBuf::from(SYSTEM_SOCKET)])
        .find(|path| path.exists())
}

fn bytes(size: i64) -> u64 {
    // Docker writes -1 for a size it has not worked out.
    size.max(0).unsigned_abs()
}

fn unused(usage: Usage, volumes: &Path) -> Vec<DockerItem> {
    let mut items = Vec::new();
    let cache = usage
        .build_cache
        .unwrap_or_default()
        .iter()
        .filter(|c| !c.in_use && !c.shared)
        .map(|c| bytes(c.size))
        .sum();
    items.push(DockerItem {
        kind: DockerKind::BuildCache,
        id: String::new(),
        title: "Build cache".to_owned(),
        tags: Vec::new(),
        created: String::new(),
        size: cache,
        unnamed: false,
        database: None,
    });
    for image in usage.images.unwrap_or_default() {
        if image.containers != 0 {
            continue;
        }
        let tags: Vec<String> = image
            .repo_tags
            .unwrap_or_default()
            .into_iter()
            .filter(|t| t != UNTAGGED)
            .collect();
        items.push(DockerItem {
            kind: DockerKind::Image,
            title: tags.first().cloned().unwrap_or_else(|| short(&image.id)),
            id: image.id,
            tags,
            created: image.created.to_string(),
            size: bytes(image.size - image.shared_size.max(0)),
            unnamed: false,
            database: None,
        });
    }
    for volume in usage.volumes.unwrap_or_default() {
        let Some(used) = volume.usage_data.filter(|u| u.ref_count == 0) else {
            continue;
        };
        let unnamed = volume
            .labels
            .is_some_and(|l| l.contains_key(ANONYMOUS_LABEL));
        items.push(DockerItem {
            kind: DockerKind::Volume,
            title: if unnamed {
                short(&volume.name)
            } else {
                volume.name.clone()
            },
            database: database_in(&volumes.join(&volume.name)),
            id: volume.name,
            tags: Vec::new(),
            created: volume.created_at,
            size: bytes(used.size),
            unnamed,
        });
    }
    for container in usage.containers.unwrap_or_default() {
        if !matches!(container.state.as_str(), "exited" | "created" | "dead") {
            continue;
        }
        items.push(DockerItem {
            kind: DockerKind::Container,
            title: container.names.first().map_or_else(
                || short(&container.id),
                |n| n.trim_start_matches('/').to_owned(),
            ),
            id: container.id,
            tags: Vec::new(),
            created: container.status,
            size: bytes(container.size_rw),
            unnamed: false,
            database: None,
        });
    }
    items.retain(|i| i.size > 0);
    items.sort_by_key(|i| std::cmp::Reverse(i.size));
    items
}

fn short(id: &str) -> String {
    id.trim_start_matches("sha256:")
        .chars()
        .take(SHORT_ID)
        .collect()
}

/// Names the database a volume holds by the files each one always writes at its top level.
fn database_in(volume: &Path) -> Option<String> {
    let entries: Vec<(String, bool)> = std::fs::read_dir(volume)
        .ok()?
        .flatten()
        .map(|e| {
            let dir = e.file_type().is_ok_and(|t| t.is_dir());
            (e.file_name().to_string_lossy().into_owned(), dir)
        })
        .collect();
    let has = |name: &str| entries.iter().any(|(n, _)| n == name);
    if has("ibdata1") {
        let mut own: Vec<&str> = entries
            .iter()
            .filter(|(n, dir)| *dir && !n.starts_with('#') && !MYSQL_OWN.contains(&n.as_str()))
            .map(|(n, _)| n.as_str())
            .collect();
        own.sort_unstable();
        return Some(if own.is_empty() {
            "MySQL".to_owned()
        } else {
            format!("MySQL: {}", own.join(", "))
        });
    }
    if has("PG_VERSION") {
        return Some("Postgres".to_owned());
    }
    if has("WiredTiger") {
        return Some("MongoDB".to_owned());
    }
    if has("dump.rdb") || has("appendonlydir") {
        return Some("Redis".to_owned());
    }
    None
}

/// How many items have been dealt with, deleted or refused; the one after them is being deleted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DockerStep {
    pub done: usize,
    pub total: usize,
}

/// Removes each item on its own and never by force: Docker itself refuses one that came into use
/// since it was listed, and that refusal is the item's error. Calls `tell` before each item, since
/// one large volume can take most of the time, and once at the end.
pub fn remove(
    home: &Path,
    items: Vec<DockerItem>,
    tell: impl Fn(DockerStep),
) -> Result<DockerReport> {
    let socket = find_socket(home, std::env::var("DOCKER_HOST").ok().as_deref())
        .ok_or_else(|| Error::Msg("Docker was not found on this Mac".to_owned()))?;
    Ok(remove_through(&socket, items, tell))
}

fn remove_through(
    socket: &Path,
    items: Vec<DockerItem>,
    tell: impl Fn(DockerStep),
) -> DockerReport {
    let total = items.len();
    let mut report = DockerReport {
        deleted: Vec::new(),
        failed: Vec::new(),
        freed: 0,
    };
    for (done, item) in items.into_iter().enumerate() {
        tell(DockerStep { done, total });
        match remove_one(socket, &item) {
            Ok(freed) => {
                report.freed += freed;
                report.deleted.push(item);
            }
            Err(e) => report.failed.push(DockerFailed {
                error: e.to_string(),
                item,
            }),
        }
    }
    tell(DockerStep { done: total, total });
    report
}

fn remove_one(socket: &Path, item: &DockerItem) -> Result<u64> {
    let id = escape(&item.id);
    if item.id.is_empty() && item.kind != DockerKind::BuildCache {
        return Err(Error::Msg(format!("{} has no id", item.title)));
    }
    match item.kind {
        DockerKind::BuildCache => {
            #[derive(Deserialize)]
            #[serde(rename_all = "PascalCase")]
            struct Pruned {
                space_reclaimed: u64,
            }
            let body = call(socket, "POST", "/build/prune?all=true")?;
            return serde_json::from_slice::<Pruned>(&body)
                .map(|p| p.space_reclaimed)
                .map_err(|e| Error::Msg(format!("Docker's answer could not be read: {e}")));
        }
        DockerKind::Image if item.tags.is_empty() => {
            call(socket, "DELETE", &format!("/images/{id}"))?;
        }
        DockerKind::Image => {
            #[derive(Deserialize)]
            #[serde(rename_all = "PascalCase")]
            struct Tagged {
                id: String,
            }
            // Every tag is checked before the first goes: a rebuild since the listing moves a tag
            // to a new image.
            for tag in &item.tags {
                let body = call(socket, "GET", &format!("/images/{}/json", escape(tag)))?;
                let now: Tagged = serde_json::from_slice(&body)
                    .map_err(|e| Error::Msg(format!("{tag} could not be read: {e}")))?;
                if now.id != item.id {
                    return Err(Error::Msg(format!("{tag} was built again since the list")));
                }
            }
            for tag in &item.tags {
                call(socket, "DELETE", &format!("/images/{}", escape(tag)))?;
            }
        }
        DockerKind::Volume => {
            #[derive(Deserialize)]
            #[serde(rename_all = "PascalCase")]
            struct Created {
                #[serde(default)]
                created_at: String,
            }
            let body = call(socket, "GET", &format!("/volumes/{id}"))?;
            let now: Created = serde_json::from_slice(&body)
                .map_err(|e| Error::Msg(format!("{} could not be read: {e}", item.title)))?;
            if now.created_at != item.created {
                return Err(Error::Msg(format!(
                    "{} was made again since the list",
                    item.title
                )));
            }
            let (status, body) = request(socket, "DELETE", &format!("/volumes/{id}"))?;
            if status == CONFLICT {
                return Err(Error::Msg(
                    "A container is using this volume. Delete the container first.".to_owned(),
                ));
            }
            accepted(status, body)?;
        }
        DockerKind::Container => {
            call(socket, "DELETE", &format!("/containers/{id}"))?;
        }
    }
    Ok(item.size)
}

/// Keeps `/` and `:`, which image names are made of and Docker's routes expect as they are.
fn escape(name: &str) -> String {
    name.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'/' | b':' | b'@' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn call(socket: &Path, method: &str, path: &str) -> Result<Vec<u8>> {
    let (status, body) = request(socket, method, path)?;
    accepted(status, body)
}

/// An error status becomes an error with Docker's own message.
fn accepted(status: u16, body: Vec<u8>) -> Result<Vec<u8>> {
    if (200..300).contains(&status) {
        return Ok(body);
    }
    #[derive(Deserialize)]
    struct Refusal {
        message: String,
    }
    Err(Error::Msg(
        serde_json::from_slice::<Refusal>(&body)
            .map_or_else(|_| format!("Docker answered {status}"), |r| r.message),
    ))
}

fn request(socket: &Path, method: &str, path: &str) -> Result<(u16, Vec<u8>)> {
    let said = |e: std::io::Error| Error::Msg(format!("Docker did not answer: {e}"));
    let mut stream = UnixStream::connect(socket).map_err(said)?;
    stream.set_read_timeout(Some(TIMEOUT)).map_err(said)?;
    stream.set_write_timeout(Some(TIMEOUT)).map_err(said)?;
    write!(
        stream,
        "{method} {API}{path} HTTP/1.1\r\nHost: docker\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
    )
    .map_err(said)?;
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).map_err(said)?;
    parse(&answer).ok_or_else(|| Error::Msg("Docker's answer could not be read".to_owned()))
}

fn parse(answer: &[u8]) -> Option<(u16, Vec<u8>)> {
    const BLANK: &[u8] = b"\r\n\r\n";
    let end = answer.windows(BLANK.len()).position(|w| w == BLANK)?;
    let head = std::str::from_utf8(&answer[..end]).ok()?;
    let body = &answer[end + BLANK.len()..];
    let mut lines = head.split("\r\n");
    let status = lines.next()?.split(' ').nth(1)?.parse().ok()?;
    let header = |name: &str| {
        lines.clone().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case(name).then(|| value.trim())
        })
    };
    if header("Transfer-Encoding").is_some_and(|v| v.eq_ignore_ascii_case("chunked")) {
        return Some((status, unchunk(body)?));
    }
    // A connection cut short must not pass for a whole answer.
    let whole = header("Content-Length").is_none_or(|v| v.parse() == Ok(body.len()));
    whole.then(|| (status, body.to_vec()))
}

fn unchunk(mut body: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let line = body.windows(2).position(|w| w == b"\r\n")?;
        let size = std::str::from_utf8(&body[..line]).ok()?;
        let size = usize::from_str_radix(size.split(';').next()?.trim(), 16).ok()?;
        body = &body[line + 2..];
        if size == 0 {
            return Some(out);
        }
        out.extend_from_slice(body.get(..size)?);
        body = body.get(size..)?.strip_prefix(b"\r\n")?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;
    use std::sync::mpsc;

    /// Answers each request with `reply(request line)` and hands the request lines to the test.
    fn fake(
        dir: &Path,
        reply: impl Fn(&str) -> (u16, String) + Send + 'static,
    ) -> (PathBuf, mpsc::Receiver<String>) {
        let socket = dir.join("docker.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        let (seen, requests) = mpsc::channel();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut request = Vec::new();
                let mut buffer = [0; 1024];
                while !request.ends_with(b"\r\n\r\n") {
                    let n = stream.read(&mut buffer).unwrap();
                    if n == 0 {
                        break;
                    }
                    request.extend_from_slice(&buffer[..n]);
                }
                let line = String::from_utf8_lossy(&request)
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .trim_end_matches(" HTTP/1.1")
                    .replace(API, "");
                let (status, body) = reply(&line);
                let _ = seen.send(line);
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        (socket, requests)
    }

    fn item(kind: DockerKind, id: &str) -> DockerItem {
        DockerItem {
            kind,
            id: id.to_owned(),
            title: id.to_owned(),
            tags: Vec::new(),
            created: "then".to_owned(),
            size: 10,
            unnamed: false,
            database: None,
        }
    }

    #[test]
    fn given_no_socket_when_reading_docker_then_no_group() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(find_socket(tmp.path(), Some("tcp://10.0.0.1:2375")), None);
        assert_eq!(
            find_socket(tmp.path(), Some("unix:///tmp/d.sock")),
            Some(PathBuf::from("/tmp/d.sock"))
        );
    }

    #[test]
    fn given_usage_when_listing_then_only_what_nothing_uses_is_kept_at_its_own_size() {
        let usage: Usage = serde_json::from_str(
            r#"{"Images":[
                {"Id":"sha256:aaaaaaaaaaaaaaaa","RepoTags":["app:1"],"Created":1,"Size":100,"SharedSize":30,"Containers":0},
                {"Id":"sha256:b","RepoTags":["used:1"],"Created":1,"Size":100,"SharedSize":0,"Containers":1}],
              "Containers":[
                {"Id":"c1","Names":["/old"],"State":"exited","Status":"Exited (0) 2 days ago","SizeRw":5},
                {"Id":"c2","Names":["/up"],"State":"running","Status":"Up","SizeRw":5}],
              "Volumes":[
                {"Name":"data","CreatedAt":"d","Labels":null,"UsageData":{"RefCount":0,"Size":40}},
                {"Name":"0123456789abcdef","CreatedAt":"d","Labels":{"com.docker.volume.anonymous":""},"UsageData":{"RefCount":0,"Size":20}},
                {"Name":"busy","CreatedAt":"d","Labels":null,"UsageData":{"RefCount":1,"Size":40}},
                {"Name":"unknown","CreatedAt":"d","Labels":null,"UsageData":null}],
              "BuildCache":[
                {"InUse":false,"Shared":false,"Size":7},
                {"InUse":true,"Shared":false,"Size":7},
                {"InUse":false,"Shared":true,"Size":7}]}"#,
        )
        .unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let items = unused(usage, tmp.path());
        let shown: Vec<_> = items.iter().map(|i| (i.title.as_str(), i.size)).collect();
        assert_eq!(
            shown,
            [
                ("app:1", 70),
                ("data", 40),
                ("0123456789ab", 20),
                ("Build cache", 7),
                ("old", 5)
            ]
        );
        assert!(items[2].unnamed && !items[1].unnamed);
    }

    #[test]
    fn given_database_files_when_naming_a_volume_then_the_database_is_named() {
        let tmp = tempfile::tempdir().unwrap();
        for dir in ["my/mysql", "my/shop", "my/#innodb_temp", "pg", "code/src"] {
            std::fs::create_dir_all(tmp.path().join(dir)).unwrap();
        }
        std::fs::write(tmp.path().join("my/ibdata1"), b"").unwrap();
        std::fs::write(tmp.path().join("pg/PG_VERSION"), b"16").unwrap();
        let named = |dir: &str| database_in(&tmp.path().join(dir));
        assert_eq!(named("my").as_deref(), Some("MySQL: shop"));
        assert_eq!(named("pg").as_deref(), Some("Postgres"));
        assert_eq!(named("code"), None);
        assert_eq!(named("missing"), None);
    }

    #[test]
    fn given_volume_attached_since_listing_when_removing_then_refused_and_the_next_still_goes() {
        let tmp = tempfile::tempdir().unwrap();
        let (socket, _requests) = fake(tmp.path(), |line| match line {
            "DELETE /volumes/busy" => (409, r#"{"message":"volume is in use"}"#.to_owned()),
            line if line.starts_with("GET /volumes") => (200, r#"{"CreatedAt":"then"}"#.to_owned()),
            _ => (204, String::new()),
        });
        let report = remove_through(
            &socket,
            vec![
                item(DockerKind::Volume, "busy"),
                item(DockerKind::Volume, "free"),
            ],
            |_| {},
        );
        assert_eq!(
            report.failed[0].error,
            "A container is using this volume. Delete the container first."
        );
        assert_eq!(report.deleted[0].id, "free");
        assert_eq!(report.freed, 10);
    }

    #[test]
    fn given_a_name_reused_since_listing_when_removing_then_nothing_is_deleted() {
        let tmp = tempfile::tempdir().unwrap();
        let (socket, requests) = fake(tmp.path(), |line| match line {
            "GET /images/app:1/json" => (200, r#"{"Id":"new"}"#.to_owned()),
            _ => (200, r#"{"CreatedAt":"now"}"#.to_owned()),
        });
        let mut image = item(DockerKind::Image, "old");
        image.tags = vec!["app:1".to_owned()];
        let report = remove_through(
            &socket,
            vec![image, item(DockerKind::Volume, "data")],
            |_| {},
        );
        assert_eq!(report.failed.len(), 2);
        assert!(requests.try_iter().all(|line| line.starts_with("GET ")));
    }

    #[test]
    fn given_an_item_docker_refuses_when_removing_then_every_item_is_still_counted() {
        let tmp = tempfile::tempdir().unwrap();
        let (socket, _requests) = fake(tmp.path(), |_| (500, String::new()));
        let steps = std::cell::RefCell::new(Vec::new());
        let items = vec![item(DockerKind::Volume, "a"), item(DockerKind::Volume, "b")];
        let report = remove_through(&socket, items, |s| steps.borrow_mut().push(s.done));
        assert_eq!(report.failed.len(), 2);
        assert_eq!(steps.into_inner(), [0, 1, 2]);
    }

    #[test]
    fn given_an_item_without_an_id_when_removing_then_docker_is_not_asked() {
        let tmp = tempfile::tempdir().unwrap();
        let (socket, requests) = fake(tmp.path(), |_| (200, String::new()));
        let report = remove_through(&socket, vec![item(DockerKind::Volume, "")], |_| {});
        assert_eq!(report.failed.len(), 1);
        assert!(requests.try_iter().next().is_none());
    }

    #[test]
    fn given_chunked_and_cut_answers_when_parsing_then_only_the_whole_one_is_read() {
        let head = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n";
        let whole = format!("{head}4\r\nab\r\n\r\n1\r\nc\r\n0\r\n\r\n");
        assert_eq!(parse(whole.as_bytes()), Some((200, b"ab\r\nc".to_vec())));
        assert_eq!(parse(format!("{head}4\r\nab").as_bytes()), None);
        assert_eq!(
            parse(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nabc"),
            None
        );
    }
}
