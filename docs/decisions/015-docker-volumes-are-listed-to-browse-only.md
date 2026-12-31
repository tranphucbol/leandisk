# 015: OrbStack's Docker volumes are listed to browse, never to delete

Status: Accepted. Amended by 019

## Decision

While OrbStack runs, the volume list has a "Docker volumes" row, marked "Browse only". It scans
`~/OrbStack/docker/volumes`; its free space is that of the whole OrbStack mount.

- `list_volumes` adds the row itself, when `~/OrbStack` is on another device than the home folder
  and holds `docker/volumes`.
- Nothing under `~/OrbStack` is deleted, however it was scanned. The window locks those items, and
  `delete_from` refuses the mount, anything in it and any folder above it.
- The scan shows no "of about N in use", because the mount's used space also covers images,
  containers and the build cache.

## Rationale

OrbStack keeps Docker's data in one disk image and mounts a view of it over NFS at `~/OrbStack`.
`sysinfo` lists local volumes only, so the mount never appeared, and a scan of the home folder stops
at it because it is another device (decision 005). The user asked on 2026-12-23 for it to be listed
with the volumes, limited to the Docker volumes and without deleting.

Alternatives considered:

- **The whole mount.** A scan took 164 s and reported 1424 stale NFS handles, all in containers. The
  volumes alone took 163 s with no errors.
- **Every network mount.** It would list file servers and cloud mounts that free nothing on this
  Mac, and scan them over the network.
- **Allowing deletes.** A volume's files belong to a container that may be running, and Docker keeps
  its own record of each volume; `docker volume rm` is the way to remove one.

## Consequences

- Benefits: Docker's volumes can be read by size, down to the file.
- Trade-offs accepted: the same bytes also sit in OrbStack's disk image, which a scan of the startup
  disk counts, so the two results must not be added up. A scan goes over NFS and takes minutes for a
  few hundred thousand files. An empty `~/OrbStack` left after uninstalling cannot be deleted here.
- `volume_used` (decision 008) now reads the volume's size and free space in the same
  `getattrlist` call; no `unsafe` block was added.
- Docker Desktop, Colima and Lima keep their data in a disk image with no mount on the Mac, so they
  get no row.
