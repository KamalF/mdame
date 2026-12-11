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
/// account puts there is its own: `token_of` refuses it.
pub(crate) fn kept_token(state_dir: &Path) -> Result<(String, PathBuf), String> {
    let path = token_path(state_dir);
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

/// The path of the token file in the state folder `state_dir`.
pub(crate) fn token_path(state_dir: &Path) -> PathBuf {
    state_dir.join(TOKEN)
}

/// The token of the file at `path`, opened once: a check by path, then a
/// read by path, could each find another file.
pub(crate) fn read_token(path: &Path) -> io::Result<String> {
    let file = OpenOptions::new()
        .read(true)
        // A FIFO would block the open until a writer comes.
        .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32)
        .open(path)
        .map_err(|error| match error.raw_os_error() {
            Some(code) if code == Errno::LOOP.raw_os_error() => refusal(
                ErrorKind::InvalidData,
                "delete this link, then start mdame again",
                "the token must be a file",
            ),
            _ => error,
        })?;
    token_of(file)
}

/// A token file that `read_token` refuses: what to do with it, then why.
/// A start prints both.
#[derive(Debug, thiserror::Error)]
#[error("{advice}: {why}")]
struct Refusal {
    advice: &'static str,
    why: &'static str,
}

fn refusal(kind: ErrorKind, advice: &'static str, why: &'static str) -> io::Error {
    io::Error::new(kind, Refusal { advice, why })
}

/// Why `read_token` refused the file, without what to do with it, if the
/// `error` is such a refusal rather than an error of the OS.
pub(crate) fn refused_because(error: &io::Error) -> Option<&'static str> {
    let refusal = error.get_ref()?.downcast_ref::<Refusal>()?;
    Some(refusal.why)
}

/// The token of the open `file`: a private regular file of this account.
fn token_of(file: File) -> io::Result<String> {
    let refused = |kind, advice, why| Err(refusal(kind, advice, why));
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        // Claude Code's sandbox on Linux puts `/dev/null` in place of a
        // token file that it denies: a deletion of the real file would lock
        // every browser out.
        return refused(
            ErrorKind::InvalidData,
            "if a sandbox did not put it in place of the token file, delete it, \
             then start mdame again",
            "it is not a file",
        );
    }
    if metadata.uid() != rustix::process::getuid().as_raw() {
        return refused(
            ErrorKind::PermissionDenied,
            "delete this file, then start mdame again",
            "it belongs to another account",
        );
    }
    if metadata.mode() & 0o077 != 0 {
        // Others may have read it already: only a new token is safe.
        return refused(
            ErrorKind::PermissionDenied,
            "delete this file, then start mdame again",
            "others can read it",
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
        Err(refusal(
            ErrorKind::InvalidData,
            "delete this file, then start mdame again",
            "it holds no token",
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

    /// The handoff names why a check refused the file, without what to do
    /// with it, and words an error of the OS itself. A sandbox may put
    /// `/dev/null` in place of a token file that it denies.
    #[test]
    fn a_refusal_is_told_from_an_error_of_the_os() {
        let dir = crate::workspace::tempdir();
        let path = dir.path().join(TOKEN);
        let missing = read_token(&path).unwrap_err();
        assert_eq!(refused_because(&missing), None, "{missing}");

        fs::write(&path, "secret").unwrap();
        for (mode, why) in [(0o600, "it holds no token"), (0o644, "others can read it")] {
            chmod(&path, mode);
            let refused = read_token(&path).unwrap_err();
            assert_eq!(refused_because(&refused), Some(why), "{mode:o}: {refused}");
        }
        let null = read_token(Path::new("/dev/null")).unwrap_err();
        assert_eq!(refused_because(&null), Some("it is not a file"));
        let elsewhere = dir.path().join("elsewhere");
        fs::rename(&path, &elsewhere).unwrap();
        symlink(&elsewhere, &path).unwrap();
        let link = read_token(&path).unwrap_err();
        assert_eq!(refused_because(&link), Some("the token must be a file"));

        chmod(&elsewhere, 0o000);
        // Root opens it anyway.
        if fs::read(&elsewhere).is_err() {
            let denied = read_token(&elsewhere).unwrap_err();
            assert_eq!(refused_because(&denied), None, "{denied}");
        }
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
