// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The fake game: the SDK's mock server, driven by tools.
//!
//! `telemetry_mock_start` runs the SDK's `MockServer` on a free port of this computer. It
//! is the default target for everything: a client under test can connect to it, and the
//! tools of this server connect to it with `telemetry_connect`.
//!
//! One fake game runs at a time. It lives on its own small runtime, on its own thread, so
//! that stopping it also cuts open streams: that is how a game that went away looks to a
//! client. (The SDK's own `shutdown` waits for open streams to end.)
//!
//! Every setting of the SDK's builder is an argument, and every failure the mock can
//! simulate can be switched on while it runs with `telemetry_mock_reconfigure`.

use std::{
    collections::BTreeSet,
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use futures_util::FutureExt;
use sc_field_catalog::{Access, FIELDS};
use sc_telemetry_mock::{
    sample_frames, AfterFrames, Behaviour, Counters, ListActions, MockServer, MockServerBuilder,
};
use sc_telemetry_proto::v1::{TelemetryStreamResponse, TriggerGameActionStatus, TriggerableAction};
use serde_json::{json, Map, Value};
use tonic::Code;

use super::{
    capture::{check_capture_path, read_capture, REPLAY_PRIVACY},
    frames, scenario,
    status::{
        code_name, parse_code, parse_trigger_status, trigger_status_name, CODE_NAMES,
        TRIGGER_STATUSES,
    },
    Telemetry,
};
use crate::tool::{clip, ArgSpec, Args, Reply, ToolDef, ToolError, ToolResult};

/// The gap between two frames of the fake game when none is given: the real game's default.
/// (The SDK's mock defaults to 20 ms.)
pub const DEFAULT_INTERVAL: Duration = Duration::from_millis(50);

/// How many times a scenario plays, how many of the SDK's samples are sent, and how many
/// calls get the list of actions before it fails, when the caller does not say.
const DEFAULT_LOOPS: u64 = 20;
const DEFAULT_SAMPLES: u64 = 10;
const DEFAULT_OK_CALLS: u64 = 1;

/// The longest a tool waits for the fake game's counters.
const MAX_WAIT: Duration = Duration::from_secs(10);

/// A running fake game.
pub struct RunningMock {
    server: Mutex<Option<Arc<MockServer>>>,
    runtime: Mutex<Option<tokio::runtime::Runtime>>,
    /// The actions it lists while the list answers. The SDK's settings hold no actions
    /// while the list fails or hangs, so they are kept here for when it answers again.
    actions: Mutex<Vec<TriggerableAction>>,
    /// Where it listens.
    pub address: SocketAddr,
    /// When it started.
    pub started: Instant,
    /// Where its frames came from, in words.
    pub frames_from: Mutex<String>,
    /// The calls of the SDK's builder that made it, as Rust text.
    pub built_with: String,
}

impl RunningMock {
    /// The SDK's server, while it runs.
    pub fn server(&self) -> Option<Arc<MockServer>> {
        lock(&self.server).clone()
    }

    /// Whether its frames are known to be made up: a scenario, or the SDK's sample. Those of
    /// a capture file or of `frames_json` may come from a real game.
    pub fn frames_are_made_up(&self) -> bool {
        let from = lock(&self.frames_from);
        ["the made-up scenario ", "the SDK's sample_frames(", "none"]
            .iter()
            .any(|made_up| from.starts_with(made_up))
    }

    /// The fake game's settings now.
    pub fn behaviour(&self) -> Option<Behaviour> {
        let server = self.server()?;
        let mut snapshot = None;
        // The SDK has no getter: `reconfigure` hands out the settings, and a copy is taken.
        server.reconfigure(|behaviour| snapshot = Some(behaviour.clone()));
        snapshot
    }

    /// The passphrase the fake game demands now, if any.
    pub fn passphrase(&self) -> Option<String> {
        self.behaviour().and_then(|behaviour| behaviour.passphrase)
    }

    /// Stops the fake game: first the SDK's own `shutdown`, then, if open streams keep it
    /// waiting, by dropping its runtime. Returns how it stopped.
    pub async fn stop(&self) -> &'static str {
        let server = lock(&self.server).take();
        let mut how = "at once";
        if let Some(server) = server {
            match Arc::try_unwrap(server) {
                Ok(server) => {
                    how = match tokio::time::timeout(Duration::from_millis(1500), server.shutdown())
                        .await
                    {
                        Ok(()) => "cleanly: the SDK's shutdown closed the port",
                        Err(_) => "by force: open streams kept the SDK's shutdown waiting, so the fake game's runtime was dropped",
                    };
                }
                Err(shared) => drop(shared),
            }
        }
        if let Some(runtime) = lock(&self.runtime).take() {
            runtime.shutdown_background();
        }
        how
    }
}

impl Drop for RunningMock {
    fn drop(&mut self) {
        lock(&self.server).take();
        if let Some(runtime) = lock(&self.runtime).take() {
            runtime.shutdown_background();
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Where the frames of the fake game come from.
#[derive(Debug, Clone)]
pub enum FrameSource {
    /// Frames held in memory, with a description of where they came from.
    Frames(Vec<TelemetryStreamResponse>, String),
    /// A capture file and the frames read from it. In a test of their own, a developer
    /// gets the same with the SDK's `replay_file`.
    Capture(PathBuf, Vec<TelemetryStreamResponse>),
}

/// How `ListTriggerableActions` answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ListMode {
    Ok,
    Fail,
    OkThenFail,
    Hang,
}

/// What a call asked to set. `None` leaves a setting as it is.
#[derive(Debug, Clone, Default)]
pub struct MockSettings {
    /// The frames.
    pub frames: Option<FrameSource>,
    /// The gap between two frames.
    pub interval: Option<Duration>,
    after_frames: Option<AfterFrames>,
    plain_abort: bool,
    corrupt_frames: Option<BTreeSet<usize>>,
    actions: Option<Vec<TriggerableAction>>,
    list_mode: Option<ListMode>,
    list_ok_calls: Option<usize>,
    list_code: Option<Code>,
    list_message: Option<String>,
    trigger_status: Option<TriggerGameActionStatus>,
    trigger_status_for: Option<Vec<(String, TriggerGameActionStatus)>>,
    /// `Some(None)` removes the error.
    trigger_error: Option<Option<(Code, String)>>,
    /// `Some(None)` removes the passphrase.
    pub passphrase: Option<Option<String>>,
}

impl MockSettings {
    /// Whether the call asked for no change. Every field is named here, so that a new
    /// setting cannot be forgotten.
    fn is_empty(&self) -> bool {
        matches!(
            self,
            Self {
                frames: None,
                interval: None,
                after_frames: None,
                plain_abort: _,
                corrupt_frames: None,
                actions: None,
                list_mode: None,
                // These belong to list_mode.
                list_ok_calls: _,
                list_code: _,
                list_message: _,
                trigger_status: None,
                trigger_status_for: None,
                trigger_error: None,
                passphrase: None,
            }
        )
    }
}

/// Actions that the SDK names and that no field of its catalog is bound to. The first three
/// are in the comments of the schema files, the other two in those of the catalog's
/// `fields.toml`. `scripts/ci/sdk-watch.mjs` lists the ones a newer release adds.
const NAMED_ACTIONS: &[&str] = &[
    "v_ifcs_reset_gmeter_max",
    "v_master_mode_set_scm",
    "v_master_mode_set_stealth",
    "v_flight_advanced_hud_toggle",
    "v_operator_mode_cycle_forward",
];

/// The actions the fake game lists when none are given: every action that the SDK names.
/// These are the ones its field catalog binds to a field, [`NAMED_ACTIONS`], and one
/// holdable action the schema names as an example. The SDK has no full list of the game's
/// actions: only a running game does, in its answer to `ListTriggerableActions`.
pub fn default_actions() -> Vec<TriggerableAction> {
    let mut names: Vec<&str> = NAMED_ACTIONS.to_vec();
    for def in FIELDS {
        match def.access {
            Access::ReadOnly => {}
            Access::Toggle { action, .. } => names.push(action),
            Access::Cycle { forward, back } => {
                names.push(forward);
                names.push(back);
            }
        }
    }
    names.sort_unstable();
    names.dedup();
    let mut actions: Vec<TriggerableAction> = names
        .into_iter()
        .map(|name| TriggerableAction {
            action_name: name.to_owned(),
            category: "mock".to_owned(),
            holdable: false,
        })
        .collect();
    actions.push(TriggerableAction {
        action_name: "v_invoke_ping".to_owned(),
        category: "mock".to_owned(),
        holdable: true,
    });
    actions
}

fn code_choices() -> Vec<&'static str> {
    CODE_NAMES.iter().map(|(name, _)| *name).collect()
}

fn status_choices() -> Vec<&'static str> {
    TRIGGER_STATUSES.iter().map(|(name, _)| *name).collect()
}

/// The arguments `telemetry_mock_start` and `telemetry_mock_reconfigure` share.
fn setting_args(start: bool) -> Vec<ArgSpec> {
    let mut frame_choices = scenario::names();
    frame_choices.extend(["sdk_sample", "capture", "json", "none"]);
    let scenarios: Vec<String> = scenario::SCENARIOS
        .iter()
        .map(|listed| format!("\"{}\": {}", listed.name, listed.in_short))
        .collect();
    let codes = code_choices();
    // OK is no error: a stream that ends with it is "end_stream", and a list "ok".
    let errors: Vec<&str> = codes.iter().copied().filter(|name| *name != "OK").collect();
    let statuses = status_choices();
    // Every text is short on purpose: Codex drops all of a tool's descriptions when its
    // schema is over 5,000 bytes. The guide "testing" and docs/tools.md say more.
    vec![
        ArgSpec::string(
            "frames",
            format!(
                "What each stream sends. {} \"sdk_sample\": the SDK's samples, a heart rate only. \
                 \"capture\": the file capture_path. \"json\": frames_json. \"none\": every stream \
                 ends at once.{}",
                scenarios.join(" "),
                if start { " Default \"flight\"." } else { " For the next stream." }
            ),
        )
        .choices(&frame_choices),
        ArgSpec::integer(
            "loops",
            "How many times a scenario plays in a row, 1 to 200. Default 20: one minute of the flight.",
        ),
        ArgSpec::integer(
            "sample_count",
            "With \"sdk_sample\": how many frames, 1 to 5000. Default 10.",
        ),
        ArgSpec::string(
            "capture_path",
            "With \"capture\": the absolute path of a capture file on this computer.",
        ),
        ArgSpec::string(
            "frames_json",
            "With \"json\": a JSON array of at most 2000 frames, as text, each in the shape \
             telemetry_frame returns. Leave a part out, or null, for absent.",
        ),
        ArgSpec::integer(
            "interval_ms",
            if start {
                "Milliseconds between two frames, 1 to 60000. Default 50, as the game."
            } else {
                "Milliseconds between two frames, 1 to 60000. For the next stream."
            },
        ),
        ArgSpec::string(
            "after_frames",
            "After the last frame. \"freeze\": send it again and again (default). \"end_stream\": \
             end with OK. \"abort\": end with abort_code. \"hang\": stay open, send nothing. For \
             the next stream.",
        )
        .choices(&["freeze", "end_stream", "abort", "hang"]),
        ArgSpec::string(
            "abort_code",
            "With \"abort\": the gRPC status code. Default UNAVAILABLE.",
        )
        .choices(&errors),
        ArgSpec::string("abort_message", "With \"abort\": the status message."),
        ArgSpec::integer_list(
            "corrupt_frames",
            "Which messages of each stream to damage so that no client can decode them, counted \
             from 0. An empty list: none. For the next stream.",
        ),
        ArgSpec::secret(
            "passphrase",
            if start {
                "A made-up passphrase to demand. Leave out for none. Never the real game's."
            } else {
                "A new made-up passphrase: open streams that sent another one end with \
                 UNAUTHENTICATED. An empty text removes it. Never the real game's."
            },
        ),
        ArgSpec::object_list(
            "actions",
            "The actions to list. Default: every action that the SDK names; a real game may list more.",
            vec![
                ArgSpec::string("action_name", "The action's name.").required(),
                ArgSpec::string("category", "Default \"mock\"."),
                ArgSpec::boolean("holdable", "Whether hold_ms may be used. Default false."),
            ],
        ),
        ArgSpec::string(
            "list_actions",
            "How the call that lists the actions answers. \"ok\" (default). \"fail\": an error. \
             \"ok_then_fail\": an error after list_actions_ok_calls calls, as when the game exits. \
             \"hang\": never.",
        )
        .choices(&["ok", "fail", "ok_then_fail", "hang"]),
        ArgSpec::integer(
            "list_actions_ok_calls",
            "With \"ok_then_fail\": how many calls succeed, counted since the fake game started. Default 1.",
        ),
        ArgSpec::string(
            "list_actions_code",
            "With \"fail\" or \"ok_then_fail\": the gRPC status code. Default UNAVAILABLE.",
        )
        .choices(&errors),
        ArgSpec::string(
            "list_actions_message",
            "With \"fail\" or \"ok_then_fail\": the status message.",
        ),
        ArgSpec::string(
            "trigger_status",
            "The status every triggered action gets. Default OK.",
        )
        .choices(&statuses),
        ArgSpec::object_list(
            "trigger_status_for",
            "The status of single actions, in place of trigger_status. It stays until you name \
             the action again.",
            vec![
                ArgSpec::string("action_name", "The action's name.").required(),
                ArgSpec::string("status", "Its status.")
                    .choices(&statuses)
                    .required(),
            ],
        ),
        ArgSpec::string(
            "trigger_error_code",
            "Make every triggered action fail with this gRPC status code. OK removes the error.",
        )
        .choices(&codes),
        ArgSpec::string(
            "trigger_error_message",
            "With trigger_error_code: the status message.",
        ),
    ]
}

/// Refuses an argument that does nothing without a certain value of another one.
fn needs(name: &str, setting: &str, values: &[&str]) -> ToolError {
    let quoted: Vec<String> = values.iter().map(|value| format!("\"{value}\"")).collect();
    let values = match quoted.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
        _ => quoted.concat(),
    };
    ToolError::new(
        format!("{name} needs {setting} {values}."),
        format!("Call again with {setting} set to {values}, or leave {name} out."),
    )
}

/// Reads the settings of a call.
///
/// An argument that would do nothing is refused and not dropped without a word: the caller
/// would believe that it holds. Blank text and an argument's default count as "not given"
/// there, because some clients fill in every argument.
async fn parse_settings(args: &Args, start: bool) -> Result<MockSettings, ToolError> {
    let mut settings = MockSettings::default();
    let given = |name: &str| -> Result<Option<String>, ToolError> {
        Ok(args.str(name)?.filter(|text| !text.trim().is_empty()))
    };
    // UNAVAILABLE is what every place below puts in when there is no code.
    let error_code = |name: &str| -> Result<Option<Code>, ToolError> {
        let code = args.str(name)?.map(|text| code_from(&text)).transpose()?;
        Ok(code.filter(|code| *code != Code::Unavailable))
    };

    // Frames.
    let capture_path = given("capture_path")?;
    let frames_json = given("frames_json")?;
    let named = args.str("frames")?;
    let source = match named.as_deref() {
        Some(name) => Some(name.to_owned()),
        None if capture_path.is_some() => Some("capture".to_owned()),
        None if frames_json.is_some() => Some("json".to_owned()),
        None if start => Some(scenario::SCENARIOS[0].name.to_owned()),
        None => None,
    };
    let loops = args.u64_in("loops", DEFAULT_LOOPS, 1, 200)?;
    let samples = args.u64_in("sample_count", DEFAULT_SAMPLES, 1, 5000)?;
    for (name, is_given, sources) in [
        ("loops", loops != DEFAULT_LOOPS, scenario::names()),
        (
            "sample_count",
            samples != DEFAULT_SAMPLES,
            vec!["sdk_sample"],
        ),
        ("capture_path", capture_path.is_some(), vec!["capture"]),
        ("frames_json", frames_json.is_some(), vec!["json"]),
    ] {
        let is_used = source
            .as_deref()
            .is_some_and(|source| sources.contains(&source));
        if is_given && !is_used {
            return Err(needs(name, "frames", &sources));
        }
    }
    if let Some(source) = source {
        settings.frames = Some(match source.as_str() {
            "none" => FrameSource::Frames(Vec::new(), "none".to_owned()),
            "sdk_sample" => {
                FrameSource::Frames(
                    sample_frames(samples as usize),
                    format!("the SDK's sample_frames({samples}): only a heart rate, 60 plus the frame index"),
                )
            }
            "capture" => {
                let Some(path) = capture_path else {
                    return Err(ToolError::new(
                        "frames \"capture\" needs capture_path.",
                        "Call again with capture_path set to the absolute path of a capture file.",
                    ));
                };
                let path = check_capture_path(&path)?;
                // Read once, here, with the checks of read_capture: a regular file, of a
                // size this server reads. (The SDK's replay_file panics on a file it
                // cannot read.)
                let frames = read_capture(&path).await?;
                if frames.is_empty() {
                    return Err(ToolError::new(
                        format!("The capture at {} holds no frames.", path.display()),
                        "Record one with telemetry_capture_record, or write one with telemetry_capture_write_sample.",
                    ));
                }
                FrameSource::Capture(path, frames)
            }
            "json" => {
                let Some(text) = frames_json else {
                    return Err(ToolError::new(
                        "frames \"json\" needs frames_json.",
                        "Call again with frames_json set to a JSON array of frames.",
                    ));
                };
                FrameSource::Frames(parse_frames_json(&text)?, "frames_json".to_owned())
            }
            name => {
                match scenario::frames(name, loops as usize) {
                    Some(Ok(frames)) => FrameSource::Frames(
                        frames,
                        format!("the made-up scenario \"{name}\", played {loops} times in a row"),
                    ),
                    Some(Err(error)) => return Err(ToolError::new(
                        format!("The scenario \"{name}\" does not match the schemas: {error}"),
                        "This is a bug in sc-blackbox-mcp. Use frames \"sdk_sample\" meanwhile.",
                    )),
                    None => {
                        return Err(ToolError::new(
                            format!("There is no frame source \"{}\".", clip(name, 40)),
                            "Use one of the values listed for `frames`.",
                        ))
                    }
                }
            }
        });
    }

    if args.has("interval_ms") {
        settings.interval = Some(Duration::from_millis(args.u64_in(
            "interval_ms",
            50,
            1,
            60_000,
        )?));
    } else if start {
        settings.interval = Some(DEFAULT_INTERVAL);
    }

    // After the last frame.
    let abort_code = error_code("abort_code")?;
    let abort_message = given("abort_message")?;
    let after_frames = args.str("after_frames")?;
    if after_frames.as_deref() != Some("abort") && (abort_code.is_some() || abort_message.is_some())
    {
        return Err(ToolError::new(
            "abort_code and abort_message need after_frames \"abort\".",
            "Call again with after_frames set to \"abort\".",
        ));
    }
    match after_frames.as_deref() {
        Some("freeze") => settings.after_frames = Some(AfterFrames::Freeze),
        Some("end_stream") => settings.after_frames = Some(AfterFrames::EndStream),
        Some("hang") => settings.after_frames = Some(AfterFrames::Hang),
        Some("abort") => {
            if abort_code.is_none() && abort_message.is_none() {
                settings.plain_abort = true;
            }
            settings.after_frames = Some(AfterFrames::Abort {
                code: abort_code.unwrap_or(Code::Unavailable),
                message: abort_message
                    .unwrap_or_else(|| "mock server dropped the stream".to_owned()),
            });
        }
        _ => {}
    }

    if let Some(indices) = args.u64_list("corrupt_frames")? {
        settings.corrupt_frames = Some(indices.into_iter().map(|index| index as usize).collect());
    }

    if let Some(text) = args.str("passphrase")? {
        // Without the blanks around it: the SDK's client cuts them off what it sends, so
        // with them no client that uses the SDK could connect.
        let text = text.trim();
        settings.passphrase = Some((!text.is_empty()).then(|| text.to_owned()));
    }

    // Actions.
    if let Some(listed) = args.obj_list("actions")? {
        let mut actions = Vec::with_capacity(listed.len());
        for action in listed {
            actions.push(TriggerableAction {
                action_name: action.required_str("action_name")?,
                category: action.str("category")?.unwrap_or_else(|| "mock".to_owned()),
                holdable: action.flag("holdable", false)?,
            });
        }
        settings.actions = Some(actions);
    }
    settings.list_mode = match args.str("list_actions")?.as_deref() {
        Some("ok") => Some(ListMode::Ok),
        Some("fail") => Some(ListMode::Fail),
        Some("ok_then_fail") => Some(ListMode::OkThenFail),
        Some("hang") => Some(ListMode::Hang),
        _ => None,
    };
    let ok_calls = args.u64_in("list_actions_ok_calls", DEFAULT_OK_CALLS, 0, 1_000_000)?;
    settings.list_ok_calls = (ok_calls != DEFAULT_OK_CALLS).then_some(ok_calls as usize);
    settings.list_code = error_code("list_actions_code")?;
    settings.list_message = given("list_actions_message")?;
    let list_extras = settings.list_ok_calls.is_some()
        || settings.list_code.is_some()
        || settings.list_message.is_some();
    if list_extras
        && !matches!(
            settings.list_mode,
            Some(ListMode::Fail | ListMode::OkThenFail)
        )
    {
        return Err(ToolError::new(
            "list_actions_ok_calls, list_actions_code and list_actions_message need list_actions \"fail\" or \"ok_then_fail\".",
            "Call again with list_actions set.",
        ));
    }
    if settings.list_ok_calls.is_some() && settings.list_mode != Some(ListMode::OkThenFail) {
        return Err(needs(
            "list_actions_ok_calls",
            "list_actions",
            &["ok_then_fail"],
        ));
    }

    // Triggers.
    if let Some(name) = args.str("trigger_status")? {
        settings.trigger_status = Some(status_from(&name)?);
    }
    if let Some(listed) = args.obj_list("trigger_status_for")? {
        let mut statuses = Vec::with_capacity(listed.len());
        for entry in listed {
            statuses.push((
                entry.required_str("action_name")?,
                status_from(&entry.required_str("status")?)?,
            ));
        }
        settings.trigger_status_for = Some(statuses);
    }
    let trigger_message = given("trigger_error_message")?;
    match args.str("trigger_error_code")? {
        Some(name) => {
            let code = code_from(&name)?;
            if code == Code::Ok && trigger_message.is_some() {
                return Err(ToolError::new(
                    "trigger_error_message needs an error, and trigger_error_code \"OK\" removes it.",
                    "Call again with another trigger_error_code, or leave trigger_error_message out.",
                ));
            }
            settings.trigger_error = Some(if code == Code::Ok {
                None
            } else {
                Some((code, trigger_message.unwrap_or_default()))
            });
        }
        None if trigger_message.is_some() => {
            return Err(ToolError::new(
                "trigger_error_message needs trigger_error_code.",
                "Call again with trigger_error_code set.",
            ))
        }
        None => {}
    }

    Ok(settings)
}

fn code_from(name: &str) -> Result<Code, ToolError> {
    parse_code(name).ok_or_else(|| {
        ToolError::new(
            format!("\"{}\" is not a gRPC status code.", clip(name, 40)),
            format!("Use one of: {}.", code_choices().join(", ")),
        )
    })
}

fn status_from(name: &str) -> Result<TriggerGameActionStatus, ToolError> {
    parse_trigger_status(name).ok_or_else(|| {
        ToolError::new(
            format!("\"{}\" is not a trigger status.", clip(name, 40)),
            format!("Use one of: {}.", status_choices().join(", ")),
        )
    })
}

/// Reads frames from JSON text: an array of frames, or one frame.
pub fn parse_frames_json(text: &str) -> Result<Vec<TelemetryStreamResponse>, ToolError> {
    let value: Value = serde_json::from_str(text).map_err(|error| {
        ToolError::new(
            format!("frames_json is not valid JSON: {error}."),
            "Send a JSON array of frames, for example [{\"actor\":{\"vitals\":{\"heart_rate\":72}}}].",
        )
    })?;
    let items = match value {
        Value::Array(items) => items,
        object @ Value::Object(_) => vec![object],
        _ => {
            return Err(ToolError::new(
                "frames_json must be a JSON array of frames.",
                "Send a JSON array of objects, each one frame.",
            ))
        }
    };
    if items.len() > 2000 {
        return Err(ToolError::new(
            format!(
                "frames_json holds {} frames; the most is 2000.",
                items.len()
            ),
            "Send fewer frames, or write a capture file and replay it with capture_path.",
        ));
    }
    let mut frames_out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let frame = frames::from_json(item).map_err(|error| {
            ToolError::new(
                format!("Frame {index} of frames_json does not match the schemas: {}.", clip(&error, 300)),
                "Use the field names of the schemas: sdk_describe with name \"TelemetryStreamResponse\" shows them, and telemetry_frame shows a whole frame.",
            )
        })?;
        frames_out.push(frame);
    }
    Ok(frames_out)
}

/// A Rust string literal of `text`, shortened, for the builder chain shown to the caller.
fn rust_text(text: &str) -> String {
    format!("{:?}", clip(text, 60))
}

/// Builds the SDK's builder from the settings, with the builder's own methods.
///
/// Returns the builder and the same chain of calls as Rust text: what a developer writes
/// in a test of their own to get this fake game from the SDK's mock crate.
fn build(settings: MockSettings) -> (MockServerBuilder, String) {
    let mut builder = MockServer::builder();
    let mut calls = vec!["MockServer::builder()".to_owned()];

    builder = match settings.frames {
        Some(FrameSource::Frames(frames_in, _)) => {
            calls.push(format!(".frames(<{} frames>)", frames_in.len()));
            builder.frames(frames_in)
        }
        Some(FrameSource::Capture(path, frames_in)) => {
            // What the caller writes is the SDK's replay_file, which reads the file and
            // passes its frames to `frames`. Here the file was read already, so the
            // frames go in directly. A path is shown whole: it is what the caller needs.
            calls.push(format!(".replay_file({:?})", path.display().to_string()));
            builder.frames(frames_in)
        }
        None => builder,
    };
    if let Some(interval) = settings.interval {
        calls.push(format!(
            ".interval(Duration::from_millis({}))",
            interval.as_millis()
        ));
        builder = builder.interval(interval);
    }
    builder = match settings.after_frames {
        None => builder,
        Some(AfterFrames::Freeze) => {
            calls.push(".freeze()".to_owned());
            builder.freeze()
        }
        Some(AfterFrames::EndStream) => {
            calls.push(".end_stream()".to_owned());
            builder.end_stream()
        }
        Some(AfterFrames::Hang) => {
            calls.push(".hang()".to_owned());
            builder.hang()
        }
        Some(AfterFrames::Abort { .. }) if settings.plain_abort => {
            calls.push(".abort()".to_owned());
            builder.abort()
        }
        Some(AfterFrames::Abort { code, message }) => {
            calls.push(format!(
                ".after_frames(AfterFrames::Abort {{ code: Code::{code:?}, message: {}.to_owned() }})",
                rust_text(&message)
            ));
            builder.after_frames(AfterFrames::Abort { code, message })
        }
    };
    if let Some(indices) = settings.corrupt_frames {
        calls.push(format!(
            ".corrupt_frames({:?})",
            indices.iter().collect::<Vec<_>>()
        ));
        builder = builder.corrupt_frames(indices);
    }
    if let Some(Some(passphrase)) = settings.passphrase {
        calls.push(".passphrase(<the made-up passphrase>)".to_owned());
        builder = builder.passphrase(passphrase);
    }

    let actions = settings.actions.unwrap_or_else(default_actions);
    let plain = actions.iter().all(|action| !action.holdable);
    let pairs = |actions: &[TriggerableAction]| -> Vec<(String, String)> {
        actions
            .iter()
            .map(|action| (action.action_name.clone(), action.category.clone()))
            .collect()
    };
    let code = settings.list_code;
    let message = settings.list_message.clone();
    let count = actions.len();
    builder = match settings.list_mode.unwrap_or(ListMode::Ok) {
        // The builder's `actions` cannot mark an action holdable; `list_actions` can.
        ListMode::Ok if plain => {
            calls.push(format!(".actions(<{count} (action_name, category) pairs>)"));
            let owned = pairs(&actions);
            builder.actions(
                owned
                    .iter()
                    .map(|(name, category)| (name.as_str(), category.as_str())),
            )
        }
        ListMode::Ok => {
            calls.push(format!(".list_actions(ListActions::Ok(<{count} actions>))"));
            builder.list_actions(ListActions::Ok(actions))
        }
        ListMode::Fail => {
            let code = code.unwrap_or(Code::Unavailable);
            let message =
                message.unwrap_or_else(|| "mock server refuses to list the actions".to_owned());
            calls.push(format!(
                ".fail_list_actions(Code::{code:?}, {})",
                rust_text(&message)
            ));
            builder.fail_list_actions(code, message)
        }
        ListMode::OkThenFail if plain && code.is_none() && message.is_none() => {
            let calls_ok = settings.list_ok_calls.unwrap_or(DEFAULT_OK_CALLS as usize);
            calls.push(format!(
                ".fail_list_actions_after({calls_ok}, <{count} (action_name, category) pairs>)"
            ));
            let owned = pairs(&actions);
            builder.fail_list_actions_after(
                calls_ok,
                owned
                    .iter()
                    .map(|(name, category)| (name.as_str(), category.as_str())),
            )
        }
        ListMode::OkThenFail => {
            let calls_ok = settings.list_ok_calls.unwrap_or(DEFAULT_OK_CALLS as usize);
            let code = code.unwrap_or(Code::Unavailable);
            let message = message.unwrap_or_else(|| "mock server is no longer the game".to_owned());
            calls.push(format!(
                ".list_actions(ListActions::OkThenFail {{ calls_ok: {calls_ok}, actions: <{count} actions>, code: Code::{code:?}, message: {}.to_owned() }})",
                rust_text(&message)
            ));
            builder.list_actions(ListActions::OkThenFail {
                calls_ok,
                actions,
                code,
                message,
            })
        }
        ListMode::Hang => {
            calls.push(".list_actions(ListActions::Hang)".to_owned());
            builder.list_actions(ListActions::Hang)
        }
    };

    if let Some(status) = settings.trigger_status {
        calls.push(format!(
            ".trigger_status(TriggerGameActionStatus::{status:?})"
        ));
        builder = builder.trigger_status(status);
    }
    for (action, status) in settings.trigger_status_for.unwrap_or_default() {
        calls.push(format!(
            ".trigger_status_for({}, TriggerGameActionStatus::{status:?})",
            rust_text(&action)
        ));
        builder = builder.trigger_status_for(action, status);
    }
    if let Some(Some((code, message))) = settings.trigger_error {
        calls.push(format!(
            ".fail_trigger(Code::{code:?}, {})",
            rust_text(&message)
        ));
        builder = builder.fail_trigger(code, message);
    }
    calls.push(".start().await".to_owned());
    (builder, calls.concat())
}

/// Changes the settings of a running fake game. `listed` is [`RunningMock::actions`].
fn apply(
    behaviour: &mut Behaviour,
    settings: MockSettings,
    frames_in: Option<Vec<TelemetryStreamResponse>>,
    listed: &mut Vec<TriggerableAction>,
) {
    if let Some(frames_in) = frames_in {
        behaviour.frames = frames_in;
    }
    if let Some(interval) = settings.interval {
        behaviour.interval = interval;
    }
    if let Some(after_frames) = settings.after_frames {
        behaviour.after_frames = after_frames;
    }
    if let Some(indices) = settings.corrupt_frames {
        behaviour.corrupt_frames = indices;
    }
    if let Some(passphrase) = settings.passphrase {
        behaviour.passphrase = passphrase;
    }

    if let Some(new) = settings.actions {
        // Only the actions change: how the call answers is a setting of its own.
        if let ListActions::Ok(actions) | ListActions::OkThenFail { actions, .. } =
            &mut behaviour.list_actions
        {
            actions.clone_from(&new);
        }
        *listed = new;
    }
    if let Some(mode) = settings.list_mode {
        let actions = listed.clone();
        let code = settings.list_code.unwrap_or(Code::Unavailable);
        behaviour.list_actions = match mode {
            ListMode::Ok => ListActions::Ok(actions),
            ListMode::Fail => ListActions::Fail {
                code,
                message: settings
                    .list_message
                    .unwrap_or_else(|| "mock server refuses to list the actions".to_owned()),
            },
            ListMode::OkThenFail => ListActions::OkThenFail {
                calls_ok: settings.list_ok_calls.unwrap_or(DEFAULT_OK_CALLS as usize),
                actions,
                code,
                message: settings
                    .list_message
                    .unwrap_or_else(|| "mock server is no longer the game".to_owned()),
            },
            ListMode::Hang => ListActions::Hang,
        };
    }

    if let Some(status) = settings.trigger_status {
        behaviour.triggers.default = status;
    }
    if let Some(statuses) = settings.trigger_status_for {
        for (action, status) in statuses {
            behaviour.triggers.per_action.insert(action, status);
        }
    }
    if let Some(error) = settings.trigger_error {
        behaviour.triggers.error = error;
    }
}

fn after_frames_json(after_frames: &AfterFrames) -> Value {
    match after_frames {
        AfterFrames::Freeze => json!("freeze: the last frame is sent again at every interval"),
        AfterFrames::EndStream => json!("end_stream: the stream ends with status OK"),
        AfterFrames::Hang => json!("hang: the stream stays open and sends nothing"),
        AfterFrames::Abort { code, message } => json!(format!(
            "abort: the stream ends with {} \"{}\"",
            code_name(*code),
            clip(message, 120)
        )),
    }
}

fn behaviour_json(behaviour: &Behaviour) -> Value {
    let (list_mode, actions) = match &behaviour.list_actions {
        ListActions::Ok(actions) => ("ok".to_owned(), Some(actions)),
        ListActions::Fail { code, message } => (
            format!("fail: {} \"{}\"", code_name(*code), clip(message, 120)),
            None,
        ),
        ListActions::OkThenFail {
            calls_ok,
            actions,
            code,
            message,
        } => (
            format!(
                "ok_then_fail: the first {calls_ok} calls succeed, then {} \"{}\"",
                code_name(*code),
                clip(message, 120)
            ),
            Some(actions),
        ),
        ListActions::Hang => ("hang: never answers".to_owned(), None),
    };
    let mut out = Map::new();
    out.insert("frames".into(), json!(behaviour.frames.len()));
    out.insert(
        "interval_ms".into(),
        json!(behaviour.interval.as_millis() as u64),
    );
    out.insert(
        "after_frames".into(),
        after_frames_json(&behaviour.after_frames),
    );
    out.insert(
        "corrupt_frames".into(),
        json!(behaviour.corrupt_frames.iter().collect::<Vec<_>>()),
    );
    out.insert(
        "passphrase".into(),
        json!(if behaviour.passphrase.is_some() {
            "demanded (telemetry_connect with target \"mock\" sends it by itself)"
        } else {
            "none: every call is accepted"
        }),
    );
    out.insert("list_actions".into(), json!(list_mode));
    if let Some(actions) = actions {
        out.insert("actions_listed".into(), json!(actions.len()));
        out.insert(
            "holdable_actions".into(),
            json!(actions
                .iter()
                .filter(|action| action.holdable)
                .map(|action| action.action_name.clone())
                .take(20)
                .collect::<Vec<_>>()),
        );
    }
    out.insert(
        "trigger_status".into(),
        json!(trigger_status_name(behaviour.triggers.default)),
    );
    if !behaviour.triggers.per_action.is_empty() {
        let mut per_action: Vec<(&String, &TriggerGameActionStatus)> =
            behaviour.triggers.per_action.iter().collect();
        per_action.sort();
        let mut map = Map::new();
        for (action, status) in per_action.into_iter().take(50) {
            map.insert(action.clone(), json!(trigger_status_name(*status)));
        }
        out.insert("trigger_status_for".into(), Value::Object(map));
    }
    if let Some((code, message)) = &behaviour.triggers.error {
        out.insert(
            "trigger_error".into(),
            json!(format!("{} \"{}\"", code_name(*code), clip(message, 120))),
        );
    }
    Value::Object(out)
}

/// The fake game's counters as JSON.
pub fn counters_json(counters: &Counters) -> Value {
    let now = Instant::now();
    let shown = 20;
    let skip = counters.trigger_calls.len().saturating_sub(shown);
    let triggers: Vec<Value> = counters
        .trigger_calls
        .iter()
        .zip(&counters.trigger_holds)
        .skip(skip)
        .map(|(name, hold)| json!({ "action_name": name, "hold_ms": hold }))
        .collect();
    let mut out = Map::new();
    out.insert("stream_opens".into(), json!(counters.stream_opens));
    out.insert("frames_sent".into(), json!(counters.frames_sent));
    out.insert("frames_corrupted".into(), json!(counters.frames_corrupted));
    out.insert("rejected_calls".into(), json!(counters.rejected_calls));
    out.insert(
        "list_actions_calls".into(),
        json!(counters.list_actions_calls.len()),
    );
    if let Some(last) = counters.list_actions_calls.last() {
        out.insert(
            "last_list_actions_call_ms_ago".into(),
            json!(now.saturating_duration_since(*last).as_millis() as u64),
        );
    }
    out.insert("trigger_calls".into(), json!(counters.trigger_calls.len()));
    out.insert("last_triggers".into(), Value::Array(triggers));
    if skip > 0 {
        out.insert(
            "last_triggers_note".into(),
            json!(format!(
                "The newest {shown} of {} are shown.",
                counters.trigger_calls.len()
            )),
        );
    }
    Value::Object(out)
}

fn no_mock() -> ToolError {
    ToolError::new(
        "No fake game is running.",
        "Call telemetry_mock_start first.",
    )
}

impl Telemetry {
    /// The running fake game, if any.
    pub fn mock(&self) -> Option<Arc<RunningMock>> {
        lock(&self.mock).clone()
    }

    /// Starts the fake game with these settings. Fails when one runs already.
    pub async fn start_mock(&self, settings: MockSettings) -> Result<Arc<RunningMock>, ToolError> {
        let _lifecycle = self.lifecycle.lock().await;
        if let Some(running) = self.mock() {
            return Err(ToolError::new(
                format!(
                    "A fake game is already running at {}. Only one runs at a time.",
                    running.address
                ),
                "Change it with telemetry_mock_reconfigure, or call telemetry_mock_stop and start again.",
            ));
        }
        let frames_from = match &settings.frames {
            Some(FrameSource::Frames(_, from)) => from.clone(),
            Some(FrameSource::Capture(path, frames_in)) => {
                format!(
                    "the capture file {} ({} frames)",
                    path.display(),
                    frames_in.len()
                )
            }
            None => "none".to_owned(),
        };
        let actions = settings.actions.clone().unwrap_or_else(default_actions);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("sc-blackbox-mock")
            .enable_all()
            .build()
            .map_err(|error| {
                ToolError::new(
                    format!("The fake game could not start: {error}."),
                    "Try once more.",
                )
            })?;
        // The SDK's builder and `start` panic when a capture cannot be read or no port can
        // be bound. They run inside a task, so that a panic becomes an answer.
        let started = runtime
            .spawn(async move {
                let (builder, built_with) = build(settings);
                (builder.start().await, built_with)
            })
            .await;
        let (server, built_with) = match started {
            Ok(started) => started,
            Err(error) => {
                runtime.shutdown_background();
                let reason = panic_text(error);
                return Err(ToolError::new(
                    format!("The fake game could not start: {}.", clip(&reason, 300)),
                    "Check the arguments and try once more.",
                ));
            }
        };
        let running = Arc::new(RunningMock {
            address: server.addr(),
            server: Mutex::new(Some(Arc::new(server))),
            runtime: Mutex::new(Some(runtime)),
            actions: Mutex::new(actions),
            started: Instant::now(),
            frames_from: Mutex::new(frames_from),
            built_with,
        });
        *lock(&self.mock) = Some(running.clone());
        self.mock_starts.send_modify(|starts| *starts += 1);
        Ok(running)
    }

    /// Waits up to `wait` for a fake game to run. Returns at once when one runs already.
    pub async fn wait_for_mock(&self, wait: Duration) {
        // Watched before the first look, so that a start between the two is not missed.
        let mut starts = self.mock_starts.subscribe();
        let started = async {
            while self.mock().is_none() {
                if starts.changed().await.is_err() {
                    return;
                }
            }
        };
        let _ = tokio::time::timeout(wait, started).await;
    }

    /// Stops the fake game. Returns how it stopped and its last counters, or `None` when
    /// none was running.
    pub async fn stop_mock(&self) -> Option<(&'static str, Counters, SocketAddr)> {
        let _lifecycle = self.lifecycle.lock().await;
        let running = lock(&self.mock).take()?;
        let counters = running
            .server()
            .map(|server| server.counters())
            .unwrap_or_default();
        let how = running.stop().await;
        Some((how, counters, running.address))
    }
}

fn panic_text(error: tokio::task::JoinError) -> String {
    if !error.is_panic() {
        return "its start was cancelled".to_owned();
    }
    let payload = error.into_panic();
    if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_owned()
    } else {
        "the SDK's mock stopped with an error".to_owned()
    }
}

fn mock_json(running: &RunningMock) -> Value {
    let mut out = Map::new();
    out.insert("running".into(), json!(running.server().is_some()));
    out.insert("address".into(), json!(running.address.to_string()));
    out.insert(
        "uptime_seconds".into(),
        json!(running.started.elapsed().as_secs()),
    );
    out.insert(
        "frames_from".into(),
        json!(lock(&running.frames_from).clone()),
    );
    if let Some(behaviour) = running.behaviour() {
        out.insert("settings".into(), behaviour_json(&behaviour));
    }
    if let Some(server) = running.server() {
        out.insert("uri".into(), json!(server.uri()));
        out.insert("counters".into(), counters_json(&server.counters()));
    }
    Value::Object(out)
}

async fn start(state: Arc<Telemetry>, args: Args) -> ToolResult {
    let settings = parse_settings(&args, true).await?;
    // What was asked for has readings that it leaves out on purpose: say where they are.
    let leaves_out = settings
        .frames
        .as_ref()
        .is_some_and(|frames| !matches!(frames, FrameSource::Frames(_, from) if from.contains(scenario::ALL_READINGS)));
    let running = state.start_mock(settings).await?;
    let mut out = mock_json(&running);
    out["sdk_builder"] = json!({
        "rust": running.built_with,
        "note": "The same fake game in a test of your own, with the SDK's sc-telemetry-mock crate. telemetry_mock_reconfigure is MockServer::reconfigure there.",
    });
    let mut next = "Call telemetry_connect with target \"mock\" to read it with this server's tools. Your own client can connect to the address directly. ".to_owned();
    if running.frames_are_made_up() {
        next.push_str("It is a fake: every name and number in its frames is made up.");
    } else {
        next.push_str(&format!(
            "It is a fake that sends the frames you gave it. {REPLAY_PRIVACY}"
        ));
    }
    if leaves_out {
        next.push_str(&format!(
            " To see every reading of the SDK with data, use frames \"{}\".",
            scenario::ALL_READINGS
        ));
    }
    out["next"] = json!(next);
    Ok(Reply::Json(out))
}

async fn reconfigure(state: Arc<Telemetry>, args: Args) -> ToolResult {
    let running = state.mock().ok_or_else(no_mock)?;
    let mut settings = parse_settings(&args, false).await?;
    let frames_in = match settings.frames.take() {
        None => None,
        Some(FrameSource::Frames(frames_in, from)) => {
            *lock(&running.frames_from) = from;
            Some(frames_in)
        }
        Some(FrameSource::Capture(path, frames_in)) => {
            *lock(&running.frames_from) = format!(
                "the capture file {} ({} frames)",
                path.display(),
                frames_in.len()
            );
            Some(frames_in)
        }
    };
    let server = running.server().ok_or_else(no_mock)?;
    let changes_nothing = frames_in.is_none() && settings.is_empty();
    let changes_streams = frames_in.is_some()
        || settings.interval.is_some()
        || settings.after_frames.is_some()
        || settings.corrupt_frames.is_some();
    server.reconfigure(|behaviour| {
        apply(behaviour, settings, frames_in, &mut lock(&running.actions));
    });
    let mut out = mock_json(&running);
    out["next"] = json!(if changes_nothing {
        "Nothing changed: the call sets nothing. An argument that belongs to another one, such as loops to frames, counts only together with it."
    } else if changes_streams {
        "Frames, interval, after_frames and corrupt_frames apply to the next stream: an open stream keeps the ones it started with. To see them on this server's connection, make the stream start again (telemetry_disconnect, then telemetry_connect). Everything else applies from the next call or frame."
    } else {
        "The change applies from the next call or frame. Call telemetry_status to see how the connection reacts."
    });
    Ok(Reply::Json(out))
}

async fn status(state: Arc<Telemetry>, args: Args) -> ToolResult {
    let not_running = || {
        json!({
            "running": false,
            "next": "Call telemetry_mock_start to start the fake game.",
        })
    };
    let Some(running) = state.mock() else {
        return Ok(Reply::Json(not_running()));
    };
    let mut waited = None;
    if let Some(what) = args.str("wait_for")? {
        let count = args.u64_in("count", 1, 1, 10_000_000)? as usize;
        let timeout = Duration::from_millis(args.u64_in(
            "timeout_ms",
            2000,
            1,
            MAX_WAIT.as_millis() as u64,
        )?);
        let server = running.server().ok_or_else(no_mock)?;
        // The SDK's wait_for helpers panic when the count is not reached in time, which
        // suits a test and not a tool: a wait that ran out is an ordinary answer here, not
        // a panic in the log. So the counters are watched first, and the SDK's helper is
        // called once the count is there: it then returns at once with what it saw.
        let seen = |counters: &Counters| match what.as_str() {
            "list_actions_calls" => counters.list_actions_calls.len(),
            "trigger_calls" => counters.trigger_calls.len(),
            "stream_opens" => counters.stream_opens,
            _ => counters.frames_sent,
        };
        let deadline = tokio::time::Instant::now() + timeout;
        let mut reached = seen(&server.counters()) >= count;
        while !reached && running.server().is_some() && tokio::time::Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(5)).await;
            reached = seen(&server.counters()) >= count;
        }
        if reached {
            let grace = Duration::from_secs(1);
            let helper = async {
                match what.as_str() {
                    "list_actions_calls" => {
                        server.wait_for_list_actions_calls(count, grace).await;
                    }
                    "trigger_calls" => {
                        server.wait_for_trigger_calls(count, grace).await;
                    }
                    "stream_opens" => {
                        server.wait_for_stream_opens(count, grace).await;
                    }
                    _ => {
                        server.wait_for_frames_sent(count, grace).await;
                    }
                }
            };
            // The counters only rise, so the helper cannot run out. Should a later SDK
            // change that, its panic is an answer here and not the end of the call.
            reached = std::panic::AssertUnwindSafe(helper)
                .catch_unwind()
                .await
                .is_ok();
        }
        waited = Some(if reached {
            format!("reached: at least {count} {what}")
        } else if running.server().is_none() {
            format!("not reached: the fake game was stopped during the wait, before it saw {count} {what}")
        } else {
            format!(
                "not reached: fewer than {count} {what} within {} ms",
                timeout.as_millis()
            )
        });
    }
    // Another call may have stopped it during the wait: then its address is closed.
    let mut out = if running.server().is_some() {
        mock_json(&running)
    } else {
        not_running()
    };
    if let Some(waited) = waited {
        out["waited"] = json!(waited);
    }
    Ok(Reply::Json(out))
}

async fn stop(state: Arc<Telemetry>, _args: Args) -> ToolResult {
    let Some((how, counters, address)) = state.stop_mock().await else {
        return Ok(Reply::Json(json!({
            "running": false,
            "note": "No fake game was running.",
        })));
    };
    let connected = state
        .connection()
        .is_some_and(|connection| connection.address == address.to_string());
    let mut out = json!({
        "running": false,
        "stopped": how,
        "address": address.to_string(),
        "final_counters": counters_json(&counters),
    });
    if connected {
        out["next"] = json!(
            "This server's connection to the fake game is still open and now sees what a client sees when the game goes away: telemetry_status shows it. Call telemetry_disconnect when you are done."
        );
    }
    Ok(Reply::Json(out))
}

/// The fake game's tools.
pub fn tools(state: Arc<Telemetry>) -> Vec<ToolDef> {
    let with = |state: &Arc<Telemetry>| state.clone();
    vec![
        {
            let state = with(&state);
            ToolDef::new(
                "telemetry_mock_start",
                "Start the fake game",
                "Use this to get a telemetry service to test against without the game. Starts the \
                 SDK's mock server on a free port of this computer and returns its address. By \
                 default it sends a made-up flight, lists actions and demands no passphrase. Every \
                 failure a client must survive can be set here or later with \
                 telemetry_mock_reconfigure. The answer also shows the SDK builder calls that \
                 make the same fake game in a Rust test. One fake game runs at a time.",
                move |args| start(state.clone(), args),
            )
            .args(setting_args(true))
            .not_destructive()
        },
        {
            let state = with(&state);
            ToolDef::new(
                "telemetry_mock_reconfigure",
                "Change the running fake game",
                "Use this to make the running fake game fail or change while a client is \
                 connected: a new passphrase (as when the player makes a new one), failing or \
                 hanging calls, other trigger statuses, corrupt frames, other frames. Only the \
                 arguments you give change. There is one fake game; this changes it.",
                move |args| reconfigure(state.clone(), args),
            )
            .args(setting_args(false))
            .not_destructive()
        },
        {
            let state = with(&state);
            ToolDef::new(
                "telemetry_mock_status",
                "What the fake game saw",
                "Use this to check what the fake game received: streams opened, frames sent, \
                 calls refused for the passphrase, and every triggered action with its hold. \
                 Also returns its address and settings. With wait_for it waits until a counter \
                 reaches a number, which is how to check that a client did something.",
                move |args| status(state.clone(), args),
            )
            .arg(
                ArgSpec::string(
                    "wait_for",
                    "Wait until this counter reaches `count`: stream_opens, frames_sent, list_actions_calls or trigger_calls. Leave out to answer at once.",
                )
                .choices(&["stream_opens", "frames_sent", "list_actions_calls", "trigger_calls"]),
            )
            .arg(ArgSpec::integer(
                "count",
                "With wait_for: the number the counter must reach, counted since the fake game started. Default 1.",
            ))
            .arg(ArgSpec::integer(
                "timeout_ms",
                "With wait_for: how long to wait, from 1 to 10000 milliseconds. Default 2000.",
            ))
            .read_only()
        },
        {
            let state = with(&state);
            ToolDef::new(
                "telemetry_mock_stop",
                "Stop the fake game",
                "Use this when you are done with the fake game, or to see how a client reacts \
                 when the game goes away: open streams are cut. Returns the final counters.",
                move |args| stop(state.clone(), args),
            )
            .not_destructive()
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_actions_are_every_action_the_sdk_names() {
        let actions = default_actions();
        // Every action that a schema file names in a comment. The field catalog's own are
        // read from the catalog itself.
        let mut missing: Vec<String> = Vec::new();
        for message in frames::pool().files() {
            let file = message.file_descriptor_proto();
            for location in file.source_code_info.iter().flat_map(|info| &info.location) {
                let comments = [
                    location.leading_comments.as_deref(),
                    location.trailing_comments.as_deref(),
                ];
                for word in comments
                    .into_iter()
                    .flatten()
                    .flat_map(|text| text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')))
                    .filter(|word| word.starts_with("v_"))
                {
                    if !actions.iter().any(|action| action.action_name == word) {
                        missing.push(word.to_owned());
                    }
                }
            }
        }
        assert!(
            missing.is_empty(),
            "the schema files name actions that the fake game does not list: {missing:?}. Add \
             them to NAMED_ACTIONS in src/telemetry/mock.rs."
        );
        for name in NAMED_ACTIONS {
            assert!(
                !FIELDS.iter().any(|def| match def.access {
                    Access::ReadOnly => false,
                    Access::Toggle { action, .. } => action == *name,
                    Access::Cycle { forward, back } => forward == *name || back == *name,
                }),
                "the field catalog binds {name} now: take it out of NAMED_ACTIONS"
            );
        }
        let holdable: Vec<&str> = actions
            .iter()
            .filter(|action| action.holdable)
            .map(|action| action.action_name.as_str())
            .collect();
        assert_eq!(holdable, ["v_invoke_ping"]);
        let mut names: Vec<&str> = actions.iter().map(|a| a.action_name.as_str()).collect();
        let before = names.len();
        names.dedup();
        assert_eq!(names.len(), before, "no action is listed twice");
    }

    #[test]
    fn frames_json_accepts_an_array_or_one_frame_and_explains_a_typo() {
        let frames_in = parse_frames_json(r#"[{"actor":{"vitals":{"heart_rate":72}}},{}]"#)
            .expect("two frames");
        assert_eq!(frames_in.len(), 2);
        assert_eq!(
            parse_frames_json(r#"{"game":{"menu_open":true}}"#)
                .expect("one frame")
                .len(),
            1
        );
        let error = parse_frames_json(r#"[{"actor":{"vitls":{}}}]"#).expect_err("typo");
        assert!(error.error.contains("Frame 0"), "{error:?}");
        assert!(error.error.contains("vitls"), "{error:?}");
    }
}
