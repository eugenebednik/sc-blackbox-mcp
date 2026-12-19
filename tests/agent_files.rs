// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The files for agents at the top of the repository.
//!
//! `AGENTS.md` is the one place where instructions for agents are written. An agent that
//! reads a file of its own name gets a pointer file: one line that makes it read
//! `AGENTS.md`. These tests fail when a pointer file holds more than that line, when
//! `AGENTS.md` does not say which pointer files there are, and when another instruction
//! file appears beside them, because then two files would say different things one day.
//!
//! The packaging for agents that install plugins is checked here too: each manifest names
//! this version, which one command writes into them, and no entry it brings switches the real
//! game on. The pages show `VERSION` where the program prints its version, so that no release
//! has to change them. So is the oldest Rust
//! that the documents and the badge in `README.md` name: it is the `rust-version` of
//! `Cargo.toml`. The Gemini CLI
//! extension's context file, `gemini-extension.md`, is no instruction file for this
//! repository: it is the short block that the extension gives the people who install it.

use std::{fs, path::PathBuf};

use serde_json::Value;

/// The pointer files: the file, and the one line it holds.
const POINTER_FILES: &[(&str, &str)] =
    &[("CLAUDE.md", "@AGENTS.md"), ("GEMINI.md", "@./AGENTS.md")];

/// Instruction files that agents read and that must not exist here: what they would say
/// belongs in `AGENTS.md`.
const NOT_WANTED: &[&str] = &[
    "AGENT.md",
    "AGENTS.local.md",
    "AGENTS.override.md",
    "CLAUDE.local.md",
    ".claude/CLAUDE.md",
    ".cursorrules",
    ".cursor/rules",
    ".windsurfrules",
    ".windsurf/rules",
    ".clinerules",
    ".goosehints",
    ".rules",
    ".junie/AGENTS.md",
    ".junie/guidelines.md",
    ".github/copilot-instructions.md",
];

/// The manifests that bring the server's entry or the skill to an agent.
const MANIFESTS: &[&str] = &[
    ".claude-plugin/plugin.json",
    "plugin.json",
    "gemini-extension.json",
];

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn path(file: &str) -> PathBuf {
    file.split('/')
        .fold(repository(), |path, part| path.join(part))
}

fn read(file: &str) -> String {
    fs::read_to_string(path(file)).unwrap_or_else(|error| panic!("cannot read {file}: {error}"))
}

fn json(file: &str) -> Value {
    serde_json::from_str(&read(file)).unwrap_or_else(|error| panic!("{file} is not JSON: {error}"))
}

#[test]
fn a_pointer_file_holds_its_pointer_and_nothing_else() {
    for (file, pointer) in POINTER_FILES {
        assert_eq!(
            read(file).trim(),
            *pointer,
            "{file} must hold the one line `{pointer}` and nothing else. Write instructions \
             for agents into AGENTS.md."
        );
    }
}

#[test]
fn agents_md_names_every_pointer_file_and_its_line() {
    let agents = read("AGENTS.md");
    for (file, pointer) in POINTER_FILES {
        assert!(
            agents.contains(&format!("| `{file}` |")),
            "AGENTS.md, \"The pointer files\", has no row for {file}"
        );
        assert!(
            agents.contains(&format!("| `{pointer}` |")),
            "AGENTS.md does not show the line of {file}: {pointer}"
        );
    }
}

#[test]
fn agents_md_has_its_three_parts_and_fits_every_agent() {
    let agents = read("AGENTS.md");
    for heading in [
        "## Part 1. You install SC Blackbox for a person",
        "## Part 2. You build an app with SC Blackbox",
        "## Part 3. You work on this repository",
    ] {
        let part = agents
            .split_once(heading)
            .unwrap_or_else(|| panic!("AGENTS.md has no heading `{heading}`"))
            .1;
        // Each part opens with the one thing to do first.
        assert!(
            part.trim_start().starts_with("**First: "),
            "the part `{heading}` must start with the one thing to do first"
        );
    }
    // Codex stops reading project instructions after 32 KiB (project_doc_max_bytes).
    assert!(
        agents.len() < 32 * 1024,
        "AGENTS.md is {} bytes: keep it under 32 KiB, or the agent with the smallest limit \
         reads only its beginning",
        agents.len()
    );
}

#[test]
fn no_other_instruction_file_for_agents_exists() {
    for file in NOT_WANTED {
        let path = file
            .split('/')
            .fold(repository(), |path, part| path.join(part));
        assert!(
            !path.exists(),
            "{file} exists. Instructions for agents are written in AGENTS.md only; if an \
             agent reads nothing but {file}, make it a pointer file and add it to \
             POINTER_FILES in tests/agent_files.rs and to AGENTS.md."
        );
    }
}

#[test]
fn llms_txt_links_every_guide_and_every_agent_page() {
    // llms.txt is a list of links for agents that read the repository from outside. A new
    // guide or a new agent page must get its line there.
    let llms = read("llms.txt");
    assert!(
        llms.starts_with("# SC Blackbox\n\n> "),
        "a title, then the summary"
    );
    let mut wanted: Vec<String> = Vec::new();
    for group in fs::read_dir(repository().join("guides"))
        .expect("guides")
        .flatten()
    {
        if !group.path().is_dir() {
            continue;
        }
        let group_name = group.file_name().to_string_lossy().into_owned();
        for guide in fs::read_dir(group.path()).expect("a group").flatten() {
            let name = guide.file_name().to_string_lossy().into_owned();
            if name.ends_with(".md") {
                wanted.push(format!("guides/{group_name}/{name}"));
            }
        }
    }
    for page in fs::read_dir(repository().join("docs").join("agents"))
        .expect("docs/agents")
        .flatten()
    {
        wanted.push(format!(
            "docs/agents/{}",
            page.file_name().to_string_lossy()
        ));
    }
    assert!(
        wanted.len() > 20,
        "found the guides and the pages: {}",
        wanted.len()
    );
    for file in wanted {
        assert!(
            llms.contains(&format!("/main/{file})")),
            "llms.txt has no link to {file}"
        );
    }
}

/// The command that writes the version of `Cargo.toml` into every other file that names it.
/// Every failure about the version names it.
const WRITE_THE_VERSION: &str = "cargo test --test agent_files -- --ignored write_the_version";

/// The files besides `Cargo.toml` and `Cargo.lock` that name the version, each with the start
/// of its one line that does: the manifests' field `version`, and the skill's
/// `metadata.version`. The program has to name it there: each agent reads only its own file.
fn version_lines() -> Vec<(&'static str, &'static str)> {
    let mut lines: Vec<(&'static str, &'static str)> = MANIFESTS
        .iter()
        .map(|file| (*file, "  \"version\": \""))
        .collect();
    lines.push(("skills/sc-blackbox/SKILL.md", "  version: \""));
    lines
}

/// The text with `version` as the quoted number of its one line that starts with `start`, or
/// `None` when not exactly one line starts so.
fn with_version(text: &str, start: &str, version: &str) -> Option<String> {
    let mut found = 0;
    let written: String = text
        .split_inclusive('\n')
        .map(|line| {
            match line
                .strip_prefix(start)
                .and_then(|rest| rest.split_once('"'))
            {
                Some((_, after)) => {
                    found += 1;
                    format!("{start}{version}\"{after}")
                }
                None => line.to_owned(),
            }
        })
        .collect();
    (found == 1).then_some(written)
}

#[test]
fn every_manifest_names_this_version_and_this_plugin() {
    // After a new version in Cargo.toml, every file that still has the old one is named
    // in one run, with the command that writes the new one into all of them.
    let version = env!("CARGO_PKG_VERSION");
    let mut old: Vec<String> = Vec::new();
    for file in MANIFESTS {
        let manifest = json(file);
        assert_eq!(manifest["name"], "sc-blackbox", "{file}: name");
        if manifest["version"] != version {
            old.push(format!("{file}: \"version\" is {}", manifest["version"]));
        }
    }
    for (file, start) in version_lines() {
        let text = read(file);
        match with_version(&text, start, version) {
            None => panic!("{file}: no single line starts with {start:?}, so the version cannot be written there"),
            Some(written) if written != text && file.ends_with(".md") => {
                old.push(format!("{file}: metadata.version in the front matter"));
            }
            Some(_) => {}
        }
    }
    assert!(
        old.is_empty(),
        "Cargo.toml has version {version}. These files name another:\n  {}\nWrite it into them with:\n  {WRITE_THE_VERSION}\n",
        old.join("\n  ")
    );
    let marketplace = json(".claude-plugin/marketplace.json");
    assert_eq!(marketplace["plugins"][0]["name"], "sc-blackbox");
    assert_eq!(marketplace["plugins"][0]["source"], "./");
}

/// Writes the version of `Cargo.toml` into every other file that names it. It is ignored in a
/// normal test run: after setting a new version in `Cargo.toml`, start it by name, with
/// [`WRITE_THE_VERSION`]. Cargo writes the version into `Cargo.lock` on the way.
#[test]
#[ignore = "writes into the manifests and the skill: run it by name after a new version in Cargo.toml"]
fn write_the_version() {
    let version = env!("CARGO_PKG_VERSION");
    for (file, start) in version_lines() {
        let text = read(file);
        let written = with_version(&text, start, version)
            .unwrap_or_else(|| panic!("{file}: no single line starts with {start:?}"));
        if written != text {
            fs::write(path(file), written)
                .unwrap_or_else(|error| panic!("cannot write {file}: {error}"));
            println!("wrote {version} into {file}");
        }
    }
}

#[test]
fn the_install_pages_show_the_word_version_in_the_output_they_show() {
    // The output that a page tells the reader to expect is `sc-blackbox-mcp VERSION`, alone on
    // its line or followed by ` for` and the system. A number there would be wrong after the
    // next release. Sentences that say what was tried with a release are not output, and keep
    // their number.
    let mut files = vec![
        "docs/install.md".to_owned(),
        "docs/install-for-agents.md".to_owned(),
    ];
    for entry in fs::read_dir(repository().join("docs").join("agents"))
        .expect("the pages for agents")
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".md") {
            files.push(format!("docs/agents/{name}"));
        }
    }
    let mut numbered = Vec::new();
    for file in &files {
        for (index, line) in read(file).lines().enumerate() {
            let Some(rest) = line.trim().strip_prefix("sc-blackbox-mcp ") else {
                continue;
            };
            let shown = rest.split(' ').next().unwrap_or_default();
            let is_a_version = shown.split('.').count() == 3
                && shown
                    .split('.')
                    .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()));
            let is_output = rest == shown || rest.starts_with(&format!("{shown} for "));
            if is_a_version && is_output {
                numbered.push(format!("{file}, line {}: {}", index + 1, line.trim()));
            }
        }
    }
    assert!(
        numbered.is_empty(),
        "These lines show a version number as output. Write VERSION in its place, so that they stay true after the next release:\n  {}\n",
        numbered.join("\n  ")
    );
}

/// Every version that a text names as the oldest Rust: "Rust 1.89 or newer" in a sentence,
/// and "Rust-1.89%20or%20newer" in the address of the badge. Line breaks count as spaces.
fn minimum_rust_named(text: &str) -> Vec<String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut named = Vec::new();
    for (before, after) in [("Rust ", " or newer"), ("Rust-", "%20or%20newer")] {
        for (at, _) in text.match_indices(before) {
            let rest = &text[at + before.len()..];
            let version: String = rest
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            if !version.is_empty() && rest[version.len()..].starts_with(after) {
                named.push(version);
            }
        }
    }
    named
}

#[test]
fn the_documents_and_the_badge_name_the_minimum_rust_of_cargo_toml() {
    // CI's job msrv builds with the rust-version of Cargo.toml. When it changes, every
    // file that still names the old one is named in one run.
    let minimum = env!("CARGO_PKG_RUST_VERSION");
    let mut files = vec![
        "README.md".to_owned(),
        "AGENTS.md".to_owned(),
        "CONTRIBUTING.md".to_owned(),
    ];
    for folder in ["docs", "docs/agents"] {
        for entry in fs::read_dir(repository().join(folder))
            .expect("a folder of documents")
            .flatten()
        {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".md") {
                files.push(format!("{folder}/{name}"));
            }
        }
    }
    let mut wrong = Vec::new();
    for file in &files {
        for version in minimum_rust_named(&read(file)) {
            if version != minimum {
                wrong.push(format!("{file} names Rust {version}"));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "Cargo.toml has rust-version {minimum}. Write that version in these files too:\n  {}\n",
        wrong.join("\n  ")
    );
    let badge = format!("https://img.shields.io/badge/Rust-{minimum}%20or%20newer-");
    assert!(
        read("README.md").contains(&badge),
        "README.md has no badge for the minimum Rust {minimum}. Its address starts with {badge}"
    );
}

#[test]
fn the_gemini_extension_loads_the_short_block_and_not_agents_md() {
    // Gemini CLI loads an extension's context file into every session of the person who
    // installed it, in every project. Without `contextFileName` it loads the extension's
    // GEMINI.md, which here brings all of AGENTS.md, with the rules for working on this
    // repository. tests/skill_copies.rs checks that the file is the block of
    // docs/agents-snippet.md.
    let context = json("gemini-extension.json")["contextFileName"]
        .as_str()
        .expect("gemini-extension.json names its context file in contextFileName")
        .to_owned();
    assert!(
        context != "AGENTS.md" && !POINTER_FILES.iter().any(|(file, _)| *file == context),
        "the extension must not load {context}: that file is for those who work on this \
         repository"
    );
    let text = read(&context);
    assert!(
        text.starts_with("<!-- sc-blackbox: start -->")
            && text.trim_end().ends_with("<!-- sc-blackbox: end -->"),
        "{context} holds the block of docs/agents-snippet.md and nothing else"
    );
    assert!(
        !text.contains("AGENTS.md") && !text.lines().any(|line| line.starts_with('@')),
        "{context} brings no other file into the session"
    );
    assert!(
        text.len() < 4 * 1024,
        "{context} is in every session of everyone who installs the extension: it is {} \
         bytes, keep it short",
        text.len()
    );
}

#[test]
fn no_packaged_entry_switches_a_real_game_on() {
    // A fresh install reaches only the fake game. So the entry a plugin brings starts the
    // program with no arguments at all: --live is the person's own decision.
    for file in [
        ".claude-plugin/plugin.json",
        "mcp.json",
        "gemini-extension.json",
    ] {
        let manifest = json(file);
        let entry = &manifest["mcpServers"]["sc-blackbox"];
        assert!(entry.is_object(), "{file}: no entry mcpServers.sc-blackbox");
        assert_eq!(
            entry["args"],
            Value::Array(Vec::new()),
            "{file}: the entry must have no arguments"
        );
        assert!(
            entry.get("env").is_none(),
            "{file}: the entry sets no environment"
        );
        let command = entry["command"].as_str().expect("a command");
        assert!(
            command == "sc-blackbox-mcp" || command == "${user_config.program}",
            "{file}: the command is the program, found by its name or by the path the \
             person gave: {command}"
        );
    }
    assert_eq!(
        json(".claude-plugin/plugin.json")["userConfig"]["program"]["default"],
        "sc-blackbox-mcp"
    );
}
