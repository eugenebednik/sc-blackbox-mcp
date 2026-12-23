// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! Every failure the fake game can simulate, and what the tools say about each.
//!
//! A developer uses these to see how a client must react. So each answer has to name the
//! failure and say what to do, and the tests check the words that carry that.

mod common;

use std::time::Duration;

use common::{Client, Harness};
use serde_json::{json, Value};
use tokio::io::{AsyncRead, AsyncWrite};

/// Polls `telemetry_status` until `done` holds. Fails with the last status otherwise.
async fn status_until<R, W>(
    client: &mut Client<R, W>,
    seconds: u64,
    what: &str,
    done: impl Fn(&Value) -> bool,
) -> Value
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let deadline = tokio::time::Instant::now() + Duration::from_secs(seconds);
    loop {
        let status = client.ok("telemetry_status", json!({})).await;
        if done(&status) {
            return status;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the status never showed {what} within {seconds} seconds; the last one was {status}"
        );
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
}

/// Closes the connection and opens a new one, so that a new stream starts.
async fn new_stream<R, W>(client: &mut Client<R, W>) -> Value
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    client.ok("telemetry_disconnect", json!({})).await;
    client.ok("telemetry_connect", json!({})).await
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("`{key}` is missing in {value}"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stream_that_ends_aborts_or_breaks_is_named_for_what_it_is() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client
        .ok(
            "telemetry_mock_start",
            json!({"frames": "sdk_sample", "sample_count": 3, "interval_ms": 100, "after_frames": "end_stream"}),
        )
        .await;
    client.ok("telemetry_connect", json!({})).await;

    // The stream ends with status OK: a clean end, with no error.
    let ended = status_until(client, 5, "a clean end", |status| {
        status["status"] == "disconnected"
    })
    .await;
    assert!(ended["last_error"].is_null());
    assert!(text(&ended, "meaning").contains("ended cleanly"));
    assert!(text(&ended, "next").contains("end_stream"));
    // The SDK's frames channel keeps only the newest frame, so a frame can be replaced
    // before it is read on a busy machine: at least one of the three was seen. At 100 ms
    // apart, a slow runner still reads one before the stream ends.
    let seen = ended["frames_received"].as_u64().expect("frames_received");
    assert!((1..=3).contains(&seen), "{ended}");

    // The stream is cut with an error: the SDK's default is UNAVAILABLE.
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"after_frames": "abort"}),
        )
        .await;
    new_stream(client).await;
    let aborted = status_until(client, 5, "an aborted stream", |status| {
        status["error_kind"] == "rpc:UNAVAILABLE"
    })
    .await;
    assert!(text(&aborted, "last_error").contains("mock server dropped the stream"));
    assert!(text(&aborted, "meaning").contains("redials by itself"));
    assert!(text(&aborted, "next").contains("telemetry_mock_status"));

    // The same with a status code and a message of the test's choice.
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"after_frames": "abort", "abort_code": "INTERNAL", "abort_message": "made-up failure"}),
        )
        .await;
    new_stream(client).await;
    let internal = status_until(client, 5, "an INTERNAL error", |status| {
        status["error_kind"] == "rpc:INTERNAL"
    })
    .await;
    assert!(text(&internal, "last_error").contains("made-up failure"));

    // A frame that does not decode: the SDK client drops the stream.
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"after_frames": "freeze", "corrupt_frames": [1]}),
        )
        .await;
    new_stream(client).await;
    let malformed = status_until(client, 5, "a malformed frame", |status| {
        status["error_kind"] == "malformed_frame"
    })
    .await;
    assert!(text(&malformed, "last_error").starts_with("malformed telemetry frame"));
    assert!(text(&malformed, "next").contains("corrupt_frames"));
    let seen = client.ok("telemetry_mock_status", json!({})).await;
    assert!(seen["counters"]["frames_corrupted"].as_u64().unwrap() >= 1);
    assert_eq!(seen["settings"]["corrupt_frames"], json!([1]));
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stream_that_goes_silent_is_reported_although_the_sdk_says_connected() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client
        .ok(
            "telemetry_mock_start",
            json!({"loops": 1, "interval_ms": 2, "after_frames": "hang"}),
        )
        .await;
    client.ok("telemetry_connect", json!({})).await;

    let silent = status_until(client, 8, "a stalled stream", |status| {
        status["frames_stalled"] == true
    })
    .await;
    // The SDK's task does not notice: it still says connected.
    assert_eq!(silent["status"], "connected");
    // At 2 ms some frames are replaced before they are read; the last one always stays.
    assert!(silent["frames_received"].as_u64().unwrap() >= 1);
    assert!(text(&silent, "meaning").contains("no frame has arrived"));
    assert!(text(&silent, "next").contains("hang"));

    // Waiting for a newer frame says that none came, and returns the last one.
    let frame = client
        .ok(
            "telemetry_frame",
            json!({"sections": ["header"], "wait_ms": 200}),
        )
        .await;
    assert!(text(&frame, "waited").contains("no newer frame"));
    assert_eq!(frame["sequence"], 1059);
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_same_frame_sent_again_is_not_a_newer_frame() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    let wait = |milliseconds: u64| json!({"sections": ["header"], "wait_ms": milliseconds});

    // After its last frame the fake game sends that frame again and again. The first has a
    // sequence number. The second has no header, so only its content tells.
    let with_a_header = json!([{"header": {"sequence": 7}}]);
    let without = json!([{"actor": {"vitals": {"heart_rate": 61.0}}}]);
    client
        .ok(
            "telemetry_mock_start",
            json!({"frames": "json", "frames_json": with_a_header.to_string(), "interval_ms": 10}),
        )
        .await;
    for (frames, sequence) in [(&with_a_header, json!(7)), (&without, Value::Null)] {
        client
            .ok(
                "telemetry_mock_reconfigure",
                json!({"frames": "json", "frames_json": frames.to_string()}),
            )
            .await;
        new_stream(client).await;
        // With no frame yet, this waits for the first one.
        client.ok("telemetry_frame", json!({})).await;
        let frozen = client.ok("telemetry_frame", wait(300)).await;
        assert!(
            text(&frozen, "waited").contains("no newer frame"),
            "{frozen}"
        );
        assert_eq!(frozen["sequence"], sequence);
        // The repeats did arrive while it waited.
        let status = client.ok("telemetry_status", json!({})).await;
        assert!(status["repeated_frames"].as_u64().unwrap() >= 1, "{status}");
    }

    // A stream that moves on has a newer frame, with another sequence number.
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"frames": "on_foot", "interval_ms": 50}),
        )
        .await;
    new_stream(client).await;
    let first = client.ok("telemetry_frame", json!({})).await;
    let second = client.ok("telemetry_frame", wait(5000)).await;
    assert_eq!(second["waited"], "a newer frame arrived");
    assert!(
        second["sequence"].as_u64().unwrap() > first["sequence"].as_u64().unwrap(),
        "{first} then {second}"
    );
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_stream_is_not_called_silent_because_the_one_before_it_ended_long_ago() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client
        .ok(
            "telemetry_mock_start",
            json!({"frames": "sdk_sample", "sample_count": 3, "interval_ms": 200, "after_frames": "end_stream"}),
        )
        .await;
    client.ok("telemetry_connect", json!({})).await;
    status_until(client, 20, "the end of a stream with frames", |status| {
        status["status"] == "disconnected" && status["frames_received"].as_u64() >= Some(1)
    })
    .await;

    // The game is back, as in its main menu: it answers and sends no frames.
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"frames": "none", "after_frames": "hang"}),
        )
        .await;
    client.ok("telemetry_reconnect_now", json!({})).await;
    let open = status_until(client, 10, "an old last frame", |status| {
        status["status"] == "connected" && status["last_frame_ms_ago"].as_u64() >= Some(2_500)
    })
    .await;
    // The frames of the stream before are still counted. This stream had none, so it did
    // not go silent.
    assert!(open["frames_received"].as_u64() >= Some(1), "{open}");
    assert!(open["frames_stalled"].is_null(), "{open}");
    assert!(
        text(&open, "next").contains("No frame has arrived yet"),
        "{open}"
    );
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_dial_that_waits_after_a_refusal_is_not_called_a_clean_end() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client
        .ok("telemetry_mock_start", json!({"passphrase": "made-up-one"}))
        .await;
    client.ok("telemetry_connect", json!({})).await;
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"passphrase": "made-up-two"}),
        )
        .await;
    status_until(client, 5, "the refusal after the change", |status| {
        status["status"] == "unauthenticated"
    })
    .await;

    // The new task waits one second before its first call. Ask for the status meanwhile.
    let reconnecting = client
        .start_call("telemetry_reconnect_now", json!({}))
        .await;
    let waiting = status_until(client, 5, "the new dial", |status| {
        status["status"] != "unauthenticated"
    })
    .await;
    assert_eq!(waiting["status"], "disconnected", "{waiting}");
    assert!(
        text(&waiting, "meaning").contains("has not made its first try yet"),
        "{waiting}"
    );
    assert!(
        text(&waiting, "meaning").contains("waits one second"),
        "{waiting}"
    );
    assert!(
        text(&waiting, "next").contains("again in a moment"),
        "{waiting}"
    );
    let back = client.finish_call(reconnecting).await.json();
    assert_eq!(back["status"], "connected", "{back}");
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failing_list_of_actions_keeps_the_session_from_opening() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client
        .ok(
            "telemetry_mock_start",
            json!({"list_actions": "fail", "list_actions_code": "PERMISSION_DENIED", "list_actions_message": "made-up refusal"}),
        )
        .await;
    let first = client.ok("telemetry_connect", json!({})).await;
    assert_ne!(first["status"], "connected");
    let refused = status_until(client, 5, "the refusal", |status| {
        status["error_kind"] == "rpc:PERMISSION_DENIED"
    })
    .await;
    assert!(text(&refused, "last_error").contains("made-up refusal"));
    assert_eq!(refused["sessions"], 0, "no session opened");
    assert!(refused["actions_listed"].is_null());
    let no_frame = client.err("telemetry_frame", json!({})).await;
    assert!(text(&no_frame, "error").contains("disconnected"));

    // The game's throttle after wrong passphrases.
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"list_actions": "fail", "list_actions_code": "RESOURCE_EXHAUSTED"}),
        )
        .await;
    client
        .ok("telemetry_reconnect_now", json!({"wait_ms": 500}))
        .await;
    let throttled = status_until(client, 5, "the throttle", |status| {
        status["error_kind"] == "rpc:RESOURCE_EXHAUSTED"
    })
    .await;
    assert!(text(&throttled, "meaning").contains("throttles"));
    assert!(text(&throttled, "next").contains("Wait at least one second"));

    // A game that has no passphrase yet.
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"list_actions": "fail", "list_actions_code": "UNAVAILABLE"}),
        )
        .await;
    client
        .ok("telemetry_reconnect_now", json!({"wait_ms": 500}))
        .await;
    let unavailable = status_until(client, 5, "UNAVAILABLE", |status| {
        status["error_kind"] == "rpc:UNAVAILABLE"
    })
    .await;
    assert!(text(&unavailable, "meaning").contains("no passphrase yet"));

    // Healed: the next dial opens a session.
    client
        .ok("telemetry_mock_reconfigure", json!({"list_actions": "ok"}))
        .await;
    let healed = client.ok("telemetry_reconnect_now", json!({})).await;
    assert_eq!(healed["status"], "connected");
    assert!(text(&healed, "did").contains("reconnect_now"));
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_game_that_exits_between_two_sessions_fails_the_next_list_of_actions() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client
        .ok(
            "telemetry_mock_start",
            json!({
                "frames": "sdk_sample", "sample_count": 2, "interval_ms": 5,
                "after_frames": "end_stream",
                "list_actions": "ok_then_fail", "list_actions_ok_calls": 1
            }),
        )
        .await;
    let connected = client.ok("telemetry_connect", json!({})).await;
    assert_eq!(connected["sessions"], 1);
    // The first session ends; the redial's list of actions fails as the SDK's mock says.
    status_until(client, 5, "the end of the first stream", |status| {
        status["status"] == "disconnected"
    })
    .await;
    client
        .ok("telemetry_reconnect_now", json!({"wait_ms": 500}))
        .await;
    let gone = status_until(client, 8, "the failing redial", |status| {
        status["error_kind"] == "rpc:UNAVAILABLE"
    })
    .await;
    assert!(text(&gone, "last_error").contains("mock server is no longer the game"));
    assert_eq!(gone["sessions"], 1, "no second session opened");
    let seen = client.ok("telemetry_mock_status", json!({})).await;
    assert!(seen["counters"]["list_actions_calls"].as_u64().unwrap() >= 2);
    assert_eq!(seen["counters"]["stream_opens"], 1);
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_list_of_actions_that_never_answers_ends_at_the_sdks_timeout() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client
        .ok("telemetry_mock_start", json!({"list_actions": "hang"}))
        .await;
    let started = tokio::time::Instant::now();
    let waiting = client
        .ok("telemetry_connect", json!({"wait_ms": 300}))
        .await;
    assert_eq!(waiting["status"], "connecting");
    assert!(text(&waiting, "next").contains("again in a moment"));

    let timed_out = status_until(client, 12, "the timeout", |status| {
        status["error_kind"] == "rpc:DEADLINE_EXCEEDED"
    })
    .await;
    assert!(
        started.elapsed() >= sc_telemetry_client::RPC_TIMEOUT - Duration::from_millis(200),
        "the SDK waits its RPC_TIMEOUT"
    );
    assert!(text(&timed_out, "meaning").contains("did not answer in time"));
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_trigger_status_and_a_failing_trigger_are_explained() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client
        .ok(
            "telemetry_mock_start",
            json!({"actions": [
                {"action_name": "made_up_press", "category": "made_up"},
                {"action_name": "made_up_hold", "category": "made_up", "holdable": true}
            ]}),
        )
        .await;
    client.ok("telemetry_connect", json!({})).await;

    // The list is the one the fake game was given.
    let actions = client.ok("telemetry_actions", json!({})).await;
    assert_eq!(
        actions["actions"],
        json!([
            {"action_name": "made_up_press", "category": "made_up", "holdable": false},
            {"action_name": "made_up_hold", "category": "made_up", "holdable": true}
        ])
    );

    // Every status the schema has, with what it means and what a client should do.
    let statuses = [
        ("UNSPECIFIED", 0),
        ("OK", 1),
        ("UNKNOWN_ACTION", 2),
        ("MAP_INACTIVE", 3),
        ("RATE_LIMITED", 4),
        ("FAILED", 5),
        ("HOLD_NOT_ALLOWED", 6),
        ("FILTERED", 7),
    ];
    let mut meanings = std::collections::BTreeSet::new();
    for (status, number) in statuses {
        client
            .ok(
                "telemetry_mock_reconfigure",
                json!({"trigger_status": status}),
            )
            .await;
        let answer = client
            .ok(
                "telemetry_trigger_action",
                json!({"action_name": "made_up_press", "via": "generated_client"}),
            )
            .await;
        assert_eq!(answer["status"], status);
        assert_eq!(answer["status_number"], number);
        assert!(text(&answer, "meaning").len() > 15, "{answer}");
        assert!(
            text(&answer, "what_a_client_should_do").len() > 5,
            "{answer}"
        );
        meanings.insert(text(&answer, "meaning").to_owned());
    }
    assert_eq!(
        meanings.len(),
        statuses.len(),
        "each status has its own meaning"
    );

    // One action can answer differently from the rest.
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({
                "trigger_status": "OK",
                "trigger_status_for": [{"action_name": "made_up_hold", "status": "RATE_LIMITED"}]
            }),
        )
        .await;
    let press = client
        .ok(
            "telemetry_trigger_action",
            json!({"action_name": "made_up_press"}),
        )
        .await;
    assert_eq!(press["status"], "OK");
    let hold = client
        .ok(
            "telemetry_trigger_action",
            json!({"action_name": "made_up_hold", "hold_ms": 300}),
        )
        .await;
    assert_eq!(hold["status"], "RATE_LIMITED");

    // The call itself fails.
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"trigger_error_code": "RESOURCE_EXHAUSTED", "trigger_error_message": "made-up throttle"}),
        )
        .await;
    for via in ["sdk_client", "generated_client"] {
        let failed = client
            .err(
                "telemetry_trigger_action",
                json!({"action_name": "made_up_press", "via": via}),
            )
            .await;
        assert!(
            text(&failed, "error").contains("RESOURCE_EXHAUSTED"),
            "{failed}"
        );
        assert!(
            text(&failed, "error").contains("made-up throttle"),
            "{failed}"
        );
        assert!(text(&failed, "next").contains("Wait at least one second"));
    }

    // Any other failure leaves open whether the action fired: the answer was lost, and
    // maybe not the call. Nobody is told to send it again.
    for code in ["DEADLINE_EXCEEDED", "CANCELLED", "ABORTED", "UNAVAILABLE"] {
        client
            .ok(
                "telemetry_mock_reconfigure",
                json!({"trigger_error_code": code, "trigger_error_message": "made-up loss"}),
            )
            .await;
        for via in ["sdk_client", "generated_client"] {
            let failed = client
                .err(
                    "telemetry_trigger_action",
                    json!({"action_name": "made_up_press", "via": via}),
                )
                .await;
            assert!(text(&failed, "error").contains(code), "{failed}");
            let next = text(&failed, "next");
            assert!(next.starts_with("Do not send it again"), "{failed}");
            assert!(next.contains("may have fired"), "{failed}");
            assert!(!next.contains("ry once"), "{failed}");
        }
    }
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"trigger_error_code": "OK"}),
        )
        .await;
    let healed = client
        .ok(
            "telemetry_trigger_action",
            json!({"action_name": "made_up_press"}),
        )
        .await;
    assert_eq!(healed["status"], "OK");
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_wrong_a_missing_and_a_changed_passphrase_are_told_apart() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client
        .ok("telemetry_mock_start", json!({"passphrase": "made-up-one"}))
        .await;

    // A probe sends no passphrase and learns that one is demanded.
    let probe = client.ok("telemetry_probe", json!({})).await;
    assert_eq!(probe["needs_passphrase"], true);
    assert_eq!(probe["telemetry_service"], true);
    assert_eq!(probe["grpc_status"], "UNAUTHENTICATED");

    // Wrong.
    let wrong = client
        .ok("telemetry_connect", json!({"passphrase": "wrong-one"}))
        .await;
    assert_eq!(wrong["status"], "unauthenticated");
    assert!(text(&wrong, "meaning").contains("it is wrong"));
    assert!(text(&wrong, "next").contains("stopped dialling for good"));
    assert!(text(&wrong, "passphrase").contains("the one you passed"));
    // The SDK's task parks: it does not try again and feed the game's throttle.
    let before = client.ok("telemetry_mock_status", json!({})).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let after = client.ok("telemetry_mock_status", json!({})).await;
    assert_eq!(
        before["counters"]["rejected_calls"], after["counters"]["rejected_calls"],
        "no retry with a refused passphrase"
    );
    client.ok("telemetry_disconnect", json!({})).await;

    // Missing.
    let missing = client
        .ok("telemetry_connect", json!({"passphrase": ""}))
        .await;
    assert_eq!(missing["status"], "unauthenticated");
    assert!(text(&missing, "meaning").contains("none was sent"));
    // After a refusal the SDK waits a second before the first call of the next dial.
    assert!(text(&missing, "after_rejection").contains("one second"));
    client.ok("telemetry_disconnect", json!({})).await;

    // Right: with no passphrase argument the fake game's own one is sent.
    let right = client.ok("telemetry_connect", json!({})).await;
    assert_eq!(right["status"], "connected");
    assert!(text(&right, "passphrase").contains("the fake game's own"));

    // The player makes a new passphrase: the open stream ends with UNAUTHENTICATED.
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"passphrase": "made-up-two"}),
        )
        .await;
    let changed = status_until(client, 5, "the refusal after the change", |status| {
        status["status"] == "unauthenticated"
    })
    .await;
    assert!(text(&changed, "meaning").contains("after it had accepted it"));
    let no_link = client
        .err(
            "telemetry_trigger_action",
            json!({"action_name": "v_invoke_ping"}),
        )
        .await;
    assert!(text(&no_link, "error").contains("unauthenticated"));

    // The SDK asks for a new task with the new passphrase; reconnect_now does that.
    let back = client.ok("telemetry_reconnect_now", json!({})).await;
    assert_eq!(back["status"], "connected");
    assert!(text(&back, "did").contains("a new one was spawned"));
    assert_eq!(back["sessions"], 2, "the same event log carries on");

    // A passphrase the SDK's own check refuses never leaves this computer.
    client.ok("telemetry_disconnect", json!({})).await;
    let rejected_before =
        client.ok("telemetry_mock_status", json!({})).await["counters"]["rejected_calls"].clone();
    let unsendable = client
        .err("telemetry_connect", json!({"passphrase": "caf\u{e9}"}))
        .await;
    assert!(text(&unsendable, "error").contains("before it is sent"));
    let rejected_after =
        client.ok("telemetry_mock_status", json!({})).await["counters"]["rejected_calls"].clone();
    assert_eq!(rejected_before, rejected_after);
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_fake_game_that_goes_away_leaves_a_connection_that_says_so() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    // Without a fake game the tools that need one say how to get one.
    let nothing = client
        .err("telemetry_mock_reconfigure", json!({"interval_ms": 10}))
        .await;
    assert!(text(&nothing, "next").contains("telemetry_mock_start"));
    let idle = client.ok("telemetry_mock_status", json!({})).await;
    assert_eq!(idle["running"], false);
    // Nor is there anything to probe: a fresh install may not reach a real game.
    let no_probe = client.err("telemetry_probe", json!({})).await;
    assert!(text(&no_probe, "error").starts_with("There is nothing to probe"));
    assert!(text(&no_probe, "next").contains("you cannot switch it on"));

    client.ok("telemetry_mock_start", json!({})).await;
    client.ok("telemetry_connect", json!({})).await;
    client.ok("telemetry_mock_stop", json!({})).await;

    // First the broken stream, then, at the redial, nothing listens any more.
    let gone = status_until(client, 12, "nothing listening", |status| {
        status["error_kind"] == "connect"
    })
    .await;
    assert!(text(&gone, "last_error").starts_with("could not reach the game"));
    assert!(text(&gone, "next").contains("telemetry_disconnect"));
    // The tracked contract went with the session.
    let contract = client.ok("telemetry_contract", json!({})).await;
    assert_eq!(contract["tracked"], false);
    assert!(
        text(&contract, "meaning").starts_with("The connection is \"disconnected\""),
        "{contract}"
    );

    // A new fake game has a new address: the old connection must be closed first.
    let address = gone["address"].as_str().expect("address").to_owned();
    client.ok("telemetry_mock_start", json!({})).await;
    let still_open = client.err("telemetry_connect", json!({})).await;
    assert!(
        text(&still_open, "error").contains("is still open, but that fake game was stopped"),
        "{still_open}"
    );
    assert!(text(&still_open, "next").starts_with("Call telemetry_disconnect first."));

    // A probe of the dead address says the same without a connection.
    client.ok("telemetry_disconnect", json!({})).await;
    let dead = client
        .err("telemetry_probe", json!({"address": address}))
        .await;
    // A fresh install probes only the fake game: any other address needs --live.
    assert!(text(&dead, "error").contains("--live"));
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_fake_game_takes_other_frames_and_refuses_what_it_cannot_send() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    // Frames written by hand, in the shape telemetry_frame returns.
    let own = json!([
        {"header": {"sequence": 5}, "actor": {"vitals": {"heart_rate": 61.0}}},
        {"header": {"sequence": 6}, "actor": {"vitals": {"heart_rate": 62.0}}}
    ]);
    client
        .ok(
            "telemetry_mock_start",
            json!({"frames": "json", "frames_json": own.to_string(), "interval_ms": 5}),
        )
        .await;
    client.ok("telemetry_connect", json!({})).await;
    let mut frame = Value::Null;
    for _ in 0..100 {
        frame = client.ok("telemetry_frame", json!({})).await;
        if frame["sequence"] == 6 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(frame["frame"]["actor"]["vitals"]["heart_rate"], 62.0);
    assert!(frame["frame"]["vehicle"].is_null());
    let read = client
        .ok("telemetry_fields", json!({"ids": ["heart_rate", "speed"]}))
        .await;
    assert_eq!(read["fields"]["heart_rate"]["value"], 62.0);
    assert_eq!(read["fields"]["speed"]["no_data"], true);

    // The walk: no vehicle, a death and a respawn. It applies to the next stream.
    let changed = client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"frames": "on_foot", "loops": 1, "interval_ms": 25}),
        )
        .await;
    assert!(text(&changed, "next").contains("next stream"));
    client.ok("telemetry_disconnect", json!({})).await;
    client.ok("telemetry_connect", json!({})).await;
    let on_foot = status_until(client, 10, "the whole walk", |status| {
        status["repeated_frames"]
            .as_u64()
            .is_some_and(|repeats| repeats >= 3)
    })
    .await;
    let events = client.ok("telemetry_events", json!({})).await;
    let types: Vec<&str> = events["events"]
        .as_array()
        .expect("events")
        .iter()
        .filter_map(|event| event["type"].as_str())
        .collect();
    let all = [
        "GAME_EVENT_TYPE_ACTOR_SPAWN",
        "GAME_EVENT_TYPE_ACTOR_DOWNED",
        "GAME_EVENT_TYPE_ACTOR_DEAD",
        "GAME_EVENT_TYPE_ACTOR_RESPAWN",
    ];
    // No event is ever logged twice or out of order, although the last frame was sent
    // again and again.
    let mut rest = all.iter();
    assert!(
        types.iter().all(|seen| rest.any(|known| known == seen)),
        "{types:?}"
    );
    if on_foot["frames_missed"].as_u64().unwrap_or(0) == 0 {
        // No gap in the sequence: every event after the first frame read was logged. The
        // fake game starts its walk at sequence 1 again, as a game that was started again
        // would, so a first frame replaced before it was read on a busy machine leaves no
        // gap to count: then only events at the start are missing.
        assert!(!types.is_empty(), "{on_foot}");
        assert_eq!(types, all[all.len() - types.len()..], "{on_foot}");
    }

    // What cannot be sent is refused with the reason, and the fake game is left as it was.
    let typo = client
        .err(
            "telemetry_mock_reconfigure",
            json!({"frames": "json", "frames_json": "[{\"heder\": {\"sequence\": 1}}]"}),
        )
        .await;
    assert!(text(&typo, "error").contains("heder"), "{typo}");
    let no_path = client
        .err("telemetry_mock_reconfigure", json!({"frames": "capture"}))
        .await;
    assert!(text(&no_path, "next").contains("capture_path"));
    let missing_file = folder.path().join("missing.bin");
    let no_file = client
        .err(
            "telemetry_mock_reconfigure",
            json!({"frames": "capture", "capture_path": missing_file.to_str().unwrap()}),
        )
        .await;
    assert!(text(&no_file, "error").contains("missing.bin"));
    let zero = client
        .err("telemetry_mock_reconfigure", json!({"interval_ms": 0}))
        .await;
    assert!(text(&zero, "error").contains("from 1 to 60000"));
    let still = client.ok("telemetry_mock_status", json!({})).await;
    assert_eq!(still["settings"]["frames"], 40);
    assert_eq!(still["settings"]["interval_ms"], 25);
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_frame_sent_again_has_its_event_logged_once_and_the_status_points_to_the_log() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    // One frame with a death in it. After its last frame the fake game sends that frame
    // again and again, which is the default of the SDK's mock.
    let one = json!([{
        "header": {"sequence": 7},
        "events": {"events": [{"type": "GAME_EVENT_TYPE_ACTOR_DEAD"}]}
    }]);
    client
        .ok(
            "telemetry_mock_start",
            json!({"frames": "json", "frames_json": one.to_string(), "interval_ms": 10}),
        )
        .await;
    client.ok("telemetry_connect", json!({})).await;
    let status = status_until(client, 5, "repeats of the frame", |status| {
        status["repeated_frames"]
            .as_u64()
            .is_some_and(|repeats| repeats >= 5)
    })
    .await;

    // The status sends the caller to this server's log to count events.
    let life = &status["life_events"];
    assert_eq!(life["last"], "died");
    assert!(text(life, "note").contains("telemetry_events"), "{status}");

    // This server's own log has the death once.
    let events = client.ok("telemetry_events", json!({})).await;
    let deaths = events["events"]
        .as_array()
        .expect("events")
        .iter()
        .filter(|event| event["type"] == "GAME_EVENT_TYPE_ACTOR_DEAD")
        .count();
    assert_eq!(deaths, 1, "{events}");
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_abort_code_with_another_end_of_the_stream_is_refused_not_dropped() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    for after_frames in ["freeze", "end_stream", "hang"] {
        for mut arguments in [
            json!({"abort_code": "INTERNAL"}),
            json!({"abort_message": "made-up"}),
        ] {
            arguments["after_frames"] = json!(after_frames);
            let refused = client.err("telemetry_mock_start", arguments.clone()).await;
            assert_eq!(
                text(&refused, "error"),
                "abort_code and abort_message need after_frames \"abort\".",
                "{arguments}"
            );
            assert!(text(&refused, "next").contains("after_frames set to \"abort\""));
        }
    }
    let status = client.ok("telemetry_mock_status", json!({})).await;
    assert_eq!(status["running"], false, "{status}");
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn settings_of_the_fake_game_that_do_not_fit_together_are_refused() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let empty = folder.path().join("empty.bin");
    std::fs::write(&empty, b"").expect("written");
    let too_many = Value::Array(vec![json!({"header": {"sequence": 1}}); 2001]).to_string();
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    // Each call says what is wrong and which argument to add or change.
    for (arguments, error, next) in [
        (
            json!({"frames": "json"}),
            "frames \"json\" needs frames_json.",
            "frames_json set to a JSON array",
        ),
        (
            json!({"frames_json": "[{\"header\": "}),
            "frames_json is not valid JSON",
            "Send a JSON array of frames",
        ),
        (
            json!({"frames_json": "5"}),
            "frames_json must be a JSON array of frames.",
            "each one frame",
        ),
        (
            json!({"frames_json": too_many}),
            "frames_json holds 2001 frames; the most is 2000.",
            "replay it with capture_path",
        ),
        (
            json!({"capture_path": empty.to_str().expect("a UTF-8 path")}),
            "holds no frames.",
            "telemetry_capture_record",
        ),
        (
            json!({"abort_code": "INTERNAL"}),
            "abort_code and abort_message need after_frames \"abort\".",
            "after_frames set to \"abort\"",
        ),
        (
            json!({"list_actions_code": "INTERNAL"}),
            "need list_actions \"fail\" or \"ok_then_fail\".",
            "list_actions set",
        ),
        (
            json!({"list_actions": "ok", "list_actions_ok_calls": 2}),
            "need list_actions \"fail\" or \"ok_then_fail\".",
            "list_actions set",
        ),
        (
            json!({"trigger_error_message": "made-up"}),
            "trigger_error_message needs trigger_error_code.",
            "trigger_error_code set",
        ),
    ] {
        let refused = client.err("telemetry_mock_start", arguments.clone()).await;
        assert!(
            text(&refused, "error").contains(error),
            "{arguments}: {refused}"
        );
        assert!(
            text(&refused, "next").contains(next),
            "{arguments}: {refused}"
        );
    }
    // None of them started a fake game.
    let status = client.ok("telemetry_mock_status", json!({})).await;
    assert_eq!(status["running"], false, "{status}");

    // The same checks hold for a fake game that runs, and leave it as it was.
    client
        .ok(
            "telemetry_mock_start",
            json!({"frames": "none", "passphrase": "made-up-for-the-test"}),
        )
        .await;
    let refused = client
        .err(
            "telemetry_mock_reconfigure",
            json!({"abort_code": "INTERNAL"}),
        )
        .await;
    assert!(text(&refused, "error").contains("need after_frames"));
    let status = client.ok("telemetry_mock_status", json!({})).await;
    assert_eq!(status["settings"]["frames"], 0, "frames \"none\": {status}");
    assert!(text(&status["settings"], "passphrase").starts_with("demanded"));

    // An empty passphrase takes the passphrase away: every call is accepted again.
    client
        .ok("telemetry_mock_reconfigure", json!({"passphrase": ""}))
        .await;
    let status = client.ok("telemetry_mock_status", json!({})).await;
    assert_eq!(
        status["settings"]["passphrase"],
        "none: every call is accepted"
    );
    let probe = client.ok("telemetry_probe", json!({})).await;
    assert_eq!(probe["needs_passphrase"], false, "{probe}");
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_list_of_actions_can_be_changed_while_the_fake_game_runs() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client
        .ok("telemetry_mock_start", json!({"interval_ms": 5}))
        .await;

    // Other actions, while the list answers: the list stays a list.
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"actions": [{"action_name": "made_up_press"}, {"action_name": "made_up_hold", "holdable": "yes"}]}),
        )
        .await;
    let status = client.ok("telemetry_mock_status", json!({})).await;
    assert_eq!(status["settings"]["list_actions"], "ok");
    assert_eq!(status["settings"]["actions_listed"], 2);
    assert_eq!(
        status["settings"]["holdable_actions"],
        json!(["made_up_hold"])
    );
    let connected = client.ok("telemetry_connect", json!({})).await;
    assert_eq!(connected["actions_listed"], 2, "{connected}");

    // The list that answers twice more and then fails, as a game that exits.
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"list_actions": "ok_then_fail", "list_actions_ok_calls": 2}),
        )
        .await;
    let status = client.ok("telemetry_mock_status", json!({})).await;
    assert_eq!(
        status["settings"]["list_actions"],
        "ok_then_fail: the first 2 calls succeed, then UNAVAILABLE \"mock server is no longer the game\""
    );
    assert_eq!(status["settings"]["actions_listed"], 2, "the actions stay");

    // A list that never answers.
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"list_actions": "hang"}),
        )
        .await;
    let status = client.ok("telemetry_mock_status", json!({})).await;
    assert_eq!(status["settings"]["list_actions"], "hang: never answers");
    assert!(status["settings"]["actions_listed"].is_null());

    // A capture replaces the frames, and the status says where they come from now.
    let capture = folder.path().join("three.bin");
    sc_telemetry_mock::capture::write_file(&capture, &sc_telemetry_mock::sample_frames(3))
        .expect("written");
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"capture_path": capture.to_str().expect("a UTF-8 path")}),
        )
        .await;
    let status = client.ok("telemetry_mock_status", json!({})).await;
    assert_eq!(status["settings"]["frames"], 3);
    let from = text(&status, "frames_from");
    assert!(
        from.contains("three.bin") && from.contains("3 frames"),
        "{from}"
    );
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_passphrase_of_the_fake_game_that_no_client_can_send_is_named_before_any_call() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    // The SDK's client sends printable ASCII only. A fake game may be given another text,
    // and then no client can answer it.
    client
        .ok(
            "telemetry_mock_start",
            json!({"passphrase": "caf\u{e9}-made-up"}),
        )
        .await;
    let refused = client.err("telemetry_connect", json!({})).await;
    assert!(
        text(&refused, "error")
            .starts_with("The fake game's passphrase cannot be sent by the SDK client: "),
        "{refused}"
    );
    assert!(
        text(&refused, "error").contains("printable ASCII"),
        "{refused}"
    );
    assert!(!text(&refused, "error").contains("caf\u{e9}"), "{refused}");
    assert_eq!(
        text(&refused, "next"),
        "Give the fake game another passphrase with telemetry_mock_reconfigure."
    );
    let status = client.ok("telemetry_mock_status", json!({})).await;
    assert_eq!(status["counters"]["rejected_calls"], 0, "nothing was sent");

    // With a passphrase the client can send, the same call connects.
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"passphrase": "made-up-for-the-test"}),
        )
        .await;
    let connected = client.ok("telemetry_connect", json!({})).await;
    assert_eq!(connected["status"], "connected", "{connected}");
    harness.shut_down().await;
}
