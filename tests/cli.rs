// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The commands for people: `setup`, `doctor`, `mock`, and what the command line accepts.
//!
//! The commands run here with a terminal that answers from a list, a key store in memory
//! and a confirmation window that shows nothing. The real key store is never touched.

mod common;

use std::{path::Path, sync::Arc, time::Duration};

use clap::{CommandFactory, Parser};
use common::{no_network, scratch_settings, MemoryStore, ScriptedConfirm, ScriptedTerminal};
use sc_blackbox_mcp::{
    cli::{self, build_server, Cli, Command, MockOptions, ServeArgs, Services},
    env::{parse_address, Env},
    game_profile::no_places,
    secrets::{game_passphrase, Secret},
    settings::Settings,
};
use sc_telemetry_client::{connect, list_triggerable_actions, service_client, Passphrase};
use sc_telemetry_mock::{capture, sample_frame_heart_rate, sample_frames, ListActions, MockServer};
use sc_telemetry_proto::v1::TelemetryStreamRequest;

/// A made-up passphrase in the shape the game makes them. It is no real one.
const PASSPHRASE: &str = "ember-cartographer-1188-violet";

struct Stage {
    store: Arc<MemoryStore>,
    confirm: Arc<ScriptedConfirm>,
    services: Services,
    _scratch: tempfile::TempDir,
}

fn new_stage(game_address: &str, stored: Option<&str>, in_environment: Option<&str>) -> Stage {
    let store = Arc::new(match stored {
        Some(passphrase) => MemoryStore::holding(passphrase),
        None => MemoryStore::default(),
    });
    let confirm = Arc::new(ScriptedConfirm::default());
    // The settings file is in a temporary directory and there is no place to look for a
    // game: these tests are about the passphrase a person types.
    let (scratch, settings) = scratch_settings();
    let services = Services {
        secrets: store.clone(),
        confirm: confirm.clone(),
        env_passphrase: in_environment.map(Secret::new),
        game_address: parse_address(game_address).expect("an address"),
        game_address_named: false,
        settings,
        game_places: no_places(),
        game_folder: None,
        web: no_network(),
        version_check_env: Some("off".to_owned()),
        program: Err("the tests replace no program".to_owned()),
        home: None,
    };
    Stage {
        store,
        confirm,
        services,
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn setup_walks_through_four_steps_and_stores_what_the_sdk_accepts() {
    let game = start_game(PASSPHRASE).await;
    let stage = new_stage(&game.addr().to_string(), None, None);
    // Pasted with spaces and a line end around it, as a paste often is.
    let mut terminal = ScriptedTerminal::new(&[&format!("  {PASSPHRASE} \n")], &["y"]);

    assert!(cli::setup(&mut terminal, &stage.services, false).await);

    // Stored as the SDK sends it: trimmed.
    assert_eq!(stage.store.stored().as_deref(), Some(PASSPHRASE));
    let printed = terminal.printed();
    // One step at a time, in order, and each says what to do.
    let steps: Vec<usize> = (1..=4)
        .map(|step| {
            printed
                .find(&format!("Step {step} of 4"))
                .unwrap_or_else(|| panic!("step {step} is missing:\n{printed}"))
        })
        .collect();
    assert!(steps.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(
        printed.contains("Options > Comms, FOIP, VR & Head Tracking > Game Telemetry Passphrase")
    );
    assert!(printed.contains("stays hidden"));
    assert!(printed.contains("The game accepted the passphrase. It lists 1 action."));
    assert!(
        printed.contains("sc-blackbox-mcp serve --live"),
        "it says what to do next"
    );
    // What was typed is never printed.
    assert!(!printed.contains(PASSPHRASE), "{printed}");
    assert_eq!(game.counters().rejected_calls, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn setup_explains_a_text_that_cannot_be_a_passphrase_and_asks_again() {
    let game = start_game(PASSPHRASE).await;
    let stage = new_stage(&game.addr().to_string(), None, None);
    let too_long = "x".repeat(200);
    let mut terminal =
        ScriptedTerminal::new(&["caf\u{e9}-made-up", &too_long, PASSPHRASE], &["yes"]);

    assert!(cli::setup(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    assert!(printed.contains("That cannot be the passphrase"));
    assert!(printed.contains("printable ASCII"), "{printed}");
    assert!(
        printed.contains("128"),
        "the SDK's limit is named:\n{printed}"
    );
    assert!(printed.contains("Copy it again from the game"));
    assert_eq!(stage.store.stored().as_deref(), Some(PASSPHRASE));
    assert!(!printed.contains("made-up") && !printed.contains(&too_long));

    // Three texts that cannot be one: nothing is stored.
    let stage = stage_without_game();
    let mut terminal = ScriptedTerminal::new(&["\u{e9}1", "\u{e9}2", "\u{e9}3", PASSPHRASE], &[]);
    assert!(!cli::setup(&mut terminal, &stage.services, false).await);
    assert_eq!(stage.store.stored(), None);
    assert_eq!(
        terminal.unanswered_hidden_prompts(),
        1,
        "it stopped after three tries"
    );

    // Nothing typed: nothing stored.
    let stage = stage_without_game();
    let mut terminal = ScriptedTerminal::new(&["   "], &[]);
    assert!(!cli::setup(&mut terminal, &stage.services, false).await);
    assert!(terminal
        .printed()
        .contains("Nothing was entered. Nothing was stored."));
    assert_eq!(stage.store.stored(), None);
}

fn stage_without_game() -> Stage {
    new_stage(&dead_address(), None, None)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn setup_says_plainly_how_the_test_against_the_game_went() {
    // The game refuses it: stored, but the person is told that it is not the game's.
    let game = start_game("another-made-up-one").await;
    let stage = new_stage(&game.addr().to_string(), None, None);
    let mut terminal = ScriptedTerminal::new(&[PASSPHRASE], &[""]);
    assert!(!cli::setup(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    assert!(printed.contains("The game refused the passphrase"));
    assert!(printed.contains("run `sc-blackbox-mcp setup` once more"));
    assert_eq!(game.counters().rejected_calls, 1, "one try, not a loop");

    // No game running: stored, and the person is told how to test later.
    let stage = stage_without_game();
    let mut terminal = ScriptedTerminal::new(&[PASSPHRASE], &["y"]);
    assert!(cli::setup(&mut terminal, &stage.services, false).await);
    assert!(terminal.printed().contains("Nothing answers at"));
    assert!(terminal
        .printed()
        .contains("`sc-blackbox-mcp doctor --game` tests it later"));
    assert_eq!(stage.store.stored().as_deref(), Some(PASSPHRASE));

    // The person says no to the test: nothing is sent.
    let game = start_game("another-made-up-one").await;
    let stage = new_stage(&game.addr().to_string(), None, None);
    let mut terminal = ScriptedTerminal::new(&[PASSPHRASE], &["n"]);
    assert!(cli::setup(&mut terminal, &stage.services, false).await);
    assert!(terminal.printed().contains("Skipped."));
    assert_eq!(game.counters().rejected_calls, 0);
    assert!(game.counters().list_actions_calls.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn setup_sends_a_typed_passphrase_only_after_a_yes() {
    // The input ends at the question (Ctrl-D), or the answer is not a yes: the passphrase
    // stays stored, and nothing reaches the address.
    let game = start_game(PASSPHRASE).await;
    let answers: [&[&str]; 4] = [&[], &["q"], &["maybe"], &["later"]];
    for answers in answers {
        let stage = new_stage(&game.addr().to_string(), None, None);
        let mut terminal = ScriptedTerminal::new(&[PASSPHRASE], answers);
        assert!(cli::setup(&mut terminal, &stage.services, false).await);
        let printed = terminal.printed();
        assert!(printed.contains("Skipped."), "{answers:?}: {printed}");
        assert_eq!(stage.store.stored().as_deref(), Some(PASSPHRASE));
        let counters = game.counters();
        assert!(
            counters.list_actions_calls.is_empty() && counters.rejected_calls == 0,
            "{answers:?} sent something to the address"
        );
    }

    // The game is on another computer: before the question, setup says that the
    // connection is not encrypted.
    let stage = new_stage("192.0.2.10:2942", None, None);
    let mut terminal = ScriptedTerminal::new(&[PASSPHRASE], &["n"]);
    assert!(cli::setup(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    let warning = printed
        .find("192.0.2.10:2942 is not this computer. The connection is not encrypted")
        .unwrap_or_else(|| panic!("no warning:\n{printed}"));
    let question = printed.find("Test the passphrase").expect("the question");
    assert!(warning < question, "{printed}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn setup_needs_a_person_at_a_terminal_and_forget_removes_the_passphrase() {
    // Started by a program, not by a person: it asks for nothing and stores nothing.
    let stage = stage_without_game();
    let mut terminal = ScriptedTerminal::new(&[PASSPHRASE], &[]);
    terminal.interactive = false;
    assert!(!cli::setup(&mut terminal, &stage.services, false).await);
    assert!(terminal
        .printed()
        .contains("Open a terminal and run: sc-blackbox-mcp setup"));
    assert_eq!(terminal.unanswered_hidden_prompts(), 1, "nothing was read");
    assert_eq!(stage.store.stored(), None);

    // A key store that fails: the alternative is named.
    let stage = stage_without_game();
    *stage.store.broken.lock().expect("lock") = Some("the keychain is locked".to_owned());
    let mut terminal = ScriptedTerminal::new(&[PASSPHRASE], &[]);
    assert!(!cli::setup(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    assert!(printed.contains("It could not be stored: the keychain is locked"));
    assert!(printed.contains("SC_BLACKBOX_TELEMETRY_PASSPHRASE"));

    // --forget removes it, and says so when there was nothing.
    let stage = new_stage(&dead_address(), Some(PASSPHRASE), None);
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::setup(&mut terminal, &stage.services, true).await);
    assert_eq!(stage.store.stored(), None);
    assert!(terminal.printed().contains("The passphrase was removed"));
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::setup(&mut terminal, &stage.services, true).await);
    assert!(terminal.printed().contains("Nothing to remove"));
}

/// Puts a folder where the settings file belongs: then it can be neither read, written
/// nor removed, as when its folder is not this user's.
fn block_the_settings_file(stage: &Stage) {
    let path = stage
        .services
        .settings
        .path()
        .expect("a place for the file");
    std::fs::create_dir_all(path).expect("a folder in the file's place");
}

/// A game whose telemetry service answers the list of actions with an error.
async fn start_failing_game() -> MockServer {
    MockServer::builder()
        .list_actions(ListActions::Fail {
            code: tonic::Code::Internal,
            message: "made-up failure".to_owned(),
        })
        .start()
        .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn forget_says_what_it_could_not_remove_and_fails() {
    // The settings cannot be removed: the passphrase still goes, and the command fails.
    let stage = new_stage(&dead_address(), Some(PASSPHRASE), None);
    block_the_settings_file(&stage);
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(!cli::setup(&mut terminal, &stage.services, true).await);
    let printed = terminal.printed();
    assert!(
        printed.starts_with(
            "The choice to read the game's profile could not be removed: the settings file "
        ),
        "{printed}"
    );
    assert!(printed.contains("The passphrase was removed from the test's key store in memory."));
    assert_eq!(stage.store.stored(), None);

    // The key store cannot be changed: the choice still goes, and the command fails.
    let stage = new_stage(&dead_address(), Some(PASSPHRASE), None);
    stage
        .services
        .settings
        .save(&Settings {
            passphrase_from_game: true,
            game_folder: None,
            ..Settings::default()
        })
        .expect("the choice is saved");
    *stage.store.broken.lock().expect("lock") = Some("the keychain is locked".to_owned());
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(!cli::setup(&mut terminal, &stage.services, true).await);
    let printed = terminal.printed();
    assert!(printed.contains("The passphrase could not be removed: the keychain is locked"));
    assert!(printed.contains("The server no longer reads the passphrase from the game's profile."));
    let settings = stage.services.settings.load().expect("readable");
    assert!(!settings.passphrase_from_game);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn setup_ends_plainly_when_it_cannot_read_the_input_or_keep_the_settings() {
    // The input ends before a passphrase was typed: nothing is stored.
    let stage = stage_without_game();
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(!cli::setup(&mut terminal, &stage.services, false).await);
    assert!(terminal
        .printed()
        .contains("The passphrase could not be read: no more input. Nothing was stored."));
    assert_eq!(stage.store.stored(), None);

    // A settings file that is not what setup wrote is written anew.
    let stage = stage_without_game();
    let path = stage
        .services
        .settings
        .path()
        .expect("a place")
        .to_path_buf();
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
    std::fs::write(&path, "not what setup wrote").expect("written");
    let mut terminal = ScriptedTerminal::new(&[PASSPHRASE], &["n"]);
    assert!(cli::setup(&mut terminal, &stage.services, false).await);
    assert_eq!(stage.store.stored().as_deref(), Some(PASSPHRASE));
    assert_eq!(
        stage.services.settings.load().expect("readable again"),
        Settings::default()
    );

    // Settings that can be neither read nor written: the passphrase is stored, and the
    // command says what to run to clear the rest.
    let stage = stage_without_game();
    block_the_settings_file(&stage);
    let mut terminal = ScriptedTerminal::new(&[PASSPHRASE], &["n"]);
    assert!(!cli::setup(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    assert!(
        printed.contains("The earlier choice to read the game's profile could not be taken back"),
        "{printed}"
    );
    assert!(printed
        .contains("Run `sc-blackbox-mcp setup --forget`, then `sc-blackbox-mcp setup` again."));
    assert!(!printed.contains("Step 4 of 4"), "{printed}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn setup_names_a_test_that_did_not_finish_and_the_variable_that_comes_first() {
    // The game answers, but not with its list of actions: what it said is named, and the
    // passphrase stays stored for a later test.
    let game = start_failing_game().await;
    let stage = new_stage(&game.addr().to_string(), None, Some("another-made-up-one"));
    let mut terminal = ScriptedTerminal::new(&[PASSPHRASE], &["y"]);
    assert!(cli::setup(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    assert!(printed.contains("  The test did not finish: "), "{printed}");
    assert!(printed.contains("made-up failure"), "{printed}");
    assert!(printed
        .contains("The passphrase is stored; `sc-blackbox-mcp doctor --game` tests it later."));
    assert_eq!(stage.store.stored().as_deref(), Some(PASSPHRASE));
    // The environment variable is set here, and it comes first: setup says so at the end.
    assert!(
        printed.contains("Note: the environment variable SC_BLACKBOX_TELEMETRY_PASSPHRASE is set here. It comes first"),
        "{printed}"
    );
    assert!(!printed.contains(PASSPHRASE) && !printed.contains("another-made-up-one"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn doctor_marks_a_passphrase_that_cannot_be_used_and_ends_with_the_next_step() {
    // A blank environment variable is ignored, and the stored passphrase is in use.
    let stage = new_stage(&dead_address(), Some(PASSPHRASE), Some("   "));
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::doctor(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    assert!(printed.contains(
        "[info] Passphrase: SC_BLACKBOX_TELEMETRY_PASSPHRASE is set but blank; it is ignored."
    ));
    assert!(printed.contains("[ok]   Passphrase in use: the one from the key store."));

    // Texts that cannot be a passphrase, in the variable or in the key store, are failures
    // with a next step. Neither is shown.
    for (stored, in_environment, failure) in [
        (
            None,
            Some("caf\u{e9}-made-up"),
            "[FAIL] Passphrase: the text in SC_BLACKBOX_TELEMETRY_PASSPHRASE cannot be used: it holds a character outside printable ASCII",
        ),
        (
            Some("caf\u{e9}-made-up"),
            None,
            "[FAIL] Passphrase: the one stored in the test's key store in memory cannot be used.",
        ),
    ] {
        let stage = new_stage(&dead_address(), stored, in_environment);
        let mut terminal = ScriptedTerminal::new(&[], &[]);
        assert!(cli::doctor(&mut terminal, &stage.services, false).await);
        let printed = terminal.printed();
        assert!(printed.contains(failure), "{printed}");
        assert!(printed.contains("[info] Passphrase in use: none."), "{printed}");
        assert!(
            result_line(&printed)
                .ends_with("For a real game, first fix what is marked [FAIL] above."),
            "{printed}"
        );
        assert!(!printed.contains("made-up"), "{printed}");
    }

    // Nothing set up and no game asked: the last line says how to begin.
    let stage = stage_without_game();
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::doctor(&mut terminal, &stage.services, false).await);
    assert_eq!(
        result_line(&terminal.printed()),
        "Result: the server works with the fake game. For a real game, run `sc-blackbox-mcp setup` once and start the server with --live."
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn doctor_names_no_source_where_the_server_would_stop() {
    // The server asks the sources in order, and it stops at a text in the variable that
    // cannot be a passphrase and at settings that cannot be read. The good passphrase in
    // the key store is not reached then, so doctor may neither name it nor send it.
    let game = start_game(PASSPHRASE).await;
    let bad_variable = new_stage(
        &game.addr().to_string(),
        Some(PASSPHRASE),
        Some("caf\u{e9}-made-up"),
    );
    let bad_settings = new_stage(&game.addr().to_string(), Some(PASSPHRASE), None);
    block_the_settings_file(&bad_settings);
    for stage in [&bad_variable, &bad_settings] {
        // What the server itself does with these sources.
        let env = Env::new(stage.confirm.clone(), stage.store.clone())
            .with_env_passphrase(stage.services.env_passphrase.clone())
            .with_game_profile(stage.services.settings.clone(), no_places());
        assert!(
            game_passphrase(
                env.env_passphrase.as_ref(),
                || env.game_profile("127.0.0.1:2942"),
                stage.store.as_ref(),
                &env.redactor,
            )
            .is_err(),
            "the server has a passphrase"
        );

        let mut terminal = ScriptedTerminal::new(&[], &[]);
        assert!(cli::doctor(&mut terminal, &stage.services, true).await);
        let printed = terminal.printed();
        assert!(printed.contains("[FAIL] "), "{printed}");
        assert!(
            printed.contains(
                "[info] Passphrase in use: none.\n       The server stops at the problem marked [FAIL] above and does not try the next source."
            ),
            "{printed}"
        );
        assert!(!printed.contains("accepted the passphrase"), "{printed}");
        // The next step is the one under [FAIL], and no other.
        assert_eq!(printed.matches("Next: ").count(), 1, "{printed}");
        assert!(
            result_line(&printed)
                .ends_with("For a real game, first fix what is marked [FAIL] above."),
            "{printed}"
        );
    }
    assert!(
        game.counters().list_actions_calls.is_empty(),
        "the stored passphrase was sent"
    );

    // A good variable comes before the settings: the server does not read them then.
    let stage = new_stage(&game.addr().to_string(), None, Some(PASSPHRASE));
    block_the_settings_file(&stage);
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::doctor(&mut terminal, &stage.services, true).await);
    let printed = terminal.printed();
    assert!(
        printed.contains("[ok]   Passphrase in use: the one from the environment variable."),
        "{printed}"
    );
    assert!(!printed.contains("The server stops"), "{printed}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn doctor_says_how_the_game_answered_the_stored_passphrase() {
    // No game answers.
    let stage = new_stage(&dead_address(), Some(PASSPHRASE), None);
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::doctor(&mut terminal, &stage.services, true).await);
    assert!(
        result_line(&terminal.printed()).contains("A passphrase is set up, but no game answered."),
        "{}",
        terminal.printed()
    );

    // The game refuses the stored one: copy it again and run setup.
    let game = start_game("another-made-up-one").await;
    let stage = new_stage(&game.addr().to_string(), Some(PASSPHRASE), None);
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::doctor(&mut terminal, &stage.services, true).await);
    let printed = terminal.printed();
    assert!(printed.contains("refused the passphrase from the key store."));
    assert!(
        printed.contains("and run `sc-blackbox-mcp setup`."),
        "{printed}"
    );
    assert_eq!(game.counters().rejected_calls, 1, "asked once");

    // The game answers with an error: what it said is shown, without the passphrase.
    let game = start_failing_game().await;
    let stage = new_stage(&game.addr().to_string(), Some(PASSPHRASE), None);
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::doctor(&mut terminal, &stage.services, true).await);
    let printed = terminal.printed();
    assert!(
        printed.contains(&format!("[info] Game at {}: ", game.addr())),
        "{printed}"
    );
    assert!(printed.contains("made-up failure"), "{printed}");
    assert_eq!(
        result_line(&printed),
        "Result: the server works with the fake game. The game could not be checked: see the line about the game above."
    );
    assert!(!printed.contains(PASSPHRASE));

    // An address on another computer named on the command line: the warning comes before
    // the question, and without a yes nothing is sent.
    let mut stage = new_stage("192.0.2.10:2942", Some(PASSPHRASE), None);
    stage.services.game_address_named = true;
    let mut terminal = ScriptedTerminal::new(&[], &[""]);
    assert!(cli::doctor(&mut terminal, &stage.services, true).await);
    let printed = terminal.printed();
    let warning = printed
        .find("[info] 192.0.2.10:2942 is not this computer. The connection is not encrypted")
        .unwrap_or_else(|| panic!("no warning:\n{printed}"));
    let question = printed.find("Send the passphrase").expect("the question");
    assert!(warning < question, "{printed}");
    assert!(printed.contains("You did not say yes, so nothing was sent."));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn doctor_checks_everything_and_shows_neither_the_passphrase_nor_the_window() {
    // A game that accepts the stored passphrase.
    let game = start_game(PASSPHRASE).await;
    let stage = new_stage(&game.addr().to_string(), Some(PASSPHRASE), None);
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::doctor(&mut terminal, &stage.services, true).await);
    let printed = terminal.printed();
    assert!(
        printed.contains("[ok]   Fake game: started, connected, listed actions and read 3 frames.")
    );
    assert!(printed.contains("[ok]   Passphrase: one is stored in the test's key store in memory."));
    assert!(printed.contains("accepted the passphrase from the key store. It lists 1 action."));
    assert!(printed.contains("the test's stand-in, which shows nothing"));
    assert!(printed.contains("unofficial and independent"));
    assert!(printed.contains("sc-5.0.4"));
    assert!(!printed.contains(PASSPHRASE), "{printed}");
    // The last line names the next step for this case.
    assert!(
        result_line(&printed)
            .contains("Your game accepts the passphrase. To use it, start the server with --live"),
        "{printed}"
    );
    // The window is described, never opened.
    assert!(stage.confirm.asked().is_empty());

    // The environment variable comes first; a game that refuses it is a failure with a
    // next step.
    let stage = new_stage(
        &game.addr().to_string(),
        Some(PASSPHRASE),
        Some("another-made-up-one"),
    );
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::doctor(&mut terminal, &stage.services, true).await);
    let printed = terminal.printed();
    assert!(printed.contains("found in the environment variable SC_BLACKBOX_TELEMETRY_PASSPHRASE"));
    assert!(printed.contains("The environment variable comes first"));
    assert!(printed.contains("[FAIL] Game at"));
    assert!(printed.contains("refused the passphrase from the environment variable"));
    assert!(printed.contains("Next: copy it again from Options"));
    assert!(
        result_line(&printed).ends_with("For a real game, first fix what is marked [FAIL] above."),
        "{printed}"
    );
    assert!(!printed.contains(PASSPHRASE) && !printed.contains("another-made-up-one"));

    // Nothing stored and no game: the server still works with the fake game.
    let stage = stage_without_game();
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::doctor(&mut terminal, &stage.services, true).await);
    let printed = terminal.printed();
    assert!(printed.contains("none is stored"));
    assert!(printed.contains("nothing answers"));
    assert_eq!(
        result_line(&printed),
        "Result: the server works with the fake game. For a real game, run `sc-blackbox-mcp setup` once and start the server with --live."
    );

    // A key store that cannot be read is a failure with a next step.
    let stage = stage_without_game();
    *stage.store.broken.lock().expect("lock") = Some("the keychain is locked".to_owned());
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    cli::doctor(&mut terminal, &stage.services, true).await;
    let printed = terminal.printed();
    assert!(printed.contains("[FAIL] Key store: the keychain is locked"));
    assert!(
        result_line(&printed).ends_with("For a real game, first fix what is marked [FAIL] above."),
        "{printed}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn doctor_contacts_no_game_unless_a_person_asks_for_it_at_a_terminal() {
    // A listener that would accept the stored passphrase. Whatever reaches it is counted.
    let game = start_game(PASSPHRASE).await;
    let reached = |game: &MockServer| {
        let counters = game.counters();
        counters.list_actions_calls.len() + counters.rejected_calls
    };

    // Plain `doctor`: no game is contacted, and it says how to ask for that.
    let stage = new_stage(&game.addr().to_string(), Some(PASSPHRASE), None);
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::doctor(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    assert!(
        printed.contains(
            "[info] Game: not asked. No game was contacted and the passphrase was sent nowhere."
        ),
        "{printed}"
    );
    assert!(
        printed.contains("run in a terminal you opened yourself: sc-blackbox-mcp doctor --game")
    );
    assert!(
        result_line(&printed).contains("your game was not asked whether it accepts it"),
        "{printed}"
    );
    assert_eq!(reached(&game), 0, "plain doctor sent something to the game");

    // `doctor --game` where nobody can answer, as when a program runs it: nothing is
    // sent, it says why, and the command fails.
    let mut terminal = ScriptedTerminal::new(&[], &["yes", "yes"]);
    terminal.interactive = false;
    assert!(!cli::doctor(&mut terminal, &stage.services, true).await);
    let printed = terminal.printed();
    assert!(printed.contains("[FAIL] Game: not asked."), "{printed}");
    assert!(printed.contains("it needs a person at a terminal"));
    assert!(printed
        .contains("Next: open a terminal window yourself and run: sc-blackbox-mcp doctor --game"));
    assert_eq!(reached(&game), 0, "doctor sent something without a person");

    // An address named on the command line: the person is asked first, the question
    // names the address and where the passphrase comes from, and the default is no.
    let mut stage = new_stage(&game.addr().to_string(), Some(PASSPHRASE), None);
    stage.services.game_address_named = true;
    for answer in ["", "n", "no", "maybe", "yess", "ja"] {
        let mut terminal = ScriptedTerminal::new(&[], &[answer]);
        assert!(cli::doctor(&mut terminal, &stage.services, true).await);
        let printed = terminal.printed();
        assert!(
            printed.contains(&format!(
                "Send the passphrase from the key store to {}? Type yes to send it, or press Enter to send nothing: [y/N] ",
                game.addr()
            )),
            "{printed}"
        );
        assert!(
            printed.contains("not asked. You did not say yes, so nothing was sent."),
            "{answer:?}: {printed}"
        );
        assert!(result_line(&printed).contains("was not asked, because you did not say yes"));
        assert_eq!(
            reached(&game),
            0,
            "{answer:?} sent something to the address"
        );
    }
    // With yes it is asked, once.
    for answer in ["yes", " Y "] {
        let before = reached(&game);
        let mut terminal = ScriptedTerminal::new(&[], &[answer]);
        assert!(cli::doctor(&mut terminal, &stage.services, true).await);
        let printed = terminal.printed();
        assert!(
            printed.contains("accepted the passphrase from the key store. It lists 1 action."),
            "{printed}"
        );
        assert_eq!(reached(&game), before + 1);
        assert!(!printed.contains(PASSPHRASE));
    }
    assert_eq!(game.counters().rejected_calls, 0);

    // Without a passphrase in use nothing secret can be sent, so there is no question.
    let mut stage = new_stage(&game.addr().to_string(), None, None);
    stage.services.game_address_named = true;
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::doctor(&mut terminal, &stage.services, true).await);
    let printed = terminal.printed();
    assert!(!printed.contains("Send the passphrase"), "{printed}");
    assert!(printed.contains("its telemetry service answers and demands a passphrase"));

    // On the command line --game-address needs --game.
    let error = Cli::try_parse_from([
        "sc-blackbox-mcp",
        "doctor",
        "--game-address",
        "127.0.0.1:4000",
    ])
    .expect_err("--game is required");
    assert!(error.to_string().contains("--game"), "{error}");
    assert!(matches!(
        Cli::try_parse_from(["sc-blackbox-mcp", "doctor", "--game"])
            .expect("doctor --game")
            .command,
        Some(Command::Doctor {
            game: true,
            game_address: None
        })
    ));
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_commands_to_run_next_name_the_address_that_was_named() {
    // setup and doctor asked the game at an address of its own. The server goes to the
    // usual one unless its command names this one too.
    let game = start_game(PASSPHRASE).await;
    let address = game.addr().to_string();
    let serve = format!("sc-blackbox-mcp serve --live --game-address {address}");
    let mut stage = new_stage(&address, None, None);
    stage.services.game_address_named = true;
    let mut terminal = ScriptedTerminal::new(&[PASSPHRASE], &["y"]);
    assert!(cli::setup(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    assert!(printed.contains(&format!("    {serve}\n")), "{printed}");
    let mut terminal = ScriptedTerminal::new(&[], &["yes"]);
    assert!(cli::doctor(&mut terminal, &stage.services, true).await);
    let printed = terminal.printed();
    assert!(
        result_line(&printed).contains(&format!("(`{serve}`)")),
        "{printed}"
    );

    // No game there, and a game that refuses the passphrase: the next try goes to the
    // same address.
    let mut stage = new_stage(&dead_address(), None, None);
    stage.services.game_address_named = true;
    let named = format!("--game-address {}", stage.services.game_address);
    let mut terminal = ScriptedTerminal::new(&[PASSPHRASE], &["y"]);
    assert!(cli::setup(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    assert!(
        printed.contains(&format!(
            "`sc-blackbox-mcp doctor --game {named}` tests it later."
        )),
        "{printed}"
    );
    let mut stage = new_stage(&address, Some("another-made-up-one"), None);
    stage.services.game_address_named = true;
    let mut terminal = ScriptedTerminal::new(&[], &["yes"]);
    assert!(cli::doctor(&mut terminal, &stage.services, true).await);
    let setup = format!("run `sc-blackbox-mcp setup --game-address {address}`");
    assert!(
        terminal.printed().contains(&setup),
        "{}",
        terminal.printed()
    );
    let mut terminal = ScriptedTerminal::new(&["another-made-up-one"], &["yes"]);
    assert!(!cli::setup(&mut terminal, &stage.services, false).await);
    assert!(
        terminal.printed().contains(&setup),
        "{}",
        terminal.printed()
    );

    // Every other line that names a command, too: no folder to read, no terminal, and three
    // texts that cannot be a passphrase.
    let mut stage = new_stage("192.0.2.10:4000", None, None);
    stage.services.game_address_named = true;
    let at = "--game-address 192.0.2.10:4000";
    let too_long = "x".repeat(10_000);
    let mut terminal = ScriptedTerminal::new(&[&too_long, &too_long, &too_long], &[]);
    assert!(!cli::setup(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    assert!(printed.contains("Nothing was stored."), "{printed}");
    for (index, _) in printed.match_indices("sc-blackbox-mcp setup") {
        let rest = &printed[index..];
        // The first line of all is the command's own title.
        assert!(
            rest.starts_with("sc-blackbox-mcp setup: give")
                || rest.starts_with(&format!("sc-blackbox-mcp setup {at}")),
            "{printed}"
        );
    }
    assert!(printed.matches(at).count() >= 2, "{printed}");
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    assert!(cli::doctor(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    assert!(
        printed.contains(&format!("run `sc-blackbox-mcp setup {at}`")),
        "{printed}"
    );

    // The usual address needs no naming, also when it was named.
    let mut stage = new_stage("127.0.0.1:2942", None, None);
    stage.services.game_address_named = true;
    let mut terminal = ScriptedTerminal::new(&[PASSPHRASE], &["n"]);
    assert!(cli::setup(&mut terminal, &stage.services, false).await);
    let printed = terminal.printed();
    assert!(
        printed.contains("    sc-blackbox-mcp serve --live\n"),
        "{printed}"
    );
    assert!(!printed.contains("--game-address"), "{printed}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn doctor_does_not_say_that_a_passphrase_was_accepted_when_none_was_sent() {
    let game = MockServer::builder().start().await;
    let stage = new_stage(&game.addr().to_string(), None, None);
    let mut terminal = ScriptedTerminal::new(&[], &["yes"]);
    assert!(cli::doctor(&mut terminal, &stage.services, true).await);
    let printed = terminal.printed();
    assert!(
        printed.contains("demands no passphrase, so none was sent"),
        "{printed}"
    );
    assert!(!printed.contains("accepted the passphrase"), "{printed}");
    assert!(!printed.contains("accepts the passphrase."), "{printed}");
}

/// The last line `doctor` printed: what to do next.
fn result_line(printed: &str) -> &str {
    printed
        .lines()
        .rev()
        .find(|line| line.starts_with("Result: "))
        .expect("doctor ends with a Result line")
}

/// Waits for the line that names the fake game's address.
async fn printed_address(terminal: &ScriptedTerminal) -> String {
    for _ in 0..200 {
        if let Some(line) = terminal
            .printed()
            .lines()
            .find_map(|line| line.strip_prefix("Fake game listening at "))
        {
            return line.to_owned();
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("no address was printed:\n{}", terminal.printed());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_mock_command_runs_the_fake_game_until_it_is_stopped() {
    let terminal = ScriptedTerminal::new(&[], &[]);
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let mut for_command = terminal.clone();
    let running = tokio::spawn(async move {
        cli::mock(
            &mut for_command,
            MockOptions {
                capture: None,
                frames: "flight".to_owned(),
                passphrase: Some("made-up-for-the-mock".to_owned()),
                interval_ms: 5,
            },
            async {
                let _ = stopped.await;
            },
        )
        .await
    });

    // A client of the SDK reaches it at the printed address, with the passphrase.
    let address = printed_address(&terminal).await;
    assert!(address.starts_with("127.0.0.1:"));
    let passphrase = Passphrase::parse("made-up-for-the-mock")
        .expect("valid")
        .expect("not empty");
    let link = connect(&address, Some(&passphrase))
        .await
        .expect("it listens");
    let actions = list_triggerable_actions(&link)
        .await
        .expect("it lists actions");
    assert_eq!(actions.len(), 194);
    let no_passphrase = connect(&address, None).await.expect("it listens");
    assert!(list_triggerable_actions(&no_passphrase).await.is_err());

    stop.send(()).expect("the command is running");
    assert!(running.await.expect("the command ends"));
    let printed = terminal.printed();
    assert!(printed.contains("Press Ctrl-C to stop"));
    assert!(printed.contains("Every name and number is made up"));
    assert!(
        printed.contains("calls refused for the passphrase: 1"),
        "{printed}"
    );
    assert!(!printed.contains("made-up-for-the-mock"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_mock_command_replays_a_capture_and_refuses_what_it_cannot_run() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let file = folder.path().join("four.bin");
    capture::write_file(&file, &sample_frames(4)).expect("written");

    let terminal = ScriptedTerminal::new(&[], &[]);
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let mut for_command = terminal.clone();
    let options = MockOptions {
        capture: Some(file.clone()),
        frames: "flight".to_owned(),
        passphrase: None,
        interval_ms: 5,
    };
    let running = tokio::spawn(async move {
        cli::mock(&mut for_command, options, async {
            let _ = stopped.await;
        })
        .await
    });
    let address = printed_address(&terminal).await;
    let link = connect(&address, None).await.expect("it listens");
    let mut stream = service_client(&link)
        .telemetry_stream(TelemetryStreamRequest {})
        .await
        .expect("a stream")
        .into_inner();
    let first = stream.message().await.expect("a frame").expect("a frame");
    assert_eq!(first, sample_frames(4)[0]);
    assert_eq!(
        sample_frame_heart_rate(&first),
        sample_frame_heart_rate(&sample_frames(4)[0])
    );
    assert!(sample_frame_heart_rate(&first).is_some());
    drop(stream);
    stop.send(()).expect("the command is running");
    assert!(running.await.expect("the command ends"));
    assert!(terminal.printed().contains("4 frames replayed from"));

    // What cannot run says why and ends at once.
    let never = || async { std::future::pending::<()>().await };
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    let missing = MockOptions {
        capture: Some(folder.path().join("missing.bin")),
        frames: "flight".to_owned(),
        passphrase: None,
        interval_ms: 50,
    };
    assert!(!cli::mock(&mut terminal, missing, never()).await);
    assert!(terminal.printed().contains("cannot be replayed"));

    // Something that is not a regular file is not opened: a device never ends.
    #[cfg(unix)]
    {
        let mut terminal = ScriptedTerminal::new(&[], &[]);
        let device = MockOptions {
            capture: Some(std::path::PathBuf::from("/dev/zero")),
            frames: "flight".to_owned(),
            passphrase: None,
            interval_ms: 50,
        };
        let ended = tokio::time::timeout(
            Duration::from_secs(5),
            cli::mock(&mut terminal, device, never()),
        )
        .await
        .expect("the command ends at once");
        assert!(!ended);
        let printed = terminal.printed();
        assert!(
            printed.contains("/dev/zero is not a regular file, so it was not opened."),
            "{printed}"
        );
        assert!(printed.contains("leave --capture out"), "{printed}");
    }

    let empty = folder.path().join("empty.bin");
    std::fs::write(&empty, b"").expect("written");
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    let options = MockOptions {
        capture: Some(empty),
        frames: "flight".to_owned(),
        passphrase: None,
        interval_ms: 50,
    };
    assert!(!cli::mock(&mut terminal, options, never()).await);
    assert!(terminal.printed().contains("holds no frames"));

    let mut terminal = ScriptedTerminal::new(&[], &[]);
    let options = MockOptions {
        capture: None,
        frames: "flight".to_owned(),
        passphrase: None,
        interval_ms: 0,
    };
    assert!(!cli::mock(&mut terminal, options, never()).await);
    assert!(terminal
        .printed()
        .contains("--interval-ms must be from 1 to 60000"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_mock_command_sends_every_reading_when_it_is_asked_to() {
    let cli = Cli::try_parse_from(["sc-blackbox-mcp", "mock", "--frames", "all_readings"])
        .expect("a scenario by its name");
    let Some(Command::Mock { frames, .. }) = cli.command else {
        panic!("expected mock");
    };
    let terminal = ScriptedTerminal::new(&[], &[]);
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let mut for_command = terminal.clone();
    let options = MockOptions {
        capture: None,
        frames,
        passphrase: None,
        interval_ms: 5,
    };
    let running = tokio::spawn(async move {
        cli::mock(&mut for_command, options, async {
            let _ = stopped.await;
        })
        .await
    });
    let address = printed_address(&terminal).await;
    let link = connect(&address, None).await.expect("it listens");
    let mut stream = service_client(&link)
        .telemetry_stream(TelemetryStreamRequest {})
        .await
        .expect("a stream")
        .into_inner();
    let first = stream.message().await.expect("a frame").expect("a frame");
    assert!(first.turret.is_some() && first.vehicle.is_some());
    assert!(first.game.expect("the game").debug.is_some());
    drop(stream);
    stop.send(()).expect("the command is running");
    assert!(running.await.expect("the command ends"));
    assert!(terminal
        .printed()
        .contains("4000 frames of the made-up scenario all_readings"));

    // Without it, the flight. A name that is no scenario, and a scenario together with a
    // capture file, are refused.
    let plain = Cli::try_parse_from(["sc-blackbox-mcp", "mock"]).expect("no arguments is fine");
    assert!(matches!(plain.command, Some(Command::Mock { frames, .. }) if frames == "flight"));
    for refused in [
        &["sc-blackbox-mcp", "mock", "--frames", "nothing"][..],
        &[
            "sc-blackbox-mcp",
            "mock",
            "--frames",
            "flight",
            "--capture",
            "a.bin",
        ][..],
    ] {
        assert!(Cli::try_parse_from(refused).is_err(), "{refused:?}");
    }
}

#[test]
fn the_command_line_has_the_switches_of_the_rules_and_no_way_around_them() {
    // No command: the server, with a fresh install's settings.
    let cli = Cli::try_parse_from(["sc-blackbox-mcp"]).expect("no arguments is fine");
    assert!(cli.command.is_none());
    assert!(!cli.serve.live && !cli.serve.live_actions && cli.serve.game_address.is_none());

    let cli = Cli::try_parse_from(["sc-blackbox-mcp", "--live"]).expect("--live");
    assert!(cli.serve.live && !cli.serve.live_actions);
    let cli = Cli::try_parse_from(["sc-blackbox-mcp", "serve", "--live", "--live-actions"])
        .expect("both switches");
    match cli.command {
        Some(Command::Serve(serve)) => assert!(serve.live && serve.live_actions),
        other => panic!("expected serve, got {other:?}"),
    }

    // Actions against a game need --live as well; so does another game address.
    for arguments in [
        vec!["sc-blackbox-mcp", "--live-actions"],
        vec!["sc-blackbox-mcp", "serve", "--live-actions"],
        vec!["sc-blackbox-mcp", "--game-address", "127.0.0.1:4000"],
    ] {
        let error = Cli::try_parse_from(&arguments).expect_err("--live is required");
        assert!(error.to_string().contains("--live"), "{error}");
    }

    // The switches of `serve` are these three and nothing else: no flag skips the
    // confirmation window, and the passphrase is no argument.
    let command = Cli::command();
    let serve = command.find_subcommand("serve").expect("serve");
    let mut flags: Vec<&str> = serve
        .get_arguments()
        .filter_map(|argument| argument.get_long())
        .collect();
    flags.sort_unstable();
    assert_eq!(flags, ["game-address", "live", "live-actions"]);
    for attempt in [
        "--yes",
        "--no-confirm",
        "--always-allow",
        "--skip-confirmation",
        "--passphrase",
        "--confirm",
    ] {
        assert!(
            Cli::try_parse_from([
                "sc-blackbox-mcp",
                "serve",
                "--live",
                "--live-actions",
                attempt
            ])
            .is_err(),
            "{attempt} must not exist"
        );
    }

    // The other commands.
    assert!(matches!(
        Cli::try_parse_from(["sc-blackbox-mcp", "setup", "--forget"])
            .expect("setup")
            .command,
        Some(Command::Setup { forget: true, .. })
    ));
    // Plain `doctor` contacts no game: that needs --game.
    assert!(matches!(
        Cli::try_parse_from(["sc-blackbox-mcp", "doctor"])
            .expect("doctor")
            .command,
        Some(Command::Doctor {
            game: false,
            game_address: None
        })
    ));
    match Cli::try_parse_from([
        "sc-blackbox-mcp",
        "mock",
        "--capture",
        "/tmp/x.bin",
        "--passphrase",
        "made-up",
        "--interval-ms",
        "20",
    ])
    .expect("mock")
    .command
    {
        Some(Command::Mock {
            capture,
            passphrase,
            interval_ms,
            ..
        }) => {
            assert_eq!(capture.as_deref(), Some(Path::new("/tmp/x.bin")));
            assert_eq!(passphrase.as_deref(), Some("made-up"));
            assert_eq!(interval_ms, 20);
        }
        other => panic!("expected mock, got {other:?}"),
    }

    // The help carries the line every document carries.
    let help = Cli::command().render_long_help().to_string();
    assert!(help.contains(
        "This project is unofficial and independent. It is neither endorsed nor supported by\nRoberts Space Industries or Cloud Imperium Games."
    ));
}

#[test]
fn live_actions_without_live_stay_off_however_the_server_is_built() {
    let stage = new_stage("127.0.0.1:2942", None, None);
    let arguments = ServeArgs {
        live: false,
        live_actions: true,
        game_address: Some("127.0.0.1:4000".to_owned()),
    };
    let (_server, _telemetry, env) = build_server(&arguments, stage.services).expect("it builds");
    assert!(!env.live);
    assert!(!env.live_actions, "actions need --live too");
    assert!(env.game_address.is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_https_game_address_is_refused() {
    // The service does not use encryption, so its address is written as host:port. A
    // listener stands at the address to show that nothing is sent.
    let plain = MockServer::builder()
        .actions([("stand_in_press", "stand_in")])
        .start()
        .await;
    let https = format!("https://{}", plain.addr());

    // serve: the server does not start.
    let stage = new_stage("127.0.0.1:2942", Some(PASSPHRASE), None);
    let arguments = ServeArgs {
        live: true,
        live_actions: false,
        game_address: Some(https.clone()),
    };
    let refused = match build_server(&arguments, stage.services) {
        Ok(_) => panic!("the server started with an https address"),
        Err(refused) => refused,
    };
    assert!(refused.starts_with("--game-address: "), "{refused}");
    assert!(refused.contains("does not use encryption"), "{refused}");
    assert!(refused.contains("host:port"), "{refused}");

    // setup and doctor: they end at once, and the stored passphrase is not read.
    for command in [&["setup"][..], &["doctor", "--game"]] {
        let stage = new_stage("127.0.0.1:2942", Some(PASSPHRASE), None);
        let store = stage.store.clone();
        let cli = Cli::try_parse_from(
            ["sc-blackbox-mcp"]
                .iter()
                .chain(command)
                .chain(&["--game-address", https.as_str()]),
        )
        .expect("the command line parses");
        assert_eq!(cli::run(cli, stage.services).await, 1, "{command:?}");
        assert_eq!(store.reads.load(std::sync::atomic::Ordering::SeqCst), 0);
    }
    assert_eq!(
        plain.counters().list_actions_calls.len(),
        0,
        "nothing was sent to the listener"
    );
}

/// The part of a source file that is not test code.
fn shipped_code(path: &Path) -> String {
    let source = std::fs::read_to_string(path).expect("a source file");
    source
        .split("#[cfg(test)]")
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn source_files(folder: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            source_files(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn the_program_has_one_confirmation_window_and_it_is_the_real_one() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    source_files(&root.join("src"), &mut files);
    assert!(files.len() > 15);

    // Outside test code, exactly one type can answer a confirmation: the window of the
    // operating system. A stand-in cannot be reached in the built program.
    let mut windows = Vec::new();
    for file in &files {
        for line in shipped_code(file).lines() {
            if line.trim_start().starts_with("impl Confirm for ") {
                windows.push(line.trim().to_owned());
            }
        }
    }
    assert_eq!(windows, ["impl Confirm for NativeConfirm {"]);

    // The program wires that window, the system's key store, the settings file of the
    // user who runs it and the places of this computer.
    let main = shipped_code(&root.join("src/main.rs"));
    assert!(main.contains("confirm: Arc::new(NativeConfirm)"));
    assert!(main.contains("secrets: Arc::new(KeyringStore)"));
    assert!(main.contains("settings: SettingsFile::for_this_user()"));
    assert!(main.contains("game_places: places_on_this_computer()"));
    assert!(main.contains("web: Arc::new(SystemCurl)"));
    // It reads these environment variables and no others: the passphrase and the log
    // level; the switch of the daily version check; the two that say where a user's
    // settings folder is (APPDATA on Windows, HOME elsewhere), and the home folder on
    // Windows (USERPROFILE), where `update` looks for the skill; the folder of Windows
    // (SystemRoot), where curl is; and, for the confirmation window on Linux, whether a
    // screen is there (DISPLAY, WAYLAND_DISPLAY). Not PATH: curl and the program for that
    // window are looked for only at fixed system paths, so a program earlier on PATH
    // cannot answer in their place.
    let mut read_from_environment = Vec::new();
    for file in &files {
        let code = shipped_code(file);
        for read in ["env::var(", "env::var_os(", "env::vars(", "env::vars_os("] {
            for (index, _) in code.match_indices(read) {
                let rest = &code[index..];
                let name = rest[..rest.find(')').unwrap_or(rest.len())].to_owned();
                read_from_environment.push(name);
            }
        }
    }
    read_from_environment.sort();
    read_from_environment.dedup();
    assert_eq!(
        read_from_environment,
        [
            "env::var(LOG_ENV",
            "env::var(PASSPHRASE_ENV",
            "env::var(VERSION_CHECK_ENV",
            "env::var_os(\"APPDATA\"",
            "env::var_os(\"DISPLAY\"",
            "env::var_os(\"HOME\"",
            "env::var_os(\"SystemRoot\"",
            "env::var_os(\"USERPROFILE\"",
            "env::var_os(\"WAYLAND_DISPLAY\""
        ],
        "every environment variable the program reads"
    );
}

#[test]
fn the_code_that_reads_the_games_profile_has_nothing_to_write_with() {
    // The game's profile is only read. The module that finds it holds no call that
    // writes, creates, renames or removes anything on disk, so it cannot change a file
    // of the game by accident either.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let finder = shipped_code(&root.join("src/game_profile.rs"));
    assert!(finder.contains("File::open("), "the module was read");
    for writes in [
        "fs::write",
        "File::create",
        "OpenOptions",
        "File::options",
        ".write(",
        "write_all",
        "create_dir",
        "remove_file",
        "remove_dir",
        "fs::rename",
        "fs::copy",
        "set_permissions",
        "set_modified",
        "set_len",
        "Command::new",
    ] {
        assert!(
            !finder.contains(writes),
            "`{writes}` is in src/game_profile.rs"
        );
    }

    // The program writes its own settings file and the version check's file, a capture or
    // a sample capture at the path the caller names, the skill into the folder the person
    // names, and with `update` the new program: each in the module that owns it.
    let mut files = Vec::new();
    source_files(&root.join("src"), &mut files);
    let mut writers: Vec<String> = files
        .iter()
        .filter(|file| {
            let code = shipped_code(file);
            ["fs::write(", "File::create(", "fs::rename(", "OpenOptions"]
                .iter()
                .any(|writes| code.contains(writes))
        })
        .map(|file| {
            file.strip_prefix(root)
                .expect("below the project")
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    writers.sort();
    assert!(
        writers.contains(&"src/settings.rs".to_owned()),
        "{writers:?}"
    );
    assert!(
        !writers.iter().any(|file| file == "src/game_profile.rs"
            || file == "src/secrets.rs"
            || file == "src/cli.rs"),
        "{writers:?}"
    );
}

#[test]
fn no_crate_that_calls_home_is_among_the_dependencies() {
    // The server's network use is the telemetry service it was told to connect to, and
    // the daily version check and `update`, which go through the system's curl
    // (src/web.rs). No crate for web requests, no telemetry or crash reporting, no crate
    // that updates the program by itself.
    let lock = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.lock"))
        .expect("Cargo.lock");
    let packages: Vec<&str> = lock
        .lines()
        .filter_map(|line| line.strip_prefix("name = \""))
        .filter_map(|rest| rest.strip_suffix('"'))
        .collect();
    assert!(packages.contains(&"tonic"), "the lock file was read");
    for forbidden in [
        "reqwest",
        "ureq",
        "isahc",
        "curl",
        "surf",
        "attohttpc",
        "sentry",
        "opentelemetry",
        "self_update",
        "update-informer",
        "posthog-rs",
        "segment",
    ] {
        assert!(
            !packages.contains(&forbidden),
            "{forbidden} is a dependency: check what it sends and to whom"
        );
    }
}

#[test]
fn only_the_version_check_and_update_reach_a_web_address_and_only_through_curl() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    source_files(&root.join("src"), &mut files);
    let relative = |file: &Path| {
        file.strip_prefix(root)
            .expect("below the project")
            .to_string_lossy()
            .replace('\\', "/")
    };
    let naming = |needle: &str| {
        let mut found: Vec<String> = files
            .iter()
            .filter(|file| shipped_code(file).contains(needle))
            .map(|file| relative(file))
            .collect();
        found.sort();
        found
    };
    // curl is started in one place, and the program wires that one way to the web.
    assert_eq!(naming("SystemCurl"), ["src/main.rs", "src/web.rs"]);
    assert_eq!(naming("impl Fetch for "), ["src/web.rs"]);
    // Only the version check and update ask for an address, and these are the addresses.
    assert_eq!(naming(".fetch"), ["src/update.rs", "src/version.rs"]);
    let mut hosts: Vec<String> = Vec::new();
    for file in &files {
        let code = shipped_code(file);
        for (index, _) in code.match_indices("\"https://") {
            let host: String = code[index + 9..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
                .collect();
            // An empty host is the check that an address starts with https://.
            if !host.is_empty() {
                hosts.push(host);
            }
        }
    }
    hosts.sort();
    hosts.dedup();
    assert_eq!(
        hosts,
        ["api.github.com", "blackbox.development.sc", "github.com"],
        "the web addresses in the program's code"
    );
}
