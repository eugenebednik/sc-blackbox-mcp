// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! Reading: the newest frame, the SDK's field catalog, samples over time, events and the
//! tracked contract.
//!
//! Two ways to read a value are offered, and both are the SDK's own:
//!
//! - the raw frame, as JSON with the schema's names (`telemetry_frame`);
//! - the SDK's field catalog (`telemetry_field_catalog`, `telemetry_fields`,
//!   `telemetry_sample`): 138 named fields, each with a label, a unit, display rules and an
//!   accessor. A client that formats through the catalog shows the same text as CIG's own
//!   tools.
//!
//! In both, "no data" is its own state and never zero.

use std::{sync::Arc, time::Duration};

use sc_field_catalog::{
    digest, field, fixed_point, format, short, Access, Compact, CompactStyle, FieldDef, Kind,
    Limits, Sentinel, Shape, Source, Summarize, Surface, Transform, Value as FieldValue, FIELDS,
    NO_DATA,
};
use sc_telemetry_client::ConnectionStatus;
use sc_telemetry_proto::v1::TelemetryStreamResponse;
use serde_json::{json, Map, Number, Value};

use super::{
    connection::{status_name, Connection, EntryKind},
    frames::{self, READING},
    Telemetry,
};
use crate::tool::{clip, ArgSpec, Args, Reply, ToolDef, ToolError, ToolResult};

/// The longest a reading tool waits or samples.
const MAX_WAIT_MS: u64 = 10_000;

/// The most changes `telemetry_sample` lists for one field. It counts the ones after.
const MAX_CHANGES: usize = 60;

/// Why there is no frame, as an error with its next step.
fn no_frame(connection: &Connection) -> ToolError {
    let status = connection.status();
    match status {
        ConnectionStatus::Connected => ToolError::new(
            "The connection is open, but no frame has arrived yet. A game that is not in a session may send few frames.",
            "Call telemetry_frame with wait_ms set, for example 3000. With the fake game, check telemetry_mock_status: it may have no frames. If a game stays silent, telemetry_disconnect and telemetry_connect open a new stream.",
        ),
        other => ToolError::new(
            format!(
                "There is no frame, because the connection is \"{}\". The SDK clears the newest frame whenever a session ends.",
                status_name(&other)
            ),
            "Call telemetry_status: it says why and what to do.",
        ),
    }
}

/// The newest frame of the connection.
fn newest_frame(connection: &Connection) -> Result<TelemetryStreamResponse, ToolError> {
    connection.frame().ok_or_else(|| no_frame(connection))
}

/// Whether `frame` is `before`, sent again: it has the same sequence number (the schema says
/// so) or, when neither has a header, the same content.
fn sent_again(before: &TelemetryStreamResponse, frame: &TelemetryStreamResponse) -> bool {
    match (frames::sequence(before), frames::sequence(frame)) {
        (None, None) => before == frame,
        (before, now) => before == now,
    }
}

/// Waits up to `wait` for a frame that is newer than the one there now: the same frame sent
/// again is not. With `wait` zero and no frame yet, waits up to two seconds for the first one.
async fn wait_for_frame(
    connection: &Connection,
    wait: Duration,
) -> Result<(TelemetryStreamResponse, bool), ToolError> {
    let mut receiver = connection.receivers.frames.clone();
    let mut before = receiver.borrow_and_update().clone();
    let wait = if wait.is_zero() && before.is_none() {
        Duration::from_secs(2)
    } else {
        wait
    };
    if wait.is_zero() {
        return newest_frame(connection).map(|frame| (frame, false));
    }
    let waiting = async {
        loop {
            if receiver.changed().await.is_err() {
                return false;
            }
            match (&before, &*receiver.borrow_and_update()) {
                (Some(before), Some(frame)) if sent_again(before, frame) => {}
                (_, Some(_)) => return true,
                // The session ended: whatever the next one sends is new.
                (_, None) => before = None,
            }
        }
    };
    let fresh = tokio::time::timeout(wait, waiting).await.unwrap_or(false);
    newest_frame(connection).map(|frame| (frame, fresh))
}

async fn frame_tool(state: Arc<Telemetry>, args: Args) -> ToolResult {
    let connection = state.require_connection()?;
    let sections = args.str_list("sections")?.unwrap_or_default();
    let wait = Duration::from_millis(args.u64_in("wait_ms", 0, 0, MAX_WAIT_MS)?);
    let (frame, fresh) = wait_for_frame(&connection, wait).await?;
    let shown = frames::select(&frame, &sections)?;
    let present = frames::sections_present(&frame);
    let absent: Vec<String> = frames::section_names()
        .into_iter()
        .filter(|name| !present.contains(&name.as_str()))
        .collect();
    let mut out = Map::new();
    out.insert("from".into(), json!(connection.target.as_str()));
    out.insert(
        "sequence".into(),
        frames::sequence(&frame).map_or(Value::Null, |sequence| json!(sequence)),
    );
    if !wait.is_zero() {
        out.insert(
            "waited".into(),
            json!(if fresh {
                "a newer frame arrived"
            } else {
                "no newer frame arrived in that time: this is the last one"
            }),
        );
    }
    out.insert("sections_present".into(), json!(present));
    out.insert("sections_absent".into(), json!(absent));
    out.insert("frame".into(), shown);
    out.insert("reading".into(), json!(READING));
    if connection.target == super::status::Target::Game {
        out.insert("privacy".into(), json!(PRIVACY));
    }
    Ok(Reply::Json(Value::Object(out)))
}

/// What every answer with a real game's data says.
pub const PRIVACY: &str = "This is the player's own data from their game. It stays on this computer: do not send it anywhere.";

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Scalar => "scalar",
        Kind::Ratio01 => "ratio01",
        Kind::Gauge => "gauge",
        Kind::Enum => "enum",
        Kind::Bool => "bool",
        Kind::Count => "count",
    }
}

fn kind_meaning(kind: Kind) -> &'static str {
    match kind {
        Kind::Scalar => "a continuous number",
        Kind::Ratio01 => "a fraction from 0 to 1, usually shown as a percentage",
        Kind::Gauge => "a current value with a maximum; the text shows the current value",
        Kind::Enum => {
            "symbolic text: an enum of the schema, a text, or an installed/on/off setting"
        }
        Kind::Bool => "on or off",
        Kind::Count => "a whole number",
    }
}

fn access_name(access: Access) -> &'static str {
    match access {
        Access::ReadOnly => "read_only",
        Access::Toggle { .. } => "toggle",
        Access::Cycle { .. } => "cycle",
    }
}

fn access_json(access: Access) -> Value {
    match access {
        Access::ReadOnly => json!({ "kind": "read_only" }),
        Access::Toggle { action, invert } => json!({
            "kind": "toggle",
            "action": action,
            "invert": invert,
            "note": if invert {
                "The action names the opposite of what the field reads: firing it turns the field off."
            } else {
                "The action flips the field."
            },
        }),
        Access::Cycle { forward, back } => json!({
            "kind": "cycle",
            "forward": forward,
            "back": back,
        }),
    }
}

fn source_json(source: Source) -> Value {
    match source {
        Source::Path(path) => json!({ "path": path }),
        Source::Extract(name) => json!({ "extractor": name }),
    }
}

fn shape_name(shape: Shape) -> &'static str {
    match shape {
        Shape::F32 => "f32",
        Shape::Bool => "bool",
        Shape::I32 => "i32",
        Shape::I64 => "i64",
        Shape::U32 => "u32",
        Shape::Str => "text",
        Shape::Enum(_) => "enum",
        Shape::Gauge => "gauge (current, max)",
        Shape::Availability => "availability (enabled, active)",
    }
}

fn limits_json(limits: &Limits) -> Value {
    if limits.is_empty() {
        return Value::Null;
    }
    let mut out = Map::new();
    for (name, value) in [
        ("warning", limits.warning),
        ("danger", limits.danger),
        ("critical", limits.critical),
    ] {
        if let Some(value) = value {
            out.insert(name.into(), json!(value));
        }
    }
    Value::Object(out)
}

fn pairs_json(pairs: &[(&str, &str)]) -> Value {
    let mut out = Map::new();
    for (from, to) in pairs {
        out.insert((*from).to_owned(), json!(to));
    }
    Value::Object(out)
}

fn row(def: &FieldDef) -> Value {
    let mut out = Map::new();
    out.insert("id".into(), json!(def.id));
    out.insert("label".into(), json!(def.long_label.unwrap_or(def.label)));
    out.insert("kind".into(), json!(kind_name(def.kind)));
    if let Some(unit) = def.unit {
        out.insert("unit".into(), json!(unit));
    }
    match def.source {
        Source::Path(path) => out.insert("path".into(), json!(path)),
        Source::Extract(name) => out.insert("extractor".into(), json!(name)),
    };
    match def.access {
        Access::ReadOnly => {}
        other => {
            out.insert("access".into(), access_json(other));
        }
    }
    Value::Object(out)
}

/// Every display rule of one catalog field.
fn details(def: &FieldDef) -> Value {
    let mut out = Map::new();
    out.insert("id".into(), json!(def.id));
    out.insert("label".into(), json!(def.label));
    out.insert("long_label".into(), json!(def.long_label));
    out.insert("unit".into(), json!(def.unit));
    out.insert("kind".into(), json!(kind_name(def.kind)));
    out.insert("kind_means".into(), json!(kind_meaning(def.kind)));
    out.insert("source".into(), source_json(def.source));
    out.insert("access".into(), access_json(def.access));
    out.insert("reads".into(), json!(shape_name(def.shape)));
    if let Some(states) = def.states() {
        out.insert(
            "states".into(),
            json!(states
                .iter()
                .map(|state| {
                    // What the SDK's `format` shows for this state. `Value::enum_at`
                    // builds the value the way the catalog's own accessors do.
                    let value = FieldValue::enum_at(states, state.ordinal);
                    json!({
                        "ordinal": state.ordinal,
                        "name": state.name,
                        "shown": format(def, value, Surface::Title),
                    })
                })
                .collect::<Vec<_>>()),
        );
    }
    out.insert("is_textual".into(), json!(def.is_textual()));
    out.insert("precision".into(), json!(def.precision));
    if let Some(Transform { multiply }) = def.transform {
        out.insert("transform".into(), json!({ "multiply": multiply }));
    }
    if let Some(deadband) = def.deadband {
        out.insert("deadband".into(), json!(deadband));
    }
    if let Some(Sentinel {
        abs_ge,
        also_non_finite,
        render,
    }) = def.sentinel
    {
        out.insert(
            "sentinel".into(),
            json!({ "abs_ge": abs_ge, "also_non_finite": also_non_finite, "render": render }),
        );
    }
    if let Some(text) = def.zero_sentinel {
        out.insert("zero_sentinel".into(), json!(text));
    }
    if let Some(rule) = def.summarize {
        out.insert(
            "summarize".into(),
            match rule {
                Summarize::Scale {
                    threshold,
                    divisor,
                    suffix,
                    precision,
                } => json!({
                    "rule": "scale", "threshold": threshold, "divisor": divisor,
                    "suffix": suffix, "precision": precision,
                }),
                Summarize::Duration => {
                    json!({ "rule": "duration", "shows": "m:ss, or h:mm:ss from an hour" })
                }
                Summarize::Distance => {
                    json!({ "rule": "distance", "shows": "m, km, Mm, Gm as the in-game HUD" })
                }
            },
        );
    }
    if let Some(Compact {
        precision,
        summarize_precision,
        style,
    }) = def.compact
    {
        out.insert(
            "compact_on_a_key".into(),
            json!({
                "precision": precision,
                "summarize_precision": summarize_precision,
                "style": style.map(|style| match style {
                    CompactStyle::SiSuffix => "si_suffix: three significant digits with k, M, B or T",
                }),
            }),
        );
    }
    if !def.words.is_empty() {
        out.insert("words".into(), pairs_json(def.words));
    }
    if !def.levels.is_empty() {
        out.insert("levels".into(), json!(def.levels));
    }
    if !def.short.is_empty() {
        out.insert("short_on_a_key".into(), pairs_json(def.short));
    }
    out.insert("low_limits".into(), limits_json(&def.low));
    out.insert("high_limits".into(), limits_json(&def.high));
    out.insert(
        "order_of_rules".into(),
        json!("sentinel, transform, deadband, summarize, precision, unit"),
    );
    Value::Object(out)
}

fn matches_query(def: &FieldDef, words: &[String]) -> bool {
    let source = match def.source {
        Source::Path(path) => path,
        Source::Extract(name) => name,
    };
    let actions = match def.access {
        Access::ReadOnly => String::new(),
        Access::Toggle { action, .. } => action.to_owned(),
        Access::Cycle { forward, back } => format!("{forward} {back}"),
    };
    let haystack = format!(
        "{} {} {} {} {} {}",
        def.id,
        def.label,
        def.long_label.unwrap_or_default(),
        source,
        def.unit.unwrap_or_default(),
        actions
    )
    .to_lowercase();
    words.iter().all(|word| haystack.contains(word.as_str()))
}

async fn catalog_tool(_state: Arc<Telemetry>, args: Args) -> ToolResult {
    let query = args.str("query")?.unwrap_or_default();
    let words: Vec<String> = query
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    let kind = args.str("kind")?;
    let access = args.str("access")?;
    let limit = args.u64_in("limit", 40, 1, 500)? as usize;
    let want_details = args.flag("details", false)?;

    // An exact id wins over everything else.
    let exact = if words.len() == 1 {
        field(query.trim())
    } else {
        None
    };
    let found: Vec<&FieldDef> = match exact {
        Some(def) => vec![def],
        None => FIELDS
            .iter()
            .filter(|def| {
                kind.as_deref()
                    .is_none_or(|kind| kind_name(def.kind) == kind)
            })
            .filter(|def| {
                access
                    .as_deref()
                    .is_none_or(|access| access_name(def.access) == access)
            })
            .filter(|def| matches_query(def, &words))
            .collect(),
    };
    if found.is_empty() {
        return Err(ToolError::new(
            format!(
                "No field of the catalog matches (query \"{}\"{}{}).",
                clip(&query, 60),
                kind.map(|kind| format!(", kind {kind}")).unwrap_or_default(),
                access.map(|access| format!(", access {access}")).unwrap_or_default(),
            ),
            "Use fewer or shorter words: the query is matched against the id, the labels, the schema path, the unit and the action names. Call it with no arguments for the first fields.",
        ));
    }
    let detailed = want_details || found.len() == 1;
    let cap = if detailed { limit.min(12) } else { limit };
    let shown: Vec<Value> = found
        .iter()
        .take(cap)
        .map(|def| if detailed { details(def) } else { row(def) })
        .collect();
    let mut out = Map::new();
    out.insert("catalog_fields".into(), json!(FIELDS.len()));
    out.insert("matching".into(), json!(found.len()));
    out.insert("shown".into(), json!(shown.len()));
    out.insert("fields".into(), Value::Array(shown));
    out.insert(
        "next".into(),
        json!(if found.len() > cap {
            format!(
                "{} fields match and {cap} are shown. Narrow it with query, kind or access{}. Read values with telemetry_fields.",
                found.len(),
                if detailed { " (with details, at most 12 are shown)" } else { ", or raise limit" }
            )
        } else if detailed {
            "Read values with telemetry_fields and these ids.".to_owned()
        } else {
            "Set details to true (and narrow the query) for every display rule of a field. Read values with telemetry_fields.".to_owned()
        }),
    );
    Ok(Reply::Json(Value::Object(out)))
}

fn parse_surface(args: &Args) -> Result<Surface, ToolError> {
    Ok(match args.str("surface")?.as_deref() {
        Some("key") => Surface::Key,
        Some("touch") => Surface::Touch,
        _ => Surface::Title,
    })
}

fn surface_name(surface: Surface) -> &'static str {
    match surface {
        Surface::Key => "key",
        Surface::Touch => "touch",
        Surface::Title => "title",
    }
}

fn number(value: f64) -> Value {
    if value.is_finite() {
        Number::from_f64(value).map_or(Value::Null, Value::Number)
    } else if value.is_nan() {
        json!("NaN")
    } else if value > 0.0 {
        json!("Infinity")
    } else {
        json!("-Infinity")
    }
}

fn float32(value: f32) -> Value {
    if value.is_finite() {
        value.to_string().parse::<f64>().map_or(Value::Null, number)
    } else {
        number(f64::from(value))
    }
}

/// The raw value the catalog read, as JSON. Every variant of the catalog's `Value`.
fn raw_json(value: FieldValue<'_>) -> Value {
    match value {
        FieldValue::F32(v) => float32(v),
        FieldValue::Bool(v) => json!(v),
        FieldValue::I32(v) => json!(v),
        FieldValue::I64(v) => json!(v),
        FieldValue::U32(v) => json!(v),
        FieldValue::Str(v) => json!(v),
        FieldValue::Enum { ordinal, name } => json!({ "ordinal": ordinal, "name": name }),
        FieldValue::Gauge { current, max } => {
            json!({ "current": float32(current), "max": float32(max) })
        }
        FieldValue::Availability { enabled, active } => {
            json!({ "enabled": enabled, "active": active })
        }
    }
}

/// A 32-bit float widened through its shortest decimal form: 14904.4, not
/// 14904.400390625.
fn widen(value: f32) -> f64 {
    value
        .to_string()
        .parse::<f64>()
        .unwrap_or_else(|_| f64::from(value))
}

/// A number after the catalog's scale, without the noise of the multiplication: 93.3, not
/// 93.30000000000001. Twelve significant digits are kept.
fn tidy(value: f64) -> f64 {
    if !value.is_finite() || value == 0.0 {
        return value;
    }
    format!("{value:.11e}").parse().unwrap_or(value)
}

/// The value in the unit shown: the raw value times the field's `transform`, for a number
/// and for both ends of a gauge. Every other value, and a field without a transform, is
/// the raw value.
fn shown_json(def: &FieldDef, value: FieldValue<'_>) -> Value {
    let Some(transform) = def.transform else {
        return raw_json(value);
    };
    let scale = |raw: f64| number(tidy(raw * transform.multiply));
    match value {
        FieldValue::F32(v) => scale(widen(v)),
        FieldValue::I32(v) => scale(f64::from(v)),
        FieldValue::U32(v) => scale(f64::from(v)),
        FieldValue::I64(v) => scale(v as f64),
        FieldValue::Gauge { current, max } => {
            json!({ "current": scale(widen(current)), "max": scale(widen(max)) })
        }
        _ => raw_json(value),
    }
}

/// The number a limit is compared with: the raw value after the field's `transform`.
fn shown_number(def: &FieldDef, value: FieldValue<'_>) -> Option<f64> {
    let raw = match value {
        FieldValue::F32(v) => widen(v),
        FieldValue::I32(v) => f64::from(v),
        FieldValue::U32(v) => f64::from(v),
        FieldValue::I64(v) => v as f64,
        FieldValue::Gauge { current, .. } => widen(current),
        _ => return None,
    };
    if !raw.is_finite() {
        return None;
    }
    Some(raw * def.transform.map_or(1.0, |transform| transform.multiply))
}

/// Which limit of the catalog the value has crossed, if any: `low` trips at or below,
/// `high` at or above, in the units shown.
fn limit_state(def: &FieldDef, value: FieldValue<'_>) -> Option<&'static str> {
    let shown = shown_number(def, value)?;
    let crossed = |limit: Option<f64>, low: bool| {
        limit.is_some_and(|limit| if low { shown <= limit } else { shown >= limit })
    };
    for (name, low, high) in [
        ("critical", def.low.critical, def.high.critical),
        ("danger", def.low.danger, def.high.danger),
        ("warning", def.low.warning, def.high.warning),
    ] {
        if crossed(low, true) {
            return Some(match name {
                "critical" => "critical (low)",
                "danger" => "danger (low)",
                _ => "warning (low)",
            });
        }
        if crossed(high, false) {
            return Some(match name {
                "critical" => "critical (high)",
                "danger" => "danger (high)",
                _ => "warning (high)",
            });
        }
    }
    None
}

/// The ids closest to a wrong id.
fn close_ids(wrong: &str) -> Vec<&'static str> {
    let wrong = wrong.to_lowercase();
    let mut close: Vec<&'static str> = FIELDS
        .iter()
        .filter(|def| {
            def.id.contains(wrong.as_str())
                || wrong.contains(def.id)
                || def.label.to_lowercase().contains(wrong.as_str())
        })
        .map(|def| def.id)
        .collect();
    close.truncate(6);
    close
}

/// Resolves ids to catalog fields. Returns the fields and, for each unknown id, the ids
/// that come close.
fn resolve_ids(ids: &[String]) -> (Vec<&'static FieldDef>, Map<String, Value>) {
    let mut defs = Vec::new();
    let mut unknown = Map::new();
    for id in ids {
        let id = id.trim();
        if id.is_empty() {
            continue;
        }
        match field(id) {
            Some(def) => {
                if !defs.iter().any(|known: &&FieldDef| known.id == def.id) {
                    defs.push(def);
                }
            }
            None => {
                unknown.insert(clip(id, 40), json!(close_ids(id)));
            }
        }
    }
    (defs, unknown)
}

fn unknown_ids_error(unknown: &Map<String, Value>) -> ToolError {
    let names: Vec<&str> = unknown.keys().map(String::as_str).collect();
    let close: Vec<String> = unknown
        .iter()
        .filter_map(|(id, close)| {
            let close: Vec<&str> = close.as_array()?.iter().filter_map(Value::as_str).collect();
            (!close.is_empty()).then(|| format!("{id}: {}", close.join(", ")))
        })
        .collect();
    ToolError::new(
        format!("The field catalog has no id {}.", names.join(", ")),
        if close.is_empty() {
            "Find ids with telemetry_field_catalog and a query word.".to_owned()
        } else {
            format!(
                "Close ids are {}. Find others with telemetry_field_catalog.",
                close.join("; ")
            )
        },
    )
}

async fn fields_tool(state: Arc<Telemetry>, args: Args) -> ToolResult {
    let connection = state.require_connection()?;
    let surface = parse_surface(&args)?;
    let ids = args.str_list("ids")?.unwrap_or_default();
    let (defs, unknown) = resolve_ids(&ids);
    if defs.is_empty() && !unknown.is_empty() {
        return Err(unknown_ids_error(&unknown));
    }
    let frame = newest_frame(&connection)?;

    let mut out = Map::new();
    out.insert("from".into(), json!(connection.target.as_str()));
    out.insert(
        "sequence".into(),
        frames::sequence(&frame).map_or(Value::Null, |sequence| json!(sequence)),
    );
    out.insert("surface".into(), json!(surface_name(surface)));

    let mut fields_out = Map::new();
    let mut no_data: Vec<&str> = Vec::new();
    let all = defs.is_empty();
    let chosen: Vec<&FieldDef> = if all { FIELDS.iter().collect() } else { defs };
    for def in chosen {
        match def.read(&frame) {
            None => {
                if all {
                    no_data.push(def.id);
                } else {
                    fields_out.insert(
                        def.id.to_owned(),
                        json!({ "text": NO_DATA, "no_data": true }),
                    );
                }
            }
            Some(value) => {
                let text = format(def, value, surface);
                if all {
                    // Compact: the text only.
                    fields_out.insert(def.id.to_owned(), json!(text));
                } else {
                    let mut entry = Map::new();
                    entry.insert("text".into(), json!(text));
                    entry.insert("value".into(), shown_json(def, value));
                    if let Some(unit) = def.unit {
                        entry.insert("unit".into(), json!(unit));
                    }
                    if def.transform.is_some() {
                        entry.insert("raw".into(), raw_json(value));
                    }
                    if let Some(limit) = limit_state(def, value) {
                        entry.insert("limit".into(), json!(limit));
                    }
                    fields_out.insert(def.id.to_owned(), Value::Object(entry));
                }
            }
        }
    }
    out.insert("fields".into(), Value::Object(fields_out));
    if all {
        out.insert("no_data".into(), json!(no_data));
        out.insert(
            "reading".into(),
            json!(format!(
                "Each field is the text the SDK's catalog formats for this surface. The ids under no_data read nothing from this frame: show them as \"{NO_DATA}\", never as zero. Pass ids for the numbers, units and limits."
            )),
        );
    } else {
        out.insert(
            "reading".into(),
            json!(format!(
                "text is what the SDK's catalog formats for this surface. value is the same reading as data: a number in unit (a gauge has current and max), or the enum, flag or text. raw is there only for a field the catalog scales to unit, such as speed from metres per second to km/h: it is the number as the frame carries it, in the schema's unit. no_data means the frame does not carry the value: show \"{NO_DATA}\", never zero. limit is this tool's reading of the catalog's low and high limits."
            )),
        );
        if !unknown.is_empty() {
            out.insert("unknown_ids".into(), Value::Object(unknown));
            out.insert(
                "unknown_ids_note".into(),
                json!("The field catalog has no field with these ids. Each one lists the ids that come close; an empty list means none does. Find ids with telemetry_field_catalog and a query word."),
            );
        }
    }
    if connection.target == super::status::Target::Game {
        out.insert("privacy".into(), json!(PRIVACY));
    }
    Ok(Reply::Json(Value::Object(out)))
}

async fn sample_tool(state: Arc<Telemetry>, args: Args) -> ToolResult {
    let connection = state.require_connection()?;
    let surface = parse_surface(&args)?;
    let ids = args.str_list("ids")?.unwrap_or_default();
    let (defs, unknown) = resolve_ids(&ids);
    if !unknown.is_empty() {
        return Err(unknown_ids_error(&unknown));
    }
    if defs.is_empty() {
        return Err(ToolError::new(
            "telemetry_sample needs at least one field id.",
            "Pass ids, for example [\"speed\", \"alt\"]. Find ids with telemetry_field_catalog.",
        ));
    }
    if defs.len() > 20 {
        return Err(ToolError::new(
            format!(
                "telemetry_sample takes at most 20 ids; {} were given.",
                defs.len()
            ),
            "Sample fewer fields at a time.",
        ));
    }
    let duration = Duration::from_millis(args.u64_in("duration_ms", 2000, 100, MAX_WAIT_MS)?);
    let interval = Duration::from_millis(args.u64_in("interval_ms", 200, 20, 5000)?);
    newest_frame(&connection)?;

    struct Track {
        last_digest: Option<String>,
        changes: Vec<Value>,
        changes_left_out: u32,
        min: Option<f64>,
        max: Option<f64>,
        no_data_samples: u32,
    }
    let mut tracks: Vec<Track> = defs
        .iter()
        .map(|_| Track {
            last_digest: None,
            changes: Vec::new(),
            changes_left_out: 0,
            min: None,
            max: None,
            no_data_samples: 0,
        })
        .collect();

    // The clock starts at the first sample, so the first change is at 0 milliseconds.
    let mut started: Option<tokio::time::Instant> = None;
    let mut ticker = tokio::time::interval(interval);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut samples = 0u32;
    let mut without_frame = 0u32;
    let mut sequences: (Option<u64>, Option<u64>) = (None, None);
    loop {
        let at = match started {
            Some(started) => {
                // The end of the time ends the wait too: the next reading may be due long
                // after it. One that was due in time counts, also when it comes a
                // millisecond late.
                let end = started + duration;
                match tokio::time::timeout_at(end, ticker.tick()).await {
                    Ok(due) if due <= end => started.elapsed(),
                    _ => break,
                }
            }
            None => {
                ticker.tick().await;
                started = Some(tokio::time::Instant::now());
                Duration::ZERO
            }
        };
        samples += 1;
        let Some(frame) = connection.frame() else {
            without_frame += 1;
            continue;
        };
        if let Some(sequence) = frames::sequence(&frame) {
            sequences.0.get_or_insert(sequence);
            sequences.1 = Some(sequence);
        }
        for (def, track) in defs.iter().zip(tracks.iter_mut()) {
            let value = def.read(&frame);
            // The SDK's `digest` is the text a surface shows: a change in it is a change
            // on screen.
            let shown =
                value.map_or_else(|| NO_DATA.to_owned(), |value| digest(def, value, surface));
            match value {
                None => track.no_data_samples += 1,
                Some(value) => {
                    if let Some(number) = shown_number(def, value) {
                        track.min = Some(track.min.map_or(number, |min| min.min(number)));
                        track.max = Some(track.max.map_or(number, |max| max.max(number)));
                    }
                }
            }
            if track.last_digest.as_deref() != Some(shown.as_str()) {
                if track.changes.len() < MAX_CHANGES {
                    track.changes.push(json!([at.as_millis() as u64, shown]));
                } else {
                    track.changes_left_out += 1;
                }
                track.last_digest = Some(shown);
            }
        }
    }

    let mut reading = format!(
        "changes lists [milliseconds since the start, text] each time the text on this surface changed; the first entry is the text at the start. \"{NO_DATA}\" is no data. min and max are in the unit shown."
    );
    if tracks.iter().any(|track| track.changes_left_out > 0) {
        reading.push_str(&format!(
            " Only the first {MAX_CHANGES} changes of a field are listed: changes_left_out counts the ones after them, which min and max include. To see them all, sample for a shorter time."
        ));
    }
    let mut fields_out = Map::new();
    for (def, track) in defs.iter().zip(tracks) {
        let mut entry = Map::new();
        if let Some(unit) = def.unit {
            entry.insert("unit".into(), json!(unit));
        }
        entry.insert("changes".into(), Value::Array(track.changes));
        if track.changes_left_out > 0 {
            entry.insert("changes_left_out".into(), json!(track.changes_left_out));
        }
        if let (Some(min), Some(max)) = (track.min, track.max) {
            entry.insert("min".into(), number(tidy(min)));
            entry.insert("max".into(), number(tidy(max)));
        }
        if track.no_data_samples > 0 {
            entry.insert("samples_without_data".into(), json!(track.no_data_samples));
        }
        fields_out.insert(def.id.to_owned(), Value::Object(entry));
    }
    let mut out = Map::new();
    out.insert("from".into(), json!(connection.target.as_str()));
    out.insert("surface".into(), json!(surface_name(surface)));
    out.insert("samples".into(), json!(samples));
    out.insert("interval_ms".into(), json!(interval.as_millis() as u64));
    out.insert("duration_ms".into(), json!(duration.as_millis() as u64));
    if let (Some(first), Some(last)) = sequences {
        out.insert("sequences".into(), json!([first, last]));
    }
    if without_frame > 0 {
        out.insert(
            "samples_without_frame".into(),
            json!(format!(
                "{without_frame}: the connection had no frame then. Call telemetry_status."
            )),
        );
    }
    out.insert("fields".into(), Value::Object(fields_out));
    out.insert("reading".into(), json!(reading));
    if connection.target == super::status::Target::Game {
        out.insert("privacy".into(), json!(PRIVACY));
    }
    Ok(Reply::Json(Value::Object(out)))
}

async fn events_tool(state: Arc<Telemetry>, args: Args) -> ToolResult {
    let connection = state.require_connection()?;
    let asked = args.u64("since")?.unwrap_or(0);
    let limit = args.u64_in("limit", 50, 1, 500)? as usize;
    let mut page = connection.log.page_since(asked, limit);
    // An id this log never gave comes from the log of an earlier connection. After it there
    // is nothing, and that would hide what this log does hold.
    let not_of_this_log = asked > page.latest_id;
    let since = if not_of_this_log { 0 } else { asked };
    if not_of_this_log {
        page = connection.log.page_since(since, limit);
    }
    let events: Vec<Value> = page
        .entries
        .iter()
        .map(|entry| {
            let mut out = Map::new();
            out.insert("id".into(), json!(entry.id));
            out.insert(
                "ms_ago".into(),
                json!(entry.at.elapsed().as_millis() as u64),
            );
            match &entry.kind {
                EntryKind::GameEvent { name } => {
                    out.insert("kind".into(), json!("game_event"));
                    out.insert("type".into(), json!(name));
                    out.insert("frame_sequence".into(), json!(entry.sequence));
                    out.insert("game_time_unix_ms".into(), json!(entry.game_time_unix_ms));
                }
                EntryKind::Connection { status, detail } => {
                    out.insert("kind".into(), json!("connection"));
                    out.insert("status".into(), json!(status));
                    if let Some(detail) = detail {
                        out.insert("error".into(), json!(detail));
                    }
                }
            }
            Value::Object(out)
        })
        .collect();
    let last_shown = page.entries.last().map_or(since, |entry| entry.id);
    let mut out = Map::new();
    out.insert("from".into(), json!(connection.target.as_str()));
    out.insert("events".into(), Value::Array(events));
    out.insert("latest_id".into(), json!(page.latest_id));
    let mut next = if page.total > page.entries.len() {
        format!(
            "{} more are waiting: call telemetry_events with since {last_shown}.",
            page.total - page.entries.len()
        )
    } else {
        format!(
            "Call telemetry_events with since {} later for what comes after.",
            page.latest_id
        )
    };
    if since.saturating_add(1) < page.oldest_id && page.dropped > 0 {
        next.push_str(&format!(
            " The log keeps the newest 500 entries: {} older ones are gone.",
            page.dropped
        ));
    }
    if not_of_this_log {
        next.push_str(&format!(
            " This connection has no id {asked} yet. Ids start at 1 again with each telemetry_connect, so this answer starts with the oldest entry kept."
        ));
    }
    out.insert("next".into(), json!(next));
    out.insert(
        "reading".into(),
        json!("game_event entries come from a frame's events part: each event is in exactly one frame, so a client that skips a frame loses its events. This log reads the SDK's frames channel, which keeps only the newest frame: a frame that was replaced before it was read is missed here too, and telemetry_status counts such gaps as frames_missed. A frame sent again (same sequence) is not logged twice. connection entries are this connection's status changes."),
    );
    if connection.target == super::status::Target::Game {
        out.insert("privacy".into(), json!(PRIVACY));
    }
    Ok(Reply::Json(Value::Object(out)))
}

async fn contract_tool(state: Arc<Telemetry>, _args: Args) -> ToolResult {
    let connection = state.require_connection()?;
    let latch = connection.receivers.contract.borrow().clone();
    let mut out = Map::new();
    out.insert("from".into(), json!(connection.target.as_str()));
    match latch.current() {
        None => {
            out.insert("tracked".into(), json!(false));
            out.insert(
                "meaning".into(),
                json!(match connection.status() {
                    ConnectionStatus::Connected => "The player tracks no contract (or no frame said so yet).".to_owned(),
                    other => format!(
                        "The connection is \"{}\": the SDK clears the tracked contract whenever a session ends.",
                        status_name(&other)
                    ),
                }),
            );
        }
        Some(tracked) => {
            out.insert("tracked".into(), json!(true));
            out.insert("revision".into(), json!(tracked.revision));
            out.insert("details_revision".into(), json!(tracked.details_revision));
            out.insert("pending".into(), json!(tracked.pending()));
            out.insert(
                "details".into(),
                match &tracked.details {
                    Some(details) => frames::message_to_json(
                        "sc.game.telemetry.v1.ContractDetails",
                        details.as_ref(),
                    ),
                    None => Value::Null,
                },
            );
            if tracked.pending() {
                out.insert(
                    "meaning".into(),
                    json!("The game announced a newer revision whose details have not arrived yet: the details shown belong to details_revision."),
                );
            }
        }
    }
    out.insert(
        "reading".into(),
        json!("The game sends a contract's details once per revision; the frames after carry the revision only. The SDK's ContractLatch keeps the last details, and this is what it holds. A client that reads frames itself must do the same."),
    );
    if connection.target == super::status::Target::Game {
        out.insert("privacy".into(), json!(PRIVACY));
    }
    Ok(Reply::Json(Value::Object(out)))
}

/// Two helpers of the catalog for numbers, shown by `telemetry_client_constants`.
pub fn number_helpers_json() -> Value {
    json!({
        "fixed_point(1234567.891, 2, true)": fixed_point(1_234_567.891, 2, true),
        "fixed_point(-0.004, 2, false)": fixed_point(-0.004, 2, false),
        "short(1234567, None)": short(1_234_567.0, None),
        "short(1234567, Some(1))": short(1_234_567.0, Some(1)),
        "short(950, None)": short(950.0, None),
        "no_data_text": NO_DATA,
    })
}

/// The reading tools.
pub fn tools(state: Arc<Telemetry>) -> Vec<ToolDef> {
    let surface_arg = || {
        ArgSpec::string(
            "surface",
            "Where the text would be shown, which decides its form. \"title\": full text with the unit (default). \"touch\": the same as title. \"key\": compact, for a small key, without the unit except %.",
        )
        .choices(&["title", "touch", "key"])
    };
    vec![
        {
            let state = state.clone();
            ToolDef::new(
                "telemetry_frame",
                "The newest frame",
                "Use this to see exactly what the service sends: the newest telemetry frame as \
                 JSON, with the schema's field names and enum names. null means absent, which is \
                 not zero. A whole frame is large: pass sections to get only the parts you need. \
                 Needs telemetry_connect first.",
                move |args| frame_tool(state.clone(), args),
            )
            .arg(ArgSpec::string_list(
                "sections",
                "The parts to return: top-level names (header, vehicle, weapons, events, actor, force_feedback, turret, game) or dotted paths into the frame such as \"vehicle.state.flight.instruments\". Leave out for the whole frame.",
            ))
            .arg(ArgSpec::integer(
                "wait_ms",
                "Wait up to this many milliseconds for a frame newer than the newest one, from 0 to 10000. 0 or left out: answer at once with the newest frame (waits up to 2 seconds only when no frame has arrived yet).",
            ))
            .read_only()
        },
        {
            let state = state.clone();
            ToolDef::new(
                "telemetry_field_catalog",
                "Search the SDK's field catalog",
                "Use this to find the SDK's ready-made fields before you read frame values \
                 yourself. The catalog has 138 named fields (speed, altitude, fuel, shields, ...), \
                 each with a label, a unit, display rules and, for some, the game action that \
                 changes it. Filter by words, kind and access. The list is capped; one match, or \
                 details true, returns every display rule. Works without a connection.",
                move |args| catalog_tool(state.clone(), args),
            )
            .arg(ArgSpec::string(
                "query",
                "Words to match against the id, the labels, the schema path, the unit and the action names, for example \"fuel\" or \"vehicle.state.power\". An exact id returns that field with every rule.",
            ))
            .arg(
                ArgSpec::string(
                    "kind",
                    "Only fields of this kind: scalar (a number), ratio01 (a fraction from 0 to 1), gauge (current and maximum), enum (symbolic text), bool (on or off), count (a whole number).",
                )
                .choices(&["scalar", "ratio01", "gauge", "enum", "bool", "count"]),
            )
            .arg(
                ArgSpec::string(
                    "access",
                    "Only fields with this access: read_only (no action changes it), toggle (one action flips it), cycle (two actions step through its states).",
                )
                .choices(&["read_only", "toggle", "cycle"]),
            )
            .arg(ArgSpec::boolean(
                "details",
                "true: every display rule of each field (at most 12 fields). Default false: one short row per field.",
            ))
            .arg(ArgSpec::integer(
                "limit",
                "The most fields to return, from 1 to 500. Default 40.",
            ))
            .read_only()
        },
        {
            let state = state.clone();
            ToolDef::new(
                "telemetry_fields",
                "Read catalog fields from the newest frame",
                "Use this to read values the way CIG's own tools show them: each field is read \
                 and formatted by the SDK's field catalog. With ids it returns the text, the \
                 value in its unit (and the frame's own number when the catalog scales it) and \
                 whether a limit is crossed. With no ids it returns the text \
                 of every field that has data, and the list of fields without data. No data is \
                 never zero. Needs telemetry_connect first.",
                move |args| fields_tool(state.clone(), args),
            )
            .arg(ArgSpec::string_list(
                "ids",
                "Field ids from telemetry_field_catalog, for example [\"speed\", \"alt\", \"gear\"]. Leave out for every field that has data.",
            ))
            .arg(surface_arg())
            .read_only()
        },
        {
            let state = state.clone();
            ToolDef::new(
                "telemetry_sample",
                "Watch catalog fields for a few seconds",
                "Use this to see how values change over time, for example while testing how \
                 often a display must update. Reads the given fields at an interval for up to 10 \
                 seconds and returns, for each field, every change of its text with the time (the \
                 first 60 are listed, the ones after are counted), and the lowest and highest \
                 number. Needs telemetry_connect first.",
                move |args| sample_tool(state.clone(), args),
            )
            .arg(
                ArgSpec::string_list(
                    "ids",
                    "One to 20 field ids from telemetry_field_catalog, for example [\"speed\", \"alt\"].",
                )
                .required(),
            )
            .arg(ArgSpec::integer(
                "duration_ms",
                "How long to watch, from 100 to 10000 milliseconds. Default 2000.",
            ))
            .arg(ArgSpec::integer(
                "interval_ms",
                "Milliseconds between two readings, from 20 to 5000. Default 200.",
            ))
            .arg(surface_arg())
            .read_only()
        },
        {
            let state = state.clone();
            ToolDef::new(
                "telemetry_events",
                "Game events and connection changes, in order",
                "Use this to see the discrete events of the game (spawn, death, respawn, downed, \
                 enter and leave seat) and every status change of the connection, in the order \
                 they happened. This server logs them as frames arrive, so you do not lose them \
                 between your calls. Pass the last id you saw as since to get only what is new. \
                 Needs telemetry_connect first.",
                move |args| events_tool(state.clone(), args),
            )
            .arg(ArgSpec::integer(
                "since",
                "Return only entries with an id above this one. Default 0: from the oldest entry kept. Ids start at 1 again with each telemetry_connect: leave it out after one.",
            ))
            .arg(ArgSpec::integer(
                "limit",
                "The most entries to return, from 1 to 500. Default 50.",
            ))
            .read_only()
        },
        {
            let state = state.clone();
            ToolDef::new(
                "telemetry_contract",
                "The contract the player tracks",
                "Use this to read the tracked contract (title, giver, objective, progress, time \
                 limit) as the SDK's ContractLatch keeps it. The game sends the details once per \
                 revision, so they are not in most frames. Needs telemetry_connect first.",
                move |args| contract_tool(state.clone(), args),
            )
            .read_only()
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telemetry::connection::Log;

    #[test]
    fn limits_trip_low_at_or_below_and_high_at_or_above() {
        let with_low = FIELDS
            .iter()
            .find(|def| def.low.warning.is_some() && matches!(def.shape, Shape::F32))
            .expect("the catalog has a field with a low warning limit");
        let limit = with_low.low.warning.expect("a warning limit");
        let scale = with_low
            .transform
            .map_or(1.0, |transform| transform.multiply);
        let at = FieldValue::F32((limit / scale) as f32);
        assert!(
            limit_state(with_low, at).is_some(),
            "`{}` at its low warning limit is at least a warning",
            with_low.id
        );
        let far_above = FieldValue::F32(((limit + 1_000_000.0) / scale) as f32);
        assert!(
            !limit_state(with_low, far_above).is_some_and(|state| state.contains("low")),
            "`{}` far above its low limits trips none of them",
            with_low.id
        );
    }

    /// The numbers under the list of events tell the caller where to go on. When they are read
    /// a moment after the entries, they can point past an entry that was never shown.
    #[test]
    fn a_page_of_events_and_its_numbers_are_of_one_moment() {
        let log = Arc::new(Log::default());
        let writer = std::thread::spawn({
            let log = log.clone();
            move || {
                let mut frame = frames::from_json(&json!({
                    "header": { "sequence": 0 },
                    "events": { "events": [{ "type": "GAME_EVENT_TYPE_ACTOR_SPAWN" }] },
                }))
                .expect("a frame");
                for _ in 0..20_000 {
                    frame.header.as_mut().expect("a header").sequence += 1;
                    log.absorb_frame(&frame);
                }
            }
        });
        let mut since = 0;
        let mut done = false;
        while !done {
            // Looked at first, so that the last page is one of the full log.
            done = writer.is_finished();
            let page = log.page_since(since, 500);
            assert_eq!(page.total, page.entries.len(), "the log keeps 500 at most");
            if let Some(first) = page.entries.first() {
                assert_eq!(first.id, page.oldest_id.max(since + 1));
                assert_eq!(page.dropped, page.oldest_id - 1);
            }
            since = page.entries.last().map_or(since, |entry| entry.id);
            assert_eq!(page.latest_id, since, "it points at the last one shown");
        }
        writer.join().expect("the frames were taken in");
        assert_eq!(since, 20_000);
    }

    #[test]
    fn every_catalog_field_has_a_row_and_details() {
        for def in FIELDS {
            assert_eq!(row(def)["id"], def.id);
            let detailed = details(def);
            assert_eq!(detailed["is_textual"], def.is_textual());
            assert_eq!(detailed["states"].is_array(), def.states().is_some());
        }
    }

    #[test]
    fn unknown_ids_come_with_close_ids() {
        let (defs, unknown) = resolve_ids(&["alt".to_owned(), "altt".to_owned()]);
        assert_eq!(defs.len(), 1);
        let close = unknown["altt"].as_array().expect("a list");
        assert!(close.iter().any(|id| id == "alt"), "{close:?}");
    }

    #[test]
    fn a_scaled_field_gives_its_value_in_the_unit_shown() {
        let speed = field("speed").expect("the catalog has speed");
        assert_eq!(speed.unit, Some("km/h"));
        assert_eq!(shown_json(speed, FieldValue::F32(220.0)), json!(792.0));
        let fuel = field("h2_fuel").expect("the catalog has hydrogen fuel");
        assert_eq!(fuel.unit, Some("%"));
        assert_eq!(shown_json(fuel, FieldValue::F32(0.933)), json!(93.3));
        assert_eq!(shown_json(fuel, FieldValue::F32(0.07)), json!(7.0));
        // A field the catalog does not scale keeps the frame's own value.
        let unscaled = FIELDS
            .iter()
            .find(|def| def.transform.is_none() && matches!(def.shape, Shape::F32))
            .expect("the catalog has a number it does not scale");
        assert_eq!(
            shown_json(unscaled, FieldValue::F32(1417.3)),
            raw_json(FieldValue::F32(1417.3))
        );
        // Every scaled field: the value is the raw number times the scale, and a value
        // that is no number stays as it is.
        for def in FIELDS.iter().filter(|def| def.transform.is_some()) {
            let scale = def.transform.expect("scaled").multiply;
            let value = match def.shape {
                Shape::Gauge => FieldValue::Gauge {
                    current: 0.5,
                    max: 1.0,
                },
                _ => FieldValue::F32(0.5),
            };
            let shown = shown_json(def, value);
            let current = shown
                .get("current")
                .unwrap_or(&shown)
                .as_f64()
                .unwrap_or_else(|| panic!("`{}` gives a number: {shown}", def.id));
            assert!(
                (current - 0.5 * scale).abs() < 1e-9,
                "`{}`: {current} is 0.5 times {scale}",
                def.id
            );
        }
        assert_eq!(
            shown_json(fuel, FieldValue::Bool(true)),
            raw_json(FieldValue::Bool(true))
        );
        assert_eq!(shown_json(speed, FieldValue::F32(f32::NAN)), json!("NaN"));
    }

    #[test]
    fn every_value_variant_becomes_json() {
        assert_eq!(raw_json(FieldValue::F32(1417.3)), json!(1417.3));
        assert_eq!(raw_json(FieldValue::Bool(true)), json!(true));
        assert_eq!(raw_json(FieldValue::I32(-2)), json!(-2));
        assert_eq!(raw_json(FieldValue::I64(125_000)), json!(125_000));
        assert_eq!(raw_json(FieldValue::U32(3)), json!(3));
        assert_eq!(raw_json(FieldValue::Str("Mock")), json!("Mock"));
        assert_eq!(
            raw_json(FieldValue::Enum {
                ordinal: 9,
                name: None
            }),
            json!({ "ordinal": 9, "name": null })
        );
        assert_eq!(
            raw_json(FieldValue::Gauge {
                current: 1.5,
                max: 9.0
            }),
            json!({ "current": 1.5, "max": 9.0 })
        );
        assert_eq!(
            raw_json(FieldValue::Availability {
                enabled: false,
                active: false
            }),
            json!({ "enabled": false, "active": false })
        );
        assert_eq!(raw_json(FieldValue::F32(f32::NAN)), json!("NaN"));
    }
}
