// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The telemetry API module: CIG's game telemetry service.
//!
//! The game hosts a gRPC service on the player's computer. This module offers everything
//! this server knows about it:
//!
//! - the SDK's reference and documents (through the generic `sdk_*` tools);
//! - [`mock`]: the fake game, which is the SDK's mock server;
//! - [`published`]: the game's actions as CIG publishes them;
//! - [`connection`]: the connection, which is the SDK client's own game task;
//! - [`read`]: frames, the SDK's field catalog, samples, events and the tracked contract;
//! - [`actions`]: the list of actions and triggering one;
//! - [`capture`]: capture files;
//! - [`constants`]: the client's numbers and rules.
//!
//! All of them share one [`Telemetry`]: at most one fake game and one connection.

pub mod actions;
pub mod capture;
pub mod connection;
pub mod constants;
pub mod frames;
pub mod mock;
pub mod published;
pub mod read;
pub mod scenario;
pub mod status;

use std::sync::{Arc, Mutex};

use crate::{
    api::{embedded_guides, ApiModule, Guide, OtherName},
    docs::{DocKind, Document},
    env::Env,
    tool::ToolDef,
};

/// What the telemetry tools share: the switches, one fake game and one connection.
pub struct Telemetry {
    /// What the person switched on, and the services.
    pub env: Arc<Env>,
    /// Starting and stopping happen one at a time.
    lifecycle: tokio::sync::Mutex<()>,
    mock: Mutex<Option<Arc<mock::RunningMock>>>,
    /// Counts the fake games started, so that a connection can wait for one that is
    /// starting.
    mock_starts: tokio::sync::watch::Sender<u64>,
    connection: Mutex<Option<Arc<connection::Connection>>>,
    next_connection_id: Mutex<u64>,
    /// The last refusal of a passphrase by each address: what was sent, and when. Kept in
    /// memory only, so that the same passphrase is not sent to the same address again at once.
    rejected: Mutex<Option<connection::Refusals>>,
    /// One confirmation window at a time.
    confirm_gate: tokio::sync::Mutex<()>,
    /// When the last probe of a game ended. Probes of a game go one at a time, with the
    /// SDK's gap between two.
    last_game_probe: tokio::sync::Mutex<Option<std::time::Instant>>,
}

impl Telemetry {
    /// The shared state with no fake game and no connection.
    pub fn new(env: Arc<Env>) -> Self {
        Self {
            env,
            lifecycle: tokio::sync::Mutex::new(()),
            mock: Mutex::new(None),
            mock_starts: tokio::sync::watch::Sender::new(0),
            connection: Mutex::new(None),
            next_connection_id: Mutex::new(0),
            rejected: Mutex::new(None),
            confirm_gate: tokio::sync::Mutex::new(()),
            last_game_probe: tokio::sync::Mutex::new(None),
        }
    }

    /// Closes the connection and stops the fake game. Called when the server ends.
    pub async fn shut_down(&self) {
        self.disconnect().await;
        self.stop_mock().await;
    }
}

/// The SDK release the schemas, documents and crates of this module come from.
pub const SDK_RELEASE: &str = "sc-5.0.4";

/// The compiled telemetry schemas, with their comments.
pub const DESCRIPTOR_SET: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/telemetry.desc"));

/// The full name of the message every telemetry frame is.
pub const FRAME_MESSAGE: &str = "sc.game.telemetry.v1.TelemetryStreamResponse";

macro_rules! sdk_file {
    ($path:literal) => {
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/sdk/sc-5.0.4/", $path))
    };
}

/// The SDK's documents, copied unchanged from the release.
pub fn documents() -> Vec<Document> {
    vec![
        Document::new(
            "telemetry-service",
            "The telemetry service: switch it on, connect, the passphrase, status codes",
            "docs/telemetry-service.md",
            DocKind::Markdown,
            sdk_file!("docs/telemetry-service.md"),
        ),
        Document::new(
            "rust-crates",
            "The four Rust crates: client, field catalog, mock, schema types",
            "docs/rust-crates.md",
            DocKind::Markdown,
            sdk_file!("docs/rust-crates.md"),
        ),
        Document::new(
            "schemas",
            "Schema versions and what may change between game patches",
            "SCHEMAS.md",
            DocKind::Markdown,
            sdk_file!("SCHEMAS.md"),
        ),
        Document::new(
            "sdk-version",
            "Which game version this SDK release matches",
            "SDK_VERSION.md",
            DocKind::Markdown,
            sdk_file!("SDK_VERSION.md"),
        ),
        Document::new(
            "readme",
            "The SDK's README: what the SDK contains",
            "README.md",
            DocKind::Markdown,
            sdk_file!("README.md"),
        ),
        Document::new(
            "licence",
            "The Star Citizen Developer Terms: what you may build and how",
            "LICENSE",
            DocKind::NumberedText,
            sdk_file!("LICENSE"),
        ),
        Document::new(
            "notice",
            "The notice that must stay with copies of SDK files",
            "NOTICE",
            DocKind::Whole,
            sdk_file!("NOTICE"),
        ),
        Document::new(
            "trademarks",
            "Names and marks: what you may and may not use",
            "TRADEMARKS.md",
            DocKind::Markdown,
            sdk_file!("TRADEMARKS.md"),
        ),
        Document::new(
            "contributing",
            "How to contribute to the SDK itself",
            "CONTRIBUTING.md",
            DocKind::Markdown,
            sdk_file!("CONTRIBUTING.md"),
        ),
        Document::new(
            "api-proto",
            "The schema file of the service and its three calls",
            "crates/sc-telemetry-proto/proto/sc/game/telemetry/v1/api.proto",
            DocKind::Whole,
            sdk_file!("crates/sc-telemetry-proto/proto/sc/game/telemetry/v1/api.proto"),
        ),
        Document::new(
            "types-proto",
            "The schema file of every telemetry message and enum",
            "crates/sc-telemetry-proto/proto/sc/game/telemetry/v1/types.proto",
            DocKind::Whole,
            sdk_file!("crates/sc-telemetry-proto/proto/sc/game/telemetry/v1/types.proto"),
        ),
    ]
}

/// The telemetry API module.
pub struct TelemetryModule {
    state: Arc<Telemetry>,
}

impl TelemetryModule {
    /// The module, with its own fake game and connection.
    pub fn new(env: Arc<Env>) -> Self {
        Self {
            state: Arc::new(Telemetry::new(env)),
        }
    }

    /// The state the module's tools share.
    pub fn state(&self) -> Arc<Telemetry> {
        self.state.clone()
    }
}

impl ApiModule for TelemetryModule {
    fn id(&self) -> &str {
        "telemetry"
    }

    fn title(&self) -> &str {
        "Game telemetry"
    }

    fn summary(&self) -> &str {
        "A gRPC service the game hosts on the player's own computer (127.0.0.1:2942). It streams \
         frames about the vehicle, weapons, the player's character and the game, and can trigger \
         allowlisted game actions that the player starts."
    }

    fn sdk_release(&self) -> &str {
        SDK_RELEASE
    }

    fn descriptor_set(&self) -> &[u8] {
        DESCRIPTOR_SET
    }

    fn documents(&self) -> Vec<Document> {
        documents()
    }

    fn guides(&self) -> Vec<Guide> {
        embedded_guides(self.id())
    }

    fn tools(&self) -> Vec<ToolDef> {
        let mut tools = mock::tools(self.state.clone());
        tools.extend(connection::tools(self.state.clone()));
        tools.extend(read::tools(self.state.clone()));
        tools.extend(actions::tools(self.state.clone()));
        tools.extend(capture::tools(self.state.clone()));
        tools.extend(constants::tools(self.state.clone()));
        tools
    }

    fn first_steps(&self) -> Vec<String> {
        vec![
            "telemetry_mock_start, then telemetry_connect with target \"mock\": a fake game to test against.".to_owned(),
            "telemetry_frame and telemetry_fields: what the service sends, raw and through the SDK's field catalog.".to_owned(),
            "telemetry_client_constants: timeouts, backoff and statuses to copy into a client.".to_owned(),
        ]
    }

    fn beyond_the_schemas(&self) -> Option<String> {
        Some(
            "Names from CIG's Rust crates are not in the schemas: telemetry_client_constants lists the connection statuses, client errors, time-outs, backoff and the passphrase rule with their values, and sdk_docs with topic \"rust-crates\" describes the crates. The ids of the SDK's field catalog are in telemetry_field_catalog."
                .to_owned(),
        )
    }

    fn other_names(&self) -> Vec<OtherName> {
        actions::names()
    }
}
