// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The reference tools, and the agreement between the copied schemas they answer from
//! and the crate the server is built on.

mod common;

use common::Harness;
use prost::Message as _;
use prost_reflect::{DynamicMessage, Kind, MessageDescriptor, Value as ProtoValue};
use sc_blackbox_mcp::{
    reference::{Lookup, ReferenceIndex},
    telemetry::frames,
};
use sc_telemetry_proto::v1::{
    game_event::GameEventType, TelemetryStreamResponse, TriggerGameActionStatus,
    VehicleComponentDeploymentState,
};
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_overview_says_what_is_there_and_what_is_switched_on() {
    let mut harness = Harness::start().await;
    let overview = harness.client.ok("sdk_overview", json!({})).await;

    let apis = overview["apis"].as_array().expect("apis");
    assert_eq!(apis.len(), 1);
    assert_eq!(apis[0]["id"], "telemetry");
    assert_eq!(apis[0]["sdk_release"], "sc-5.0.4");
    assert_eq!(apis[0]["schema_packages"], json!(["sc.game.telemetry.v1"]));
    assert_eq!(apis[0]["reference"]["calls"], 3);
    assert_eq!(apis[0]["tools"].as_array().expect("tools").len(), 23);
    assert_eq!(
        overview["generic_tools"].as_array().expect("generic").len(),
        5
    );
    // The guides that belong to no single API are listed, and the two that the server's
    // instructions and rules name are among them.
    let general: Vec<&str> = overview["general_guides"]
        .as_array()
        .expect("general guides")
        .iter()
        .filter_map(|id| id.as_str())
        .collect();
    assert_eq!(general.first(), Some(&"getting-started"), "{general:?}");
    for named in ["building-apps", "licence-checklist"] {
        assert!(general.contains(&named), "{named} is missing: {general:?}");
    }

    // A fresh install: no real game, no actions against one.
    let switched_on = overview["switched_on"].to_string();
    assert!(switched_on.contains("off"), "{switched_on}");
    assert!(!switched_on.contains("on: "), "{switched_on}");
    // It says what it is not.
    let what = overview["what_it_is"].as_str().expect("what_it_is");
    assert!(what.contains("Unofficial and independent"));
    assert!(what.contains("Not for playing the game"));
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn search_finds_by_comment_and_describe_gives_the_exact_definition() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    let found = client
        .ok("sdk_reference_search", json!({"query": "landing gear"}))
        .await;
    assert_eq!(found["results"][0]["name"], "VehicleFlightState.gear");
    assert_eq!(found["results"][0]["api"], "telemetry");

    let nothing = client
        .err("sdk_reference_search", json!({"query": "zzzqqq"}))
        .await;
    assert!(nothing["next"].as_str().unwrap().contains("one word"));

    // A message: every field with number, type and presence.
    let message = client
        .ok("sdk_describe", json!({"name": "VehicleFlightInstruments"}))
        .await;
    let fields = message["fields"].as_array().expect("fields");
    let altitude = fields
        .iter()
        .find(|field| field["name"] == "altitude")
        .expect("altitude");
    assert_eq!(altitude["presence"], true, "altitude can be absent");
    let speed = fields
        .iter()
        .find(|field| field["name"] == "speed")
        .expect("speed");
    assert_eq!(speed["presence"], false, "speed cannot be absent");
    assert!(speed["number"].is_u64() && speed["type"].is_string());

    // An enum: every value, with the numbers the generated crate uses.
    let statuses = client
        .ok("sdk_describe", json!({"name": "TriggerGameActionStatus"}))
        .await;
    let values = statuses["values"].as_array().expect("values");
    assert_eq!(values.len(), 8);
    for value in values {
        let name = value["name"].as_str().expect("name");
        let generated = TriggerGameActionStatus::from_str_name(name)
            .unwrap_or_else(|| panic!("the pinned crate has no status {name}"));
        assert_eq!(value["number"], json!(generated as i32), "{name}");
    }

    // A call: all three, with the path a client in another language needs.
    for (call, kind) in [
        ("TelemetryStream", "server streaming"),
        ("ListTriggerableActions", "unary"),
        ("TriggerGameAction", "unary"),
    ] {
        let described = client.ok("sdk_describe", json!({"name": call})).await;
        assert_eq!(described["type"], kind, "{call}");
        assert_eq!(
            described["grpc_path"],
            format!("/sc.game.telemetry.v1.GameTelemetryService/{call}")
        );
    }

    // A name that several items share is not guessed.
    let ambiguous = client.err("sdk_describe", json!({"name": "state"})).await;
    assert!(ambiguous["error"]
        .as_str()
        .unwrap()
        .contains("VehicleFrame.state"));
    let missing = client
        .err("sdk_describe", json!({"name": "NoSuchThing"}))
        .await;
    assert!(missing["next"]
        .as_str()
        .unwrap()
        .contains("sdk_reference_search"));

    // A near miss names the closest names in the answer itself, and the next step points
    // to them there: the answer has no other key.
    let near = client.err("sdk_describe", json!({"name": "GMeter"})).await;
    assert!(near["error"]
        .as_str()
        .unwrap()
        .contains("The closest names are: VehicleFlightInstruments.g_meter"));
    assert!(near["next"]
        .as_str()
        .unwrap()
        .contains("these closest names"));
    assert_eq!(near.as_object().unwrap().len(), 2, "{near}");

    // The same for a part of an action's name.
    let near = client
        .err("sdk_describe", json!({"name": "v_ifcs_reset_gmeter"}))
        .await;
    assert!(
        near["error"]
            .as_str()
            .unwrap()
            .contains("v_ifcs_reset_gmeter_max"),
        "{near}"
    );

    // A name from the SDK's crates is not in the schemas: the answer says where it is.
    let crate_name = client
        .err("sdk_describe", json!({"name": "ConnectionStatus"}))
        .await;
    let next = crate_name["next"].as_str().unwrap();
    assert!(
        next.contains("rust-crates#read-the-telemetry-stream"),
        "{next}"
    );
    assert!(next.contains("telemetry_client_constants"), "{next}");
    let backoff = client
        .err("sdk_reference_search", json!({"query": "backoff"}))
        .await;
    assert!(backoff["next"]
        .as_str()
        .unwrap()
        .contains("telemetry_client_constants"));

    // An api that does not exist names the ones that do.
    let wrong_api = client
        .err("sdk_describe", json!({"name": "Gauge", "api": "economy"}))
        .await;
    assert!(wrong_api["next"].as_str().unwrap().contains("telemetry"));
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn describe_gives_one_field_one_value_of_an_enum_and_the_service() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    // A field: its number, type and presence, and the message it belongs to.
    let altitude = client
        .ok(
            "sdk_describe",
            json!({"name": "VehicleFlightInstruments.altitude"}),
        )
        .await;
    assert_eq!(altitude["kind"], "field");
    assert_eq!(altitude["message"], "VehicleFlightInstruments");
    assert_eq!(altitude["presence"], true, "altitude can be absent");
    assert!(altitude["number"].is_u64() && altitude["type"].is_string());
    assert!(altitude["comment"]
        .as_str()
        .is_some_and(|comment| comment.contains("meters")));

    // A field of an enum type lists the values; one of a message type points to it.
    let gear = client
        .ok("sdk_describe", json!({"name": "VehicleFlightState.gear"}))
        .await;
    assert_eq!(gear["is"], "enum");
    assert_eq!(gear["type"], "VehicleComponentDeploymentState");
    let values = gear["values"].as_array().expect("values");
    for value in values {
        let name = value["name"].as_str().expect("name");
        let generated = VehicleComponentDeploymentState::from_str_name(name)
            .unwrap_or_else(|| panic!("the pinned crate has no state {name}"));
        assert_eq!(value["number"], json!(generated as i32), "{name}");
    }
    let state = client
        .ok("sdk_describe", json!({"name": "VehicleFrame.state"}))
        .await;
    assert_eq!(state["is"], "message");
    assert_eq!(
        state["next"],
        "Call sdk_describe with name \"VehicleState\" for the fields of its type."
    );

    // One value of an enum: its number, its comment and its enum. A short name finds it.
    let limited = client
        .ok(
            "sdk_describe",
            json!({"name": "TRIGGER_GAME_ACTION_STATUS_RATE_LIMITED"}),
        )
        .await;
    assert_eq!(limited["kind"], "enum_value");
    assert_eq!(limited["enum"], "TriggerGameActionStatus");
    assert_eq!(
        limited["number"],
        json!(TriggerGameActionStatus::RateLimited as i32),
        "the number is a number, as in the list of the enum's values: {limited}"
    );
    assert!(limited["comment"]
        .as_str()
        .is_some_and(|comment| comment.contains("Triggered too recently")));

    // The service: its file, its comment and every call with its gRPC path.
    let service = client
        .ok("sdk_describe", json!({"name": "GameTelemetryService"}))
        .await;
    assert_eq!(service["kind"], "service");
    assert_eq!(service["file"], "sc/game/telemetry/v1/api.proto");
    assert!(service["comment"]
        .as_str()
        .is_some_and(|comment| comment.contains("authorization: Bearer <passphrase>")));
    let mut calls: Vec<&str> = service["calls"]
        .as_array()
        .expect("calls")
        .iter()
        .map(|call| call["grpc_path"].as_str().expect("a path"))
        .collect();
    calls.sort_unstable();
    assert_eq!(
        calls,
        [
            "/sc.game.telemetry.v1.GameTelemetryService/ListTriggerableActions",
            "/sc.game.telemetry.v1.GameTelemetryService/TelemetryStream",
            "/sc.game.telemetry.v1.GameTelemetryService/TriggerGameAction",
        ]
    );
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn documents_are_served_unchanged_and_say_where_they_come_from() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    let contents = client.ok("sdk_docs", json!({})).await;
    let listed = contents.to_string();
    for id in [
        "telemetry-service",
        "rust-crates",
        "schemas",
        "licence",
        "notice",
        "trademarks",
        "api-proto",
        "types-proto",
    ] {
        assert!(listed.contains(id), "the table of contents lists {id}");
    }

    let section = client
        .text("sdk_docs", json!({"topic": "telemetry-service#passphrase"}))
        .await;
    assert!(section.starts_with("[CIG's SDK sc-5.0.4 | file docs/telemetry-service.md"));
    // The section is the copy's own text, character for character.
    let copy = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("sdk/sc-5.0.4/docs/telemetry-service.md"),
    )
    .expect("the copy");
    let body = section
        .split_once("\n\n")
        .map(|(_, body)| body)
        .expect("a header line, then the text");
    assert!(body.contains("authorization: Bearer <passphrase>"));
    assert!(
        copy.contains(body.trim_end()),
        "the section is cut out of the copy unchanged"
    );

    // The licence is there in full, in parts when it is long.
    let licence = client.text("sdk_docs", json!({"topic": "licence"})).await;
    assert!(licence.contains("Star Citizen Developer Terms"));

    let unknown = client
        .err("sdk_docs", json!({"topic": "nope-nothing"}))
        .await;
    assert!(unknown["next"]
        .as_str()
        .unwrap()
        .contains("table of contents"));
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn guides_are_listed_and_served_from_the_guides_folder() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    let list = client.ok("sdk_guide", json!({})).await;
    let guides = list["guides"].as_array().expect("guides");
    assert!(guides.iter().any(|guide| guide["id"] == "getting-started"));
    for guide in guides {
        assert!(guide["title"]
            .as_str()
            .is_some_and(|title| !title.is_empty()));
    }

    let guide = client
        .text("sdk_guide", json!({"topic": "getting-started"}))
        .await;
    assert!(guide.starts_with("# Getting started"));
    assert!(
        !guide.contains("---\ntitle:"),
        "the header is not part of the guide"
    );

    let unknown = client
        .err("sdk_guide", json!({"topic": "no-such-guide"}))
        .await;
    assert!(unknown["next"]
        .as_str()
        .unwrap()
        .contains("getting-started"));
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_long_guide_comes_in_parts_that_add_up_to_the_whole_guide() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    // The guide every agent reads first is longer than one part.
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("guides/general/building-apps.md"),
    )
    .expect("the guide");
    let whole = sc_blackbox_mcp::api::Guide::parse("general", "building-apps", &source).text;
    let mut read = String::new();
    let mut part = 1;
    loop {
        let text = client
            .text("sdk_guide", json!({"topic": "building-apps", "part": part}))
            .await;
        let cut = format!(
            "\n\n[Cut here. Call sdk_guide again with the same topic and part {} for the rest.]",
            part + 1
        );
        match text.strip_suffix(&cut) {
            Some(this_part) => read.push_str(this_part),
            None => {
                read.push_str(&text);
                break;
            }
        }
        part += 1;
        assert!(part < 10, "the guide never ends");
    }
    assert!(part > 1, "the guide is long enough to come in parts");
    assert_eq!(
        read, whole,
        "the parts are the guide, nothing lost, nothing twice"
    );

    // A part after the last is refused, for a guide and for a document.
    let past = client
        .err(
            "sdk_guide",
            json!({"topic": "building-apps", "part": part + 1}),
        )
        .await;
    assert_eq!(
        past["error"],
        format!("This guide has no part {}.", part + 1)
    );
    assert_eq!(past["next"], "Call sdk_guide again with `part` set to 1.");
    let past = client
        .err("sdk_docs", json!({"topic": "notice", "part": 2}))
        .await;
    assert_eq!(past["error"], "This text has no part 2.");
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_topic_that_names_no_single_section_says_which_ones_it_may_be() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    // Two documents have a section of that name: both are named, as topics to call.
    let two = client.err("sdk_docs", json!({"topic": "passphrase"})).await;
    assert_eq!(
        two["error"],
        "\"passphrase\" matches 2 sections: telemetry-service#passphrase, rust-crates#passphrase."
    );
    assert_eq!(
        two["next"],
        "Call sdk_docs again with one of these as the topic."
    );
    let chosen = client
        .text("sdk_docs", json!({"topic": "rust-crates#passphrase"}))
        .await;
    assert!(chosen
        .starts_with("[CIG's SDK sc-5.0.4 | file docs/rust-crates.md | section \"Passphrase\""));

    // No heading has the word, but some sections hold it in their text.
    let mentioned = client.err("sdk_docs", json!({"topic": "bearer"})).await;
    let error = mentioned["error"].as_str().expect("error");
    assert!(
        error.starts_with("No heading is called \"bearer\", but these sections mention it: "),
        "{error}"
    );
    assert!(error.contains("telemetry-service#passphrase"), "{error}");

    // Part of a heading is enough when only one heading has it.
    let capture = client.text("sdk_docs", json!({"topic": "capture"})).await;
    assert!(
        capture.contains("| section \"Capture files\" |"),
        "{capture}"
    );

    // A document that does not exist, before the #.
    let nowhere = client
        .err("sdk_docs", json!({"topic": "no-such-document#passphrase"}))
        .await;
    assert_eq!(
        nowhere["error"],
        "There is no SDK document named \"no-such-document#passphrase\"."
    );
    assert!(nowhere["next"]
        .as_str()
        .unwrap()
        .contains("table of contents"));
    harness.shut_down().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_heading_of_the_table_of_contents_can_be_asked_for() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    let contents = client.ok("sdk_docs", json!({})).await;
    let mut asked = 0;
    for document in contents["contents"][0]["documents"]
        .as_array()
        .expect("documents")
    {
        let id = document["id"].as_str().expect("an id");
        for heading in document["headings"].as_array().into_iter().flatten() {
            let heading = heading.as_str().expect("a heading").trim();
            let topic = format!("{id}#{heading}");
            let answer = client.call("sdk_docs", json!({"topic": topic})).await;
            // Two sections of one document may share a name: then the answer lists them.
            assert!(
                !answer.is_error || answer.text.contains(" sections: "),
                "{topic}: {}",
                answer.text
            );
            asked += 1;
        }
    }
    assert!(asked > 20, "only {asked} headings were asked for");

    // The word is written both ways in CIG's documents, and either way finds it.
    for topic in ["readme#license", "readme#licence", "readme#License"] {
        let section = client.text("sdk_docs", json!({"topic": topic})).await;
        assert!(section.contains("| section \"License\" |"), "{section}");
    }
    // A text that no heading has is found in the text of the sections.
    let mentioned = client
        .err("sdk_docs", json!({"topic": "asset license"}))
        .await;
    assert!(
        mentioned["error"]
            .as_str()
            .unwrap()
            .contains("these sections mention it: "),
        "{mentioned}"
    );
    harness.shut_down().await;
}

/// The telemetry API's schemas, indexed as the server indexes them.
fn index() -> ReferenceIndex {
    ReferenceIndex::new("telemetry", sc_blackbox_mcp::telemetry::DESCRIPTOR_SET)
        .expect("the descriptor set is read")
}

#[test]
fn a_full_name_is_found_by_the_search() {
    let index = index();
    for item in index.items() {
        // Both the name that `sdk_describe` gives as `full_name`, and the one with the
        // enum in it, as a value is written in some languages.
        for full_name in [&item.protobuf_name, &item.full_name] {
            assert!(
                index
                    .search(full_name)
                    .iter()
                    .any(|found| found.full_name == item.full_name),
                "{full_name}"
            );
        }
    }

    // The way a call is written in gRPC, with and without the slash in front.
    for path in [
        "/sc.game.telemetry.v1.GameTelemetryService/TelemetryStream",
        "sc.game.telemetry.v1.GameTelemetryService/TelemetryStream",
    ] {
        let found = index.search(path);
        assert_eq!(found.len(), 1, "{path}");
        assert_eq!(found[0].name, "GameTelemetryService.TelemetryStream");
    }

    // A slash in any other word stays a slash: a comment has this unit.
    assert!(!index.search("kg/m\u{b3}").is_empty());
    // The package is not part of what is searched: its words do not match every item.
    assert!(index.search("game").len() < index.items().len());
    // A name with a typing mistake gets suggestions, with the package as without it.
    let Lookup::Missing(close) = index.lookup("sc.game.telemetry.v1.VehicleStat") else {
        panic!("nothing has that name");
    };
    assert!(!close.is_empty());
}

#[test]
fn an_enum_value_is_found_by_the_full_name_that_protobuf_gives_it() {
    let index = index();
    let mut seen = 0;
    for enumeration in index.pool().all_enums() {
        for value in enumeration.values() {
            // `package.VALUE`, beside the enum, and the older `package.Enum.VALUE`.
            let inside = format!("{}.{}", enumeration.full_name(), value.name());
            for name in [value.full_name(), &inside] {
                let Lookup::Found(item) = index.lookup(name) else {
                    panic!("{name} is not found");
                };
                let described = index.describe(item);
                assert_eq!(described["kind"], "enum_value", "{name}");
                assert_eq!(described["full_name"], value.full_name(), "{name}");
                assert_eq!(described["number"], value.number(), "{name}");
                assert!(
                    enumeration
                        .full_name()
                        .ends_with(described["enum"].as_str().expect("its enum")),
                    "{name}: {described}"
                );
            }
            seen += 1;
        }
    }
    assert!(seen > 0);

    // The value of an enum inside a message, without the package.
    assert!(matches!(
        index.lookup("VehicleDoorState.DOOR_OPEN_STATE_OPENED"),
        Lookup::Found(item) if item.name == "VehicleDoorState.DoorOpenState.DOOR_OPEN_STATE_OPENED"
    ));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_tool_repeats_a_passphrase_of_the_wrong_type() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    // Every argument that takes a passphrase, whichever tool has it.
    let mut asked = Vec::new();
    for tool in client.tools().await {
        let name = tool["name"].as_str().expect("a name");
        let argument = match name {
            "telemetry_passphrase_check" => "text",
            _ if tool["inputSchema"]["properties"]["passphrase"].is_object() => "passphrase",
            _ => continue,
        };
        for given in [
            json!(["made-up-secret"]),
            json!({"made-up-secret": "made-up-secret"}),
        ] {
            let answer = client.call(name, json!({argument: given})).await;
            assert!(answer.is_error, "{name}: {}", answer.text);
            assert!(answer.text.contains(argument), "{name}: {}", answer.text);
            assert!(!answer.text.contains("made-up"), "{name}: {}", answer.text);
        }
        asked.push(name.to_owned());
    }
    asked.sort_unstable();
    assert_eq!(
        asked,
        [
            "telemetry_connect",
            "telemetry_mock_reconfigure",
            "telemetry_mock_start",
            "telemetry_passphrase_check",
        ]
    );
    harness.shut_down().await;
}

/// Fills every field of a message with a value that is not its default.
fn filled(descriptor: &MessageDescriptor, depth: usize) -> DynamicMessage {
    let mut message = DynamicMessage::new(descriptor.clone());
    for field in descriptor.fields() {
        let single = match field.kind() {
            Kind::Double => ProtoValue::F64(1.5),
            Kind::Float => ProtoValue::F32(2.5),
            Kind::Int32 | Kind::Sint32 | Kind::Sfixed32 => ProtoValue::I32(7),
            Kind::Int64 | Kind::Sint64 | Kind::Sfixed64 => ProtoValue::I64(8),
            Kind::Uint32 | Kind::Fixed32 => ProtoValue::U32(9),
            Kind::Uint64 | Kind::Fixed64 => ProtoValue::U64(10),
            Kind::Bool => ProtoValue::Bool(true),
            Kind::String => ProtoValue::String("made up".to_owned()),
            Kind::Bytes => ProtoValue::Bytes(vec![1u8, 2].into()),
            Kind::Enum(enumeration) => ProtoValue::EnumNumber(
                enumeration
                    .values()
                    .map(|value| value.number())
                    .max()
                    .expect("an enum has values"),
            ),
            Kind::Message(inner) => {
                assert!(depth < 12, "the schemas do not nest this deep");
                ProtoValue::Message(filled(&inner, depth + 1))
            }
        };
        assert!(
            !field.is_map(),
            "the schemas have no maps; extend this test when they do"
        );
        let value = if field.is_list() {
            ProtoValue::List(vec![single])
        } else {
            single
        };
        message.set_field(&field, value);
    }
    message
}

#[test]
fn the_copied_schemas_and_the_pinned_crate_describe_the_same_messages() {
    // A frame with every field of the copied schemas set...
    let descriptor = frames::frame_descriptor();
    let from_copies = filled(&descriptor, 0);
    let bytes = from_copies.encode_to_vec();

    // ...read by the types the pinned crate generated, and written again...
    let typed = TelemetryStreamResponse::decode(bytes.as_slice())
        .expect("the pinned crate reads what the copied schemas describe");
    let again = DynamicMessage::decode(descriptor, typed.encode_to_vec().as_slice())
        .expect("the copied schemas read what the pinned crate writes");

    // ...loses nothing. A field the pinned crate does not know would be dropped on the
    // way, and a field with another type or number would come back changed.
    assert_eq!(from_copies, again);

    // And the other way round: nothing the crate writes is unknown to the copies.
    let json = frames::to_json(&typed);
    let back = frames::from_json(&json).expect("the JSON form is read back");
    assert_eq!(back, typed);
}

#[test]
fn enum_names_and_numbers_agree_with_the_pinned_crate() {
    let pool = frames::pool();
    let check = |full_name: &str, lookup: &dyn Fn(&str) -> Option<i32>| {
        let enumeration = pool
            .get_enum_by_name(full_name)
            .unwrap_or_else(|| panic!("the copied schemas have {full_name}"));
        for value in enumeration.values() {
            assert_eq!(
                lookup(value.name()),
                Some(value.number()),
                "{full_name}.{}",
                value.name()
            );
        }
    };
    check("sc.game.telemetry.v1.TriggerGameActionStatus", &|name| {
        TriggerGameActionStatus::from_str_name(name).map(|value| value as i32)
    });
    check("sc.game.telemetry.v1.GameEvent.GameEventType", &|name| {
        GameEventType::from_str_name(name).map(|value| value as i32)
    });
    check(
        "sc.game.telemetry.v1.VehicleComponentDeploymentState",
        &|name| VehicleComponentDeploymentState::from_str_name(name).map(|value| value as i32),
    );
}

fn copied_files(folder: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            copied_files(&path, found);
        } else {
            found.push(path);
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_copied_sdk_file_is_a_document_the_tools_serve_whole() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sdk/sc-5.0.4");
    let mut files = Vec::new();
    copied_files(&root, &mut files);
    // PROVENANCE.md is this project's own record of what was copied; all else is CIG's.
    files.retain(|file| file.file_name().is_some_and(|name| name != "PROVENANCE.md"));
    assert_eq!(files.len(), 11);

    let documents = sc_blackbox_mcp::telemetry::documents();
    assert_eq!(documents.len(), files.len(), "one document for each copy");
    let mut harness = Harness::start().await;
    let client = &mut harness.client;
    let contents = client.ok("sdk_docs", json!({})).await.to_string();

    for file in &files {
        let relative = file
            .strip_prefix(&root)
            .expect("inside the folder")
            .to_str()
            .expect("a UTF-8 path")
            .replace('\\', "/");
        let on_disk = std::fs::read_to_string(file).expect("the copy");
        let document = documents
            .iter()
            .find(|document| relative.ends_with(document.path.as_str()))
            .unwrap_or_else(|| panic!("no document serves {relative}"));
        assert_eq!(document.text, on_disk, "{relative} is served unchanged");
        assert!(
            contents.contains(&format!("\"{}\"", document.id)),
            "the table of contents lists {}",
            document.id
        );

        // Read it through the tool, part by part: together the parts are the whole file.
        let mut served = String::new();
        let mut part = 1;
        loop {
            let text = client
                .text("sdk_docs", json!({"topic": document.id, "part": part}))
                .await;
            let (header, body) = text
                .split_once("\n\n")
                .expect("a header line, then the text");
            assert!(header.contains("CIG's SDK sc-5.0.4"), "{header}");
            assert!(header.contains(document.path.as_str()), "{header}");
            // A part that is not the last ends with the tool's own line that says how to
            // get the next one. It stands in brackets and is no text of the document.
            let (body, marker) = match body.rsplit_once("\n[Cut here.") {
                Some((body, marker)) => (body, Some(marker)),
                None => (body, None),
            };
            if let Some(marker) = marker {
                assert!(marker.contains(&format!("part {}", part + 1)), "{marker}");
            }
            served.push_str(body);
            served.push('\n');
            if !header.contains(&format!("part {part} of")) {
                break;
            }
            let of: usize = header
                .split(&format!("part {part} of "))
                .nth(1)
                .and_then(|rest| {
                    rest.split(|c: char| !c.is_ascii_digit())
                        .next()
                        .and_then(|number| number.parse().ok())
                })
                .unwrap_or_else(|| panic!("no part count in {header}"));
            if part >= of {
                break;
            }
            part += 1;
        }
        let squeeze = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(
            squeeze(&served),
            squeeze(&on_disk),
            "{relative}: the parts together are the file, word for word"
        );
    }
    harness.shut_down().await;
}

#[tokio::test]
async fn the_games_actions_are_found_and_described_beside_the_schemas() {
    let mut harness = Harness::start().await;
    let client = &mut harness.client;

    let found = client
        .ok("sdk_reference_search", json!({"query": "v_power_toggle"}))
        .await;
    assert_eq!(found["results"][0]["kind"], "action", "{found}");
    assert_eq!(found["results"][0]["name"], "v_power_toggle");

    // A category finds its actions, and "can be held" the ones with a hold.
    let salvage = client
        .ok(
            "sdk_reference_search",
            json!({"query": "spaceship_salvage", "limit": 100}),
        )
        .await;
    assert_eq!(salvage["total"], 16, "{salvage}");

    let ping = client
        .ok("sdk_describe", json!({"name": "v_invoke_ping"}))
        .await;
    assert_eq!(ping["kind"], "action");
    assert_eq!(ping["category"], "spaceship_radar");
    assert_eq!(ping["holdable"], true);
    assert!(ping["source"].as_str().unwrap().contains("snapshot"));
    let gear = client
        .ok("sdk_describe", json!({"name": "v_toggle_landing_system"}))
        .await;
    assert_eq!(gear["changes_catalog_fields"], json!(["gear"]));

    // The SDK names this one, and CIG's list does not have it: the answer says so.
    let stealth = client
        .ok("sdk_describe", json!({"name": "v_master_mode_set_stealth"}))
        .await;
    assert!(stealth["category"].is_null(), "{stealth}");
    assert!(stealth["source"]
        .as_str()
        .unwrap()
        .contains("may not take it"));

    // The names of the schemas stay first.
    let quantum = client
        .ok(
            "sdk_reference_search",
            json!({"query": "quantum", "limit": 100}),
        )
        .await;
    let kinds: Vec<&str> = quantum["results"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["kind"].as_str())
        .collect();
    let first_action = kinds.iter().position(|kind| *kind == "action");
    assert!(first_action.is_some_and(|at| at > 0), "{kinds:?}");
    assert!(kinds[first_action.unwrap()..]
        .iter()
        .all(|kind| *kind == "action"));
}
