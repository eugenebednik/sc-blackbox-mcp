// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! Connecting to a game with the passphrase from the game's own profile.
//!
//! The "game" is CIG's mock server, started by the test and reached as target "game". Its
//! profile is a made-up game folder in a temporary directory, and the server is handed
//! the places to look. The key store is one in memory and the settings file is in a
//! temporary directory. No test reads a real game folder, the real list of running
//! programs, the real settings file or the real key store.

mod common;

use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

use common::{counted, profile_xml, Harness, MadeUpGame, Options};
use sc_blackbox_mcp::{
    game_profile::{Places, PlacesFn},
    telemetry::connection::PROFILE_PATIENCE,
};
use sc_telemetry_client::stream::AUTH_RETRY_GAP;
use sc_telemetry_mock::{sample_frames, MockServer};
use serde_json::{json, Value};

/// Made-up passphrases in the shape the game makes them, each of another length. They are
/// no real ones.
const FIRST: &str = "tundra-compass-3305-ochre";
const SECOND: &str = "meadow-lantern-6184-crimson-east";
const THIRD: &str = "basalt-harbor-5520-teal-northwest";
const TYPED: &str = "juniper-signal-8046-amber-south-by";

async fn game_stand_in(passphrase: &str) -> MockServer {
    MockServer::builder()
        .frames(sample_frames(3))
        .interval(Duration::from_millis(10))
        .actions([("stand_in_press", "stand_in")])
        .passphrase(passphrase)
        .start()
        .await
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("`{key}` is missing in {value}"))
}

/// A server with `--live` whose person chose the game's own profile.
async fn server_reading(game: &MockServer, places: PlacesFn, stored: Option<&str>) -> Harness {
    Harness::start_with(Options {
        live: true,
        game_address: Some(game.addr().to_string()),
        stored_passphrase: stored.map(str::to_owned),
        game_places: Some(places),
        passphrase_from_game: true,
        ..Options::default()
    })
    .await
}

/// Places of a running game, where the profile is written anew just before the look
/// with this number is answered: what the game does when the player makes a new
/// passphrase. Returns the places and the count of looks.
fn rewritten_at_look(
    made_up: &MadeUpGame,
    look: usize,
    passphrase: &'static str,
) -> (PlacesFn, Arc<AtomicUsize>) {
    let places = made_up.running();
    let profile = made_up.profile();
    let looks = Arc::new(AtomicUsize::new(0));
    let count = looks.clone();
    let rewriting: PlacesFn = Arc::new(move |_| {
        if count.fetch_add(1, Ordering::SeqCst) + 1 == look {
            let beside = profile.with_extension("xml.new");
            std::fs::write(&beside, profile_xml(&common::passphrase_row(passphrase)))
                .expect("the new profile is written");
            std::fs::rename(&beside, &profile).expect("the new profile is moved into place");
        }
        places.clone()
    });
    (rewriting, looks)
}

/// No answer of the server holds one of these texts.
fn never_shown(harness: &Harness, secrets: &[&str]) {
    assert!(harness.client.received.len() >= 2, "the answers were kept");
    for line in &harness.client.received {
        for secret in secrets {
            assert!(
                !line.contains(secret),
                "an answer holds a passphrase: {line}"
            );
        }
    }
}

async fn status_of(harness: &mut Harness) -> Value {
    harness.client.ok("telemetry_status", json!({})).await
}

/// Asks for the status until `reached` holds, for at most `seconds`. Returns the last
/// status either way.
async fn wait_until(
    harness: &mut Harness,
    seconds: u64,
    reached: impl Fn(&Value) -> bool,
) -> Value {
    let give_up = Instant::now() + Duration::from_secs(seconds);
    loop {
        let status = status_of(harness).await;
        if reached(&status) || Instant::now() >= give_up {
            return status;
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
}

/// Asks for the status until it is `wanted`, for at most ten seconds.
async fn wait_for_status(harness: &mut Harness, wanted: &str) -> Value {
    let status = wait_until(harness, 10, |status| status["status"] == wanted).await;
    assert_eq!(status["status"], wanted, "{status}");
    status
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_passphrase_comes_from_the_games_profile_when_the_person_chose_it() {
    let game = game_stand_in(FIRST).await;
    let made_up = MadeUpGame::with_passphrase("LIVE", FIRST);
    let before = made_up.snapshot();
    let (places, looks) = counted(made_up.running_places());
    let mut harness = server_reading(&game, places, None).await;
    // The server starts without looking at anything of the game.
    assert_eq!(looks.load(Ordering::SeqCst), 0);

    let connected = harness
        .client
        .call("telemetry_connect", json!({"target": "game"}))
        .await;
    assert!(!connected.is_error, "{}", connected.text);
    // Where it came from is said with the channel. The folder and the file are not.
    assert!(!connected.text.contains("attributes.xml"));
    assert!(!connected
        .text
        .contains(&made_up.root().display().to_string()));
    let connected = connected.json();
    assert_eq!(connected["status"], "connected", "{connected}");
    assert_eq!(
        connected["passphrase"],
        "sent: from the game's own profile (LIVE)"
    );
    assert!(connected.get("profile_read_again").is_none());

    // The profile was read once, for this dial. The key store was not asked.
    assert_eq!(looks.load(Ordering::SeqCst), 1);
    assert_eq!(harness.store.reads.load(Ordering::SeqCst), 0);
    assert_eq!(game.counters().rejected_calls, 0);

    // A second connection reads the file again: nothing is kept between dials.
    harness.client.ok("telemetry_disconnect", json!({})).await;
    let again = harness
        .client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    assert_eq!(again["status"], "connected");
    assert_eq!(looks.load(Ordering::SeqCst), 2);

    for (tool, arguments) in [
        ("telemetry_status", json!({})),
        ("telemetry_frame", json!({"wait_ms": 1000})),
        ("telemetry_actions", json!({"refresh": true})),
        ("telemetry_events", json!({})),
        ("telemetry_client_constants", json!({})),
        ("sdk_overview", json!({})),
        (
            "telemetry_connect",
            json!({"target": "game", "passphrase": FIRST}),
        ),
    ] {
        harness.client.call(tool, arguments).await;
    }
    never_shown(&harness, &[FIRST]);
    // Nothing of the game was written to.
    assert!(made_up.snapshot() == before);
    harness.shut_down().await;
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_order_is_the_variable_then_the_games_profile_then_the_key_store() {
    let game = game_stand_in(FIRST).await;
    let address = game.addr().to_string();
    let wrong_profile = MadeUpGame::with_passphrase("LIVE", SECOND);
    let right_profile = MadeUpGame::with_passphrase("LIVE", FIRST);

    // The environment variable comes first: neither the profile nor the key store is
    // read, although both are there and both hold another passphrase.
    let (places, looks) = counted(wrong_profile.running_places());
    let mut harness = Harness::start_with(Options {
        live: true,
        game_address: Some(address.clone()),
        env_passphrase: Some(FIRST.to_owned()),
        stored_passphrase: Some(TYPED.to_owned()),
        game_places: Some(places),
        passphrase_from_game: true,
        ..Options::default()
    })
    .await;
    let connected = harness
        .client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    assert_eq!(connected["status"], "connected", "{connected}");
    assert!(text(&connected, "passphrase").contains("environment variable"));
    assert_eq!(looks.load(Ordering::SeqCst), 0);
    assert_eq!(harness.store.reads.load(Ordering::SeqCst), 0);
    harness.shut_down().await;

    // Without the variable the profile comes before the key store, which is not read.
    let (places, looks) = counted(right_profile.running_places());
    let mut harness = server_reading(&game, places, Some(TYPED)).await;
    let connected = harness
        .client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    assert_eq!(connected["status"], "connected", "{connected}");
    assert_eq!(
        connected["passphrase"],
        "sent: from the game's own profile (LIVE)"
    );
    assert_eq!(looks.load(Ordering::SeqCst), 1);
    assert_eq!(harness.store.reads.load(Ordering::SeqCst), 0);
    harness.shut_down().await;

    // The profile was not chosen: nothing of the game is read, and the key store is.
    let (places, looks) = counted(wrong_profile.running_places());
    let mut harness = Harness::start_with(Options {
        live: true,
        game_address: Some(address.clone()),
        stored_passphrase: Some(FIRST.to_owned()),
        game_places: Some(places),
        ..Options::default()
    })
    .await;
    let connected = harness
        .client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    assert_eq!(connected["status"], "connected", "{connected}");
    assert_eq!(connected["passphrase"], "sent: from the system's key store");
    assert_eq!(looks.load(Ordering::SeqCst), 0);
    assert_eq!(harness.store.reads.load(Ordering::SeqCst), 1);
    harness.shut_down().await;

    // The profile was chosen but holds no passphrase yet: the typed one in the key store
    // is the fall-back, and the answer says why the profile gave none.
    let empty = MadeUpGame::new("PTU");
    empty.write_profile(&profile_xml("<Attr name=\"Other\" value=\"1\"/>"));
    let mut harness = server_reading(&game, empty.running_places(), Some(FIRST)).await;
    let connected = harness
        .client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    assert_eq!(connected["status"], "connected", "{connected}");
    let note = text(&connected, "passphrase");
    assert!(note.starts_with("sent: from the system's key store."));
    assert!(note.contains("The game's profile (PTU) holds no telemetry passphrase yet."));
    never_shown(&harness, &[FIRST, SECOND, TYPED]);
    harness.shut_down().await;

    assert_eq!(game.counters().rejected_calls, 0);
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chosen_profile_that_gives_nothing_sends_nothing_and_says_what_to_do() {
    let game = game_stand_in(FIRST).await;
    let no_profile = MadeUpGame::new("LIVE");
    let no_passphrase = MadeUpGame::new("LIVE");
    no_passphrase.write_profile(&profile_xml(""));
    let not_valid_text = format!("not-valid-{}", "w".repeat(150));
    let not_valid = MadeUpGame::with_passphrase("LIVE", &not_valid_text);
    let cases: [(Places, &str, &str); 4] = [
        (
            Places {
                searched: true,
                ..Places::nowhere()
            },
            "No game was found on this computer",
            "Start the game, then run `sc-blackbox-mcp setup` again.",
        ),
        (
            no_profile.running(),
            "but it has no profile there yet.",
            "set Game Telemetry to Yes",
        ),
        (
            no_passphrase.running(),
            "The game's profile (LIVE) holds no telemetry passphrase yet.",
            "set Game Telemetry to Yes",
        ),
        (
            not_valid.running(),
            "holds a telemetry passphrase that cannot be sent",
            "click Regenerate",
        ),
    ];
    for (places, what, fix) in cases {
        let mut harness = server_reading(&game, common::fixed_places(places), None).await;

        let refused = harness
            .client
            .err("telemetry_connect", json!({"target": "game"}))
            .await;

        let error = text(&refused, "error");
        assert!(error.contains("is the chosen source of the passphrase, but it gave none"));
        assert!(error.contains(what), "{error}");
        assert!(error.ends_with("Nothing was sent."), "{error}");
        let next = text(&refused, "next");
        assert!(next.contains(fix), "{next}");
        assert!(next.contains("Do not ask them to tell you the passphrase"));
        // There is no connection, and the status says so.
        let status = status_of(&mut harness).await;
        assert_eq!(status["status"], "not_connected", "{status}");
        never_shown(&harness, &[&not_valid_text, FIRST]);
        harness.shut_down().await;
    }
    // Nothing reached the game.
    let counters = game.counters();
    assert_eq!(counters.stream_opens, 0);
    assert_eq!(counters.rejected_calls, 0);
    assert!(counters.list_actions_calls.is_empty());
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refused_passphrase_is_not_sent_again_while_the_profile_holds_the_same_one() {
    // The game demands another passphrase than its profile holds.
    let game = game_stand_in(SECOND).await;
    let made_up = MadeUpGame::with_passphrase("LIVE", FIRST);
    let (places, looks) = counted(made_up.running_places());
    let mut harness = server_reading(&game, places, None).await;

    let refused = harness
        .client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;

    assert_eq!(refused["status"], "unauthenticated", "{refused}");
    assert!(text(&refused, "meaning").contains("it is wrong"));
    assert!(text(&refused, "profile_read_again").contains("holds the same passphrase"));
    let next = text(&refused, "next");
    assert!(next.contains("the profile still holds the same one"));
    assert!(next.contains("the server made no second try"));
    assert!(next.contains("sc-blackbox-mcp setup"));
    assert!(next.contains("Do not ask them to tell you the passphrase"));
    // One call was refused. The profile was read for the dial and once more after it.
    assert_eq!(game.counters().rejected_calls, 1);
    assert_eq!(looks.load(Ordering::SeqCst), 2);

    // Nothing more happens by itself, however long the server runs.
    tokio::time::sleep(AUTH_RETRY_GAP + PROFILE_PATIENCE + Duration::from_millis(500)).await;
    let later = status_of(&mut harness).await;
    assert_eq!(later["status"], "unauthenticated");
    assert_eq!(game.counters().rejected_calls, 1);
    assert_eq!(looks.load(Ordering::SeqCst), 2);

    never_shown(&harness, &[FIRST, SECOND]);
    harness.shut_down().await;
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_profile_that_changed_after_a_refusal_is_read_again_and_tried_once_more() {
    // The player made a new passphrase: the game demands it, and the profile gets it
    // just after the server read the old one.
    let game = game_stand_in(SECOND).await;
    let made_up = MadeUpGame::with_passphrase("LIVE", FIRST);
    let (places, looks) = rewritten_at_look(&made_up, 2, SECOND);
    let mut harness = server_reading(&game, places, Some(TYPED)).await;

    let started = Instant::now();
    let connected = harness
        .client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;

    assert_eq!(connected["status"], "connected", "{connected}");
    assert_eq!(
        connected["passphrase"],
        "sent: from the game's own profile (LIVE), read again after the game refused the one before"
    );
    let read_again = text(&connected, "profile_read_again");
    assert!(read_again.contains("one second try was made"));
    assert!(read_again.contains("never makes a third try"));
    // One refusal, then the second try, which waited the SDK's own gap.
    assert_eq!(game.counters().rejected_calls, 1);
    assert_eq!(looks.load(Ordering::SeqCst), 2);
    assert!(
        started.elapsed() >= AUTH_RETRY_GAP,
        "the second try came after {:?}",
        started.elapsed()
    );
    // The second try is for the profile only: the typed passphrase was not read.
    assert_eq!(harness.store.reads.load(Ordering::SeqCst), 0);

    never_shown(&harness, &[FIRST, SECOND, TYPED]);
    harness.shut_down().await;
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refusal_that_comes_after_the_tool_call_stopped_waiting_is_handled_the_same_way() {
    // The tool call does not wait for the result of the dial at all.
    let no_wait = json!({"target": "game", "wait_ms": 0});

    // The profile holds another passphrase by the time the game has refused the first.
    let game = game_stand_in(SECOND).await;
    let made_up = MadeUpGame::with_passphrase("LIVE", FIRST);
    let (places, looks) = rewritten_at_look(&made_up, 2, SECOND);
    let mut harness = server_reading(&game, places, None).await;
    harness
        .client
        .ok("telemetry_connect", no_wait.clone())
        .await;
    let connected = wait_for_status(&mut harness, "connected").await;
    assert!(text(&connected, "profile_read_again").contains("one second try was made"));
    assert_eq!(game.counters().rejected_calls, 1);
    assert_eq!(looks.load(Ordering::SeqCst), 2);
    never_shown(&harness, &[FIRST, SECOND]);
    harness.shut_down().await;

    // The profile holds the same passphrase: one refusal, one more look, and no more.
    let made_up = MadeUpGame::with_passphrase("LIVE", FIRST);
    let (places, looks) = counted(made_up.running_places());
    let mut harness = server_reading(&game, places, None).await;
    harness.client.ok("telemetry_connect", no_wait).await;
    let refused = wait_until(&mut harness, 10, |status| {
        status.get("profile_read_again").is_some()
    })
    .await;
    assert_eq!(refused["status"], "unauthenticated", "{refused}");
    assert!(text(&refused, "profile_read_again").contains("holds the same passphrase"));
    tokio::time::sleep(AUTH_RETRY_GAP + Duration::from_millis(500)).await;
    assert_eq!(game.counters().rejected_calls, 2);
    assert_eq!(looks.load(Ordering::SeqCst), 2);
    harness.shut_down().await;
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_second_refusal_is_final_and_says_what_to_do() {
    // The game demands a passphrase that the profile never holds while the server tries.
    let game = game_stand_in(THIRD).await;
    let made_up = MadeUpGame::with_passphrase("LIVE", FIRST);
    let (places, looks) = rewritten_at_look(&made_up, 2, SECOND);
    let mut harness = server_reading(&game, places, None).await;

    let refused = harness
        .client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;

    assert_eq!(refused["status"], "unauthenticated", "{refused}");
    let meaning = text(&refused, "meaning");
    assert!(meaning.contains("refused the passphrase from its own profile twice"));
    assert!(meaning.contains("The server made no third try."));
    let next = text(&refused, "next");
    assert!(next.contains("sc-blackbox-mcp setup"));
    assert!(next.contains("Do not ask them to tell you the passphrase"));
    assert_eq!(game.counters().rejected_calls, 2);
    assert_eq!(looks.load(Ordering::SeqCst), 2);

    // The profile changes once more, now to the passphrase the game demands. The server
    // does not try a third time by itself: it does not even look.
    made_up.replace_passphrase(THIRD);
    tokio::time::sleep(AUTH_RETRY_GAP + PROFILE_PATIENCE + Duration::from_millis(500)).await;
    let later = status_of(&mut harness).await;
    assert_eq!(later["status"], "unauthenticated");
    assert_eq!(game.counters().rejected_calls, 2);
    assert_eq!(looks.load(Ordering::SeqCst), 2);

    // A new try is made when it is asked for, and reads the profile again.
    let asked = harness
        .client
        .ok("telemetry_reconnect_now", json!({}))
        .await;
    assert_eq!(asked["status"], "connected", "{asked}");
    assert_eq!(
        asked["passphrase"],
        "sent: from the game's own profile (LIVE)"
    );
    assert_eq!(game.counters().rejected_calls, 2);

    never_shown(&harness, &[FIRST, SECOND, THIRD]);
    harness.shut_down().await;
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_passphrase_made_during_a_session_is_picked_up_from_the_profile() {
    let game = game_stand_in(FIRST).await;
    let made_up = MadeUpGame::with_passphrase("LIVE", FIRST);
    let (places, looks) = counted(made_up.running_places());
    let mut harness = server_reading(&game, places, None).await;
    let connected = harness
        .client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    assert_eq!(connected["status"], "connected", "{connected}");
    assert_eq!(connected["sessions"], 1);

    // The player makes a new passphrase: the game closes the stream with a refusal, and
    // saves the new passphrase in its profile a moment later.
    game.reconfigure(|behaviour| behaviour.passphrase = Some(SECOND.to_owned()));
    let refused = wait_for_status(&mut harness, "unauthenticated").await;
    assert!(text(&refused, "meaning").contains("after it had accepted it"));
    assert!(text(&refused, "next").contains("the server watches that file now"));
    tokio::time::sleep(Duration::from_millis(300)).await;
    made_up.replace_passphrase(SECOND);
    let replaced = Instant::now();

    // The server sees that the file was written again, reads it and tries once, after
    // the SDK's own gap.
    let back = wait_until(&mut harness, 10, |status| {
        status["status"] == "connected" && status["sessions"] == 2
    })
    .await;
    assert_eq!(back["status"], "connected", "{back}");
    assert_eq!(back["sessions"], 2, "{back}");
    assert!(
        replaced.elapsed() >= AUTH_RETRY_GAP,
        "the second try came after {:?}",
        replaced.elapsed()
    );
    assert_eq!(
        back["passphrase"],
        "sent: from the game's own profile (LIVE), read again after the game refused the one before"
    );
    assert!(text(&back, "profile_read_again").contains("one second try was made"));
    // The closed stream is the one refusal the game counted: the second try got in.
    assert_eq!(game.counters().rejected_calls, 1);
    // The profile was read for the dial and once after the file changed.
    assert_eq!(looks.load(Ordering::SeqCst), 2);

    never_shown(&harness, &[FIRST, SECOND]);
    harness.shut_down().await;
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_passphrase_that_never_reaches_the_profile_ends_with_one_plain_next_step() {
    let game = game_stand_in(FIRST).await;
    let made_up = MadeUpGame::with_passphrase("LIVE", FIRST);
    let (places, looks) = counted(made_up.running_places());
    let mut harness = server_reading(&game, places, None).await;
    let connected = harness
        .client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    assert_eq!(connected["status"], "connected", "{connected}");

    // The game demands a new passphrase, and its profile keeps the old one.
    game.reconfigure(|behaviour| behaviour.passphrase = Some(SECOND.to_owned()));
    wait_for_status(&mut harness, "unauthenticated").await;

    // The server watches the file for a few seconds, then says what the person does.
    let stopped = wait_until(&mut harness, PROFILE_PATIENCE.as_secs() + 5, |status| {
        status.get("profile_read_again").is_some()
    })
    .await;
    assert!(stopped.get("profile_read_again").is_some(), "{stopped}");
    assert_eq!(stopped["status"], "unauthenticated");
    assert!(text(&stopped, "meaning").contains("after it had accepted it"));
    assert!(text(&stopped, "profile_read_again").contains("holds the same passphrase"));
    let next = text(&stopped, "next");
    assert!(next.contains("the server made no second try"));
    assert!(next.contains("sc-blackbox-mcp setup"));
    assert!(next.contains("Do not ask them to tell you the passphrase"));

    // The closed stream is the only refusal: the old passphrase was not sent again, and
    // the profile was read once more and no more.
    tokio::time::sleep(AUTH_RETRY_GAP + Duration::from_millis(500)).await;
    assert_eq!(game.counters().rejected_calls, 1);
    assert_eq!(looks.load(Ordering::SeqCst), 2);

    never_shown(&harness, &[FIRST, SECOND]);
    harness.shut_down().await;
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_app_builder_is_told_where_the_game_keeps_the_passphrase() {
    let mut harness = Harness::start().await;

    let constants = harness
        .client
        .ok("telemetry_client_constants", json!({}))
        .await;
    let profile = &constants["passphrase"]["in_the_games_profile"];
    assert_eq!(
        profile["file"],
        "<game folder>/USER/Client/<n>/Profiles/default/attributes.xml"
    );
    assert_eq!(
        profile["row"],
        "<Attr name=\"GameTelemetryPassphrase\" value=\"...\"/>"
    );
    assert_eq!(
        profile["game_programs"],
        json!(["StarCitizen.exe", "StarCitizenDev.exe"])
    );
    assert!(text(profile, "after_a_refusal").contains("try once"));
    assert!(text(profile, "rules").contains("never write to anything of the game"));
    assert_eq!(
        constants["this_server"]["passphrase_sources_in_order"]
            .as_array()
            .map(Vec::len),
        Some(3)
    );

    // The rules every agent gets say where the passphrase comes from, and that it is
    // never the agent's business.
    let overview = harness.client.text("sdk_overview", json!({})).await;
    assert!(overview.contains("taken from the game's own profile on their computer"));
    assert!(harness
        .hello
        .to_string()
        .contains("taken from the game's own profile on their computer"));
    harness.shut_down().await;
}

/// The built program reads the settings file of the user who runs it. Here that user's
/// home is a temporary directory, so the real settings file is neither read nor written.
/// On Windows the program would also ask the system for the running programs, so this
/// test is for the other systems.
#[cfg(not(windows))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_program_never_writes_a_passphrase_from_the_profile_to_an_answer_or_a_log_line() {
    use common::ChildServer;
    use sc_blackbox_mcp::settings::{Settings, SettingsFile};

    let game = game_stand_in(FIRST).await;
    let address = game.addr().to_string();
    let made_up = MadeUpGame::with_passphrase("LIVE", FIRST);
    let before = made_up.snapshot();
    let home = tempfile::tempdir().expect("a temporary home");
    let settings_folder = if cfg!(target_os = "macos") {
        home.path().join("Library").join("Application Support")
    } else {
        home.path().join(".config")
    };
    SettingsFile::at(
        settings_folder
            .join("sc-blackbox-mcp")
            .join("settings.json"),
    )
    .save(&Settings {
        passphrase_from_game: true,
        game_folder: Some(made_up.folder.clone()),
        ..Settings::default()
    })
    .expect("the choice is saved");

    // The log at its most detailed, and no passphrase in the environment.
    let home_path = home.path().to_str().expect("a UTF-8 path");
    let mut child = ChildServer::start(
        &["serve", "--live", "--game-address", &address],
        &[("HOME", home_path), ("SC_BLACKBOX_LOG", "debug")],
    )
    .await;
    let client = &mut child.client;
    client.initialize().await;

    let connected = client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    assert_eq!(connected["status"], "connected", "{connected}");
    assert_eq!(
        connected["passphrase"],
        "sent: from the game's own profile (LIVE)"
    );
    for (tool, arguments) in [
        ("telemetry_status", json!({})),
        ("telemetry_frame", json!({"wait_ms": 1000})),
        ("telemetry_actions", json!({"refresh": true})),
        ("telemetry_events", json!({})),
        ("telemetry_client_constants", json!({})),
    ] {
        client.call(tool, arguments).await;
    }

    // The player makes a new passphrase, and the profile gets it: the server gets in
    // again by itself.
    game.reconfigure(|behaviour| behaviour.passphrase = Some(SECOND.to_owned()));
    made_up.replace_passphrase(SECOND);
    let mut status = Value::Null;
    for _ in 0..250 {
        status = client.ok("telemetry_status", json!({})).await;
        if status["status"] == "connected" && status["sessions"] == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    assert_eq!(status["status"], "connected", "{status}");
    assert_eq!(status["sessions"], 2, "{status}");

    // Then the game demands one the profile does not get: refused, and it stays so.
    game.reconfigure(|behaviour| behaviour.passphrase = Some(THIRD.to_owned()));
    for _ in 0..250 {
        status = client.ok("telemetry_status", json!({})).await;
        if status.get("profile_read_again").is_some() && status["status"] == "unauthenticated" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    assert_eq!(status["status"], "unauthenticated", "{status}");
    client.call("telemetry_reconnect_now", json!({})).await;
    client.call("telemetry_disconnect", json!({})).await;

    let (answers, log) = child.finish().await;
    assert!(answers.len() > 10);
    assert!(
        log.contains("DEBUG") || log.contains("debug"),
        "the log is detailed:\n{log}"
    );
    for secret in [FIRST, SECOND, THIRD] {
        assert!(!log.contains(secret), "a log line holds a passphrase");
        for line in &answers {
            assert!(
                !line.contains(secret),
                "an answer holds a passphrase: {line}"
            );
        }
    }
    // Nothing of the game was written to but what this test wrote: the one profile file.
    let mut after = made_up.snapshot();
    let mut expected = before;
    for snapshot in [&mut after, &mut expected] {
        snapshot.remove(&made_up.profile());
        // The folder of the profile saw the new file moved in.
        snapshot.remove(made_up.profile().parent().expect("a folder"));
    }
    assert!(after == expected);
    game.shutdown().await;
}
