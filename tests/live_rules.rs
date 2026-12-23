// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The rules for a real game: what a fresh install cannot do, what `--live` allows, what
//! `--live-actions` allows, and where the passphrase may and may not go.
//!
//! The "game" in these tests is CIG's mock server, started by the test itself and reached
//! as target "game". To the server it is a real game: it is not the server's own fake
//! game, so every rule for a real game applies to it.
//!
//! The confirmation window is replaced by a stand-in that exists only in the test code,
//! and the key store by one in memory. No test shows a window or touches the real key
//! store.

mod common;

use std::time::Duration;

use common::{ChildServer, Harness, Options};
use sc_blackbox_mcp::confirm::{ConfirmRequest, Confirmation};
use sc_telemetry_mock::{sample_frames, ListActions, MockServer};
use sc_telemetry_proto::v1::TriggerableAction;
use serde_json::{json, Value};
use tonic::Code;

/// A made-up passphrase in the shape the game makes them. It is no real one.
const PASSPHRASE: &str = "quasar-lantern-0427-meridian";

fn action(name: &str, holdable: bool) -> TriggerableAction {
    TriggerableAction {
        action_name: name.to_owned(),
        category: "stand_in".to_owned(),
        holdable,
    }
}

/// Starts the stand-in for a real game. It demands `passphrase` when one is given.
async fn game_stand_in(passphrase: Option<&str>) -> MockServer {
    let mut builder = MockServer::builder()
        .frames(sample_frames(3))
        .interval(Duration::from_millis(10))
        .list_actions(ListActions::Ok(vec![
            action("stand_in_press", false),
            action("stand_in_hold", true),
        ]));
    if let Some(passphrase) = passphrase {
        builder = builder.passphrase(passphrase);
    }
    builder.start().await
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("`{key}` is missing in {value}"))
}

/// What the stand-in saw of calls that carry a passphrase or an action.
fn untouched(game: &MockServer) -> bool {
    let counters = game.counters();
    counters.stream_opens == 0
        && counters.list_actions_calls.is_empty()
        && counters.trigger_calls.is_empty()
        && counters.rejected_calls == 0
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_fresh_install_cannot_reach_a_game() {
    let game = game_stand_in(None).await;
    let address = game.addr().to_string();
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    let overview = client.ok("sdk_overview", json!({})).await;
    assert!(text(&overview["switched_on"], "real_game").starts_with("off"));
    assert!(text(&overview["switched_on"], "actions_against_a_real_game").starts_with("off"));

    // Target "game" is refused, with or without an address, and the answer says who can
    // switch it on.
    for arguments in [
        json!({"target": "game"}),
        json!({"target": "game", "address": address}),
    ] {
        let refused = client.err("telemetry_connect", arguments).await;
        assert!(text(&refused, "error").contains("without --live"));
        assert!(text(&refused, "next").contains("you cannot switch it on"));
        assert!(text(&refused, "next").contains("telemetry_mock_start"));
    }
    // A probe of an address that is not the fake game's is refused too.
    let refused = client
        .err("telemetry_probe", json!({"address": address}))
        .await;
    assert!(text(&refused, "error").contains("without --live"));

    // Target "mock" cannot be pointed at another address.
    client.ok("telemetry_mock_start", json!({})).await;
    let not_the_mock = client
        .err(
            "telemetry_connect",
            json!({"target": "mock", "address": address}),
        )
        .await;
    assert!(text(&not_the_mock, "next").contains("Leave `address` out"));

    // Nothing reached the game.
    assert!(untouched(&game), "{:?}", game.counters());
    harness.shut_down().await;
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_live_the_passphrase_goes_from_the_key_store_to_the_games_address_only() {
    let game = game_stand_in(Some(PASSPHRASE)).await;
    let address = game.addr().to_string();
    let mut harness = Harness::start_with(Options {
        live: true,
        game_address: Some(address.clone()),
        stored_passphrase: Some(PASSPHRASE.to_owned()),
        ..Options::default()
    })
    .await;
    let client = &mut harness.client;

    // The passphrase is never a tool argument: a call that carries one is refused before
    // anything is sent, and the answer does not repeat it.
    let as_argument = client
        .call(
            "telemetry_connect",
            json!({"target": "game", "passphrase": PASSPHRASE}),
        )
        .await;
    assert!(as_argument.is_error);
    assert!(as_argument.text.contains("never a tool argument"));
    assert!(!as_argument.text.contains(PASSPHRASE));

    // Another address is refused, also one on this computer: a caller that could choose
    // the port could point the passphrase at a listener of its own. So could one that
    // names this computer in another way than the person did: `localhost` with the game's
    // own port reaches the game here, and is refused all the same, and so are the other
    // addresses of this computer at the game's default port.
    let elsewhere = MockServer::builder().start().await;
    let port = game.addr().port();
    for other in [
        elsewhere.addr().to_string(),
        "192.168.1.20:2942".to_owned(),
        format!("localhost:{port}"),
        "localhost:2942".to_owned(),
        "[::1]:2942".to_owned(),
        "127.0.0.2:2942".to_owned(),
    ] {
        let refused = client
            .err(
                "telemetry_connect",
                json!({"target": "game", "address": other}),
            )
            .await;
        assert_eq!(
            text(&refused, "error"),
            format!(
                "The game's passphrase is sent only to the game's own address, 127.0.0.1:2942, \
                 or {address}, the address the person named with --game-address. {other} is \
                 another address, so nothing was sent."
            )
        );
        assert!(text(&refused, "next").contains("--game-address"));
        assert!(text(&refused, "next").contains(
            "Write this computer as 127.0.0.1: localhost, [::1] and its other addresses are refused unless the person named them."
        ));
    }
    assert!(
        untouched(&elsewhere),
        "nothing was sent to the other listener"
    );
    assert!(
        untouched(&game),
        "nothing was sent to the game by another name"
    );

    // An https:// address is refused, also the game's own: the service does not use
    // encryption, so its address is written as host:port.
    for (tool, arguments) in [
        (
            "telemetry_connect",
            json!({"target": "game", "address": format!("https://{address}")}),
        ),
        (
            "telemetry_probe",
            json!({"address": format!("https://{address}")}),
        ),
    ] {
        let refused = client.err(tool, arguments).await;
        assert!(
            text(&refused, "error").contains("does not use encryption"),
            "{refused}"
        );
        assert!(text(&refused, "error").contains("Nothing was sent"));
        assert!(text(&refused, "next").contains("host:port"));
    }
    // Text that only begins like an address on this computer is no address. It is refused
    // as a whole, before anything is dialled: what is checked is what would be dialled.
    for (tool, arguments) in [
        (
            "telemetry_probe",
            json!({"address": "127.0.0.1:x@example.invalid"}),
        ),
        (
            "telemetry_probe",
            json!({"address": format!("{address}@example.invalid")}),
        ),
        (
            "telemetry_probe",
            json!({"address": format!("{address}/x")}),
        ),
        (
            "telemetry_connect",
            json!({"target": "game", "address": format!("{address}@example.invalid")}),
        ),
        (
            "telemetry_connect",
            json!({"target": "game", "address": format!("{address}?x")}),
        ),
    ] {
        let refused = client.err(tool, arguments).await;
        assert!(
            text(&refused, "error").contains("is not an address of the form host:port"),
            "{refused}"
        );
        assert!(text(&refused, "error").contains("Nothing was sent"));
    }
    assert!(untouched(&game));
    assert_eq!(
        harness
            .store
            .reads
            .load(std::sync::atomic::Ordering::SeqCst),
        0
    );

    // The connection itself: the passphrase comes from the key store, at the dial.
    let connected = client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    assert_eq!(connected["status"], "connected");
    assert_eq!(connected["connected_to"], "game");
    assert_eq!(connected["address"], address);
    assert_eq!(connected["passphrase"], "sent: from the system's key store");
    assert_eq!(
        harness
            .store
            .reads
            .load(std::sync::atomic::Ordering::SeqCst),
        1
    );
    assert_eq!(game.counters().rejected_calls, 0, "the game accepted it");

    // Telemetry of a game is the player's own data, and the tools say so.
    let frame = client.ok("telemetry_frame", json!({"wait_ms": 2000})).await;
    assert!(text(&frame, "privacy").contains("stays on this computer"));
    let fields = client
        .ok("telemetry_fields", json!({"ids": ["heart_rate"]}))
        .await;
    assert!(text(&fields, "privacy").contains("do not send it anywhere"));
    for (tool, arguments) in [
        (
            "telemetry_sample",
            json!({"ids": ["heart_rate"], "duration_ms": 100, "interval_ms": 50}),
        ),
        ("telemetry_events", json!({})),
        ("telemetry_contract", json!({})),
    ] {
        let answer = client.ok(tool, arguments).await;
        assert!(
            text(&answer, "privacy").contains("do not send it anywhere"),
            "{tool}: {answer}"
        );
    }
    let folder = tempfile::tempdir().expect("a temporary folder");
    let capture = folder.path().join("game.bin");
    let record = client
        .ok(
            "telemetry_capture_record",
            json!({"path": capture.to_str().unwrap(), "frames": 2}),
        )
        .await;
    assert!(text(&record, "privacy").contains("stays on this PC"));
    for (tool, arguments) in [
        (
            "telemetry_capture_inspect",
            json!({"path": capture.to_str().unwrap()}),
        ),
        (
            "telemetry_capture_frame",
            json!({"path": capture.to_str().unwrap()}),
        ),
    ] {
        let answer = client.ok(tool, arguments).await;
        assert!(
            text(&answer, "privacy").contains("must stay on this PC"),
            "{tool}: {answer}"
        );
    }
    assert!(
        capture.exists(),
        "written where it was asked, and only there"
    );
    assert_eq!(
        std::fs::read_dir(folder.path())
            .expect("the folder")
            .count(),
        1
    );

    // An action is refused: --live alone does not allow it. The window is not even shown.
    let refused = client
        .err(
            "telemetry_trigger_action",
            json!({"action_name": "stand_in_press"}),
        )
        .await;
    assert!(text(&refused, "error").contains("without --live-actions"));
    assert!(text(&refused, "error").contains("Nothing was sent"));
    assert!(text(&refused, "next").contains("you cannot switch it on"));
    assert!(harness.confirm.asked().is_empty());
    assert!(game.counters().trigger_calls.is_empty());

    // Nothing that reached the client holds the passphrase.
    for line in &harness.client.received {
        assert!(
            !line.contains(PASSPHRASE),
            "an answer holds the passphrase: {line}"
        );
    }
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_action_reaches_a_game_only_after_the_person_confirmed_that_one_action() {
    let game = game_stand_in(Some(PASSPHRASE)).await;
    let address = game.addr().to_string();
    let mut harness = Harness::start_with(Options {
        live: true,
        live_actions: true,
        game_address: Some(address.clone()),
        stored_passphrase: Some(PASSPHRASE.to_owned()),
        ..Options::default()
    })
    .await;
    let confirm = harness.confirm.clone();
    let client = &mut harness.client;
    // The overview says that actions are on, and that each still needs the person.
    let overview = client.ok("sdk_overview", json!({})).await;
    let actions = text(&overview["switched_on"], "actions_against_a_real_game");
    assert!(actions.starts_with("on: "), "{actions}");
    assert!(actions.contains("confirmation in a window"), "{actions}");
    let connected = client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    assert_eq!(connected["status"], "connected");
    let press = json!({"action_name": "stand_in_press"});
    let sent = || game.counters().trigger_calls.len();

    // Cancel, no answer in time, a window that cannot be shown, and a stand-in that was
    // given no answer at all: each leaves the game's counter at zero. Why a window cannot
    // be shown comes whole, with what to do at its end, even when it is long.
    let long_reason = format!(
        "The server has no desktop session. {}Add the variables to the server's entry.",
        "This sentence stands in for a longer explanation. ".repeat(8)
    );
    for (answer, words) in [
        (Some(Confirmation::Cancelled), "pressed Cancel"),
        (Some(Confirmation::TimedOut), "Nobody answered"),
        (
            Some(Confirmation::Unavailable("no display".to_owned())),
            "could not be shown",
        ),
        (
            Some(Confirmation::Unavailable(long_reason.clone())),
            "Add the variables to the server's entry.",
        ),
        (None, "pressed Cancel"),
    ] {
        if let Some(answer) = answer {
            confirm.answer(answer);
        }
        let refused = client.err("telemetry_trigger_action", press.clone()).await;
        assert!(text(&refused, "error").contains(words), "{refused}");
        assert!(text(&refused, "error").contains("Nothing was sent"));
        assert_eq!(sent(), 0, "{words}: nothing reached the game");
    }
    // Each try showed its own window, and the window named the action and the game.
    let asked = confirm.asked();
    assert_eq!(asked.len(), 5);
    assert_eq!(
        asked[0],
        ConfirmRequest {
            action_name: "stand_in_press".to_owned(),
            hold_ms: None,
            address: address.clone(),
        }
    );

    // Confirm: exactly one action reaches the game.
    confirm.answer(Confirmation::Confirmed);
    let done = client.ok("telemetry_trigger_action", press.clone()).await;
    assert_eq!(done["status"], "OK");
    assert_eq!(done["sent_to"], "game");
    assert!(text(&done, "confirmed").contains("The next action needs a new confirmation"));
    assert_eq!(sent(), 1);
    assert_eq!(game.counters().trigger_calls, ["stand_in_press"]);
    assert_eq!(game.counters().trigger_holds, [None]);

    // One confirmation, one action: the same call again asks again, and without a new
    // confirmation nothing is sent.
    let again = client.err("telemetry_trigger_action", press.clone()).await;
    assert!(text(&again, "error").contains("pressed Cancel"));
    assert_eq!(sent(), 1);
    assert_eq!(confirm.asked().len(), 7);

    // A hold is shown in the window and sent as asked.
    confirm.answer(Confirmation::Confirmed);
    client
        .ok(
            "telemetry_trigger_action",
            json!({"action_name": "stand_in_hold", "hold_ms": 400, "via": "generated_client"}),
        )
        .await;
    assert_eq!(confirm.asked().last().expect("asked").hold_ms, Some(400));
    assert_eq!(sent(), 2);
    assert_eq!(game.counters().trigger_holds, [None, Some(400)]);

    // What the game does not list, a hold it does not allow and a hold that is too long
    // are refused without a window, even with a confirmation waiting.
    confirm.answer(Confirmation::Confirmed);
    let windows = confirm.asked().len();
    for (arguments, words) in [
        (
            json!({"action_name": "not_listed_by_the_game"}),
            "does not list",
        ),
        (
            json!({"action_name": "stand_in_press", "hold_ms": 300}),
            "not holdable",
        ),
        (
            json!({"action_name": "stand_in_hold", "hold_ms": 10_001}),
            "clamps a hold",
        ),
        (json!({"action_name": "two words"}), "without spaces"),
    ] {
        let refused = client.err("telemetry_trigger_action", arguments).await;
        assert!(text(&refused, "error").contains(words), "{refused}");
    }
    assert_eq!(confirm.asked().len(), windows, "no window was shown");
    assert_eq!(sent(), 2);

    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_window_at_a_time_and_only_for_the_connection_it_named() {
    let game = game_stand_in(None).await;
    let mut harness = Harness::start_with(Options {
        live: true,
        live_actions: true,
        game_address: Some(game.addr().to_string()),
        ..Options::default()
    })
    .await;
    let confirm = harness.confirm.clone();
    let client = &mut harness.client;
    client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    let press = json!({"action_name": "stand_in_press"});

    // While a window is open, a second action is refused: it cannot ride on the first
    // confirmation.
    *confirm.open_for.lock().expect("lock") = Duration::from_millis(600);
    confirm.answer(Confirmation::Confirmed);
    confirm.answer(Confirmation::Confirmed);
    let first = client
        .start_call("telemetry_trigger_action", press.clone())
        .await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    let second = client.call("telemetry_trigger_action", press.clone()).await;
    assert!(second.is_error);
    assert!(second.text.contains("Another action is waiting"));
    let first = client.finish_call(first).await;
    assert!(!first.is_error, "{}", first.text);
    assert_eq!(game.counters().trigger_calls.len(), 1);
    assert_eq!(confirm.asked().len(), 1, "one window for one action");

    // The connection is closed while the window is open: the confirmation was for that
    // connection, so nothing is sent.
    let pending = client
        .start_call("telemetry_trigger_action", press.clone())
        .await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    client.ok("telemetry_disconnect", json!({})).await;
    let answer = client.finish_call(pending).await;
    assert!(answer.is_error);
    assert!(answer
        .text
        .contains("The connection changed while the confirmation window was open"));
    assert_eq!(game.counters().trigger_calls.len(), 1);

    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_passphrase_is_read_when_dialling_from_the_environment_first() {
    let game = game_stand_in(Some(PASSPHRASE)).await;
    let address = game.addr().to_string();

    // The environment variable comes before the key store, which is then not read at all.
    let mut harness = Harness::start_with(Options {
        live: true,
        game_address: Some(address.clone()),
        env_passphrase: Some(format!("  {PASSPHRASE}\n")),
        stored_passphrase: Some("another-made-up-one".to_owned()),
        ..Options::default()
    })
    .await;
    let connected = harness
        .client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    assert_eq!(connected["status"], "connected");
    assert!(text(&connected, "passphrase").contains("environment variable"));
    assert_eq!(
        harness
            .store
            .reads
            .load(std::sync::atomic::Ordering::SeqCst),
        0
    );

    // The player makes a new passphrase in the game: the status says so and sends the
    // person to `setup`. It never asks for the passphrase.
    game.reconfigure(|behaviour| behaviour.passphrase = Some("a-new-made-up-one".to_owned()));
    let mut changed = Value::Null;
    for _ in 0..100 {
        changed = harness.client.ok("telemetry_status", json!({})).await;
        if changed["status"] == "unauthenticated" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    assert_eq!(changed["status"], "unauthenticated");
    assert!(text(&changed, "meaning").contains("after it had accepted it"));
    assert!(text(&changed, "next").contains("sc-blackbox-mcp setup"));
    assert!(text(&changed, "next").contains("Do not ask them to tell you the passphrase"));
    harness.shut_down().await;

    // Key store only. A wrong one is refused; after the person stored the right one,
    // reconnect_now reads it again and gets in.
    game.reconfigure(|behaviour| behaviour.passphrase = Some(PASSPHRASE.to_owned()));
    let mut harness = Harness::start_with(Options {
        live: true,
        game_address: Some(address.clone()),
        stored_passphrase: Some("an-old-made-up-one".to_owned()),
        ..Options::default()
    })
    .await;
    let wrong = harness
        .client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    assert_eq!(wrong["status"], "unauthenticated");
    assert!(text(&wrong, "meaning").contains("it is wrong"));
    harness.store.replace(PASSPHRASE);
    let right = harness
        .client
        .ok("telemetry_reconnect_now", json!({}))
        .await;
    assert_eq!(right["status"], "connected");
    assert_eq!(
        harness
            .store
            .reads
            .load(std::sync::atomic::Ordering::SeqCst),
        2
    );
    harness.shut_down().await;

    // Nothing stored: the dial goes out without a passphrase, and the status says why
    // the game refused it.
    let mut harness = Harness::start_with(Options {
        live: true,
        game_address: Some(address.clone()),
        ..Options::default()
    })
    .await;
    let none = harness
        .client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    assert_eq!(none["status"], "unauthenticated");
    assert!(text(&none, "passphrase").contains("no passphrase is stored"));
    assert!(text(&none, "meaning").contains("none was sent"));
    assert!(text(&none, "next").contains("sc-blackbox-mcp setup"));
    harness.shut_down().await;

    // A stored text that cannot be a passphrase, and a key store that cannot be read:
    // nothing is sent, and the answer does not hold the text.
    let rejected_before = game.counters().rejected_calls;
    let mut harness = Harness::start_with(Options {
        live: true,
        game_address: Some(address.clone()),
        stored_passphrase: Some("caf\u{e9}-au-lait-made-up".to_owned()),
        ..Options::default()
    })
    .await;
    let unusable = harness
        .client
        .call("telemetry_connect", json!({"target": "game"}))
        .await;
    assert!(unusable.is_error);
    assert!(unusable.text.contains("cannot be used"));
    assert!(!unusable.text.contains("au-lait"));
    *harness.store.broken.lock().expect("lock") = Some("the keychain is locked".to_owned());
    let locked = harness
        .client
        .err("telemetry_connect", json!({"target": "game"}))
        .await;
    assert!(text(&locked, "error").contains("the keychain is locked"));
    assert!(text(&locked, "next").contains("sc-blackbox-mcp doctor"));
    assert_eq!(game.counters().rejected_calls, rejected_before);
    harness.shut_down().await;

    // The environment variable comes first, also when its text cannot be a passphrase:
    // then nothing is sent, not even the stored one, and the answer names the variable.
    // A blank one counts as not set.
    for (in_environment, usable) in [("caf\u{e9}-au-lait-made-up", false), ("  \n", true)] {
        let mut harness = Harness::start_with(Options {
            live: true,
            game_address: Some(address.clone()),
            env_passphrase: Some(in_environment.to_owned()),
            stored_passphrase: Some(PASSPHRASE.to_owned()),
            ..Options::default()
        })
        .await;
        let answer = harness
            .client
            .call("telemetry_connect", json!({"target": "game"}))
            .await;
        if usable {
            assert!(!answer.is_error, "{}", answer.text);
            let connected = answer.json();
            assert_eq!(connected["status"], "connected", "{connected}");
            assert!(
                text(&connected, "passphrase").contains("key store"),
                "{connected}"
            );
        } else {
            assert!(answer.is_error, "{}", answer.text);
            let refused = answer.json();
            assert!(
                text(&refused, "error").contains("environment variable"),
                "{refused}"
            );
            assert!(
                text(&refused, "error").contains("cannot be used"),
                "{refused}"
            );
            assert!(!answer.text.contains("au-lait"));
            assert_eq!(game.counters().rejected_calls, rejected_before);
        }
        harness.shut_down().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_service_that_echoes_the_passphrase_does_not_get_it_into_an_answer() {
    // Something that is not the game answers at the game's address and repeats the
    // authorization header in its error message.
    let echo = format!("unexpected header: authorization: Bearer {PASSPHRASE}");
    let game = MockServer::builder()
        .passphrase(PASSPHRASE)
        .fail_list_actions(Code::Internal, echo)
        .start()
        .await;
    let mut harness = Harness::start_with(Options {
        live: true,
        game_address: Some(game.addr().to_string()),
        stored_passphrase: Some(PASSPHRASE.to_owned()),
        ..Options::default()
    })
    .await;
    let client = &mut harness.client;
    client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    let mut status = Value::Null;
    for _ in 0..100 {
        status = client.ok("telemetry_status", json!({})).await;
        if status["error_kind"] == "rpc:INTERNAL" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    // The message arrived, with the passphrase cut out of it.
    let last_error = text(&status, "last_error");
    assert!(last_error.contains("unexpected header"), "{status}");
    assert!(last_error.contains("[passphrase removed]"), "{status}");
    let refreshed = client
        .call("telemetry_actions", json!({"refresh": true}))
        .await;
    assert!(!refreshed.text.contains(PASSPHRASE));
    for line in &harness.client.received {
        assert!(
            !line.contains(PASSPHRASE),
            "an answer holds the passphrase: {line}"
        );
    }
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_probes_of_a_game_are_at_least_the_sdks_gap_apart() {
    // A stand-in that demands no passphrase, so that it notes the time of each call.
    let game = game_stand_in(None).await;
    let mut harness = Harness::start_with(Options {
        live: true,
        game_address: Some(game.addr().to_string()),
        ..Options::default()
    })
    .await;
    let client = &mut harness.client;

    // Three probes sent at once, as an agent's parallel tool calls are.
    let first = client.start_call("telemetry_probe", json!({})).await;
    let second = client.start_call("telemetry_probe", json!({})).await;
    let third = client.start_call("telemetry_probe", json!({})).await;
    let mut waited = Vec::new();
    for id in [first, second, third] {
        let answer = client.finish_call(id).await;
        assert!(!answer.is_error, "{}", answer.text);
        let answer = answer.json();
        assert_eq!(answer["telemetry_service"], true);
        assert_eq!(answer["passphrase_sent"], false);
        assert!(text(&answer, "note").contains("at least 1 second between two probes of a game"));
        assert!(text(&answer, "note").contains("do not probe in a loop"));
        waited.push(answer["waited_ms"].as_u64());
    }
    // One went at once; the other two waited.
    assert_eq!(
        waited.iter().filter(|wait| wait.is_none()).count(),
        1,
        "{waited:?}"
    );
    let calls = game.counters().list_actions_calls;
    assert_eq!(calls.len(), 3);
    for pair in calls.windows(2) {
        let apart = pair[1].duration_since(pair[0]);
        assert!(
            apart >= sc_telemetry_client::stream::AUTH_RETRY_GAP,
            "two probes were {apart:?} apart"
        );
    }

    // The fake game is not a game: its probes do not wait.
    client.ok("telemetry_mock_start", json!({})).await;
    let started = std::time::Instant::now();
    for _ in 0..3 {
        let probe = client.ok("telemetry_probe", json!({})).await;
        assert!(probe.get("waited_ms").is_none() && probe.get("note").is_none());
    }
    assert!(started.elapsed() < Duration::from_millis(900));
    harness.shut_down().await;
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_probe_says_when_nothing_listens_and_never_leaves_this_computer_by_itself() {
    let mut harness = Harness::start_with(Options {
        live: true,
        ..Options::default()
    })
    .await;
    let client = &mut harness.client;

    // Another computer is refused before anything is sent: only the person can name one.
    let elsewhere = client
        .err("telemetry_probe", json!({"address": "192.0.2.10:2942"}))
        .await;
    assert_eq!(
        text(&elsewhere, "error"),
        "The address 192.0.2.10:2942 is not on this computer. The game hosts its telemetry service on the player's own computer."
    );
    assert!(text(&elsewhere, "next").contains("--game-address <host:port>"));

    // A port of this computer where nothing listens: the answer says so, and what to do.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port");
    let dead = listener.local_addr().expect("an address").to_string();
    drop(listener);
    let probe = client.ok("telemetry_probe", json!({"address": dead})).await;
    assert_eq!(probe["listening"], false, "{probe}");
    assert_eq!(probe["telemetry_service"], false);
    assert!(
        text(&probe, "result").starts_with("The probe failed: nothing answered at "),
        "{probe}"
    );
    assert!(text(&probe, "result").contains(&dead), "{probe}");
    assert!(
        text(&probe, "next")
            .starts_with("The game is not running, or its telemetry service is off."),
        "{probe}"
    );
    harness.shut_down().await;
}

/// A plain web server on a free port of this computer: it answers every connection with
/// an HTTP/1.1 error and keeps it open until the other side closes it.
async fn web_server() -> std::net::SocketAddr {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a free port");
    let address = listener.local_addr().expect("an address");
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut bytes = [0; 1024];
                let _ = stream.read(&mut bytes).await;
                let _ = stream
                    .write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n")
                    .await;
                while matches!(stream.read(&mut bytes).await, Ok(read) if read > 0) {}
            });
        }
    });
    address
}

/// A web server that speaks HTTP/2, on a free port of this computer: it answers the first
/// call of every connection with this HTTP status and no gRPC status.
async fn http2_web_server(http_status: &'static str) -> std::net::SocketAddr {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    const PREFACE: usize = 24;
    const HEADERS: u8 = 1;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a free port");
    let address = listener.local_addr().expect("an address");
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                // Its own settings, which are empty, and that it has read the client's.
                let settings = [0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 4, 1, 0, 0, 0, 0];
                let mut preface = [0; PREFACE];
                if stream.read_exact(&mut preface).await.is_err()
                    || stream.write_all(&settings).await.is_err()
                {
                    return;
                }
                // A frame is a head of nine bytes, which begins with the length, and a body.
                let mut head = [0; 9];
                while stream.read_exact(&mut head).await.is_ok() {
                    let length = u32::from_be_bytes([0, head[0], head[1], head[2]]);
                    let mut body = vec![0; length as usize];
                    if stream.read_exact(&mut body).await.is_err() {
                        return;
                    }
                    if head[3] == HEADERS {
                        // The end of the stream and of its headers. The one header is
                        // `:status`, number 8 of HPACK's own table, with a value of 3 bytes.
                        let mut answer = vec![0, 0, 5, HEADERS, 0x05];
                        answer.extend_from_slice(&head[5..]);
                        answer.extend_from_slice(&[8, 3]);
                        answer.extend_from_slice(http_status.as_bytes());
                        if stream.write_all(&answer).await.is_err() {
                            return;
                        }
                    }
                }
            });
        }
    });
    address
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_web_server_that_speaks_http2_is_not_taken_for_the_telemetry_service() {
    // The client makes a gRPC code from the HTTP status. These two are codes that a game
    // answers with as well.
    for (http_status, code) in [("503", "UNAVAILABLE"), ("401", "UNAUTHENTICATED")] {
        let address = http2_web_server(http_status).await.to_string();
        let mut harness = Harness::start_with(Options {
            live: true,
            game_address: Some(address),
            ..Options::default()
        })
        .await;
        let probe = harness.client.ok("telemetry_probe", json!({})).await;
        assert_eq!(probe["grpc_status"], code, "{probe}");
        assert_eq!(probe["telemetry_service"], false, "{probe}");
        assert_eq!(probe["needs_passphrase"], false, "{probe}");
        assert!(
            text(&probe, "result").contains("not the telemetry service: a web server"),
            "{probe}"
        );
        assert!(
            text(&probe, "next").starts_with("Check the address."),
            "{probe}"
        );
        harness.shut_down().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_web_server_at_the_games_address_is_not_taken_for_a_game_with_other_schemas() {
    let address = web_server().await.to_string();
    let mut harness = Harness::start_with(Options {
        live: true,
        game_address: Some(address.clone()),
        ..Options::default()
    })
    .await;
    let client = &mut harness.client;

    let probe = client.ok("telemetry_probe", json!({})).await;
    assert_eq!(probe["listening"], true, "{probe}");
    assert_eq!(probe["telemetry_service"], false);
    // Which of the two comes is a matter of time: whether the call or the connection
    // notices first that the other side does not speak HTTP/2. Both answers say the same.
    assert!(
        ["INTERNAL", "CANCELLED"].contains(&text(&probe, "grpc_status")),
        "{probe}"
    );
    assert!(
        text(&probe, "result").contains("not the telemetry service: a web server"),
        "{probe}"
    );
    assert!(
        text(&probe, "next").starts_with("Check the address."),
        "{probe}"
    );
    assert!(!text(&probe, "next").contains("schemas"), "{probe}");

    // The connection says the same. No passphrase is stored, so none is sent.
    client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    let status = status_after_a_call_failed(client, &["rpc:INTERNAL", "rpc:CANCELLED"]).await;
    assert!(
        text(&status, "meaning").contains("not the telemetry service: a web server"),
        "{status}"
    );
    assert!(
        text(&status, "next").starts_with("Check the address."),
        "{status}"
    );
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_passphrase_the_game_refused_is_not_sent_to_it_again() {
    // CIG's rust-crates.md: "When the game rejects the passphrase, a retry with the same
    // passphrase can only fail again."
    let game = game_stand_in(Some(PASSPHRASE)).await;
    let address = game.addr().to_string();
    let mut harness = Harness::start_with(Options {
        live: true,
        game_address: Some(address.clone()),
        stored_passphrase: Some("an-old-made-up-one".to_owned()),
        ..Options::default()
    })
    .await;
    let client = &mut harness.client;
    let refused = client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    assert_eq!(refused["status"], "unauthenticated");
    assert_eq!(game.counters().rejected_calls, 1);

    // reconnect_now reads the key store again. It holds the same passphrase, so nothing
    // is sent, the answer says what the person has to do, and the connection stays.
    let held = client.err("telemetry_reconnect_now", json!({})).await;
    let error = text(&held, "error");
    assert!(error.starts_with(&format!("The game at {address} refused the passphrase")));
    assert!(error.contains("the one from the system's key store is still the same"));
    assert!(error.contains("It was not sent again"), "{held}");
    assert!(text(&held, "next").contains("sc-blackbox-mcp setup"));
    assert!(text(&held, "next").contains("Do not ask them to tell you the passphrase"));
    assert!(
        text(&held, "next").contains("call this tool again in"),
        "{held}"
    );
    let status = client.ok("telemetry_status", json!({})).await;
    assert_eq!(status["status"], "unauthenticated");

    // A new connection does not send it either.
    client.ok("telemetry_disconnect", json!({})).await;
    let held = client
        .err("telemetry_connect", json!({"target": "game"}))
        .await;
    assert!(
        text(&held, "error").contains("It was not sent again"),
        "{held}"
    );
    assert_eq!(
        game.counters().rejected_calls,
        1,
        "the refused passphrase went out a second time"
    );
    assert_eq!(
        client.ok("telemetry_status", json!({})).await["status"],
        "not_connected"
    );

    // The person ran setup: the key store holds another passphrase. That one is sent,
    // after the SDK's gap.
    harness.store.replace(PASSPHRASE);
    let connected = harness
        .client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    assert_eq!(connected["status"], "connected", "{connected}");
    assert!(text(&connected, "after_rejection").contains("waited one second"));
    assert_eq!(game.counters().rejected_calls, 1);
    for line in &harness.client.received {
        assert!(!line.contains(PASSPHRASE) && !line.contains("an-old-made-up-one"));
    }
    harness.shut_down().await;

    // Nothing is stored: the first dial goes out without a passphrase and is refused.
    // A second one would send nothing again, so it is not made.
    let mut harness = Harness::start_with(Options {
        live: true,
        game_address: Some(address.clone()),
        ..Options::default()
    })
    .await;
    let client = &mut harness.client;
    let none = client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    assert_eq!(none["status"], "unauthenticated");
    let before = game.counters().rejected_calls;
    let held = client.err("telemetry_reconnect_now", json!({})).await;
    assert!(
        text(&held, "error").contains("there is still none to send. Nothing was sent."),
        "{held}"
    );
    assert!(text(&held, "next").contains("sc-blackbox-mcp setup"));
    assert_eq!(game.counters().rejected_calls, before);
    harness.shut_down().await;
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refusal_by_the_fake_game_does_not_let_the_refused_passphrase_out_again() {
    let game = game_stand_in(Some(PASSPHRASE)).await;
    let mut harness = Harness::start_with(Options {
        live: true,
        game_address: Some(game.addr().to_string()),
        stored_passphrase: Some("an-old-made-up-one".to_owned()),
        ..Options::default()
    })
    .await;
    let client = &mut harness.client;
    let refused = client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    assert_eq!(refused["status"], "unauthenticated");
    client.ok("telemetry_disconnect", json!({})).await;

    // The same case is tried on the fake game, which refuses a passphrase too.
    client
        .ok("telemetry_mock_start", json!({"passphrase": "made-up-one"}))
        .await;
    let refused = client
        .ok("telemetry_connect", json!({"passphrase": "wrong-one"}))
        .await;
    assert_eq!(refused["status"], "unauthenticated");
    client.ok("telemetry_disconnect", json!({})).await;

    // The game's own refusal is still remembered.
    let held = client
        .err("telemetry_connect", json!({"target": "game"}))
        .await;
    assert!(
        text(&held, "error").contains("It was not sent again"),
        "{held}"
    );
    assert_eq!(
        game.counters().rejected_calls,
        1,
        "the refused passphrase went out a second time"
    );
    harness.shut_down().await;
    game.shutdown().await;
}

/// Asks for the status until the connection reports the call that the stand-in failed
/// with INTERNAL.
async fn status_after_the_failed_call<R, W>(client: &mut common::Client<R, W>) -> Value
where
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin,
{
    status_after_a_call_failed(client, &["rpc:INTERNAL"]).await
}

/// Asks for the status until the connection reports a failure of one of these kinds.
async fn status_after_a_call_failed<R, W>(
    client: &mut common::Client<R, W>,
    kinds: &[&str],
) -> Value
where
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin,
{
    let failed = |status: &Value| {
        status["error_kind"]
            .as_str()
            .is_some_and(|kind| kinds.contains(&kind))
    };
    let mut status = Value::Null;
    for _ in 0..100 {
        status = client.ok("telemetry_status", json!({})).await;
        if failed(&status) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    assert!(failed(&status), "not one of {kinds:?}: {status}");
    status
}

/// No line the client received holds the passphrase, or the beginning of it that a cut
/// would leave.
fn nothing_of_it_arrived(received: &[String], passphrase: &str) {
    for line in received {
        for length in [4, 8, 16, passphrase.len()] {
            assert!(
                !line.contains(&passphrase[..length]),
                "an answer holds the first {length} characters of the passphrase: {line}"
            );
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_long_text_that_holds_the_passphrase_is_scrubbed_before_it_is_cut() {
    // Something that is not the game repeats the authorization header at the end of a
    // long message. Answers cut such a message to a length; the cut falls inside the
    // passphrase. So the text is scrubbed first.
    const MARK: &str = "the header was:";
    let message = |lead: usize| {
        format!(
            "{MARK} {} authorization: Bearer {PASSPHRASE}",
            "x".repeat(lead)
        )
    };
    let before_the_passphrase = |lead: usize| message(lead).len() - PASSPHRASE.len();

    // The cut of a failed call, at 200 characters: the passphrase begins 10 before it.
    // The first list of actions succeeds, so that the connection opens.
    let lead = 190 - before_the_passphrase(0);
    assert_eq!(before_the_passphrase(lead), 190);
    let game = MockServer::builder()
        .frames(sample_frames(3))
        .interval(Duration::from_millis(10))
        .list_actions(ListActions::OkThenFail {
            calls_ok: 1,
            actions: vec![action("stand_in_press", false)],
            code: Code::Internal,
            message: message(lead),
        })
        .start()
        .await;
    let mut harness = Harness::start_with(Options {
        live: true,
        game_address: Some(game.addr().to_string()),
        env_passphrase: Some(PASSPHRASE.to_owned()),
        ..Options::default()
    })
    .await;
    let client = &mut harness.client;
    let connected = client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    assert_eq!(connected["status"], "connected", "{connected}");
    let refreshed = client
        .err("telemetry_actions", json!({"refresh": true}))
        .await;
    assert!(text(&refreshed, "error").contains(MARK), "{refreshed}");
    assert!(
        text(&refreshed, "error").contains("Bearer [pass"),
        "{refreshed}"
    );
    // A probe sends no passphrase, and what it is told is cut the same way.
    let probe = client.ok("telemetry_probe", json!({})).await;
    assert!(text(&probe, "message").contains(MARK), "{probe}");
    assert!(text(&probe, "message").ends_with('…'), "{probe}");
    nothing_of_it_arrived(&harness.client.received, PASSPHRASE);
    harness.shut_down().await;
    game.shutdown().await;

    // The cut of the status's last error, at 300 characters. The SDK puts its own words
    // before the message, so a first run measures where the message begins.
    let mut lead = 0;
    for run in ["measure", "cut"] {
        let game = MockServer::builder()
            .fail_list_actions(Code::Internal, message(lead))
            .start()
            .await;
        let mut harness = Harness::start_with(Options {
            live: true,
            game_address: Some(game.addr().to_string()),
            env_passphrase: Some(PASSPHRASE.to_owned()),
            ..Options::default()
        })
        .await;
        let client = &mut harness.client;
        client
            .ok("telemetry_connect", json!({"target": "game"}))
            .await;
        let status = status_after_the_failed_call(client).await;
        let last_error = text(&status, "last_error");
        let begins = last_error
            .find(MARK)
            .expect("the message is in the last error");
        if run == "measure" {
            assert!(last_error.contains("[passphrase removed]"), "{status}");
            lead = 290 - begins - before_the_passphrase(0);
        } else {
            assert_eq!(begins + before_the_passphrase(lead), 290);
            assert!(last_error.ends_with("Bearer [passphras…"), "{status}");
        }
        // The event log keeps the same text.
        client.ok("telemetry_events", json!({})).await;
        nothing_of_it_arrived(&harness.client.received, PASSPHRASE);
        harness.shut_down().await;
        game.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_passphrase_with_a_quote_and_a_backslash_is_removed_where_it_was_escaped() {
    // Printable ASCII, so the SDK's client accepts it. An error text shows such a
    // passphrase with its quote and backslash escaped, and the answer, being JSON,
    // escapes them once more.
    let passphrase = r#"zq"jxv\kqw-0427-yzzm"#;
    let echo = format!("unexpected header: authorization: Bearer {passphrase}");
    let game = MockServer::builder()
        .passphrase(passphrase)
        .fail_list_actions(Code::Internal, echo)
        .start()
        .await;
    let mut harness = Harness::start_with(Options {
        live: true,
        game_address: Some(game.addr().to_string()),
        stored_passphrase: Some(passphrase.to_owned()),
        ..Options::default()
    })
    .await;
    let client = &mut harness.client;
    client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    let status = status_after_the_failed_call(client).await;
    let last_error = text(&status, "last_error");
    assert!(last_error.contains("unexpected header"), "{status}");
    assert!(
        last_error.contains("Bearer [passphrase removed]"),
        "{status}"
    );
    client.ok("telemetry_events", json!({})).await;
    assert_eq!(
        game.counters().rejected_calls,
        0,
        "the passphrase was sent as it is"
    );
    for line in &harness.client.received {
        for part in ["jxv", "kqw-0427", "yzzm"] {
            assert!(
                !line.contains(part),
                "an answer holds a part of the passphrase: {line}"
            );
        }
    }
    harness.shut_down().await;
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_program_with_live_never_writes_the_passphrase_to_an_answer_or_a_log_line() {
    let game = game_stand_in(Some(PASSPHRASE)).await;
    let address = game.addr().to_string();
    let folder = tempfile::tempdir().expect("a temporary folder");
    let capture = folder.path().join("game.bin");
    let capture = capture.to_str().expect("a UTF-8 path");

    // The built program, with the passphrase in the environment variable and the log at
    // its most detailed.
    let mut child = ChildServer::start(
        &["serve", "--live", "--game-address", &address],
        &[
            ("SC_BLACKBOX_TELEMETRY_PASSPHRASE", PASSPHRASE),
            ("SC_BLACKBOX_LOG", "debug"),
        ],
    )
    .await;
    let client = &mut child.client;
    client.initialize().await;

    let overview = client.ok("sdk_overview", json!({})).await;
    assert!(text(&overview["switched_on"], "real_game").starts_with("on"));
    let probe = client
        .ok("telemetry_probe", json!({"address": address}))
        .await;
    assert_eq!(probe["needs_passphrase"], true);

    let connected = client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    assert_eq!(connected["status"], "connected", "{connected}");
    assert!(text(&connected, "passphrase").contains("environment variable"));

    // Every tool that touches the game or the passphrase rule, successes and failures.
    for (tool, arguments) in [
        ("telemetry_status", json!({})),
        ("telemetry_frame", json!({"wait_ms": 1000})),
        ("telemetry_fields", json!({})),
        (
            "telemetry_sample",
            json!({"ids": ["heart_rate"], "duration_ms": 200}),
        ),
        ("telemetry_events", json!({})),
        ("telemetry_contract", json!({})),
        ("telemetry_actions", json!({"refresh": true})),
        (
            "telemetry_trigger_action",
            json!({"action_name": "stand_in_press"}),
        ),
        (
            "telemetry_capture_record",
            json!({"path": capture, "frames": 2}),
        ),
        ("telemetry_capture_inspect", json!({"path": capture})),
        ("telemetry_capture_frame", json!({"path": capture})),
        ("telemetry_client_constants", json!({})),
        (
            "telemetry_passphrase_check",
            json!({"text": "some other made-up text"}),
        ),
        ("telemetry_connect", json!({"target": "game"})),
        (
            "telemetry_connect",
            json!({"target": "game", "passphrase": PASSPHRASE}),
        ),
        ("telemetry_mock_status", json!({})),
        ("sdk_docs", json!({"topic": "telemetry-service#passphrase"})),
    ] {
        client.call(tool, arguments).await;
    }

    // What answers at the game's address fails the first call of a new session, and
    // echoes the header in its error.
    let echo = format!("unexpected header: authorization: Bearer {PASSPHRASE}");
    game.reconfigure(move |behaviour| {
        behaviour.list_actions = ListActions::Fail {
            code: Code::Internal,
            message: echo,
        };
    });
    client.ok("telemetry_disconnect", json!({})).await;
    client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    let status = status_after_the_failed_call(client).await;
    assert!(
        text(&status, "last_error").contains("[passphrase removed]"),
        "{status}"
    );

    // The game answers again, and it stops accepting the passphrase: the player made a
    // new one there.
    game.reconfigure(|behaviour| {
        behaviour.list_actions = ListActions::Ok(vec![action("stand_in_press", false)]);
        behaviour.passphrase = Some("a-new-made-up-one".to_owned());
    });
    client
        .ok("telemetry_reconnect_now", json!({"wait_ms": 3000}))
        .await;
    let mut status = Value::Null;
    for _ in 0..100 {
        status = client.ok("telemetry_status", json!({})).await;
        if status["status"] == "unauthenticated" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    assert_eq!(status["status"], "unauthenticated");

    // The variable still holds the passphrase the game refused. It is not sent again:
    // neither by reconnect_now nor by a new connection.
    let refused_before = game.counters().rejected_calls;
    let held = client.err("telemetry_reconnect_now", json!({})).await;
    assert!(
        text(&held, "error").contains("It was not sent again"),
        "{held}"
    );
    assert!(text(&held, "next").contains("SC_BLACKBOX_TELEMETRY_PASSPHRASE"));
    assert!(text(&held, "next").contains("to start this server again"));
    let still = client.ok("telemetry_status", json!({})).await;
    assert_eq!(
        still["status"], "unauthenticated",
        "the connection stays as it was"
    );
    client.ok("telemetry_disconnect", json!({})).await;
    let held = client
        .err("telemetry_connect", json!({"target": "game"}))
        .await;
    assert!(
        text(&held, "error").contains("It was not sent again"),
        "{held}"
    );
    assert_eq!(
        game.counters().rejected_calls,
        refused_before,
        "the refused passphrase was sent again"
    );

    // The passphrase really went to the game and was accepted there.
    let counters = game.counters();
    assert!(counters.stream_opens >= 2, "{counters:?}");
    assert!(
        counters.trigger_calls.is_empty(),
        "no action without --live-actions"
    );

    let (stdout_lines, stderr) = child.finish().await;
    assert!(stdout_lines.len() > 20);
    for line in &stdout_lines {
        assert!(
            !line.contains(PASSPHRASE),
            "an answer holds the passphrase: {line}"
        );
    }
    // The log was on, the SDK's own lines about the failing session are in it, and the
    // echoed passphrase was cut out of them too.
    assert!(
        stderr.contains("sc-blackbox-mcp serves MCP"),
        "the log is on:\n{stderr}"
    );
    assert!(
        stderr.contains("unexpected header"),
        "the SDK's warning is in the log:\n{stderr}"
    );
    assert!(stderr.contains("[passphrase removed]"), "{stderr}");
    assert!(
        !stderr.contains(PASSPHRASE),
        "a log line holds the passphrase:\n{stderr}"
    );
    // Nothing of the HTTP layer's detailed log, which describes every header.
    assert!(!stderr.contains("authorization: Bearer q"));
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_answer_says_that_a_part_of_the_passphrase_is_right() {
    // An agent may write any text that an answer repeats. An answer that treated a true
    // part of the passphrase in another way than a wrong one would give it away letter by
    // letter, without --live and without a question to the person.
    let mut harness = Harness::start_with(Options {
        env_passphrase: Some(PASSPHRASE.to_owned()),
        ..Options::default()
    })
    .await;
    let client = &mut harness.client;
    for length in 1..PASSPHRASE.len() {
        let right = &PASSPHRASE[..length];
        let wrong = format!("{}~", &PASSPHRASE[..length - 1]);
        for tail in ["", "…", "..."] {
            let mut seen = Vec::new();
            for guess in [right, wrong.as_str()] {
                let named = format!("{guess}{tail}");
                let unknown = client
                    .call("telemetry_status", json!({ named.clone(): 1 }))
                    .await;
                let no_tool = client.call(&named, json!({})).await;
                assert!(unknown.is_error && no_tool.is_error);
                for answer in [unknown, no_tool] {
                    let quoted = format!("`{named}`");
                    assert!(answer.text.contains(&quoted), "{}", answer.text);
                    seen.push(answer.text.replace(&quoted, "`GUESS`"));
                }
            }
            assert_eq!(seen[0], seen[2], "{length} characters and {tail:?}");
            assert_eq!(seen[1], seen[3], "{length} characters and {tail:?}");
        }
    }
    harness.shut_down().await;
}
