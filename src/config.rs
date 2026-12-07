use std::ffi::OsString;
use std::fs::{self, Permissions};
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

pub fn state_dir() -> Option<PathBuf> {
    app_dir(
        std::env::var_os("XDG_STATE_HOME"),
        std::env::home_dir(),
        ".local/state",
    )
}

/// Makes `dir`, and each missing folder on the way to it, a folder that
/// only its owner can enter, as `make_private` does.
pub fn private_folder(dir: &Path) -> Result<(), String> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .map_err(|error| format!("{}: {}", dir.display(), io_message(&error)))?;
    make_private(dir)
}

/// Makes `dir` a folder that only its owner can enter, even if it was not,
/// then checks it: a file system that ignores chmod keeps the mode that it
/// had.
pub fn make_private(dir: &Path) -> Result<(), String> {
    let failed = |error: io::Error| format!("{}: {}", dir.display(), io_message(&error));
    fs::set_permissions(dir, Permissions::from_mode(0o700)).map_err(failed)?;
    if fs::metadata(dir).map_err(failed)?.mode() & 0o077 != 0 {
        let shown = dir.display();
        return Err(format!(
            "others can still enter {shown} after chmod 700: set XDG_STATE_HOME to a folder on a disk that keeps the rights of files"
        ));
    }
    Ok(())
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
