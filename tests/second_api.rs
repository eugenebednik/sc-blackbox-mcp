// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The server can grow: a second API is one more module, and the generic tools cover it
//! without a change.
//!
//! The API here is made up for the test ("beacon"). Its schemas are built in code, so the
//! test needs no second SDK.

mod common;

use std::sync::Arc;

use common::{connect_to, MemoryStore, ScriptedConfirm};
use prost::Message as _;
use prost_reflect::prost_types::{
    field_descriptor_proto::{Label, Type},
    source_code_info::Location,
    DescriptorProto, EnumDescriptorProto, EnumValueDescriptorProto, FieldDescriptorProto,
    FileDescriptorProto, FileDescriptorSet, MethodDescriptorProto, ServiceDescriptorProto,
    SourceCodeInfo,
};
use sc_blackbox_mcp::{
    api::{ApiModule, Guide, Registry},
    docs::{DocKind, Document},
    env::Env,
    server::BlackboxServer,
    telemetry::TelemetryModule,
    tool::{ArgSpec, Reply, ToolDef},
};
use serde_json::json;

fn comment(path: &[i32], text: &str) -> Location {
    Location {
        path: path.to_vec(),
        span: vec![0, 0, 0],
        leading_comments: Some(format!(" {text}\n")),
        ..Location::default()
    }
}

fn field(name: &str, number: i32, kind: Type, optional: bool) -> FieldDescriptorProto {
    FieldDescriptorProto {
        name: Some(name.to_owned()),
        number: Some(number),
        label: Some(Label::Optional as i32),
        r#type: Some(kind as i32),
        json_name: Some(name.to_owned()),
        proto3_optional: optional.then_some(true),
        oneof_index: optional.then_some(0),
        ..FieldDescriptorProto::default()
    }
}

/// The schemas of the made-up API, as `protoc` would have compiled them.
fn beacon_descriptor_set() -> Vec<u8> {
    let beacon = DescriptorProto {
        name: Some("Beacon".to_owned()),
        field: vec![
            field("label", 1, Type::String, false),
            field("range_m", 2, Type::Float, true),
        ],
        oneof_decl: vec![prost_reflect::prost_types::OneofDescriptorProto {
            name: Some("_range_m".to_owned()),
            ..Default::default()
        }],
        ..DescriptorProto::default()
    };
    // The telemetry API has a message with this name too.
    let gauge = DescriptorProto {
        name: Some("Gauge".to_owned()),
        field: vec![field("strength", 1, Type::Float, false)],
        ..DescriptorProto::default()
    };
    let request = DescriptorProto {
        name: Some("ListBeaconsRequest".to_owned()),
        ..DescriptorProto::default()
    };
    let kind = EnumDescriptorProto {
        name: Some("BeaconKind".to_owned()),
        value: vec![
            EnumValueDescriptorProto {
                name: Some("BEACON_KIND_UNSPECIFIED".to_owned()),
                number: Some(0),
                ..Default::default()
            },
            EnumValueDescriptorProto {
                name: Some("BEACON_KIND_RESCUE".to_owned()),
                number: Some(1),
                ..Default::default()
            },
        ],
        ..EnumDescriptorProto::default()
    };
    let service = ServiceDescriptorProto {
        name: Some("BeaconService".to_owned()),
        method: vec![MethodDescriptorProto {
            name: Some("ListBeacons".to_owned()),
            input_type: Some(".sc.game.beacon.v1.ListBeaconsRequest".to_owned()),
            output_type: Some(".sc.game.beacon.v1.Beacon".to_owned()),
            server_streaming: Some(true),
            ..MethodDescriptorProto::default()
        }],
        ..ServiceDescriptorProto::default()
    };
    let file = FileDescriptorProto {
        name: Some("sc/game/beacon/v1/beacon.proto".to_owned()),
        package: Some("sc.game.beacon.v1".to_owned()),
        message_type: vec![beacon, gauge, request],
        enum_type: vec![kind],
        service: vec![service],
        syntax: Some("proto3".to_owned()),
        source_code_info: Some(SourceCodeInfo {
            location: vec![
                comment(&[4, 0], "A made-up beacon that a ship can lock on to."),
                comment(
                    &[4, 0, 2, 1],
                    "How far the beacon reaches, in metres. Absent when unknown.",
                ),
                comment(&[6, 0, 2, 0], "Streams every beacon in range."),
            ],
        }),
        ..FileDescriptorProto::default()
    };
    FileDescriptorSet { file: vec![file] }.encode_to_vec()
}

/// A second API module, as small as one can be.
struct BeaconModule {
    descriptors: Vec<u8>,
    id: &'static str,
    tool_name: &'static str,
}

impl BeaconModule {
    fn new() -> Self {
        Self {
            descriptors: beacon_descriptor_set(),
            id: "beacon",
            tool_name: "beacon_ping",
        }
    }
}

impl ApiModule for BeaconModule {
    fn id(&self) -> &str {
        self.id
    }
    fn title(&self) -> &str {
        "Beacons (made up for a test)"
    }
    fn summary(&self) -> &str {
        "A made-up API that lists beacons."
    }
    fn sdk_release(&self) -> &str {
        "made-up-1"
    }
    fn descriptor_set(&self) -> &[u8] {
        &self.descriptors
    }
    fn documents(&self) -> Vec<Document> {
        vec![Document::new(
            "beacon-service",
            "How the beacon service works",
            "docs/beacon-service.md",
            DocKind::Markdown,
            "# Beacon service\n\nIntro.\n\n## Range\n\nA beacon reaches as far as `range_m`.\n",
        )]
    }
    fn guides(&self) -> Vec<Guide> {
        vec![Guide::parse(
            self.id,
            "beacon-basics",
            "---\ntitle: Beacon basics\nsummary: Read this before listing beacons.\norder: 5\n---\n# Beacon basics\n\nCall beacon_ping.\n",
        )]
    }
    fn tools(&self) -> Vec<ToolDef> {
        vec![ToolDef::new(
            self.tool_name,
            "Ping the beacons",
            "Use this to check that the beacon module answers.",
            |args| async move {
                let label = args.str("label")?.unwrap_or_else(|| "none".to_owned());
                Ok(Reply::Json(json!({"pong": true, "label": label})))
            },
        )
        .arg(ArgSpec::string(
            "label",
            "A label to send back in the answer.",
        ))
        .read_only()]
    }
    fn first_steps(&self) -> Vec<String> {
        vec!["beacon_ping: check that the module answers.".to_owned()]
    }
}

fn env() -> Arc<Env> {
    Arc::new(Env::new(
        Arc::new(ScriptedConfirm::default()),
        Arc::new(MemoryStore::default()),
    ))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_second_api_is_covered_by_the_generic_tools_without_a_change() {
    let env = env();
    let mut registry = Registry::new();
    registry
        .register(Arc::new(TelemetryModule::new(env.clone())))
        .expect("telemetry registers");
    registry
        .register(Arc::new(BeaconModule::new()))
        .expect("the second module registers");
    let mut client = connect_to(BlackboxServer::new(Arc::new(registry), env)).await;

    // Its tool is listed after the others and answers.
    let tools = client.tools().await;
    assert_eq!(tools.len(), 29);
    assert_eq!(tools.last().expect("a tool")["name"], "beacon_ping");
    let pong = client.ok("beacon_ping", json!({"label": "x"})).await;
    assert_eq!(pong, json!({"pong": true, "label": "x"}));

    // The overview shows both APIs, each with its own release.
    let overview = client.ok("sdk_overview", json!({})).await;
    let apis = overview["apis"].as_array().expect("apis");
    assert_eq!(apis.len(), 2);
    assert_eq!(apis[1]["id"], "beacon");
    assert_eq!(apis[1]["sdk_release"], "made-up-1");
    assert_eq!(apis[1]["schema_packages"], json!(["sc.game.beacon.v1"]));
    assert_eq!(apis[1]["tools"], json!(["beacon_ping"]));
    assert_eq!(apis[1]["reference"]["calls"], 1);

    // The reference covers it: search, messages with comments and presence, calls.
    let found = client
        .ok("sdk_reference_search", json!({"query": "beacon range"}))
        .await;
    assert_eq!(found["results"][0]["api"], "beacon");
    assert_eq!(found["results"][0]["name"], "Beacon.range_m");

    let only_telemetry = client
        .err(
            "sdk_reference_search",
            json!({"query": "beacon", "api": "telemetry"}),
        )
        .await;
    assert!(only_telemetry["error"].as_str().unwrap().contains("beacon"));

    let beacon = client.ok("sdk_describe", json!({"name": "Beacon"})).await;
    assert_eq!(beacon["api"], "beacon");
    assert_eq!(
        beacon["comment"],
        "A made-up beacon that a ship can lock on to."
    );
    let range = &beacon["fields"][1];
    assert_eq!(range["name"], "range_m");
    assert_eq!(range["presence"], true);

    let call = client
        .ok("sdk_describe", json!({"name": "ListBeacons"}))
        .await;
    assert_eq!(call["type"], "server streaming");
    assert_eq!(
        call["grpc_path"],
        "/sc.game.beacon.v1.BeaconService/ListBeacons"
    );

    // A name both APIs have is not guessed; `api` picks one.
    let both = client.err("sdk_describe", json!({"name": "Gauge"})).await;
    let listed = both["error"].as_str().unwrap();
    assert!(
        listed.contains("telemetry") && listed.contains("beacon"),
        "{listed}"
    );
    let ours = client
        .ok("sdk_describe", json!({"name": "Gauge", "api": "beacon"}))
        .await;
    assert_eq!(ours["fields"][0]["name"], "strength");
    let theirs = client
        .ok("sdk_describe", json!({"name": "Gauge", "api": "telemetry"}))
        .await;
    assert_eq!(theirs["fields"][0]["name"], "current");

    // Documents and guides of the new API are served like the others.
    let contents = client.ok("sdk_docs", json!({"api": "beacon"})).await;
    assert!(contents.to_string().contains("beacon-service"));
    assert!(!contents.to_string().contains("telemetry-service"));
    let section = client
        .text("sdk_docs", json!({"topic": "beacon-service#range"}))
        .await;
    assert!(section.contains("made-up-1"));
    assert!(section.contains("A beacon reaches as far as `range_m`."));

    let guides = client.ok("sdk_guide", json!({})).await;
    let guide = guides["guides"]
        .as_array()
        .expect("guides")
        .iter()
        .find(|guide| guide["id"] == "beacon-basics")
        .expect("the new guide is listed");
    assert_eq!(guide["for"], "beacon");
    let text = client
        .text("sdk_guide", json!({"topic": "beacon-basics"}))
        .await;
    assert!(text.starts_with("# Beacon basics"));

    // The telemetry API is untouched by its neighbour.
    let gear = client
        .ok("sdk_reference_search", json!({"query": "landing gear"}))
        .await;
    assert_eq!(gear["results"][0]["api"], "telemetry");
}

#[test]
fn a_module_that_would_clash_with_another_is_refused() {
    let env = env();
    let mut registry = Registry::new();
    registry
        .register(Arc::new(TelemetryModule::new(env.clone())))
        .expect("telemetry registers");
    registry
        .register(Arc::new(BeaconModule::new()))
        .expect("the second module registers");

    let refused = |module: BeaconModule, registry: &mut Registry| {
        registry
            .register(Arc::new(module))
            .expect_err("the module is refused")
    };

    // The same id twice.
    let error = refused(BeaconModule::new(), &mut registry);
    assert!(error.contains("already registered"), "{error}");

    // The names the generic tools and guides use.
    for reserved in ["sdk", "general"] {
        let module = BeaconModule {
            id: reserved,
            ..BeaconModule::new()
        };
        let error = refused(module, &mut registry);
        assert!(error.contains("reserved"), "{error}");
    }

    // A tool that takes the prefix of the generic tools, or another module's tool name.
    let module = BeaconModule {
        id: "beacon2",
        tool_name: "sdk_beacons",
        ..BeaconModule::new()
    };
    assert!(refused(module, &mut registry).contains("prefix of the generic tools"));
    let module = BeaconModule {
        id: "beacon3",
        tool_name: "telemetry_frame",
        ..BeaconModule::new()
    };
    assert!(refused(module, &mut registry).contains("registered twice"));

    // A tool name that some client would refuse.
    let module = BeaconModule {
        id: "beacon4",
        tool_name: "Beacon-Ping",
        ..BeaconModule::new()
    };
    assert!(refused(module, &mut registry).contains("not portable"));

    // Schemas that do not decode.
    let module = BeaconModule {
        id: "beacon5",
        tool_name: "beacon5_ping",
        descriptors: vec![0xff, 0xff, 0xff],
    };
    assert!(refused(module, &mut registry).contains("not valid"));

    assert_eq!(registry.ids(), ["telemetry", "beacon"]);
}
