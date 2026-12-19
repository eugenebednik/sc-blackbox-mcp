// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The `sc-blackbox-mcp` program. See the library documentation for what it does.
//!
//! This file only wires the real services: the system's key store, the confirmation
//! window of the operating system, the passphrase from the environment variable, the
//! user's settings file, the places where the game's profile is on this computer, and the
//! system's curl for the daily version check and `update`.
//! Nothing here, and nothing on the command line or in the environment, can replace the
//! confirmation window with something else.

use std::{process::ExitCode, sync::Arc};

use clap::{error::ErrorKind, Parser};
use sc_blackbox_mcp::{
    cli::{default_game_address, newer_version_line, run, Cli, Services},
    confirm::NativeConfirm,
    game_profile::places_on_this_computer,
    secrets::{KeyringStore, Secret, PASSPHRASE_ENV},
    settings::SettingsFile,
    update::{home_folder, this_program},
    version::VERSION_CHECK_ENV,
    web::SystemCurl,
};

#[tokio::main]
async fn main() -> ExitCode {
    let parsed = Cli::try_parse();
    let services = Services {
        secrets: Arc::new(KeyringStore),
        confirm: Arc::new(NativeConfirm),
        env_passphrase: std::env::var(PASSPHRASE_ENV).ok().map(Secret::new),
        game_address: default_game_address(),
        game_address_named: false,
        settings: SettingsFile::for_this_user(),
        game_places: places_on_this_computer(),
        game_folder: None,
        web: Arc::new(SystemCurl),
        version_check_env: std::env::var(VERSION_CHECK_ENV).ok(),
        program: this_program(),
        home: home_folder(),
    };
    let cli = match parsed {
        Ok(cli) => cli,
        Err(error) if error.kind() == ErrorKind::DisplayVersion => {
            let _ = error.print();
            // What the last daily check found goes to standard error, so that standard
            // output stays the version alone.
            if let Some(line) = newer_version_line(&services) {
                eprintln!("{line}");
            }
            return ExitCode::SUCCESS;
        }
        Err(error) => error.exit(),
    };
    ExitCode::from(run(cli, services).await)
}
