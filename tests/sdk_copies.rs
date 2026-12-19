// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The copies of CIG's SDK files: unchanged, with the licence and the notice beside them,
//! and the same files the pinned crates were built from.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use sha2::{Digest, Sha256};

const RELEASE: &str = "sc-5.0.4";

fn copies_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("sdk")
        .join(RELEASE)
}

/// The file names and hashes of the table in `PROVENANCE.md`.
fn recorded_hashes() -> BTreeMap<String, String> {
    let provenance =
        fs::read_to_string(copies_dir().join("PROVENANCE.md")).expect("PROVENANCE.md exists");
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
    let recorded = recorded_hashes();
    assert_eq!(recorded.len(), 11, "the table lists every copied file");
    for (file, hash) in &recorded {
        let bytes = fs::read(copies_dir().join(file))
            .unwrap_or_else(|error| panic!("{file} is missing: {error}"));
        let actual: String = Sha256::digest(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(&actual, hash, "{file} was changed after it was copied");
    }
}

#[test]
fn nothing_is_in_the_folder_that_the_table_does_not_list() {
    let mut found = Vec::new();
    files_below(&copies_dir(), &copies_dir(), &mut found);
    found.sort();
    let mut expected: Vec<String> = recorded_hashes().into_keys().collect();
    expected.push("PROVENANCE.md".to_owned());
    expected.sort();
    assert_eq!(found, expected);
}

#[test]
fn the_licence_and_the_notice_of_cig_are_beside_the_copies() {
    let licence = fs::read_to_string(copies_dir().join("LICENSE")).expect("LICENSE");
    assert!(licence.contains("Star Citizen Developer Terms"));
    let notice = fs::read_to_string(copies_dir().join("NOTICE")).expect("NOTICE");
    assert!(notice.contains("Cloud Imperium"));
    let provenance = fs::read_to_string(copies_dir().join("PROVENANCE.md")).expect("provenance");
    assert!(
        provenance.contains(RELEASE),
        "it says which release the copies come from"
    );
    assert!(provenance.contains("unchanged"));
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
    for file in recorded_hashes().keys() {
        let copy = fs::read(copies_dir().join(file)).expect("the copy");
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
