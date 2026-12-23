// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! `sc-blackbox-mcp update`, with a stand-in for GitHub and a stand-in for the new
//! program: what it downloads, what it refuses, how it replaces the program, and what it
//! does with the skill. No test reaches the network.

mod common;

use std::{
    fs,
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use common::{ScriptedTerminal, ScriptedWeb};
use sc_blackbox_mcp::{
    skill::{skill_file, write_skill, SKILL_NAME},
    update::{
        archive_for, put_in_place, remove_left_over, sha256_hex, update, Ran, Updater,
        LATEST_RELEASE, SKILLS_FOLDERS,
    },
    version::Version,
    web::FetchError,
    VERSION,
};
use serde_json::json;

const NEW: &str = "9.0.0";
const TARGET: &str = "x86_64-unknown-linux-musl";
const ARCHIVE: &str = "sc-blackbox-mcp-linux-x86_64.tar.gz";
const NEW_PROGRAM: &[u8] = b"#!/bin/sh\necho the new program\n";

fn download(name: &str) -> String {
    format!("https://github.com/eugenebednik/sc-blackbox-mcp/releases/download/v{NEW}/{name}")
}

/// A tar.gz archive as the release packs one: the program at the top, with other files.
fn release_archive(program: &[u8]) -> Vec<u8> {
    let mut tar = Vec::new();
    for (name, data) in [
        ("README.md", &b"read me"[..]),
        ("sc-blackbox-mcp", program),
        ("LICENSE", b"licence"),
    ] {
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
    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gzip.write_all(&tar).expect("packed");
    gzip.finish().expect("packed")
}

/// GitHub, as the stand-in answers: a release `tag` with these files.
fn github_with(tag: &str, assets: &[&str]) -> Arc<ScriptedWeb> {
    let web = Arc::new(ScriptedWeb::default());
    let assets: Vec<_> = assets.iter().map(|name| json!({"name": name})).collect();
    web.answer(
        LATEST_RELEASE,
        json!({
            "tag_name": tag,
            "published_at": "2026-12-20T10:00:00Z",
            "html_url": format!("https://github.com/eugenebednik/sc-blackbox-mcp/releases/tag/{tag}"),
            "assets": assets,
        })
        .to_string(),
    );
    web
}

/// GitHub with release 9.0.0, its archive and a SHA256SUMS that matches it.
fn github_with_a_good_release() -> Arc<ScriptedWeb> {
    let web = github_with(
        &format!("v{NEW}"),
        &[ARCHIVE, "SHA256SUMS", "sc-blackbox-skill.zip"],
    );
    let archive = release_archive(NEW_PROGRAM);
    web.answer(
        &download("SHA256SUMS"),
        format!(
            "{}  sc-blackbox-mcp-windows-x86_64.zip\n{}  {ARCHIVE}\n",
            "0".repeat(64),
            sha256_hex(&archive)
        ),
    );
    web.answer(&download(ARCHIVE), archive);
    web
}

/// The programs the runner was asked to run, with their arguments.
type Calls = Arc<Mutex<Vec<(PathBuf, Vec<String>)>>>;

/// A program put where a release puts it, a home folder, and the calls of the runner.
struct Place {
    scratch: tempfile::TempDir,
    program: PathBuf,
    home: PathBuf,
    ran: Calls,
}

impl Place {
    fn new() -> Self {
        let scratch = tempfile::tempdir().expect("a temporary folder");
        let bin = scratch.path().join("home").join(".local").join("bin");
        fs::create_dir_all(&bin).expect("a bin folder");
        let program = bin.join("sc-blackbox-mcp");
        fs::write(&program, b"the old program").expect("written");
        let home = scratch.path().join("home");
        Place {
            scratch,
            program,
            home,
            ran: Arc::default(),
        }
    }

    /// The updater, with a runner that answers as a new program of version `says` would,
    /// and writes the skill as `sc-blackbox-mcp skill FOLDER --replace` does.
    fn updater(&self, web: Arc<ScriptedWeb>, says: &str) -> Updater {
        let ran = self.ran.clone();
        let says = says.to_owned();
        Updater {
            fetch: web,
            program: Ok(self.program.clone()),
            current: Version::parse("0.1.0").expect("a version"),
            target: TARGET.to_owned(),
            home: Some(self.home.clone()),
            run: Arc::new(move |program: &Path, arguments: &[&str]| {
                ran.lock().expect("lock").push((
                    program.to_path_buf(),
                    arguments.iter().map(|a| (*a).to_owned()).collect(),
                ));
                match arguments {
                    ["--version"] => Ok(Ran {
                        success: true,
                        output: format!("{says}\n"),
                    }),
                    ["skill", folder, "--replace"] => {
                        write_skill(Path::new(folder), true)
                            .map_err(|error| io::Error::other(format!("{error:?}")))?;
                        Ok(Ran {
                            success: true,
                            output: String::new(),
                        })
                    }
                    _ => Err(io::Error::other("not a call the update makes")),
                }
            }),
            aside_first: false,
        }
    }

    fn files_beside_the_program(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.program.parent().expect("a folder"))
            .expect("a folder")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }
}

#[test]
fn a_newer_release_replaces_the_program_and_brings_an_unchanged_skill_up_to_date() {
    let place = Place::new();
    // One unchanged copy of this version's skill, one with a change of the person's own.
    let claude = place.home.join(".claude").join("skills");
    let agents = place.home.join(".agents").join("skills");
    write_skill(&claude, false).expect("written");
    write_skill(&agents, false).expect("written");
    fs::write(agents.join(SKILL_NAME).join("SKILL.md"), "my own notes").expect("written");

    let web = github_with_a_good_release();
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    let updater = place.updater(web.clone(), &format!("sc-blackbox-mcp {NEW}"));
    assert!(update(&mut terminal, &updater), "{}", terminal.printed());

    assert_eq!(fs::read(&place.program).expect("read"), NEW_PROGRAM);
    assert_eq!(
        place.files_beside_the_program(),
        ["sc-blackbox-mcp"],
        "nothing left beside it"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&place.program)
            .expect("there")
            .permissions()
            .mode();
        assert_eq!(mode & 0o500, 0o500, "the person may run it");
    }
    assert_eq!(
        web.asked(),
        [
            LATEST_RELEASE.to_owned(),
            download("SHA256SUMS"),
            download(ARCHIVE)
        ],
        "three requests, all to GitHub"
    );

    let ran = place.ran.lock().expect("lock").clone();
    assert_eq!(ran.len(), 2, "{ran:?}");
    assert!(
        ran[0].0.ends_with("sc-blackbox-mcp.new"),
        "the new program is tried beside the old one first"
    );
    assert_eq!(ran[0].1, ["--version"]);
    assert_eq!(
        ran[1].0, place.program,
        "the new program writes its own skill"
    );
    assert_eq!(ran[1].1, ["skill", &claude.to_string_lossy(), "--replace"]);
    assert_eq!(
        fs::read_to_string(agents.join(SKILL_NAME).join("SKILL.md")).expect("read"),
        "my own notes",
        "a copy with changes is left alone"
    );

    let printed = terminal.printed();
    for line in [
        "sc-blackbox-mcp update: you have version 0.1.0, for x86_64-unknown-linux-musl.",
        "  The newest release is 9.0.0, published 2026-12-20: https://github.com/eugenebednik/sc-blackbox-mcp/releases/tag/v9.0.0",
        "  The archive's checksum is the one in SHA256SUMS.",
        "  The new program starts and says: sc-blackbox-mcp 9.0.0",
        ": brought up to date.",
        ": left alone, because 1 file differs from the skill of version 0.1.0",
        "--replace",
        "Done. Next: close your agent and start it again, so that it starts version 9.0.0.",
    ] {
        assert!(printed.contains(line), "{line:?} is missing from:\n{printed}");
    }
    assert!(skill_file("SKILL.md").is_some());
}

/// The updater of `place`, whose new program writes a skill that differs from this
/// program's, as the skill of every newer version does.
#[cfg(unix)]
fn updater_with_a_newer_skill(place: &Place) -> Updater {
    let mut updater = place.updater(github_with_a_good_release(), "sc-blackbox-mcp 9.0.0");
    let write = updater.run.clone();
    updater.run = Arc::new(move |program: &Path, arguments: &[&str]| {
        let ran = write(program, arguments)?;
        if let ["skill", folder, "--replace"] = arguments {
            let copy = Path::new(folder).join(SKILL_NAME);
            fs::write(copy.join("SKILL.md"), NEW_SKILL)?;
        }
        Ok(ran)
    });
    updater
}

/// What the new version's `SKILL.md` holds in [`updater_with_a_newer_skill`].
#[cfg(unix)]
const NEW_SKILL: &str = "the skill of version 9.0.0";

#[cfg(unix)]
#[test]
fn a_skill_that_two_folders_share_through_a_link_is_brought_up_to_date_once() {
    use std::os::unix::fs::symlink;

    // The link is the skill's folder, in the folder that is looked at last and in the one
    // that is looked at first, or it is the whole skills folder.
    for (real, linked, whole_folder) in [
        (".agents/skills", ".claude/skills", false),
        (".claude/skills", ".agents/skills", false),
        (".agents/skills", ".claude/skills", true),
    ] {
        let place = Place::new();
        let (real, linked) = (place.home.join(real), place.home.join(linked));
        write_skill(&real, false).expect("written");
        if whole_folder {
            fs::create_dir_all(linked.parent().expect("a folder")).expect("a folder");
            symlink(&real, &linked).expect("a link");
        } else {
            fs::create_dir_all(&linked).expect("a folder");
            symlink(real.join(SKILL_NAME), linked.join(SKILL_NAME)).expect("a link");
        }

        let mut terminal = ScriptedTerminal::new(&[], &[]);
        assert!(update(&mut terminal, &updater_with_a_newer_skill(&place)));

        let ran = place.ran.lock().expect("lock").clone();
        assert_eq!(ran.len(), 2, "--version, then the skill once: {ran:?}");
        assert_eq!(ran[1].1, ["skill", &real.to_string_lossy(), "--replace"]);
        let read = fs::read_to_string(real.join(SKILL_NAME).join("SKILL.md"));
        assert_eq!(read.expect("read"), NEW_SKILL);
        let printed = terminal.printed();
        for line in [
            format!("  {}: brought up to date.", real.join(SKILL_NAME).display()),
            format!(
                "  {}: the same folder as {}.",
                linked.join(SKILL_NAME).display(),
                real.join(SKILL_NAME).display()
            ),
        ] {
            assert!(printed.contains(&line), "{line:?} is not in:\n{printed}");
        }
        for wrong in ["left alone", "could not be written"] {
            assert!(!printed.contains(wrong), "{wrong:?} is in:\n{printed}");
        }
    }
}

#[cfg(unix)]
#[test]
fn a_skill_that_is_only_a_link_is_left_and_the_command_for_its_real_folder_is_named() {
    use std::os::unix::fs::symlink;

    for own_changes in [false, true] {
        let place = Place::new();
        let real = place.home.join("dotfiles");
        write_skill(&real, false).expect("written");
        let real = fs::canonicalize(real.join(SKILL_NAME)).expect("there");
        if own_changes {
            fs::write(real.join("SKILL.md"), "my own notes").expect("written");
        }
        let linked = place.home.join(".claude").join("skills");
        fs::create_dir_all(&linked).expect("a folder");
        symlink(&real, linked.join(SKILL_NAME)).expect("a link");

        let mut terminal = ScriptedTerminal::new(&[], &[]);
        assert!(update(&mut terminal, &updater_with_a_newer_skill(&place)));

        let ran = place.ran.lock().expect("lock").clone();
        assert_eq!(ran.len(), 1, "only --version: {ran:?}");
        let printed = terminal.printed();
        let command = format!("sc-blackbox-mcp skill \"{}\" --replace", real.display());
        assert!(printed.contains(&command), "{printed}");
        assert_eq!(
            printed.contains("left alone, because 1 file differs"),
            own_changes,
            "{printed}"
        );
        assert_eq!(
            printed.contains(&format!("is a link to {}", real.display())),
            !own_changes,
            "{printed}"
        );
        // The command that is named does what it says.
        let written = write_skill(&real, true).expect("written through no link");
        assert_eq!(written.folder, real);
    }
}

#[test]
fn the_skill_in_kiros_folder_is_brought_up_to_date() {
    let place = Place::new();
    let kiro = place.home.join(".kiro").join("skills");
    write_skill(&kiro, false).expect("written");
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    let updater = place.updater(github_with_a_good_release(), "sc-blackbox-mcp 9.0.0");
    assert!(update(&mut terminal, &updater));
    let line = format!("  {}: brought up to date.", kiro.join(SKILL_NAME).display());
    assert!(terminal.printed().contains(&line), "{}", terminal.printed());
}

#[cfg(unix)]
#[test]
fn a_link_to_a_folder_of_another_name_is_to_be_removed_first() {
    // `skill FOLDER` would make a folder `sc-blackbox` inside the one the link leads to.
    let place = Place::new();
    let real = place.home.join("my-copy");
    let written = write_skill(&place.home, false).expect("written").folder;
    fs::rename(written, &real).expect("renamed");
    let linked = place.home.join(".claude").join("skills");
    fs::create_dir_all(&linked).expect("a folder");
    std::os::unix::fs::symlink(&real, linked.join(SKILL_NAME)).expect("a link");

    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(update(&mut terminal, &updater_with_a_newer_skill(&place)));
    let printed = terminal.printed();
    let step = format!(
        "remove the link, then run sc-blackbox-mcp skill \"{}\"\n",
        linked.display()
    );
    assert!(printed.contains(&step), "{printed}");
}

#[test]
fn a_download_that_does_not_match_its_checksum_is_refused_and_nothing_changes() {
    let place = Place::new();
    let web = github_with_a_good_release();
    // The archive differs from the one SHA256SUMS names: one byte more.
    let mut changed = release_archive(NEW_PROGRAM);
    changed.push(0);
    web.answer(&download(ARCHIVE), changed);
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(!update(
        &mut terminal,
        &place.updater(web, "sc-blackbox-mcp 9.0.0")
    ));
    assert_eq!(fs::read(&place.program).expect("read"), b"the old program");
    assert_eq!(place.files_beside_the_program(), ["sc-blackbox-mcp"]);
    assert!(
        place.ran.lock().expect("lock").is_empty(),
        "nothing was run"
    );
    let printed = terminal.printed();
    assert!(printed.contains(&format!("The download of {ARCHIVE} does not match its checksum in SHA256SUMS. It was not used, and nothing was changed.")), "{printed}");
    assert!(
        printed.contains("do not install release 9.0.0"),
        "{printed}"
    );
}

#[test]
fn without_a_checksum_for_the_archive_nothing_is_downloaded_or_changed() {
    let place = Place::new();
    let web = github_with_a_good_release();
    web.answer(
        &download("SHA256SUMS"),
        format!("{}  other.zip\n", "a".repeat(64)),
    );
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(!update(
        &mut terminal,
        &place.updater(web.clone(), "sc-blackbox-mcp 9.0.0")
    ));
    assert!(
        !web.asked().contains(&download(ARCHIVE)),
        "the archive was not downloaded"
    );
    assert_eq!(fs::read(&place.program).expect("read"), b"the old program");
    assert!(
        terminal.printed().contains("has no checksum for"),
        "{}",
        terminal.printed()
    );
}

#[test]
fn a_new_program_that_does_not_start_as_it_should_is_removed_and_the_old_one_stays() {
    let place = Place::new();
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    let updater = place.updater(github_with_a_good_release(), "sc-blackbox-mcp 8.0.0");
    assert!(!update(&mut terminal, &updater));
    assert_eq!(fs::read(&place.program).expect("read"), b"the old program");
    assert_eq!(place.files_beside_the_program(), ["sc-blackbox-mcp"]);
    let printed = terminal.printed();
    assert!(printed.contains("The new program did not start as it should: it printed \"sc-blackbox-mcp 8.0.0\". The old one stays, and nothing was changed."), "{printed}");
}

#[test]
fn the_newest_version_is_left_as_it_is() {
    for tag in ["v0.1.0", "v0.0.9"] {
        let place = Place::new();
        let web = github_with(tag, &[ARCHIVE, "SHA256SUMS"]);
        let mut terminal = ScriptedTerminal::new(&[], &[]);
        assert!(
            update(&mut terminal, &place.updater(web.clone(), "")),
            "{tag}"
        );
        assert_eq!(
            web.asked(),
            [LATEST_RELEASE],
            "{tag}: nothing is downloaded"
        );
        assert!(
            terminal
                .printed()
                .contains("nothing to update, and nothing was changed"),
            "{tag}"
        );
    }
}

#[test]
fn a_program_built_from_source_is_told_the_steps_and_left_alone() {
    let place = Place::new();
    fs::write(
        place.home.join(".local").join(".crates2.json"),
        r#"{"installs":{"sc-blackbox-mcp 0.1.0 (path+file:///home/made-up/sc-blackbox-mcp)":{}}}"#,
    )
    .expect("written");
    let web = github_with_a_good_release();
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(!update(&mut terminal, &place.updater(web.clone(), "")));
    assert_eq!(web.asked(), [LATEST_RELEASE]);
    assert_eq!(fs::read(&place.program).expect("read"), b"the old program");
    let printed = terminal.printed();
    assert!(
        printed.contains("  git pull\n  cargo install --path . --locked --root \"$HOME/.local\""),
        "{printed}"
    );
}

#[test]
fn what_github_says_when_it_cannot_answer_is_said_with_the_next_step() {
    let place = Place::new();
    let web = Arc::new(ScriptedWeb::default());
    web.fail(LATEST_RELEASE, FetchError::Status(403));
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(!update(&mut terminal, &place.updater(web, "")));
    let printed = terminal.printed();
    assert!(
        printed.contains(
            "could not be downloaded: the site answered with status 403. Nothing was changed."
        ),
        "{printed}"
    );
    assert!(printed.contains("try again in an hour"), "{printed}");

    let web = Arc::new(ScriptedWeb::default());
    web.fail(LATEST_RELEASE, FetchError::NoCurl);
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(!update(&mut terminal, &place.updater(web, "")));
    assert!(
        terminal.printed().contains("docs/install.md#update"),
        "{}",
        terminal.printed()
    );

    // A release without the archive for this system.
    let web = github_with(&format!("v{NEW}"), &["SHA256SUMS"]);
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(!update(&mut terminal, &place.updater(web, "")));
    assert!(
        terminal.printed().contains(&format!(
            "Release 9.0.0 has no {ARCHIVE}. Nothing was changed."
        )),
        "{}",
        terminal.printed()
    );
    assert_eq!(fs::read(&place.program).expect("read"), b"the old program");
    assert!(!place
        .scratch
        .path()
        .join("home/.local/bin/sc-blackbox-mcp.new")
        .exists());
}

#[test]
fn on_windows_the_old_program_is_renamed_first_and_the_new_one_takes_its_name() {
    let place = Place::new();
    let mut updater = place.updater(github_with_a_good_release(), "sc-blackbox-mcp 9.0.0");
    updater.aside_first = true;
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(update(&mut terminal, &updater), "{}", terminal.printed());
    assert_eq!(fs::read(&place.program).expect("read"), NEW_PROGRAM);
    // Here the old program did not run, so it was removed at once. On Windows, where it
    // runs, `sc-blackbox-mcp.old.exe` stays until the next start removes it.
    assert_eq!(place.files_beside_the_program(), ["sc-blackbox-mcp"]);
}

#[test]
fn the_archive_names_are_those_of_the_release() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let release_files =
        fs::read_to_string(root.join("scripts/ci/release-files.txt")).expect("the list");
    let release_files: Vec<&str> = release_files.lines().collect();
    for target in [
        "x86_64-pc-windows-msvc",
        "aarch64-apple-darwin",
        "x86_64-apple-darwin",
        "x86_64-unknown-linux-musl",
    ] {
        let archive = archive_for(target).expect("an archive");
        assert!(
            release_files.contains(&archive),
            "{archive} is in release-files.txt"
        );
    }
    // The release workflow builds for these targets.
    let workflow =
        fs::read_to_string(root.join(".github/workflows/release.yml")).expect("the workflow");
    for target in [
        "x86_64-pc-windows-msvc",
        "aarch64-apple-darwin",
        "x86_64-apple-darwin",
        "x86_64-unknown-linux-musl",
    ] {
        assert!(workflow.contains(target), "release.yml builds {target}");
    }
}

#[test]
fn the_skills_folders_are_the_ones_the_agents_pages_name() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut named: Vec<String> = Vec::new();
    for page in fs::read_dir(root.join("docs/agents")).expect("the pages") {
        let text = fs::read_to_string(page.expect("a page").path()).expect("readable");
        for line in text.lines() {
            if let Some(rest) = line.trim().strip_prefix("sc-blackbox-mcp skill \"$HOME/") {
                let folder = rest.split('"').next().expect("a folder");
                if folder != "Downloads" {
                    named.push(folder.to_owned());
                }
            }
        }
    }
    // Kiro's folder for a person's own skills, as https://kiro.dev/docs/skills/ says, whether
    // or not a page names it.
    named.push(".kiro/skills".to_owned());
    named.sort();
    named.dedup();
    let mut known: Vec<String> = SKILLS_FOLDERS.iter().map(|f| (*f).to_owned()).collect();
    known.sort();
    assert_eq!(
        named, known,
        "update looks where the agents' pages put the skill"
    );
    assert!(VERSION.split('.').count() == 3);
}

#[test]
fn a_program_that_runs_is_replaced_and_what_is_left_goes_at_the_next_start() {
    // The built program, copied and started, as an agent starts it. On Windows its file
    // cannot be replaced or removed while it runs, only renamed.
    let scratch = tempfile::tempdir().expect("a temporary folder");
    let exe = if cfg!(windows) { ".exe" } else { "" };
    let program = scratch.path().join(format!("sc-blackbox-mcp{exe}"));
    fs::copy(env!("CARGO_BIN_EXE_sc-blackbox-mcp"), &program).expect("copied");
    let mut running = std::process::Command::new(&program)
        .env("SC_BLACKBOX_VERSION_CHECK", "off")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("the copy starts");
    // It answers, so it has started: a file replaced while the system still loads the
    // program can stop it before it begins.
    let ask = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"0"}}}"#;
    let mut input = running.stdin.take().expect("its input");
    writeln!(input, "{ask}").expect("asked");
    let mut answer = String::new();
    BufReader::new(running.stdout.take().expect("its output"))
        .read_line(&mut answer)
        .expect("it answers");
    assert!(answer.contains("serverInfo"), "{answer}");

    let new = scratch.path().join(format!("sc-blackbox-mcp.new{exe}"));
    fs::write(&new, NEW_PROGRAM).expect("written");
    let left = put_in_place(&new, &program, cfg!(windows)).expect("replaced while it runs");
    assert_eq!(fs::read(&program).expect("read"), NEW_PROGRAM);
    if cfg!(windows) {
        let old = scratch.path().join("sc-blackbox-mcp.old.exe");
        assert_eq!(
            left.as_deref(),
            Some(old.as_path()),
            "the old one still runs"
        );
        assert!(old.is_file());
    } else {
        assert_eq!(left, None);
    }

    // The old program ends; the next start removes what is left of it.
    drop(input);
    running.wait().expect("it ends");
    remove_left_over(&program);
    let left: Vec<String> = fs::read_dir(scratch.path())
        .expect("a folder")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(left, [format!("sc-blackbox-mcp{exe}")]);
}
