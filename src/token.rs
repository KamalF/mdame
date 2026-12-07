//! The token of the loopback URL, kept in the state folder so that tabs
//! keep their cookie when mdame restarts.

use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use rustix::fs::OFlags;
use rustix::io::Errno;

use crate::app::hex;
use crate::error::io_message;
use crate::safe_path::{make_private, private_folder};

/// The name of the token file in the state folder.
const TOKEN: &str = "token";

/// Loopback needs the token too: a program in a sandbox that shares the
/// network, such as a coding agent, could otherwise write any file through
/// mdame. The token is kept in the file `token` of the state folder, which
/// only the owner can read, so that tabs keep their cookie when mdame
/// restarts. Deleting the file locks every browser out. Gives the token and
/// the real path of its file.
///
/// The state folder must pass the checks of the handoff: otherwise another
/// account could swap it for a folder of its own, with a token that it
/// knows, between two uses of the path.
pub(crate) fn kept_token(state_dir: &Path) -> Result<(String, PathBuf), String> {
    let dir = private_folder(state_dir, None)?;
    let path = dir.join(TOKEN);
    let failed = |error: io::Error| format!("{}: {}", path.display(), io_message(&error));
    match read_token(&path) {
        Ok(token) => return Ok((token, path)),
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(failed(error)),
        Err(_) => {}
    }
    make_private(&dir)?;
    let token = new_token().map_err(|error| failed(io::Error::other(error)))?;
    let token = match write_token(&path, &token, |temp, path| fs::hard_link(temp, path)) {
        Ok(()) => token,
        // Another start made it first.
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            read_token(&path).map_err(failed)?
        }
        Err(error) => return Err(failed(error)),
    };
    Ok((token, path))
}

/// The token of the file at `path`, opened once: a check by path, then a
/// read by path, could each find another file.
fn read_token(path: &Path) -> io::Result<String> {
    let file = OpenOptions::new()
        .read(true)
        // A FIFO would block the open until a writer comes.
        .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32)
        .open(path)
        .map_err(|error| match error.raw_os_error() {
            Some(code) if code == Errno::LOOP.raw_os_error() => io::Error::new(
                ErrorKind::InvalidData,
                "delete this link, then start mdame again: the token must be a file",
            ),
            _ => error,
        })?;
    token_of(file)
}

/// The token of the open `file`: a private regular file of this account.
fn token_of(file: File) -> io::Result<String> {
    let refused = |kind, why| Err(io::Error::new(kind, why));
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return refused(
            ErrorKind::InvalidData,
            "delete it, then start mdame again: it is not a file",
        );
    }
    if metadata.uid() != rustix::process::getuid().as_raw() {
        return refused(
            ErrorKind::PermissionDenied,
            "delete this file, then start mdame again: it belongs to another account",
        );
    }
    if metadata.mode() & 0o077 != 0 {
        // Others may have read it already: only a new token is safe.
        return refused(
            ErrorKind::PermissionDenied,
            "delete this file, then start mdame again: others can read it",
        );
    }
    let mut bytes = Vec::new();
    // One byte past a token tells a longer file.
    file.take(33).read_to_end(&mut bytes)?;
    checked_token(String::from_utf8(bytes).unwrap_or_default())
}

fn checked_token(token: String) -> io::Result<String> {
    if token.len() == 32 && token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        Ok(token)
    } else {
        Err(io::Error::new(
            ErrorKind::InvalidData,
            "delete this file, then start mdame again: it holds no token",
        ))
    }
}

/// Writes `token` in full under another name, then `place`s it at `path`:
/// another start, or the next one after a power cut, never reads a partial
/// file.
pub(crate) fn write_token(
    path: &Path,
    token: &str,
    place: fn(&Path, &Path) -> io::Result<()>,
) -> io::Result<()> {
    // A random name, not the token: others may list the folder.
    let temp = path.with_extension(new_token().map_err(io::Error::other)?);
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        // 0600 from the start: a chmod after the write would leave a moment
        // when others can read it.
        .mode(0o600)
        .open(&temp)
        .and_then(|mut file| {
            file.write_all(token.as_bytes())?;
            file.sync_all()
        })
        .and_then(|()| place(&temp, path));
    let _ = fs::remove_file(&temp);
    written
}

pub(crate) fn new_token() -> Result<String, getrandom::Error> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes)?;
    Ok(hex(&bytes))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;
    use crate::private_group::{group_name, is_private_group};

    fn chmod(path: &Path, mode: u32) {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    fn mode(path: &Path) -> u32 {
        fs::symlink_metadata(path).unwrap().permissions().mode() & 0o7777
    }

    #[test]
    fn the_token_is_kept_for_the_next_start() {
        let dir = crate::workspace::tempdir();
        let state = dir.path().join("state");
        let (first, path) = kept_token(&state).unwrap();

        assert_eq!(path, state.canonicalize().unwrap().join(TOKEN));
        assert_eq!(kept_token(&state).unwrap().0, first);
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(&state), 0o700);
    }

    #[test]
    fn the_state_folder_is_private_before_the_token_goes_in_it() {
        let dir = crate::workspace::tempdir();
        let state = dir.path().join("state");
        fs::create_dir(&state).unwrap();
        chmod(&state, 0o755);

        kept_token(&state).unwrap();
        assert_eq!(mode(&state), 0o700);
    }

    #[test]
    fn two_starts_at_once_get_the_same_token() {
        for _ in 0..100 {
            let dir = crate::workspace::tempdir();
            let barrier = std::sync::Barrier::new(2);
            let tokens = std::thread::scope(|scope| {
                let starts = [(); 2].map(|()| {
                    scope.spawn(|| {
                        barrier.wait();
                        kept_token(dir.path()).unwrap().0
                    })
                });
                starts.map(|start| start.join().unwrap())
            });
            assert_eq!(tokens[0], tokens[1]);
        }
    }

    #[test]
    fn a_token_file_that_others_can_read_is_refused() {
        let dir = crate::workspace::tempdir();
        let (_, path) = kept_token(dir.path()).unwrap();
        chmod(&path, 0o644);

        let error = kept_token(dir.path()).unwrap_err();
        assert!(error.ends_with(": others can read it"), "{error}");
    }

    #[test]
    fn a_token_file_with_no_token_is_refused() {
        let cases = ["", "secret", "0123456789abcdef0123456789abcdeg"];
        for content in cases {
            let dir = crate::workspace::tempdir();
            let path = dir.path().join(TOKEN);
            fs::write(&path, content).unwrap();
            chmod(&path, 0o600);

            let error = kept_token(dir.path()).unwrap_err();
            assert!(error.ends_with(": it holds no token"), "{content}: {error}");
        }
    }

    #[test]
    fn a_link_or_a_fifo_in_place_of_the_token_file_is_refused() {
        let dir = crate::workspace::tempdir();
        let (token, path) = kept_token(dir.path()).unwrap();
        let elsewhere = dir.path().join("elsewhere");
        fs::rename(&path, &elsewhere).unwrap();
        symlink(&elsewhere, &path).unwrap();
        let error = kept_token(dir.path()).unwrap_err();
        assert!(error.contains("delete this link"), "{error}");
        assert_eq!(fs::read_to_string(&elsewhere).unwrap(), token);

        fs::remove_file(&path).unwrap();
        let made = std::process::Command::new("mkfifo").arg(&path).status();
        assert!(made.unwrap().success());
        chmod(&path, 0o600);
        let error = kept_token(dir.path()).unwrap_err();
        assert!(error.ends_with(": it is not a file"), "{error}");
    }

    /// Another account that can write in a folder above could swap the
    /// state folder between two uses of its path: mdame keeps no token
    /// there, and says which folder to fix.
    #[test]
    fn no_token_is_kept_under_a_folder_that_others_can_write_in() {
        let dir = crate::workspace::tempdir();
        let open = dir.path().canonicalize().unwrap().join("open");
        fs::create_dir(&open).unwrap();
        chmod(&open, 0o777);
        let state = open.join("mdame");

        let error = kept_token(&state).unwrap_err();
        let shown = open.display();
        assert!(
            error.starts_with(&format!("others can write in {shown}, ")),
            "{error}"
        );
        assert!(error.ends_with(&format!("chmod go-w {shown}")), "{error}");
        assert!(!state.exists());
    }

    /// With a umask of 002, as Debian and Ubuntu set for an account with a
    /// user private group, `mkdir -p ~/.local/bin` leaves `~/.local` at
    /// 0775. Only the account is in such a group: the token is kept.
    #[test]
    fn the_token_is_kept_under_a_folder_that_only_the_private_group_can_write_in() {
        let dir = crate::workspace::tempdir();
        let above = dir.path().canonicalize().unwrap().join("local");
        fs::create_dir(&above).unwrap();
        chmod(&above, 0o775);
        let state = above.join("mdame");
        let gid = fs::metadata(&above).unwrap().gid();

        let kept = kept_token(&state);
        if is_private_group(gid) {
            let (token, _) = kept.unwrap();
            assert_eq!(kept_token(&state).unwrap().0, token);
        } else {
            let error = kept.unwrap_err();
            let group = format!("the group {} can write in ", group_name(gid));
            assert!(error.starts_with(&group), "{error}");
        }
    }

    /// The checks and the read go to the file that `read_token` opened,
    /// whatever file takes its name meanwhile.
    #[test]
    fn the_checks_go_to_the_open_file() {
        let dir = crate::workspace::tempdir();
        let path = dir.path().join(TOKEN);
        let put = |mode| {
            let (token, temp) = (new_token().unwrap(), dir.path().join("temp"));
            fs::write(&temp, &token).unwrap();
            chmod(&temp, mode);
            fs::rename(&temp, &path).unwrap();
            token
        };
        let private = put(0o600);
        let file = File::open(&path).unwrap();
        put(0o644);
        assert_eq!(token_of(file).unwrap(), private);

        let file = File::open(&path).unwrap();
        put(0o600);
        let error = token_of(file).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PermissionDenied);
    }

    #[test]
    fn a_new_token_replaces_the_kept_one() {
        let dir = crate::workspace::tempdir();
        let (_, path) = kept_token(dir.path()).unwrap();

        let token = new_token().unwrap();
        write_token(&path, &token, |temp, path| fs::rename(temp, path)).unwrap();
        assert_eq!(kept_token(dir.path()).unwrap().0, token);
        assert_eq!(mode(&path), 0o600);
    }

    /// A link on the way to the state folder may flip between the read of
    /// the file and its check: the token must come from the file that
    /// passed the check. Here the link flips between a state folder with a
    /// private token and one whose token others can read.
    #[test]
    fn the_token_comes_from_the_file_that_passed_the_check() {
        let dir = crate::workspace::tempdir();
        let root = dir.path().canonicalize().unwrap();
        let tokens = [("private", 0o600), ("open", 0o644)].map(|(side, mode)| {
            let state = root.join(side).join("mdame");
            fs::create_dir_all(&state).unwrap();
            chmod(&state, 0o700);
            let token = new_token().unwrap();
            fs::write(state.join(TOKEN), &token).unwrap();
            chmod(&state.join(TOKEN), mode);
            token
        });
        let link = root.join("link");
        symlink(root.join("private"), &link).unwrap();
        let stop = std::sync::atomic::AtomicBool::new(false);
        let state = link.join("mdame");
        let taken = std::thread::scope(|scope| {
            scope.spawn(|| {
                for side in ["open", "private"].iter().cycle() {
                    if stop.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    let new = root.join("link.new");
                    let _ = fs::remove_file(&new);
                    symlink(root.join(side), &new).unwrap();
                    fs::rename(&new, &link).unwrap();
                }
            });
            let taken = (0..2000)
                .filter(|_| kept_token(&state).is_ok_and(|(token, _)| token == tokens[1]))
                .count();
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
            taken
        });
        assert_eq!(taken, 0, "the token that others can read was taken");
    }

    #[test]
    fn tokens_are_32_hex_digits_and_differ() {
        let first = new_token().unwrap();
        assert_eq!(first.len(), 32);
        assert!(first.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_ne!(first, new_token().unwrap());
    }
}
