// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! Telemetry frames as JSON, and back.
//!
//! A frame is shown with the schema's own field names and enum value names, through the
//! descriptor set (see [`crate::dynjson`]). `null` means the game did not send that part:
//! absent, which is not zero.

use std::sync::LazyLock;

use prost::Message as _;
use prost_reflect::{DescriptorPool, DynamicMessage, MessageDescriptor};
use sc_telemetry_proto::v1::TelemetryStreamResponse;
use serde_json::{json, Map, Value};

use super::{DESCRIPTOR_SET, FRAME_MESSAGE};
use crate::{
    dynjson,
    tool::{clip, ToolError},
};

/// One sentence on how to read a frame's JSON. Sent with every frame.
pub const READING: &str = "null = the game did not send it (absent, not zero). A field that \
cannot be absent shows 0, \"\" or false both for zero and for not sent: sdk_describe says \
which fields can be absent (presence).";

static POOL: LazyLock<DescriptorPool> = LazyLock::new(|| {
    DescriptorPool::decode(DESCRIPTOR_SET).expect("build.rs wrote a valid descriptor set")
});

/// The telemetry schemas.
pub fn pool() -> &'static DescriptorPool {
    &POOL
}

/// The descriptor of the frame message.
pub fn frame_descriptor() -> MessageDescriptor {
    POOL.get_message_by_name(FRAME_MESSAGE)
        .expect("the schemas define the frame message")
}

/// The names of a frame's top-level sections, in schema order: `header`, `vehicle`, ...
pub fn section_names() -> Vec<String> {
    frame_descriptor()
        .fields()
        .map(|field| field.name().to_owned())
        .collect()
}

/// A frame as JSON.
pub fn to_json(frame: &TelemetryStreamResponse) -> Value {
    match DynamicMessage::decode(frame_descriptor(), frame.encode_to_vec().as_slice()) {
        Ok(message) => dynjson::message_to_json(&message),
        Err(error) => json!({ "error": format!("this frame could not be shown: {error}") }),
    }
}

/// Any other message of the telemetry schemas as JSON.
pub fn message_to_json<M: prost::Message>(full_name: &str, message: &M) -> Value {
    dynjson::typed_to_json(pool(), full_name, message)
        .unwrap_or_else(|error| json!({ "error": error }))
}

/// A frame from JSON in the shape [`to_json`] writes. Unknown field names are refused.
pub fn from_json(value: &Value) -> Result<TelemetryStreamResponse, String> {
    let bytes = dynjson::json_to_bytes(&frame_descriptor(), value)?;
    TelemetryStreamResponse::decode(bytes.as_slice()).map_err(|error| error.to_string())
}

/// The top-level sections a frame carries.
pub fn sections_present(frame: &TelemetryStreamResponse) -> Vec<&'static str> {
    let mut present = Vec::new();
    if frame.header.is_some() {
        present.push("header");
    }
    if frame.vehicle.is_some() {
        present.push("vehicle");
    }
    if frame.weapons.is_some() {
        present.push("weapons");
    }
    if frame.events.is_some() {
        present.push("events");
    }
    if frame.actor.is_some() {
        present.push("actor");
    }
    if frame.force_feedback.is_some() {
        present.push("force_feedback");
    }
    if frame.turret.is_some() {
        present.push("turret");
    }
    if frame.game.is_some() {
        present.push("game");
    }
    present
}

/// Cuts a frame's JSON down to the sections asked for.
///
/// A section is a top-level name (`vehicle`) or a dotted path into the frame
/// (`vehicle.state.flight.instruments`). With no sections the whole frame is returned. A
/// path that the schemas do not define is refused; a path that this frame does not carry
/// is `null`.
pub fn select(frame: &TelemetryStreamResponse, sections: &[String]) -> Result<Value, ToolError> {
    let whole = to_json(frame);
    if sections.is_empty() {
        return Ok(whole);
    }
    let mut out = Map::new();
    for section in sections {
        let path = section.trim().trim_matches('.');
        if path.is_empty() {
            continue;
        }
        check_path(path)?;
        let mut current = &whole;
        for step in path.split('.') {
            current = match current {
                Value::Object(map) => map.get(step).unwrap_or(&Value::Null),
                _ => &Value::Null,
            };
        }
        out.insert(path.to_owned(), current.clone());
    }
    Ok(Value::Object(out))
}

/// Checks that a dotted path exists in the schemas, starting at the frame message.
fn check_path(path: &str) -> Result<(), ToolError> {
    let mut message = frame_descriptor();
    let mut walked: Vec<&str> = Vec::new();
    let steps: Vec<&str> = path.split('.').collect();
    for (index, step) in steps.iter().enumerate() {
        let Some(field) = message.get_field_by_name(step) else {
            let names: Vec<String> = message
                .fields()
                .map(|field| field.name().to_owned())
                .collect();
            let place = if walked.is_empty() {
                "A frame".to_owned()
            } else {
                format!("`{}`", walked.join("."))
            };
            return Err(ToolError::new(
                format!(
                    "{place} has no part named `{}` (in the section `{}`).",
                    clip(step, 40),
                    clip(path, 80)
                ),
                format!("Its parts are: {}.", names.join(", ")),
            ));
        };
        walked.push(step);
        match field.kind() {
            prost_reflect::Kind::Message(next) if !field.is_list() => message = next,
            _ if index + 1 < steps.len() => {
                return Err(ToolError::new(
                    format!(
                        "`{}` is a single value or a list, so `{}` cannot go deeper.",
                        walked.join("."),
                        clip(path, 80)
                    ),
                    format!("Use the section `{}`.", walked.join(".")),
                ));
            }
            _ => {}
        }
    }
    Ok(())
}

/// The sequence number of a frame, when it has a header.
pub fn sequence(frame: &TelemetryStreamResponse) -> Option<u64> {
    frame.header.as_ref().map(|header| header.sequence)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sc_telemetry_mock::sample_frames;

    #[test]
    fn sections_come_from_the_schema() {
        assert_eq!(
            section_names(),
            [
                "header",
                "vehicle",
                "weapons",
                "events",
                "actor",
                "force_feedback",
                "turret",
                "game"
            ]
        );
    }

    #[test]
    fn an_absent_section_is_null_and_a_sent_zero_is_zero() {
        let frame = &sample_frames(1)[0];
        let json = to_json(frame);
        assert!(json["vehicle"].is_null(), "no vehicle was sent");
        assert_eq!(json["actor"]["vitals"]["heart_rate"], 60.0);
        // `health` is a sub-message that was not sent: absent.
        assert!(json["actor"]["vitals"]["health"].is_null());
        // `gravity` cannot be absent: it shows zero.
        assert_eq!(json["actor"]["vitals"]["gravity"], 0.0);
    }

    #[test]
    fn a_frame_survives_the_trip_through_json() {
        let frame = &sample_frames(3)[2];
        let back = from_json(&to_json(frame)).expect("round trip");
        assert_eq!(&back, frame);
    }

    #[test]
    fn unknown_names_in_json_are_refused() {
        let error = from_json(&json!({ "vehicle": { "sate": {} } })).expect_err("typo");
        assert!(error.contains("sate"), "{error}");
    }

    #[test]
    fn a_dotted_section_is_cut_out_and_a_wrong_one_names_the_parts() {
        let frame = &sample_frames(1)[0];
        let cut = select(
            frame,
            &["actor.vitals.heart_rate".to_owned(), "vehicle".to_owned()],
        )
        .expect("valid sections");
        assert_eq!(cut["actor.vitals.heart_rate"], 60.0);
        assert!(cut["vehicle"].is_null());

        let error = select(frame, &["actor.vitls".to_owned()]).expect_err("typo");
        assert!(error.next.contains("vitals"), "{error:?}");

        let error = select(frame, &["vehicel".to_owned()]).expect_err("typo at the top");
        assert!(
            error
                .error
                .starts_with("A frame has no part named `vehicel`"),
            "{error:?}"
        );
        assert!(error.next.contains("header, vehicle"), "{error:?}");

        let error = select(frame, &["actor.vitals.heart_rate.bpm".to_owned()])
            .expect_err("a single value has no parts");
        assert_eq!(
            error.error,
            "`actor.vitals.heart_rate` is a single value or a list, so `actor.vitals.heart_rate.bpm` cannot go deeper."
        );
        assert_eq!(error.next, "Use the section `actor.vitals.heart_rate`.");
    }

    #[test]
    fn a_value_the_schemas_do_not_name_is_shown_as_it_came() {
        // A game newer than these schemas can send an event type they do not define: it
        // is shown as its number, not dropped and not renamed.
        let mut frame = from_json(&json!({
            "events": {"events": [{"type": "GAME_EVENT_TYPE_ACTOR_SPAWN"}]}
        }))
        .expect("a frame with an event");
        frame.events.as_mut().expect("events").events[0].r#type = 9999;
        assert_eq!(to_json(&frame)["events"]["events"][0]["type"], 9999);

        // A float that is not finite has no JSON number, so it is shown as text.
        for (value, shown) in [
            (f32::NAN, "NaN"),
            (f32::INFINITY, "Infinity"),
            (f32::NEG_INFINITY, "-Infinity"),
        ] {
            let mut frame = sample_frames(1).remove(0);
            frame
                .actor
                .as_mut()
                .and_then(|actor| actor.vitals.as_mut())
                .expect("vitals")
                .heart_rate = value;
            assert_eq!(to_json(&frame)["actor"]["vitals"]["heart_rate"], shown);
        }
        let travel = sc_telemetry_proto::v1::VehicleQuantumTravel {
            remaining_distance_m: Some(f64::INFINITY),
            ..Default::default()
        };
        let shown = message_to_json("sc.game.telemetry.v1.VehicleQuantumTravel", &travel);
        assert_eq!(shown["remaining_distance_m"], "Infinity");
        assert!(shown["eta_seconds"].is_null(), "not sent: absent");

        let unknown = message_to_json("sc.game.telemetry.v1.NoSuchMessage", &travel);
        assert_eq!(
            unknown["error"],
            "the schemas have no message `sc.game.telemetry.v1.NoSuchMessage`"
        );
    }
}
