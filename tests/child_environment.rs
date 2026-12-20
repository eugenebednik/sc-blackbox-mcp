// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The programs that this program starts never get the game's passphrase: the variable
//! `SC_BLACKBOX_TELEMETRY_PASSPHRASE` is taken out of their environment. This is a test
//! file of its own, because its test sets that variable for its whole process, and every
//! other test in the same file would see it.

use std::path::PathBuf;

use sc_blackbox_mcp::{secrets::PASSPHRASE_ENV, update::run_program};

/// A program of the system that prints its environment, one `NAME=value` a line, and the
/// arguments that make it do so.
fn environment_printer() -> (PathBuf, &'static [&'static str]) {
    if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        (
            PathBuf::from(root).join("System32").join("cmd.exe"),
            &["/C", "set"],
        )
    } else {
        (PathBuf::from("/usr/bin/env"), &[])
    }
}

#[test]
fn the_new_program_that_update_tries_is_started_without_the_passphrase() {
    let made_up = "made-up-passphrase-for-this-test";
    std::env::set_var(PASSPHRASE_ENV, made_up);
    // A variable of no meaning, to show that the rest of the environment does arrive.
    std::env::set_var("SC_BLACKBOX_TEST_NEIGHBOUR", "arrives");

    let (program, arguments) = environment_printer();
    let ran = run_program(&program, arguments).expect("the system's program starts");

    assert!(ran.success, "{}", ran.output);
    assert!(
        ran.output.contains("SC_BLACKBOX_TEST_NEIGHBOUR=arrives"),
        "{}",
        ran.output
    );
    assert!(!ran.output.contains(PASSPHRASE_ENV), "{}", ran.output);
    assert!(!ran.output.contains(made_up), "{}", ran.output);
}
