// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! Fuzz target for the reader of a telemetry address, `parse_address` in `src/env.rs`.
//!
//! An agent hands the address as a tool argument, and what the reader makes of it decides
//! whether a real game may be reached. Reading never panics. An address that is accepted
//! is written as text that reads as the same address again, so what was checked is what
//! is dialled, and that text is only a host and a port.

#![no_main]

use libfuzzer_sys::fuzz_target;
use sc_blackbox_mcp::env::parse_address;

fuzz_target!(|data: &[u8]| {
    // A tool argument is a JSON string, so it is always UTF-8.
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(address) = parse_address(text) else {
        return;
    };
    let written = address.to_string();
    assert_eq!(
        parse_address(&written).as_ref(),
        Ok(&address),
        "{text:?} was read as {written:?}"
    );
    assert_ne!(address.port(), 0, "{text:?}");
    assert!(
        !written
            .contains(|character: char| character.is_whitespace() || "/\\@?#%".contains(character)),
        "{text:?} was read as {written:?}"
    );
});
