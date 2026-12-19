// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The skill for agents: what is inside the program, and the command that writes it out.
//!
//! The skill's folder in the repository, `skills/sc-blackbox`, is embedded at build time.
//! These tests check that the embedded folder is the one on disk, that it keeps to the
//! Agent Skills format, and that `sc-blackbox-mcp skill` writes it without ever replacing
//! or touching a file it should not.

mod common;

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use clap::Parser;
use common::ScriptedTerminal;
use sc_blackbox_mcp::{
    cli::{self, Cli, Command},
    skill::{skill_file, skill_files, skill_folder, write_skill, SkillError, SKILL_NAME},
};

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Every file below `folder`, by its path inside it with `/` between the parts. Files whose
/// name starts with a dot are the system's or an editor's, and are left out as in the build.
fn files_below(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(folder: &Path, prefix: &str, files: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(folder).expect("read the folder").flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            if path.is_dir() {
                walk(&path, &format!("{prefix}{name}/"), files);
            } else {
                files.insert(
                    format!("{prefix}{name}"),
                    fs::read(&path).expect("read the file"),
                );
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(folder, "", &mut files);
    files
}

fn main_file() -> String {
    String::from_utf8(skill_file("SKILL.md").expect("SKILL.md").to_vec()).expect("UTF-8")
}

/// The value of one line `key: value` in the front matter of `SKILL.md`.
fn front_matter(key: &str) -> String {
    let text = main_file();
    let mut lines = text.lines();
    assert_eq!(
        lines.next(),
        Some("---"),
        "SKILL.md starts with front matter"
    );
    lines
        .take_while(|line| *line != "---")
        .find_map(|line| line.strip_prefix(&format!("{key}: ")))
        .unwrap_or_else(|| panic!("the front matter of SKILL.md has no line `{key}: `"))
        .to_owned()
}

#[test]
fn the_program_carries_the_folder_of_the_repository() {
    let on_disk = files_below(&repository().join("skills").join(SKILL_NAME));
    let embedded: BTreeMap<String, Vec<u8>> = skill_files()
        .map(|name| (name.to_owned(), skill_file(name).expect("listed").to_vec()))
        .collect();
    assert_eq!(
        embedded.keys().collect::<Vec<_>>(),
        on_disk.keys().collect::<Vec<_>>()
    );
    for (name, bytes) in &on_disk {
        assert!(embedded[name] == *bytes, "{name} differs from the build");
    }
}

#[test]
fn the_skill_keeps_to_the_agent_skills_format() {
    // https://agentskills.io/specification: the name is 1 to 64 lowercase letters, digits
    // and single hyphens, and the folder carries the same name.
    let name = front_matter("name");
    assert_eq!(name, SKILL_NAME);
    assert!(name.len() <= 64);
    assert!(name
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'));
    assert!(!name.starts_with('-') && !name.ends_with('-') && !name.contains("--"));

    // The description says what the skill does and when to use it, in 1 to 1024 characters.
    let description = front_matter("description");
    assert!((1..=1024).contains(&description.chars().count()));
    assert!(description.contains("Use this when"));

    // The compatibility note is at most 500 characters.
    assert!(front_matter("compatibility").chars().count() <= 500);

    // The main file stays short; the details are in the references.
    assert!(main_file().lines().count() < 500);
}

#[test]
fn every_reference_the_main_file_names_is_in_the_skill() {
    let text = main_file();
    let mut named = 0;
    for part in text.split('`').skip(1).step_by(2) {
        if !part.starts_with("references/") || part.contains('<') {
            continue;
        }
        named += 1;
        let is_there = if part.ends_with('/') {
            skill_files().any(|file| file.starts_with(part))
        } else {
            skill_file(part).is_some()
        };
        assert!(
            is_there,
            "SKILL.md names `{part}`, which is not in the skill"
        );
    }
    assert!(named > 20, "SKILL.md names its references: found {named}");

    // And the other way round: every guide and page directly under references/ has a line.
    for file in skill_files() {
        if let Some(rest) = file.strip_prefix("references/") {
            if !rest.contains('/') {
                assert!(
                    text.contains(&format!("`{file}`")),
                    "SKILL.md does not say when to read `{file}`"
                );
            }
        }
    }
}

#[test]
fn the_main_file_names_no_product_and_no_model() {
    // The skill is for every agent. Names of products belong in references/agents only.
    let text = main_file().to_lowercase();
    for word in [
        "claude",
        "anthropic",
        "codex",
        "openai",
        "chatgpt",
        "gpt",
        "cursor",
        "copilot",
        "gemini",
        "windsurf",
        "devin",
        "cline",
        "zed",
        "goose",
        "junie",
        "jetbrains",
        "grok",
    ] {
        let found = text
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|token| token == word);
        assert!(!found, "SKILL.md names `{word}`");
    }
}

#[test]
fn the_folder_always_ends_in_the_skills_name() {
    assert_eq!(
        skill_folder(Path::new("/home/me/.agents/skills")),
        Path::new("/home/me/.agents/skills/sc-blackbox")
    );
    assert_eq!(
        skill_folder(Path::new("/home/me/.agents/skills/sc-blackbox")),
        Path::new("/home/me/.agents/skills/sc-blackbox")
    );
}

#[test]
fn writes_every_file_and_a_second_run_writes_nothing() {
    let scratch = tempfile::tempdir().expect("scratch");
    let named = scratch.path().join("skills");

    let first = write_skill(&named, false).expect("first run");
    assert_eq!(first.folder, named.join(SKILL_NAME));
    assert_eq!(first.written.len(), skill_files().count());
    assert!(first.replaced.is_empty() && first.unchanged.is_empty());
    assert!(first.left_alone.is_empty());

    let written = files_below(&first.folder);
    assert_eq!(written.len(), skill_files().count());
    for (name, bytes) in &written {
        assert!(skill_file(name) == Some(bytes.as_slice()), "{name}");
    }

    let second = write_skill(&named, false).expect("second run");
    assert!(second.written.is_empty() && second.replaced.is_empty());
    assert_eq!(second.unchanged.len(), skill_files().count());
}

#[test]
fn a_changed_file_is_not_replaced_unless_told_to() {
    let scratch = tempfile::tempdir().expect("scratch");
    let named = scratch.path().join("skills");
    let folder = write_skill(&named, false).expect("first run").folder;

    let changed = folder.join("SKILL.md");
    fs::write(&changed, "my own notes").expect("change a file");
    let removed = folder.join("references").join("install.md");
    fs::remove_file(&removed).expect("remove a file");

    match write_skill(&named, false) {
        Err(SkillError::Differs { folder: at, files }) => {
            assert_eq!(at, folder);
            assert_eq!(files, ["SKILL.md"]);
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
    // Nothing at all was written: not the changed file, and not the missing one either.
    assert_eq!(fs::read_to_string(&changed).expect("read"), "my own notes");
    assert!(!removed.exists());

    let report = write_skill(&named, true).expect("told to replace");
    assert_eq!(report.replaced, ["SKILL.md"]);
    assert_eq!(report.written, ["references/install.md"]);
    assert_eq!(
        fs::read(&changed).expect("read"),
        skill_file("SKILL.md").expect("embedded")
    );
    assert!(removed.exists());
}

#[test]
fn files_that_are_not_the_skills_are_never_touched() {
    let scratch = tempfile::tempdir().expect("scratch");
    let folder = scratch.path().join(SKILL_NAME);
    fs::create_dir_all(folder.join("references")).expect("folders");
    fs::write(folder.join("notes.md"), "mine").expect("a file of the person's");
    fs::write(folder.join("references").join("mine.md"), "mine too").expect("another");
    // A neighbour of the skill's folder, as other skills are.
    fs::write(scratch.path().join("neighbour.md"), "not yours").expect("a neighbour");

    for replace in [false, true] {
        let report = write_skill(&folder, replace).expect("writes beside them");
        assert_eq!(report.folder, folder);
        assert_eq!(report.left_alone, ["notes.md", "references/mine.md"]);
        assert_eq!(
            fs::read_to_string(folder.join("notes.md")).expect("read"),
            "mine"
        );
        assert_eq!(
            fs::read_to_string(folder.join("references").join("mine.md")).expect("read"),
            "mine too"
        );
        assert_eq!(
            fs::read_to_string(scratch.path().join("neighbour.md")).expect("read"),
            "not yours"
        );
    }
}

#[test]
fn a_file_in_the_way_of_a_folder_stops_everything_before_the_first_write() {
    let scratch = tempfile::tempdir().expect("scratch");
    let folder = scratch.path().join(SKILL_NAME);
    fs::create_dir_all(&folder).expect("folder");
    fs::write(folder.join("references"), "a file where a folder must be").expect("file");

    assert!(matches!(
        write_skill(&folder, true),
        Err(SkillError::Io { .. })
    ));
    assert!(!folder.join("SKILL.md").exists());
}

#[test]
fn a_tilde_the_shell_did_not_expand_is_refused() {
    assert!(matches!(
        write_skill(Path::new("~/.agents/skills"), false),
        Err(SkillError::Tilde)
    ));
    assert!(!Path::new("~").exists(), "no folder named ~ was made");
}

#[test]
fn the_command_says_what_it_wrote() {
    let scratch = tempfile::tempdir().expect("scratch");
    let named = scratch.path().join("skills");
    let count = skill_files().count();

    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::skill(&mut terminal, &named, false));
    let printed = terminal.printed();
    let folder = named.join(SKILL_NAME);
    assert!(printed.contains(&format!(
        "Wrote the skill sc-blackbox to {}",
        folder.display()
    )));
    assert!(printed.contains(&format!("New: {count} files.")));
    assert!(printed.contains(&folder.join("SKILL.md").display().to_string()));

    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::skill(&mut terminal, &named, false));
    assert!(terminal.printed().contains("Nothing was written."));

    fs::write(folder.join("SKILL.md"), "my own notes").expect("change a file");
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(!cli::skill(&mut terminal, &named, false));
    let printed = terminal.printed();
    assert!(printed.starts_with("Nothing was written. 1 file in "));
    assert!(printed.contains("\n  SKILL.md\n"));
    assert!(printed.contains(&format!(
        "run again with --replace: sc-blackbox-mcp skill {} --replace",
        named.display()
    )));

    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::skill(&mut terminal, &named, true));
    assert!(terminal.printed().contains("Replaced: 1 file (SKILL.md)."));
}

#[test]
fn the_install_steps_quote_what_the_command_really_says() {
    // The install steps show the command's answer. It must be the answer of this build.
    let scratch = tempfile::tempdir().expect("scratch");
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::skill(
        &mut terminal,
        &scratch.path().join("skills"),
        false
    ));
    let printed = terminal.printed();
    let steps = String::from_utf8(
        skill_file("references/install.md")
            .expect("the install steps are in the skill")
            .to_vec(),
    )
    .expect("UTF-8");
    for line in printed.lines() {
        // The steps show a run with the folder `skills`, and `/` between the parts.
        let shown = line
            .replace(&scratch.path().display().to_string(), "<scratch>")
            .replace(std::path::MAIN_SEPARATOR, "/")
            .replace("<scratch>/skills", "skills");
        assert!(
            steps.contains(&shown),
            "docs/install-for-agents.md does not show this line of the command: {shown}"
        );
    }
}

#[test]
fn the_command_line_takes_a_folder_and_replace() {
    match Cli::try_parse_from(["sc-blackbox-mcp", "skill", "/somewhere/skills"])
        .expect("a folder")
        .command
    {
        Some(Command::Skill { folder, replace }) => {
            assert_eq!(folder, Path::new("/somewhere/skills"));
            assert!(!replace);
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        Cli::try_parse_from(["sc-blackbox-mcp", "skill", "/somewhere", "--replace"])
            .expect("--replace")
            .command,
        Some(Command::Skill { replace: true, .. })
    ));
    // The folder is always named: the command never picks a place by itself.
    assert!(Cli::try_parse_from(["sc-blackbox-mcp", "skill"]).is_err());
}
