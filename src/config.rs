use std::ffi::OsString;
use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::error::io_message;
use crate::keys::{Bindings, Keys};

#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub snapshots_per_file: Option<usize>,
    #[serde(default)]
    keys: Keys,
    /// The keys of the page's actions, checked at load.
    #[serde(skip)]
    pub bindings: Bindings,
}

impl Config {
    pub fn snapshots_per_file(&self) -> usize {
        self.snapshots_per_file.unwrap_or(20)
    }
}

/// A missing file gives the default config. An error names the file.
pub fn load(path: &Path) -> Result<Config, String> {
    let named = |message: String| format!("{}: {message}", path.display());
    match fs::read_to_string(path) {
        Ok(text) => {
            let mut config: Config =
                toml::from_str(&text).map_err(|error| named(error.to_string()))?;
            config.bindings = config.keys.bindings().map_err(named)?;
            Ok(config)
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Config::default()),
        Err(error) => Err(named(io_message(&error))),
    }
}

/// Holds `config.toml` and the `themes` folder.
pub fn config_dir() -> Option<PathBuf> {
    app_dir(
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::home_dir(),
        ".config",
    )
}

/// Makes `path` a folder that only the owner can list, even if it was not.
pub fn private_folder(path: &Path) -> io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

/// Why another account could put a file of its own in `dir`, the state
/// folder or a folder in it, if it could: `dir` is a link, belongs to
/// another account, or a group or others can write in it. An error if
/// `dir` cannot be read, such as a missing folder.
pub fn shared_folder(dir: &Path) -> io::Result<Option<String>> {
    let metadata = fs::symlink_metadata(dir)?;
    let shown = dir.display();
    let reason = if metadata.is_symlink() {
        format!("{shown} is a link: make it a folder of yours")
    } else if !metadata.is_dir() {
        format!("{shown} is not a folder: make it a folder of yours")
    } else if metadata.uid() != rustix::process::getuid().as_raw() {
        format!("{shown} belongs to another account: delete it, or set XDG_STATE_HOME")
    } else if metadata.mode() & 0o022 != 0 {
        format!("others can write in {shown}: run chmod 700 {shown}")
    } else {
        return Ok(None);
    };
    Ok(Some(reason))
}

pub fn state_dir() -> Option<PathBuf> {
    app_dir(
        std::env::var_os("XDG_STATE_HOME"),
        std::env::home_dir(),
        ".local/state",
    )
}

/// The XDG spec says to ignore a relative or empty value, and fall back.
fn app_dir(xdg: Option<OsString>, home: Option<PathBuf>, fallback: &str) -> Option<PathBuf> {
    let base = xdg
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| home.map(|home| home.join(fallback)))?;
    Some(base.join("mdame"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_folder_is_private_even_if_it_was_not() {
        let dir = crate::workspace::tempdir();
        let state = dir.path().join("state/mdame");
        private_folder(&state).unwrap();
        fs::set_permissions(&state, fs::Permissions::from_mode(0o755)).unwrap();
        private_folder(&state).unwrap();

        let mode = fs::metadata(&state).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    #[test]
    fn missing_file_is_the_default() {
        let dir = crate::workspace::tempdir();
        let path = dir.path().join("missing.toml");
        assert_eq!(load(&path).unwrap(), Config::default());
    }

    #[test]
    fn unreadable_file_is_an_error() {
        let dir = crate::workspace::tempdir();
        assert!(load(dir.path()).is_err());
    }

    #[test]
    fn reads_config() {
        let dir = crate::workspace::tempdir();
        let config_path = dir.path().join("config.toml");
        fs::write(&config_path, "snapshots_per_file = 5\n").unwrap();

        assert_eq!(load(&config_path).unwrap().snapshots_per_file, Some(5));
    }

    #[test]
    fn a_config_that_sets_theme_stops_mdame() {
        // A key that config.toml no longer takes: the page chooses the theme.
        let dir = crate::workspace::tempdir();
        let path = dir.path().join("config.toml");
        fs::write(&path, "theme = \"dark\"\n").unwrap();
        assert!(load(&path).unwrap_err().contains("unknown field `theme`"));
    }

    #[test]
    fn unknown_config_key_is_an_error() {
        // A misspelled key.
        let dir = crate::workspace::tempdir();
        let path = dir.path().join("config.toml");
        fs::write(&path, "snapshot_per_file = 5\n").unwrap();
        let error = load(&path).unwrap_err();
        assert!(error.contains("unknown field `snapshot_per_file`"));
    }

    #[test]
    fn reads_the_keys() {
        let dir = crate::workspace::tempdir();
        let path = dir.path().join("config.toml");
        fs::write(&path, "[keys]\nedit = \"i\"\n").unwrap();
        let bindings = serde_json::to_value(load(&path).unwrap().bindings).unwrap();
        assert_eq!(bindings["edit"], serde_json::json!(["i"]));
        assert_eq!(bindings["search"], serde_json::json!(["s"]));
    }

    #[test]
    fn two_actions_on_one_key_stop_mdame() {
        let dir = crate::workspace::tempdir();
        let path = dir.path().join("config.toml");
        fs::write(&path, "[keys]\nsearch = \"e\"\n").unwrap();
        let error = load(&path).unwrap_err();
        assert!(error.starts_with(&path.display().to_string()), "{error}");
        assert!(error.contains("both edit and search"), "{error}");
    }

    #[test]
    fn bad_toml_names_the_file() {
        let dir = crate::workspace::tempdir();
        let path = dir.path().join("config.toml");
        fs::write(&path, "snapshots_per_file = \"many\"").unwrap();
        let error = load(&path).unwrap_err();
        assert!(error.starts_with(&path.display().to_string()));
    }

    #[test]
    fn xdg_dir_wins_unless_relative_or_empty() {
        let home = Some(PathBuf::from("/home/me"));
        let cases = [
            (Some("/xdg"), "/xdg/mdame"),
            (Some("relative"), "/home/me/.config/mdame"),
            (Some(""), "/home/me/.config/mdame"),
            (None, "/home/me/.config/mdame"),
        ];
        for (xdg, expected) in cases {
            let dir = app_dir(xdg.map(OsString::from), home.clone(), ".config");
            assert_eq!(dir, Some(PathBuf::from(expected)), "XDG value {xdg:?}");
        }
        assert_eq!(app_dir(None, None, ".config"), None);
    }
}
