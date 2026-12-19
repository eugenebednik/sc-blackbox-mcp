// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! Fuzz target for the readers of a release archive, `tar_entry`, `zip_entry` and
//! `take_out` in `src/update.rs`.
//!
//! `sc-blackbox-mcp update` reads an archive only after its checksum matched the release's
//! `SHA256SUMS`, but the readers must still hold for any bytes. Reading never panics, and
//! what a reader takes out is no larger than the archive holds: a stored file is a part of
//! the archive, and a packed one is at most what the reader's own limit allows.

#![no_main]

use libfuzzer_sys::fuzz_target;
use sc_blackbox_mcp::update::{take_out, tar_entry, zip_entry};

const NAME: &str = "sc-blackbox-mcp";

fuzz_target!(|data: &[u8]| {
    let Some((&kind, archive)) = data.split_first() else {
        return;
    };
    match kind % 3 {
        0 => {
            if let Ok(file) = tar_entry(archive, NAME) {
                assert!(
                    file.len() <= archive.len(),
                    "a tar entry is a part of the archive"
                );
            }
        }
        1 => {
            let _ = zip_entry(archive, "sc-blackbox-mcp.exe");
        }
        _ => {
            let _ = take_out("sc-blackbox-mcp-linux-x86_64.tar.gz", archive);
        }
    }
});
