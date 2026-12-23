// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The copies of CIG's files: unchanged, with the licence and the notice beside them. The
//! SDK's are the same files the pinned crates were built from. CIG's list of actions comes
//! from its Stream Deck plugin, StarDeck.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use sha2::{Digest, Sha256};

const RELEASE: &str = "sc-5.0.4";
const STARDECK: &str = "stardeck-v1.0.1";

/// Each folder of copies, the release its `PROVENANCE.md` names, and how many files it has.
const FOLDERS: [(&str, &str, usize); 2] = [(RELEASE, RELEASE, 11), (STARDECK, "v1.0.1", 3)];

fn copies_dir(folder: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("sdk")
        .join(folder)
}

/// The file names and hashes of the table in `PROVENANCE.md`.
fn recorded_hashes(folder: &str) -> BTreeMap<String, String> {
    let provenance =
        fs::read_to_string(copies_dir(folder).join("PROVENANCE.md")).expect("PROVENANCE.md exists");
    provenance
        .lines()
        .filter_map(|line| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            let [_, file, hash, _] = cells.as_slice() else {
                return None;
            };
            let file = file.strip_prefix('`')?.strip_suffix('`')?;
            let hash = hash.strip_prefix('`')?.strip_suffix('`')?;
            (hash.len() == 64).then(|| (file.to_owned(), hash.to_owned()))
        })
        .collect()
}

/// Every file below `dir`, as a path relative to it.
fn files_below(dir: &Path, root: &Path, found: &mut Vec<String>) {
    for entry in fs::read_dir(dir).expect("a readable folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            files_below(&path, root, found);
        } else {
            let relative = path.strip_prefix(root).expect("below the root");
            found.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
}

#[test]
fn every_copy_has_the_hash_that_was_recorded_when_it_was_copied() {
    for (folder, _, files) in FOLDERS {
        let recorded = recorded_hashes(folder);
        assert_eq!(
            recorded.len(),
            files,
            "the table of {folder} lists every file"
        );
        for (file, hash) in &recorded {
            let bytes = fs::read(copies_dir(folder).join(file))
                .unwrap_or_else(|error| panic!("{folder}/{file} is missing: {error}"));
            let actual: String = Sha256::digest(&bytes)
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            assert_eq!(
                &actual, hash,
                "{folder}/{file} was changed after it was copied"
            );
        }
    }
}

#[test]
fn nothing_is_in_a_folder_that_its_table_does_not_list() {
    let mut folders: Vec<String> = fs::read_dir(copies_dir(""))
        .expect("the folder sdk/")
        .map(|entry| entry.expect("an entry"))
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    folders.sort();
    assert_eq!(folders, FOLDERS.map(|(folder, _, _)| folder));
    for folder in folders {
        let mut found = Vec::new();
        files_below(&copies_dir(&folder), &copies_dir(&folder), &mut found);
        found.sort();
        let mut expected: Vec<String> = recorded_hashes(&folder).into_keys().collect();
        expected.push("PROVENANCE.md".to_owned());
        expected.sort();
        assert_eq!(found, expected);
    }
}

#[test]
fn the_licence_and_the_notice_of_cig_are_beside_the_copies() {
    for (folder, release, _) in FOLDERS {
        let read = |file: &str| {
            fs::read_to_string(copies_dir(folder).join(file))
                .unwrap_or_else(|error| panic!("{folder}/{file}: {error}"))
        };
        assert!(read("LICENSE").contains("Star Citizen Developer Terms"));
        assert!(read("NOTICE").contains("Cloud Imperium"));
        let provenance = read("PROVENANCE.md");
        assert!(
            provenance.contains(&format!("release tag\n`{release}`"))
                || provenance.contains(&format!("release tag `{release}`")),
            "it says which release the copies come from"
        );
        assert!(provenance.contains("unchanged"));
    }
}

/// The folder cargo fetched the pinned SDK into: the root of CIG's repository at the tag.
fn pinned_sdk_checkout() -> PathBuf {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let output = Command::new(cargo)
        // Only this platform's packages, so that nothing has to be downloaded.
        .args(["metadata", "--format-version", "1", "--offline"])
        .args(["--filter-platform", sc_blackbox_mcp::BUILD_TARGET])
        .arg("--manifest-path")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
        .output()
        .expect("cargo metadata runs");
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("cargo metadata prints JSON");
    let package = metadata["packages"]
        .as_array()
        .expect("packages")
        .iter()
        .find(|package| package["name"] == "sc-telemetry-proto")
        .expect("the pinned schema crate is a dependency");
    assert!(
        package["source"]
            .as_str()
            .is_some_and(|source| source.contains(&format!("tag={RELEASE}"))),
        "the crate is pinned to the tag {RELEASE}: {}",
        package["source"]
    );
    let manifest = PathBuf::from(package["manifest_path"].as_str().expect("manifest_path"));
    // <checkout>/crates/sc-telemetry-proto/Cargo.toml
    manifest
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .expect("the crate sits two folders below the repository root")
        .to_path_buf()
}

#[test]
fn every_copy_is_the_file_the_pinned_crates_were_built_from() {
    let checkout = pinned_sdk_checkout();
    for file in recorded_hashes(RELEASE).keys() {
        let copy = fs::read(copies_dir(RELEASE).join(file)).expect("the copy");
        let pinned = fs::read(checkout.join(file))
            .unwrap_or_else(|error| panic!("{file} is not in the pinned SDK: {error}"));
        assert!(
            copy == pinned,
            "{file} differs from the file in the pinned SDK at {}",
            checkout.display()
        );
    }
}

#[test]
fn all_four_sdk_crates_are_pinned_to_the_same_tag() {
    let manifest = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
        .expect("manifest");
    for name in [
        "sc-telemetry-client",
        "sc-field-catalog",
        "sc-telemetry-mock",
        "sc-telemetry-proto",
    ] {
        let line = manifest
            .lines()
            .find(|line| line.starts_with(&format!("{name} = ")))
            .unwrap_or_else(|| panic!("{name} is a dependency"));
        assert!(
            line.contains(&format!("tag = \"{RELEASE}\"")),
            "{name} is pinned to {RELEASE}: {line}"
        );
    }
}
