//! The checks of a folder in the state folder, and of each folder above it,
//! as OpenSSH's StrictModes checks the folders above `authorized_keys`.

use std::fs::{self, Metadata, Permissions};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use crate::error::io_message;
use crate::private_group::{group_name, is_private_group};

/// Why another account could replace a folder in a folder above.
#[derive(Debug, PartialEq)]
enum Open {
    Owner,
    Writable(Writer),
}

/// Who, apart from the owner, can write in a folder.
#[derive(Debug, PartialEq)]
enum Writer {
    Group,
    Others,
}

/// What `check` found: the real path of a folder, or the real path that it
/// would have, where a folder on the way is missing.
enum Found {
    Exists(PathBuf),
    Missing(PathBuf),
}

/// The real path of the folder `name` in the state folder `state_dir`, once
/// checked. `Ok(None)` if a folder is missing.
///
/// Each folder above the state folder, on its real path up to `/`, must
/// pass `open_above`: otherwise another account could swap the state folder
/// or a folder above it for a link to a folder of its own, between this
/// check and the use of the path. The state folder and `name` must be
/// folders of this account, not links, that no group or other account can
/// write in, as `writer` says: otherwise another account could put a file
/// of its own in `name`. The caller uses the real path, which no link in a
/// folder outside this check can change.
pub fn private_real_path(state_dir: &Path, name: &str) -> Result<Option<PathBuf>, String> {
    Ok(match check(&real_state_dir(state_dir)?, Some(name))? {
        Found::Exists(dir) => Some(dir),
        Found::Missing(_) => None,
    })
}

/// The real path of the folder `name` in the state folder `state_dir`, or
/// of the state folder itself, checked as `private_real_path` does. The
/// folders that are missing are made 0700 under the real path that the
/// check gave, not under a name that a link could lead elsewhere, then
/// checked again. In a folder with the sticky bit, another account may make
/// a missing folder first, as a folder or a link of its own: the second
/// check refuses it.
pub fn private_folder(state_dir: &Path, name: Option<&str>) -> Result<PathBuf, String> {
    let state_dir = real_state_dir(state_dir)?;
    let missing = match check(&state_dir, name)? {
        Found::Exists(dir) => return Ok(dir),
        Found::Missing(dir) => dir,
    };
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&missing)
        .map_err(|error| failed(&missing, error))?;
    match check(&state_dir, name)? {
        Found::Exists(dir) => Ok(dir),
        Found::Missing(dir) => Err(format!("{}: gone", dir.display())),
    }
}

/// The real path of the folder above `state_dir`, then the name of the
/// state folder.
fn real_state_dir(state_dir: &Path) -> Result<PathBuf, String> {
    let (Some(above), Some(state_name)) = (state_dir.parent(), state_dir.file_name()) else {
        return Err(format!("{}: not a folder in a folder", state_dir.display()));
    };
    Ok(real_path(above)
        .map_err(|error| failed(above, error))?
        .join(state_name))
}

/// The real path of `path`: that of its deepest folder that exists, then
/// the names of the folders that are missing.
fn real_path(path: &Path) -> io::Result<PathBuf> {
    match fs::canonicalize(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let (Some(above), Some(name)) = (path.parent(), path.file_name()) else {
                return Err(error);
            };
            Ok(real_path(above)?.join(name))
        }
        real => real,
    }
}

/// Checks each folder of `state_dir`, a real path that `real_state_dir`
/// gave, and `name` in it: see `private_real_path`.
fn check(state_dir: &Path, name: Option<&str>) -> Result<Found, String> {
    let uid = rustix::process::getuid().as_raw();
    let outsider = outsider_uid();
    let mut missing = false;
    for folder in state_dir.ancestors().skip(1) {
        match fs::symlink_metadata(folder) {
            Ok(metadata) => {
                if let Some(reason) = folder_above(folder, &metadata, uid, outsider) {
                    return Err(reason);
                }
            }
            Err(error) if error.kind() == ErrorKind::NotFound => missing = true,
            Err(error) => return Err(failed(folder, error)),
        }
    }
    let own = [
        Some(state_dir.to_path_buf()),
        name.map(|name| state_dir.join(name)),
    ];
    let mut dir = state_dir.to_path_buf();
    for own in own.into_iter().flatten() {
        if !missing {
            match fs::symlink_metadata(&own) {
                Ok(metadata) => {
                    if let Some(reason) = own_folder(&own, &metadata, uid) {
                        return Err(reason);
                    }
                }
                Err(error) if error.kind() == ErrorKind::NotFound => missing = true,
                Err(error) => return Err(failed(&own, error)),
            }
        }
        dir = own;
    }
    Ok(if missing {
        Found::Missing(dir)
    } else {
        Found::Exists(dir)
    })
}

fn failed(path: &Path, error: io::Error) -> String {
    format!("{}: {}", path.display(), io_message(&error))
}

/// Makes `dir`, a real path that `private_real_path` or `private_folder`
/// gave, a folder that
/// no group or other account can enter, then checks it: a file system that
/// ignores chmod keeps the mode that it had.
pub fn make_private(dir: &Path) -> Result<(), String> {
    let failed = |error: io::Error| format!("{}: {}", dir.display(), io_message(&error));
    fs::set_permissions(dir, Permissions::from_mode(0o700)).map_err(failed)?;
    let mode = fs::symlink_metadata(dir).map_err(failed)?.mode();
    if mode & 0o077 != 0 {
        let shown = dir.display();
        return Err(format!(
            "others can still enter {shown} after chmod 700: set XDG_STATE_HOME to a folder on a disk that keeps the rights of files"
        ));
    }
    Ok(())
}

/// Why another account could put a file of its own in `dir`, the state
/// folder or a folder in it, if it could.
fn own_folder(dir: &Path, metadata: &Metadata, uid: u32) -> Option<String> {
    let shown = dir.display();
    Some(if metadata.is_symlink() {
        format!("{shown} is a link: make it a folder of yours")
    } else if !metadata.is_dir() {
        format!("{shown} is not a folder: make it a folder of yours")
    } else if metadata.uid() != uid {
        format!("{shown} belongs to another account: delete it, or set XDG_STATE_HOME")
    } else {
        let writer = writer(metadata.mode(), || is_private_group(metadata.gid()))?;
        let who = who(&writer, metadata);
        format!("{who} can write in {shown}: run chmod 700 {shown}")
    })
}

/// Why another account could replace a folder in `dir`, a folder above the
/// state folder, if it could.
fn folder_above(
    dir: &Path,
    metadata: &Metadata,
    uid: u32,
    outsider: Option<u32>,
) -> Option<String> {
    let shown = dir.display();
    if metadata.is_symlink() || !metadata.is_dir() {
        return Some(format!(
            "{shown} is no longer a folder: run the command again"
        ));
    }
    // mdame cannot tell root from another account outside its namespace.
    let owner = match metadata.uid() {
        owner if Some(owner) == outsider => 0,
        owner => owner,
    };
    let private_group = || is_private_group(metadata.gid());
    let open = open_above(uid, metadata.mode(), owner, private_group)?;
    Some(match open {
        Open::Owner => {
            format!("{shown} belongs to another account: set XDG_STATE_HOME to a folder of yours")
        }
        Open::Writable(writer) => {
            let who = who(&writer, metadata);
            format!("{who} can write in {shown}, which has no sticky bit: run chmod go-w {shown}")
        }
    })
}

/// Why another account could replace a folder in a folder of `owner` and
/// `mode`, if it could, for the account `uid`. As in OpenSSH, the folder
/// must belong to root or to `uid`, and no one else may write in it, as
/// `writer` says. Unlike OpenSSH, a group or others may write in it if it
/// has the sticky bit, as /tmp has: each account can then remove or rename
/// only its own files.
fn open_above(
    uid: u32,
    mode: u32,
    owner: u32,
    private_group: impl FnOnce() -> bool,
) -> Option<Open> {
    const STICKY: u32 = 0o1000;
    if owner != 0 && owner != uid {
        Some(Open::Owner)
    } else if mode & STICKY != 0 {
        None
    } else {
        writer(mode, private_group).map(Open::Writable)
    }
}

/// Who, apart from the owner, can write in a folder of `mode`, if anyone.
/// As in Debian's OpenSSH, a group may write in it if it is the user
/// private group of the account, which `private_group` tells: only the
/// account is in that group. A umask of 002 gives such a group the right
/// to write in each new folder.
fn writer(mode: u32, private_group: impl FnOnce() -> bool) -> Option<Writer> {
    if mode & 0o002 != 0 {
        Some(Writer::Others)
    } else if mode & 0o020 != 0 && !private_group() {
        Some(Writer::Group)
    } else {
        None
    }
}

/// The name of `writer` for a warning on the folder of `metadata`.
fn who(writer: &Writer, metadata: &Metadata) -> String {
    match writer {
        Writer::Group => format!("the group {}", group_name(metadata.gid())),
        Writer::Others => "others".into(),
    }
}

/// The uid that the kernel shows for root and each other account outside
/// the user namespace of mdame, if that namespace does not map it, as in a
/// bubblewrap sandbox. None outside such a namespace, and on macOS.
fn outsider_uid() -> Option<u32> {
    let overflow = fs::read_to_string("/proc/sys/kernel/overflowuid").ok()?;
    let overflow = overflow.trim().parse().ok()?;
    let uid_map = fs::read_to_string("/proc/self/uid_map").ok()?;
    (!maps(&uid_map, overflow)).then_some(overflow)
}

/// Whether `uid_map`, as `/proc/self/uid_map` gives it, maps `uid`, an id
/// in the namespace.
fn maps(uid_map: &str, uid: u32) -> bool {
    uid_map.lines().any(|line| {
        let numbers: Vec<u64> = line
            .split_whitespace()
            .filter_map(|number| number.parse().ok())
            .collect();
        let &[inside, _, count] = numbers.as_slice() else {
            return false;
        };
        (inside..inside + count).contains(&u64::from(uid))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_above_belongs_to_root_or_to_the_account() {
        let uid = 1000;
        let cases = [
            (0o755, 0, None),
            (0o700, uid, None),
            (0o555, 0, None),
            (0o755, 1001, Some(Open::Owner)),
            (0o700, 65534, Some(Open::Owner)),
            // The owner can write in it whatever its mode.
            (0o1777, 1001, Some(Open::Owner)),
        ];
        for (mode, owner, expected) in cases {
            let got = open_above(uid, mode, owner, || false);
            assert_eq!(got, expected, "{mode:o} {owner}");
        }
    }

    #[test]
    fn a_group_or_others_may_write_in_a_folder_above_only_with_the_sticky_bit() {
        use Writer::{Group, Others};
        let uid = 1000;
        let cases = [
            (0o777, 0, Some(Open::Writable(Others))),
            (0o775, uid, Some(Open::Writable(Group))),
            (0o757, uid, Some(Open::Writable(Others))),
            (0o1777, 0, None),
            (0o1770, uid, None),
            (0o2775, uid, Some(Open::Writable(Group))),
            (0o4777, 0, Some(Open::Writable(Others))),
        ];
        for (mode, owner, expected) in cases {
            let got = open_above(uid, mode, owner, || false);
            assert_eq!(got, expected, "{mode:o} {owner}");
        }
    }

    #[test]
    fn the_user_private_group_may_write_in_a_folder_but_others_may_not() {
        let cases = [
            (0o775, None),
            (0o770, None),
            (0o2775, None),
            (0o755, None),
            (0o777, Some(Writer::Others)),
            (0o757, Some(Writer::Others)),
        ];
        for (mode, expected) in cases {
            assert_eq!(writer(mode, || true), expected, "{mode:o}");
        }
        assert_eq!(writer(0o775, || false), Some(Writer::Group));
        assert_eq!(open_above(1000, 0o775, 1000, || true), None);
        assert_eq!(open_above(1000, 0o775, 0, || true), None);
        let others = Some(Open::Writable(Writer::Others));
        assert_eq!(open_above(1000, 0o777, 1000, || true), others);
        assert_eq!(open_above(1001, 0o775, 1000, || true), Some(Open::Owner));
    }

    #[test]
    fn a_uid_map_maps_the_ids_of_its_ranges() {
        let all = "         0          0 4294967295\n";
        assert!(maps(all, 0) && maps(all, 65534));
        let sandbox = "      1000          0          1\n";
        assert!(maps(sandbox, 1000));
        assert!(!maps(sandbox, 0) && !maps(sandbox, 65534) && !maps(sandbox, 1001));
        let podman = "0 1000 1\n1 100000 65536\n";
        assert!(maps(podman, 0) && maps(podman, 65534) && !maps(podman, 65537));
        assert!(!maps("", 0) && !maps("garbage\n", 0));
    }
}
