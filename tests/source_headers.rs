// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! Every source file of this project names its copyright holder and its licence.
//!
//! The two lines are SPDX tags, in the comment syntax of the file, at its top: after a `#!`
//! line or `<!doctype html>` when the file has one.
//!
//! ```text
//! // SPDX-FileCopyrightText: 2026 eugenebednik and contributors
//! // SPDX-License-Identifier: MIT
//! ```
//!
//! Source files are the code of the program, the tests, the fuzz targets, the examples, the
//! site's build and the scripts, the build files of ClusterFuzzLite and the workflows. Left
//! out are CIG's files, which keep their own licence (`LICENSING.md`), the copies in
//! `skills/sc-blackbox/` and `site/dist/`, which `tests/skill_copies.rs` and the site's
//! check hold to their sources, and what is built or fetched: `target/` and
//! `node_modules/`.

use std::{fs, path::Path, path::PathBuf};

/// The copyright line, the same for every file: the holder that `LICENSE` names.
const COPYRIGHT: &str = "SPDX-FileCopyrightText: 2026 eugenebednik and contributors";
/// The licence line: the MIT License of `LICENSE`.
const LICENCE: &str = "SPDX-License-Identifier: MIT";

/// The folders that hold no source file of this project, by their path in the repository.
const NOT_SOURCES: &[&str] = &[
    "target",
    "fuzz/target",
    "sdk",
    "site/dist",
    "skills/sc-blackbox",
    "examples/typescript/sdk",
    "examples/phone-dashboard/sdk",
];

/// The dot folders that hold source files. Other dot folders are git's, an editor's or a
/// tool's own.
const DOT_FOLDERS: &[&str] = &[".github", ".clusterfuzzlite"];

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Whether the file at `path` in the repository is a source file.
fn is_source(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let code = [".rs", ".ts", ".mjs", ".js", ".css", ".html", ".sh", ".py"]
        .iter()
        .any(|extension| name.ends_with(extension));
    let workflow = path.starts_with(".github/workflows/")
        && (name.ends_with(".yml") || name.ends_with(".yaml"));
    code || workflow || name == "Dockerfile" || path == ".clusterfuzzlite/project.yaml"
}

/// Every source file below `folder`, by its path in the repository.
fn sources(folder: &Path, inside: &str, found: &mut Vec<String>) {
    let mut entries: Vec<_> = fs::read_dir(folder)
        .unwrap_or_else(|error| panic!("{}: {error}", folder.display()))
        .map(|entry| entry.expect("a folder entry"))
        .collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = if inside.is_empty() {
            name.clone()
        } else {
            format!("{inside}/{name}")
        };
        let kind = entry.file_type().expect("the kind of a folder entry");
        if kind.is_dir() {
            let dot = name.starts_with('.') && !DOT_FOLDERS.contains(&path.as_str());
            if !dot && name != "node_modules" && !NOT_SOURCES.contains(&path.as_str()) {
                sources(&entry.path(), &path, found);
            }
        } else if kind.is_file() && is_source(&path) {
            found.push(path);
        }
    }
}

/// The first lines of `text` that are not a `#!` line or the doctype of a page.
fn top(text: &str) -> Vec<&str> {
    text.lines()
        .skip_while(|line| {
            (line.starts_with("#!") && !line.starts_with("#![")) || line.starts_with("<!doctype")
        })
        .take(2)
        .collect()
}

#[test]
fn every_source_file_names_its_copyright_holder_and_its_licence() {
    let mut found = Vec::new();
    sources(&repository(), "", &mut found);
    assert!(
        found.len() > 50,
        "only {} source files were found: is the walk wrong?",
        found.len()
    );

    let wrong: Vec<String> = found
        .iter()
        .filter(|path| {
            let text = fs::read_to_string(repository().join(path)).unwrap_or_default();
            let lines = top(&text);
            !(lines.len() == 2 && lines[0].contains(COPYRIGHT) && lines[1].contains(LICENCE))
        })
        .cloned()
        .collect();
    assert!(
        wrong.is_empty(),
        "These source files do not start with the two SPDX lines:\n  {}\n\
         Put these two lines at the top of each, in its comment syntax (after a #! line or \
         the doctype):\n  {COPYRIGHT}\n  {LICENCE}\n",
        wrong.join("\n  ")
    );
}

#[test]
fn a_file_without_the_lines_is_found() {
    assert!(is_source("src/lib.rs"));
    assert!(is_source(".github/workflows/ci.yml"));
    assert!(is_source(".clusterfuzzlite/Dockerfile"));
    assert!(!is_source("README.md"));
    assert!(!is_source(".github/ISSUE_TEMPLATE/bug.yml"));

    let good = "#!/usr/bin/env node\n// SPDX-FileCopyrightText: 2026 eugenebednik and contributors\n// SPDX-License-Identifier: MIT\n";
    assert_eq!(
        top(good),
        vec![
            "// SPDX-FileCopyrightText: 2026 eugenebednik and contributors",
            "// SPDX-License-Identifier: MIT"
        ]
    );
    assert!(!top("//! A module without the lines.\nfn main() {}\n")[0].contains(COPYRIGHT));
}
