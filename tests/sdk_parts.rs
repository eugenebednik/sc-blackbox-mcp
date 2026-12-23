// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The parts of the SDK that the other test files do not show by name: every method of
//! the mock's builder, the mock's wait helpers, the client's constants and functions, the
//! field catalog on every surface, and the contract latch between two streams.
//!
//! Where a tool passes on what the SDK computes, the test computes the same with the
//! pinned crate and compares.

mod common;

use std::time::Duration;

use common::{Client, Harness};
use sc_field_catalog::{digest, format, Access, Kind, Surface, FIELDS, NO_DATA};
use sc_telemetry_client::{
    backoff_base, backoff_delay, retry_delay, stream::AUTH_RETRY_GAP, ClientError, PassphraseError,
    BACKOFF_JITTER, BACKOFF_MAX, BACKOFF_MIN, LAUNCH_RETRY_CAP,
};
use sc_telemetry_mock::capture;
use sc_telemetry_proto::v1::{
    ActorContract, ActorFrame, ActorState, ContractDetails, FrameHeader, TelemetryStreamResponse,
};
use serde_json::{json, Value};
use tokio::io::{AsyncRead, AsyncWrite};

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("`{key}` is missing in {value}"))
}

/// Starts a fake game with `arguments` and returns the SDK builder calls that made it.
async fn started_with<R, W>(client: &mut Client<R, W>, arguments: Value) -> String
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let started = client.ok("telemetry_mock_start", arguments).await;
    let rust = text(&started["sdk_builder"], "rust").to_owned();
    assert!(rust.starts_with("MockServer::builder()"), "{rust}");
    assert!(rust.ends_with(".start().await"), "{rust}");
    rust
}

async fn stop<R, W>(client: &mut Client<R, W>)
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    client.call("telemetry_disconnect", json!({})).await;
    let stopped = client.ok("telemetry_mock_stop", json!({})).await;
    assert_eq!(stopped["running"], false);
}

async fn status_until<R, W>(
    client: &mut Client<R, W>,
    what: &str,
    done: impl Fn(&Value) -> bool,
) -> Value
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let deadline = tokio::time::Instant::now() + Duration::from_secs(8);
    loop {
        let status = client.ok("telemetry_status", json!({})).await;
        if done(&status) {
            return status;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the status never showed {what}; the last one was {status}"
        );
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_way_to_start_the_fake_game_is_a_method_of_the_sdks_builder() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    let one_action = json!([{"action_name": "made_up_press", "category": "made_up"}]);
    let two_frames = json!({"frames": "sdk_sample", "sample_count": 2, "interval_ms": 5});
    let with = |extra: Value| {
        let mut arguments = two_frames.clone();
        for (key, value) in extra.as_object().expect("an object") {
            arguments[key] = value.clone();
        }
        arguments
    };

    // No argument: the made-up flight at the real game's pace, and the actions of the
    // field catalog. One of them is holdable, which only `list_actions` can say.
    let rust = started_with(client, json!({})).await;
    assert_eq!(
        rust,
        "MockServer::builder().frames(<1200 frames>).interval(Duration::from_millis(50))\
         .list_actions(ListActions::Ok(<194 actions>)).start().await"
    );
    stop(client).await;

    // frames, interval, freeze, actions: and the four wait helpers of the mock.
    let rust = started_with(
        client,
        with(json!({"after_frames": "freeze", "actions": one_action})),
    )
    .await;
    assert_eq!(
        rust,
        "MockServer::builder().frames(<2 frames>).interval(Duration::from_millis(5)).freeze()\
         .actions(<1 (action_name, category) pairs>).start().await"
    );
    client.ok("telemetry_connect", json!({})).await;
    for (wait_for, count) in [
        ("list_actions_calls", 1),
        ("stream_opens", 1),
        // More frames than the two it was given: after the last one it repeats it.
        ("frames_sent", 6),
    ] {
        let waited = client
            .ok(
                "telemetry_mock_status",
                json!({"wait_for": wait_for, "count": count, "timeout_ms": 3000}),
            )
            .await;
        assert_eq!(
            text(&waited, "waited"),
            format!("reached: at least {count} {wait_for}")
        );
    }
    // The SDK's helper panics when the count is not reached; the tool says so instead.
    let not_reached = client
        .ok(
            "telemetry_mock_status",
            json!({"wait_for": "trigger_calls", "count": 1, "timeout_ms": 100}),
        )
        .await;
    assert_eq!(
        text(&not_reached, "waited"),
        "not reached: fewer than 1 trigger_calls within 100 ms"
    );
    client
        .ok(
            "telemetry_trigger_action",
            json!({"action_name": "made_up_press"}),
        )
        .await;
    let reached = client
        .ok(
            "telemetry_mock_status",
            json!({"wait_for": "trigger_calls", "count": 1, "timeout_ms": 3000}),
        )
        .await;
    assert_eq!(
        text(&reached, "waited"),
        "reached: at least 1 trigger_calls"
    );
    assert_eq!(
        reached["uri"],
        format!("http://{}", text(&reached, "address"))
    );
    stop(client).await;

    // end_stream and hang.
    let rust = started_with(client, with(json!({"after_frames": "end_stream"}))).await;
    assert!(rust.contains(".end_stream()"), "{rust}");
    stop(client).await;
    let rust = started_with(client, with(json!({"after_frames": "hang"}))).await;
    assert!(rust.contains(".hang()"), "{rust}");
    stop(client).await;

    // abort: the SDK's own, with its code and message.
    let rust = started_with(client, with(json!({"after_frames": "abort"}))).await;
    assert!(rust.contains(".abort()"), "{rust}");
    client.ok("telemetry_connect", json!({})).await;
    let aborted = status_until(client, "the SDK's abort", |status| {
        status["error_kind"] == "rpc:UNAVAILABLE"
    })
    .await;
    assert!(text(&aborted, "last_error").contains("mock server dropped the stream"));
    stop(client).await;

    // after_frames with a code and a message of the caller's choice.
    let rust = started_with(
        client,
        with(json!({"after_frames": "abort", "abort_code": "DATA_LOSS", "abort_message": "made-up loss"})),
    )
    .await;
    assert!(
        rust.contains(
            ".after_frames(AfterFrames::Abort { code: Code::DataLoss, message: \"made-up loss\".to_owned() })"
        ),
        "{rust}"
    );
    client.ok("telemetry_connect", json!({})).await;
    let lost = status_until(client, "DATA_LOSS", |status| {
        status["error_kind"] == "rpc:DATA_LOSS"
    })
    .await;
    assert!(text(&lost, "last_error").contains("made-up loss"));
    stop(client).await;

    // corrupt_frames.
    let rust = started_with(client, with(json!({"corrupt_frames": [0]}))).await;
    assert!(rust.contains(".corrupt_frames([0])"), "{rust}");
    client.ok("telemetry_connect", json!({})).await;
    status_until(client, "a malformed frame", |status| {
        status["error_kind"] == "malformed_frame"
    })
    .await;
    stop(client).await;

    // replay_file.
    let file = folder.path().join("three.bin");
    capture::write_file(&file, &sc_telemetry_mock::sample_frames(3)).expect("written");
    let rust = started_with(
        client,
        json!({"frames": "capture", "capture_path": file.to_str().unwrap()}),
    )
    .await;
    assert!(rust.contains(".replay_file(\""), "{rust}");
    assert!(rust.contains("three.bin\")"), "{rust}");
    stop(client).await;

    // passphrase: the call is named, the text is not repeated.
    let rust = started_with(
        client,
        with(json!({"passphrase": "made-up-for-the-builder"})),
    )
    .await;
    assert!(
        rust.contains(".passphrase(<the made-up passphrase>)"),
        "{rust}"
    );
    assert!(!rust.contains("made-up-for-the-builder"));
    stop(client).await;

    // fail_list_actions.
    let rust = started_with(
        client,
        with(json!({"list_actions": "fail", "list_actions_code": "PERMISSION_DENIED", "list_actions_message": "made-up refusal"})),
    )
    .await;
    assert!(
        rust.contains(".fail_list_actions(Code::PermissionDenied, \"made-up refusal\")"),
        "{rust}"
    );
    stop(client).await;

    // fail_list_actions_after: the SDK's own "the game exited" failure.
    let rust = started_with(
        client,
        with(json!({
            "after_frames": "end_stream", "actions": one_action,
            "list_actions": "ok_then_fail", "list_actions_ok_calls": 1
        })),
    )
    .await;
    assert!(
        rust.contains(".fail_list_actions_after(1, <1 (action_name, category) pairs>)"),
        "{rust}"
    );
    client.ok("telemetry_connect", json!({})).await;
    status_until(client, "the end of the first stream", |status| {
        status["status"] == "disconnected"
    })
    .await;
    client
        .ok("telemetry_reconnect_now", json!({"wait_ms": 500}))
        .await;
    let exited = status_until(client, "the failing second list", |status| {
        status["error_kind"] == "rpc:UNAVAILABLE"
    })
    .await;
    assert!(text(&exited, "last_error").contains("mock server is no longer the game"));
    stop(client).await;

    // The same with a code of the caller's choice: only `list_actions` can do that.
    let rust = started_with(
        client,
        with(json!({"list_actions": "ok_then_fail", "list_actions_ok_calls": 2, "list_actions_code": "INTERNAL"})),
    )
    .await;
    assert!(
        rust.contains(".list_actions(ListActions::OkThenFail { calls_ok: 2, actions: <194 actions>, code: Code::Internal,"),
        "{rust}"
    );
    stop(client).await;
    let rust = started_with(client, with(json!({"list_actions": "hang"}))).await;
    assert!(rust.contains(".list_actions(ListActions::Hang)"), "{rust}");
    stop(client).await;

    // trigger_status and trigger_status_for.
    let rust = started_with(
        client,
        with(json!({
            "trigger_status": "MAP_INACTIVE",
            "trigger_status_for": [{"action_name": "v_invoke_ping", "status": "FILTERED"}]
        })),
    )
    .await;
    assert!(
        rust.contains(".trigger_status(TriggerGameActionStatus::MapInactive)"),
        "{rust}"
    );
    assert!(
        rust.contains(".trigger_status_for(\"v_invoke_ping\", TriggerGameActionStatus::Filtered)"),
        "{rust}"
    );
    client.ok("telemetry_connect", json!({})).await;
    let ping = client
        .ok(
            "telemetry_trigger_action",
            json!({"action_name": "v_invoke_ping"}),
        )
        .await;
    assert_eq!(ping["status"], "FILTERED");
    let other = client
        .ok(
            "telemetry_trigger_action",
            json!({"action_name": "v_toggle_landing_system"}),
        )
        .await;
    assert_eq!(other["status"], "MAP_INACTIVE");
    stop(client).await;

    // fail_trigger.
    let rust = started_with(
        client,
        with(
            json!({"trigger_error_code": "UNAVAILABLE", "trigger_error_message": "made-up outage"}),
        ),
    )
    .await;
    assert!(
        rust.contains(".fail_trigger(Code::Unavailable, \"made-up outage\")"),
        "{rust}"
    );
    client.ok("telemetry_connect", json!({})).await;
    let failed = client
        .err(
            "telemetry_trigger_action",
            json!({"action_name": "v_invoke_ping"}),
        )
        .await;
    assert!(text(&failed, "error").contains("made-up outage"));
    // The mock still counts the call, as the SDK says.
    let seen = client.ok("telemetry_mock_status", json!({})).await;
    assert_eq!(seen["counters"]["trigger_calls"], 1);
    stop(client).await;
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_constants_are_the_clients_own_and_the_table_is_computed_by_its_functions() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    let constants = client
        .ok("telemetry_client_constants", json!({"attempts": 16}))
        .await;

    let millis = |duration: Duration| json!(duration.as_millis() as u64);
    let backoff = &constants["backoff"];
    assert_eq!(backoff["BACKOFF_MIN_ms"], millis(BACKOFF_MIN));
    assert_eq!(backoff["BACKOFF_MAX_ms"], millis(BACKOFF_MAX));
    assert_eq!(backoff["BACKOFF_JITTER"], json!(BACKOFF_JITTER));
    assert_eq!(backoff["LAUNCH_RETRY_CAP_ms"], millis(LAUNCH_RETRY_CAP));
    assert_eq!(
        constants["timeouts_ms"]["AUTH_RETRY_GAP"],
        millis(AUTH_RETRY_GAP)
    );

    let table = backoff["table"].as_array().expect("a table");
    assert_eq!(table.len(), 16);
    let now = tokio::time::Instant::now();
    for (attempt, row) in table.iter().enumerate() {
        let attempt = attempt as u32;
        let base = backoff_base(attempt);
        assert_eq!(row["attempt"], attempt);
        assert_eq!(row["backoff_base_ms"], millis(base));
        // Each delay is a band: the SDK's own random waits fall inside it.
        let inside = |column: &str, drawn: Duration| {
            let band = &row[column];
            let from = band["from"].as_u64().expect("from") as u128;
            let to = band["to"].as_u64().expect("to") as u128;
            let drawn = drawn.as_millis();
            // A millisecond either way for the rounding.
            assert!(
                from <= to && (from.saturating_sub(1)..=to + 1).contains(&drawn),
                "attempt {attempt}: the SDK waited {drawn} ms, outside {column} {band}"
            );
        };
        let base_ms = base.as_millis() as f64;
        assert_eq!(
            row["backoff_delay_ms"]["from"],
            (base_ms * (1.0 - BACKOFF_JITTER)).round() as u64
        );
        assert_eq!(
            row["backoff_delay_ms"]["to"],
            (base_ms * (1.0 + BACKOFF_JITTER)).round() as u64
        );
        assert_eq!(row["retry_delay_ms_outside"], row["backoff_delay_ms"]);
        let window = Some(now + Duration::from_secs(60));
        for _ in 0..20 {
            inside("backoff_delay_ms", backoff_delay(attempt));
            inside("retry_delay_ms_outside", retry_delay(attempt, now, None));
            inside(
                "retry_delay_ms_in_launch_window",
                retry_delay(attempt, now, window),
            );
        }
        // retry_delay: capped while the game is starting.
        let longest_in_window = row["retry_delay_ms_in_launch_window"]["to"]
            .as_u64()
            .expect("a number");
        assert!(Duration::from_millis(longest_in_window) <= LAUNCH_RETRY_CAP);
    }
    assert_eq!(table[0]["backoff_base_ms"], millis(BACKOFF_MIN));
    assert_eq!(table[15]["backoff_base_ms"], millis(BACKOFF_MAX));

    // Every status of the SDK's ConnectionStatus, by its name in the code.
    let statuses: Vec<&str> = constants["connection_statuses"]
        .as_object()
        .expect("statuses")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        statuses,
        [
            "Disconnected { last_error }",
            "Connecting",
            "Connected",
            "Stale",
            "Unauthenticated"
        ]
    );
    assert!(text(&constants["connection_statuses"], "Stale").contains("never sets it"));

    // Every variant of the SDK's ClientError, with the text the SDK itself shows.
    let errors = constants["client_errors"].as_object().expect("errors");
    let names: Vec<&str> = errors.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "InvalidEndpoint { addr, source }",
            "Connect { addr, timeout, source }",
            "Unauthenticated",
            "Rpc(status)",
            "MalformedFrame { message }"
        ]
    );
    assert_eq!(
        errors["Unauthenticated"]["text"],
        ClientError::Unauthenticated.to_string()
    );
    assert_eq!(
        errors["Rpc(status)"]["text_example"],
        ClientError::Rpc(tonic::Status::unavailable("example")).to_string()
    );
    assert_eq!(
        errors["MalformedFrame { message }"]["text_example"],
        ClientError::MalformedFrame {
            message: "invalid varint".to_owned()
        }
        .to_string()
    );
    // The invalid endpoint is a real error of the SDK's connect, not a text written here.
    let invalid = text(&errors["InvalidEndpoint { addr, source }"], "text_example");
    assert!(invalid.contains("[not an address"), "{invalid}");
    assert!(
        invalid.contains("is not a usable telemetry endpoint"),
        "{invalid}"
    );

    assert_eq!(
        constants["passphrase"]["errors"]["TooLong"],
        PassphraseError::TooLong.to_string()
    );
    assert_eq!(
        constants["passphrase"]["errors"]["NotPrintableAscii"],
        PassphraseError::NotPrintableAscii.to_string()
    );
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_dial_carries_the_launch_window_and_the_wait_after_a_refusal() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client
        .ok("telemetry_mock_start", json!({"passphrase": "made-up-one"}))
        .await;

    // fast_until: while the game is starting, the SDK retries at most every two seconds.
    let fast = client
        .ok("telemetry_connect", json!({"fast_retry_seconds": 30}))
        .await;
    assert_eq!(fast["status"], "connected");
    assert!(text(&fast, "fast_retry").contains("30"), "{fast}");
    assert!(text(&fast, "fast_retry").contains("fast_until"), "{fast}");
    client.ok("telemetry_disconnect", json!({})).await;
    let plain = client.ok("telemetry_connect", json!({})).await;
    assert!(plain["fast_retry"].is_null(), "{plain}");
    client.ok("telemetry_disconnect", json!({})).await;

    // after_rejection: after a refusal, the next dial to that address waits the SDK's
    // AUTH_RETRY_GAP before its first call, because the game throttles for a second.
    let refused = client
        .ok("telemetry_connect", json!({"passphrase": "wrong-one"}))
        .await;
    assert_eq!(refused["status"], "unauthenticated");
    assert!(
        refused["after_rejection"].is_null(),
        "the first dial does not wait"
    );
    client.ok("telemetry_disconnect", json!({})).await;
    let started = tokio::time::Instant::now();
    let next = client
        .ok("telemetry_connect", json!({"wait_ms": 5000}))
        .await;
    assert_eq!(next["status"], "connected");
    assert!(text(&next, "after_rejection").contains("one second"));
    assert!(
        started.elapsed() >= AUTH_RETRY_GAP - Duration::from_millis(50),
        "the dial went out after {:?}",
        started.elapsed()
    );
    // Accepted: the next dial does not wait any more.
    client.ok("telemetry_disconnect", json!({})).await;
    let later = client.ok("telemetry_connect", json!({})).await;
    assert!(later["after_rejection"].is_null(), "{later}");

    // The task behind the connection: running while connected; aborted by disconnect,
    // after which the SDK's status channel still holds its last value.
    let status = client.ok("telemetry_status", json!({})).await;
    assert!(status["task"].is_null(), "the task runs: {status}");
    let closed = client.ok("telemetry_disconnect", json!({})).await;
    assert_eq!(closed["task_ended"], true);
    assert!(text(&closed, "note").contains("The SDK's task was aborted"));
    assert!(text(&closed, "note").contains("still says \"connected\""));
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_catalog_reads_and_formats_every_field_on_every_surface() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    // One turn of the flight; after its last frame the fake game repeats that frame.
    let flight = sc_blackbox_mcp::telemetry::scenario::frames("flight", 1)
        .expect("the scenario exists")
        .expect("it builds");
    let last = flight.last().expect("frames").clone();
    let last_sequence = last.header.as_ref().expect("a header").sequence;
    client
        .ok(
            "telemetry_mock_start",
            json!({"loops": 1, "interval_ms": 2}),
        )
        .await;
    client.ok("telemetry_connect", json!({})).await;
    for _ in 0..200 {
        let frame = client
            .ok("telemetry_frame", json!({"sections": ["header"]}))
            .await;
        if frame["sequence"] == last_sequence {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    // Every field of the catalog, on each of the SDK's three surfaces: the tool's text
    // is the SDK's `format` of what the SDK's accessor reads from the same frame.
    let mut with_data = 0;
    for (name, surface) in [
        ("key", Surface::Key),
        ("touch", Surface::Touch),
        ("title", Surface::Title),
    ] {
        let read = client
            .ok("telemetry_fields", json!({"surface": name}))
            .await;
        assert_eq!(read["sequence"], last_sequence);
        assert_eq!(read["surface"], name);
        let no_data: Vec<&str> = read["no_data"]
            .as_array()
            .expect("no_data")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        for def in FIELDS {
            match def.read(&last) {
                Some(value) => {
                    assert_eq!(
                        read["fields"][def.id],
                        json!(format(def, value, surface)),
                        "{} on {name}",
                        def.id
                    );
                    with_data += 1;
                }
                None => assert!(no_data.contains(&def.id), "{} has no data", def.id),
            }
        }
        assert_eq!(
            read["fields"].as_object().expect("fields").len() + no_data.len(),
            FIELDS.len()
        );
    }
    assert!(with_data > 150, "the flight fills many fields: {with_data}");

    // A field without data is the SDK's NO_DATA, never zero.
    let absent = FIELDS
        .iter()
        .find(|def| def.read(&last).is_none())
        .expect("a field without data");
    let read = client
        .ok("telemetry_fields", json!({"ids": [absent.id]}))
        .await;
    assert_eq!(
        read["fields"][absent.id],
        json!({"text": NO_DATA, "no_data": true})
    );

    // A sample reports the SDK's `digest`: the text whose change is a change on screen.
    let speed = sc_field_catalog::field("speed").expect("the catalog has it");
    let value = speed.read(&last).expect("the flight has a speed");
    for (name, surface) in [("key", Surface::Key), ("title", Surface::Title)] {
        let sample = client
            .ok(
                "telemetry_sample",
                json!({"ids": ["speed", absent.id], "duration_ms": 200, "interval_ms": 50, "surface": name}),
            )
            .await;
        assert_eq!(
            sample["fields"]["speed"]["changes"],
            json!([[0, digest(speed, value, surface)]]),
            "one text for the whole sample: the frame repeats"
        );
        assert_eq!(
            sample["fields"][absent.id]["changes"],
            json!([[0, NO_DATA]])
        );
    }

    // The catalog itself: every kind and every access the SDK has, with the SDK's counts.
    let kinds = [
        ("scalar", Kind::Scalar),
        ("ratio01", Kind::Ratio01),
        ("gauge", Kind::Gauge),
        ("enum", Kind::Enum),
        ("bool", Kind::Bool),
        ("count", Kind::Count),
    ];
    let mut total = 0;
    for (name, kind) in kinds {
        let found = client
            .ok("telemetry_field_catalog", json!({"kind": name, "limit": 1}))
            .await;
        let expected = FIELDS.iter().filter(|def| def.kind == kind).count();
        assert_eq!(found["matching"], expected, "kind {name}");
        assert!(expected > 0, "the catalog has fields of kind {name}");
        total += expected;
    }
    assert_eq!(total, FIELDS.len(), "the six kinds cover the catalog");
    for name in ["read_only", "toggle", "cycle"] {
        let found = client
            .ok(
                "telemetry_field_catalog",
                json!({"access": name, "limit": 1}),
            )
            .await;
        let expected = FIELDS
            .iter()
            .filter(|def| {
                matches!(
                    (name, def.access),
                    ("read_only", Access::ReadOnly)
                        | ("toggle", Access::Toggle { .. })
                        | ("cycle", Access::Cycle { .. })
                )
            })
            .count();
        assert_eq!(found["matching"], expected, "access {name}");
        assert!(expected > 0);
    }

    // The details of single fields are the catalog's own data: limits, text or number,
    // and the actions of a field that cycles.
    let limited = FIELDS
        .iter()
        .find(|def| def.low.warning.is_some() || def.high.warning.is_some())
        .expect("a field with a warning limit");
    let textual = FIELDS
        .iter()
        .find(|def| def.is_textual())
        .expect("a textual field");
    let cycling = FIELDS
        .iter()
        .find(|def| matches!(def.access, Access::Cycle { .. }))
        .expect("a field that cycles");
    for def in [limited, textual, cycling, speed] {
        let found = client
            .ok(
                "telemetry_field_catalog",
                json!({"query": def.id, "details": true, "limit": 12}),
            )
            .await;
        let details = found["fields"]
            .as_array()
            .expect("fields")
            .iter()
            .find(|field| field["id"] == def.id)
            .unwrap_or_else(|| panic!("{} is not among {found}", def.id));
        assert_eq!(details["is_textual"], def.is_textual(), "{}", def.id);
        assert_eq!(details["label"], def.label);
        assert_eq!(details["unit"], json!(def.unit));
        assert_eq!(details["precision"], json!(def.precision));
        assert_eq!(details["states"].is_array(), def.states().is_some());
        for (key, limits) in [("low_limits", def.low), ("high_limits", def.high)] {
            if limits.is_empty() {
                assert!(details[key].is_null(), "{} {key}", def.id);
            } else {
                assert_eq!(details[key]["warning"], json!(limits.warning), "{}", def.id);
                assert_eq!(details[key]["danger"], json!(limits.danger), "{}", def.id);
                assert_eq!(
                    details[key]["critical"],
                    json!(limits.critical),
                    "{}",
                    def.id
                );
            }
        }
        if let Access::Cycle { forward, back } = def.access {
            assert_eq!(details["access"]["kind"], "cycle");
            assert_eq!(details["access"]["forward"], forward);
            assert_eq!(details["access"]["back"], back);
        }
    }
    harness.shut_down().await;
}

fn contract_frame(sequence: u64, revision: u32, title: Option<&str>) -> TelemetryStreamResponse {
    TelemetryStreamResponse {
        header: Some(FrameHeader {
            sequence,
            ..FrameHeader::default()
        }),
        actor: Some(ActorFrame {
            state: Some(ActorState {
                tracked_contract: Some(ActorContract {
                    revision,
                    details: title.map(|title| ContractDetails {
                        title: title.to_owned(),
                        ..ContractDetails::default()
                    }),
                }),
                ..ActorState::default()
            }),
            ..ActorFrame::default()
        }),
        ..TelemetryStreamResponse::default()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_capture_of_two_streams_forgets_the_contract_between_them() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    // One stream: the details come once, the frames after carry the revision only, and
    // the SDK's latch keeps the details.
    let one = folder.path().join("one.bin");
    let first_stream = [
        contract_frame(10, 3, Some("Made-up delivery")),
        contract_frame(11, 3, None),
    ];
    capture::write_file(&one, &first_stream).expect("written");
    let inspect = client
        .ok(
            "telemetry_capture_inspect",
            json!({"path": one.to_str().unwrap()}),
        )
        .await;
    assert_eq!(inspect["streams"], 1);
    assert_eq!(inspect["contract_revisions"], json!([3]));
    assert_eq!(
        inspect["contract_at_end"],
        json!({"revision": 3, "details_pending": false, "title": "Made-up delivery"})
    );

    // Two recordings in one file, written frame by frame with the SDK's own functions.
    // The second stream announces the same revision, and its details have not come yet:
    // the details of the first stream must not be shown for it.
    let two = folder.path().join("two.bin");
    let mut bytes = Vec::new();
    capture::write(&mut bytes, &first_stream).expect("written");
    capture::write_frame(&mut bytes, &contract_frame(1, 3, None)).expect("written");
    capture::write_frame(&mut bytes, &contract_frame(2, 3, None)).expect("written");
    std::fs::write(&two, &bytes).expect("written");
    assert_eq!(
        capture::read(&mut bytes.as_slice())
            .expect("readable")
            .len(),
        4
    );

    let inspect = client
        .ok(
            "telemetry_capture_inspect",
            json!({"path": two.to_str().unwrap()}),
        )
        .await;
    assert_eq!(inspect["frames"], 4);
    assert_eq!(inspect["streams"], 2);
    assert_eq!(inspect["sequences"], json!([10, 2]));
    assert_eq!(inspect["frames_missing_by_sequence"], 0);
    assert_eq!(
        inspect["contract_at_end"],
        json!({"revision": 3, "details_pending": true, "title": null})
    );

    // No contract at all.
    let none = folder.path().join("none.bin");
    capture::write_file(&none, &sc_telemetry_mock::sample_frames(2)).expect("written");
    let inspect = client
        .ok(
            "telemetry_capture_inspect",
            json!({"path": none.to_str().unwrap()}),
        )
        .await;
    assert!(inspect["contract_at_end"].is_null());
    assert!(
        inspect["streams"].is_null(),
        "sample frames have no header: {inspect}"
    );
    harness.shut_down().await;
}
