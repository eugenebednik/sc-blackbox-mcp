// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! What the SDK's statuses, errors and codes mean, and what to do about each.
//!
//! Every variant of the SDK's `ConnectionStatus`, `ClientError` and `TriggerGameActionStatus`
//! is handled here, in one place, so that a tool answer always says what happened and what
//! to do next.

use sc_telemetry_client::{
    ClientError, PassphraseError, CONNECT_TIMEOUT, PASSPHRASE_HINT, PASSPHRASE_MAX,
};
use sc_telemetry_proto::v1::TriggerGameActionStatus;
use tonic::Code;

use crate::{
    redact::Redactor,
    tool::{clip, ToolError},
};

/// What a connection is to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// The fake game this server started.
    Mock,
    /// A real game (or anything else at an address that is not the fake game's).
    Game,
}

impl Target {
    /// The word used in arguments and answers.
    pub fn as_str(self) -> &'static str {
        match self {
            Target::Mock => "mock",
            Target::Game => "game",
        }
    }

    /// The target in a sentence.
    pub fn name(self) -> &'static str {
        match self {
            Target::Mock => "the fake game",
            Target::Game => "the game",
        }
    }
}

/// The tab of the game's options that holds the telemetry settings.
pub const GAME_OPTIONS_TAB: &str = "Options > Comms, FOIP, VR & Head Tracking";

/// Where the game's telemetry passphrase is found in the game's menus.
pub const WHERE_IN_GAME: &str =
    "Options > Comms, FOIP, VR & Head Tracking > Game Telemetry Passphrase";

/// What to tell the person when the game's passphrase is missing or wrong.
pub const ASK_FOR_SETUP: &str = "Ask the person to run `sc-blackbox-mcp setup` in a terminal: it \
takes the passphrase from the game's own profile, or asks for it with hidden input, and tests \
it against the game. Do not ask them to tell you the passphrase. Then call \
telemetry_reconnect_now.";

/// Every gRPC status code, by its upper-case name.
pub const CODE_NAMES: &[(&str, Code)] = &[
    ("OK", Code::Ok),
    ("CANCELLED", Code::Cancelled),
    ("UNKNOWN", Code::Unknown),
    ("INVALID_ARGUMENT", Code::InvalidArgument),
    ("DEADLINE_EXCEEDED", Code::DeadlineExceeded),
    ("NOT_FOUND", Code::NotFound),
    ("ALREADY_EXISTS", Code::AlreadyExists),
    ("PERMISSION_DENIED", Code::PermissionDenied),
    ("RESOURCE_EXHAUSTED", Code::ResourceExhausted),
    ("FAILED_PRECONDITION", Code::FailedPrecondition),
    ("ABORTED", Code::Aborted),
    ("OUT_OF_RANGE", Code::OutOfRange),
    ("UNIMPLEMENTED", Code::Unimplemented),
    ("INTERNAL", Code::Internal),
    ("UNAVAILABLE", Code::Unavailable),
    ("DATA_LOSS", Code::DataLoss),
    ("UNAUTHENTICATED", Code::Unauthenticated),
];

/// The upper-case name of a gRPC status code.
pub fn code_name(code: Code) -> &'static str {
    CODE_NAMES
        .iter()
        .find(|(_, known)| *known == code)
        .map_or("UNKNOWN", |(name, _)| name)
}

/// The gRPC status code with this name (case and `-`/`_` do not matter).
pub fn parse_code(name: &str) -> Option<Code> {
    let wanted = name.trim().to_ascii_uppercase().replace(['-', ' '], "_");
    CODE_NAMES
        .iter()
        .find(|(known, _)| *known == wanted || known.replace('_', "") == wanted)
        .map(|(_, code)| *code)
}

/// What a gRPC status code from the telemetry service means, and what to do.
pub fn code_meaning(code: Code, target: Target) -> (&'static str, String) {
    let (meaning, mut next) = code_meaning_for(code, target);
    // The fake game fails only when it is told to: say where to look.
    if target == Target::Mock && !matches!(code, Code::Unauthenticated | Code::Unavailable) {
        next.push_str(
            " With the fake game: telemetry_mock_status shows whether it is set to fail this way.",
        );
    }
    (meaning, next)
}

fn code_meaning_for(code: Code, target: Target) -> (&'static str, String) {
    match code {
        Code::Unauthenticated => (
            "The passphrase is missing or wrong.",
            match target {
                Target::Mock => "Send the fake game's passphrase: leave `passphrase` out of \
                                 telemetry_connect to use it automatically."
                    .to_owned(),
                Target::Game => ASK_FOR_SETUP.to_owned(),
            },
        ),
        Code::ResourceExhausted => (
            "The game throttles every call for up to one second after a burst of wrong passphrases, even with the right one.",
            "Wait at least one second, then try once. Do not retry in a loop: every wrong attempt feeds the throttle.".to_owned(),
        ),
        Code::Unavailable => (
            "The service is not available: the game has no passphrase yet, or the game went away in the middle of a call.",
            match target {
                Target::Mock => "Check telemetry_mock_status: the fake game may be stopped, or set to fail this call.".to_owned(),
                Target::Game => format!(
                    "Ask the person to open {WHERE_IN_GAME} in the game once, so that the game makes a passphrase, and to check that the game is still running."
                ),
            },
        ),
        Code::DeadlineExceeded => (
            "The service did not answer in time.",
            "Try once more. If it keeps happening, the game is busy (loading) or something else listens at that address.".to_owned(),
        ),
        Code::Unimplemented => (
            "Something answers at that address, but it is not this telemetry service (or it is a version without this call).",
            "Check the address. The game listens at 127.0.0.1:2942 by default.".to_owned(),
        ),
        Code::Internal | Code::DataLoss | Code::OutOfRange => (
            "The answer could not be read: it did not decode, or it was larger than the client accepts (1 MiB).",
            "This usually means the game and the SDK release use different schemas. Read sdk_docs with topic \"schemas\".".to_owned(),
        ),
        Code::Unknown => (
            "The call broke off without a reason from the service: usually the other side went away in the middle of it.",
            "Check that the game (or the fake game) is still running, and that the address is right: another program there, such as a web server, can end a call this way too. The SDK's task redials by itself.".to_owned(),
        ),
        Code::Cancelled | Code::Aborted => (
            "The call was cancelled before it finished.",
            "Try once more. If it fails again, check the address: another program there, such as a web server, can end a call this way too.".to_owned(),
        ),
        _ => (
            "The service refused the call.",
            "Read the message. sdk_docs with topic \"telemetry-service\" lists the status codes the game uses.".to_owned(),
        ),
    }
}

/// What to do when something else may answer at the fake game's address.
const OTHER_PROGRAM_AT_THE_FAKE_GAMES_ADDRESS: &str = "Call telemetry_mock_status. If the fake game was stopped, another program uses its address now: call telemetry_disconnect, then telemetry_mock_start and telemetry_connect.";

/// How the SDK's gRPC client begins the message of a call that broke off because the other
/// side did not keep to HTTP/2, the protocol gRPC is built on.
const NOT_HTTP2: &str = "h2 protocol error";

/// How that message goes on when the call broke off after the service had begun its answer:
/// it does speak HTTP/2, so it is no web server.
const BROKE_OFF: &str = "h2 protocol error: error reading a body";

/// What the SDK's gRPC client says when the connection ended before the call had an answer.
/// A program that does not keep to HTTP/2 can lead to this message as well: which of the two
/// comes depends on whether the connection or the call notices the end first.
const NO_ANSWER: &str = "operation was canceled";

/// What a failed call means, and what to do. `said` is the message of its status, or a
/// `last_error` text with that message in it: it tells an answer that is no gRPC at all
/// from one that did not decode, which have the same code.
pub fn failed_call(code: Code, said: &str, target: Target) -> (&'static str, String) {
    if code == Code::Cancelled && said.contains(NO_ANSWER) {
        return (
            "The other side ended the connection before it answered the call. It was just closing, or it is not the telemetry service: a web server, for example, can answer this way.",
            match target {
                Target::Mock => OTHER_PROGRAM_AT_THE_FAKE_GAMES_ADDRESS.to_owned(),
                Target::Game => "Check the address. The game listens at 127.0.0.1:2942 by default. Check too that the game is still running. If both are right, try once more. If that fails in the same way, ask the person which other program uses the address.".to_owned(),
            },
        );
    }
    if code != Code::Internal || !said.contains(NOT_HTTP2) {
        return code_meaning(code, target);
    }
    if said.contains(BROKE_OFF) {
        return code_meaning(Code::Unknown, target);
    }
    (
        "Something answers at that address, but it does not keep to HTTP/2, the protocol gRPC is built on. It is probably not the telemetry service: a web server, for example, answers this way.",
        match target {
            Target::Mock => OTHER_PROGRAM_AT_THE_FAKE_GAMES_ADDRESS.to_owned(),
            Target::Game => "Check the address. The game listens at 127.0.0.1:2942 by default. If the address is right, try once more. If that fails in the same way, ask the person which other program uses the address.".to_owned(),
        },
    )
}

/// A failed gRPC call as a tool error. What the service said is scrubbed before it is
/// cut: a text that is cut first could end in the middle of the passphrase.
pub fn rpc_error(
    what: &str,
    status: &tonic::Status,
    target: Target,
    redactor: &Redactor,
) -> ToolError {
    let (meaning, next) = failed_call(status.code(), status.message(), target);
    let message = if status.message().is_empty() {
        String::new()
    } else {
        format!(
            " The service said: \"{}\".",
            redactor.scrub_then_clip(status.message(), 200)
        )
    };
    ToolError::new(
        format!(
            "{what} failed with gRPC status {}. {meaning}{message}",
            code_name(status.code())
        ),
        next,
    )
}

/// One of the SDK client's errors as a tool error. Every variant has its own next step.
pub fn client_error(
    what: &str,
    error: &ClientError,
    target: Target,
    redactor: &Redactor,
) -> ToolError {
    match error {
        ClientError::InvalidEndpoint { addr, .. } => ToolError::new(
            format!(
                "{what} failed: `{}` is not a usable address.",
                clip(addr, 80)
            ),
            "Use host:port, for example 127.0.0.1:2942.",
        ),
        ClientError::Connect { addr, timeout, .. } => ToolError::new(
            format!(
                "{what} failed: nothing answered at {} within {} seconds.",
                clip(addr, 80),
                timeout.as_secs()
            ),
            nothing_listens_next(target),
        ),
        ClientError::Unauthenticated => ToolError::new(
            format!("{what} failed: {} refused the passphrase.", target.name()),
            code_meaning(Code::Unauthenticated, target).1,
        ),
        ClientError::Rpc(status) => rpc_error(what, status, target, redactor),
        ClientError::MalformedFrame { message } => ToolError::new(
            format!(
                "{what} failed: a frame did not decode ({}).",
                redactor.scrub_then_clip(message, 200)
            ),
            malformed_next(target),
        ),
    }
}

/// What to do when nothing listens at the address.
pub fn nothing_listens_next(target: Target) -> String {
    match target {
        Target::Mock => "The fake game is not running any more. Call telemetry_disconnect, then telemetry_mock_start and telemetry_connect: a new fake game gets a new address.".to_owned(),
        Target::Game => format!(
            "The game is not running, or its telemetry service is off. Ask the person to start the game and switch the service on (sdk_docs with topic \"Turn on the telemetry service\"). The connection retries by itself, waiting up to {} seconds between tries; telemetry_reconnect_now retries at once.",
            sc_telemetry_client::BACKOFF_MAX.as_secs()
        ),
    }
}

fn malformed_next(target: Target) -> String {
    match target {
        Target::Mock => "The fake game was told to corrupt this frame (corrupt_frames). The SDK client drops the stream and reconnects, which is what you see. Change it with telemetry_mock_reconfigure.".to_owned(),
        Target::Game => "The SDK client drops the stream and reconnects. If it repeats, the game and this SDK release use different schemas: read sdk_docs with topic \"schemas\".".to_owned(),
    }
}

/// What kind of failure a `last_error` text of the SDK's status channel is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LastError {
    /// The address is not a valid endpoint.
    InvalidEndpoint,
    /// No connection opened in time: nothing listens there.
    Connect,
    /// A frame did not decode.
    MalformedFrame,
    /// A call failed with this gRPC status code (`None` when the code is not recognised).
    Rpc(Option<Code>),
    /// A text this build does not recognise.
    Other,
}

/// Classifies the `last_error` text of `ConnectionStatus::Disconnected`.
///
/// The SDK publishes the error as text only. The prefixes compared here are taken from
/// the SDK's own `Display` of `ClientError`, built at run time, so they cannot drift from
/// the pinned crate.
pub fn classify_last_error(text: &str) -> LastError {
    let malformed = ClientError::MalformedFrame {
        message: String::new(),
    }
    .to_string();
    if text.starts_with(malformed.as_str()) {
        return LastError::MalformedFrame;
    }
    let rpc_prefix = {
        let example = ClientError::Rpc(tonic::Status::new(Code::Unknown, "")).to_string();
        example.split("code:").next().unwrap_or_default().to_owned()
    };
    if !rpc_prefix.is_empty() && text.starts_with(rpc_prefix.as_str()) {
        let code = CODE_NAMES.iter().map(|(_, code)| *code).find(|code| {
            let shown = ClientError::Rpc(tonic::Status::new(*code, "")).to_string();
            text.starts_with(shown.as_str())
        });
        return LastError::Rpc(code);
    }
    if text.starts_with("could not reach the game at") {
        return LastError::Connect;
    }
    if text.contains("is not a usable telemetry endpoint") {
        return LastError::InvalidEndpoint;
    }
    LastError::Other
}

/// What a `last_error` means and what to do next: `kind` is what [`classify_last_error`]
/// made of `text`.
pub fn last_error_help(kind: &LastError, text: &str, target: Target) -> (String, String) {
    match kind {
        LastError::InvalidEndpoint => (
            "The address is not usable.".to_owned(),
            "Call telemetry_disconnect, then telemetry_connect with host:port.".to_owned(),
        ),
        LastError::Connect => (
            format!(
                "Nothing answered at the address within {} seconds.",
                CONNECT_TIMEOUT.as_secs()
            ),
            nothing_listens_next(target),
        ),
        LastError::MalformedFrame => (
            "A frame did not decode, so the SDK client dropped the stream. It reconnects by itself.".to_owned(),
            malformed_next(target),
        ),
        LastError::Rpc(Some(code)) => {
            let (meaning, next) = failed_call(*code, text, target);
            (
                format!("A call failed with gRPC status {}. {meaning}", code_name(*code)),
                next,
            )
        }
        LastError::Rpc(None) | LastError::Other => (
            "The session ended with an error.".to_owned(),
            "Read `last_error`. The connection retries by itself; telemetry_reconnect_now retries at once.".to_owned(),
        ),
    }
}

/// Every trigger status, by the short name used in arguments and answers.
pub const TRIGGER_STATUSES: &[(&str, TriggerGameActionStatus)] = &[
    ("UNSPECIFIED", TriggerGameActionStatus::Unspecified),
    ("OK", TriggerGameActionStatus::Ok),
    ("UNKNOWN_ACTION", TriggerGameActionStatus::UnknownAction),
    ("MAP_INACTIVE", TriggerGameActionStatus::MapInactive),
    ("RATE_LIMITED", TriggerGameActionStatus::RateLimited),
    ("FAILED", TriggerGameActionStatus::Failed),
    ("HOLD_NOT_ALLOWED", TriggerGameActionStatus::HoldNotAllowed),
    ("FILTERED", TriggerGameActionStatus::Filtered),
];

/// The short name of a trigger status.
pub fn trigger_status_name(status: TriggerGameActionStatus) -> &'static str {
    TRIGGER_STATUSES
        .iter()
        .find(|(_, known)| *known == status)
        .map_or("UNSPECIFIED", |(name, _)| name)
}

/// The trigger status with this short or full name.
pub fn parse_trigger_status(name: &str) -> Option<TriggerGameActionStatus> {
    let wanted = name.trim().to_ascii_uppercase();
    let wanted = wanted
        .strip_prefix("TRIGGER_GAME_ACTION_STATUS_")
        .unwrap_or(&wanted);
    TRIGGER_STATUSES
        .iter()
        .find(|(known, _)| *known == wanted)
        .map(|(_, status)| *status)
}

/// What a trigger status means for the caller, and what a client should do.
pub fn trigger_status_meaning(status: TriggerGameActionStatus) -> (&'static str, &'static str) {
    match status {
        TriggerGameActionStatus::Ok => (
            "The game fired the action.",
            "Nothing. Read the field the action changes to see the new state: the status says the action fired, not what it changed.",
        ),
        TriggerGameActionStatus::UnknownAction => (
            "The game has no triggerable action with this name.",
            "Take the name from telemetry_actions. The list changes between game patches.",
        ),
        TriggerGameActionStatus::MapInactive => (
            "The action belongs to a control map that is not active now, for example a flight action while on foot.",
            "Do not send it again by yourself. Say that it is not available right now: the player presses again in the matching situation (seated, flying, ...).",
        ),
        TriggerGameActionStatus::RateLimited => (
            "The same action was triggered within the last 200 ms, or a hold of this action is still running.",
            "Do not send it again by yourself: the player presses again. Keep one button from sending the same action twice within 200 ms.",
        ),
        TriggerGameActionStatus::Failed => (
            "The game could not fire the action.",
            "Show the message, if the game sent one. Do not send it again by yourself.",
        ),
        TriggerGameActionStatus::HoldNotAllowed => (
            "hold_ms was set, but this action is not holdable.",
            "Send it without hold_ms. telemetry_actions shows which actions are holdable.",
        ),
        TriggerGameActionStatus::Filtered => (
            "The game is blocking this action right now: a cutscene, a menu, or the pilot is incapacitated.",
            "Do not send it again by yourself. The player presses again once they are back in control.",
        ),
        TriggerGameActionStatus::Unspecified => (
            "The game sent no status (0). A newer game may have added a status this SDK release does not know.",
            "Treat it as not fired.",
        ),
    }
}

/// "1 action" or "5 actions": a count of actions as people write it.
pub fn count_of_actions(count: usize) -> String {
    if count == 1 {
        "1 action".to_owned()
    } else {
        format!("{count} actions")
    }
}

/// Why the SDK refused a passphrase text, in words that never repeat the text.
pub fn passphrase_error(error: PassphraseError) -> String {
    match error {
        PassphraseError::TooLong => format!(
            "it is longer than {PASSPHRASE_MAX} characters after trimming; the game refuses a longer one"
        ),
        PassphraseError::NotPrintableAscii => {
            "it holds a character outside printable ASCII (letters, digits, punctuation and spaces from 0x20 to 0x7E)".to_owned()
        }
    }
}

/// The SDK's own hint for a refused passphrase.
pub fn passphrase_hint() -> &'static str {
    PASSPHRASE_HINT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_grpc_code_has_a_name_and_parses_back() {
        for number in 0..=16 {
            let code = Code::from_i32(number);
            let name = code_name(code);
            assert_eq!(parse_code(name), Some(code), "{name}");
        }
        assert_eq!(parse_code("unavailable"), Some(Code::Unavailable));
        assert_eq!(
            parse_code("resource-exhausted"),
            Some(Code::ResourceExhausted)
        );
        assert_eq!(parse_code("nonsense"), None);
    }

    #[test]
    fn every_trigger_status_of_the_schema_is_known() {
        for number in 0..=7 {
            let status = TriggerGameActionStatus::try_from(number).expect("the schema has 0 to 7");
            let name = trigger_status_name(status);
            assert_eq!(parse_trigger_status(name), Some(status));
            assert_eq!(
                parse_trigger_status(status.as_str_name()),
                Some(status),
                "the full schema name parses too"
            );
            let (meaning, next) = trigger_status_meaning(status);
            assert!(!meaning.is_empty() && !next.is_empty());
        }
        assert!(
            TriggerGameActionStatus::try_from(8).is_err(),
            "a new status in the schema needs a meaning here"
        );
    }

    #[test]
    fn last_errors_are_classified_from_the_sdks_own_texts() {
        let malformed = ClientError::MalformedFrame {
            message: "invalid varint".to_owned(),
        }
        .to_string();
        assert_eq!(classify_last_error(&malformed), LastError::MalformedFrame);

        let unavailable =
            ClientError::Rpc(tonic::Status::unavailable("mock server dropped the stream"))
                .to_string();
        assert_eq!(
            classify_last_error(&unavailable),
            LastError::Rpc(Some(Code::Unavailable))
        );

        let throttled =
            ClientError::Rpc(tonic::Status::resource_exhausted("slow down")).to_string();
        assert_eq!(
            classify_last_error(&throttled),
            LastError::Rpc(Some(Code::ResourceExhausted))
        );

        assert_eq!(classify_last_error("something new"), LastError::Other);
    }

    #[test]
    fn an_answer_that_is_no_grpc_is_not_blamed_on_the_schemas() {
        // The message is the one a plain web server led to; the SDK's text holds it.
        let status = tonic::Status::internal("h2 protocol error: http2 error");
        let text = ClientError::Rpc(status.clone()).to_string();
        let kind = classify_last_error(&text);
        assert_eq!(kind, LastError::Rpc(Some(Code::Internal)));
        for (target, first_step) in [
            (Target::Mock, "Call telemetry_mock_status."),
            (Target::Game, "Check the address."),
        ] {
            let (meaning, next) = last_error_help(&kind, &text, target);
            assert!(meaning.contains("probably not the telemetry service"));
            assert!(next.starts_with(first_step), "{next}");
            let described = rpc_error("The call", &status, target, &Redactor::new());
            assert!(described
                .error
                .contains("probably not the telemetry service"));
            assert_eq!(described.next, next);
        }

        // The same web server, when the call notices the end before the connection does.
        let status = tonic::Status::cancelled("operation was canceled");
        let text = ClientError::Rpc(status).to_string();
        let kind = classify_last_error(&text);
        assert_eq!(kind, LastError::Rpc(Some(Code::Cancelled)));
        for (target, first_step) in [
            (Target::Mock, "Call telemetry_mock_status."),
            (Target::Game, "Check the address."),
        ] {
            let (meaning, next) = last_error_help(&kind, &text, target);
            assert!(meaning.contains("not the telemetry service: a web server"));
            assert!(next.starts_with(first_step), "{next}");
        }

        // A service that cancels the call itself is not taken for another program.
        let text = ClientError::Rpc(tonic::Status::cancelled("made-up reason")).to_string();
        let (meaning, _) = last_error_help(&classify_last_error(&text), &text, Target::Game);
        assert!(meaning.contains("was cancelled"), "{meaning}");

        // A stream that broke off after its first frames came from a service that speaks HTTP/2.
        let status =
            tonic::Status::internal("h2 protocol error: error reading a body from connection");
        let text = ClientError::Rpc(status).to_string();
        let (meaning, _) = last_error_help(&classify_last_error(&text), &text, Target::Game);
        assert!(meaning.contains("broke off"), "{meaning}");

        // Another INTERNAL is still an answer that could not be read.
        let text = ClientError::Rpc(tonic::Status::internal("made-up failure")).to_string();
        let (_, next) = last_error_help(&classify_last_error(&text), &text, Target::Game);
        assert!(next.contains("schemas"), "{next}");
    }

    #[test]
    fn every_client_error_names_a_next_step() {
        let errors = [
            ClientError::Unauthenticated,
            ClientError::Rpc(tonic::Status::unavailable("gone")),
            ClientError::MalformedFrame {
                message: "invalid varint".to_owned(),
            },
        ];
        for error in &errors {
            for target in [Target::Mock, Target::Game] {
                let described =
                    client_error("Listing the actions", error, target, &Redactor::new());
                assert!(described.error.starts_with("Listing the actions failed"));
                assert!(!described.next.is_empty());
            }
        }
    }
}
