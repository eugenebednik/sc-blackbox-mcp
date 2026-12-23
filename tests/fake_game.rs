// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! Every telemetry tool, called through the MCP protocol against the built-in fake game.
//!
//! The fake game is CIG's own mock server from the SDK, so these tests also show that the
//! server uses the SDK's mock, client, field catalog and capture format as they are.

mod common;

use std::time::Duration;

use common::{Client, Harness, Options, ScriptedTerminal};
use sc_blackbox_mcp::cli;
use sc_telemetry_mock::capture;
use serde_json::{json, Value};
use tokio::io::{AsyncRead, AsyncWrite};

fn path_text(path: &std::path::Path) -> String {
    path.to_str().expect("a UTF-8 path").to_owned()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn start_connect_read_and_stop() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    // Nothing runs at first, and the tools say what to do.
    let status = client.ok("telemetry_status", json!({})).await;
    assert_eq!(status["status"], "not_connected");
    let no_mock = client.err("telemetry_connect", json!({})).await;
    assert!(no_mock["next"]
        .as_str()
        .unwrap()
        .contains("telemetry_mock_start"));
    let no_connection = client.err("telemetry_frame", json!({})).await;
    assert!(no_connection["next"]
        .as_str()
        .unwrap()
        .contains("telemetry_connect"));

    // One fake game at a time.
    let started = client.ok("telemetry_mock_start", json!({})).await;
    assert_eq!(started["running"], true);
    assert_eq!(
        started["settings"]["interval_ms"], 50,
        "the real game's default"
    );
    assert_eq!(started["settings"]["frames"], 1200);
    let address = started["address"].as_str().expect("an address").to_owned();
    assert!(
        address.starts_with("127.0.0.1:"),
        "it listens on this computer only"
    );
    let second = client.err("telemetry_mock_start", json!({})).await;
    assert!(second["error"]
        .as_str()
        .unwrap()
        .contains("Only one runs at a time"));

    // A probe finds it without a passphrase.
    let probe = client.ok("telemetry_probe", json!({})).await;
    assert_eq!(probe["address"], address);
    assert_eq!(probe["telemetry_service"], true);
    assert_eq!(probe["needs_passphrase"], false);
    assert_eq!(probe["passphrase_sent"], false);

    // One connection at a time.
    let connected = client.ok("telemetry_connect", json!({})).await;
    assert_eq!(connected["status"], "connected");
    assert_eq!(connected["connected_to"], "mock");
    assert_eq!(connected["address"], address);
    assert_eq!(connected["actions_listed"], 194);
    let again = client.err("telemetry_connect", json!({})).await;
    assert!(again["error"]
        .as_str()
        .unwrap()
        .contains("Only one is open at a time"));

    // The raw frame, with the schema's names. Absent is null, not zero.
    let frame = client.ok("telemetry_frame", json!({"wait_ms": 3000})).await;
    assert_eq!(frame["from"], "mock");
    assert!(frame["sequence"]
        .as_u64()
        .is_some_and(|sequence| sequence >= 1000));
    assert!(
        frame["frame"]["turret"].is_null(),
        "the pilot is not in a turret"
    );
    assert!(frame["sections_absent"]
        .as_array()
        .unwrap()
        .contains(&json!("turret")));
    assert_eq!(frame["frame"]["vehicle"]["state"]["name"], "Mock Runner");
    assert!(frame["reading"].as_str().unwrap().contains("null"));

    // Only the parts asked for.
    let part = client
        .ok(
            "telemetry_frame",
            json!({"sections": ["header", "vehicle.state.flight.instruments"]}),
        )
        .await;
    let keys: Vec<&String> = part["frame"].as_object().expect("frame").keys().collect();
    assert_eq!(keys, ["header", "vehicle.state.flight.instruments"]);
    assert!(part["frame"]["vehicle.state.flight.instruments"]["speed"].is_number());
    let wrong = client
        .err("telemetry_frame", json!({"sections": ["vehicle.nope"]}))
        .await;
    assert!(wrong["next"].as_str().unwrap().contains("state"));

    // The status counts frames.
    let status = client.ok("telemetry_status", json!({})).await;
    assert_eq!(status["status"], "connected");
    assert!(status["frames_received"].as_u64().unwrap() >= 1);
    assert_eq!(status["sessions"], 1);

    // Stopping the fake game cuts the connection, as a game that exits does.
    let stopped = client.ok("telemetry_mock_stop", json!({})).await;
    assert_eq!(stopped["running"], false);
    assert!(stopped["final_counters"]["frames_sent"].as_u64().unwrap() >= 1);
    let mut last = Value::Null;
    for _ in 0..100 {
        last = client.ok("telemetry_status", json!({})).await;
        if last["status"] == "disconnected" && last["error_kind"] != Value::Null {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(last["status"], "disconnected", "{last}");
    let gone = client.err("telemetry_frame", json!({})).await;
    assert!(gone["next"].as_str().unwrap().contains("telemetry_status"));

    let closed = client.ok("telemetry_disconnect", json!({})).await;
    assert_eq!(closed["status"], "not_connected");
    let nothing_to_stop = client.ok("telemetry_mock_stop", json!({})).await;
    assert_eq!(nothing_to_stop["running"], false);
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_connect_sent_together_with_the_start_waits_for_the_fake_game() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    // A client may send both calls in one turn, without waiting for the first answer.
    // The connect even comes first here, so that it surely runs before the start.
    let connect = client
        .start_call("telemetry_connect", json!({"target": "mock"}))
        .await;
    let start = client.start_call("telemetry_mock_start", json!({})).await;
    let connected = client.finish_call(connect).await;
    let started = client.finish_call(start).await;
    assert!(!started.is_error, "{}", started.text);
    assert!(!connected.is_error, "{}", connected.text);
    assert_eq!(connected.json()["status"], "connected");
    assert_eq!(connected.json()["address"], started.json()["address"]);
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn damaged_frames_set_while_a_stream_is_open_apply_to_the_next_stream_and_the_answer_says_so()
{
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client
        .ok("telemetry_mock_start", json!({"interval_ms": 5}))
        .await;
    client.ok("telemetry_connect", json!({})).await;

    // Every message of the flight, so that an open stream could not miss them.
    let every: Vec<u64> = (0..1200).collect();
    let changed = client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"corrupt_frames": every}),
        )
        .await;
    let next = changed["next"].as_str().expect("next");
    assert!(
        next.contains("after_frames and corrupt_frames apply to the next stream"),
        "{next}"
    );

    // The open stream goes on undamaged.
    let sent = changed["counters"]["frames_sent"]
        .as_u64()
        .expect("a count");
    let open = client
        .ok(
            "telemetry_mock_status",
            json!({"wait_for": "frames_sent", "count": sent + 10, "timeout_ms": 5000}),
        )
        .await;
    assert!(open["waited"].as_str().unwrap().starts_with("reached"));
    assert_eq!(open["counters"]["frames_corrupted"], 0, "{open}");

    // The next one is damaged, once it is opened as the answer says.
    assert!(
        next.contains("telemetry_disconnect, then telemetry_connect"),
        "{next}"
    );
    client.ok("telemetry_disconnect", json!({})).await;
    client.ok("telemetry_connect", json!({})).await;
    let mut seen = Value::Null;
    for _ in 0..100 {
        seen = client.ok("telemetry_mock_status", json!({})).await;
        if seen["counters"]["frames_corrupted"] != 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_ne!(seen["counters"]["frames_corrupted"], 0, "{seen}");
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_actions_a_caller_gave_come_back_after_a_list_that_failed_or_hung() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    let own = json!([{"action_name": "my_only_action", "holdable": true}]);

    // The list fails or hangs from the start, or later, and then answers again.
    for broken in ["fail", "hang"] {
        for from_the_start in [true, false] {
            let mut arguments = json!({"actions": own});
            if from_the_start {
                arguments["list_actions"] = json!(broken);
            }
            client.ok("telemetry_mock_start", arguments).await;
            client
                .ok(
                    "telemetry_mock_reconfigure",
                    json!({"list_actions": broken}),
                )
                .await;
            let healed = client
                .ok("telemetry_mock_reconfigure", json!({"list_actions": "ok"}))
                .await;
            assert_eq!(
                healed["settings"]["holdable_actions"],
                json!(["my_only_action"]),
                "{broken}, from the start: {from_the_start}: {healed}"
            );
            assert_eq!(healed["settings"]["actions_listed"], 1);
            client.ok("telemetry_mock_stop", json!({})).await;
        }
    }

    // Actions given while the list fails are the ones it has when it answers again.
    client
        .ok("telemetry_mock_start", json!({"list_actions": "fail"}))
        .await;
    client
        .ok("telemetry_mock_reconfigure", json!({"actions": own}))
        .await;
    client
        .ok("telemetry_mock_reconfigure", json!({"list_actions": "ok"}))
        .await;
    client.ok("telemetry_connect", json!({})).await;
    let listed = client.ok("telemetry_actions", json!({})).await;
    assert_eq!(listed["actions"].as_array().expect("actions").len(), 1);
    assert_eq!(listed["actions"][0]["action_name"], "my_only_action");
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn other_actions_leave_the_way_the_list_answers_as_it_is() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    for (arguments, expected) in [
        (
            json!({
                "list_actions": "ok_then_fail", "list_actions_ok_calls": 5,
                "list_actions_code": "INTERNAL", "list_actions_message": "made-up failure"
            }),
            "ok_then_fail: the first 5 calls succeed, then INTERNAL \"made-up failure\"",
        ),
        (
            json!({
                "list_actions": "fail",
                "list_actions_code": "INTERNAL", "list_actions_message": "made-up failure"
            }),
            "fail: INTERNAL \"made-up failure\"",
        ),
    ] {
        client.ok("telemetry_mock_start", arguments).await;
        let changed = client
            .ok(
                "telemetry_mock_reconfigure",
                json!({"actions": [{"action_name": "my_only_action"}]}),
            )
            .await;
        assert_eq!(changed["settings"]["list_actions"], expected);
        client.ok("telemetry_mock_stop", json!({})).await;
    }
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_made_up_passphrase_with_blanks_around_it_is_the_one_a_client_sends() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client
        .ok(
            "telemetry_mock_start",
            json!({"passphrase": " test-passphrase "}),
        )
        .await;
    let connected = client.ok("telemetry_connect", json!({})).await;
    assert_eq!(connected["status"], "connected", "{connected}");
    client.ok("telemetry_disconnect", json!({})).await;

    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"passphrase": "another-test-passphrase\n"}),
        )
        .await;
    let connected = client.ok("telemetry_connect", json!({})).await;
    assert_eq!(connected["status"], "connected", "{connected}");
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_argument_that_would_do_nothing_is_refused_and_the_answer_says_what_it_needs() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    let scenarios = "frames \"flight\", \"on_foot\" or \"all_readings\"";
    let cases = [
        (
            json!({"frames": "sdk_sample", "loops": 3}),
            "loops",
            scenarios,
        ),
        (
            json!({"sample_count": 100}),
            "sample_count",
            "frames \"sdk_sample\"",
        ),
        (
            json!({"frames": "flight", "capture_path": "/made-up/x.bin"}),
            "capture_path",
            "frames \"capture\"",
        ),
        (
            json!({"frames": "none", "frames_json": "[{}]"}),
            "frames_json",
            "frames \"json\"",
        ),
        // The file alone chooses "capture": then the frames given as text do nothing.
        (
            json!({"capture_path": "/made-up/x.bin", "frames_json": "[{}]"}),
            "frames_json",
            "frames \"json\"",
        ),
        (
            json!({"list_actions": "fail", "list_actions_ok_calls": 3}),
            "list_actions_ok_calls",
            "list_actions \"ok_then_fail\"",
        ),
    ];
    for (arguments, name, needs) in &cases {
        let refused = client.err("telemetry_mock_start", arguments.clone()).await;
        assert_eq!(
            refused["error"],
            format!("{name} needs {needs}."),
            "{arguments}"
        );
        let next = refused["next"].as_str().expect("next");
        assert!(
            next.ends_with(&format!(", or leave {name} out.")),
            "{arguments}: {next}"
        );
    }
    // A message for an error that the same call takes away.
    let refused = client
        .err(
            "telemetry_mock_start",
            json!({"trigger_error_code": "OK", "trigger_error_message": "made-up"}),
        )
        .await;
    assert!(
        refused["error"]
            .as_str()
            .unwrap()
            .contains("needs an error"),
        "{refused}"
    );
    // OK is no error: a stream that ends with it is "end_stream", a list "ok".
    for arguments in [
        json!({"after_frames": "abort", "abort_code": "OK"}),
        json!({"list_actions": "fail", "list_actions_code": "OK"}),
    ] {
        let refused = client.err("telemetry_mock_start", arguments.clone()).await;
        assert!(
            refused["error"].as_str().unwrap().contains("\"OK\""),
            "{arguments}: {refused}"
        );
        assert!(
            refused["next"].as_str().unwrap().contains("UNAVAILABLE"),
            "{arguments}: {refused}"
        );
    }
    let status = client.ok("telemetry_mock_status", json!({})).await;
    assert_eq!(status["running"], false, "none of them started: {status}");

    // The same for a fake game that runs, where no frames are named.
    client.ok("telemetry_mock_start", json!({})).await;
    let before = client.ok("telemetry_mock_status", json!({})).await;
    for arguments in [json!({"loops": 3}), json!({"sample_count": 77})] {
        let refused = client
            .err("telemetry_mock_reconfigure", arguments.clone())
            .await;
        assert!(
            refused["error"].as_str().unwrap().contains("needs frames"),
            "{arguments}: {refused}"
        );
    }
    let after = client.ok("telemetry_mock_status", json!({})).await;
    assert_eq!(before["settings"], after["settings"]);

    // A call that sets nothing says so, and does not promise a change.
    for arguments in [json!({}), json!({"loops": 20, "capture_path": ""})] {
        let same = client
            .ok("telemetry_mock_reconfigure", arguments.clone())
            .await;
        assert!(
            same["next"]
                .as_str()
                .unwrap()
                .starts_with("Nothing changed"),
            "{arguments}: {same}"
        );
        assert_eq!(before["settings"], same["settings"]);
    }
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_call_that_fills_in_every_argument_is_the_call_without_them() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    let plain = client.ok("telemetry_mock_start", json!({})).await;
    client.ok("telemetry_mock_stop", json!({})).await;

    // Some clients send every argument of a tool: with its default, or with an empty text
    // or null for the ones they leave out.
    let defaults = json!({
        "frames": "flight", "loops": 20, "sample_count": 10, "capture_path": "",
        "frames_json": "", "interval_ms": 50, "after_frames": "freeze",
        "abort_code": "UNAVAILABLE", "abort_message": "", "corrupt_frames": [],
        "passphrase": "", "actions": null, "list_actions": "ok", "list_actions_ok_calls": 1,
        "list_actions_code": "UNAVAILABLE", "list_actions_message": "", "trigger_status": "OK",
        "trigger_status_for": [], "trigger_error_code": "OK", "trigger_error_message": ""
    });
    let blanks = json!({
        "frames": "", "loops": null, "sample_count": null, "capture_path": " ",
        "frames_json": " ", "interval_ms": null, "after_frames": "", "abort_code": "",
        "abort_message": " ", "corrupt_frames": null, "passphrase": " ", "actions": null,
        "list_actions": "", "list_actions_ok_calls": null, "list_actions_code": "",
        "list_actions_message": " ", "trigger_status": "", "trigger_status_for": null,
        "trigger_error_code": "", "trigger_error_message": " "
    });
    let tools = client.tools().await;
    let schema = tools
        .iter()
        .find(|tool| tool["name"] == "telemetry_mock_start")
        .expect("the tool")["inputSchema"]["properties"]
        .as_object()
        .expect("the arguments")
        .clone();
    for filled in [defaults, blanks] {
        for name in schema.keys() {
            assert!(filled.get(name).is_some(), "add {name} to this test");
        }
        let started = client.ok("telemetry_mock_start", filled.clone()).await;
        assert_eq!(started["settings"], plain["settings"], "{filled}");
        assert_eq!(started["frames_from"], plain["frames_from"], "{filled}");
        // On a fake game that runs, the same call is taken as well.
        let same = client.ok("telemetry_mock_reconfigure", filled).await;
        assert_eq!(same["settings"], plain["settings"]);
        client.ok("telemetry_mock_stop", json!({})).await;
    }
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_fake_game_that_is_stopped_during_a_wait_is_not_said_to_run() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client.ok("telemetry_mock_start", json!({})).await;
    let sent = std::time::Instant::now();
    let waiting = client
        .start_call(
            "telemetry_mock_status",
            json!({"wait_for": "trigger_calls", "count": 5, "timeout_ms": 10_000}),
        )
        .await;
    // Long enough for the wait to begin.
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let stopped = client.ok("telemetry_mock_stop", json!({})).await;
    assert_eq!(stopped["running"], false);

    let answer = client.finish_call(waiting).await.json();
    assert_eq!(answer["running"], false, "{answer}");
    let waited = answer["waited"].as_str().expect("waited");
    assert!(waited.contains("stopped during the wait"), "{waited}");
    assert!(answer["next"]
        .as_str()
        .unwrap()
        .contains("telemetry_mock_start"));
    assert!(answer["address"].is_null(), "that port is closed: {answer}");
    assert!(
        sent.elapsed() < std::time::Duration::from_secs(8),
        "the wait ends when the fake game does"
    );
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn all_readings_gives_every_catalog_field_data_and_the_start_says_so() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    let flight = client.ok("telemetry_mock_start", json!({})).await;
    let hint = "use frames \"all_readings\"";
    assert!(flight["next"].as_str().expect("next").contains(hint));
    client.ok("telemetry_mock_stop", json!({})).await;

    let card = client
        .ok("telemetry_mock_start", json!({"frames": "all_readings"}))
        .await;
    assert!(!card["next"].as_str().expect("next").contains(hint));
    client
        .ok("telemetry_connect", json!({"target": "mock"}))
        .await;
    let fields = client.ok("telemetry_fields", json!({})).await;
    assert_eq!(
        fields["fields"].as_object().expect("fields").len(),
        sc_field_catalog::FIELDS.len(),
        "{fields}"
    );
    assert!(
        fields["no_data"].as_array().is_none_or(Vec::is_empty),
        "{fields}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_field_catalog_reads_and_formats_what_the_frames_carry() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    // The catalog needs no connection.
    let gear = client
        .ok("telemetry_field_catalog", json!({"query": "gear"}))
        .await;
    assert_eq!(gear["catalog_fields"], 138);
    assert_eq!(gear["matching"], 1);
    let field = &gear["fields"][0];
    assert_eq!(field["id"], "gear");
    assert_eq!(field["access"]["kind"], "toggle");
    assert_eq!(field["access"]["action"], "v_toggle_landing_system");
    // Each state with what the SDK's own `format` shows for it.
    let def = sc_field_catalog::field("gear").expect("the catalog has it");
    let states = def.states().expect("an enum field");
    let deployed = sc_field_catalog::Value::enum_at(states, 3);
    assert_eq!(
        field["states"][3],
        json!({
            "ordinal": 3,
            "name": "DEPLOYED",
            "shown": sc_field_catalog::format(def, deployed, sc_field_catalog::Surface::Title),
        })
    );
    assert_ne!(field["states"][3]["shown"], sc_field_catalog::NO_DATA);

    let toggles = client
        .ok(
            "telemetry_field_catalog",
            json!({"access": "toggle", "limit": 3}),
        )
        .await;
    assert_eq!(toggles["shown"], 3);
    assert!(toggles["matching"].as_u64().unwrap() > 3);
    assert!(toggles["next"].as_str().unwrap().contains("are shown"));
    let ratios = client
        .ok(
            "telemetry_field_catalog",
            json!({"kind": "ratio01", "limit": 200}),
        )
        .await;
    assert!(ratios["matching"].as_u64().unwrap() >= 1);

    // One frame only, so that every value is known: the first frame of the flight.
    client
        .ok(
            "telemetry_mock_start",
            json!({"loops": 1, "interval_ms": 5, "frames": "flight"}),
        )
        .await;
    client.ok("telemetry_connect", json!({})).await;
    // The stream reaches its last frame and repeats it.
    let mut last_frame = Value::Null;
    for _ in 0..200 {
        last_frame = client
            .ok("telemetry_frame", json!({"sections": ["header"]}))
            .await;
        if last_frame["sequence"] == 1059 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(last_frame["sequence"], 1059, "the last frame of the flight");

    let read = client
        .ok(
            "telemetry_fields",
            json!({"ids": ["gear", "alt", "qt_state", "veh_name", "speed", "h2_fuel"]}),
        )
        .await;
    assert_eq!(read["sequence"], 1059);
    assert_eq!(read["fields"]["gear"]["text"], "RETRACTED");
    assert_eq!(read["fields"]["gear"]["value"]["name"], "RETRACTED");
    assert_eq!(read["fields"]["veh_name"]["text"], "Mock Runner");
    assert_eq!(read["fields"]["qt_state"]["text"], "TRAVELING");
    // Away from the planet the altitude is absent. That is shown as no data, never as zero.
    assert_eq!(read["fields"]["alt"]["text"], "—");
    assert_eq!(read["fields"]["alt"]["no_data"], true);
    assert!(read["fields"]["alt"]["value"].is_null());
    assert_eq!(read["fields"]["speed"]["unit"], "km/h");
    // The value is in the unit beside it, as the text is. raw is the frame's own number,
    // for a field the catalog scales: speed comes in metres per second, fuel from 0 to 1.
    for (id, scale) in [("speed", 3.6), ("h2_fuel", 100.0)] {
        let entry = &read["fields"][id];
        let value = entry["value"].as_f64().expect("a number");
        let raw = entry["raw"].as_f64().expect("the frame's number");
        assert!((value - raw * scale).abs() < 1e-6, "{id}: {entry}");
        let shown: f64 = entry["text"]
            .as_str()
            .expect("text")
            .trim_end_matches(|c: char| !c.is_ascii_digit())
            .parse()
            .expect("the text starts with the number");
        assert!((shown - value).abs() <= 0.5, "{id}: {entry}");
    }
    assert!(
        read["fields"]["gear"].get("raw").is_none(),
        "no raw for a field the catalog does not scale"
    );

    // The other surfaces format the same value differently.
    let on_a_key = client
        .ok(
            "telemetry_fields",
            json!({"ids": ["speed"], "surface": "key"}),
        )
        .await;
    assert_eq!(on_a_key["surface"], "key");
    assert_ne!(
        on_a_key["fields"]["speed"]["text"],
        read["fields"]["speed"]["text"]
    );

    // With no ids: every field that has data, and the ones that have none.
    let all = client.ok("telemetry_fields", json!({})).await;
    let with_data = all["fields"].as_object().expect("fields").len();
    let without = all["no_data"].as_array().expect("no_data").len();
    assert_eq!(
        with_data + without,
        138,
        "every catalog field is accounted for"
    );
    assert!(all["no_data"].as_array().unwrap().contains(&json!("alt")));

    // A wrong id comes with the close ones; nothing but wrong ids is a failure.
    let typo = client
        .ok("telemetry_fields", json!({"ids": ["speed", "altt"]}))
        .await;
    assert_eq!(typo["unknown_ids"]["altt"], json!(["alt"]));
    let all_wrong = client
        .err("telemetry_fields", json!({"ids": ["nope1"]}))
        .await;
    assert!(all_wrong["next"]
        .as_str()
        .unwrap()
        .contains("telemetry_field_catalog"));
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn samples_events_and_the_contract_follow_the_stream() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client
        .ok(
            "telemetry_mock_start",
            json!({"interval_ms": 10, "loops": 3}),
        )
        .await;
    client.ok("telemetry_connect", json!({})).await;

    // A sample over time: the speed rises during the flight.
    let sample = client
        .ok(
            "telemetry_sample",
            json!({"ids": ["speed", "gear"], "duration_ms": 700, "interval_ms": 50}),
        )
        .await;
    assert!(sample["samples"].as_u64().unwrap() >= 10);
    let speed = &sample["fields"]["speed"];
    assert!(speed["changes"].as_array().unwrap().len() >= 2, "{speed}");
    assert!(speed["max"].as_f64().unwrap() > speed["min"].as_f64().unwrap());
    assert_eq!(
        speed["changes"][0][0], 0,
        "the first entry is the text at the start"
    );
    let too_long = client
        .err(
            "telemetry_sample",
            json!({"ids": ["speed"], "duration_ms": 10_001}),
        )
        .await;
    assert!(too_long["error"].as_str().unwrap().contains("10000"));

    // The events, in order, each once. The log reads the SDK's channels, which keep only the
    // newest value, so on a busy machine the first turns of the flight can pass unseen:
    // wait for an event while the flight plays, for at most 3 seconds.
    let is_game_event = |event: &Value| {
        event["type"]
            .as_str()
            .is_some_and(|kind| kind.starts_with("GAME_EVENT_TYPE_"))
    };
    let mut events = client.ok("telemetry_events", json!({})).await;
    for _ in 0..150 {
        if events["events"]
            .as_array()
            .expect("events")
            .iter()
            .any(is_game_event)
        {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        events = client.ok("telemetry_events", json!({})).await;
    }
    let list = events["events"].as_array().expect("events");
    let kinds: Vec<String> = list
        .iter()
        .map(|event| {
            event["type"]
                .as_str()
                .or(event["status"].as_str())
                .expect("a type or a status")
                .to_owned()
        })
        .collect();
    // The log reads the SDK's channels, which keep only the newest value: on a busy
    // machine an entry can be missing, but what is there is in the order it happened.
    // The flight plays three times, and each turn starts with a spawn and a seat.
    let mut order = vec!["disconnected", "connecting", "connected"];
    for _ in 0..3 {
        order.extend([
            "GAME_EVENT_TYPE_ACTOR_SPAWN",
            "GAME_EVENT_TYPE_ACTOR_ENTER_SEAT",
        ]);
    }
    let mut rest = order.iter();
    assert!(
        kinds.iter().all(|seen| rest.any(|known| known == seen)),
        "{kinds:?}"
    );
    assert!(kinds.iter().any(|kind| kind == "connected"), "{kinds:?}");
    assert!(
        kinds
            .iter()
            .any(|kind| kind.starts_with("GAME_EVENT_TYPE_")),
        "{kinds:?}"
    );
    let ids: Vec<u64> = list
        .iter()
        .map(|event| event["id"].as_u64().unwrap())
        .collect();
    assert!(
        ids.windows(2).all(|pair| pair[1] == pair[0] + 1),
        "ids rise by one"
    );
    // A page of one entry says how many more wait, and where the next page starts.
    let page = client.ok("telemetry_events", json!({"limit": 1})).await;
    let first = page["events"][0]["id"].as_u64().expect("an id");
    let next = page["next"].as_str().expect("next");
    assert!(
        next.ends_with(&format!(
            " more are waiting: call telemetry_events with since {first}."
        )),
        "{next}"
    );
    let latest = events["latest_id"].as_u64().expect("latest_id");
    let newer = client
        .ok("telemetry_events", json!({"since": latest}))
        .await;
    assert!(newer["events"]
        .as_array()
        .unwrap()
        .iter()
        .all(|event| event["id"].as_u64().unwrap() > latest));

    // The contract's details come once per revision; the latch keeps them.
    let mut contract = Value::Null;
    for _ in 0..200 {
        contract = client.ok("telemetry_contract", json!({})).await;
        if contract["revision"] == 2 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(contract["tracked"], true);
    assert_eq!(contract["revision"], 2);
    assert_eq!(contract["details_revision"], 2);
    assert_eq!(contract["pending"], false);
    assert_eq!(contract["details"]["title"], "Mock Delivery");
    // A frame carries the revision; only the first frame of a revision carries the
    // details. That is why a client needs the latch.
    let frame = client
        .ok(
            "telemetry_frame",
            json!({"sections": ["actor.state.tracked_contract"]}),
        )
        .await;
    let in_frame = &frame["frame"]["actor.state.tracked_contract"];
    let place_in_flight = (frame["sequence"].as_u64().expect("sequence") - 1000) % 60;
    if place_in_flight > 52 {
        assert_eq!(in_frame["revision"], 2, "{frame}");
        assert!(in_frame["details"].is_null(), "{frame}");
    }
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_sample_lists_the_first_60_changes_and_counts_the_ones_after() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    // A heart rate that is another one in every frame, for 15 seconds.
    let rising: Vec<Value> = (0..1500)
        .map(|index| {
            json!({
                "header": {"sequence": index + 1},
                "actor": {"vitals": {"heart_rate": 60 + index}}
            })
        })
        .collect();
    client
        .ok(
            "telemetry_mock_start",
            json!({"frames": "json", "frames_json": json!(rising).to_string(), "interval_ms": 10}),
        )
        .await;
    client.ok("telemetry_connect", json!({})).await;

    // A short sample lists every change, and says nothing of any left out.
    let short = client
        .ok(
            "telemetry_sample",
            json!({"ids": ["heart_rate"], "duration_ms": 200, "interval_ms": 20}),
        )
        .await;
    let heart_rate = &short["fields"]["heart_rate"];
    assert!(heart_rate["changes"].as_array().unwrap().len() >= 2);
    assert!(heart_rate["changes_left_out"].is_null(), "{short}");
    assert!(
        !short["reading"].as_str().unwrap().contains("left_out"),
        "{short}"
    );

    // A long one stops listing at 60. It says how many came after, so that nobody takes
    // the last one listed for the moment the value froze.
    let long = client
        .ok(
            "telemetry_sample",
            json!({"ids": ["heart_rate", "speed"], "duration_ms": 8000, "interval_ms": 20}),
        )
        .await;
    let heart_rate = &long["fields"]["heart_rate"];
    assert_eq!(heart_rate["changes"].as_array().unwrap().len(), 60);
    let left_out = heart_rate["changes_left_out"].as_u64().unwrap_or(0);
    assert!(left_out > 0, "{long}");
    assert!(60 + left_out <= long["samples"].as_u64().unwrap(), "{long}");
    assert!(
        long["reading"]
            .as_str()
            .unwrap()
            .contains("changes_left_out counts"),
        "{long}"
    );
    // A field beside it that did not change has nothing left out.
    assert_eq!(long["fields"]["speed"]["changes"], json!([[0, "\u{2014}"]]));
    assert!(long["fields"]["speed"]["changes_left_out"].is_null());
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_sample_ends_on_time_although_its_next_reading_is_due_later() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client.ok("telemetry_mock_start", json!({})).await;
    client.ok("telemetry_connect", json!({})).await;
    let started = std::time::Instant::now();
    let sample = client
        .ok(
            "telemetry_sample",
            json!({"ids": ["speed"], "duration_ms": 100, "interval_ms": 5000}),
        )
        .await;
    let took = started.elapsed();
    assert_eq!(sample["samples"], 1, "{sample}");
    // The second reading would be due after 5 seconds.
    assert!(took < std::time::Duration::from_secs(3), "it took {took:?}");
    harness.shut_down().await;
}

/// The log of a fake game with one frame, once the frame's events and the open connection
/// are both in it. Nothing is logged after that.
async fn events_when_all_are_logged<R, W>(client: &mut Client<R, W>) -> Value
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let mut log = Value::Null;
    for _ in 0..250 {
        log = client.ok("telemetry_events", json!({})).await;
        let entries = log["events"].as_array().expect("events");
        if entries.iter().any(|entry| entry["kind"] == "game_event")
            && entries.iter().any(|entry| entry["status"] == "connected")
        {
            return log;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("the frame's events or the connection were not logged: {log}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_event_id_of_an_earlier_connection_hides_nothing_of_the_new_one() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    let with_events = |count: usize| {
        json!([{
            "header": {"sequence": 1},
            "events": {"events": vec![json!({"type": "GAME_EVENT_TYPE_ACTOR_SPAWN"}); count]}
        }])
        .to_string()
    };
    client
        .ok(
            "telemetry_mock_start",
            json!({"frames": "json", "frames_json": with_events(12), "interval_ms": 10}),
        )
        .await;
    client.ok("telemetry_connect", json!({})).await;
    let before = events_when_all_are_logged(client).await;
    let seen = before["latest_id"].as_u64().expect("latest_id");
    assert!(seen >= 12, "{before}");

    // A new connection has a log of its own, with fewer entries than the last one had.
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"frames": "json", "frames_json": with_events(1)}),
        )
        .await;
    client.ok("telemetry_disconnect", json!({})).await;
    client.ok("telemetry_connect", json!({})).await;
    let all = events_when_all_are_logged(client).await;
    let ids = |answer: &Value| -> Vec<u64> {
        answer["events"]
            .as_array()
            .expect("events")
            .iter()
            .map(|event| event["id"].as_u64().expect("an id"))
            .collect()
    };
    assert!(all["latest_id"].as_u64().unwrap() < seen, "{all}");

    // The id from before, and the largest number there is: both are above every id here.
    for since in [seen, u64::MAX] {
        let answer = client.ok("telemetry_events", json!({"since": since})).await;
        assert_eq!(ids(&answer), ids(&all), "{answer}");
        let next = answer["next"].as_str().expect("next");
        assert!(next.contains("start at 1 again"), "{next}");
        assert!(!next.contains("are gone"), "{next}");
    }
    // The newest id of this connection is no such id: there is nothing new, and no note.
    let latest = &all["latest_id"];
    let nothing_new = client
        .ok("telemetry_events", json!({"since": latest}))
        .await;
    assert_eq!(ids(&nothing_new), Vec::<u64>::new(), "{nothing_new}");
    assert_eq!(
        nothing_new["next"],
        format!("Call telemetry_events with since {latest} later for what comes after.")
    );
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_reading_tools_say_which_id_or_query_is_wrong_and_what_comes_close() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    // The catalog needs no connection. A query that matches nothing repeats the filters.
    let none = client
        .err(
            "telemetry_field_catalog",
            json!({"query": "zzzq", "kind": "gauge", "access": "toggle"}),
        )
        .await;
    assert_eq!(
        none["error"],
        "No field of the catalog matches (query \"zzzq\", kind gauge, access toggle)."
    );
    assert!(none["next"]
        .as_str()
        .unwrap()
        .contains("fewer or shorter words"));

    client
        .ok("telemetry_mock_start", json!({"interval_ms": 10}))
        .await;
    client.ok("telemetry_connect", json!({})).await;

    // A wrong id names the ids that come close.
    let wrong = client
        .err("telemetry_sample", json!({"ids": ["speed", "altitude"]}))
        .await;
    assert_eq!(wrong["error"], "The field catalog has no id altitude.");
    assert_eq!(
        wrong["next"],
        "Close ids are altitude: alt. Find others with telemetry_field_catalog."
    );
    let far = client
        .err("telemetry_fields", json!({"ids": ["zzzq"]}))
        .await;
    assert_eq!(
        far["next"],
        "Find ids with telemetry_field_catalog and a query word."
    );

    // A sample needs one id at least, and takes at most 20.
    let empty = client.err("telemetry_sample", json!({"ids": [" "]})).await;
    assert_eq!(
        empty["error"],
        "telemetry_sample needs at least one field id."
    );
    let many: Vec<&str> = sc_field_catalog::FIELDS
        .iter()
        .take(21)
        .map(|def| def.id)
        .collect();
    let too_many = client.err("telemetry_sample", json!({"ids": many})).await;
    assert_eq!(
        too_many["error"],
        "telemetry_sample takes at most 20 ids; 21 were given."
    );
    // An id given twice counts once.
    let twice = client
        .ok(
            "telemetry_sample",
            json!({"ids": ["speed", "speed"], "duration_ms": 100, "interval_ms": 50}),
        )
        .await;
    assert_eq!(
        twice["fields"].as_object().expect("fields").len(),
        1,
        "{twice}"
    );
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn actions_are_listed_and_triggered_and_the_fake_game_counts_them() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client.ok("telemetry_mock_start", json!({})).await;
    client.ok("telemetry_connect", json!({})).await;

    let actions = client.ok("telemetry_actions", json!({})).await;
    assert_eq!(actions["total"], 194);
    // The first 100 are shown. The categories count them all, so nothing is hidden.
    assert_eq!(actions["shown"], 100);
    let counts = actions["categories"].as_object().expect("the categories");
    assert_eq!(counts["spaceship_weapons"], 21);
    assert_eq!(counts.values().filter_map(Value::as_u64).sum::<u64>(), 194);
    let all = client.ok("telemetry_actions", json!({"limit": 2000})).await;
    let held: Vec<&str> = all["actions"]
        .as_array()
        .expect("actions")
        .iter()
        .filter(|action| action["holdable"] == true)
        .filter_map(|action| action["action_name"].as_str())
        .collect();
    assert_eq!(held.len(), 7, "{held:?}");
    assert!(actions["source"]
        .as_str()
        .unwrap()
        .contains("fetched when the session opened"));
    assert!(actions["note"]
        .as_str()
        .unwrap()
        .contains("never hard-code"));
    let ping = client
        .ok(
            "telemetry_actions",
            json!({"refresh": true, "query": "ping"}),
        )
        .await;
    assert!(ping["source"].as_str().unwrap().contains("just now"));
    assert_eq!(
        ping["actions"],
        json!([{"action_name": "v_invoke_ping", "category": "spaceship_radar", "holdable": true}])
    );
    let gear = client
        .ok("telemetry_actions", json!({"query": "landing_system"}))
        .await;
    assert_eq!(
        gear["actions"][0]["changes_catalog_fields"],
        json!(["gear"])
    );

    // A press through the SDK client's function, a hold through the generated client.
    let press = client
        .ok(
            "telemetry_trigger_action",
            json!({"action_name": "v_toggle_landing_system"}),
        )
        .await;
    assert_eq!(press["status"], "OK");
    assert_eq!(press["sent_to"], "mock");
    assert!(press["hold_ms"].is_null());
    assert!(press["note"].as_str().unwrap().contains("fired nothing"));
    let hold = client
        .ok(
            "telemetry_trigger_action",
            json!({"action_name": "v_invoke_ping", "hold_ms": 750, "via": "generated_client"}),
        )
        .await;
    assert_eq!(hold["status_number"], 1);
    assert_eq!(hold["hold_ms"], 750);
    assert!(
        hold["message"].is_string(),
        "the generated client returns the message too"
    );

    // The fake game saw exactly these two, with the hold.
    let seen = client
        .ok(
            "telemetry_mock_status",
            json!({"wait_for": "trigger_calls", "count": 2, "timeout_ms": 3000}),
        )
        .await;
    assert!(seen["waited"].as_str().unwrap().starts_with("reached"));
    assert_eq!(seen["counters"]["trigger_calls"], 2);
    assert_eq!(
        seen["counters"]["last_triggers"],
        json!([
            {"action_name": "v_toggle_landing_system", "hold_ms": null},
            {"action_name": "v_invoke_ping", "hold_ms": 750}
        ])
    );
    assert!(seen["counters"]["list_actions_calls"].as_u64().unwrap() >= 2);

    // A wait that cannot be met says so and does not hang.
    let not_reached = client
        .ok(
            "telemetry_mock_status",
            json!({"wait_for": "trigger_calls", "count": 5, "timeout_ms": 200}),
        )
        .await;
    assert!(not_reached["waited"]
        .as_str()
        .unwrap()
        .starts_with("not reached"));

    // The game clamps a hold to ten seconds: more is refused before anything is sent.
    let too_long = client
        .err(
            "telemetry_trigger_action",
            json!({"action_name": "v_invoke_ping", "hold_ms": 10_001}),
        )
        .await;
    assert!(too_long["error"]
        .as_str()
        .unwrap()
        .contains("Nothing was sent"));
    let seen = client.ok("telemetry_mock_status", json!({})).await;
    assert_eq!(seen["counters"]["trigger_calls"], 2);
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_capture_is_written_inspected_read_back_and_replayed() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let recorded = path_text(&folder.path().join("recorded.bin"));
    let replayed = path_text(&folder.path().join("replayed.bin"));
    let fixture = path_text(&folder.path().join("fixture.bin"));

    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client
        .ok("telemetry_mock_start", json!({"interval_ms": 5}))
        .await;
    client.ok("telemetry_connect", json!({})).await;

    // Record 12 frames of the flight.
    let record = client
        .ok(
            "telemetry_capture_record",
            json!({"path": recorded, "frames": 12}),
        )
        .await;
    assert_eq!(record["frames"], 12);
    assert_eq!(record["sequences"], json!([1000, 1011]));
    assert!(record["privacy"]
        .as_str()
        .unwrap()
        .contains("stay on this PC"));
    // The file is the SDK's capture format: the SDK reads it.
    let frames = capture::read_file(&recorded).expect("the SDK reads the capture");
    assert_eq!(frames.len(), 12);
    assert_eq!(frames[0].header.as_ref().expect("header").sequence, 1000);

    // Nothing is overwritten unless asked, and a path must be absolute.
    let exists = client
        .err(
            "telemetry_capture_record",
            json!({"path": recorded, "frames": 1}),
        )
        .await;
    assert!(exists["next"].as_str().unwrap().contains("overwrite"));
    assert_eq!(
        capture::read_file(&recorded).expect("still there").len(),
        12
    );
    let relative = client
        .err("telemetry_capture_record", json!({"path": "capture.bin"}))
        .await;
    assert!(relative["error"].as_str().unwrap().contains("not absolute"));

    // Inspect it.
    let inspect = client
        .ok("telemetry_capture_inspect", json!({"path": recorded}))
        .await;
    assert_eq!(inspect["frames"], 12);
    assert_eq!(inspect["frames_with_each_section"]["vehicle"], 12);
    assert_eq!(inspect["frames_with_each_section"]["turret"], 0);
    assert_eq!(inspect["frames_with_each_section"]["events"], 2);
    assert_eq!(inspect["repeated_frames"], 0);
    assert_eq!(inspect["frames_missing_by_sequence"], 0);
    assert_eq!(inspect["events"]["GAME_EVENT_TYPE_ACTOR_SPAWN"], 1);
    assert!(inspect["privacy"]
        .as_str()
        .unwrap()
        .contains("stay on this PC"));

    // Read one frame back.
    let frame = client
        .ok(
            "telemetry_capture_frame",
            json!({"path": recorded, "index": 11, "sections": ["header"]}),
        )
        .await;
    assert_eq!(frame["of"], 12);
    assert_eq!(frame["frame"]["header"]["sequence"], 1011);
    let past_the_end = client
        .err(
            "telemetry_capture_frame",
            json!({"path": recorded, "index": 12}),
        )
        .await;
    assert!(past_the_end["next"].as_str().unwrap().contains("0 to 11"));

    // Replay it: a new fake game sends the recorded frames, and a recording of the replay
    // is the same file, byte for byte.
    client.ok("telemetry_disconnect", json!({})).await;
    client.ok("telemetry_mock_stop", json!({})).await;
    let replay = client
        .ok(
            "telemetry_mock_start",
            json!({"frames": "capture", "capture_path": recorded, "interval_ms": 5}),
        )
        .await;
    assert_eq!(replay["settings"]["frames"], 12);
    assert!(replay["frames_from"]
        .as_str()
        .unwrap()
        .contains("recorded.bin"));
    client.ok("telemetry_connect", json!({})).await;
    let again = client
        .ok(
            "telemetry_capture_record",
            json!({"path": replayed, "frames": 12}),
        )
        .await;
    assert_eq!(again["frames"], 12);
    assert_eq!(
        std::fs::read(&recorded).expect("the recording"),
        std::fs::read(&replayed).expect("the recording of the replay"),
        "the replay sends exactly what was recorded"
    );

    // A made-up capture as a fixture, and the SDK's own sample frames.
    let written = client
        .ok(
            "telemetry_capture_write_sample",
            json!({"path": fixture, "source": "on_foot", "frames": 40}),
        )
        .await;
    assert_eq!(written["frames"], 40);
    let on_foot = client
        .ok("telemetry_capture_inspect", json!({"path": fixture}))
        .await;
    assert_eq!(on_foot["frames_with_each_section"]["vehicle"], 0);
    assert_eq!(on_foot["events"]["GAME_EVENT_TYPE_ACTOR_DEAD"], 1);
    assert_eq!(on_foot["life_events"]["last"], "revived");
    let sdk_sample = client
        .ok(
            "telemetry_capture_write_sample",
            json!({"path": fixture, "source": "sdk_sample", "frames": 3, "overwrite": true}),
        )
        .await;
    assert_eq!(sdk_sample["frames"], 3);
    assert_eq!(
        capture::read_file(&fixture).expect("the SDK reads it"),
        sc_telemetry_mock::sample_frames(3),
        "the SDK's own sample frames, unchanged"
    );

    // A file that is not a capture is named as such, with the frame where it breaks.
    let broken = path_text(&folder.path().join("broken.bin"));
    let mut bytes = std::fs::read(&recorded).expect("the recording");
    bytes.truncate(bytes.len() - 7);
    std::fs::write(&broken, &bytes).expect("written");
    let cut = client
        .err("telemetry_capture_inspect", json!({"path": broken}))
        .await;
    assert!(cut["error"].as_str().unwrap().contains("index 11"), "{cut}");
    let missing = client
        .err(
            "telemetry_capture_inspect",
            json!({"path": path_text(&folder.path().join("nothing.bin"))}),
        )
        .await;
    assert!(missing["error"].as_str().unwrap().contains("nothing.bin"));

    // What is not a regular file is not opened, by any tool that reads a capture: a pipe
    // would never answer, and a device would never end.
    #[cfg(unix)]
    {
        let pipe = folder.path().join("pipe.bin");
        let made = std::process::Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .expect("mkfifo runs");
        assert!(made.success());
        for path in [path_text(&pipe), "/dev/zero".to_owned()] {
            for (tool, arguments) in [
                ("telemetry_capture_inspect", json!({"path": path})),
                ("telemetry_capture_frame", json!({"path": path})),
                (
                    "telemetry_mock_reconfigure",
                    json!({"frames": "capture", "capture_path": path}),
                ),
            ] {
                let call = client.err(tool, arguments);
                let refused = tokio::time::timeout(std::time::Duration::from_secs(5), call)
                    .await
                    .unwrap_or_else(|_| panic!("{tool} did not answer for {path}"));
                assert!(
                    refused["error"]
                        .as_str()
                        .unwrap()
                        .contains("is not a regular file, so it was not opened"),
                    "{tool}: {refused}"
                );
            }
        }
        // The fake game still sends what it sent before.
        let still = client.ok("telemetry_mock_status", json!({})).await;
        assert_eq!(still["running"], true);
    }
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn captures_stay_on_this_computer_and_are_written_only_as_bin_files() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let at = |name: &str| path_text(&folder.path().join(name));
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client
        .ok("telemetry_mock_start", json!({"interval_ms": 5}))
        .await;
    client.ok("telemetry_connect", json!({})).await;

    // A capture is written only to a file whose name ends in .bin, in any case, and does
    // not start with a dot. Nothing else is made, by either tool that writes.
    for name in ["notes.txt", "run.sh", "Makefile", ".hidden.bin", ".bashrc"] {
        for (tool, arguments) in [
            ("telemetry_capture_write_sample", json!({"path": at(name)})),
            (
                "telemetry_capture_record",
                json!({"path": at(name), "frames": 1}),
            ),
        ] {
            let refused = client.err(tool, arguments).await;
            assert_eq!(
                refused["error"],
                format!("`{name}` is not a name this server writes a capture to: the name of a capture file ends in .bin, does not start with a dot and holds no colon. Nothing was written."),
                "{tool}"
            );
            assert!(refused["next"]
                .as_str()
                .unwrap()
                .contains("<project>/captures/flight.bin"));
            assert!(!folder.path().join(name).exists(), "{tool} made {name}");
        }
    }
    // Also with overwrite: a file of another kind stays as it was.
    std::fs::write(folder.path().join("notes.txt"), "my own notes").expect("written");
    let refused = client
        .err(
            "telemetry_capture_write_sample",
            json!({"path": at("notes.txt"), "overwrite": true}),
        )
        .await;
    assert!(refused["error"]
        .as_str()
        .unwrap()
        .contains("is not a name this server writes a capture to"));
    assert_eq!(
        std::fs::read_to_string(folder.path().join("notes.txt")).expect("kept"),
        "my own notes"
    );
    client
        .ok(
            "telemetry_capture_write_sample",
            json!({"path": at("FLIGHT.BIN")}),
        )
        .await;
    client
        .ok(
            "telemetry_capture_record",
            json!({"path": at("recorded.Bin"), "frames": 2}),
        )
        .await;

    // A path that starts with two slashes or backslashes names another computer, or a
    // Windows device path. It is refused by every tool that reads or writes a capture,
    // before anything looks at it. Here it names this computer's own folder, where a
    // capture is: had anything looked, the file would have been read or written.
    #[cfg(windows)]
    let elsewhere = |name: &str| format!(r"\\?\{}", at(name));
    #[cfg(not(windows))]
    let elsewhere = |name: &str| format!("/{}", at(name));
    for (tool, arguments) in [
        (
            "telemetry_capture_inspect",
            json!({"path": elsewhere("FLIGHT.BIN")}),
        ),
        (
            "telemetry_capture_frame",
            json!({"path": elsewhere("FLIGHT.BIN")}),
        ),
        (
            "telemetry_mock_reconfigure",
            json!({"frames": "capture", "capture_path": elsewhere("FLIGHT.BIN")}),
        ),
        (
            "telemetry_capture_write_sample",
            json!({"path": elsewhere("written.bin")}),
        ),
        (
            "telemetry_capture_record",
            json!({"path": elsewhere("recorded-again.bin"), "frames": 1}),
        ),
        (
            "telemetry_capture_write_sample",
            json!({"path": r"\\host\share\captures\flight.bin"}),
        ),
    ] {
        let refused = client.err(tool, arguments).await;
        let error = refused["error"].as_str().unwrap();
        assert!(
            error.contains("starts with two slashes or backslashes, so it names a folder on another computer or a Windows device path. This server reads and writes captures only on this computer, so it did not look at that path."),
            "{tool}: {error}"
        );
        assert!(refused["next"]
            .as_str()
            .unwrap()
            .starts_with("Give the full path of a file in a folder on this computer"));
    }
    assert!(!folder.path().join("written.bin").exists());
    assert!(!folder.path().join("recorded-again.bin").exists());
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_recording_says_why_it_stopped_and_one_that_gets_nothing_writes_nothing() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let at = |name: &str| path_text(&folder.path().join(name));
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client
        .ok("telemetry_mock_start", json!({"interval_ms": 5}))
        .await;
    client.ok("telemetry_connect", json!({})).await;
    // A recording opens a stream of its own, so each change below applies to it, while
    // the connection's own stream goes on as it was.

    // The service ends the stream after three frames: the three are kept.
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"frames": "sdk_sample", "sample_count": 3, "after_frames": "end_stream"}),
        )
        .await;
    let ended = client
        .ok(
            "telemetry_capture_record",
            json!({"path": at("ended.bin"), "frames": 10}),
        )
        .await;
    assert_eq!(ended["frames"], 3);
    assert_eq!(ended["stopped_because"], "the service ended the stream");
    assert_eq!(
        capture::read_file(at("ended.bin")).expect("the SDK reads it"),
        sc_telemetry_mock::sample_frames(3)
    );

    // The stream fails after two frames: the two are kept, and the error is named.
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"sample_count": 2, "frames": "sdk_sample", "after_frames": "abort", "abort_code": "ABORTED", "abort_message": "made-up failure"}),
        )
        .await;
    let failed = client
        .ok(
            "telemetry_capture_record",
            json!({"path": at("failed.bin"), "frames": 10}),
        )
        .await;
    assert_eq!(failed["frames"], 2);
    assert_eq!(failed["stopped_because"], "the stream failed");
    let error = failed["stream_error"].as_str().expect("stream_error");
    assert!(
        error.starts_with("The stream failed with gRPC status ABORTED."),
        "{error}"
    );
    assert!(error.contains("made-up failure"), "{error}");

    // The stream stays open and sends nothing more: the time is over.
    client
        .ok(
            "telemetry_mock_reconfigure",
            json!({"after_frames": "hang"}),
        )
        .await;
    let timed = client
        .ok(
            "telemetry_capture_record",
            json!({"path": at("ended.bin"), "frames": 10, "duration_ms": 300, "overwrite": true}),
        )
        .await;
    assert_eq!(timed["frames"], 2, "{timed}");
    assert_eq!(timed["stopped_because"], "the time was over");
    assert_eq!(
        capture::read_file(at("ended.bin")).expect("replaced").len(),
        2,
        "overwrite replaced the earlier capture"
    );

    // No frame at all: no file is left behind, and an earlier capture is kept.
    client
        .ok("telemetry_mock_reconfigure", json!({"frames": "none"}))
        .await;
    let nothing = client
        .err(
            "telemetry_capture_record",
            json!({"path": at("nothing.bin"), "duration_ms": 300}),
        )
        .await;
    assert_eq!(
        nothing["error"],
        "No frame arrived within 300 milliseconds, so no file was written."
    );
    assert!(!folder.path().join("nothing.bin").exists());
    let kept = client
        .err(
            "telemetry_capture_record",
            json!({"path": at("ended.bin"), "duration_ms": 300, "overwrite": true}),
        )
        .await;
    assert!(kept["error"]
        .as_str()
        .unwrap()
        .starts_with("No frame arrived"));
    assert_eq!(
        capture::read_file(at("ended.bin"))
            .expect("still there")
            .len(),
        2,
        "a recording that got nothing keeps the earlier capture"
    );

    // A folder is not a file, and a file needs a folder that exists.
    let folder_itself = client
        .err(
            "telemetry_capture_record",
            json!({"path": path_text(folder.path())}),
        )
        .await;
    assert!(folder_itself["error"]
        .as_str()
        .unwrap()
        .ends_with("is a folder, not a file."));
    let no_folder = client
        .err(
            "telemetry_capture_record",
            json!({"path": at("not-there/flight.bin")}),
        )
        .await;
    assert!(no_folder["error"]
        .as_str()
        .unwrap()
        .contains("not-there does not exist."));
    assert!(no_folder["next"]
        .as_str()
        .unwrap()
        .contains("Create the folder first"));
    harness.shut_down().await;
}

/// The fake game may send the frames of a real game again, from a capture or as
/// frames_json. Nothing may call those made up: an agent would commit them as a fixture.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn frames_given_to_the_fake_game_are_never_called_made_up() {
    const NOT_KNOWN: &str = "If those frames came from a real game, they are the player's own data and must stay on this PC.";
    let folder = tempfile::tempdir().expect("a temporary folder");
    let at = |name: &str| path_text(&folder.path().join(name));
    capture::write_file(at("given.bin"), &sc_telemetry_mock::sample_frames(3)).expect("written");
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    let started = client
        .ok(
            "telemetry_mock_start",
            json!({"capture_path": at("given.bin"), "interval_ms": 5}),
        )
        .await;
    let next = started["next"].as_str().unwrap();
    assert!(next.contains(NOT_KNOWN), "{next}");
    assert!(!next.contains("made up"), "{next}");
    client.ok("telemetry_connect", json!({})).await;

    let given = json!({"capture_path": at("given.bin")});
    let json = json!({"frames_json": "[{\"actor\":{\"vitals\":{\"heart_rate\":72}}}]"});
    for (frames, made_up) in [
        (json!({}), false),
        (json!({"frames": "on_foot"}), true),
        (given, false),
        (json!({"frames": "sdk_sample"}), true),
        (json, false),
    ] {
        client
            .ok("telemetry_mock_reconfigure", frames.clone())
            .await;
        let recorded = client
            .ok(
                "telemetry_capture_record",
                json!({"path": at("again.bin"), "frames": 1, "overwrite": true}),
            )
            .await;
        let privacy = recorded["privacy"].as_str().unwrap();
        assert_eq!(
            privacy.contains("made-up data"),
            made_up,
            "{frames}: {privacy}"
        );
        assert_eq!(privacy.contains(NOT_KNOWN), !made_up, "{frames}: {privacy}");
    }
    harness.shut_down().await;
}

/// `sc-blackbox-mcp mock --capture` says it too.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_mock_command_does_not_call_a_capture_made_up() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let file = folder.path().join("given.bin");
    capture::write_file(&file, &sc_telemetry_mock::sample_frames(3)).expect("written");
    for (capture, made_up) in [(None, true), (Some(file), false)] {
        let mut terminal = ScriptedTerminal::new(&[], &[]);
        let options = cli::MockOptions {
            capture,
            frames: "flight".to_owned(),
            passphrase: None,
            interval_ms: 5,
        };
        assert!(cli::mock(&mut terminal, options, async {}).await);
        let printed = terminal.printed();
        assert_eq!(
            printed.contains("one every 5 ms. Every name and number is made up."),
            made_up,
            "{printed}"
        );
        assert_eq!(
            printed.contains("one every 5 ms. If those frames came from a real game"),
            !made_up,
            "{printed}"
        );
    }
}

/// `sc-blackbox-mcp mock --capture` refuses a file on another computer, as the tools do.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_mock_command_replays_no_file_of_another_computer() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let file = folder.path().join("given.bin");
    capture::write_file(&file, &sc_telemetry_mock::sample_frames(3)).expect("written");
    // This computer's own file, in a form that names another computer or a Windows device
    // path: had anything looked at it, it would have been replayed.
    #[cfg(windows)]
    let elsewhere = format!(r"\\?\{}", file.display());
    #[cfg(not(windows))]
    let elsewhere = format!("/{}", file.display());
    let mut terminal = ScriptedTerminal::new(&[], &[]);
    let options = cli::MockOptions {
        capture: Some(elsewhere.into()),
        frames: "flight".to_owned(),
        passphrase: None,
        interval_ms: 5,
    };
    assert!(!cli::mock(&mut terminal, options, async {}).await);
    let printed = terminal.printed();
    assert!(
        printed.contains("so it names a folder on another computer or a Windows device path."),
        "{printed}"
    );
    assert!(
        printed.contains("copy it to this computer first"),
        "{printed}"
    );
    assert!(!printed.contains("listening"), "{printed}");
}

/// The disk is full, or as here the system lets the program write only 10 or 20 KB into one
/// file: what was written so far is no capture, and it must not stand in the way of the
/// next try.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_capture_that_cannot_be_written_in_full_leaves_no_file() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let path = path_text(&folder.path().join("flight.bin"));
    // The shell sets the limit (in blocks of 512 or 1024 bytes) and becomes the program.
    // The signal that comes with the limit is ignored, so that the write fails instead.
    let mut child = tokio::process::Command::new("sh")
        .args(["-c", "trap '' XFSZ; ulimit -f 20; exec \"$0\""])
        .arg(env!("CARGO_BIN_EXE_sc-blackbox-mcp"))
        .env_remove("SC_BLACKBOX_TELEMETRY_PASSPHRASE")
        .env("SC_BLACKBOX_VERSION_CHECK", "off")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .expect("the program starts");
    let mut client = Client::new(
        child.stdout.take().expect("stdout"),
        child.stdin.take().expect("stdin"),
    );
    client.initialize().await;
    client
        .ok("telemetry_mock_start", json!({"interval_ms": 1}))
        .await;
    client.ok("telemetry_connect", json!({})).await;

    for (tool, arguments) in [
        ("telemetry_capture_write_sample", json!({"path": path})),
        (
            "telemetry_capture_record",
            json!({"path": path, "frames": 60}),
        ),
    ] {
        let failed = client.err(tool, arguments).await;
        let error = failed["error"].as_str().unwrap();
        assert!(error.contains("flight.bin could not be used"), "{error}");
        assert!(
            error.ends_with("The unfinished file was removed."),
            "{tool}: {error}"
        );
        assert!(!folder.path().join("flight.bin").exists(), "{tool}");
        // The same path works for a capture that fits.
        let again = client
            .ok(
                "telemetry_capture_record",
                json!({"path": path, "frames": 3}),
            )
            .await;
        assert_eq!(again["frames"], 3);
        std::fs::remove_file(folder.path().join("flight.bin")).expect("removed");
    }
}

/// Passes everything on between a client and the game at `game`, until `frozen` is set:
/// from then on the game's answers stay here, as when the game's program hangs. Returns the
/// address to connect to.
async fn game_that_can_freeze(
    game: std::net::SocketAddr,
    frozen: tokio::sync::watch::Receiver<bool>,
) -> String {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = listener.local_addr().expect("an address").to_string();
    tokio::spawn(async move {
        while let Ok((client, _)) = listener.accept().await {
            let mut frozen = frozen.clone();
            let game = TcpStream::connect(game).await.expect("the game listens");
            let (mut from_client, mut to_client) = client.into_split();
            let (mut from_game, mut to_game) = game.into_split();
            tokio::spawn(async move { tokio::io::copy(&mut from_client, &mut to_game).await });
            tokio::spawn(async move {
                let mut buffer = vec![0; 16 * 1024];
                while let Ok(read @ 1..) = from_game.read(&mut buffer).await {
                    if frozen.wait_for(|frozen| !frozen).await.is_err()
                        || to_client.write_all(&buffer[..read]).await.is_err()
                    {
                        break;
                    }
                }
            });
        }
    });
    address
}

/// A game that hangs answers nothing, not even that the stream is open. The recording still
/// ends when its time is over. The "game" is the SDK's mock, started by this test.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_recording_from_a_game_that_hangs_ends_when_its_time_is_over() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let game = sc_telemetry_mock::MockServer::builder()
        .frames(sc_telemetry_mock::sample_frames(3))
        .interval(Duration::from_millis(5))
        .start()
        .await;
    let (freeze, frozen) = tokio::sync::watch::channel(false);
    let mut harness = Harness::start_with(Options {
        live: true,
        game_address: Some(game_that_can_freeze(game.addr(), frozen).await),
        ..Options::default()
    })
    .await;
    let client = &mut harness.client;
    client
        .ok("telemetry_connect", json!({"target": "game"}))
        .await;
    let recording = |name: &str, duration_ms: u64| json!({"path": path_text(&folder.path().join(name)), "frames": 2, "duration_ms": duration_ms});
    client
        .ok("telemetry_capture_record", recording("before.bin", 10_000))
        .await;

    freeze.send(true).expect("the game runs");
    let call = client.err("telemetry_capture_record", recording("frozen.bin", 1000));
    let ended = tokio::time::timeout(Duration::from_secs(10), call)
        .await
        .expect("the recording ends by itself");
    assert_eq!(
        ended["error"],
        "No frame arrived within 1000 milliseconds, so no file was written."
    );
    assert!(!folder.path().join("frozen.bin").exists());

    freeze.send(false).expect("the game runs");
    harness.shut_down().await;
    game.shutdown().await;
}

/// A link that leads into the game's folder is no way around the rule that no capture is
/// written there.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_capture_is_written_into_the_game_folder_through_a_link() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let client_folder = folder.path().join("StarCitizen/LIVE/USER/Client/0");
    std::fs::create_dir_all(&client_folder).expect("folders");
    std::fs::create_dir_all(folder.path().join("StarCitizen/LIVE/Bin64")).expect("Bin64");
    std::os::unix::fs::symlink(&client_folder, folder.path().join("captures")).expect("a link");
    let path = path_text(&folder.path().join("captures/flight.bin"));

    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    client
        .ok("telemetry_mock_start", json!({"interval_ms": 5}))
        .await;
    client.ok("telemetry_connect", json!({})).await;
    for overwrite in [false, true] {
        for tool in ["telemetry_capture_write_sample", "telemetry_capture_record"] {
            let arguments = json!({"path": path, "frames": 1, "overwrite": overwrite});
            let refused = client.err(tool, arguments).await;
            assert_eq!(
                refused["error"],
                format!("{path} is inside the game's folder: a link in the path leads there. Nothing was written."),
                "{tool}"
            );
        }
    }
    assert_eq!(
        std::fs::read_dir(&client_folder).expect("listed").count(),
        0,
        "nothing was made in the game's folder"
    );

    // A link to a folder of the person's own is fine.
    std::fs::create_dir(folder.path().join("own")).expect("a folder");
    std::os::unix::fs::symlink(folder.path().join("own"), folder.path().join("other"))
        .expect("a link");
    client
        .ok(
            "telemetry_capture_write_sample",
            json!({"path": path_text(&folder.path().join("other/flight.bin"))}),
        )
        .await;
    assert!(folder.path().join("own/flight.bin").exists());
    harness.shut_down().await;
}

/// A damaged file may hold any number: the tool still answers, and counts the frame with
/// the smaller number as the start of another stream.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn inspecting_a_capture_with_the_largest_numbers_still_answers() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let file = folder.path().join("made-up.bin");
    let frame = |sequence: u64, game_time: i64| {
        let value = json!({"header": {"sequence": sequence, "game_time_unix_ms": game_time}});
        sc_blackbox_mcp::telemetry::frames::from_json(&value).expect("a frame")
    };
    capture::write_file(
        &file,
        &[
            frame(u64::MAX, i64::MIN),
            frame(5, 0),
            frame(u64::MAX, 0),
            frame(0, 0),
            frame(u64::MAX, i64::MAX),
        ],
    )
    .expect("written");

    let mut harness = Harness::start().await;
    let inspected = harness
        .client
        .ok(
            "telemetry_capture_inspect",
            json!({"path": path_text(&file)}),
        )
        .await;
    assert_eq!(inspected["frames"], 5);
    assert_eq!(inspected["streams"], 3);
    assert_eq!(inspected["repeated_frames"], 0);
    assert_eq!(inspected["frames_missing_by_sequence"], json!(u64::MAX));
    assert!(inspected["game_seconds_covered"].as_f64().unwrap() > 1e16);
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn inspecting_a_capture_counts_repeated_frames_gaps_and_deaths() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let file = folder.path().join("made-up.bin");
    // Sequences 1, 1, 4: one frame sent again, and two missing. The player dies twice.
    let frame = |sequence: u64, died: bool| {
        let mut value =
            json!({"header": {"sequence": sequence, "game_time_unix_ms": 1000 * sequence}});
        if died {
            value["events"] = json!({"events": [{"type": "GAME_EVENT_TYPE_ACTOR_DEAD"}]});
        }
        sc_blackbox_mcp::telemetry::frames::from_json(&value).expect("a frame")
    };
    capture::write_file(&file, &[frame(1, true), frame(1, false), frame(4, true)])
        .expect("written");

    let mut harness = Harness::start().await;
    let inspected = harness
        .client
        .ok(
            "telemetry_capture_inspect",
            json!({"path": path_text(&file)}),
        )
        .await;
    assert_eq!(inspected["frames"], 3);
    assert_eq!(inspected["sequences"], json!([1, 4]));
    assert_eq!(inspected["repeated_frames"], 1);
    assert_eq!(inspected["frames_missing_by_sequence"], 2);
    assert_eq!(inspected["streams"], 1);
    assert_eq!(inspected["game_seconds_covered"], 3.0);
    assert_eq!(inspected["events"]["GAME_EVENT_TYPE_ACTOR_DEAD"], 2);
    assert_eq!(inspected["life_events"]["last"], "died");
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_client_constants_come_from_the_sdk_and_the_passphrase_check_never_repeats_the_text() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    let constants = client
        .ok("telemetry_client_constants", json!({"attempts": 7}))
        .await;
    assert_eq!(constants["sdk_release"], "sc-5.0.4");
    assert_eq!(
        constants["passphrase"]["PASSPHRASE_MAX"],
        json!(sc_telemetry_client::PASSPHRASE_MAX)
    );
    assert_eq!(
        constants["passphrase"]["PASSPHRASE_HINT"],
        json!(sc_telemetry_client::PASSPHRASE_HINT)
    );
    assert_eq!(
        constants["timeouts_ms"]["CONNECT_TIMEOUT"],
        json!(sc_telemetry_client::CONNECT_TIMEOUT.as_millis() as u64)
    );
    assert_eq!(
        constants["timeouts_ms"]["RPC_TIMEOUT"],
        json!(sc_telemetry_client::RPC_TIMEOUT.as_millis() as u64)
    );
    assert_eq!(
        constants["limits"]["MAX_MESSAGE_BYTES"],
        json!(sc_telemetry_client::MAX_MESSAGE_BYTES)
    );
    // The backoff table is what the SDK's own function returns.
    let table = constants["backoff"]["table"].as_array().expect("table");
    assert_eq!(table.len(), 7);
    for row in table {
        let attempt = row["attempt"].as_u64().unwrap() as u32;
        assert_eq!(
            row["backoff_base_ms"],
            json!(sc_telemetry_client::backoff_base(attempt).as_millis() as u64)
        );
        // The launch window caps a retry at two seconds.
        assert!(
            row["retry_delay_ms_in_launch_window"]["to"]
                .as_u64()
                .unwrap()
                <= 2000
        );
    }
    // Every status, client error and trigger status is explained.
    assert_eq!(
        constants["connection_statuses"].as_object().unwrap().len(),
        5
    );
    assert_eq!(constants["client_errors"].as_object().unwrap().len(), 5);
    assert_eq!(constants["trigger_statuses"].as_object().unwrap().len(), 8);

    // The passphrase check answers with the SDK's verdict and never repeats the text.
    for (text, result) in [
        ("three made-up words", "valid"),
        ("   padded with spaces \n", "valid"),
        ("", "empty"),
        ("   ", "empty"),
        ("caf\u{e9} au lait", "not_printable_ascii"),
    ] {
        let answer = client
            .call("telemetry_passphrase_check", json!({"text": text}))
            .await;
        assert!(!answer.is_error);
        assert_eq!(answer.json()["result"], result, "{text:?}");
        if !text.trim().is_empty() {
            assert!(
                !answer.text.contains(text.trim()),
                "the answer repeats the text: {}",
                answer.text
            );
        }
    }
    let long = "x".repeat(sc_telemetry_client::PASSPHRASE_MAX + 1);
    let answer = client
        .call("telemetry_passphrase_check", json!({"text": long}))
        .await;
    assert_eq!(answer.json()["result"], "too_long");
    assert!(!answer.text.contains(&"x".repeat(20)));
    assert!(!answer.text.contains("129"), "not even its length");
    harness.shut_down().await;
}
