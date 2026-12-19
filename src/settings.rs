// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! What `sc-blackbox-mcp setup` remembers between runs. Never a passphrase.
//!
//! Three things are kept, in one small JSON file in the user's own settings folder:
//!
//! - whether the person chose to let the server take the passphrase from the game's own
//!   profile ([`Settings::passphrase_from_game`]);
//! - the game's folder, where `setup` found that profile or where the person said it is
//!   ([`Settings::game_folder`]);
//! - whether the person switched the daily version check off
//!   ([`Settings::version_check_off`], `setup --version-check off`).
//!
//! The server reads the file each time it connects to a game, so a `setup` run while the
//! server is up takes effect at the next connection. The version check reads it when the
//! server starts.
//!
//! Beside it the version check keeps its own small record, `version-check.json`
//! ([`crate::version::RecordFile`]).
//!
//! Where the file is:
//!
//! | System  | File                                                              |
//! |---------|-------------------------------------------------------------------|
//! | Windows | `%APPDATA%\sc-blackbox-mcp\settings.json`                         |
//! | macOS   | `~/Library/Application Support/sc-blackbox-mcp/settings.json`     |
//! | Linux   | `~/.config/sc-blackbox-mcp/settings.json`                         |
//!
//! Only `APPDATA` (Windows) and `HOME` (elsewhere) are read to find it. Those two are among
//! the few variables an MCP client hands to a server it starts, so `setup` in a terminal
//! and the server under an MCP client look at the same file.

use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

/// The folder and file name of the settings, below the user's settings folder.
const FOLDER: &str = "sc-blackbox-mcp";
const FILE: &str = "settings.json";

/// What the file says to somebody who opens it.
const ABOUT: &str =
    "Written by `sc-blackbox-mcp setup`. It holds no passphrase. `sc-blackbox-mcp setup --forget` removes it.";

/// The choices `setup` keeps.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    /// The person answered yes to "use the game's own passphrase from now on": the server
    /// reads the passphrase from the game's profile each time it connects.
    pub passphrase_from_game: bool,
    /// The game's folder: where `setup` found the profile, or the folder the person named.
    pub game_folder: Option<PathBuf>,
    /// The person switched the daily version check off with `setup --version-check off`.
    pub version_check_off: bool,
}

impl Settings {
    /// Whether there is anything to keep.
    pub fn is_empty(&self) -> bool {
        !self.passphrase_from_game && self.game_folder.is_none() && !self.version_check_off
    }

    /// These settings without the choice about the game's profile: what is left when that
    /// choice is taken back.
    pub fn without_profile(&self) -> Settings {
        Settings {
            passphrase_from_game: false,
            game_folder: None,
            version_check_off: self.version_check_off,
        }
    }
}

/// The file as it is written.
#[derive(Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    about: String,
    #[serde(default)]
    passphrase_from_game: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    game_folder: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    version_check_off: bool,
}

fn is_false(value: &bool) -> bool {
    !value
}

/// Why the settings could not be read or written. The text says what to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsError(pub String);

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SettingsError {}

/// The settings file. The program uses the one in the user's settings folder; tests use
/// one in a temporary folder.
#[derive(Debug, Clone)]
pub struct SettingsFile {
    place: Result<PathBuf, String>,
}

impl SettingsFile {
    /// The settings file at `path`.
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self {
            place: Ok(path.into()),
        }
    }

    /// No settings file: nothing is ever chosen, and saving says why it cannot be done.
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            place: Err(reason.into()),
        }
    }

    /// The settings file of the user who runs the program.
    pub fn for_this_user() -> Self {
        let folder = if cfg!(windows) {
            std::env::var_os("APPDATA")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
                .ok_or("the environment variable APPDATA is not set")
        } else {
            std::env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(|home| {
                    let home = PathBuf::from(home);
                    if cfg!(target_os = "macos") {
                        home.join("Library").join("Application Support")
                    } else {
                        home.join(".config")
                    }
                })
                .ok_or("the environment variable HOME is not set")
        };
        match folder {
            Ok(folder) => Self::at(folder.join(FOLDER).join(FILE)),
            Err(reason) => Self::unavailable(format!(
                "there is no folder to keep the choice in: {reason}"
            )),
        }
    }

    /// Where the file is, when there is a place for it.
    pub fn path(&self) -> Option<&Path> {
        self.place.as_deref().ok()
    }

    /// The file's place in words, for messages.
    pub fn describe(&self) -> String {
        match &self.place {
            Ok(path) => path.display().to_string(),
            Err(_) => "no settings file".to_owned(),
        }
    }

    /// Reads the settings. A file that is not there means nothing was chosen.
    pub fn load(&self) -> Result<Settings, SettingsError> {
        let Ok(path) = &self.place else {
            return Ok(Settings::default());
        };
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Settings::default()),
            Err(error) => {
                return Err(SettingsError(format!(
                "the settings file {} could not be read ({}). Run `sc-blackbox-mcp setup` again.",
                path.display(),
                error.kind()
            )))
            }
        };
        let stored: Stored = serde_json::from_str(&text).map_err(|error| {
            SettingsError(format!(
                "the settings file {} is not what `sc-blackbox-mcp setup` wrote (line {}). Run `sc-blackbox-mcp setup --forget`, then `sc-blackbox-mcp setup`.",
                path.display(),
                error.line()
            ))
        })?;
        Ok(Settings {
            passphrase_from_game: stored.passphrase_from_game,
            game_folder: stored
                .game_folder
                .filter(|folder| !folder.trim().is_empty())
                .map(PathBuf::from),
            version_check_off: stored.version_check_off,
        })
    }

    /// Writes the settings, replacing the file. Empty settings remove it.
    pub fn save(&self, settings: &Settings) -> Result<(), SettingsError> {
        let path = self
            .place
            .as_ref()
            .map_err(|reason| SettingsError(format!("the choice cannot be kept: {reason}")))?;
        if settings.is_empty() {
            return self.remove().map(|_| ());
        }
        let game_folder = match &settings.game_folder {
            None => None,
            Some(folder) => Some(
                folder
                    .to_str()
                    .ok_or_else(|| {
                        SettingsError(
                            "the game's folder has a name that cannot be written as text, so the choice cannot be kept"
                                .to_owned(),
                        )
                    })?
                    .to_owned(),
            ),
        };
        let stored = Stored {
            about: ABOUT.to_owned(),
            passphrase_from_game: settings.passphrase_from_game,
            game_folder,
            version_check_off: settings.version_check_off,
        };
        let mut text = serde_json::to_string_pretty(&stored).map_err(|error| {
            SettingsError(format!("the settings could not be written: {error}"))
        })?;
        text.push('\n');
        let failed = |error: io::Error| {
            SettingsError(format!(
                "the settings file {} could not be written ({})",
                path.display(),
                error.kind()
            ))
        };
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(failed)?;
        }
        // Written beside the file and then moved over it, so that a reader never sees half
        // a file.
        let beside = path.with_extension("json.new");
        fs::write(&beside, text).map_err(failed)?;
        fs::rename(&beside, path).map_err(|error| {
            let _ = fs::remove_file(&beside);
            failed(error)
        })
    }

    /// Removes the file. Returns whether there was one.
    pub fn remove(&self) -> Result<bool, SettingsError> {
        let Ok(path) = &self.place else {
            return Ok(false);
        };
        match fs::remove_file(path) {
            Ok(()) => {
                // The folder goes too when nothing else is in it.
                if let Some(folder) = path.parent() {
                    let _ = fs::remove_dir(folder);
                }
                Ok(true)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(SettingsError(format!(
                "the settings file {} could not be removed ({})",
                path.display(),
                error.kind()
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch() -> (tempfile::TempDir, SettingsFile) {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let file = SettingsFile::at(folder.path().join("made-up").join(FILE));
        (folder, file)
    }

    #[test]
    fn nothing_is_chosen_until_something_is_saved() {
        let (_folder, file) = scratch();
        assert_eq!(file.load(), Ok(Settings::default()));
        assert_eq!(file.remove(), Ok(false));
    }

    #[test]
    fn what_is_saved_is_read_back_and_holds_no_field_for_a_passphrase() {
        let (_folder, file) = scratch();
        let settings = Settings {
            passphrase_from_game: true,
            game_folder: Some(PathBuf::from("/made-up/StarCitizen/LIVE")),
            ..Settings::default()
        };
        file.save(&settings).expect("saved");
        assert_eq!(file.load(), Ok(settings));

        let text = fs::read_to_string(file.path().expect("a path")).expect("readable");
        let written: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        let mut keys: Vec<&str> = written
            .as_object()
            .expect("an object")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, ["about", "game_folder", "passphrase_from_game"]);
        assert!(text.contains("It holds no passphrase"));
    }

    #[test]
    fn the_version_check_choice_is_kept_and_survives_taking_back_the_profile() {
        let (_folder, file) = scratch();
        let settings = Settings {
            passphrase_from_game: true,
            game_folder: Some(PathBuf::from("/made-up/StarCitizen/LIVE")),
            version_check_off: true,
        };
        file.save(&settings).expect("saved");
        assert_eq!(file.load(), Ok(settings.clone()));
        let text = fs::read_to_string(file.path().expect("a path")).expect("readable");
        assert!(text.contains("\"version_check_off\": true"), "{text}");
        let left = settings.without_profile();
        assert_eq!(
            left,
            Settings {
                version_check_off: true,
                ..Settings::default()
            }
        );
        assert!(!left.is_empty(), "the choice alone keeps the file");
        file.save(&left).expect("saved");
        assert_eq!(file.load(), Ok(left));
    }

    #[test]
    fn empty_settings_and_remove_leave_no_file() {
        let (folder, file) = scratch();
        file.save(&Settings {
            passphrase_from_game: true,
            game_folder: None,
            ..Settings::default()
        })
        .expect("saved");
        assert!(file.path().expect("a path").is_file());
        file.save(&Settings::default()).expect("saved");
        assert!(!file.path().expect("a path").exists());
        assert!(
            !folder.path().join("made-up").exists(),
            "the empty folder goes too"
        );

        file.save(&Settings {
            passphrase_from_game: true,
            game_folder: None,
            ..Settings::default()
        })
        .expect("saved");
        assert_eq!(file.remove(), Ok(true));
        assert_eq!(file.remove(), Ok(false));
    }

    #[test]
    fn a_file_somebody_else_wrote_is_an_error_that_says_what_to_do() {
        let (_folder, file) = scratch();
        let path = file.path().expect("a path").to_path_buf();
        fs::create_dir_all(path.parent().expect("a folder")).expect("created");
        fs::write(&path, "not json").expect("written");
        let error = file.load().expect_err("not readable as settings");
        assert!(
            error.0.contains("sc-blackbox-mcp setup --forget"),
            "{error}"
        );
    }

    #[test]
    fn without_a_place_nothing_is_chosen_and_saving_says_why() {
        let file = SettingsFile::unavailable("there is no folder to keep the choice in: test");
        assert_eq!(file.load(), Ok(Settings::default()));
        assert_eq!(file.remove(), Ok(false));
        let error = file
            .save(&Settings {
                passphrase_from_game: true,
                game_folder: None,
                ..Settings::default()
            })
            .expect_err("nowhere to save");
        assert!(error.0.contains("there is no folder"), "{error}");
        assert!(file.path().is_none());
        assert_eq!(file.describe(), "no settings file");
    }

    #[test]
    fn a_save_that_cannot_replace_the_file_leaves_nothing_half_written() {
        let (_folder, file) = scratch();
        let path = file.path().expect("a path").to_path_buf();
        // A folder in the file's place: the new text is written beside it, and the move
        // over it fails.
        fs::create_dir_all(&path).expect("a folder where the file belongs");
        let error = file
            .save(&Settings {
                passphrase_from_game: true,
                game_folder: None,
                ..Settings::default()
            })
            .expect_err("the folder is in the way");
        assert!(
            error.0.starts_with("the settings file ") && error.0.contains("could not be written"),
            "{error}"
        );
        assert!(
            !path.with_extension("json.new").exists(),
            "the text written beside it is removed"
        );
        let error = file.load().expect_err("a folder is not a settings file");
        assert!(error.0.contains("could not be read"), "{error}");
        assert!(
            error.0.ends_with("Run `sc-blackbox-mcp setup` again."),
            "{error}"
        );
        let error = file
            .remove()
            .expect_err("a folder is not removed as a file");
        assert!(error.0.contains("could not be removed"), "{error}");
        assert!(path.is_dir(), "nothing of the folder was touched");
    }
}
