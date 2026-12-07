//! The token of the loopback URL, kept in the state folder so that tabs
//! keep their cookie when mdame restarts.

use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

use crate::app::hex;
use crate::config;

/// Loopback needs the token too: a program in a sandbox that shares the
/// network, such as a coding agent, could otherwise write any file through
/// mdame. The token is kept in `path`, which only the owner can read, so
/// that tabs keep their cookie when mdame restarts. Deleting the file locks
/// every browser out.
pub(crate) fn kept_token(state_dir: &Path, path: &Path) -> io::Result<String> {
    match fs::read_to_string(path) {
        Ok(_) if fs::metadata(path)?.permissions().mode() & 0o077 != 0 => {
            // Others may have read it already: only a new token is safe.
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "delete this file, then start mdame again: others can read it",
            ));
        }
        Ok(token) => return checked_token(token),
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
        Err(_) => {}
    }
    config::private_folder(state_dir)?;
    let token = new_token().map_err(io::Error::other)?;
    match write_token(path, &token, |temp, path| fs::hard_link(temp, path)) {
        Ok(()) => Ok(token),
        // Another start made it first.
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            checked_token(fs::read_to_string(path)?)
        }
        Err(error) => Err(error),
    }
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
    use super::*;

    #[test]
    fn the_token_is_kept_for_the_next_start() {
        let dir = crate::workspace::tempdir();
        let state = dir.path().join("state");
        let path = state.join("token");
        let first = kept_token(&state, &path).unwrap();

        assert_eq!(kept_token(&state, &path).unwrap(), first);
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let mode = fs::metadata(&state).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    #[test]
    fn two_starts_at_once_get_the_same_token() {
        for _ in 0..100 {
            let dir = crate::workspace::tempdir();
            let path = dir.path().join("token");
            let barrier = std::sync::Barrier::new(2);
            let tokens = std::thread::scope(|scope| {
                let starts = [(); 2].map(|()| {
                    scope.spawn(|| {
                        barrier.wait();
                        kept_token(dir.path(), &path).unwrap()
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
        let path = dir.path().join("token");
        kept_token(dir.path(), &path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();

        let error = kept_token(dir.path(), &path).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PermissionDenied);
    }

    #[test]
    fn a_token_file_with_no_token_is_refused() {
        let cases = ["", "secret", "0123456789abcdef0123456789abcdeg"];
        for content in cases {
            let dir = crate::workspace::tempdir();
            let path = dir.path().join("token");
            fs::write(&path, content).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();

            let error = kept_token(dir.path(), &path).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidData, "{content}");
        }
    }

    #[test]
    fn a_new_token_replaces_the_kept_one() {
        let dir = crate::workspace::tempdir();
        let path = dir.path().join("token");
        kept_token(dir.path(), &path).unwrap();

        let token = new_token().unwrap();
        write_token(&path, &token, |temp, path| fs::rename(temp, path)).unwrap();
        assert_eq!(kept_token(dir.path(), &path).unwrap(), token);
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn tokens_are_32_hex_digits_and_differ() {
        let first = new_token().unwrap();
        assert_eq!(first.len(), 32);
        assert!(first.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_ne!(first, new_token().unwrap());
    }
}
