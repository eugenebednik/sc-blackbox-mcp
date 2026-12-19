// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! Fuzz target for the reader of the game's profile file, `passphrase_row` in
//! `src/game_profile.rs`.
//!
//! The file is on the player's disk, and anything may be in it. Reading it never panics,
//! and a passphrase it gives back comes from a row that really stands in the file.

#![no_main]

use libfuzzer_sys::fuzz_target;
use sc_blackbox_mcp::game_profile::{passphrase_row, PASSPHRASE_ROW, ROW_TAG};

fuzz_target!(|data: &[u8]| {
    // As the program reads the file: bytes that are not UTF-8 become U+FFFD.
    let text = String::from_utf8_lossy(data);
    if let Some(secret) = passphrase_row(&text) {
        assert!(
            text.contains(ROW_TAG) && text.contains(PASSPHRASE_ROW),
            "a passphrase from a file without its row: {text:?}"
        );
        // Undoing the escapes of XML only ever makes a text shorter.
        assert!(
            secret.expose().len() <= text.len(),
            "a passphrase longer than the file: {text:?}"
        );
    }
});
