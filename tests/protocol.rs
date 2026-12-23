// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The server as an MCP client sees it: the handshake, the list of tools, the shape of
//! their schemas and the shape of a failure.
//!
//! The client in these tests is written by hand (JSON-RPC lines), so that what is checked
//! is the protocol on the wire and not one client library's reading of it.

mod common;

use common::{ChildServer, Harness};
use serde_json::{json, Value};

/// Every tool the server offers, by the names the project settled on.
const TOOLS: [&str; 28] = [
    "sdk_overview",
    "sdk_reference_search",
    "sdk_describe",
    "sdk_docs",
    "sdk_guide",
    "telemetry_mock_start",
    "telemetry_mock_reconfigure",
    "telemetry_mock_status",
    "telemetry_mock_stop",
    "telemetry_probe",
    "telemetry_connect",
    "telemetry_status",
    "telemetry_reconnect_now",
    "telemetry_disconnect",
    "telemetry_frame",
    "telemetry_field_catalog",
    "telemetry_fields",
    "telemetry_sample",
    "telemetry_events",
    "telemetry_contract",
    "telemetry_actions",
    "telemetry_trigger_action",
    "telemetry_capture_record",
    "telemetry_capture_inspect",
    "telemetry_capture_frame",
    "telemetry_capture_write_sample",
    "telemetry_client_constants",
    "telemetry_passphrase_check",
];

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_handshake_offers_tools_only_and_says_where_to_start() {
    let harness = Harness::start().await;
    let hello = &harness.hello;

    assert!(hello["protocolVersion"].is_string());
    assert_eq!(hello["serverInfo"]["name"], "sc-blackbox");
    assert_eq!(hello["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));

    // Tools are the only capability: every client has them. Nothing here needs prompts,
    // resources, sampling, elicitation or roots.
    let capabilities = hello["capabilities"].as_object().expect("capabilities");
    assert!(capabilities.contains_key("tools"));
    for other in [
        "prompts",
        "resources",
        "logging",
        "completions",
        "experimental",
    ] {
        assert!(!capabilities.contains_key(other), "{other} is not offered");
    }

    let instructions = hello["instructions"].as_str().expect("instructions");
    for needed in [
        "sdk_overview",
        "telemetry_mock_start",
        "--live",
        "--live-actions",
        "passphrase",
        "unofficial",
        "for developers",
    ] {
        assert!(
            instructions.contains(needed),
            "the instructions mention {needed}"
        );
    }
    assert!(
        instructions.len() < 2_500,
        "the instructions stay short: {} characters",
        instructions.len()
    );
    // A client that keeps only the start (Codex reads the first 512 characters as what
    // must stand on its own) still gets where to start and the rules.
    let head: String = instructions.chars().take(512).collect();
    for needed in [
        "sdk_overview",
        "building-apps",
        "Never ask for, read or pass the real game's passphrase.",
        "Never trigger a game action the person did not ask for.",
        "--live.",
        "unofficial",
    ] {
        assert!(
            head.contains(needed),
            "the first 512 characters of the instructions hold {needed:?}: {head}"
        );
    }
    harness.shut_down().await;
}

/// Walks a JSON Schema and fails on anything a strict client refuses.
fn check_schema(tool: &str, path: &str, schema: &Value) {
    let node = schema
        .as_object()
        .unwrap_or_else(|| panic!("{tool} {path}: a schema is an object"));
    assert!(!node.is_empty(), "{tool} {path}: no empty schema");
    for forbidden in [
        "oneOf",
        "anyOf",
        "allOf",
        "not",
        "$ref",
        "$defs",
        "definitions",
    ] {
        assert!(
            !node.contains_key(forbidden),
            "{tool} {path}: `{forbidden}` is not understood by every client"
        );
    }
    let kind = node["type"]
        .as_str()
        .unwrap_or_else(|| panic!("{tool} {path}: `type` is one plain name"));
    match kind {
        "object" => {
            let properties = node
                .get("properties")
                .and_then(Value::as_object)
                .unwrap_or_else(|| panic!("{tool} {path}: an object lists its properties"));
            for (name, property) in properties {
                let description = property["description"].as_str().unwrap_or_default();
                assert!(
                    description.len() >= 10,
                    "{tool} {path}.{name}: every property is described"
                );
                check_schema(tool, &format!("{path}.{name}"), property);
            }
            if let Some(required) = node.get("required") {
                for name in required.as_array().expect("required is a list") {
                    let name = name.as_str().expect("a property name");
                    assert!(
                        properties.contains_key(name),
                        "{tool} {path}: required `{name}` is a property"
                    );
                }
            }
        }
        "array" => {
            let items = node
                .get("items")
                .unwrap_or_else(|| panic!("{tool} {path}: an array says what it holds"));
            check_schema(tool, &format!("{path}[]"), items);
        }
        "string" | "integer" | "number" | "boolean" => {}
        other => panic!("{tool} {path}: unexpected type `{other}`"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_tool_is_listed_with_a_schema_that_every_client_accepts() {
    let mut harness = Harness::start().await;
    let tools = harness.client.tools().await;

    let names: Vec<&str> = tools
        .iter()
        .map(|tool| tool["name"].as_str().expect("a name"))
        .collect();
    assert_eq!(names, TOOLS, "the tools and their order");

    for tool in &tools {
        let name = tool["name"].as_str().expect("a name");
        assert!(
            name.len() <= 64
                && name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
            "{name}: lowercase letters, digits and underscores, at most 64"
        );
        let description = tool["description"].as_str().expect("a description");
        assert!(
            description.starts_with("Use this"),
            "{name}: the description starts with when to use the tool"
        );
        assert!(
            description.len() <= 1_100,
            "{name}: {} characters",
            description.len()
        );

        let schema = &tool["inputSchema"];
        assert_eq!(schema["type"], "object", "{name}: an object at the root");
        check_schema(name, "$", schema);
        // Codex drops every description of a tool's arguments when its schema is over
        // 5,000 bytes (its setting for the size of a tool's schema).
        let size = schema.to_string().len();
        assert!(size < 5_000, "{name}: the schema has {size} bytes");
        assert!(tool["annotations"]["readOnlyHint"].is_boolean());
    }

    // The tools that change nothing say so; the ones that change something do not.
    let read_only = |name: &str| {
        tools
            .iter()
            .find(|tool| tool["name"] == name)
            .map(|tool| tool["annotations"]["readOnlyHint"] == json!(true))
            .expect("the tool exists")
    };
    assert!(read_only("sdk_describe") && read_only("telemetry_frame"));
    assert!(!read_only("telemetry_trigger_action") && !read_only("telemetry_capture_record"));
    // A probe of a game is a call that the game answers, so it is not marked either.
    assert!(!read_only("telemetry_probe"));

    // Only a tool that writes a file or triggers an action may be destructive. A client that
    // gets no hint takes every tool that changes something for one, and asks before each
    // call or refuses it.
    let destructive: Vec<&str> = tools
        .iter()
        .filter(|tool| tool["annotations"]["destructiveHint"] != json!(false))
        .map(|tool| tool["name"].as_str().expect("a name"))
        .collect();
    assert_eq!(
        destructive,
        [
            "telemetry_trigger_action",
            "telemetry_capture_record",
            "telemetry_capture_write_sample"
        ]
    );

    // One fake game and one connection at a time: the descriptions say so.
    let description = |name: &str| {
        tools
            .iter()
            .find(|tool| tool["name"] == name)
            .and_then(|tool| tool["description"].as_str())
            .expect("the tool exists")
            .to_owned()
    };
    assert!(description("telemetry_mock_start").contains("One fake game"));
    assert!(description("telemetry_connect").contains("One connection"));
    // The passphrase check warns against a real passphrase.
    assert!(description("telemetry_passphrase_check").contains("NEVER give a real"));
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failure_is_a_tool_result_that_says_what_happened_and_what_to_do() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    let unknown = client.err("telemetry_frames", json!({})).await;
    assert!(unknown["error"]
        .as_str()
        .unwrap()
        .contains("telemetry_frames"));
    assert!(unknown["next"]
        .as_str()
        .unwrap()
        .contains("telemetry_frame"));

    let extra = client
        .err("telemetry_frame", json!({"section": "vehicle"}))
        .await;
    assert!(extra["error"].as_str().unwrap().contains("section"));
    assert!(extra["next"].as_str().unwrap().contains("sections"));

    let missing = client.err("sdk_describe", json!({})).await;
    assert!(missing["error"].as_str().unwrap().contains("name"));

    let wrong_type = client
        .err(
            "telemetry_sample",
            json!({"ids": ["speed"], "duration_ms": "long"}),
        )
        .await;
    assert!(wrong_type["error"]
        .as_str()
        .unwrap()
        .contains("duration_ms"));

    let not_a_choice = client
        .err("telemetry_connect", json!({"target": "live"}))
        .await;
    assert!(not_a_choice["next"].as_str().unwrap().contains("mock"));

    // Numbers and flags that a client sends as text are understood.
    let limited = client
        .ok(
            "sdk_reference_search",
            json!({"query": "gear", "limit": "1"}),
        )
        .await;
    assert_eq!(limited["results"].as_array().expect("results").len(), 1);
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_program_speaks_mcp_on_standard_input_and_output_and_nothing_else() {
    let mut child = ChildServer::start(&[], &[]).await;
    let hello = child.client.initialize().await;
    assert_eq!(hello["serverInfo"]["name"], "sc-blackbox");
    assert_eq!(child.client.tools().await.len(), TOOLS.len());

    let overview = child.client.ok("sdk_overview", json!({})).await;
    assert!(overview["apis"].is_array());
    let started = child.client.ok("telemetry_mock_start", json!({})).await;
    assert_eq!(started["running"], true);
    let connected = child.client.ok("telemetry_connect", json!({})).await;
    assert_eq!(connected["status"], "connected");
    let frame = child
        .client
        .ok(
            "telemetry_frame",
            json!({"sections": ["header"], "wait_ms": 2000}),
        )
        .await;
    assert!(frame["frame"]["header"]["sequence"].is_u64());

    // Closing the input ends the program by itself, with the fake game still running.
    let (stdout_lines, _stderr) = child.finish().await;
    assert!(stdout_lines.len() >= 6);
    for line in &stdout_lines {
        let message: Value = serde_json::from_str(line).expect("only JSON-RPC on standard output");
        assert_eq!(message["jsonrpc"], "2.0");
    }
}
