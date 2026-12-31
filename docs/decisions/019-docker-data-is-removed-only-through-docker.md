# 019: Docker data is removed only through Docker, one named item at a time

Status: Accepted. Amends 015

## Decision

Build files also lists what Docker holds and no container uses, when the folder in view contains the
home folder. leandisk talks to the Engine API on Docker's local socket (`src-tauri/src/docker.rs`).

- The build cache is one item. Images, volumes and stopped containers are added one by one; there is
  no button that takes them all, and the headline leaves them out.
- An unnamed volume is titled by the database it holds when OrbStack's mount can be read, and by its
  short id otherwise.
- Nothing is forced. Before removing, an image's tags and a volume's creation date are compared with
  what was listed, and Docker's refusal is that item's error. Removing a container keeps its volumes.
- Docker items sit in their own section of the basket with their own button, and always go through a
  dialog that lists every one, because Docker has no Trash.

Files under `~/OrbStack` stay browse only: `delete_from` refuses them as before (decision 015).

## Rationale

User ruling, 2026-12-31: remove Docker data through Docker, named volumes one at a time. Unnamed ones
follow the same rule because of what was measured that day: of 152, 56 held MySQL data and 3 Postgres.

Alternatives considered:

- **`docker system prune`.** One call, and it takes databases and images that exist nowhere else.
- **The `docker` command.** It may be missing or point at a remote host; the socket is always local.
- **An HTTP crate.** The app needs a few short requests over a unix socket, which the standard library
  can carry.

## Consequences

- Benefits: the build cache and forgotten images can be cleared without leaving the app.
- Trade-offs accepted: clearing many volumes takes many clicks. Docker 25 or newer is needed (API
  1.44). Remote Docker hosts and Podman are not read.
- macOS sees the freed space late: a 2.1 GB volume on OrbStack came back between 20 and 50 seconds
  after it was removed. The result says "freed in Docker", and the basket's "free after" leaves Docker
  out.
