// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! `setup` and `doctor` with the passphrase in the game's own profile.
//!
//! The game folder is made up, in a temporary directory; the settings file is in another
//! temporary directory; the key store is one in memory; the person at the terminal is a
//! list of answers; and the "game" is CIG's mock server, started by the test. No test
//! reads a real game folder, the real list of running programs, the real settings file or
//! the real key store.

mod common;

use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

use clap::Parser;
use common::{
    counted, fixed_places, no_network, only_named, profile_xml, scratch_settings, MadeUpGame,
    MemoryStore, ScriptedConfirm, ScriptedTerminal,
};
use sc_blackbox_mcp::{
    cli::{self, Cli, Command, Services},
    env::parse_address,
    game_profile::{Places, PlacesFn},
    secrets::Secret,
    settings::Settings,
};
use sc_telemetry_mock::MockServer;

/// Made-up passphrases in the shape the game makes them. They are no real ones.
const IN_PROFILE: &str = "lagoon-sextant-4410-umber";
const TYPED: &str = "granite-ferry-9072-indigo-west";

struct Stage {
    store: Arc<MemoryStore>,
    services: Services,
    /// How often the game's profile was looked for.
    looks: Arc<AtomicUsize>,
    _scratch: tempfile::TempDir,
}

impl Stage {
    fn settings(&self) -> Settings {
        self.services.settings.load().expect("the settings load")
    }

    fn settings_path(&self) -> PathBuf {
        self.services
            .settings
            .path()
            .expect("the settings have a place")
            .to_path_buf()
    }

    fn choose_the_games_profile(&self, game_folder: Option<&Path>) {
        self.services
            .settings
            .save(&Settings {
                passphrase_from_game: true,
                game_folder: game_folder.map(Path::to_path_buf),
                ..Settings::default()
            })
            .expect("the choice is saved");
    }
}

fn new_stage(game_address: &str, places: PlacesFn) -> Stage {
    let store = Arc::new(MemoryStore::default());
    let (scratch, settings) = scratch_settings();
    let (game_places, looks) = counted(places);
    let services = Services {
        secrets: store.clone(),
        confirm: Arc::new(ScriptedConfirm::default()),
        env_passphrase: None,
        game_address: parse_address(game_address).expect("an address"),
        game_address_named: false,
        settings,
        game_places,
        game_folder: None,
        web: no_network(),
        version_check_env: Some("off".to_owned()),
        program: Err("the tests replace no program".to_owned()),
        home: None,
    };
    Stage {
        store,
        services,
        looks,
        _scratch: scratch,
    }
}

async fn start_game(passphrase: &str) -> MockServer {
    MockServer::builder()
        .passphrase(passphrase)
        .actions([("stand_in_press", "stand_in")])
        .start()
        .await
}

/// An address on this computer where nothing listens.
fn dead_address() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = listener.local_addr().expect("an address").to_string();
    drop(listener);
    address
}

fn in_order(printed: &str, lines: &[&str]) {
    let mut from = 0;
    for line in lines {
        let at = printed[from..]
            .find(line)
            .unwrap_or_else(|| panic!("`{line}` is missing or out of order in:\n{printed}"));
        from += at + line.len();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn setup_finds_the_games_own_passphrase_asks_one_question_and_stores_nothing() {
    for answer in ["", "y", "Yes"] {
        let game = start_game(IN_PROFILE).await;
        let made_up = MadeUpGame::with_passphrase("LIVE", IN_PROFILE);
        let before = made_up.snapshot();
        let stage = new_stage(&game.addr().to_string(), made_up.running_places());
        // Nothing to type: a hidden prompt would find this text and the test would fail.
        let mut terminal = ScriptedTerminal::new(&[TYPED], &[answer]);

        assert!(cli::setup(&mut terminal, &stage.services, false).await);

        let printed = terminal.printed();
        in_order(
            &printed,
            &[
                "First it looks for the passphrase in the game's own profile",
                "Found the passphrase in the game's profile (LIVE).",
                "Use the game's own passphrase from now on? [Y/n]",
                "from now on the server reads the passphrase from the game's profile each time it connects",
                "No passphrase was stored.",
                "The game accepted the passphrase. It lists 1 action.",
                "Done. What to do next:",
                "sc-blackbox-mcp serve --live",
            ],
        );
        assert!(printed.contains(&made_up.folder.display().to_string()));
        assert!(printed.contains("(the game that is running)"));
        // One question, and it was not asked to type anything.
        assert_eq!(printed.matches("[Y/n]").count(), 1, "{printed}");
        assert_eq!(terminal.unanswered_hidden_prompts(), 1);
        assert!(!printed.contains("Step 1 of 4"));
        // Where it was found is said. The passphrase is not.
        assert!(!printed.contains(IN_PROFILE), "{printed}");

        // Nothing is in the key store. The choice is kept, with the game's folder and
        // without the passphrase.
        assert_eq!(stage.store.stored(), None);
        assert_eq!(
            stage.settings(),
            Settings {
                passphrase_from_game: true,
                game_folder: Some(made_up.folder.clone()),
                ..Settings::default()
            }
        );
        let kept = std::fs::read_to_string(stage.settings_path()).expect("the settings file");
        assert!(!kept.contains(IN_PROFILE), "{kept}");
        let kept: serde_json::Value = serde_json::from_str(&kept).expect("JSON");
        let mut keys: Vec<&str> = kept
            .as_object()
            .expect("an object")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, ["about", "game_folder", "passphrase_from_game"]);

        // The game got the right passphrase once, and nothing of the game was written to.
        assert_eq!(game.counters().rejected_calls, 0);
        assert!(made_up.snapshot() == before);
        game.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn setup_says_so_when_the_game_does_not_answer_and_keeps_the_choice() {
    let made_up = MadeUpGame::with_passphrase("PTU", IN_PROFILE);
    let stage = new_stage(&dead_address(), fixed_places(made_up.installed()));
    let mut terminal = ScriptedTerminal::new(&[], &[""]);

    assert!(cli::setup(&mut terminal, &stage.services, false).await);

    let printed = terminal.printed();
    in_order(
        &printed,
        &[
            "Found the passphrase in the game's profile (PTU).",
            "(the usual install folder)",
            "Nothing answers at",
            "The server reads the passphrase from the game's profile; `sc-blackbox-mcp doctor --game` tests it later.",
            "Done. What to do next:",
        ],
    );
    assert!(stage.settings().passphrase_from_game);
    assert_eq!(stage.store.stored(), None);
    assert!(!printed.contains(IN_PROFILE));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn answering_no_keeps_typing_as_it_was() {
    let game = start_game(TYPED).await;
    let made_up = MadeUpGame::with_passphrase("LIVE", IN_PROFILE);
    let stage = new_stage(&game.addr().to_string(), made_up.running_places());
    let mut terminal = ScriptedTerminal::new(&[TYPED], &["n", "y"]);

    assert!(cli::setup(&mut terminal, &stage.services, false).await);

    let printed = terminal.printed();
    in_order(
        &printed,
        &[
            "Found the passphrase in the game's profile (LIVE).",
            "Use the game's own passphrase from now on? [Y/n]",
            "No: then you type it (4 steps).",
            "Step 1 of 4: copy the passphrase in the game",
            "Options > Comms, FOIP, VR & Head Tracking > Game Telemetry Passphrase",
            "Step 2 of 4: paste it here",
            "stays hidden",
            "Step 3 of 4: store it",
            "Step 4 of 4: test it",
            "The game accepted the passphrase. It lists 1 action.",
            "sc-blackbox-mcp serve --live",
        ],
    );
    assert_eq!(stage.store.stored().as_deref(), Some(TYPED));
    // The game's profile is not the source, and no settings file was left.
    assert_eq!(stage.settings(), Settings::default());
    assert!(!stage.settings_path().exists());
    assert!(!printed.contains(IN_PROFILE) && !printed.contains(TYPED));
    assert_eq!(game.counters().rejected_calls, 0);
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_no_ends_an_earlier_yes_even_when_nothing_is_typed() {
    let made_up = MadeUpGame::with_passphrase("LIVE", IN_PROFILE);
    let stage = new_stage(&dead_address(), made_up.running_places());
    stage.choose_the_games_profile(Some(&made_up.folder));
    // No, and then only Enter at the hidden prompt.
    let mut terminal = ScriptedTerminal::new(&[""], &["no"]);

    assert!(!cli::setup(&mut terminal, &stage.services, false).await);

    let printed = terminal.printed();
    in_order(
        &printed,
        &[
            "Use the game's own passphrase from now on? [Y/n]",
            "No: the server no longer reads the game's profile.",
            "Nothing was entered. Nothing was stored.",
        ],
    );
    assert!(!printed.contains("keeps taking the passphrase from the game's profile"));
    assert_eq!(stage.settings(), Settings::default());
    assert_eq!(stage.store.stored(), None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_miss_says_what_happened_and_typing_goes_on() {
    let no_profile = MadeUpGame::new("LIVE");
    let no_passphrase = MadeUpGame::new("LIVE");
    no_passphrase.write_profile(&profile_xml("<Attr name=\"Other\" value=\"1\"/>"));
    let not_valid_text = format!("not-valid-{}", "k".repeat(150));
    let not_valid = MadeUpGame::with_passphrase("LIVE", &not_valid_text);
    let searched_and_empty = Places {
        searched: true,
        ..Places::nowhere()
    };
    let cases: [(Places, &[&str]); 5] = [
        (
            searched_and_empty,
            &[
                "No game was found on this computer: Star Citizen is not running",
                "To have it read from the game: start the game, then run `sc-blackbox-mcp setup` again.",
            ],
        ),
        (
            Places::nowhere(),
            &[
                "The game's folder is not known. It is looked for by itself only on Windows and only for a game on this computer, so here it has to be named.",
                "To have it read from the game: run `sc-blackbox-mcp setup --game-folder <folder>` with the game's folder.",
            ],
        ),
        (
            no_profile.running(),
            &[
                "but it has no profile there yet.",
                "To have it read from the game: start the game and set Game Telemetry to Yes",
            ],
        ),
        (
            no_passphrase.running(),
            &[
                "The game's profile (LIVE) holds no telemetry passphrase yet.",
                "To have it read from the game: in the game, open Options > Comms, FOIP, VR & Head Tracking and set Game Telemetry to Yes",
            ],
        ),
        (
            not_valid.running(),
            &[
                "The game's profile (LIVE) holds a telemetry passphrase that cannot be sent",
                "128",
                "To have it read from the game: in the game, open Options > Comms, FOIP, VR & Head Tracking and click Regenerate",
            ],
        ),
    ];
    for (places, sentences) in cases {
        let stage = new_stage(&dead_address(), fixed_places(places));
        let mut terminal = ScriptedTerminal::new(&[TYPED], &["n"]);

        assert!(cli::setup(&mut terminal, &stage.services, false).await);

        let printed = terminal.printed();
        in_order(&printed, sentences);
        in_order(
            &printed,
            &[
                "This time you can type it instead.",
                "Step 1 of 4",
                "Step 2 of 4",
                "Step 3 of 4",
                "Step 4 of 4",
                "Skipped.",
                "Done. What to do next:",
            ],
        );
        // The question about the game's own passphrase is asked only when there is one.
        assert!(!printed.contains("Use the game's own passphrase"));
        assert_eq!(stage.store.stored().as_deref(), Some(TYPED));
        assert_eq!(stage.settings(), Settings::default());
        assert!(!printed.contains(TYPED) && !printed.contains(&not_valid_text));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_passphrase_from_the_profile_that_the_game_refuses_leads_to_typing() {
    // The game that runs demands another passphrase than this profile holds.
    let game = start_game(TYPED).await;
    let made_up = MadeUpGame::with_passphrase("LIVE", IN_PROFILE);
    let stage = new_stage(&game.addr().to_string(), made_up.running_places());
    let mut terminal = ScriptedTerminal::new(&[TYPED], &["", "y"]);

    assert!(cli::setup(&mut terminal, &stage.services, false).await);

    let printed = terminal.printed();
    in_order(
        &printed,
        &[
            "Found the passphrase in the game's profile (LIVE).",
            "refused the passphrase that its profile (LIVE) holds",
            "So you type the passphrase the game shows (4 steps).",
            "Step 1 of 4",
            "Step 3 of 4: store it",
            "From now on the server uses the passphrase you typed, and no longer reads the game's profile.",
            "The game accepted the passphrase. It lists 1 action.",
        ],
    );
    // What was typed is stored and is the source: the choice for the profile is gone, so
    // that it cannot hide what was typed.
    assert_eq!(stage.store.stored().as_deref(), Some(TYPED));
    assert_eq!(stage.settings(), Settings::default());
    // The game refused one passphrase, once. Setup did not try it again.
    assert_eq!(game.counters().rejected_calls, 1);
    assert!(!printed.contains(IN_PROFILE) && !printed.contains(TYPED));

    // The person stops instead of typing: the choice for the profile stays.
    let stage = stage_with(&game, &made_up);
    let mut terminal = ScriptedTerminal::new(&[""], &[""]);
    assert!(!cli::setup(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    in_order(
        &printed,
        &[
            "Nothing was entered. Nothing was stored.",
            "The server keeps taking the passphrase from the game's profile.",
        ],
    );
    assert!(stage.settings().passphrase_from_game);
    assert_eq!(stage.store.stored(), None);
    game.shutdown().await;
}

fn stage_with(game: &MockServer, made_up: &MadeUpGame) -> Stage {
    new_stage(&game.addr().to_string(), made_up.running_places())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_earlier_typed_passphrase_stays_as_the_fall_back_and_setup_says_so() {
    let game = start_game(IN_PROFILE).await;
    let made_up = MadeUpGame::with_passphrase("LIVE", IN_PROFILE);
    let stage = stage_with(&game, &made_up);
    stage.store.replace(TYPED);
    let mut terminal = ScriptedTerminal::new(&[], &[""]);

    assert!(cli::setup(&mut terminal, &stage.services, false).await);

    let printed = terminal.printed();
    in_order(
        &printed,
        &[
            "No passphrase was stored.",
            "The passphrase you typed at an earlier setup stays in the test's key store in memory",
            "`sc-blackbox-mcp setup --forget` removes both.",
        ],
    );
    assert_eq!(stage.store.stored().as_deref(), Some(TYPED));
    assert!(stage.settings().passphrase_from_game);
    assert!(!printed.contains(TYPED) && !printed.contains(IN_PROFILE));
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn forget_clears_the_stored_passphrase_and_the_choice() {
    let made_up = MadeUpGame::with_passphrase("LIVE", IN_PROFILE);
    let before = made_up.snapshot();

    // Both are there.
    let stage = new_stage(&dead_address(), made_up.running_places());
    stage.store.replace(TYPED);
    stage.choose_the_games_profile(Some(&made_up.folder));
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::setup(&mut terminal, &stage.services, true).await);
    let printed = terminal.printed();
    assert!(printed.contains("The passphrase was removed from the test's key store in memory"));
    assert!(printed.contains("the server no longer reads the game's profile"));
    assert!(printed.contains("run `sc-blackbox-mcp setup` again"));
    assert_eq!(stage.store.stored(), None);
    assert_eq!(stage.settings(), Settings::default());
    assert!(!stage.settings_path().exists());

    // Only the choice is there.
    let stage = new_stage(&dead_address(), made_up.running_places());
    stage.choose_the_games_profile(Some(&made_up.folder));
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::setup(&mut terminal, &stage.services, true).await);
    assert!(terminal
        .printed()
        .contains("The server no longer reads the passphrase from the game's profile."));
    assert_eq!(stage.settings(), Settings::default());

    // Nothing is there.
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::setup(&mut terminal, &stage.services, true).await);
    assert!(terminal.printed().contains("Nothing to remove"));

    // Forgetting looks at nothing of the game and writes to nothing of it.
    assert_eq!(stage.looks.load(Ordering::SeqCst), 0);
    assert!(made_up.snapshot() == before);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_folder_can_be_named_and_setup_remembers_it() {
    // As on a system where nothing is searched: only a named folder is looked into.
    let game = start_game(IN_PROFILE).await;
    let made_up = MadeUpGame::with_passphrase("LIVE", IN_PROFILE);

    // Without a folder the passphrase is typed, and setup says how to name one.
    let mut stage = new_stage(&game.addr().to_string(), only_named());
    let mut terminal = ScriptedTerminal::new(&[""], &[]);
    assert!(!cli::setup(&mut terminal, &stage.services, false).await);
    assert!(terminal
        .printed()
        .contains("`sc-blackbox-mcp setup --game-folder <folder>`"));

    // A folder that is not there stops setup with one plain sentence and nothing asked.
    let gone = made_up.root().join("Games").join("LIVE");
    stage.services.game_folder = Some(gone.clone());
    let mut terminal = ScriptedTerminal::new(&[TYPED], &["y"]);
    assert!(!cli::setup(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    assert!(printed.contains(&format!(
        "The folder you named is not there: {}",
        gone.display()
    )));
    assert!(printed.contains("Check the path and run the command again."));
    assert!(!printed.contains("[Y/n]"));
    assert_eq!(terminal.unanswered_hidden_prompts(), 1);
    assert_eq!(stage.looks.load(Ordering::SeqCst), 1, "it did not look");

    // The folder above the game's is named: the game's own folder is found and kept.
    let install = made_up.folder.parent().expect("the install folder");
    stage.services.game_folder = Some(install.to_path_buf());
    let mut terminal = ScriptedTerminal::new(&[], &[""]);
    assert!(cli::setup(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    in_order(
        &printed,
        &[
            "Found the passphrase in the game's profile (LIVE).",
            "(the folder you named)",
            "The game accepted the passphrase.",
        ],
    );
    assert_eq!(
        stage.settings().game_folder.as_deref(),
        Some(made_up.folder.as_path())
    );

    // The next setup needs no folder: it looks where the last one found the profile.
    stage.services.game_folder = None;
    let mut terminal = ScriptedTerminal::new(&[], &[""]);
    assert!(cli::setup(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    in_order(
        &printed,
        &[
            "Found the passphrase in the game's profile (LIVE).",
            "(the game folder of the last setup)",
        ],
    );
    assert!(!printed.contains(IN_PROFILE));
    game.shutdown().await;
}

/// The agent starts the server in a folder of its own, so a folder that was typed as seen
/// from the terminal's folder is kept with its full path.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_folder_named_from_where_the_person_is_is_kept_with_its_full_path() {
    let made_up = MadeUpGame::with_passphrase("LIVE", IN_PROFILE);
    let folder = std::fs::canonicalize(&made_up.folder).expect("the folder");
    let here = std::env::current_dir().expect("the tests' folder");
    // Up to the root from here, and down again to the game's folder.
    let from_here: PathBuf = here
        .ancestors()
        .skip(1)
        .map(|_| Path::new(".."))
        .chain([folder.strip_prefix("/").expect("a full path")])
        .collect();
    assert!(from_here.is_relative() && from_here.is_dir());

    let mut stage = new_stage(&dead_address(), only_named());
    stage.services.game_folder = Some(from_here);
    let mut terminal = ScriptedTerminal::new(&[], &["y"]);
    assert!(cli::setup(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    in_order(
        &printed,
        &[
            "Found the passphrase in the game's profile (LIVE).",
            &format!("Game folder: {} (the folder you named).", folder.display()),
        ],
    );
    assert_eq!(stage.settings().game_folder, Some(folder));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn for_a_game_on_another_device_setup_takes_only_a_folder_that_was_named() {
    // An address that is not this computer. Nothing is sent to it in this test: the
    // person skips the test each time.
    let elsewhere = "192.0.2.10:2942";
    let here = MadeUpGame::with_passphrase("LIVE", IN_PROFILE);
    let shared = MadeUpGame::with_passphrase("PTU", "shared-made-up-2046-slate");

    // A game runs on this computer. Its passphrase is another game's, so it is not
    // offered: the folder has to be named, and typing goes on.
    let mut stage = new_stage(elsewhere, here.running_places_with_named());
    let mut terminal = ScriptedTerminal::new(&[TYPED], &["n"]);
    assert!(cli::setup(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    assert!(!printed.contains("Found the passphrase"), "{printed}");
    in_order(
        &printed,
        &[
            "only for a game on this computer, so here it has to be named.",
            "`sc-blackbox-mcp setup --game-folder <folder>`",
            "Step 1 of 4",
            "Skipped.",
        ],
    );
    assert_eq!(stage.store.stored().as_deref(), Some(TYPED));
    assert_eq!(stage.settings(), Settings::default());

    // The other device's game folder, shared with this computer, is named: its profile
    // is offered. Before anything crosses the network, setup says so and asks.
    stage.services.game_folder = Some(shared.folder.clone());
    let mut terminal = ScriptedTerminal::new(&[], &["", "n"]);
    assert!(cli::setup(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    in_order(
        &printed,
        &[
            "Found the passphrase in the game's profile (PTU).",
            "(the folder you named)",
            "Use the game's own passphrase from now on? [Y/n]",
            "192.0.2.10:2942 is not this computer. The connection is not encrypted",
            "Test the passphrase against 192.0.2.10:2942 now? [Y/n]",
            "Skipped.",
            "Done. What to do next:",
        ],
    );
    assert_eq!(
        stage.settings(),
        Settings {
            passphrase_from_game: true,
            game_folder: Some(shared.folder.clone()),
            ..Settings::default()
        }
    );
    assert!(!printed.contains("shared-made-up") && !printed.contains(IN_PROFILE));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn setup_asks_before_it_sends_the_games_passphrase_to_an_address_that_was_named() {
    // An address on this computer that the person named with --game-address: it is not
    // known to be the game, so the passphrase from the profile goes there only after a
    // question that names it.
    let listener = start_game(IN_PROFILE).await;
    let address = listener.addr().to_string();
    let made_up = MadeUpGame::with_passphrase("LIVE", IN_PROFILE);
    let mut stage = new_stage(&address, made_up.running_places());
    stage.services.game_address_named = true;

    // Yes to the game's own passphrase, no to the test: nothing reaches the address.
    let mut terminal = ScriptedTerminal::new(&[], &["", "n"]);
    assert!(cli::setup(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    in_order(
        &printed,
        &[
            "Use the game's own passphrase from now on? [Y/n]",
            &format!("Test the passphrase against {address} now? [Y/n]"),
            // Every command it names goes to the same address, or it would ask another game.
            &format!(
                "Skipped. `sc-blackbox-mcp doctor --game --game-address {address}` tests it whenever you like."
            ),
            "Done. What to do next:",
            &format!("    sc-blackbox-mcp serve --live --game-address {address}\n"),
            "The server needs the address too: setup does not keep it.",
        ],
    );
    let counters = listener.counters();
    assert!(counters.list_actions_calls.is_empty() && counters.rejected_calls == 0);

    // Yes to both: it is tested, once.
    let mut terminal = ScriptedTerminal::new(&[], &["", "y"]);
    assert!(cli::setup(&mut terminal, &stage.services, false).await);
    assert!(terminal
        .printed()
        .contains("The game accepted the passphrase. It lists 1 action."));
    assert_eq!(listener.counters().list_actions_calls.len(), 1);
    assert!(!terminal.printed().contains(IN_PROFILE));
    listener.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_an_answer_the_games_passphrase_goes_nowhere() {
    let listener = start_game(IN_PROFILE).await;
    let address = listener.addr().to_string();
    let made_up = MadeUpGame::with_passphrase("LIVE", IN_PROFILE);
    let reached = || {
        let counters = listener.counters();
        counters.list_actions_calls.len() + counters.rejected_calls
    };

    // The input ends at the first question: setup stops and changes nothing.
    let mut stage = new_stage(&address, made_up.running_places());
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(!cli::setup(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    assert!(
        printed.contains("Your answer could not be read: no more input. Nothing was changed."),
        "{printed}"
    );
    assert_eq!(stage.settings(), Settings::default());
    assert_eq!(reached(), 0);

    // An answer that is not a yes is a no: the person types the passphrase or stops.
    let mut terminal = ScriptedTerminal::new(&[""], &["q"]);
    assert!(!cli::setup(&mut terminal, &stage.services, false).await);
    assert!(terminal.printed().contains("No: then you type it"));
    assert_eq!(stage.settings(), Settings::default());
    assert_eq!(reached(), 0);

    // The input ends at the question about the test, or the answer is not a yes: the
    // choice is kept, and nothing is sent.
    stage.services.game_address_named = true;
    let answers: [&[&str]; 3] = [&["y"], &["y", "maybe"], &["y", "q"]];
    for answers in answers {
        let mut terminal = ScriptedTerminal::new(&[], answers);
        assert!(cli::setup(&mut terminal, &stage.services, false).await);
        in_order(
            &terminal.printed(),
            &[
                &format!("Test the passphrase against {address} now? [Y/n]"),
                "Skipped.",
                "Done. What to do next:",
            ],
        );
        assert!(stage.settings().passphrase_from_game);
        assert_eq!(reached(), 0, "{answers:?} sent something to the address");
    }
    listener.shutdown().await;
}

#[test]
fn the_command_line_takes_the_games_folder_for_setup_only() {
    let folder = r"D:\Games\StarCitizen\LIVE";
    match Cli::try_parse_from(["sc-blackbox-mcp", "setup", "--game-folder", folder])
        .expect("setup takes --game-folder")
        .command
    {
        Some(Command::Setup {
            forget: false,
            game_folder: Some(named),
            ..
        }) => assert_eq!(named, PathBuf::from(folder)),
        _ => panic!("setup with a game folder was expected"),
    }
    // The server itself takes no folder: where the passphrase comes from is decided by a
    // person in `setup`, not by a flag an assistant could add to a configuration.
    for command in ["serve", "doctor", "mock"] {
        assert!(
            Cli::try_parse_from(["sc-blackbox-mcp", command, "--game-folder", folder]).is_err(),
            "{command}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn setup_still_needs_a_person_at_a_terminal() {
    let made_up = MadeUpGame::with_passphrase("LIVE", IN_PROFILE);
    let stage = new_stage(&dead_address(), made_up.running_places());
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    terminal.interactive = false;

    assert!(!cli::setup(&mut terminal, &stage.services, false).await);

    assert!(terminal
        .printed()
        .contains("Open a terminal and run: sc-blackbox-mcp setup"));
    // Nobody is there to say yes, so the game's profile is not even looked for.
    assert_eq!(stage.looks.load(Ordering::SeqCst), 0);
    assert_eq!(stage.settings(), Settings::default());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn doctor_says_which_source_is_in_use_and_never_the_passphrase() {
    let game = start_game(IN_PROFILE).await;
    let made_up = MadeUpGame::with_passphrase("LIVE", IN_PROFILE);
    let before = made_up.snapshot();

    // The game's profile is chosen and the game accepts what it holds.
    let stage = stage_with(&game, &made_up);
    stage.choose_the_games_profile(Some(&made_up.folder));
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::doctor(&mut terminal, &stage.services, true).await);
    let printed = terminal.printed();
    in_order(
        &printed,
        &[
            "[info] Passphrase: SC_BLACKBOX_TELEMETRY_PASSPHRASE is not set (that is fine).",
            "[ok]   Passphrase: the game's own profile is chosen, and it holds one (LIVE).",
            "[info] Passphrase: none is stored in the test's key store in memory.",
            "[ok]   Passphrase in use: the one from the game's own profile (LIVE).",
            "accepted the passphrase from the game's own profile (LIVE). It lists 1 action.",
        ],
    );
    assert!(printed.contains(&made_up.folder.display().to_string()));
    assert!(!printed.contains(IN_PROFILE), "{printed}");

    // A typed passphrase is stored too: the profile comes first.
    stage.store.replace(TYPED);
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::doctor(&mut terminal, &stage.services, true).await);
    let printed = terminal.printed();
    in_order(
        &printed,
        &[
            "[ok]   Passphrase: one is stored in the test's key store in memory.",
            "The game's profile comes first, so the stored one is not used.",
            "[ok]   Passphrase in use: the one from the game's own profile (LIVE).",
        ],
    );

    // The environment variable comes before both.
    let mut with_variable = stage_with(&game, &made_up);
    with_variable.choose_the_games_profile(Some(&made_up.folder));
    with_variable.services.env_passphrase = Some(Secret::new(IN_PROFILE));
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::doctor(&mut terminal, &with_variable.services, true).await);
    let printed = terminal.printed();
    in_order(
        &printed,
        &[
            "found in the environment variable SC_BLACKBOX_TELEMETRY_PASSPHRASE",
            "the game's own profile is chosen, and it holds one (LIVE)",
            "The environment variable comes first, so the game's profile is not used.",
            "[ok]   Passphrase in use: the one from the environment variable.",
            "accepted the passphrase from the environment variable.",
        ],
    );
    assert!(!printed.contains(IN_PROFILE));

    // Nothing of the game was written to, and the game refused nothing.
    assert!(made_up.snapshot() == before);
    assert_eq!(game.counters().rejected_calls, 0);
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn doctor_reads_the_profile_only_when_it_was_chosen() {
    let game = start_game(TYPED).await;
    let made_up = MadeUpGame::with_passphrase("LIVE", IN_PROFILE);
    let stage = stage_with(&game, &made_up);
    stage.store.replace(TYPED);
    let mut terminal = ScriptedTerminal::new(&[], &[]);

    assert!(cli::doctor(&mut terminal, &stage.services, true).await);

    let printed = terminal.printed();
    in_order(
        &printed,
        &[
            "[info] Passphrase: the game's own profile is not chosen as the source.",
            "[ok]   Passphrase: one is stored in the test's key store in memory.",
            "[ok]   Passphrase in use: the one from the key store.",
            "accepted the passphrase from the key store.",
        ],
    );
    assert_eq!(stage.looks.load(Ordering::SeqCst), 0);
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn doctor_says_what_to_do_when_the_chosen_profile_gives_nothing_or_is_refused() {
    // Chosen, but the profile holds no passphrase yet: the typed one is the fall-back.
    let game = start_game(TYPED).await;
    let empty = MadeUpGame::new("LIVE");
    empty.write_profile(&profile_xml(""));
    let stage = stage_with(&game, &empty);
    stage.choose_the_games_profile(Some(&empty.folder));
    stage.store.replace(TYPED);
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::doctor(&mut terminal, &stage.services, true).await);
    let printed = terminal.printed();
    in_order(
        &printed,
        &[
            "[FAIL] Passphrase: the game's own profile is chosen, but it gave none. The game's profile (LIVE) holds no telemetry passphrase yet.",
            "Next: In the game, open Options > Comms, FOIP, VR & Head Tracking and set Game Telemetry to Yes",
            "[ok]   Passphrase in use: the one from the key store.",
            "accepted the passphrase from the key store.",
        ],
    );

    // Chosen, nothing in the profile and nothing typed: no passphrase is in use.
    let stage = stage_with(&game, &empty);
    stage.choose_the_games_profile(Some(&empty.folder));
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::doctor(&mut terminal, &stage.services, true).await);
    let printed = terminal.printed();
    in_order(
        &printed,
        &[
            "[info] Passphrase in use: none.",
            "its telemetry service answers and demands a passphrase",
            "Next: run `sc-blackbox-mcp setup`.",
        ],
    );

    // Chosen and found, but the game that runs refuses it: one try, and one next step.
    let other = MadeUpGame::with_passphrase("PTU", IN_PROFILE);
    let stage = stage_with(&game, &other);
    stage.choose_the_games_profile(Some(&other.folder));
    let refused_before = game.counters().rejected_calls;
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::doctor(&mut terminal, &stage.services, true).await);
    let printed = terminal.printed();
    in_order(
        &printed,
        &[
            "[FAIL] Game at",
            "refused the passphrase from the game's own profile (PTU).",
            "Next: run `sc-blackbox-mcp setup`. It reads the game's profile again and tests it",
        ],
    );
    assert_eq!(game.counters().rejected_calls, refused_before + 1);
    assert!(!printed.contains(IN_PROFILE) && !printed.contains(TYPED));

    // Settings that cannot be read are a failure with a next step.
    let stage = stage_with(&game, &other);
    std::fs::create_dir_all(stage.settings_path().parent().expect("a folder")).expect("folder");
    std::fs::write(stage.settings_path(), "{ this is not JSON").expect("a broken file");
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::doctor(&mut terminal, &stage.services, true).await);
    let printed = terminal.printed();
    assert!(printed.contains("[FAIL] Settings:"), "{printed}");
    assert!(printed.contains("sc-blackbox-mcp setup --forget"));
    game.shutdown().await;
}
