//! The `sc-blackbox-mcp` program. See the library documentation for what it does.
//!
//! This file only wires the real services: the system's key store, the confirmation
//! window of the operating system, the passphrase from the environment variable, the
//! user's settings file and the places where the game's profile is on this computer.
//! Nothing here, and nothing on the command line or in the environment, can replace the
//! confirmation window with something else.

use std::{process::ExitCode, sync::Arc};

use clap::Parser;
use sc_blackbox_mcp::{
    cli::{default_game_address, run, Cli, Services},
    confirm::NativeConfirm,
    game_profile::places_on_this_computer,
    secrets::{KeyringStore, Secret, PASSPHRASE_ENV},
    settings::SettingsFile,
};

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let services = Services {
        secrets: Arc::new(KeyringStore),
        confirm: Arc::new(NativeConfirm),
        env_passphrase: std::env::var(PASSPHRASE_ENV).ok().map(Secret::new),
        game_address: default_game_address(),
        game_address_named: false,
        settings: SettingsFile::for_this_user(),
        game_places: places_on_this_computer(),
        game_folder: None,
    };
    ExitCode::from(run(cli, services).await)
}
