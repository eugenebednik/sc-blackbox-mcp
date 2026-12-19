// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! Protobuf messages as JSON, through a descriptor set.
//!
//! A message becomes JSON with the schema's own field names and enum value names. No
//! mapping is written by hand, so a new schema release needs no change here.
//!
//! # Absent and zero are different things
//!
//! In telemetry a missing value does not mean zero: no altitude in space, no vehicle on
//! foot. The JSON keeps the two apart as far as the protocol can:
//!
//! - `null`: the field tracks presence (a sub-message, or a field declared `optional`) and
//!   the sender did not send it. **Absent. Not zero.**
//! - a value, also `0`, `""`, `false` or an enum's `..._UNSPECIFIED` name: for a field that
//!   tracks presence, the sender sent exactly that. For a field that does not track presence,
//!   proto3 puts nothing on the wire for zero, so zero and "not sent" cannot be told apart;
//!   such a field is always shown with its value. `sdk_describe` says for every field
//!   whether it tracks presence.
//! - a repeated field is always an array; empty means no entries.
//! - an enum number the schema does not define is shown as the number.
//! - a float that is not finite is shown as the text `NaN`, `Infinity` or `-Infinity`.

use prost::Message as _;
use prost_reflect::{
    DescriptorPool, DeserializeOptions, DynamicMessage, FieldDescriptor, Kind, MapKey,
    MessageDescriptor, ReflectMessage, Value as ProtoValue,
};
use serde_json::{json, Map, Number, Value};

/// A message as JSON. See the module documentation for how absent and zero are shown.
pub fn message_to_json(message: &DynamicMessage) -> Value {
    let mut out = Map::new();
    for field in message.descriptor().fields() {
        let value = if field.is_list() || field.is_map() {
            convert(&field, &message.get_field(&field))
        } else if field.supports_presence() && !message.has_field(&field) {
            Value::Null
        } else {
            convert(&field, &message.get_field(&field))
        };
        out.insert(field.name().to_owned(), value);
    }
    Value::Object(out)
}

fn convert(field: &FieldDescriptor, value: &ProtoValue) -> Value {
    match value {
        ProtoValue::Bool(flag) => json!(flag),
        ProtoValue::I32(number) => json!(number),
        ProtoValue::I64(number) => json!(number),
        ProtoValue::U32(number) => json!(number),
        ProtoValue::U64(number) => json!(number),
        ProtoValue::F32(number) => float32(*number),
        ProtoValue::F64(number) => float64(*number),
        ProtoValue::String(text) => json!(text),
        ProtoValue::Bytes(bytes) => {
            let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
            json!(format!("0x{hex}"))
        }
        ProtoValue::EnumNumber(number) => match field.kind() {
            Kind::Enum(enumeration) => match enumeration.get_value(*number) {
                Some(named) => json!(named.name()),
                None => json!(number),
            },
            _ => json!(number),
        },
        ProtoValue::Message(message) => message_to_json(message),
        ProtoValue::List(items) => {
            Value::Array(items.iter().map(|item| convert(field, item)).collect())
        }
        ProtoValue::Map(entries) => {
            let mut out = Map::new();
            let value_field = match field.kind() {
                Kind::Message(entry) => entry.map_entry_value_field(),
                _ => field.clone(),
            };
            for (key, entry) in entries {
                let key = match key {
                    MapKey::Bool(key) => key.to_string(),
                    MapKey::I32(key) => key.to_string(),
                    MapKey::I64(key) => key.to_string(),
                    MapKey::U32(key) => key.to_string(),
                    MapKey::U64(key) => key.to_string(),
                    MapKey::String(key) => key.clone(),
                };
                out.insert(key, convert(&value_field, entry));
            }
            Value::Object(out)
        }
    }
}

/// A 32-bit float as the shortest decimal that reads back to it: `1417.3`, not
/// `1417.300048828125`.
fn float32(number: f32) -> Value {
    if !number.is_finite() {
        return non_finite(f64::from(number));
    }
    number
        .to_string()
        .parse::<f64>()
        .ok()
        .and_then(Number::from_f64)
        .map_or(Value::Null, Value::Number)
}

fn float64(number: f64) -> Value {
    if !number.is_finite() {
        return non_finite(number);
    }
    Number::from_f64(number).map_or(Value::Null, Value::Number)
}

fn non_finite(number: f64) -> Value {
    if number.is_nan() {
        json!("NaN")
    } else if number > 0.0 {
        json!("Infinity")
    } else {
        json!("-Infinity")
    }
}

/// Decodes `bytes` as the message `full_name` of `pool` and returns it as JSON.
pub fn bytes_to_json(
    pool: &DescriptorPool,
    full_name: &str,
    bytes: &[u8],
) -> Result<Value, String> {
    let descriptor = pool
        .get_message_by_name(full_name)
        .ok_or_else(|| format!("the schemas have no message `{full_name}`"))?;
    let message = DynamicMessage::decode(descriptor, bytes).map_err(|error| error.to_string())?;
    Ok(message_to_json(&message))
}

/// Turns any generated SDK message into JSON through the descriptor set.
pub fn typed_to_json<M: prost::Message>(
    pool: &DescriptorPool,
    full_name: &str,
    message: &M,
) -> Result<Value, String> {
    bytes_to_json(pool, full_name, &message.encode_to_vec())
}

/// Builds a message from JSON in the shape [`message_to_json`] writes: schema field names,
/// enum value names (or numbers), `null` or a missing key for "absent". Unknown field names
/// are refused, with the message they were found in.
pub fn json_to_bytes(descriptor: &MessageDescriptor, value: &Value) -> Result<Vec<u8>, String> {
    let options = DeserializeOptions::new().deny_unknown_fields(true);
    let message = DynamicMessage::deserialize_with_options(descriptor.clone(), value, &options)
        .map_err(|error| error.to_string())?;
    Ok(message.encode_to_vec())
}

/// Counts the fields, at any depth, that arrived on the wire but are not in the schemas.
/// More than zero means the sender uses a newer schema than this build.
pub fn unknown_field_count(message: &DynamicMessage) -> usize {
    let mut count = message.unknown_fields().count();
    for (_, value) in message.fields() {
        count += unknown_in(value);
    }
    count
}

fn unknown_in(value: &ProtoValue) -> usize {
    match value {
        ProtoValue::Message(message) => unknown_field_count(message),
        ProtoValue::List(items) => items.iter().map(unknown_in).sum(),
        ProtoValue::Map(entries) => entries.values().map(unknown_in).sum(),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prost_reflect::prost_types::{
        field_descriptor_proto::{Label, Type},
        DescriptorProto, FieldDescriptorProto, FileDescriptorProto, FileDescriptorSet,
        MessageOptions,
    };

    fn field(name: &str, number: i32, label: Label, kind: Type) -> FieldDescriptorProto {
        FieldDescriptorProto {
            name: Some(name.to_owned()),
            number: Some(number),
            label: Some(label as i32),
            r#type: Some(kind as i32),
            json_name: Some(name.to_owned()),
            ..FieldDescriptorProto::default()
        }
    }

    fn map_field(name: &str, number: i32, entry: &str) -> FieldDescriptorProto {
        FieldDescriptorProto {
            type_name: Some(format!(".made.up.v1.Gadget.{entry}")),
            ..field(name, number, Label::Repeated, Type::Message)
        }
    }

    fn map_entry(name: &str, key: Type, value: Type) -> DescriptorProto {
        DescriptorProto {
            name: Some(name.to_owned()),
            field: vec![
                field("key", 1, Label::Optional, key),
                field("value", 2, Label::Optional, value),
            ],
            options: Some(MessageOptions {
                map_entry: Some(true),
                ..MessageOptions::default()
            }),
            ..DescriptorProto::default()
        }
    }

    /// A made-up schema with the kinds of field that the telemetry schemas do not use
    /// today, as another API of the SDK may: bytes and maps.
    fn gadget() -> MessageDescriptor {
        let gadget = DescriptorProto {
            name: Some("Gadget".to_owned()),
            field: vec![
                field("blob", 1, Label::Optional, Type::Bytes),
                map_field("counts", 2, "CountsEntry"),
                map_field("names", 3, "NamesEntry"),
                field("ratio", 4, Label::Optional, Type::Double),
            ],
            nested_type: vec![
                map_entry("CountsEntry", Type::String, Type::Uint32),
                map_entry("NamesEntry", Type::Int32, Type::String),
            ],
            ..DescriptorProto::default()
        };
        let file = FileDescriptorProto {
            name: Some("made/up/v1/gadget.proto".to_owned()),
            package: Some("made.up.v1".to_owned()),
            message_type: vec![gadget],
            syntax: Some("proto3".to_owned()),
            ..FileDescriptorProto::default()
        };
        let set = FileDescriptorSet { file: vec![file] };
        DescriptorPool::decode(set.encode_to_vec().as_slice())
            .expect("the made-up schema is valid")
            .get_message_by_name("made.up.v1.Gadget")
            .expect("the message is there")
    }

    #[test]
    fn bytes_are_shown_as_hex_and_a_map_as_an_object_keyed_by_text() {
        let descriptor = gadget();
        let mut message = DynamicMessage::new(descriptor.clone());
        message.set_field_by_name(
            "blob",
            ProtoValue::Bytes(prost::bytes::Bytes::from_static(&[0x00, 0x2a, 0xff])),
        );
        message.set_field_by_name(
            "counts",
            ProtoValue::Map(
                [(MapKey::String("ships".to_owned()), ProtoValue::U32(3))]
                    .into_iter()
                    .collect(),
            ),
        );
        message.set_field_by_name(
            "names",
            ProtoValue::Map(
                [(MapKey::I32(-7), ProtoValue::String("seven".to_owned()))]
                    .into_iter()
                    .collect(),
            ),
        );
        message.set_field_by_name("ratio", ProtoValue::F64(f64::NAN));

        let shown = message_to_json(&message);
        assert_eq!(
            shown,
            json!({
                "blob": "0x002aff",
                "counts": {"ships": 3},
                "names": {"-7": "seven"},
                "ratio": "NaN",
            })
        );
        // An empty map is an empty object, never null.
        let empty = message_to_json(&DynamicMessage::new(descriptor));
        assert_eq!(empty["counts"], json!({}));
        assert_eq!(empty["blob"], "0x");
    }
}
