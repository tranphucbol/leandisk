//! Which folders a running program works from. A cache is not only a cache while a tool started
//! from it is running.

use std::path::{Path, PathBuf};

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use crate::error::{Error, Result};

pub struct Running(Vec<Program>);

struct Program {
    name: String,
    paths: Vec<PathBuf>,
}

impl Running {
    /// An error rather than an empty list when macOS does not say: nothing running would read as
    /// nothing in use.
    pub fn now() -> Result<Running> {
        let unknown =
            |why: String| Error::Msg(format!("The running programs could not be listed: {why}"));
        let mut system = System::new().map_err(|e| unknown(e.to_string()))?;
        let seen = system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_exe(UpdateKind::Always)
                .with_cmd(UpdateKind::Always)
                .with_cwd(UpdateKind::Always),
        );
        if seen == 0 {
            return Err(unknown("macOS reported none".to_owned()));
        }
        Ok(Running(
            system
                .processes()
                .values()
                .map(|p| {
                    let cwd = p.cwd();
                    let mut paths: Vec<PathBuf> =
                        p.exe().into_iter().chain(cwd).map(PathBuf::from).collect();
                    for arg in p.cmd() {
                        let arg = Path::new(arg);
                        // `--dir=/a/b` names a path as much as `/a/b` does.
                        let named = arg
                            .to_str()
                            .and_then(|a| a.split_once('='))
                            .map_or(arg, |(_, value)| Path::new(value));
                        paths.push(cwd.map_or_else(|| named.to_path_buf(), |cwd| cwd.join(named)));
                    }
                    Program {
                        name: p.name().to_string_lossy().into_owned(),
                        paths,
                    }
                })
                .collect(),
        ))
    }

    /// The name of a program using `folder` as its executable, an argument or its working folder.
    pub fn using(&self, folder: &Path) -> Option<String> {
        self.0
            .iter()
            .find(|p| p.paths.iter().any(|path| path.starts_with(folder)))
            .map(|p| p.name.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command};

    struct Stopped(Child);
    impl Drop for Stopped {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    fn given_process_running_from_folder_when_listing_then_locked() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        for dir in ["used", "free"] {
            std::fs::create_dir(root.join(dir)).unwrap();
        }
        let _sleep = Stopped(
            Command::new("/bin/sleep")
                .arg("30")
                .current_dir(root.join("used"))
                .spawn()
                .unwrap(),
        );
        let running = Running::now().unwrap();
        assert_eq!(running.using(&root.join("used")).as_deref(), Some("sleep"));
        assert_eq!(running.using(&root.join("free")), None);
    }

    #[test]
    fn given_a_relative_argument_when_listing_then_it_is_read_from_the_working_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        std::fs::create_dir(root.join("node_modules")).unwrap();
        std::fs::write(root.join("node_modules/run.sh"), "read line\n").unwrap();
        let _tool = Stopped(
            Command::new("/bin/sh")
                .arg("node_modules/run.sh")
                .current_dir(&root)
                .stdin(std::process::Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let running = Running::now().unwrap();
        assert!(running.using(&root.join("node_modules")).is_some());
    }
}
