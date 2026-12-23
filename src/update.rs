// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! `sc-blackbox-mcp update`: puts the newest release of this program in its own place. It
//! runs only when it is typed, by the person or by their agent after the person said yes.
//! Nothing starts it by itself.
//!
//! 1. It asks GitHub for the newest release of this repository
//!    ([`LATEST_RELEASE`]).
//! 2. It downloads that release's `SHA256SUMS` and the archive for this system, named as
//!    `.github/workflows/release.yml` names them ([`archive_for`]), over https through
//!    [`crate::web`].
//! 3. It refuses unless the archive's SHA-256 is the one in `SHA256SUMS`.
//! 4. It takes the program out of the archive, writes it beside this one and checks that
//!    it starts and prints the new version. Until then nothing was changed.
//! 5. It puts the new program in this one's place ([`put_in_place`]). On Windows a program
//!    that runs cannot be replaced, but it can be renamed: this one is renamed to
//!    `sc-blackbox-mcp.old.exe` first, and the next start of the server or of `update`
//!    removes that file.
//! 6. It lets the new program write its skill again into each skills folder of
//!    [`SKILLS_FOLDERS`] that holds an unchanged copy of this version's skill, as
//!    `sc-blackbox-mcp skill FOLDER --replace` does. A copy with changes is left alone,
//!    and the person is given the line that replaces it. A copy that several folders share
//!    through a link is written once, and none is written through a link.
//!
//! A program that cargo built from source is not replaced ([`built_from_source`]): the
//! person is told the `git pull` and `cargo install` steps instead.

use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
    time::Duration,
};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::{
    cli::Terminal,
    skill::{skill_file, skill_files, skill_folder, SKILL_NAME},
    version::{day_of_text, Version},
    web::{no_window, Fetch, FetchError, Limits},
};

/// The repository whose releases are this program's.
pub const REPOSITORY: &str = "eugenebednik/sc-blackbox-mcp";

/// GitHub's answer about the newest release. Drafts and versions before a release are
/// never this one.
pub const LATEST_RELEASE: &str =
    "https://api.github.com/repos/eugenebednik/sc-blackbox-mcp/releases/latest";

/// Where a person reads how to update by hand.
pub const BY_HAND: &str =
    "https://github.com/eugenebednik/sc-blackbox-mcp/blob/main/docs/install.md#update";

/// The page that says how the skill is uploaded into Claude Desktop.
const CLAUDE_DESKTOP: &str =
    "https://github.com/eugenebednik/sc-blackbox-mcp/blob/main/docs/agents/claude-desktop.md";

/// Where a problem is reported.
const ISSUES: &str = "https://github.com/eugenebednik/sc-blackbox-mcp/issues";

/// The skills folders, below the home folder, that the pages in `docs/agents/` name, and
/// the one of Kiro. A test compares them with the pages.
pub const SKILLS_FOLDERS: [&str; 8] = [
    ".agents/skills",
    ".claude/skills",
    ".cline/skills",
    ".copilot/skills",
    ".gemini/config/skills",
    ".gemini/skills",
    ".junie/skills",
    ".kiro/skills",
];

/// The largest archive that is downloaded, and the largest program taken out of it.
const ARCHIVE_LIMIT: u64 = 100 * 1024 * 1024;
const PROGRAM_LIMIT: u64 = 256 * 1024 * 1024;

/// The archive of a release for the system this program was built for.
pub fn archive_for(target: &str) -> Option<&'static str> {
    match target {
        "x86_64-pc-windows-msvc" => Some("sc-blackbox-mcp-windows-x86_64.zip"),
        "aarch64-apple-darwin" => Some("sc-blackbox-mcp-macos-arm64.tar.gz"),
        "x86_64-apple-darwin" => Some("sc-blackbox-mcp-macos-x86_64.tar.gz"),
        // The release's Linux program is built for musl and runs on any x86_64 Linux.
        "x86_64-unknown-linux-musl" | "x86_64-unknown-linux-gnu" => {
            Some("sc-blackbox-mcp-linux-x86_64.tar.gz")
        }
        _ => None,
    }
}

/// The program's name inside an archive: with `.exe` in the one for Windows.
fn program_in(archive: &str) -> &'static str {
    if archive.ends_with(".zip") {
        "sc-blackbox-mcp.exe"
    } else {
        "sc-blackbox-mcp"
    }
}

/// The address of one file of the release with this tag.
fn download(tag: &str, name: &str) -> String {
    format!("https://github.com/{REPOSITORY}/releases/download/{tag}/{name}")
}

/// Whether cargo built the program at `program` from source: it is in a `target` folder
/// of a build, or in a folder where cargo keeps what it builds (cargo's lock file
/// `.cargo-lock` is in it), or cargo installed it (`cargo install` keeps a list of what it installed
/// beside the `bin` folder).
pub fn built_from_source(program: &Path) -> bool {
    let Some(folder) = program.parent() else {
        return false;
    };
    let name_of = |path: Option<&Path>| {
        path.and_then(Path::file_name)
            .and_then(|name| name.to_str())
            .map(str::to_owned)
    };
    let profile = name_of(Some(folder));
    let in_a_build = (matches!(profile.as_deref(), Some("debug" | "release"))
        && (name_of(folder.parent()).as_deref() == Some("target")
            || name_of(folder.parent().and_then(Path::parent)).as_deref() == Some("target")))
        || folder.join(".cargo-lock").is_file();
    let installed_by_cargo = profile.as_deref() == Some("bin")
        && folder.parent().is_some_and(|root| {
            [".crates2.json", ".crates.toml"].iter().any(|list| {
                fs::read_to_string(root.join(list))
                    .is_ok_and(|text| text.contains("\"sc-blackbox-mcp "))
            })
        });
    in_a_build || installed_by_cargo
}

/// The checksum that `SHA256SUMS` gives for `name`, in lower case.
pub fn checksum_in(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (sum, file) = line.trim().split_once(char::is_whitespace)?;
        let file = file.trim_start();
        let file = file.strip_prefix('*').unwrap_or(file);
        (file == name && sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| sum.to_ascii_lowercase())
    })
}

/// The SHA-256 of `bytes`, in lower-case hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The program, taken out of a release archive of this name.
pub fn take_out(archive: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
    let name = program_in(archive);
    if archive.ends_with(".zip") {
        zip_entry(bytes, name)
    } else if archive.ends_with(".tar.gz") {
        let mut tar = Vec::new();
        flate2::read::GzDecoder::new(bytes)
            .take(PROGRAM_LIMIT * 2)
            .read_to_end(&mut tar)
            .map_err(|error| format!("the archive could not be unpacked ({error})"))?;
        tar_entry(&tar, name)
    } else {
        Err(format!("{archive} is not an archive this program reads"))
    }
}

/// The file `name` of a tar archive (POSIX ustar, pax or GNU), as it is.
pub fn tar_entry(tar: &[u8], name: &str) -> Result<Vec<u8>, String> {
    let broken = || "the archive is not a whole tar archive".to_owned();
    let mut offset = 0;
    // A long name comes in an entry of its own before the file (GNU and pax).
    let mut next_name: Option<String> = None;
    while offset + 512 <= tar.len() {
        let header = &tar[offset..offset + 512];
        if header.iter().all(|byte| *byte == 0) {
            break;
        }
        let size = tar_size(&header[124..136]).ok_or_else(broken)?;
        let start = offset + 512;
        let end = start
            .checked_add(size)
            .filter(|end| *end <= tar.len())
            .ok_or_else(broken)?;
        let data = &tar[start..end];
        let kind = header[156];
        let field = |range: std::ops::Range<usize>| {
            let bytes = &header[range];
            let length = bytes
                .iter()
                .position(|byte| *byte == 0)
                .unwrap_or(bytes.len());
            String::from_utf8_lossy(&bytes[..length]).into_owned()
        };
        match kind {
            b'L' => next_name = Some(field_text(data)),
            b'x' => {
                if let Some(path) = pax_path(data) {
                    next_name = Some(path);
                }
            }
            b'0' | b'\0' | b'7' => {
                let entry = next_name.take().unwrap_or_else(|| {
                    // POSIX ustar ("ustar\0") has a prefix of the name; GNU tar's own
                    // format ("ustar  ") keeps other fields there.
                    let prefix = if &header[257..263] == b"ustar\0" {
                        field(345..500)
                    } else {
                        String::new()
                    };
                    if prefix.is_empty() {
                        field(0..100)
                    } else {
                        format!("{prefix}/{}", field(0..100))
                    }
                });
                if entry.strip_prefix("./").unwrap_or(&entry) == name {
                    return Ok(data.to_vec());
                }
            }
            _ => next_name = None,
        }
        offset = start + size.div_ceil(512) * 512;
    }
    Err(format!("the archive holds no file named {name}"))
}

/// The size field of a tar header: octal digits, or a number in base 256 when its first
/// byte has the high bit set.
fn tar_size(field: &[u8]) -> Option<usize> {
    if field[0] & 0x80 != 0 {
        let mut size: u64 = u64::from(field[0] & 0x7f);
        for byte in &field[1..] {
            size = size.checked_mul(256)?.checked_add(u64::from(*byte))?;
        }
        return usize::try_from(size).ok();
    }
    let text = String::from_utf8_lossy(field);
    let digits = text.trim_matches(|c: char| c == '\0' || c == ' ');
    if digits.is_empty() {
        return Some(0);
    }
    usize::from_str_radix(digits, 8).ok()
}

/// The text of an entry that holds a name: up to its first NUL.
fn field_text(data: &[u8]) -> String {
    let length = data
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(data.len());
    String::from_utf8_lossy(&data[..length]).into_owned()
}

/// The `path` of a pax header: records of the form `LENGTH key=value\n`.
fn pax_path(data: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(data);
    text.lines().find_map(|record| {
        let (_, pair) = record.split_once(' ')?;
        pair.strip_prefix("path=").map(str::to_owned)
    })
}

/// The file `name` of a zip archive: found in the central directory, stored or deflated.
pub fn zip_entry(zip: &[u8], name: &str) -> Result<Vec<u8>, String> {
    let broken = || "the archive is not a whole zip archive".to_owned();
    let u16_at = |at: usize| -> Option<usize> {
        zip.get(at..at + 2)
            .map(|bytes| usize::from(u16::from_le_bytes([bytes[0], bytes[1]])))
    };
    let u32_at = |at: usize| -> Option<usize> {
        zip.get(at..at + 4).and_then(|bytes| {
            usize::try_from(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])).ok()
        })
    };
    // The end of the central directory: the last 22 bytes, or a few more with a comment.
    let earliest = zip.len().saturating_sub(22 + 0xffff);
    let end = (earliest..=zip.len().saturating_sub(22))
        .rev()
        .find(|at| zip.get(*at..*at + 4) == Some(&[0x50, 0x4b, 0x05, 0x06][..]))
        .ok_or_else(broken)?;
    let entries = u16_at(end + 10).ok_or_else(broken)?;
    let mut at = u32_at(end + 16).ok_or_else(broken)?;
    for _ in 0..entries {
        if zip.get(at..at + 4) != Some(&[0x50, 0x4b, 0x01, 0x02][..]) {
            return Err(broken());
        }
        let method = u16_at(at + 10).ok_or_else(broken)?;
        let packed = u32_at(at + 20).ok_or_else(broken)?;
        let size = u32_at(at + 24).ok_or_else(broken)?;
        let name_length = u16_at(at + 28).ok_or_else(broken)?;
        let extra_length = u16_at(at + 30).ok_or_else(broken)?;
        let comment_length = u16_at(at + 32).ok_or_else(broken)?;
        let local = u32_at(at + 42).ok_or_else(broken)?;
        let entry = zip.get(at + 46..at + 46 + name_length).ok_or_else(broken)?;
        let entry = String::from_utf8_lossy(entry).replace('\\', "/");
        if entry.strip_prefix("./").unwrap_or(&entry) == name {
            if packed == 0xffff_ffff || size == 0xffff_ffff || local == 0xffff_ffff {
                return Err(
                    "the archive is a zip64 archive, which this program does not read".to_owned(),
                );
            }
            if zip.get(local..local + 4) != Some(&[0x50, 0x4b, 0x03, 0x04][..]) {
                return Err(broken());
            }
            let data_start = local
                + 30
                + u16_at(local + 26).ok_or_else(broken)?
                + u16_at(local + 28).ok_or_else(broken)?;
            let data = zip
                .get(data_start..data_start + packed)
                .ok_or_else(broken)?;
            let bytes = match method {
                0 => data.to_vec(),
                8 => {
                    // Room for the size the archive names, but never more than the program
                    // reads: the archive's own word is not trusted for how much memory to
                    // take.
                    let room = size.min(usize::try_from(PROGRAM_LIMIT).unwrap_or(usize::MAX));
                    let mut out = Vec::with_capacity(room);
                    flate2::read::DeflateDecoder::new(data)
                        .take(PROGRAM_LIMIT)
                        .read_to_end(&mut out)
                        .map_err(|error| format!("the archive could not be unpacked ({error})"))?;
                    out
                }
                other => {
                    return Err(format!(
                    "the archive packs {name} in a way this program does not read (method {other})"
                ))
                }
            };
            if bytes.len() != size {
                return Err(broken());
            }
            return Ok(bytes);
        }
        at += 46 + name_length + extra_length + comment_length;
    }
    Err(format!("the archive holds no file named {name}"))
}

/// A sibling of `program` with `.new` or `.old` before its extension:
/// `sc-blackbox-mcp.new.exe`, `sc-blackbox-mcp.old`.
fn sibling(program: &Path, mark: &str) -> PathBuf {
    let stem = program
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "sc-blackbox-mcp".to_owned());
    let name = match program.extension() {
        Some(extension) => format!("{stem}.{mark}.{}", extension.to_string_lossy()),
        None => format!("{stem}.{mark}"),
    };
    program.with_file_name(name)
}

/// The names an old program may have been renamed to: `.old`, then `.old-2` to `.old-9`
/// for when an older one still runs and cannot be removed yet.
fn old_names(program: &Path) -> Vec<PathBuf> {
    std::iter::once("old".to_owned())
        .chain((2..=9).map(|number| format!("old-{number}")))
        .map(|mark| sibling(program, &mark))
        .collect()
}

/// Removes what an earlier update left beside the program on Windows: the old program,
/// renamed, which could not be removed while it ran. What still runs stays.
pub fn remove_left_over(program: &Path) {
    for old in old_names(program) {
        if old.is_file() {
            let _ = fs::remove_file(old);
        }
    }
}

/// Puts the program at `new` in the place of `program`.
///
/// With `aside_first` false, the new file is moved over the old one in one step: on
/// macOS and Linux a program that runs goes on running from the old file. With
/// `aside_first` true, as on Windows, where a program that runs cannot be replaced, the
/// old one is renamed first, then the new one takes its name; when that fails, the old one
/// gets its name back. Returns the name the old program has now, when it is still there.
pub fn put_in_place(new: &Path, program: &Path, aside_first: bool) -> io::Result<Option<PathBuf>> {
    if !aside_first {
        fs::rename(new, program)?;
        return Ok(None);
    }
    let aside = old_names(program)
        .into_iter()
        .find(|old| !old.exists() || fs::remove_file(old).is_ok())
        .ok_or_else(|| io::Error::other("the old programs of earlier updates are still running"))?;
    fs::rename(program, &aside)?;
    if let Err(error) = fs::rename(new, program) {
        let _ = fs::rename(&aside, program);
        return Err(error);
    }
    // Where the old one does not run, it can go at once.
    Ok(fs::remove_file(&aside).err().map(|_| aside))
}

/// The skill of this program compared with a copy in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillCopy {
    /// Every file is the same as in this program: the copy is unchanged.
    Unchanged,
    /// These files differ from this program's skill or are missing.
    Differs(Vec<String>),
}

/// Compares the skill in `folder` (the folder that holds `SKILL.md`) with this program's.
pub fn compare_skill(folder: &Path) -> SkillCopy {
    let differs: Vec<String> = skill_files()
        .filter(|name| {
            let path = name
                .split('/')
                .fold(folder.to_path_buf(), |path, part| path.join(part));
            fs::read(path).ok().as_deref() != skill_file(name)
        })
        .map(str::to_owned)
        .collect();
    if differs.is_empty() {
        SkillCopy::Unchanged
    } else {
        SkillCopy::Differs(differs)
    }
}

/// The home folder: `USERPROFILE` on Windows, `HOME` elsewhere.
pub fn home_folder() -> Option<PathBuf> {
    let home = if cfg!(windows) {
        std::env::var_os("USERPROFILE")
    } else {
        std::env::var_os("HOME")
    };
    home.filter(|home| !home.is_empty()).map(PathBuf::from)
}

/// This program's own file. On macOS and Linux every link is followed, so that the file
/// itself is replaced and not a link to it. Windows names the file itself already, and
/// following links there would give a path that starts with `\\?\`.
pub fn this_program() -> Result<PathBuf, String> {
    let program = std::env::current_exe();
    #[cfg(unix)]
    let program = program.and_then(fs::canonicalize);
    program.map_err(|error| format!("the program could not find its own file ({error})"))
}

/// What a program that was run printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    /// Whether it ended with exit code 0.
    pub success: bool,
    /// Its standard output and standard error, one after the other.
    pub output: String,
}

/// Runs a program and waits for it.
pub type Runner = dyn Fn(&Path, &[&str]) -> io::Result<Ran> + Send + Sync;

/// Runs `program` with `arguments`, its input closed and without the passphrase's
/// environment variable, and keeps what it prints.
pub fn run_program(program: &Path, arguments: &[&str]) -> io::Result<Ran> {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // The new program asks no site while this one updates it.
        .env(crate::version::VERSION_CHECK_ENV, "off")
        // It only names its version and writes its skill: it has no use for the game's
        // passphrase.
        .env_remove(crate::secrets::PASSPHRASE_ENV);
    no_window(&mut command);
    let output = command.output()?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    Ok(Ran {
        success: output.status.success(),
        output: text,
    })
}

/// Everything `update` needs. The program wires the real ones; tests wire stand-ins.
pub struct Updater {
    /// The client for web addresses.
    pub fetch: Arc<dyn Fetch>,
    /// This program's own file.
    pub program: Result<PathBuf, String>,
    /// This program's version.
    pub current: Version,
    /// The system this program was built for, such as `aarch64-apple-darwin`.
    pub target: String,
    /// The home folder, where the skills folders are.
    pub home: Option<PathBuf>,
    /// Runs a program: the new one, to see that it starts and to write its skill.
    pub run: Arc<Runner>,
    /// Rename the old program before the new one takes its place: on Windows.
    pub aside_first: bool,
}

/// GitHub's answer about a release: the fields that are read.
#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    published_at: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Debug, Deserialize)]
struct Asset {
    name: String,
}

/// What to say when a download from GitHub failed, and nothing was changed.
fn say_fetch_failed(terminal: &mut dyn Terminal, what: &str, error: &FetchError) {
    terminal.say(&format!(
        "{what} could not be downloaded: {error}. Nothing was changed."
    ));
    terminal.say(&match error {
        FetchError::NoCurl => format!("  Next: update by hand, as {BY_HAND} says."),
        FetchError::Status(403 | 429) => format!(
            "  GitHub answers only so many questions from one network each hour. Next: try again in an hour, or update by hand: {BY_HAND}"
        ),
        _ => "  Next: check that this computer is online, then run `sc-blackbox-mcp update` again.".to_owned(),
    });
}

/// `sc-blackbox-mcp update`. Returns whether this program is now the newest release.
pub fn update(terminal: &mut dyn Terminal, updater: &Updater) -> bool {
    let current = &updater.current;
    terminal.say(&format!(
        "sc-blackbox-mcp update: you have version {current}, for {}.",
        updater.target
    ));
    let program = match &updater.program {
        Ok(program) => program,
        Err(why) => {
            terminal.say(&format!("{why}. Nothing was changed."));
            terminal.say(&format!("  Next: update by hand, as {BY_HAND} says."));
            return false;
        }
    };
    terminal.say(&format!("  This program is {}", program.display()));
    if updater.aside_first {
        remove_left_over(program);
    }

    terminal.say("Asking GitHub for the newest release.");
    let small = Limits {
        timeout: Duration::from_secs(30),
        max_bytes: 1024 * 1024,
    };
    let release = match updater
        .fetch
        .get(LATEST_RELEASE, "application/vnd.github+json", small)
    {
        Ok(bytes) => match serde_json::from_slice::<Release>(&bytes) {
            Ok(release) => release,
            Err(_) => {
                terminal.say("GitHub's answer about the newest release could not be read. Nothing was changed.");
                terminal.say(&format!(
                    "  Next: try again later, or update by hand: {BY_HAND}"
                ));
                return false;
            }
        },
        Err(error) => {
            say_fetch_failed(terminal, "The list of releases", &error);
            return false;
        }
    };
    let Some(newest) = Version::parse(&release.tag_name) else {
        terminal.say(&format!(
            "The newest release is named {:?}, which is not a version number. Nothing was changed.",
            crate::tool::clip(&release.tag_name, 40)
        ));
        terminal.say(&format!("  Next: tell us at {ISSUES}"));
        return false;
    };
    let tag = format!("v{newest}");
    let published = day_of_text(&release.published_at)
        .map(|day| format!(", published {day}"))
        .unwrap_or_default();
    if newest <= *current {
        terminal.say(&format!(
            "  The newest release is {newest}{published}. You have {current}: nothing to update, and nothing was changed."
        ));
        return true;
    }
    terminal.say(&format!(
        "  The newest release is {newest}{published}: https://github.com/{REPOSITORY}/releases/tag/{tag}"
    ));

    if built_from_source(program) {
        terminal.say("This program was built from source with cargo, so update leaves it alone. To update it, type in the folder you cloned:");
        terminal.say("  git pull");
        terminal.say("  cargo install --path . --locked --root \"$HOME/.local\"");
        terminal.say("Then run the line that adds the skill, from your agent's page, once more with --replace at the end, and start your agent again.");
        return false;
    }
    let Some(archive) = archive_for(&updater.target) else {
        terminal.say(&format!(
            "Releases have no ready-made program for {}. Nothing was changed.",
            updater.target
        ));
        terminal.say(&format!(
            "  Next: build it from source, as {BY_HAND} says under \"If you built from source\"."
        ));
        return false;
    };
    let named = |file: &str| release.assets.iter().any(|asset| asset.name == file);
    if !named(archive) || !named("SHA256SUMS") {
        terminal.say(&format!(
            "Release {newest} has no {}. Nothing was changed.",
            if named(archive) {
                "SHA256SUMS"
            } else {
                archive
            }
        ));
        terminal.say(&format!(
            "  Next: try again later, and tell us at {ISSUES} if it stays so."
        ));
        return false;
    }

    terminal.say(&format!(
        "Downloading {archive} and SHA256SUMS of release {newest}."
    ));
    let sums = match updater
        .fetch
        .get(&download(&tag, "SHA256SUMS"), "*/*", small)
    {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(error) => {
            say_fetch_failed(terminal, "SHA256SUMS", &error);
            return false;
        }
    };
    let Some(expected) = checksum_in(&sums, archive) else {
        terminal.say(&format!(
            "SHA256SUMS of release {newest} has no checksum for {archive}, so the archive cannot be checked. Nothing was changed."
        ));
        terminal.say(&format!("  Next: tell us at {ISSUES}"));
        return false;
    };
    let large = Limits {
        timeout: Duration::from_secs(600),
        max_bytes: ARCHIVE_LIMIT,
    };
    let bytes = match updater
        .fetch
        .get(&download(&tag, archive), "application/octet-stream", large)
    {
        Ok(bytes) => bytes,
        Err(error) => {
            say_fetch_failed(terminal, archive, &error);
            return false;
        }
    };
    if sha256_hex(&bytes) != expected {
        terminal.say(&format!(
            "The download of {archive} does not match its checksum in SHA256SUMS. It was not used, and nothing was changed."
        ));
        terminal.say(&format!(
            "  Next: run `sc-blackbox-mcp update` again. If it says this once more, do not install release {newest}, and tell us at {ISSUES}"
        ));
        return false;
    }
    terminal.say("  The archive's checksum is the one in SHA256SUMS.");

    let new_program = match take_out(archive, &bytes) {
        Ok(new_program) => new_program,
        Err(why) => {
            terminal.say(&format!(
                "The program could not be taken out of {archive}: {why}. Nothing was changed."
            ));
            terminal.say(&format!("  Next: tell us at {ISSUES}"));
            return false;
        }
    };
    let beside = sibling(program, "new");
    if let Err(error) = write_program(&beside, &new_program, program) {
        let _ = fs::remove_file(&beside);
        terminal.say(&format!(
            "The new program could not be written beside the old one ({}): {error}. Nothing was changed.",
            beside.display()
        ));
        terminal.say(&format!(
            "  Next: if you may not write to {}, update by hand: {BY_HAND}",
            program.parent().unwrap_or(program).display()
        ));
        return false;
    }
    let wanted = format!("sc-blackbox-mcp {newest}");
    match (updater.run)(&beside, &["--version"]) {
        Ok(ran)
            if ran.success && ran.output.lines().next().map(str::trim) == Some(wanted.as_str()) =>
        {
            terminal.say(&format!("  The new program starts and says: {wanted}"));
        }
        other => {
            let _ = fs::remove_file(&beside);
            let what = match other {
                Ok(ran) => format!(
                    "it printed {:?}",
                    crate::tool::clip(ran.output.lines().next().unwrap_or("nothing"), 80)
                ),
                Err(error) => format!("it did not start ({error})"),
            };
            terminal.say(&format!(
                "The new program did not start as it should: {what}. The old one stays, and nothing was changed."
            ));
            terminal.say(&format!(
                "  Next: tell us at {ISSUES}, with the line above."
            ));
            return false;
        }
    }

    match put_in_place(&beside, program, updater.aside_first) {
        Ok(_) => terminal.say(&format!(
            "Replaced {} with version {newest}.",
            program.display()
        )),
        Err(error) => {
            let _ = fs::remove_file(&beside);
            terminal.say(&format!(
                "The old program could not be replaced: {error}. It is still in its place, at version {current}."
            ));
            terminal.say("  Next: close your agent, so that nothing runs the program, and run `sc-blackbox-mcp update` again.");
            return false;
        }
    }

    refresh_skills(terminal, updater, program);
    terminal.say("");
    terminal.say(&format!(
        "Done. Next: close your agent and start it again, so that it starts version {newest}."
    ));
    true
}

/// Writes the new program at `path`, as a program like `like`.
fn write_program(path: &Path, bytes: &[u8], like: &Path) -> io::Result<()> {
    if path.exists() {
        fs::remove_file(path)?;
    }
    fs::write(path, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(like)
            .map(|metadata| metadata.permissions().mode())
            .unwrap_or(0o755);
        fs::set_permissions(path, fs::Permissions::from_mode(mode | 0o500))?;
    }
    #[cfg(not(unix))]
    let _ = like;
    Ok(())
}

/// A copy of the skill that was found in one of the [`SKILLS_FOLDERS`].
struct FoundCopy {
    /// The skills folder.
    folder: PathBuf,
    /// The skill's own folder in it.
    copy: PathBuf,
    /// The same folder with every link followed: two copies that have it in common are one.
    real: PathBuf,
    /// Whether the skill's own folder is a link. The skill is written through none.
    is_link: bool,
    /// How it compares with the skill of this program, the old one.
    state: SkillCopy,
}

impl FoundCopy {
    /// The copy in `folder`, if there is one.
    fn look(folder: PathBuf) -> Option<Self> {
        let copy = folder.join(SKILL_NAME);
        copy.join("SKILL.md").is_file().then(|| FoundCopy {
            real: fs::canonicalize(&copy).unwrap_or_else(|_| copy.clone()),
            is_link: fs::symlink_metadata(&copy).is_ok_and(|at| at.file_type().is_symlink()),
            state: compare_skill(&copy),
            folder,
            copy,
        })
    }

    /// What the person types to replace this copy with the skill of the new program.
    fn command(&self) -> String {
        if !self.is_link {
            format!(
                "sc-blackbox-mcp skill \"{}\" --replace",
                self.folder.display()
            )
        } else if skill_folder(&self.real) == self.real {
            format!(
                "sc-blackbox-mcp skill \"{}\" --replace",
                self.real.display()
            )
        } else {
            // The command would make a folder `sc-blackbox` inside the one the link leads to.
            format!(
                "remove the link, then run sc-blackbox-mcp skill \"{}\"",
                self.folder.display()
            )
        }
    }
}

/// Brings each unchanged copy of the skill up to date, with the new program at `program`.
fn refresh_skills(terminal: &mut dyn Terminal, updater: &Updater, program: &Path) {
    let Some(home) = &updater.home else {
        terminal.say("The skill: the home folder is not known, so no copy was looked for. Run the line that adds the skill, from your agent's page, once more with --replace at the end.");
        return;
    };
    // Every copy is compared before the first one is written: through a link, two of them
    // can be the same folder.
    let found: Vec<FoundCopy> = SKILLS_FOLDERS
        .iter()
        .map(|folder| {
            folder
                .split('/')
                .fold(home.clone(), |path, part| path.join(part))
        })
        .filter_map(FoundCopy::look)
        .collect();
    let desktop = format!(
        "  If you uploaded the skill into Claude Desktop, upload the new one as step 3 of {CLAUDE_DESKTOP} says."
    );
    if found.is_empty() {
        terminal.say("The skill: no copy was found in the skills folders that the agents' pages name. If you put it into another folder, run there: sc-blackbox-mcp skill FOLDER --replace");
        terminal.say(&desktop);
        return;
    }
    terminal.say("The skill:");
    for this in &found {
        let copy = &this.copy;
        // Of the paths that lead to one folder, the first that is no link stands for all.
        let first = found
            .iter()
            .filter(|other| other.real == this.real)
            .min_by_key(|other| other.is_link);
        if let Some(first) = first.filter(|first| first.copy != *copy) {
            terminal.say(&format!(
                "  {}: the same folder as {}.",
                copy.display(),
                first.copy.display()
            ));
            continue;
        }
        let line = this.command();
        match &this.state {
            SkillCopy::Unchanged if this.is_link => terminal.say(&format!(
                "  {}: not brought up to date, because it is a link to {}, and the skill is written through no link. To bring it up to date: {line}",
                copy.display(),
                this.real.display()
            )),
            SkillCopy::Unchanged => {
                let folder_text = this.folder.to_string_lossy().into_owned();
                match (updater.run)(program, &["skill", &folder_text, "--replace"]) {
                    Ok(ran) if ran.success => {
                        terminal.say(&format!("  {}: brought up to date.", copy.display()));
                    }
                    other => {
                        let why = match other {
                            Ok(ran) => crate::tool::clip(ran.output.lines().next().unwrap_or("no message"), 160),
                            Err(error) => error.to_string(),
                        };
                        terminal.say(&format!("  {}: could not be written ({why}). To try again: {line}", copy.display()));
                    }
                }
            }
            SkillCopy::Differs(files) => terminal.say(&format!(
                "  {}: left alone, because {} from the skill of version {} (your own changes, or another version's copy). To replace it with the new version's skill: {line}",
                copy.display(),
                match files.len() {
                    1 => "1 file differs".to_owned(),
                    count => format!("{count} files differ"),
                },
                updater.current
            )),
        }
    }
    terminal.say(&desktop);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_release_system_has_its_archive_and_the_program_its_name_inside() {
        assert_eq!(
            archive_for("x86_64-pc-windows-msvc"),
            Some("sc-blackbox-mcp-windows-x86_64.zip")
        );
        assert_eq!(
            archive_for("aarch64-apple-darwin"),
            Some("sc-blackbox-mcp-macos-arm64.tar.gz")
        );
        assert_eq!(
            archive_for("x86_64-apple-darwin"),
            Some("sc-blackbox-mcp-macos-x86_64.tar.gz")
        );
        assert_eq!(
            archive_for("x86_64-unknown-linux-musl"),
            Some("sc-blackbox-mcp-linux-x86_64.tar.gz")
        );
        assert_eq!(archive_for("aarch64-unknown-linux-gnu"), None);
        assert_eq!(
            program_in("sc-blackbox-mcp-windows-x86_64.zip"),
            "sc-blackbox-mcp.exe"
        );
        assert_eq!(
            program_in("sc-blackbox-mcp-linux-x86_64.tar.gz"),
            "sc-blackbox-mcp"
        );
        assert_eq!(
            download("v0.2.0", "SHA256SUMS"),
            "https://github.com/eugenebednik/sc-blackbox-mcp/releases/download/v0.2.0/SHA256SUMS"
        );
    }

    #[test]
    fn the_checksum_is_found_by_the_files_whole_name() {
        let sums = format!(
            "{a}  sc-blackbox-mcp-macos-arm64.tar.gz\n{b} *sc-blackbox-mcp-macos-x86_64.tar.gz\nnot a line\n",
            a = "A".repeat(64),
            b = "b".repeat(64)
        );
        assert_eq!(
            checksum_in(&sums, "sc-blackbox-mcp-macos-arm64.tar.gz"),
            Some("a".repeat(64))
        );
        assert_eq!(
            checksum_in(&sums, "sc-blackbox-mcp-macos-x86_64.tar.gz"),
            Some("b".repeat(64))
        );
        assert_eq!(checksum_in(&sums, "sc-blackbox-mcp-macos-arm64.tar"), None);
        assert_eq!(checksum_in(&format!("{}  x\n", "a".repeat(63)), "x"), None);
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn a_program_cargo_built_is_told_apart_from_a_release() {
        let scratch = tempfile::tempdir().expect("a temporary folder");
        let root = scratch.path();
        assert!(built_from_source(
            &root.join("clone/target/release/sc-blackbox-mcp")
        ));
        assert!(built_from_source(
            &root.join("clone/target/debug/sc-blackbox-mcp")
        ));
        assert!(built_from_source(&root.join(
            "clone/target/x86_64-pc-windows-msvc/release/sc-blackbox-mcp.exe"
        )));
        let bin = root.join(".local").join("bin");
        fs::create_dir_all(&bin).expect("a bin folder");
        assert!(
            !built_from_source(&bin.join("sc-blackbox-mcp")),
            "put there from a release"
        );
        fs::write(root.join(".local/.crates.toml"), "[v1]\n\"ripgrep 14.1.0 (registry+https://github.com/rust-lang/crates.io-index)\" = [\"rg\"]\n").expect("written");
        assert!(
            !built_from_source(&bin.join("sc-blackbox-mcp")),
            "cargo installed something else"
        );
        fs::write(root.join(".local/.crates.toml"), "[v1]\n\"sc-blackbox-mcp 0.1.0 (path+file:///home/x/sc-blackbox-mcp)\" = [\"sc-blackbox-mcp\"]\n").expect("written");
        assert!(
            built_from_source(&bin.join("sc-blackbox-mcp")),
            "cargo installed it"
        );
        assert!(!built_from_source(Path::new("sc-blackbox-mcp")));
        // A build into a folder of another name (CARGO_TARGET_DIR).
        let elsewhere = root.join("builds").join("release");
        fs::create_dir_all(&elsewhere).expect("a folder");
        assert!(!built_from_source(&elsewhere.join("sc-blackbox-mcp")));
        fs::write(elsewhere.join(".cargo-lock"), b"").expect("written");
        assert!(built_from_source(&elsewhere.join("sc-blackbox-mcp")));
    }

    /// A tar archive with these files, as `tar` writes one.
    pub(crate) fn tar_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut tar = Vec::new();
        for (name, data) in files {
            let mut header = [0u8; 512];
            header[..name.len()].copy_from_slice(name.as_bytes());
            header[100..108].copy_from_slice(b"0000755\0");
            header[124..136].copy_from_slice(format!("{:011o}\0", data.len()).as_bytes());
            header[156] = b'0';
            header[257..263].copy_from_slice(b"ustar\0");
            tar.extend_from_slice(&header);
            tar.extend_from_slice(data);
            tar.resize(tar.len().div_ceil(512) * 512, 0);
        }
        tar.resize(tar.len() + 1024, 0);
        tar
    }

    /// A zip archive with these files, the second one deflated.
    pub(crate) fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        use std::io::Write;
        let mut zip = Vec::new();
        let mut central = Vec::new();
        for (index, (name, data)) in files.iter().enumerate() {
            let (method, packed): (u16, Vec<u8>) = if index % 2 == 1 {
                let mut encoder =
                    flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
                encoder.write_all(data).expect("deflated");
                (8, encoder.finish().expect("deflated"))
            } else {
                (0, data.to_vec())
            };
            let offset = zip.len() as u32;
            let mut local = vec![0x50, 0x4b, 0x03, 0x04, 20, 0, 0, 0];
            local.extend_from_slice(&method.to_le_bytes());
            local.extend_from_slice(&[0; 8]); // time, date, crc
            local.extend_from_slice(&(packed.len() as u32).to_le_bytes());
            local.extend_from_slice(&(data.len() as u32).to_le_bytes());
            local.extend_from_slice(&(name.len() as u16).to_le_bytes());
            local.extend_from_slice(&0u16.to_le_bytes());
            local.extend_from_slice(name.as_bytes());
            zip.extend_from_slice(&local);
            zip.extend_from_slice(&packed);
            let mut entry = vec![0x50, 0x4b, 0x01, 0x02, 20, 0, 20, 0, 0, 0];
            entry.extend_from_slice(&method.to_le_bytes());
            entry.extend_from_slice(&[0; 8]);
            entry.extend_from_slice(&(packed.len() as u32).to_le_bytes());
            entry.extend_from_slice(&(data.len() as u32).to_le_bytes());
            entry.extend_from_slice(&(name.len() as u16).to_le_bytes());
            entry.extend_from_slice(&[0; 12]); // extra, comment, disk, attributes
            entry.extend_from_slice(&offset.to_le_bytes());
            entry.extend_from_slice(name.as_bytes());
            central.extend_from_slice(&entry);
        }
        let start = zip.len() as u32;
        zip.extend_from_slice(&central);
        let mut end = vec![0x50, 0x4b, 0x05, 0x06, 0, 0, 0, 0];
        end.extend_from_slice(&(files.len() as u16).to_le_bytes());
        end.extend_from_slice(&(files.len() as u16).to_le_bytes());
        end.extend_from_slice(&(central.len() as u32).to_le_bytes());
        end.extend_from_slice(&start.to_le_bytes());
        end.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&end);
        zip
    }

    fn gzip(bytes: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        encoder.write_all(bytes).expect("packed");
        encoder.finish().expect("packed")
    }

    #[test]
    fn the_program_is_taken_out_of_each_kind_of_archive_and_nothing_else() {
        let program = b"the new program".repeat(100);
        let tar = tar_of(&[
            ("README.md", b"read me"),
            ("sc-blackbox-mcp", &program),
            ("sdk/x/LICENSE", b"l"),
        ]);
        assert_eq!(
            take_out("sc-blackbox-mcp-linux-x86_64.tar.gz", &gzip(&tar)),
            Ok(program.clone())
        );
        let zip = zip_of(&[("README.md", b"read me"), ("sc-blackbox-mcp.exe", &program)]);
        assert_eq!(
            take_out("sc-blackbox-mcp-windows-x86_64.zip", &zip),
            Ok(program.clone())
        );
        let stored = zip_of(&[("sc-blackbox-mcp.exe", &program)]);
        assert_eq!(
            take_out("sc-blackbox-mcp-windows-x86_64.zip", &stored),
            Ok(program.clone())
        );

        let without = tar_of(&[("README.md", b"read me")]);
        assert_eq!(
            take_out("sc-blackbox-mcp-linux-x86_64.tar.gz", &gzip(&without)),
            Err("the archive holds no file named sc-blackbox-mcp".to_owned())
        );
        assert!(take_out("sc-blackbox-mcp-linux-x86_64.tar.gz", b"not gzip").is_err());
        assert!(take_out("sc-blackbox-mcp-windows-x86_64.zip", b"not a zip").is_err());
        let mut cut = zip.clone();
        cut.truncate(zip.len() / 2);
        assert!(take_out("sc-blackbox-mcp-windows-x86_64.zip", &cut).is_err());
        assert!(take_out("sc-blackbox-mcp.cdx.json", b"{}").is_err());
    }

    #[test]
    fn an_archive_that_names_a_huge_size_is_refused() {
        // The unpacked size of the deflated program says almost 4 GiB. No more memory than
        // the program's own limit is set aside for it, and the archive is refused.
        let mut zip = zip_of(&[
            ("README.md", b"read me"),
            ("sc-blackbox-mcp.exe", b"program"),
        ]);
        let end = zip.len() - 22;
        let start = u32::from_le_bytes(zip[end + 16..end + 20].try_into().expect("4 bytes"));
        let second = start as usize + 46 + "README.md".len();
        zip[second + 24..second + 28].copy_from_slice(&0xffff_fffe_u32.to_le_bytes());
        assert_eq!(
            zip_entry(&zip, "sc-blackbox-mcp.exe"),
            Err("the archive is not a whole zip archive".to_owned())
        );
    }

    #[test]
    fn in_gnu_tars_own_format_the_name_has_no_prefix() {
        // GNU tar writes "ustar  \0" and keeps other fields where ustar has the prefix.
        let mut tar = tar_of(&[("sc-blackbox-mcp", b"program")]);
        tar[257..265].copy_from_slice(b"ustar  \0");
        tar[345..357].copy_from_slice(b"15136713120\0");
        assert_eq!(tar_entry(&tar, "sc-blackbox-mcp"), Ok(b"program".to_vec()));
    }

    #[test]
    fn a_long_name_before_the_file_counts_as_its_name() {
        let mut pax = tar_of(&[("PaxHeader/x", b"30 path=sc-blackbox-mcp\n")]);
        pax[156] = b'x';
        pax.truncate(1024);
        let mut file = tar_of(&[("short-name", b"program")]);
        pax.append(&mut file);
        assert_eq!(tar_entry(&pax, "sc-blackbox-mcp"), Ok(b"program".to_vec()));
    }

    #[test]
    fn the_new_program_takes_the_old_ones_place_in_both_ways() {
        for aside_first in [false, true] {
            let scratch = tempfile::tempdir().expect("a temporary folder");
            let program = scratch.path().join("sc-blackbox-mcp.exe");
            let new = sibling(&program, "new");
            assert_eq!(
                new.file_name().and_then(|n| n.to_str()),
                Some("sc-blackbox-mcp.new.exe")
            );
            fs::write(&program, b"old").expect("written");
            fs::write(&new, b"new").expect("written");
            let left = put_in_place(&new, &program, aside_first).expect("replaced");
            assert_eq!(fs::read(&program).expect("read"), b"new");
            assert!(!new.exists(), "{aside_first}: nothing is left beside it");
            assert_eq!(
                left, None,
                "{aside_first}: the old one is gone where it does not run"
            );
            assert_eq!(fs::read_dir(scratch.path()).expect("a folder").count(), 1);
        }
    }

    #[test]
    fn when_the_new_program_cannot_take_the_place_the_old_one_stays() {
        let scratch = tempfile::tempdir().expect("a temporary folder");
        let program = scratch.path().join("sc-blackbox-mcp.exe");
        fs::write(&program, b"old").expect("written");
        // Nothing at the new program's place: the second rename fails.
        let missing = scratch.path().join("sc-blackbox-mcp.new.exe");
        assert!(put_in_place(&missing, &program, true).is_err());
        assert_eq!(
            fs::read(&program).expect("read"),
            b"old",
            "the old program has its name back"
        );
        assert!(!sibling(&program, "old").exists());
    }

    #[test]
    fn what_an_earlier_update_left_behind_is_removed() {
        let scratch = tempfile::tempdir().expect("a temporary folder");
        let program = scratch.path().join("sc-blackbox-mcp.exe");
        fs::write(&program, b"program").expect("written");
        for old in ["sc-blackbox-mcp.old.exe", "sc-blackbox-mcp.old-3.exe"] {
            fs::write(scratch.path().join(old), b"old").expect("written");
        }
        fs::write(scratch.path().join("other.exe"), b"other").expect("written");
        remove_left_over(&program);
        let mut left: Vec<String> = fs::read_dir(scratch.path())
            .expect("a folder")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        left.sort();
        assert_eq!(left, ["other.exe", "sc-blackbox-mcp.exe"]);
    }
}
