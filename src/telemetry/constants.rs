// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The client's numbers and rules, straight from the SDK crates.
//!
//! `telemetry_client_constants` reports every constant and runs the SDK's `backoff_base`,
//! so that a client written in another language can copy the behaviour of CIG's own
//! client exactly. Nothing is typed in here by hand: each value is read from the pinned
//! crate when the tool is called. The bands of the random waits are made from the SDK's
//! `BACKOFF_JITTER` and `LAUNCH_RETRY_CAP`, as `backoff_delay` and `retry_delay` use them.
//!
//! One part does not come from the SDK's crates: where the game keeps the passphrase in
//! the player's profile. It is built from the constants of [`crate::game_profile`], the
//! ones this server itself searches with, and the answer says so.
//!
//! `telemetry_passphrase_check` runs the SDK's `Passphrase::parse` on a made-up text.

use std::{sync::Arc, time::Duration};

use sc_telemetry_client::{
    backoff_base, connect, stream::AUTH_RETRY_GAP, ClientError, ConnectionStatus, Passphrase,
    PassphraseError, BACKOFF_JITTER, BACKOFF_MAX, BACKOFF_MIN, CONNECT_TIMEOUT, LAUNCH_RETRY_CAP,
    MAX_MESSAGE_BYTES, PASSPHRASE_HINT, PASSPHRASE_MAX, RPC_TIMEOUT,
};
use serde_json::{json, Map, Value};

use super::{
    actions::MAX_HOLD_MS,
    mock::DEFAULT_INTERVAL,
    read::number_helpers_json,
    status::{
        passphrase_error, trigger_status_meaning, trigger_status_name, TRIGGER_STATUSES,
        WHERE_IN_GAME,
    },
    Telemetry, SDK_RELEASE,
};
use crate::{
    confirm::CONFIRM_TIMEOUT,
    env::DEFAULT_GAME_ADDRESS,
    game_profile::{
        CLIENTS_PATH, GAME_PROGRAMS, PASSPHRASE_ROW, PROFILE_PATH, ROW_TAG, USUAL_GAME_FOLDERS,
    },
    secrets::PASSPHRASE_ENV,
    tool::{ArgSpec, Args, Reply, ToolDef, ToolResult},
};

fn millis(duration: Duration) -> u64 {
    duration.as_millis() as u64
}

/// The band a random wait falls in, from its shortest to its longest, in whole
/// milliseconds.
fn band(shortest: Duration, longest: Duration) -> Value {
    let rounded = |duration: Duration| (duration.as_secs_f64() * 1000.0).round() as u64;
    json!({ "from": rounded(shortest), "to": rounded(longest) })
}

/// One row of the backoff table: the SDK's `backoff_base` for the attempt, and the band of
/// each random wait around it. The SDK's `backoff_delay` adds up to `BACKOFF_JITTER` of the
/// base each way, and `retry_delay` caps that at `LAUNCH_RETRY_CAP` in a launch window.
fn backoff_row(attempt: u32) -> Value {
    let base = backoff_base(attempt);
    let shortest = base.mul_f64(1.0 - BACKOFF_JITTER);
    let longest = base.mul_f64(1.0 + BACKOFF_JITTER);
    json!({
        "attempt": attempt,
        "backoff_base_ms": millis(base),
        "backoff_delay_ms": band(shortest, longest),
        "retry_delay_ms_in_launch_window": band(
            shortest.min(LAUNCH_RETRY_CAP),
            longest.min(LAUNCH_RETRY_CAP),
        ),
        "retry_delay_ms_outside": band(shortest, longest),
    })
}

/// The status variants of the SDK, each with what it means. Every variant is listed: a
/// new one in the SDK fails to compile here.
fn connection_statuses() -> Value {
    let all = [
        // The SDK's own constructor: the status before the first try and after a clean end.
        ConnectionStatus::disconnected(),
        ConnectionStatus::Connecting,
        ConnectionStatus::Connected,
        ConnectionStatus::Stale,
        ConnectionStatus::Unauthenticated,
    ];
    let mut out = Map::new();
    for status in all {
        let (name, meaning) = match status {
            ConnectionStatus::Disconnected { .. } => (
                "Disconnected { last_error }",
                "Nothing is connected. last_error is None before the first try and after a clean end; else it is the text of the error that ended the last session. The task redials with backoff.",
            ),
            ConnectionStatus::Connecting => (
                "Connecting",
                "The task is dialling, or waiting for the list of actions.",
            ),
            ConnectionStatus::Connected => (
                "Connected",
                "The channel is open and the list of actions was fetched. Frames can arrive. It does not mean a frame arrived: a game outside a session may send none.",
            ),
            ConnectionStatus::Stale => (
                "Stale",
                "Reserved. This SDK release never sets it.",
            ),
            ConnectionStatus::Unauthenticated => (
                "Unauthenticated",
                "The game refused the passphrase. The task stops dialling for good: abort it and spawn a new one with another passphrase, with after_rejection set.",
            ),
        };
        out.insert(name.to_owned(), json!(meaning));
    }
    Value::Object(out)
}

/// The error variants of the SDK client with the text each one shows.
async fn client_errors() -> Value {
    let mut out = Map::new();
    // An address that is no URI makes the SDK's connect fail before any network use.
    let invalid = match connect("http://[not an address", None).await {
        Err(error @ ClientError::InvalidEndpoint { .. }) => error.to_string(),
        _ => "`<addr>` is not a usable telemetry endpoint: <reason>".to_owned(),
    };
    out.insert(
        "InvalidEndpoint { addr, source }".to_owned(),
        json!({
            "means": "The address is not a valid endpoint. Do not retry: fix the address.",
            "text_example": invalid,
        }),
    );
    out.insert(
        "Connect { addr, timeout, source }".to_owned(),
        json!({
            "means": "No connection opened within the timeout: usually nothing listens there, so the game is not running or the service is off. Retry with backoff.",
            "text_shape": format!(
                "could not reach the game at `<addr>` within {}s: <reason>",
                CONNECT_TIMEOUT.as_secs()
            ),
        }),
    );
    out.insert(
        "Unauthenticated".to_owned(),
        json!({
            "means": "The game answered with gRPC status UNAUTHENTICATED: the passphrase is missing or wrong. Do not retry with the same passphrase.",
            "text": ClientError::Unauthenticated.to_string(),
        }),
    );
    out.insert(
        "Rpc(status)".to_owned(),
        json!({
            "means": "A call failed with any other gRPC status. Something answers at the address. RESOURCE_EXHAUSTED: throttled after wrong passphrases, wait a second. UNAVAILABLE: the game has no passphrase yet, or went away. DEADLINE_EXCEEDED: no answer in time.",
            "text_example": ClientError::Rpc(tonic::Status::unavailable("example")).to_string(),
        }),
    );
    out.insert(
        "MalformedFrame { message }".to_owned(),
        json!({
            "means": "A frame of the stream did not decode. The client drops the stream and reconnects.",
            "text_example": ClientError::MalformedFrame { message: "invalid varint".to_owned() }.to_string(),
        }),
    );
    Value::Object(out)
}

/// Where the game keeps the passphrase on the player's computer, for a client that reads
/// it there as this server does. Built from the constants the server itself searches with.
fn game_profile_facts() -> Value {
    json!({
        "why": "The game saves the passphrase in the player's profile on their computer. A client that reads it there needs no passphrase typed or pasted: CIG's own Stream Deck plugin does that by default and offers a field to type it only as the fall-back. Build your app the same way, so that the person never types the passphrase where an assistant can see it.",
        "file": format!(
            "<game folder>/{}/<n>/{}",
            CLIENTS_PATH.join("/"),
            PROFILE_PATH.join("/")
        ),
        "file_note": "Match the folder names without regard to case. Of several client folders <n>, take the file that was changed last first.",
        "row": format!("<{ROW_TAG} name=\"{PASSPHRASE_ROW}\" value=\"...\"/>"),
        "row_note": "The passphrase is the value, with XML escapes undone. Check it with the passphrase rule above. No such row, or an empty value: the game has no passphrase yet (Game Telemetry was never switched on).",
        "game_folder": "The folder that holds Bin64 and USER; its name is the channel (LIVE, PTU). It is two levels above the running game's program file.",
        "game_programs": GAME_PROGRAMS,
        "usual_game_folders_on_windows": USUAL_GAME_FOLDERS,
        "order": "The running game's folder first: that game is the one that answers on the port. Then the usual folders. Then a folder the person names. For a game on another device, only a folder the person names: the profile of a game on this computer belongs to another game.",
        "after_a_refusal": "Read the file again; if it holds another passphrase, wait AUTH_RETRY_GAP and try once. If that is refused too, stop and tell the person. Never retry in a loop.",
        "rules": "Only read the file: never write to anything of the game. Never log, show or send the passphrase anywhere but to the telemetry service.",
        "this_server": "Reads it this way after the person said yes in `sc-blackbox-mcp setup`.",
        "where_this_comes_from": "CIG's telemetry document says that the game makes the passphrase and \"saves it in your profile\". The file's place and its row are as CIG's own plugin reads them, so look at them again after a game patch.",
    })
}

async fn constants_tool(_state: Arc<Telemetry>, args: Args) -> ToolResult {
    let attempts = args.u64_in("attempts", 8, 1, 16)? as u32;

    let table: Vec<Value> = (0..attempts).map(backoff_row).collect();

    let mut statuses = Map::new();
    for (name, status) in TRIGGER_STATUSES {
        let (meaning, next) = trigger_status_meaning(*status);
        statuses.insert(
            format!("{} = {}", status.as_str_name(), *status as i32),
            json!({ "short": trigger_status_name(*status), "means": meaning, "client_should": next }),
        );
        debug_assert_eq!(*name, trigger_status_name(*status));
    }

    Ok(Reply::Json(json!({
        "sdk_release": SDK_RELEASE,
        "source": "Read from the pinned SDK crates when this tool was called. Copy these into a client in another language. Two parts are this server's own and say so: passphrase.in_the_games_profile and this_server.",
        "address": {
            "default": DEFAULT_GAME_ADDRESS,
            "note": "The game listens on this computer only. host:port, or a full http:// URI. The connection is not encrypted: the service has no TLS, so do not offer https:// in a client.",
        },
        "passphrase": {
            "PASSPHRASE_MAX": PASSPHRASE_MAX,
            "rule": "Trim what the player pasted. Empty after trimming means no passphrase. Only printable ASCII (0x20 to 0x7E), at most PASSPHRASE_MAX bytes.",
            "sent_as": "gRPC metadata on every call: authorization: Bearer <passphrase> (\"Bearer \" is case-sensitive). Mark the value sensitive so that it is never logged.",
            "PASSPHRASE_HINT": PASSPHRASE_HINT,
            "where_in_game": WHERE_IN_GAME,
            "errors": {
                "TooLong": PassphraseError::TooLong.to_string(),
                "NotPrintableAscii": PassphraseError::NotPrintableAscii.to_string(),
            },
            "in_the_games_profile": game_profile_facts(),
        },
        "timeouts_ms": {
            "CONNECT_TIMEOUT": millis(CONNECT_TIMEOUT),
            "RPC_TIMEOUT": millis(RPC_TIMEOUT),
            "rpc_timeout_note": "with_rpc_timeout fails a unary call with DEADLINE_EXCEEDED after RPC_TIMEOUT. The stream has no timeout.",
            "AUTH_RETRY_GAP": millis(AUTH_RETRY_GAP),
            "auth_retry_gap_note": "After the game refused a passphrase, wait this long before the first call with a new one: the game throttles every call for up to a second after a burst of wrong passphrases.",
        },
        "limits": {
            "MAX_MESSAGE_BYTES": MAX_MESSAGE_BYTES,
            "note": "The largest message the client accepts from the game.",
            "hold_ms_max": MAX_HOLD_MS,
            "hold_note": "The game clamps TriggerGameActionRequest.hold_ms to this.",
        },
        "backoff": {
            "BACKOFF_MIN_ms": millis(BACKOFF_MIN),
            "BACKOFF_MAX_ms": millis(BACKOFF_MAX),
            "BACKOFF_JITTER": BACKOFF_JITTER,
            "LAUNCH_RETRY_CAP_ms": millis(LAUNCH_RETRY_CAP),
            "rule": "backoff_base(attempt) doubles from BACKOFF_MIN up to BACKOFF_MAX. backoff_delay adds a random jitter of plus or minus BACKOFF_JITTER. retry_delay is backoff_delay, capped at LAUNCH_RETRY_CAP until fast_until (a window after the game was launched). A session that lasted at least BACKOFF_MIN resets the attempt count.",
            "table": table,
            "table_note": "Each delay is a band, from the shortest to the longest wait. Before every attempt, draw a new random wait inside the band of that attempt.",
        },
        "connection_statuses": connection_statuses(),
        "client_errors": client_errors().await,
        "trigger_statuses": Value::Object(statuses),
        "frames": {
            "game_default_interval_ms": 50,
            "fake_game_default_interval_ms": millis(DEFAULT_INTERVAL),
            "note": "The schema says about 20 frames per second. The SDK's frame channel keeps only the newest frame: a reader slower than the game skips frames, and the events in them.",
        },
        "field_catalog_numbers": number_helpers_json(),
        "this_server": {
            "confirmation_timeout_ms": millis(CONFIRM_TIMEOUT),
            "passphrase_environment_variable": PASSPHRASE_ENV,
            "passphrase_sources_in_order": [
                format!("the environment variable {PASSPHRASE_ENV}"),
                "the game's own profile, if the person chose that in `sc-blackbox-mcp setup`",
                "the system's key store, where `sc-blackbox-mcp setup` puts a passphrase the person typed",
            ],
        },
    })))
}

async fn passphrase_check_tool(_state: Arc<Telemetry>, args: Args) -> ToolResult {
    let text = args.str("text")?.unwrap_or_default();
    // The answer never repeats the text: not whole, not in part, not its length.
    let mut out = Map::new();
    match Passphrase::parse(&text) {
        Ok(Some(_)) => {
            out.insert("result".into(), json!("valid"));
            out.insert(
                "meaning".into(),
                json!("The SDK's Passphrase::parse accepts it (after trimming spaces and line ends). Whether a game accepts it is another matter: only the game knows its passphrase."),
            );
        }
        Ok(None) => {
            out.insert("result".into(), json!("empty"));
            out.insert(
                "meaning".into(),
                json!("After trimming, nothing is left: Passphrase::parse returns no passphrase, and no authorization header is sent."),
            );
        }
        Err(error) => {
            out.insert(
                "result".into(),
                json!(match error {
                    PassphraseError::TooLong => "too_long",
                    PassphraseError::NotPrintableAscii => "not_printable_ascii",
                }),
            );
            out.insert(
                "meaning".into(),
                json!(format!(
                    "Passphrase::parse refuses it: {}.",
                    passphrase_error(error)
                )),
            );
            out.insert("sdk_error_text".into(), json!(error.to_string()));
        }
    }
    out.insert(
        "rule".into(),
        json!(format!(
            "Trimmed; then only printable ASCII (0x20 to 0x7E) and at most {PASSPHRASE_MAX} bytes."
        )),
    );
    out.insert(
        "reminder".into(),
        json!("This tool is for made-up texts, to test a client's own check. Never put a real game's passphrase into a tool call."),
    );
    Ok(Reply::Json(Value::Object(out)))
}

/// The tools for the client's constants and the passphrase rule.
pub fn tools(state: Arc<Telemetry>) -> Vec<ToolDef> {
    vec![
        {
            let state = state.clone();
            ToolDef::new(
                "telemetry_client_constants",
                "The client's timeouts, limits, backoff and statuses",
                "Use this when you write a client, above all in a language other than Rust: it \
                 returns every constant of the SDK's client (timeouts, message limit, passphrase \
                 rule, backoff with a table computed by the SDK's own functions), every \
                 connection status, every client error and every trigger status with its \
                 meaning, and where the game keeps the passphrase on the player's computer, \
                 so that your app can read it there. Works without a connection.",
                move |args| constants_tool(state.clone(), args),
            )
            .arg(ArgSpec::integer(
                "attempts",
                "How many rows the backoff table has, from 1 to 16. Default 8.",
            ))
            .read_only()
        },
        {
            let state = state.clone();
            ToolDef::new(
                "telemetry_passphrase_check",
                "Check a made-up passphrase against the SDK's rule",
                "Use this to see what the SDK's passphrase check does with a text, so that your \
                 client's own check behaves the same: valid, empty, too long, or not printable \
                 ASCII. NEVER give a real game's passphrase: use made-up texts only. The answer \
                 never repeats the text.",
                move |args| passphrase_check_tool(state.clone(), args),
            )
            .arg(
                ArgSpec::secret("text", "A made-up text to check. Never a real passphrase.")
                    .required(),
            )
            .read_only()
        },
    ]
}
