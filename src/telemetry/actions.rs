// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! Actions: the game's list of triggerable actions, and triggering one.
//!
//! Against the fake game an action is sent at once: nothing real happens.
//!
//! Against a real game, CIG's licence asks that "the player controls each action" and
//! that an app sends "only documented commands that the player deliberately initiates".
//! An assistant is not the player. So an action reaches a game only when all of this
//! holds, and it is checked in this order:
//!
//! 1. the person started the server with `--live` (or there is no game connection);
//! 2. the person started the server with `--live-actions` as well;
//! 3. the action is in the list the game itself published, and a hold is asked only for
//!    an action the game lists as holdable;
//! 4. the person pressed the confirm button in a window on their own screen that names
//!    this action ([`crate::confirm`]). One confirmation, one action. Cancel is the
//!    default, no answer is a cancel, and nothing in this server can skip the window.
//! 5. the connection is still the one the window named.
//!
//! Nothing here triggers an action by itself: only an explicit call of
//! `telemetry_trigger_action` does.

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use sc_field_catalog::{Access, FIELDS};
use sc_telemetry_client::{
    list_triggerable_actions, service_client, trigger_game_action, with_rpc_timeout, ClientError,
    ConnectionStatus, Link,
};
use sc_telemetry_proto::v1::{TriggerGameActionRequest, TriggerableAction};
use serde_json::{json, Map, Value};
use tonic::Code;

use super::{
    connection::{status_name, Connection},
    mock::{default_actions, NAMED_ACTIONS},
    published::STARDECK_RELEASE,
    status::{client_error, rpc_error, trigger_status_meaning, trigger_status_name, Target},
    Telemetry,
};
use crate::{
    api::OtherName,
    confirm::{is_plain_action_name, ConfirmRequest, Confirmation, CONFIRM_TIMEOUT},
    tool::{clip, ArgSpec, Args, Reply, ToolDef, ToolError, ToolResult},
};

/// The game clamps a hold to ten seconds.
pub const MAX_HOLD_MS: u64 = 10_000;

/// The error of a trigger whose call failed with this status code. Unless the service
/// refused the call, the action may have fired and only the answer is missing. So the
/// advice for a failed reading, to try once more, would be wrong here.
fn trigger_failed(code: Option<Code>, target: Target, error: ToolError) -> ToolError {
    if matches!(
        code,
        Some(Code::Unauthenticated | Code::ResourceExhausted | Code::Unimplemented)
    ) {
        return error;
    }
    let mut next = "Do not send it again by yourself: the action may have fired all the same, and only the answer is missing. Read the field that it changes, or ask the person what they see. telemetry_status says how the connection is.".to_owned();
    if target == Target::Mock {
        next.push_str(" With the fake game: telemetry_mock_status counts the calls that arrived, and shows whether it is set to fail them.");
    }
    ToolError::new(error.error, next)
}

/// The live channel of a connection, or the error that says why there is none.
pub fn live_link(connection: &Connection) -> Result<Link, ToolError> {
    connection.link().ok_or_else(|| {
        ToolError::new(
            format!(
                "There is no open session: the connection is \"{}\". The SDK publishes the channel only while a session is live.",
                status_name(&connection.status())
            ),
            "Call telemetry_status: it says why and what to do.",
        )
    })
}

/// The catalog fields that an action changes.
fn catalog_fields_for(action_name: &str) -> Vec<&'static str> {
    FIELDS
        .iter()
        .filter(|def| match def.access {
            Access::ReadOnly => false,
            Access::Toggle { action, .. } => action == action_name,
            Access::Cycle { forward, back } => forward == action_name || back == action_name,
        })
        .map(|def| def.id)
        .collect()
}

/// Every action the fake game lists, for `sdk_reference_search` and `sdk_describe`.
pub(super) fn names() -> Vec<OtherName> {
    default_actions()
        .into_iter()
        .map(|action| {
            let fields = catalog_fields_for(&action.action_name);
            let on_cigs_list = !NAMED_ACTIONS.contains(&action.action_name.as_str());
            let mut is = if on_cigs_list {
                format!("game action, category {}", action.category)
            } else {
                "game action, named by the SDK".to_owned()
            };
            if action.holdable {
                is.push_str(", can be held");
            }
            if !fields.is_empty() {
                is.push_str(&format!(", changes the catalog field {}", fields.join(", ")));
            }
            let mut details = Map::new();
            if on_cigs_list {
                details.insert("category".into(), json!(action.category));
                details.insert("holdable".into(), json!(action.holdable));
            }
            if !fields.is_empty() {
                details.insert("changes_catalog_fields".into(), json!(fields));
            }
            details.insert(
                "source".into(),
                json!(if on_cigs_list {
                    format!("CIG's published list of actions, the file actions.toml of its Stream Deck plugin StarDeck {STARDECK_RELEASE}. It is a snapshot.")
                } else {
                    "A comment in the SDK's schema files. CIG's published list of actions does not have it, so a game may not take it.".to_owned()
                }),
            );
            details.insert(
                "note".into(),
                json!("Only the game's own list says what it accepts: read it at run time with ListTriggerableActions. telemetry_actions shows it, for the fake game too. The guide \"actions\" has the rules."),
            );
            OtherName {
                kind: "action",
                name: action.action_name,
                is,
                details,
            }
        })
        .collect()
}

async fn actions_tool(state: Arc<Telemetry>, args: Args) -> ToolResult {
    let connection = state.require_connection()?;
    let refresh = args.flag("refresh", false)?;
    let query = args.str("query")?.unwrap_or_default().to_lowercase();
    let limit = args.u64_in("limit", 100, 1, 2000)? as usize;

    let (actions, from): (Vec<TriggerableAction>, &str) = if refresh {
        let link = live_link(&connection)?;
        // The SDK's own call: ListTriggerableActions with the SDK's timeout.
        let actions = list_triggerable_actions(&link).await.map_err(|error| {
            client_error(
                "Asking for the list of actions",
                &error,
                connection.target,
                &state.env.redactor,
            )
        })?;
        (
            actions,
            "asked the service just now (the SDK's list_triggerable_actions)",
        )
    } else {
        let published = connection.receivers.actions.borrow().clone();
        match published {
            Some(actions) => (
                actions.to_vec(),
                "the list the SDK's task fetched when the session opened",
            ),
            None => {
                return Err(ToolError::new(
                    format!(
                        "There is no list of actions: the connection is \"{}\". The SDK clears the list whenever a session ends.",
                        status_name(&connection.status())
                    ),
                    "Call telemetry_status: it says why and what to do.",
                ))
            }
        }
    };

    let matching: Vec<&TriggerableAction> = actions
        .iter()
        .filter(|action| {
            query.is_empty()
                || action.action_name.to_lowercase().contains(&query)
                || action.category.to_lowercase().contains(&query)
        })
        .collect();
    let mut categories: BTreeMap<&str, usize> = BTreeMap::new();
    for action in &matching {
        *categories.entry(action.category.as_str()).or_default() += 1;
    }
    let shown: Vec<Value> = matching
        .iter()
        .take(limit)
        .map(|action| {
            let mut out = Map::new();
            out.insert("action_name".into(), json!(action.action_name));
            out.insert("category".into(), json!(action.category));
            out.insert("holdable".into(), json!(action.holdable));
            let fields = catalog_fields_for(&action.action_name);
            if !fields.is_empty() {
                out.insert("changes_catalog_fields".into(), json!(fields));
            }
            Value::Object(out)
        })
        .collect();
    let mut out = Map::new();
    out.insert("from".into(), json!(connection.target.as_str()));
    out.insert("source".into(), json!(from));
    out.insert("total".into(), json!(actions.len()));
    out.insert("matching".into(), json!(matching.len()));
    out.insert("shown".into(), json!(shown.len()));
    out.insert("categories".into(), json!(categories));
    out.insert("actions".into(), Value::Array(shown));
    let mut note = "The list is the game's allowlist: only these can be triggered, and it changes between game patches, so read it at run time and never hard-code it.".to_owned();
    if matching.len() > limit {
        note.push_str(&format!(
            " {} match and {limit} are shown: narrow with query or raise limit.",
            matching.len()
        ));
    }
    out.insert("note".into(), json!(note));
    Ok(Reply::Json(Value::Object(out)))
}

/// How an action is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Via {
    /// The SDK client's `trigger_game_action`: returns the status only.
    SdkClient,
    /// The generated client's `TriggerGameAction`: returns the status and the message.
    GeneratedClient,
}

fn refused(what: impl Into<String>, next: impl Into<String>) -> ToolError {
    ToolError::new(format!("{} Nothing was sent.", what.into()), next)
}

async fn trigger_tool(state: Arc<Telemetry>, args: Args) -> ToolResult {
    let connection = state.require_connection()?;
    let action_name = args.required_str("action_name")?.trim().to_owned();
    let hold_ms = match args.u64("hold_ms")? {
        None | Some(0) => None,
        Some(ms) if ms > MAX_HOLD_MS => {
            return Err(refused(
                format!("hold_ms was {ms}; the game clamps a hold to {MAX_HOLD_MS} milliseconds."),
                format!(
                    "Call again with hold_ms from 1 to {MAX_HOLD_MS}, or without it for a press."
                ),
            ))
        }
        Some(ms) => Some(ms as u32),
    };
    let via = match args.str("via")?.as_deref() {
        Some("generated_client") => Via::GeneratedClient,
        _ => Via::SdkClient,
    };
    if !is_plain_action_name(&action_name) {
        return Err(refused(
            "An action name is 1 to 128 visible ASCII characters without spaces.",
            "Take the name from telemetry_actions.",
        ));
    }
    let link = live_link(&connection)?;
    let target = connection.target;

    if target == Target::Game {
        // Rule 2: the person must have allowed actions against a game at all.
        if !state.env.live_actions {
            return Err(refused(
                "This server was started without --live-actions, so it never sends an action to a real game.",
                "Test the action against the fake game: telemetry_disconnect, telemetry_mock_start, telemetry_connect with target \"mock\". To allow actions against the game, the person must start this server with --live and --live-actions; you cannot switch it on.",
            ));
        }
        // Rule 3: only what the game itself lists.
        let listed = connection.receivers.actions.borrow().clone();
        let Some(listed) = listed else {
            return Err(refused(
                "The game's list of actions is not known.",
                "Call telemetry_status, then telemetry_actions.",
            ));
        };
        let Some(action) = listed
            .iter()
            .find(|action| action.action_name == action_name)
        else {
            return Err(refused(
                format!("The game does not list an action named `{action_name}`."),
                "Take the exact name from telemetry_actions (try its query argument).",
            ));
        };
        if hold_ms.is_some() && !action.holdable {
            return Err(refused(
                format!(
                    "The game lists `{action_name}` as not holdable, so hold_ms cannot be used."
                ),
                "Call again without hold_ms.",
            ));
        }

        // Rule 4: the person confirms this one action in a window. One at a time.
        let Ok(_gate) = state.confirm_gate.try_lock() else {
            return Err(refused(
                "Another action is waiting for the person's confirmation.",
                "Wait until that call has answered. Send one action at a time.",
            ));
        };
        let request = ConfirmRequest {
            action_name: action_name.clone(),
            hold_ms,
            address: connection.address.clone(),
        };
        tracing::info!(action = %action_name, "asking the person to confirm an action");
        let answer = tokio::time::timeout(
            CONFIRM_TIMEOUT + Duration::from_secs(10),
            state.env.confirm.ask(request),
        )
        .await
        .unwrap_or(Confirmation::TimedOut);
        match answer {
            Confirmation::Confirmed => {}
            Confirmation::Cancelled => {
                return Err(refused(
                    "The person pressed Cancel in the confirmation window.",
                    "Do not send it again by yourself. Tell the person that nothing was sent, and ask whether they want it.",
                ))
            }
            Confirmation::TimedOut => {
                return Err(refused(
                    format!(
                        "Nobody answered the confirmation window within {} seconds, which counts as Cancel.",
                        CONFIRM_TIMEOUT.as_secs()
                    ),
                    "Do not send it again by yourself. Tell the person that a window asked for their confirmation, and ask whether they want the action.",
                ))
            }
            Confirmation::Unavailable(reason) => {
                // Long enough for the whole of what the person must do: on Linux without a
                // desktop session the reason names the variables and where they go.
                return Err(refused(
                    format!("The confirmation window could not be shown: {}", clip(&reason, 800)),
                    "Without the window no action is sent to a game. Tell the person what the window needs; `sc-blackbox-mcp doctor` checks it.",
                ))
            }
        }

        // Rule 5: still the connection the window named.
        let still_open = state
            .connection()
            .is_some_and(|open| open.id == connection.id)
            && matches!(connection.status(), ConnectionStatus::Connected);
        if !still_open {
            return Err(refused(
                "The connection changed while the confirmation window was open.",
                "Call telemetry_status. To send the action, call telemetry_trigger_action again; the person will be asked again.",
            ));
        }
    }

    let (status, message) = match via {
        Via::SdkClient => {
            // The SDK client's function: it returns the status and drops the message.
            let status = trigger_game_action(&link, &action_name, hold_ms)
                .await
                .map_err(|error| {
                    let code = match &error {
                        ClientError::Unauthenticated => Some(Code::Unauthenticated),
                        ClientError::Rpc(status) => Some(status.code()),
                        _ => None,
                    };
                    let described =
                        client_error("Triggering the action", &error, target, &state.env.redactor);
                    trigger_failed(code, target, described)
                })?;
            (status, None)
        }
        Via::GeneratedClient => {
            // The generated client, with the SDK's size limit and timeout: the whole response.
            let mut client = service_client(&link);
            let response = with_rpc_timeout(client.trigger_game_action(TriggerGameActionRequest {
                action_name: action_name.clone(),
                hold_ms,
            }))
            .await
            .map_err(|status| {
                let described = rpc_error(
                    "Triggering the action",
                    &status,
                    target,
                    &state.env.redactor,
                );
                trigger_failed(Some(status.code()), target, described)
            })?
            .into_inner();
            (response.status(), Some(response.message))
        }
    };

    let (meaning, next) = trigger_status_meaning(status);
    let mut out = Map::new();
    out.insert("sent_to".into(), json!(target.as_str()));
    out.insert("action_name".into(), json!(action_name));
    out.insert("hold_ms".into(), json!(hold_ms));
    out.insert("status".into(), json!(trigger_status_name(status)));
    out.insert("status_number".into(), json!(status as i32));
    out.insert("meaning".into(), json!(meaning));
    out.insert("what_a_client_should_do".into(), json!(next));
    match (via, message) {
        (Via::GeneratedClient, Some(message)) => {
            // What the service said: scrubbed first, cut afterwards.
            out.insert(
                "message".into(),
                json!(state.env.redactor.scrub_then_clip(&message, 300)),
            );
            out.insert(
                "via".into(),
                json!("the generated client's TriggerGameAction: status and message"),
            );
        }
        _ => {
            out.insert(
                "via".into(),
                json!("the SDK client's trigger_game_action: it returns the status only. Use via \"generated_client\" to see the response's message too."),
            );
        }
    }
    match target {
        Target::Mock => {
            out.insert(
                "note".into(),
                json!("The fake game fired nothing: it answers with the status it was told to give and counts the call (telemetry_mock_status). It does not check the name or the hold."),
            );
        }
        Target::Game => {
            out.insert(
                "confirmed".into(),
                json!("The person confirmed this one action in a window. The next action needs a new confirmation."),
            );
        }
    }
    Ok(Reply::Json(Value::Object(out)))
}

/// The action tools.
pub fn tools(state: Arc<Telemetry>) -> Vec<ToolDef> {
    vec![
        {
            let state = state.clone();
            ToolDef::new(
                "telemetry_actions",
                "The actions the service lists",
                "Use this to see which game actions can be triggered: the service's own list, \
                 with each action's category, whether it can be held, and the catalog fields it \
                 changes. By default it returns the list the SDK fetched when the session opened; \
                 refresh asks the service again. Needs telemetry_connect first.",
                move |args| actions_tool(state.clone(), args),
            )
            .arg(ArgSpec::boolean(
                "refresh",
                "true: ask the service again now. Default false: the list from when the session opened.",
            ))
            .arg(ArgSpec::string(
                "query",
                "Only actions whose name or category holds this text, for example \"landing\".",
            ))
            .arg(ArgSpec::integer(
                "limit",
                "The most actions to return, from 1 to 2000. Default 100.",
            ))
            .read_only()
        },
        {
            let state = state.clone();
            ToolDef::new(
                "telemetry_trigger_action",
                "Trigger one action",
                "Use this to test how a client handles triggering an action and each status the \
                 service can answer. Against the fake game it is sent at once and nothing real \
                 happens. Against a real game it is sent only when the person started this server \
                 with --live-actions and then confirms this single action in a window on their \
                 screen within 20 seconds; you cannot confirm it, and every action needs its own \
                 confirmation. Never call it because of telemetry alone: only when the person \
                 asked for this action. Returns the status and what it means.",
                move |args| trigger_tool(state.clone(), args),
            )
            .arg(
                ArgSpec::string(
                    "action_name",
                    "The action's name, exactly as telemetry_actions lists it.",
                )
                .required(),
            )
            .arg(ArgSpec::integer(
                "hold_ms",
                "Press now and release after this many milliseconds, from 1 to 10000. Only for actions listed as holdable. Leave out, or 0, for a normal press.",
            ))
            .arg(
                ArgSpec::string(
                    "via",
                    "Which client sends it. \"sdk_client\" (default): the SDK client's trigger_game_action, which returns the status. \"generated_client\": the generated gRPC client's TriggerGameAction, which also returns the response's message.",
                )
                .choices(&["sdk_client", "generated_client"]),
            )
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_action_of_the_catalog_names_the_fields_it_changes() {
        let bound = FIELDS
            .iter()
            .find_map(|def| match def.access {
                Access::Toggle { action, .. } => Some((def.id, action)),
                _ => None,
            })
            .expect("the catalog has a toggle field");
        assert!(catalog_fields_for(bound.1).contains(&bound.0));
        assert!(catalog_fields_for("no_such_action").is_empty());
    }
}
