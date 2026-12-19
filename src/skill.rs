// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The skill that travels inside the program, and the command that writes it out.
//!
//! A skill is a folder of instructions an agent reads when a task calls for it. This
//! project's skill is the folder `skills/sc-blackbox` of the repository, in the open Agent
//! Skills format. `build.rs` embeds every file of it, so one program carries the server and
//! the instructions for using it, and the two cannot be of different versions.
//!
//! [`write_skill`] writes the folder to a place the person names. It never changes a file
//! that holds something else unless it is told to, and it never touches a file that is not
//! part of the skill.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

include!(concat!(env!("OUT_DIR"), "/skill.rs"));

/// The skill's name. The Agent Skills format wants the skill's folder to carry it.
pub const SKILL_NAME: &str = "sc-blackbox";

/// What [`write_skill`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Written {
    /// The skill's own folder: the one that now holds `SKILL.md`.
    pub folder: PathBuf,
    /// Files that were not there and are now.
    pub written: Vec<String>,
    /// Files that held something else and were replaced, because that was asked for.
    pub replaced: Vec<String>,
    /// Files that were already the same.
    pub unchanged: Vec<String>,
    /// Files in the folder that are not part of the skill. They are never touched.
    pub left_alone: Vec<String>,
}

/// Why [`write_skill`] wrote nothing.
#[derive(Debug)]
pub enum SkillError {
    /// The shell did not expand `~`, so the path names no real place.
    Tilde,
    /// Files of the skill are there with other content, and replacing was not asked for.
    Differs {
        /// The skill's own folder.
        folder: PathBuf,
        /// The files that differ, as paths inside the folder.
        files: Vec<String>,
    },
    /// The system refused to read or write.
    Io {
        /// The file or folder it refused.
        path: PathBuf,
        /// What the system said.
        error: io::Error,
    },
}

/// The paths of the skill's files inside its folder, with `/` between the parts.
pub fn skill_files() -> impl Iterator<Item = &'static str> {
    EMBEDDED_SKILL.iter().map(|(path, _)| *path)
}

/// The text of one file of the skill, by its path inside the folder.
pub fn skill_file(path: &str) -> Option<&'static [u8]> {
    EMBEDDED_SKILL
        .iter()
        .find(|(name, _)| *name == path)
        .map(|(_, bytes)| *bytes)
}

/// The skill's own folder for the folder a person named: `named/sc-blackbox`, or `named`
/// itself when it is already called `sc-blackbox`.
pub fn skill_folder(named: &Path) -> PathBuf {
    if named.file_name().is_some_and(|name| name == SKILL_NAME) {
        named.to_path_buf()
    } else {
        named.join(SKILL_NAME)
    }
}

/// Writes the skill into `named` (see [`skill_folder`]).
///
/// Everything is checked before the first file is written: when one file of the skill is
/// there with other content and `replace` is false, nothing is written at all.
pub fn write_skill(named: &Path, replace: bool) -> Result<Written, SkillError> {
    if named.starts_with("~") {
        return Err(SkillError::Tilde);
    }
    let folder = skill_folder(named);

    let mut report = Written {
        folder: folder.clone(),
        ..Written::default()
    };
    let mut to_write: Vec<(&str, PathBuf, &[u8])> = Vec::new();
    for (name, bytes) in EMBEDDED_SKILL {
        let path = name
            .split('/')
            .fold(folder.clone(), |path, part| path.join(part));
        // Systems answer differently when a file is where a folder must be, so look first.
        if let Some(in_the_way) = path
            .ancestors()
            .skip(1)
            .take_while(|ancestor| ancestor.starts_with(&folder))
            .find(|ancestor| ancestor.is_file())
        {
            return Err(SkillError::Io {
                path: in_the_way.to_path_buf(),
                error: io::Error::new(
                    io::ErrorKind::NotADirectory,
                    "it is a file, and the skill needs a folder of that name",
                ),
            });
        }
        match fs::read(&path) {
            Ok(present) if present == *bytes => report.unchanged.push((*name).to_owned()),
            Ok(_) => {
                report.replaced.push((*name).to_owned());
                to_write.push((name, path, bytes));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                report.written.push((*name).to_owned());
                to_write.push((name, path, bytes));
            }
            Err(error) => return Err(SkillError::Io { path, error }),
        }
    }
    if !replace && !report.replaced.is_empty() {
        return Err(SkillError::Differs {
            folder,
            files: report.replaced,
        });
    }

    for (_, path, bytes) in to_write {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| SkillError::Io {
                path: parent.to_path_buf(),
                error,
            })?;
        }
        fs::write(&path, bytes).map_err(|error| SkillError::Io { path, error })?;
    }

    collect_others(&folder, "", &mut report.left_alone);
    report.left_alone.sort();
    Ok(report)
}

/// Adds every file below `folder` that is not part of the skill.
fn collect_others(folder: &Path, prefix: &str, others: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            collect_others(&entry.path(), &format!("{name}/"), others);
        } else if skill_file(&name).is_none() {
            others.push(name);
        }
    }
}
