// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! Fuzz target for the reader of the site's answer to the daily version check,
//! `read_latest` and `Version::parse` in `src/version.rs`.
//!
//! The answer comes from the network. Reading never panics. A version that is read is
//! written as short text that reads as the same version again, so the notice names what
//! the site said and nothing else: digits, dots, and letters, digits and `-` in its label.

#![no_main]

use libfuzzer_sys::fuzz_target;
use sc_blackbox_mcp::version::{read_latest, Version};

fuzz_target!(|data: &[u8]| {
    let found =
        read_latest(data).or_else(|| std::str::from_utf8(data).ok().and_then(Version::parse));
    let Some(version) = found else {
        return;
    };
    let written = version.to_string();
    assert_eq!(
        Version::parse(&written).as_ref(),
        Some(&version),
        "{written:?}"
    );
    assert!(written.len() <= 64, "{written:?}");
    assert!(
        written
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-'),
        "{written:?}"
    );
});
