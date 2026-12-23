// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The game's actions as CIG publishes them.
//!
//! The SDK names a few actions and has no list of them. CIG's Stream Deck plugin, StarDeck,
//! has one: its file `actions.toml`, "A snapshot of the game's triggerable-action list".
//! This module reads the unchanged copy of it in `sdk/stardeck-<tag>/`. Only the game's own
//! answer to `ListTriggerableActions` says what a game accepts.

use std::sync::LazyLock;

/// The release of StarDeck that the list was copied from.
pub const STARDECK_RELEASE: &str = "v1.0.1";

const ACTIONS_TOML: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/sdk/stardeck-v1.0.1/actions.toml"
));

/// One action of CIG's list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedAction {
    /// Its name, as `TriggerGameAction` takes it.
    pub name: &'static str,
    /// The category the game lists it under.
    pub category: &'static str,
    /// Whether it can be held.
    pub holdable: bool,
}

static ACTIONS: LazyLock<Vec<PublishedAction>> =
    LazyLock::new(|| read(ACTIONS_TOML).expect("tests read the same file"));

/// CIG's list, in its own order.
pub fn published_actions() -> &'static [PublishedAction] {
    &ACTIONS
}

/// Reads the list. The file uses a small part of TOML: comments, `[[action]]`, and lines
/// with one name and one value. Anything else is an error, so that a new release of the
/// file with more in it is noticed.
fn read(text: &'static str) -> Result<Vec<PublishedAction>, String> {
    let mut actions: Vec<PublishedAction> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        let wrong = |what: &str| format!("line {}: {what}: {line}", index + 1);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "[[action]]" {
            actions.push(PublishedAction {
                name: "",
                category: "",
                holdable: false,
            });
            continue;
        }
        let action = actions
            .last_mut()
            .ok_or_else(|| wrong("before the first action"))?;
        let (key, value) = line
            .split_once('=')
            .map(|(key, value)| (key.trim(), value.trim()))
            .ok_or_else(|| wrong("not a name and a value"))?;
        let quoted = || {
            value
                .strip_prefix('"')
                .and_then(|rest| rest.strip_suffix('"'))
                .filter(|inner| !inner.is_empty() && !inner.contains(['"', '\\']))
                .ok_or_else(|| wrong("not a text in quotes"))
        };
        match key {
            "name" => action.name = quoted()?,
            "category" => action.category = quoted()?,
            "holdable" => {
                action.holdable = value.parse().map_err(|_| wrong("not true or false"))?;
            }
            _ => return Err(wrong("a name this program does not know")),
        }
    }
    match actions
        .iter()
        .find(|action| action.name.is_empty() || action.category.is_empty())
    {
        Some(action) => Err(format!(
            "an action without its name or category: {action:?}"
        )),
        None => Ok(actions),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cigs_list_is_read_whole() {
        let actions = read(ACTIONS_TOML).expect("the copy is readable");
        assert_eq!(actions.len(), ACTIONS_TOML.matches("\n[[action]]").count());
        let mut names: Vec<&str> = actions.iter().map(|action| action.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), actions.len(), "no name is there twice");
        assert_eq!(
            actions.iter().filter(|action| action.holdable).count(),
            ACTIONS_TOML.matches("\nholdable = true").count()
        );
        assert!(ACTIONS_TOML.contains("snapshot of the game's triggerable-action list"));
        assert!(
            concat!(env!("CARGO_MANIFEST_DIR"), "/sdk/stardeck-v1.0.1").ends_with(STARDECK_RELEASE)
        );
    }

    #[test]
    fn a_list_with_more_in_it_is_noticed() {
        for (text, what) in [
            ("name = \"a\"", "before the first action"),
            ("[[action]]\nname = \"a\"", "without its name or category"),
            ("[[action]]\nname = a", "not a text in quotes"),
            ("[[action]]\nholdable = 1", "not true or false"),
            ("[[action]]\nseat = \"pilot\"", "does not know"),
            ("[[action]]\n[other]", "not a name and a value"),
        ] {
            let error = read(text).expect_err(text);
            assert!(error.contains(what), "{text}: {error}");
        }
    }
}
