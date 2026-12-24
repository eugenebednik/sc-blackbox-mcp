---
title: Sending an action
summary: Read this before you build anything that sends an action to the game. The switch in the game, the game's own list, the 200 ms limit, holds, every status, and the licence's rule that the player starts each action.
order: 50
---
# Sending an action

An action is a control of the game, such as `v_toggle_landing_system`. A client asks the
game to press it with the call `TriggerGameAction`.

This server sends an action to a real game only when the person started it with
`--live-actions` and then confirms that one action in a window on their own screen. You
cannot confirm it. Against the fake game an action is sent at once and nothing real
happens. This page was written against the fake game. What a real game answered, and which
actions change no reading, is in the guide `real-game`: read it before you design a button.

## The rule that comes first

"The player controls each action. ... Send only documented commands that the player
deliberately initiates, including through a physical button or accessible input. A display
may update automatically in response to telemetry. That update must never trigger a
gameplay action." (SDK, `LICENSE`, line 39)

"Do not automate gameplay, use bots or prohibited macros" (`LICENSE`, line 41)

"The licence allows only actions that the player deliberately starts, for example with a
button. Never trigger an action from telemetry alone." (SDK, `docs/rust-crates.md`, lines
212 to 214)

For an app this means:

- One press of one button sends one action, once.
- Nothing else sends an action: no timer, no loop, no rule such as "when the shields are
  low", no start-up routine.
- One press never sends a row of actions.
- A refused action is not sent again by the app. The player presses again.

For you, the agent: call `telemetry_trigger_action` only when the person asked for that
action. Never call it because of something you read in telemetry.

## Three things must be true before the game accepts an action

1. **The player switched actions on.** "`TriggerGameAction` works only when
   `server.game.telemetry.trigger.actions.enabled` is `1`." (SDK,
   `docs/telemetry-service.md`, lines 130 to 131) In the game: **Game Telemetry Actions**
   set to **Yes**, under Options > Comms, FOIP, VR & Head Tracking. It is off by default
   (line 57).
2. **The action is on the game's list.** "The game accepts only the actions that
   `ListTriggerableActions` returns." (lines 131 to 132) Read the list each time the client
   connects: it changes with game patches. In Rust the `actions` receiver holds it
   (`docs/rust-crates.md`, lines 207 to 209).
3. **The game is not blocking it now**, as it does during a cutscene or while a menu is
   open (lines 140 to 142).

Each entry of the list has three parts: `action_name`, `category` and `holdable` (SDK,
`api.proto`, lines 60 to 65). `telemetry_actions` shows the list of this server's
connection, and adds the catalog fields an action changes:

```
{ "action_name": "v_lights", "category": "lights_controller", "holdable": false,
  "changes_catalog_fields": ["lights"] }
```

To find an action before you have a game, search by a word: `sdk_reference_search` with
`"landing"` or with a category such as `"spaceship_power"`. It knows the 193 actions that CIG
publishes with its Stream Deck plugin StarDeck (release v1.0.1, file `actions.toml`), and the
fake game lists them too. That file says of itself that the game's own list "is the
authority": an action on it can be missing in the player's game.

## The 200 ms limit

"The service returns `TRIGGER_GAME_ACTION_STATUS_RATE_LIMITED` in these cases: A client
triggers the same action again within 200 milliseconds. A hold of the same action is still
active." (`docs/telemetry-service.md`, lines 134 to 138)

So keep a button from sending the same action twice within 200 ms, and do not send again
while a hold of that action runs. CIG's Telemetry Viewer keeps its button disabled for 900
ms after a press; CIG's Stream Deck plugin lets presses of the same action within 200 ms
share one call (guide `cig-tools`).

## A hold

A hold is one call that says how long: "Press now and release after this many real-time
milliseconds (clamped to 10s) ... Only valid for actions listed as holdable; omit or 0 for
a normal tap. The hold is dropped without a release if the action becomes unavailable
(e.g. the player leaves the seat)." (`api.proto`, lines 33 to 35)

- There is no separate "key down" and "key up". To hold "as long as the button is held", a
  client must measure the press and send the call when the button is released.
- At most 10,000 ms.
- Only for an action whose `holdable` is true. For another one the game answers
  `HOLD_NOT_ALLOWED`.

In Rust: `trigger_game_action(&link, "v_invoke_ping", Some(800))`. `None` and `Some(0)` are
a normal press (SDK, `crates/sc-telemetry-client/src/rpc.rs`, lines 47 to 65).

## Every status

The call answers with a status (`api.proto`, lines 39 to 51). The meanings below are this
server's reading; the comments in quotes are the schema's.

| Status | What it means | What the app does |
|---|---|---|
| `OK` (1) | The game fired the action. | Reads the field the action changes, to show the new state. `OK` does not say what changed. |
| `UNKNOWN_ACTION` (2) | The game has no action with this name on its list. | Reads the list again. Shows "This control is not available in your game version." |
| `MAP_INACTIVE` (3) | The action belongs to a set of controls that is not active now, such as a flight action on foot. | Shows "Not available right now." The player presses again. |
| `RATE_LIMITED` (4) | "Triggered too recently, or a hold of this action is still pending" | Nothing. The player presses again. |
| `FAILED` (5) | The game could not fire it. | Shows "The game could not do that." with the response's `message`, if there is one. |
| `HOLD_NOT_ALLOWED` (6) | "hold_ms was set for an action that is not holdable" | Sends this action without a hold from now on. |
| `FILTERED` (7) | "The game is currently blocking this action (e.g. cutscene, menu, pilot incapacitated)" | Shows "The game is not taking controls right now." The player presses again. |
| `UNSPECIFIED` (0) | No status. A newer game may have one this client does not know. | Treats it as not fired. |

A call can also fail before any status: `UNAUTHENTICATED` (the passphrase), `UNAVAILABLE`,
`DEADLINE_EXCEEDED` after 5 seconds. Those are connection errors (guide `connection`).
Do not send the action again after one of the last two: it may have fired all the same, and
only the answer is missing. Show what telemetry says, and let the player press again.

The response also carries a `message` (`api.proto`, line 55). The SDK's
`trigger_game_action` returns the status only; the generated client's `TriggerGameAction`
returns both. `telemetry_trigger_action` with `via: "generated_client"` shows the message.

## Show the result from telemetry, not from the press

After `OK`, do not flip the button's lamp yourself. Read the field the action changes and
show what the game reports. The field catalog names that field for many actions (guide
`fields`, "Fields that an action changes"); it is the `changes_catalog_fields` in the
answer above.

When no reading changed after about 4 seconds, say so, and leave the next press to the
player. A control that has no reading stays a plain button: write "No status from the game",
not "off".

## Actions that are hard to undo

Some actions cannot be taken back. Give those a guard the player cannot trigger by
accident. CIG's Stream Deck plugin marks four as destructive: `v_eject`,
`v_emergency_exit`, `v_self_destruct` and `v_jettison_volatile_cargo` (its file
`assets.toml`, release v1.0.1). For those the player must hold the key for 1.5 seconds
before anything is sent (guide `cig-tools`).

## Test it against the fake game

- See each status: `telemetry_mock_start` with `trigger_status`, or `trigger_status_for` to
  give single actions their own status. Then press your app's button, or call
  `telemetry_trigger_action`.
- See a call that fails: `trigger_error_code: "UNAVAILABLE"`.
- Check what your app really sent: `telemetry_mock_status` with `wait_for:
  "trigger_calls"`. `last_triggers` lists every call with its name and hold:

  ```
  "trigger_calls": 2,
  "last_triggers": [ { "action_name": "v_invoke_ping", "hold_ms": 800 },
                     { "action_name": "v_lights", "hold_ms": null } ]
  ```

  One press must add one entry.
- A list that fails: `list_actions: "fail"`.

The fake game answers with the status you set. It does not check the action's name or
whether it can be held, so a test must check those itself.
