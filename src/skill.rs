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
//! part of the skill. It writes through no link: a link where the skill's folder, a folder
//! in it or one of its files would be is refused before anything is written.

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use crate::files;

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
    /// A link (a symbolic link, or a junction on Windows) is where the skill's folder, a
    /// folder in it or one of its files would be. The skill is not written through a link,
    /// so that it cannot change a file outside its folder.
    Link {
        /// The link.
        path: PathBuf,
    },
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

/// What is at a path, looked at without following a link.
enum Present {
    Nothing,
    Folder,
    File,
    Link,
    /// A pipe, a device or another kind of file that is not a regular one.
    Other,
}

fn look(path: &Path) -> Result<Present, SkillError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            let kind = metadata.file_type();
            Ok(if kind.is_symlink() {
                Present::Link
            } else if kind.is_dir() {
                Present::Folder
            } else if kind.is_file() {
                Present::File
            } else {
                Present::Other
            })
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Present::Nothing),
        Err(error) => Err(SkillError::Io {
            path: path.to_path_buf(),
            error,
        }),
    }
}

/// The words that name the home folder in a shell: `$HOME` in PowerShell and in the shells
/// of macOS and Linux, `%USERPROFILE%` in the Windows Command Prompt.
const HOME_IN_A_SHELL: [&str; 2] = ["$HOME", "%USERPROFILE%"];

/// Refuses a folder that starts with one of [`HOME_IN_A_SHELL`] as it was typed: the shell
/// did not know the word, or it stood in single quotes. The skill would go into a folder of
/// that name in the current one, where no agent finds it. The answer has what to type
/// instead. A folder that is really called so can be named as `./$HOME`.
fn check_home(named: &Path) -> Result<(), SkillError> {
    let text = named.to_string_lossy();
    let (first, rest) = text.split_at(text.find(['/', '\\']).unwrap_or(text.len()));
    if !HOME_IN_A_SHELL
        .iter()
        .any(|word| first.eq_ignore_ascii_case(word))
    {
        return Ok(());
    }
    // Every shell takes `/` in a folder, and macOS and Linux nothing else.
    let rest = rest.replace('\\', "/");
    Err(SkillError::Io {
        path: named.to_path_buf(),
        error: io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "your shell did not put your home folder in the place of {first}. Nothing was \
                 written. In the Windows Command Prompt, type \"%USERPROFILE%{rest}\". In \
                 PowerShell, on macOS and on Linux, type \"$HOME{rest}\", with these double \
                 quotes"
            ),
        ),
    })
}

/// Writes the skill into `named` (see [`skill_folder`]).
///
/// Everything is checked before the first file is written: when one file of the skill is
/// there with other content and `replace` is false, nothing is written at all, and nothing
/// either when a link is where the skill's folder, a folder in it or one of its files
/// would be. A new file is made only where nothing is. With `replace`, a file is replaced
/// by a new one beside it that is renamed over it, never by writing into it.
pub fn write_skill(named: &Path, replace: bool) -> Result<Written, SkillError> {
    if named.starts_with("~") {
        return Err(SkillError::Tilde);
    }
    check_home(named)?;
    let folder = skill_folder(named);

    let mut report = Written {
        folder: folder.clone(),
        ..Written::default()
    };
    let mut to_write: Vec<(PathBuf, &[u8], bool)> = Vec::new();
    for (name, bytes) in EMBEDDED_SKILL {
        // The skill's folder, each folder below it on the way to the file, then the file.
        let mut path = folder.clone();
        let mut there = look(&path)?;
        let mut folder_missing = false;
        for part in name.split('/') {
            match there {
                Present::Link => return Err(SkillError::Link { path }),
                Present::File | Present::Other => {
                    // Systems answer differently when a file is where a folder must be.
                    return Err(SkillError::Io {
                        path,
                        error: io::Error::new(
                            io::ErrorKind::NotADirectory,
                            "it is a file, and the skill needs a folder of that name",
                        ),
                    });
                }
                Present::Nothing => {
                    folder_missing = true;
                    break;
                }
                Present::Folder => {
                    path.push(part);
                    there = look(&path)?;
                }
            }
        }
        if folder_missing {
            // A folder on the way is missing, so the file is too.
            report.written.push((*name).to_owned());
            to_write.push((path_of(&folder, name), bytes, false));
            continue;
        }
        match there {
            Present::Link => return Err(SkillError::Link { path }),
            Present::Nothing => {
                report.written.push((*name).to_owned());
                to_write.push((path, bytes, false));
            }
            Present::Folder | Present::Other => {
                return Err(SkillError::Io {
                    path,
                    error: io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "it is not a regular file, and the skill needs a file of that name",
                    ),
                })
            }
            Present::File => match fs::read(&path) {
                Ok(present) if present == *bytes => report.unchanged.push((*name).to_owned()),
                Ok(_) => {
                    report.replaced.push((*name).to_owned());
                    to_write.push((path, bytes, true));
                }
                Err(error) => return Err(SkillError::Io { path, error }),
            },
        }
    }
    if !replace && !report.replaced.is_empty() {
        return Err(SkillError::Differs {
            folder,
            files: report.replaced,
        });
    }

    for (path, bytes, is_there) in to_write {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| SkillError::Io {
                path: parent.to_path_buf(),
                error,
            })?;
        }
        let written = if is_there {
            files::replace(&path, |file| file.write_all(bytes)).map(|_| ())
        } else {
            files::create_new(&path).and_then(|mut file| file.write_all(bytes))
        };
        written.map_err(|error| SkillError::Io { path, error })?;
    }

    collect_others(&folder, "", &mut report.left_alone);
    report.left_alone.sort();
    Ok(report)
}

/// The path of the skill's file `name` in `folder`.
fn path_of(folder: &Path, name: &str) -> PathBuf {
    name.split('/')
        .fold(folder.to_path_buf(), |path, part| path.join(part))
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
