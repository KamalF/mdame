//! The token of the loopback URL, kept in the state folder so that tabs
//! keep their cookie when mdame restarts.

use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use rustix::fs::OFlags;
use rustix::io::Errno;

use crate::app::hex;
use crate::config::private_folder;
use crate::error::io_message;

/// The name of the token file in the state folder.
const TOKEN: &str = "token";

/// Loopback needs the token too: a program in a sandbox that shares the
/// network, such as a coding agent, could otherwise write any file through
/// mdame. The token is kept in the file `token` of the state folder, which
/// only the owner can read, so that tabs keep their cookie when mdame
/// restarts. Deleting the file locks every browser out. Gives the token and
/// the path of its file.
///
/// mdame does not check the folders that lead to the state folder: only
/// this user may write in them, as OpenSSH asks of the folders above
/// `~/.ssh`. An account that can write in one can replace the state folder
/// and get the token, as it could in 0.2.3. A token file that such an
/// account puts there is its own: `check_private` refuses it.
pub(crate) fn kept_token(state_dir: &Path) -> Result<(String, PathBuf), String> {
    let path = state_dir.join(TOKEN);
    let failed = |error: io::Error| format!("{}: {}", path.display(), io_message(&error));
    match read_token(&path) {
        Ok(token) => return Ok((token, path)),
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(failed(error)),
        Err(_) => {}
    }
    private_folder(state_dir)?;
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
    let mut bytes = Vec::new();
    // One byte past a token tells a longer file.
    open_private(path)?.take(33).read_to_end(&mut bytes)?;
    let token = String::from_utf8(bytes).unwrap_or_default();
    if !is_token(&token) {
        let text = "delete this file, then start mdame again: it holds no token";
        return Err(io::Error::new(ErrorKind::InvalidData, text));
    }
    Ok(token)
}

/// A token, or an open code: 32 hex digits, in lower case as `hex` writes
/// them. A disk that ignores case would take another spelling of a code for
/// the same file.
pub(crate) fn is_token(text: &str) -> bool {
    text.len() == 32
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Opens a file of the state folder: a regular file of this account that
/// no other account can read. An error says what to do with another file,
/// then why.
pub(crate) fn open_private(path: &Path) -> io::Result<File> {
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
    check_private(&file)?;
    Ok(file)
}

fn check_private(file: &File) -> io::Result<()> {
    let refused = |kind, text: &str| Err(io::Error::new(kind, text));
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        // Claude Code's sandbox on Linux puts `/dev/null` in place of a
        // token file that it denies: a deletion of the real file would lock
        // every browser out.
        return refused(
            ErrorKind::InvalidData,
            "if a sandbox did not put it in place of the token file, delete it, \
             then start mdame again: it is not a file",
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
    Ok(())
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

/// Compares in a time that does not depend on where the first difference
/// is, so that response times do not leak the token byte by byte.
pub(crate) fn same_secret(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0, |acc, (x, y)| acc | (x ^ y))
            == 0
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;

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

        assert_eq!(path, state.join(TOKEN));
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
        let advice = "if a sandbox did not put it in place of the token file, \
                      delete it, then start mdame again: it is not a file";
        assert!(error.ends_with(&format!(": {advice}")), "{error}");
    }

    /// A folder above that others can write in keeps the token: see
    /// `kept_token`. With a umask of 002, `mkdir -p ~/.local/bin` leaves
    /// `~/.local` at 0775, and with a umask of 000 at 0777.
    #[test]
    fn the_token_is_kept_under_a_folder_that_others_can_write_in() {
        for mode in [0o775, 0o777] {
            let dir = crate::workspace::tempdir();
            let above = dir.path().join("local");
            fs::create_dir(&above).unwrap();
            chmod(&above, mode);
            let state = above.join("mdame");

            let (token, _) = kept_token(&state).unwrap();
            assert_eq!(kept_token(&state).unwrap().0, token, "{mode:o}");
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
        check_private(&file).unwrap();
        assert_eq!(io::read_to_string(file).unwrap(), private);

        let file = File::open(&path).unwrap();
        put(0o600);
        let error = check_private(&file).unwrap_err();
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

    #[test]
    fn tokens_are_32_hex_digits_and_differ() {
        let first = new_token().unwrap();
        assert_eq!(first.len(), 32);
        assert!(first.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_ne!(first, new_token().unwrap());
    }
}
