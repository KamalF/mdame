//! The `[keys]` table of `config.toml`: the keys of the page's actions.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The actions, in the order of the shortcut help, with their default keys.
const DEFAULTS: [(&str, &[&str]); 8] = [
    ("edit", &["e"]),
    ("revisions", &["h", "r"]),
    ("new_file", &["n"]),
    ("quote", &["q"]),
    ("search", &["s"]),
    ("filter", &["/"]),
    ("sidebar", &["b"]),
    ("help", &["?"]),
];

/// A key, or a list of keys. Without `expecting`, a value of another type
/// gives an error that names this type.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(
    untagged,
    expecting = "give a key, such as \"e\", or a list of keys, such as [\"h\", \"r\"]"
)]
pub enum KeyList {
    One(String),
    Many(Vec<String>),
}

/// The table as `config.toml` gives it: action names to keys.
#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct Keys(BTreeMap<String, KeyList>);

/// The keys of each action, the defaults where the table sets none.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Bindings(BTreeMap<&'static str, Vec<String>>);

impl Default for Bindings {
    fn default() -> Bindings {
        let map = DEFAULTS.iter().map(|(action, keys)| {
            let keys = keys.iter().map(|key| key.to_string()).collect();
            (*action, keys)
        });
        Bindings(map.collect())
    }
}

impl Keys {
    /// The keys of each action. A misspelled action, two actions on one
    /// key, or a key that is not one character, give an error: the page
    /// could not tell which action a key press means. So does a key listed
    /// twice, which the check of two actions would name as one action twice.
    pub fn bindings(&self) -> Result<Bindings, String> {
        let mut bindings = Bindings::default();
        for (action, set) in &self.0 {
            let Some(keys) = bindings.0.get_mut(action.as_str()) else {
                let actions: Vec<&str> = DEFAULTS.iter().map(|(action, _)| *action).collect();
                return Err(format!(
                    "keys.{action}: no such action: use one of {}",
                    actions.join(", ")
                ));
            };
            match set {
                KeyList::One(key) => *keys = vec![key.clone()],
                KeyList::Many(list) => keys.clone_from(list),
            }
            if keys.is_empty() {
                return Err(format!("keys.{action}: give at least one key"));
            }
            if let Some(key) = keys.iter().find(|key| !is_key(key)) {
                return Err(format!(
                    "keys.{action}: {key:?} is not one character: give a letter, a digit or a sign, such as \"e\" or \"/\""
                ));
            }
            let mut listed = keys.iter().enumerate();
            if let Some((_, key)) = listed.find(|(index, key)| keys[..*index].contains(key)) {
                return Err(format!(
                    "keys.{action}: {key:?} is listed twice: list it once"
                ));
            }
        }
        let mut owners: BTreeMap<&str, &str> = BTreeMap::new();
        for (action, keys) in &bindings.0 {
            for key in keys {
                if let Some(other) = owners.insert(key, action) {
                    return Err(format!(
                        "keys: {key:?} is the key of both {other} and {action}: give one of them another key"
                    ));
                }
            }
        }
        Ok(bindings)
    }
}

/// One character that a key press types: not a space, which scrolls the
/// page, and not a control character.
fn is_key(key: &str) -> bool {
    let mut chars = key.chars();
    matches!((chars.next(), chars.next()), (Some(c), None) if !c.is_whitespace() && !c.is_control())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bindings(toml: &str) -> Result<Bindings, String> {
        toml::from_str::<Keys>(toml).unwrap().bindings()
    }

    fn keys_of(bindings: &Bindings, action: &str) -> Vec<String> {
        bindings.0[action].clone()
    }

    #[test]
    fn an_empty_table_gives_the_defaults() {
        let defaults = bindings("").unwrap();
        assert_eq!(defaults, Bindings::default());
        assert_eq!(keys_of(&defaults, "revisions"), ["h", "r"]);
        assert_eq!(defaults.0.len(), DEFAULTS.len());
    }

    #[test]
    fn a_key_or_a_list_replaces_the_defaults_of_its_action() {
        let set = bindings("edit = \"i\"\nrevisions = [\"v\"]\n").unwrap();
        assert_eq!(keys_of(&set, "edit"), ["i"]);
        assert_eq!(keys_of(&set, "revisions"), ["v"]);
        assert_eq!(keys_of(&set, "search"), ["s"]);
    }

    #[test]
    fn a_key_freed_by_its_action_can_go_to_another() {
        let set = bindings("edit = \"i\"\nsearch = \"e\"\n").unwrap();
        assert_eq!(keys_of(&set, "search"), ["e"]);
    }

    #[test]
    fn two_actions_on_one_key_are_refused() {
        let error = bindings("search = \"e\"\n").unwrap_err();
        assert_eq!(
            error,
            "keys: \"e\" is the key of both edit and search: give one of them another key"
        );
    }

    #[test]
    fn a_key_listed_twice_for_one_action_is_refused() {
        let error = bindings("quote = [\"x\", \"x\"]\n").unwrap_err();
        assert_eq!(error, "keys.quote: \"x\" is listed twice: list it once");
    }

    #[test]
    fn a_key_must_be_one_character() {
        for bad in ["\"\"", "\"ab\"", "\" \"", "\"\\t\"", "[]"] {
            let error = bindings(&format!("edit = {bad}\n")).unwrap_err();
            assert!(error.starts_with("keys.edit: "), "{bad}: {error}");
        }
        assert!(bindings("edit = \"é\"\n").is_ok());
        assert!(bindings("edit = \"E\"\n").is_ok());
    }

    #[test]
    fn a_value_of_the_wrong_type_says_what_to_give() {
        for bad in ["1", "[\"a\", 2]", "true", "{ key = \"e\" }"] {
            let error = toml::from_str::<Keys>(&format!("edit = {bad}\n"))
                .unwrap_err()
                .to_string();
            assert!(
                error.contains(
                    "give a key, such as \"e\", or a list of keys, such as [\"h\", \"r\"]"
                ) && !error.contains("KeyList"),
                "{bad}: {error}"
            );
        }
    }

    #[test]
    fn a_misspelled_action_is_refused() {
        let error = bindings("serach = \"s\"\n").unwrap_err();
        assert!(
            error.starts_with("keys.serach: no such action: use one of edit, "),
            "{error}"
        );
    }
}
