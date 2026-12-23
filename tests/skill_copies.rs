// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The copies inside the skill.
//!
//! The skill in `skills/sc-blackbox` carries its documents and one example app, so that an
//! agent that has nothing but the skill's folder can read them and copy from them. Each of
//! them is a copy, byte for byte, of a file that is kept somewhere else in this repository:
//!
//! | In `skills/sc-blackbox/` | Copied from |
//! |---|---|
//! | `references/<id>.md` | `guides/<group>/<id>.md`, every guide |
//! | `references/install.md` | `docs/install-for-agents.md` |
//! | `references/agents/<agent>.md` | `docs/agents/<agent>.md`, every page |
//! | `references/agents-snippet.md` | `docs/agents-snippet.md` |
//! | `references/sdk/LICENSE`, `NOTICE` | `sdk/<release>/LICENSE`, `sdk/<release>/NOTICE` |
//! | `references/sdk/proto/...` | the schema files below `sdk/<release>/crates/sc-telemetry-proto/proto/` |
//! | `assets/phone-dashboard/...` | `examples/phone-dashboard/`: see [`EXAMPLE_PARTS`] |
//! | `assets/phone-dashboard/gitignore`, `gitattributes` | its `.gitignore`, `.gitattributes`: see [`EXAMPLE_DOT_FILES`] |
//! | `LICENSE` | `LICENSE`, this project's licence for its own text and code |
//!
//! One copy is outside the skill: `gemini-extension.md` at the top of the repository is the
//! block of `docs/agents-snippet.md`, between its two marker lines. The Gemini CLI extension
//! loads that file into every session of the person who installed it (`contextFileName` in
//! `gemini-extension.json`), so it holds the short guidance for people who build apps, and
//! not `AGENTS.md`, which is for those who work on this repository.
//!
//! Change the source, never the copy. Then write the copies again with one command:
//!
//! ```text
//! cargo test --test skill_copies -- --ignored write_the_copies
//! ```
//!
//! `copies_match_their_sources` fails when a copy differs from its source, when one is
//! missing, and when the folder holds a file that is neither a copy nor one of the two
//! files written for the skill itself (`SKILL.md` and `references/sdk/README.md`).
//!
//! CIG's files are in the skill once, in `references/sdk`. The example's own copies of
//! them are not carried a second time: SKILL.md says how they get into a copy of the
//! example, and a test here keeps those steps true.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// The command that writes the copies again. Every failure names it.
const WRITE_AGAIN: &str = "cargo test --test skill_copies -- --ignored write_the_copies";

/// The files of the skill that are written for it and are no copies.
const OWN_FILES: &[&str] = &["SKILL.md", "references/sdk/README.md"];

/// The file at the top of the repository that the Gemini CLI extension loads: the block of
/// `docs/agents-snippet.md`.
const EXTENSION_CONTEXT: &str = "gemini-extension.md";

/// The first and the last line of the block in `docs/agents-snippet.md`.
const BLOCK_START: &str = "<!-- sc-blackbox: start -->";
const BLOCK_END: &str = "<!-- sc-blackbox: end -->";

/// Where the schema files are inside an SDK release.
const PROTO_ROOT: &str = "crates/sc-telemetry-proto/proto";

/// The example app the skill carries, as a folder under `examples/`.
const EXAMPLE: &str = "phone-dashboard";

/// The parts of the example that the skill carries: the code, the page, the tests, the
/// files that say what it needs, and the lock file with the versions its tests ran with, so
/// that `npm ci` in a copy fetches those.
const EXAMPLE_PARTS: &[&str] = &[
    "package.json",
    "package-lock.json",
    "tsconfig.json",
    "public",
    "src",
    "test",
];

/// The example's files whose names start with a dot, which the skill carries too: what git
/// must leave out of an app made from the example (`node_modules`, the paired devices), and
/// that git must not change the line ends of CIG's files, whose hashes the tests check. The
/// skill's folder, the copy of it in the program and the site leave out every name that
/// starts with a dot, so the skill carries these without it, and SKILL.md says to put it
/// back.
const EXAMPLE_DOT_FILES: &[&str] = &[".gitattributes", ".gitignore"];

/// The parts of the example that the skill leaves out, and why:
///
/// - `README.md` links to the pictures, which are not carried.
/// - `screenshots` are pictures for people, two megabytes of them.
/// - `node_modules` is what `npm ci` fetches.
/// - `sdk` holds CIG's files. The skill has them once, in `references/sdk`, and SKILL.md
///   says how they get into a copy of the example. Only the example's own note in that
///   folder, `PROVENANCE.md`, is carried.
const EXAMPLE_LEFT_OUT: &[&str] = &["README.md", "screenshots", "node_modules", "sdk"];

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn skill_folder() -> PathBuf {
    repository().join("skills").join("sc-blackbox")
}

fn sorted_children(folder: &Path) -> Vec<PathBuf> {
    let mut children: Vec<PathBuf> = fs::read_dir(folder)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", folder.display()))
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            !path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with('.'))
        })
        .collect();
    children.sort();
    children
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .expect("a file name")
        .to_string_lossy()
        .into_owned()
}

/// Every file below `folder`, by its path inside it with `/` between the parts.
fn files_below(folder: &Path) -> BTreeMap<String, PathBuf> {
    fn walk(folder: &Path, prefix: &str, files: &mut BTreeMap<String, PathBuf>) {
        for child in sorted_children(folder) {
            let name = format!("{prefix}{}", name_of(&child));
            if child.is_dir() {
                walk(&child, &format!("{name}/"), files);
            } else {
                files.insert(name, child);
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(folder, "", &mut files);
    files
}

/// The one SDK release whose files are copied into this repository, such as `sc-5.0.4`.
fn sdk_release() -> PathBuf {
    let releases: Vec<PathBuf> = sorted_children(&repository().join("sdk"))
        .into_iter()
        .filter(|path| path.is_dir() && name_of(path).starts_with("sc-"))
        .collect();
    assert_eq!(
        releases.len(),
        1,
        "one SDK release under sdk/: {releases:?}"
    );
    releases.into_iter().next().expect("one")
}

/// Every copy: its path inside the skill's folder, and the file it is a copy of.
fn copies() -> BTreeMap<String, PathBuf> {
    let root = repository();
    let mut copies: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut add = |copy: String, source: PathBuf| {
        assert!(
            source.is_file(),
            "the source {} is missing",
            source.display()
        );
        let earlier = copies.insert(copy.clone(), source.clone());
        assert!(
            earlier.is_none(),
            "two sources for references of the same name: {copy} from {} and {}",
            source.display(),
            earlier.expect("checked").display()
        );
    };

    for group in sorted_children(&root.join("guides")) {
        if !group.is_dir() {
            continue;
        }
        for guide in sorted_children(&group) {
            if guide.extension().is_some_and(|extension| extension == "md") {
                add(format!("references/{}", name_of(&guide)), guide);
            }
        }
    }

    let docs = root.join("docs");
    add(
        "references/install.md".into(),
        docs.join("install-for-agents.md"),
    );
    add(
        "references/agents-snippet.md".into(),
        docs.join("agents-snippet.md"),
    );
    for page in sorted_children(&docs.join("agents")) {
        add(format!("references/agents/{}", name_of(&page)), page);
    }

    let release = sdk_release();
    add("references/sdk/LICENSE".into(), release.join("LICENSE"));
    add("references/sdk/NOTICE".into(), release.join("NOTICE"));
    for (schema, source) in files_below(&release.join(PROTO_ROOT)) {
        add(format!("references/sdk/proto/{schema}"), source);
    }

    add("LICENSE".into(), root.join("LICENSE"));

    let example = root.join("examples").join(EXAMPLE);
    for part in EXAMPLE_PARTS {
        let source = example.join(part);
        if source.is_dir() {
            for (file, source) in files_below(&source) {
                add(format!("assets/{EXAMPLE}/{part}/{file}"), source);
            }
        } else {
            add(format!("assets/{EXAMPLE}/{part}"), source);
        }
    }
    for dot_file in EXAMPLE_DOT_FILES {
        add(
            format!("assets/{EXAMPLE}/{}", without_dot(dot_file)),
            example.join(dot_file),
        );
    }
    let release_name = name_of(&release);
    add(
        format!("assets/{EXAMPLE}/sdk/{release_name}/PROVENANCE.md"),
        example
            .join("sdk")
            .join(&release_name)
            .join("PROVENANCE.md"),
    );
    copies
}

/// The name a dot file has in the skill: `.gitignore` becomes `gitignore`.
fn without_dot(name: &str) -> &str {
    name.strip_prefix('.')
        .expect("a name that starts with a dot")
}

fn path_in_skill(name: &str) -> PathBuf {
    name.split('/')
        .fold(skill_folder(), |path, part| path.join(part))
}

/// What `gemini-extension.md` must hold: the block of `docs/agents-snippet.md`, from its
/// first marker line to its last, both included, and the end of that line.
fn extension_context() -> Vec<u8> {
    let page = fs::read_to_string(repository().join("docs").join("agents-snippet.md"))
        .expect("docs/agents-snippet.md");
    // The text above the block names the two markers too, inside a sentence: only a line
    // that is the marker and nothing else counts.
    let lines: Vec<&str> = page.lines().collect();
    let start = lines
        .iter()
        .position(|line| *line == BLOCK_START)
        .unwrap_or_else(|| panic!("docs/agents-snippet.md has no line {BLOCK_START}"));
    let length = lines[start..]
        .iter()
        .position(|line| *line == BLOCK_END)
        .unwrap_or_else(|| {
            panic!("docs/agents-snippet.md has no line {BLOCK_END} after {BLOCK_START}")
        });
    let mut block = lines[start..=start + length].join("\n");
    block.push('\n');
    block.into_bytes()
}

#[test]
fn copies_match_their_sources() {
    let copies = copies();
    let mut wrong: Vec<String> = Vec::new();

    for (copy, source) in &copies {
        let source_name = source
            .strip_prefix(repository())
            .expect("inside the repository")
            .display()
            .to_string();
        match fs::read(path_in_skill(copy)) {
            Err(_) => wrong.push(format!("{copy} is missing (a copy of {source_name})")),
            Ok(bytes) if bytes != fs::read(source).expect("read the source") => {
                wrong.push(format!("{copy} differs from {source_name}"));
            }
            Ok(_) => {}
        }
    }
    for file in files_below(&skill_folder()).keys() {
        if !copies.contains_key(file) && !OWN_FILES.contains(&file.as_str()) {
            wrong.push(format!("{file} is a copy of nothing: its source is gone"));
        }
    }
    match fs::read(repository().join(EXTENSION_CONTEXT)) {
        Err(_) => wrong.push(format!(
            "{EXTENSION_CONTEXT} at the top of the repository is missing (the block of \
             docs/agents-snippet.md)"
        )),
        Ok(bytes) if bytes != extension_context() => wrong.push(format!(
            "{EXTENSION_CONTEXT} at the top of the repository differs from the block of \
             docs/agents-snippet.md"
        )),
        Ok(_) => {}
    }

    assert!(
        wrong.is_empty(),
        "The copies in skills/sc-blackbox are not what their sources are:\n  {}\n\
         Change the source, not the copy, then write the copies again:\n  {WRITE_AGAIN}\n",
        wrong.join("\n  ")
    );
}

#[test]
fn every_part_of_the_example_is_carried_or_left_out_on_purpose() {
    // A new file or folder in the example must be put on one of the two lists, so that
    // nobody finds out from an agent that the skill's copy cannot run.
    for child in sorted_children(&repository().join("examples").join(EXAMPLE)) {
        let name = name_of(&child);
        assert!(
            EXAMPLE_PARTS.contains(&name.as_str()) || EXAMPLE_LEFT_OUT.contains(&name.as_str()),
            "examples/{EXAMPLE}/{name} is new. Add it to EXAMPLE_PARTS in \
             tests/skill_copies.rs when the example needs it to run, else to EXAMPLE_LEFT_OUT."
        );
    }
}

#[test]
fn the_skill_says_how_cigs_files_get_into_a_copy_of_the_example() {
    // The example reads CIG's schema files from a folder of its own, which the skill does
    // not carry twice. SKILL.md must name that folder exactly, and the example must still
    // look there.
    let release = name_of(&sdk_release());
    let wanted = format!("sdk/{release}/{PROTO_ROOT}");
    let client = fs::read_to_string(path_in_skill(&format!(
        "assets/{EXAMPLE}/src/telemetry-client.ts"
    )))
    .expect("the example's client");
    assert!(
        client.contains(&format!("../{wanted}")),
        "the example no longer reads the schema files from {wanted}: change the steps in \
         SKILL.md, \"The example app in this skill\""
    );
    let main_file = fs::read_to_string(path_in_skill("SKILL.md")).expect("SKILL.md");
    for needed in [
        format!("assets/{EXAMPLE}"),
        wanted.clone(),
        "references/sdk/proto".to_owned(),
        "references/sdk/LICENSE".to_owned(),
        "references/sdk/NOTICE".to_owned(),
    ] {
        assert!(
            main_file.contains(&needed),
            "SKILL.md, \"The example app in this skill\", does not name {needed}"
        );
    }
    // The guides call the client by the name it has in the other example. SKILL.md says
    // that the two are the same file, so that must stay true.
    let other = repository()
        .join("examples")
        .join("typescript")
        .join("src")
        .join("telemetry-client.ts");
    assert_eq!(
        fs::read(&other).expect("examples/typescript/src/telemetry-client.ts"),
        client.as_bytes(),
        "the two examples' telemetry-client.ts differ: SKILL.md says they are the same file"
    );
}

#[test]
fn the_skill_says_how_the_dot_files_get_their_names_back() {
    // Without the dot, git takes no notice of the file, and the copy commits node_modules
    // and the paired devices.
    let main_file = fs::read_to_string(path_in_skill("SKILL.md")).expect("SKILL.md");
    for dot_file in EXAMPLE_DOT_FILES {
        let step = format!("mv APP/{} APP/{dot_file}", without_dot(dot_file));
        assert!(
            main_file.contains(&step),
            "SKILL.md, \"The example app in this skill\", does not say: {step}"
        );
    }
}

#[test]
fn the_skill_says_which_release_the_sdk_files_are_from() {
    let release = name_of(&sdk_release());
    let note = fs::read_to_string(path_in_skill("references/sdk/README.md"))
        .expect("references/sdk/README.md");
    assert!(
        note.contains(&format!("`{release}`")),
        "references/sdk/README.md names the release {release}"
    );
    for copy in copies().keys() {
        if let Some(file) = copy.strip_prefix("references/sdk/") {
            assert!(
                note.contains(&format!("`{file}`")),
                "references/sdk/README.md lists `{file}`"
            );
        }
    }

    let main_file = fs::read_to_string(path_in_skill("SKILL.md")).expect("SKILL.md");
    assert!(
        main_file.contains(&format!("sdk-release: \"{release}\"")),
        "the front matter of SKILL.md names the release {release}"
    );
}

/// Writes every copy again and removes the copies whose source is gone. It is not part of
/// a normal test run: start it by name, with the command at the top of this file.
#[test]
#[ignore = "writes into skills/sc-blackbox: run it by name after changing a source"]
fn write_the_copies() {
    let copies = copies();
    let mut changed = 0;
    for (copy, source) in &copies {
        let target = path_in_skill(copy);
        let bytes = fs::read(source).expect("read the source");
        if fs::read(&target).is_ok_and(|present| present == bytes) {
            continue;
        }
        fs::create_dir_all(target.parent().expect("a parent")).expect("make the folder");
        fs::write(&target, bytes).expect("write the copy");
        println!("wrote {copy}");
        changed += 1;
    }
    for (file, path) in files_below(&skill_folder()) {
        if !copies.contains_key(&file) && !OWN_FILES.contains(&file.as_str()) {
            fs::remove_file(&path).expect("remove a copy whose source is gone");
            println!("removed {file}");
            changed += 1;
        }
    }
    let context = repository().join(EXTENSION_CONTEXT);
    let block = extension_context();
    if !fs::read(&context).is_ok_and(|present| present == block) {
        fs::write(&context, block).expect("write the extension's context");
        println!("wrote {EXTENSION_CONTEXT} at the top of the repository");
        changed += 1;
    }
    println!("{} copies, {changed} written or removed", copies.len() + 1);
}
