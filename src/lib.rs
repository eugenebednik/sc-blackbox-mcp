// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! sc-blackbox-mcp: an MCP server for developers who build apps and tools for Star Citizen
//! on CIG's development APIs.
//!
//! This project is unofficial and independent. It is neither endorsed nor supported by
//! Roberts Space Industries or Cloud Imperium Games.
//!
//! It is a developer's tool: it helps an AI coding assistant look up the API exactly, test
//! a client against a fake game, and inspect what a real game sends. It is not an assistant
//! for playing the game.
//!
//! # How it is put together
//!
//! - [`tool`]: what a tool is (name, description, argument schema, handler) and how its
//!   arguments are read.
//! - [`api`]: one [`api::ApiModule`] per API of the SDK, and the [`api::Registry`] that
//!   holds them. Telemetry is the only API today; a new one is one more module.
//! - [`generic`]: the tools that work for every API (`sdk_overview`,
//!   `sdk_reference_search`, `sdk_describe`, `sdk_docs`, `sdk_guide`), built on
//!   [`reference`] (the schemas, read from a descriptor set) and [`docs`] (the SDK's own
//!   documents).
//! - [`telemetry`]: the telemetry API module: the fake game, the connection, reading,
//!   actions, capture files and the client's constants.
//! - [`server`]: the MCP server itself, over standard input and output.
//! - [`env`], [`secrets`], [`confirm`]: what the person switched on, where the game's
//!   passphrase comes from, and the confirmation window.
//! - [`game_profile`], [`settings`]: the game's own copy of the passphrase in its profile
//!   on this computer, and the person's choice to use it.
//! - [`cli`]: the commands for people: `setup`, `doctor`, `mock`, `skill`, `update`.
//! - [`files`]: how a file that a caller names is made or replaced without following a
//!   link, and how a place on another computer is told.
//! - [`skill`]: the skill for agents, embedded from `skills/sc-blackbox`, and the code that
//!   writes it into an agent's skills folder.
//! - [`version`], [`update`], [`web`]: the daily version check and its notice, the
//!   `update` command, and the one way to a web address that both use.
//!
//! # The rules built into the code
//!
//! 1. The fake game is the default. A real game can be reached only when the person
//!    started the server with `--live` ([`env::Env::live`]).
//! 2. An action reaches a real game only with `--live-actions` as well, and then only
//!    after the person confirmed that single action in a window ([`confirm`]).
//! 3. The passphrase of a real game is never a tool argument and never part of an answer,
//!    a log line or an error ([`secrets`]). The server only reads the game's profile and
//!    never writes to anything of the game ([`game_profile`]).
//! 4. The server connects to nothing but the telemetry address it was told to use, and,
//!    once a day at most, the project's own site for the number of the newest version
//!    ([`version`]). That check sends nothing about the person or the game, and
//!    `SC_BLACKBOX_VERSION_CHECK=off` or `setup --version-check off` switches it off. Only
//!    `sc-blackbox-mcp update`, which a person types, downloads anything ([`update`]).
//! 5. A capture file is written only where asked, and stays on this computer.

#![forbid(unsafe_op_in_unsafe_fn)]
#![warn(missing_docs)]

pub mod api;
pub mod cli;
pub mod confirm;
pub mod docs;
pub mod dynjson;
pub mod env;
pub mod files;
pub mod game_profile;
pub mod generic;
pub mod redact;
pub mod reference;
pub mod secrets;
pub mod server;
pub mod settings;
pub mod skill;
pub mod telemetry;
pub mod tool;
pub mod update;
pub mod version;
pub mod web;

/// The name this server gives itself to MCP clients.
pub const SERVER_NAME: &str = "sc-blackbox";

/// The server's version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The platform this program was built for, such as `x86_64-pc-windows-msvc`.
pub const BUILD_TARGET: &str = env!("SC_BLACKBOX_TARGET");

/// The line every document and the overview carry.
pub const DISCLAIMER: &str = "This project is unofficial and independent. It is neither endorsed nor supported by Roberts Space Industries or Cloud Imperium Games.";
