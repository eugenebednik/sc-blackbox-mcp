# The tools

SC Blackbox gives your agent 28 tools. A tool is one thing the agent can ask the server
to do, such as "start the fake game" or "describe this message". You do not call them
yourself: you say what you want, and the agent picks the tools. This page is for when you
want to know what it can do, or to check what it did.

For how to use them in practice, read [usage.md](usage.md).

## How to read this page

Each tool has its arguments and one call with its answer. The calls were made against the
fake game on macOS on 2026-12-18, with version 0.1.0. Some answers are newer,
such as the 194 actions and the refusal of `sample_count`: they are from version 0.4.0, on
2026-12-23. The refusals of a capture's path and
name in [Capture files](#capture-files) were made on 2026-12-19, with the change that
brought them. Nothing here was run against a real game.

- The server sends each answer as one line of JSON. Here it is laid out so that you can read
  it.
- Where part of an answer is left out, a line with `...` stands in for it.
- Ports, ids and times are different on every run.
- File paths are shortened: the examples say `/home/me/app/captures` and
  `/home/me/StarCitizen/LIVE` where the run used a longer folder name. That game folder was
  a stand-in: a folder with nothing in it but an empty `Bin64` folder.
- "text" in the type column is a JSON string, "whole number" an integer.
- gRPC is the protocol the game's telemetry service speaks. A gRPC status code, such as
  `UNAVAILABLE`, is its word for how a call ended.

When a call cannot be done, the answer has two parts: `error` says what happened, `next`
says what to do. For example, reading a frame before anything is connected:

```json
{
  "error": "There is no connection.",
  "next": "Call telemetry_mock_start, then telemetry_connect with target \"mock\"."
}
```

The fake game is the SDK's own stand-in for the game: it sends made-up data, and nothing in
it is real. One fake game runs at a time, and one connection is open at a time.

## The tools at a glance

| Group | Tools |
|---|---|
| [For every API](#for-every-api) | [`sdk_overview`](#sdk_overview), [`sdk_reference_search`](#sdk_reference_search), [`sdk_describe`](#sdk_describe), [`sdk_docs`](#sdk_docs), [`sdk_guide`](#sdk_guide) |
| [The fake game](#the-fake-game) | [`telemetry_mock_start`](#telemetry_mock_start), [`telemetry_mock_reconfigure`](#telemetry_mock_reconfigure), [`telemetry_mock_status`](#telemetry_mock_status), [`telemetry_mock_stop`](#telemetry_mock_stop) |
| [The connection](#the-connection) | [`telemetry_probe`](#telemetry_probe), [`telemetry_connect`](#telemetry_connect), [`telemetry_status`](#telemetry_status), [`telemetry_reconnect_now`](#telemetry_reconnect_now), [`telemetry_disconnect`](#telemetry_disconnect) |
| [Reading](#reading) | [`telemetry_frame`](#telemetry_frame), [`telemetry_field_catalog`](#telemetry_field_catalog), [`telemetry_fields`](#telemetry_fields), [`telemetry_sample`](#telemetry_sample), [`telemetry_events`](#telemetry_events), [`telemetry_contract`](#telemetry_contract) |
| [Actions](#actions) | [`telemetry_actions`](#telemetry_actions), [`telemetry_trigger_action`](#telemetry_trigger_action) |
| [Capture files](#capture-files) | [`telemetry_capture_record`](#telemetry_capture_record), [`telemetry_capture_inspect`](#telemetry_capture_inspect), [`telemetry_capture_frame`](#telemetry_capture_frame), [`telemetry_capture_write_sample`](#telemetry_capture_write_sample) |
| [For a client in another language](#for-a-client-in-another-language) | [`telemetry_client_constants`](#telemetry_client_constants), [`telemetry_passphrase_check`](#telemetry_passphrase_check) |

## For every API

These five work for every API of CIG's SDK that the server knows. Today that is one, game
telemetry. They need no fake game and no connection.

### `sdk_overview`

The agent calls this first. It says which APIs the server knows, which SDK release they come
from, whether a real game and actions are switched on, where to start, and the rules.

It takes no arguments.

```json
{
  "server": "sc-blackbox-mcp 0.1.0",
  "what_it_is": "A developer's tool for building apps and tools for Star Citizen on CIG's development APIs. Unofficial and independent: neither endorsed nor supported by Roberts Space Industries or Cloud Imperium Games. Not for playing the game.",
  "apis": [
    {
      "id": "telemetry",
      "title": "Game telemetry",
      "sdk_release": "sc-5.0.4",
      ...
      "reference": {
        "messages": 47,
        "fields": 202,
        "enums": 14,
        "enum_values": 74,
        "services": 1,
        "calls": 3
      },
      "documents": [
        "telemetry-service", "rust-crates", "schemas", "sdk-version", ...
      ],
      "guides": [
        "passphrase", "connection", "frames", "fields", ...
      ],
      "tools": [
        "telemetry_mock_start", "telemetry_mock_reconfigure", "telemetry_mock_status",
        "telemetry_mock_stop", ...
      ]
    }
  ],
  "generic_tools": [
    "sdk_overview", "sdk_reference_search", "sdk_describe", "sdk_docs", "sdk_guide"
  ],
  "general_guides": [
    "getting-started", "building-apps", "licence-checklist", "versions", "updating-the-sdk",
    "adding-an-api"
  ],
  "switched_on": {
    "real_game": "off: this server was started without --live. Only the fake game can be reached. To use a real game, the person must start the server with --live",
    "actions_against_a_real_game": "off: actions can be sent to the fake game only"
  },
  ...
  "rules": [
    "The fake game (mock) is the default. A real game can be reached only when the person started this server with --live.",
    "Never ask for, read or pass the real game's passphrase. The person sets it up with `sc-blackbox-mcp setup` in a terminal: it is taken from the game's own profile on their computer, or typed there. Only a made-up passphrase for the mock may be a tool argument.",
    ...
  ]
}
```

### `sdk_reference_search`

Finds a message, a field, an enum value, a call or an action of the game when the agent knows
a word and not the exact name. It searches the names and the comments of CIG's schema files,
and the names and categories of the actions that CIG publishes.

| Argument | Type | What it does |
|---|---|---|
| `query` | text, required | One or more words, such as "altitude" or "landing gear". Every word must match. A full name ("sc.game.telemetry.v1.FrameHeader") works too. |
| `api` | text | Search one API only, by its id from `sdk_overview`, such as "telemetry". Left out, every API is searched. |
| `limit` | whole number | The most results, from 1 to 100. Left out, 20. |

```json
{"query": "landing gear"}
```

```json
{
  "query": "landing gear",
  "total": 3,
  "shown": 3,
  "results": [
    {
      "api": "telemetry",
      "kind": "field",
      "name": "VehicleFlightState.gear",
      "is": "optional VehicleComponentDeploymentState",
      "comment": "Landing gear deployment state"
    },
    {
      "api": "telemetry",
      "kind": "field",
      "name": "VehicleFlightSettings.ifcs_proximity_assist_landing",
      "is": "Availability",
      "comment": "Proximity assist (landing).\nactive: slows down the ship when potential collision dangers have been detected, but only when landing gear is extended.\ninactive: no landing-specific collision avoidance."
    },
    {
      "api": "telemetry",
      "kind": "action",
      "name": "v_toggle_landing_system",
      "is": "game action, category spaceship_movement, changes the catalog field gear"
    }
  ],
  "next": "Call sdk_describe with a name for its full definition."
}
```

### `sdk_describe`

Gives the exact definition of one thing in the API. For a message: every field with its
number, its type, whether it can be absent, and CIG's comment. For an enum: every value. For
a service: every call. For an action of the game: its category and whether it can be held. The
agent reads this before it writes code against the API.

| Argument | Type | What it does |
|---|---|---|
| `name` | text, required | A message, enum, service, call, field, enum value or action of the game. Short ("FrameHeader", "Gauge.max") or full ("sc.game.telemetry.v1.FrameHeader"). An enum value may have its enum in front ("TriggerGameActionStatus.TRIGGER_GAME_ACTION_STATUS_OK") or not. |
| `api` | text | Look in one API only, by its id. Left out, every API. |

```json
{"name": "FrameHeader"}
```

```json
{
  "api": "telemetry",
  "kind": "message",
  "name": "FrameHeader",
  "full_name": "sc.game.telemetry.v1.FrameHeader",
  "file": "sc/game/telemetry/v1/types.proto",
  "comment": "Identifies one built frame, always present",
  "fields": [
    {
      "number": 1,
      "name": "sequence",
      "type": "uint64",
      "presence": false,
      "comment": "Increases by 1 for each built frame and never resets while the game runs. A repeated value means the same frame was sent again."
    },
    {
      "number": 2,
      "name": "game_time_unix_ms",
      "type": "int64",
      "presence": false,
      "comment": "Server-synced game clock when the frame was built, in UTC milliseconds since the Unix epoch"
    }
  ],
  "used_in": ["TelemetryStreamResponse.header"],
  "reading_fields": "presence true: the field can be absent, which is different from zero. presence false: proto3 sends nothing for zero, so zero and absent cannot be told apart."
}
```

When several things share a short name, the answer lists them and nothing is guessed:

```json
{
  "error": "\"state\" matches 5 items: VehicleFlight.state, VehicleFrame.state, VehicleQuantumTravel.state, ActorFrame.state, GameFrame.state.",
  "next": "Call sdk_describe again with one of these longer names."
}
```

### `sdk_docs`

Returns CIG's own documents, unchanged: how to switch the telemetry service on, the
passphrase, the status codes, the Rust crates, the licence. With no topic it lists every
document with its headings.

| Argument | Type | What it does |
|---|---|---|
| `topic` | text | A document ("telemetry-service"), a heading ("Passphrase"), or both joined by # ("telemetry-service#passphrase"). Left out, the list of documents. |
| `api` | text | Look in one API only, by its id. Left out, every API. |
| `part` | whole number | A long text comes in parts. This picks the part, counted from 1. Left out, 1. |

```json
{"topic": "telemetry-service#passphrase"}
```

The answer is the text of that section. Its first line says where it comes from:

```text
[CIG's SDK sc-5.0.4 | file docs/telemetry-service.md | section "Passphrase" | unchanged text]

### Passphrase

Every call must send the passphrase in this gRPC metadata entry:

...
```

### `sdk_guide`

Returns this project's own guides for agents: how to build an app, the passphrase, the
connection, frames, fields, actions, testing, other languages, other devices, the licence as
a checklist. With no topic it lists them. The guides are the files in
[`guides/`](../guides).

| Argument | Type | What it does |
|---|---|---|
| `topic` | text | The id of a guide, such as "building-apps". Left out, the list of guides. |
| `part` | whole number | A long guide comes in parts. This picks the part, counted from 1. Left out, 1. |

Called with no arguments:

```json
{
  "guides": [
    {
      "id": "getting-started",
      "for": "general",
      "title": "Getting started",
      "when_to_read": "Read this first. What this server is for, the words it uses, a first session against the fake game, and which guide to read next."
    },
    {
      "id": "building-apps",
      "for": "general",
      "title": "Building an app",
      "when_to_read": "Read this when the person says \"build me an app that ...\". The kinds of app and a sound design for each, what to ask, what to decide yourself, how the app gets the passphrase, what an app may not do, and the phone dashboard worked through in full."
    },
    {
      "id": "licence-checklist",
      "for": "general",
      "title": "The licence as a checklist",
      "when_to_read": "Read this before you design an app and again before you hand it over. Sections 3, 4 and 5 of CIG's licence as questions to answer, each with the licence's exact sentence."
    },
    ...
  ],
  "next": "Call sdk_guide with `topic` set to an id."
}
```

## The fake game

### `telemetry_mock_start`

Starts the fake game on a free port of this computer and says at which address it listens.
Your own app can connect to that address as it would to the game. Without arguments it
sends a made-up flight, lists 194 actions and demands no passphrase. Every way the game can
fail can be switched on here.

| Argument | Type | What it does |
|---|---|---|
| `frames` | text | What each stream sends. `flight` (when left out): a ship takes off, leaves the atmosphere, spools its quantum drive and travels. `on_foot`: no vehicle; vitals fall, then the events downed, dead and respawn. `all_readings`: a test card, in which every reading of the SDK has data and every state takes each of its values. `sdk_sample`: the SDK's own sample frames, which carry only a heart rate. `capture`: a capture file. `json`: frames of your own. `none`: no frames, so every stream ends at once. |
| `loops` | whole number | For `flight`, `on_foot` and `all_readings`: how many times in a row it plays, from 1 to 200. Left out, 20, which is one minute of the flight. |
| `sample_count` | whole number | For `sdk_sample`: how many frames, from 1 to 5000. Left out, 10. |
| `capture_path` | text | For `capture`: the full path of the capture file to replay, in a folder on this computer. |
| `frames_json` | text | For `json`: a JSON array of frames, written as text, each in the shape `telemetry_frame` returns. At most 2000 frames. |
| `interval_ms` | whole number | Milliseconds between two frames, from 1 to 60000. Left out, 50, which is the game's own pace. |
| `after_frames` | text | What a stream does after its last frame. `freeze` (when left out): sends the last frame again and again. `end_stream`: ends normally. `abort`: ends with an error. `hang`: stays open and sends nothing. |
| `abort_code` | text | For `abort`: the gRPC status code the stream ends with, such as `UNAVAILABLE` (when left out) or `RESOURCE_EXHAUSTED`. Not `OK`, which is no error: that end is `end_stream`. |
| `abort_message` | text | For `abort`: the message that goes with the code. |
| `corrupt_frames` | list of whole numbers | Which messages of each stream to damage so that a client cannot decode them, counted from 0. |
| `passphrase` | text | A made-up passphrase the fake game demands, without the blanks before and after it. Left out, it demands none. Never the real game's passphrase. |
| `actions` | list of objects | The actions the fake game lists. Each has an `action_name`, and may have a `category` and `holdable` (true or false). Left out: 194 actions, every one that CIG publishes, with its category and whether it can be held. The list is the file `actions.toml` of CIG's Stream Deck plugin StarDeck, and one name more that only the SDK has, with the category `mock`. A real game may list others. |
| `list_actions` | text | How the call that lists the actions answers. `ok` (when left out). `fail`: an error every time. `ok_then_fail`: the list at first, then an error, as when the game exits. `hang`: never answers. |
| `list_actions_ok_calls` | whole number | For `ok_then_fail`: how many calls get the list. Left out, 1. |
| `list_actions_code` | text | For `fail` and `ok_then_fail`: the gRPC status code of the error, any but `OK`. Left out, `UNAVAILABLE`. |
| `list_actions_message` | text | For `fail` and `ok_then_fail`: the message that goes with the code. |
| `trigger_status` | text | The status every triggered action gets: `OK` (when left out), `UNKNOWN_ACTION`, `MAP_INACTIVE`, `RATE_LIMITED`, `FAILED`, `HOLD_NOT_ALLOWED`, `FILTERED` or `UNSPECIFIED`. |
| `trigger_status_for` | list of objects | The status of single actions: each entry has an `action_name` and a `status`. It wins over `trigger_status` for those actions. |
| `trigger_error_code` | text | Makes every triggered action fail with this gRPC status code instead of answering with a status. `OK` takes the error away again. |
| `trigger_error_message` | text | The message that goes with `trigger_error_code`. |

Some arguments work only with a certain value of another one: the table says "For" and
names that value. Without it they would do nothing, so the call is refused and nothing
starts. The value that counts when the argument is left out is taken as not given, and so
is an empty text for an argument of the type text.

```json
{"sample_count": 100}
```

```json
{
  "error": "sample_count needs frames \"sdk_sample\".",
  "next": "Call again with frames set to \"sdk_sample\", or leave sample_count out."
}
```

Called with no arguments:

```json
{
  "running": true,
  "address": "127.0.0.1:50046",
  "uptime_seconds": 0,
  "frames_from": "the made-up scenario \"flight\", played 20 times in a row",
  "settings": {
    "frames": 1200,
    "interval_ms": 50,
    "after_frames": "freeze: the last frame is sent again at every interval",
    "corrupt_frames": [],
    "passphrase": "none: every call is accepted",
    "list_actions": "ok",
    "actions_listed": 194,
    "holdable_actions": [
      "foip_pushtotalk",
      "foip_pushtotalk_proximity",
      "foip_viewownplayer",
      "v_ifcs_speed_limiter_down",
      "v_ifcs_speed_limiter_up",
      "v_invoke_ping",
      "v_scanning_trigger_scan"
    ],
    "trigger_status": "OK"
  },
  "uri": "http://127.0.0.1:50046",
  ...
  "sdk_builder": {
    "rust": "MockServer::builder().frames(<1200 frames>).interval(Duration::from_millis(50)).list_actions(ListActions::Ok(<194 actions>)).start().await",
    "note": "The same fake game in a test of your own, with the SDK's sc-telemetry-mock crate. telemetry_mock_reconfigure is MockServer::reconfigure there."
  },
  "next": "Call telemetry_connect with target \"mock\" to read it with this server's tools. Your own client can connect to the address directly. It is a fake: every name and number in its frames is made up. To see every reading of the SDK with data, use frames \"all_readings\"."
}
```

A flight leaves readings out, as a real one does: nobody sits in a turret, and the game's
debug statistics are off. To see every part of a screen filled, start it with
`{"frames": "all_readings"}`. That is a test card and no real situation: the ship lands and
flies, and is on foot and in a seat, all within ten seconds.

The line under `sdk_builder` is for Rust projects: it is the call that makes the same fake
game in a test of your own.

### `telemetry_mock_reconfigure`

Changes the fake game while it runs and while a client is connected: a new passphrase, as
when the player makes a new one in the game, failing calls, other action statuses, damaged
frames. Only what you name changes.

<!-- arguments: the same as telemetry_mock_start -->

It takes the same arguments as [`telemetry_mock_start`](#telemetry_mock_start). What
differs:

- `frames`, `interval_ms`, `after_frames` and `corrupt_frames` apply to the next stream. A
  stream that is open keeps what it started with, so a client that is connected gets no
  damaged frame until it opens a new stream.
- `actions` changes only the list: the way the call answers stays. The list also stays while
  the call fails or hangs, and is back with `list_actions` set to `ok`.
- `list_actions` and `after_frames` take their code and message from the same call. Left out
  there, they are the ones of a new fake game again.
- A new `passphrase` ends the open streams that sent another one, as the game does. An empty
  text takes the passphrase away.
- A status set earlier with `trigger_status_for` stays until that action is named again.

```json
{"passphrase": "new-passphrase"}
```

```json
{
  "running": true,
  "address": "127.0.0.1:50052",
  ...
  "settings": {
    ...
    "passphrase": "demanded (telemetry_connect with target \"mock\" sends it by itself)",
    "list_actions": "ok",
    ...
    "trigger_status": "OK"
  },
  ...
  "next": "The change applies from the next call or frame. Call telemetry_status to see how the connection reacts."
}
```

### `telemetry_mock_status`

Says what the fake game received: how many streams were opened, how many frames it sent,
how many calls it refused for the passphrase, and every action that was triggered. This is
how to check what your app really did. It can also wait until a counter reaches a number.

| Argument | Type | What it does |
|---|---|---|
| `wait_for` | text | Wait until this counter reaches `count`: `stream_opens`, `frames_sent`, `list_actions_calls` or `trigger_calls`. Left out, it answers at once. |
| `count` | whole number | With `wait_for`: the number to reach, counted since the fake game started. Left out, 1. |
| `timeout_ms` | whole number | With `wait_for`: how long to wait, from 1 to 10000 milliseconds. Left out, 2000. |

The wait ends early when the fake game is stopped meanwhile. The answer then has `running`
false, and `waited` says why.

```json
{"wait_for": "trigger_calls", "count": 2}
```

```json
{
  "running": true,
  "address": "127.0.0.1:50046",
  ...
  "counters": {
    "stream_opens": 1,
    "frames_sent": 56,
    "frames_corrupted": 0,
    "rejected_calls": 0,
    "list_actions_calls": 2,
    "last_list_actions_call_ms_ago": 2772,
    "trigger_calls": 2,
    "last_triggers": [
      {"action_name": "v_toggle_landing_system", "hold_ms": null},
      {"action_name": "v_invoke_ping", "hold_ms": 300}
    ]
  },
  "waited": "reached: at least 2 trigger_calls"
}
```

### `telemetry_mock_stop`

Stops the fake game and returns its last counters. A client that is still connected then
sees what it would see when the game closes.

It takes no arguments.

```json
{
  "running": false,
  "stopped": "cleanly: the SDK's shutdown closed the port",
  "address": "127.0.0.1:50046",
  "final_counters": {
    "stream_opens": 3,
    "frames_sent": 136,
    "frames_corrupted": 0,
    "rejected_calls": 0,
    "list_actions_calls": 2,
    "last_list_actions_call_ms_ago": 4813,
    "trigger_calls": 2,
    "last_triggers": [
      {"action_name": "v_toggle_landing_system", "hold_ms": null},
      {"action_name": "v_invoke_ping", "hold_ms": 300}
    ]
  }
}
```

## The connection

### `telemetry_probe`

Finds out why a connection fails, without sending a passphrase: does anything listen at the
address, is it a telemetry service, does it demand a passphrase. An address other than the
fake game's is probed only in [live mode](live-mode.md), and only on this computer.

| Argument | Type | What it does |
|---|---|---|
| `address` | text | `host:port` on this computer. Left out: the fake game if one runs, else the game at `127.0.0.1:2942`. |

Called with no arguments while the fake game runs:

```json
{
  "address": "127.0.0.1:50046",
  "listening": true,
  "passphrase_sent": false,
  "telemetry_service": true,
  "needs_passphrase": false,
  "result": "A telemetry service answers and demands no passphrase. It lists 194 actions.",
  "next": "Call telemetry_connect with target \"mock\"."
}
```

If another program listens at the address, such as a web server, `telemetry_service` is
`false`, and the answer says to check the address.

A probe of your game is a call that your game answers. Two of them are at least one second
apart: the second one waits, and says so in `waited_ms`. In the run shown, a fake game at
`127.0.0.1:59288` stood in for the game, and this was the second probe:

```json
{
  "address": "127.0.0.1:59288",
  "listening": true,
  "passphrase_sent": false,
  "telemetry_service": true,
  "grpc_status": "UNAUTHENTICATED",
  "message": "Missing or wrong telemetry passphrase. Send 'authorization: Bearer <passphrase>'",
  "needs_passphrase": true,
  "result": "A telemetry service answers and demands a passphrase. That is the normal answer of a game.",
  "next": "Call telemetry_connect with target \"game\". The passphrase comes from where the person set it up: the environment variable, the game's own profile or the key store.",
  "waited_ms": 999,
  "note": "A probe is one call without a passphrase. This server leaves at least 1 second between two probes of a game, because the game can refuse every call for up to one second after wrong passphrases: do not probe in a loop."
}
```

### `telemetry_connect`

Connects the server itself to the fake game, or to your game in
[live mode](live-mode.md). It starts the SDK client's own task, which fetches the list of
actions, reads the stream and connects again by itself after a failure. Every reading tool
needs this first.

| Argument | Type | What it does |
|---|---|---|
| `target` | text | `mock` (when left out): the fake game. `game`: your game, which works only when you started the server with `--live`. |
| `address` | text | Leave it out. The server fills in the fake game's address, or the game's. For a game, any address but `127.0.0.1:2942` and the one the person named with `--game-address` is refused, `localhost` and `[::1]` too. |
| `passphrase` | text | For the fake game only: a made-up passphrase to send. Left out, the fake game's own is sent. An empty text sends none. With `game` this argument is refused: your game's passphrase never passes through the agent. |
| `fast_retry_seconds` | whole number | For this many seconds, failed tries are repeated at most 2 seconds apart. Useful while a game is starting. From 0 to 600. Left out, 0. |
| `wait_ms` | whole number | How long to wait for the first result before answering, from 0 to 10000 milliseconds. Left out, 3000. |

```json
{"target": "mock"}
```

```json
{
  "connected_to": "mock",
  "address": "127.0.0.1:50046",
  "status": "connected",
  "meaning": "The service answered: the channel is open and the list of actions was fetched. \"connected\" does not mean a frame arrived.",
  "next": "Read with telemetry_frame, telemetry_fields, telemetry_sample or telemetry_events.",
  "passphrase": "none sent: the fake game demands none",
  "frames_received": 1,
  "last_frame_ms_ago": 7,
  "sessions": 1,
  "actions_listed": 194,
  "life_events": {"count": 1, "last": "revived"},
  "contract_tracked": false,
  "latest_event_id": 4
}
```

### `telemetry_status`

Says how the connection is: connected, connecting, disconnected or refused for the
passphrase. It gives the last error, what it means and the one thing to do next. The agent
calls it whenever a reading tool fails.

It takes no arguments.

After the fake game ended its stream with an error:

```json
{
  "connected_to": "mock",
  "address": "127.0.0.1:50057",
  "status": "disconnected",
  "last_error": "telemetry RPC failed: code: 'The service is currently unavailable', message: \"mock server dropped the stream\"",
  "error_kind": "rpc:UNAVAILABLE",
  "meaning": "A call failed with gRPC status UNAVAILABLE. The service is not available: the game has no passphrase yet, or the game went away in the middle of a call. The SDK's task redials by itself, with a backoff from 1 to 30 seconds.",
  "next": "Check telemetry_mock_status: the fake game may be stopped, or set to fail this call.",
  "passphrase": "none sent: the fake game demands none",
  "frames_received": 60,
  "last_frame_ms_ago": 364,
  "sessions": 1,
  "actions_listed": null,
  "life_events": {"count": 1, "last": "revived"},
  "contract_tracked": false,
  "latest_event_id": 6
}
```

### `telemetry_reconnect_now`

Connects again at once, where the SDK's task would wait up to 30 seconds between two tries.
Useful right after the game came back, or after you ran `sc-blackbox-mcp setup` again.

After your game refused the passphrase, the server reads the passphrase again. If it is
still the one the game refused, nothing is sent, because the same passphrase can only be
refused again. The answer then says what you have to do. This holds for 30 seconds after the
refusal. After that, a call sends the same passphrase once more, because another install of
the game may be running by then. `telemetry_connect` does the same.

| Argument | Type | What it does |
|---|---|---|
| `wait_ms` | whole number | How long to wait for the result before answering, from 0 to 10000 milliseconds. Left out, 3000. |

After the fake game's passphrase was changed, which had ended the stream:

```json
{
  "connected_to": "mock",
  "address": "127.0.0.1:50052",
  "status": "connected",
  ...
  "passphrase": "sent: the fake game's own, taken from its settings",
  "frames_received": 2,
  "last_frame_ms_ago": 7,
  "sessions": 2,
  "actions_listed": 194,
  ...
  "after_rejection": "The passphrase was refused on the last dial to this address, so the SDK's task waited one second before its first call (Dial::after_rejection, AUTH_RETRY_GAP).",
  "did": "The SDK's task had stopped for good (the passphrase was refused, or the task ended), so it was aborted and a new one was spawned with the passphrase read again. The SDK waits one second before its first call after a refusal."
}
```

After a game refused the passphrase, and the passphrase is still the same. In the run
shown, a fake game at `127.0.0.1:51008` stood in for the game, and both passphrases were
made up:

```json
{
  "error": "The game at 127.0.0.1:51008 refused the passphrase a moment ago, and the one from the environment variable SC_BLACKBOX_TELEMETRY_PASSPHRASE is still the same. It was not sent again: a retry with the same passphrase can only fail again.",
  "next": "The passphrase comes from the environment variable SC_BLACKBOX_TELEMETRY_PASSPHRASE, which this server read when it started. Ask the person to set it to the passphrase the game shows now, or to remove it and run `sc-blackbox-mcp setup` in a terminal, and then to start this server again. Do not ask them to tell you the passphrase. If the game was started again in the meantime, or another install of it runs now, call this tool again in 30 seconds: then the same passphrase is tried once more."
}
```

### `telemetry_disconnect`

Closes the connection. The fake game keeps running.

It takes no arguments.

```json
{
  "status": "not_connected",
  "closed": "the connection to the fake game at 127.0.0.1:50046",
  "frames_received": 96,
  "sessions": 1,
  "task_ended": true,
  ...
}
```

## Reading

All of these but `telemetry_field_catalog` need `telemetry_connect` first.

### `telemetry_frame`

Shows the newest frame as JSON, exactly as the service sent it, with the names of CIG's
schema. A frame is one message of the telemetry stream; the game sends about 20 a second.
`null` means that the game did not send that part, which is not the same as zero.

| Argument | Type | What it does |
|---|---|---|
| `sections` | list of texts | The parts to return: `header`, `vehicle`, `weapons`, `events`, `actor`, `force_feedback`, `turret`, `game`, or a path into the frame such as `vehicle.state.flight.instruments`. Left out, the whole frame, which is large. |
| `wait_ms` | whole number | Wait up to this many milliseconds for a frame newer than the last one, from 0 to 10000. Left out, it answers at once. |

With `wait_ms`, the answer has `waited`, which says whether a newer frame arrived. The game
can send the same frame again, with the same sequence number. That is not a newer frame, so
the tool goes on waiting.

```json
{"sections": ["header", "vehicle.state.flight.instruments"]}
```

```json
{
  "from": "mock",
  "sequence": 1000,
  "sections_present": [
    "header", "vehicle", "weapons", "events", "actor", "force_feedback", "game"
  ],
  "sections_absent": ["turret"],
  "frame": {
    "header": {"sequence": 1000, "game_time_unix_ms": 31083609600000},
    "vehicle.state.flight.instruments": {
      "speed": 0.0,
      "hydrogen_fuel": 0.97,
      "quantum_fuel": 0.88,
      "g_meter": {"current": 1.0, "max": 1.0},
      "boost": {"engaged": false, "output": 0.0, "reserves": 1.0, "critical": false},
      "altitude": 190.0,
      "radar_altitude": 0.0,
      "vertical_speed_indicator": 0.0,
      "atmospheric_density": 1.21,
      "heading": 270.0
    }
  },
  "reading": "null = the game did not send it (absent, not zero). A field that cannot be absent shows 0, \"\" or false both for zero and for not sent: sdk_describe says which fields can be absent (presence)."
}
```

### `telemetry_field_catalog`

Searches the SDK's field catalog: 138 named values (speed, altitude, fuel, shields and so
on), each with a label, a unit and display rules, and for some the action that changes
them. It works without a connection.

| Argument | Type | What it does |
|---|---|---|
| `query` | text | Words to look for in the id, the labels, the path, the unit and the action names, such as "fuel". An exact id returns that field with every rule. |
| `kind` | text | Only fields of this kind: `scalar` (a number), `ratio01` (a fraction from 0 to 1), `gauge` (a value and its maximum), `enum` (a word), `bool` (on or off), `count` (a whole number). |
| `access` | text | Only fields with this access: `read_only` (no action changes it), `toggle` (one action flips it), `cycle` (two actions step through its states). |
| `details` | true or false | true: every display rule of each field, for at most 12 fields. Left out, one short row per field. |
| `limit` | whole number | The most fields, from 1 to 500. Left out, 40. |

```json
{"query": "fuel"}
```

```json
{
  "catalog_fields": 138,
  "matching": 2,
  "shown": 2,
  "fields": [
    {
      "id": "h2_fuel",
      "label": "Hydrogen Fuel",
      "kind": "ratio01",
      "unit": "%",
      "path": "vehicle.state.flight.instruments.hydrogen_fuel"
    },
    {
      "id": "qt_fuel",
      "label": "Quantum Fuel",
      "kind": "ratio01",
      "unit": "%",
      "path": "vehicle.state.flight.instruments.quantum_fuel"
    }
  ],
  "next": "Set details to true (and narrow the query) for every display rule of a field. Read values with telemetry_fields."
}
```

### `telemetry_fields`

Reads values from the newest frame the way CIG's own tools show them: the SDK's field
catalog reads and formats each one. A value the game did not send comes back as "no data",
never as zero.

With ids, each field has its `text`, and its `value` in the `unit` beside it. Some fields
are scaled before they are shown: the game sends speed in metres per second and fuel as a
fraction from 0 to 1. Those also have `raw`, the number as the game sends it.

| Argument | Type | What it does |
|---|---|---|
| `ids` | list of texts | Field ids from `telemetry_field_catalog`, such as `speed`, `alt`, `gear`. Left out: the text of every field that has data, and a list of those that have none. |
| `surface` | text | Where the text would be shown. `title` (when left out): the full text with its unit. `touch`: the same. `key`: short, for a small key. |

```json
{"ids": ["speed", "alt", "h2_fuel", "gear"]}
```

Two seconds into the made-up flight, the ship has left the atmosphere and the frame carries
no altitude:

```json
{
  "from": "mock",
  "sequence": 1040,
  "surface": "title",
  "fields": {
    "speed": {"text": "792.0 km/h", "value": 792.0, "unit": "km/h", "raw": 220.0},
    "alt": {"text": "—", "no_data": true},
    "h2_fuel": {"text": "95%", "value": 94.6, "unit": "%", "raw": 0.946},
    "gear": {"text": "RETRACTED", "value": {"ordinal": 1, "name": "RETRACTED"}}
  },
  "reading": "text is what the SDK's catalog formats for this surface. value is the same reading as data: a number in unit (a gauge has current and max), or the enum, flag or text. raw is there only for a field the catalog scales to unit, such as speed from metres per second to km/h: it is the number as the frame carries it, in the schema's unit. no_data means the frame does not carry the value: show \"—\", never zero. limit is this tool's reading of the catalog's low and high limits."
}
```

### `telemetry_sample`

Watches a few fields for up to 10 seconds and says how they changed. Useful to see how
often a display has to update.

| Argument | Type | What it does |
|---|---|---|
| `ids` | list of texts, required | One to 20 field ids from `telemetry_field_catalog`. |
| `duration_ms` | whole number | How long to watch, from 100 to 10000 milliseconds. Left out, 2000. |
| `interval_ms` | whole number | Milliseconds between two readings, from 20 to 5000. Left out, 200. |
| `surface` | text | As for `telemetry_fields`: `title` (when left out), `touch` or `key`. |

The answer lists the first 60 changes of each field. When there were more, the field also has
`changes_left_out`, the number of changes that came after those 60. `min` and `max` are the
lowest and the highest of all readings, listed or not. To see every change, watch for a
shorter time.

```json
{"ids": ["speed", "alt"], "duration_ms": 2500, "interval_ms": 250}
```

```json
{
  "from": "mock",
  "surface": "title",
  "samples": 11,
  "interval_ms": 250,
  "duration_ms": 2500,
  "sequences": [1000, 1050],
  "fields": {
    "speed": {
      "unit": "km/h",
      "changes": [
        [0, "0.0 km/h"],
        [750, "132.1 km/h"],
        [999, "263.9 km/h"],
        [1250, "396.0 km/h"],
        [1499, "528.1 km/h"],
        [1752, "659.9 km/h"],
        [2000, "792.0 km/h"]
      ],
      "min": 0.0,
      "max": 792.0
    },
    "alt": {
      "unit": "m",
      "changes": [
        [0, "190 m"],
        [750, "12.5k"],
        [999, "24.7k"],
        [1250, "37.0k"],
        [1499, "49.2k"],
        [1752, "—"]
      ],
      "min": 190.0,
      "max": 49238.0,
      "samples_without_data": 4
    }
  },
  "reading": "changes lists [milliseconds since the start, text] each time the text on this surface changed; the first entry is the text at the start. \"—\" is no data. min and max are in the unit shown."
}
```

### `telemetry_events`

Lists what happened, in order: the game's events (spawn, death, respawn, downed, entering
and leaving a seat) and every change of the connection. The server keeps the list while
frames arrive, so nothing is lost between two calls.

| Argument | Type | What it does |
|---|---|---|
| `since` | whole number | Only entries with an id above this one. Left out, from the oldest entry kept. |
| `limit` | whole number | The most entries, from 1 to 500. Left out, 50. |

The server keeps the newest 500 entries. Their ids start at 1 again with each
`telemetry_connect`, so leave `since` out after one. If `since` is higher than every id of
this connection, the answer starts with the oldest entry kept, and `next` says so.

```json
{"limit": 5}
```

```json
{
  "from": "mock",
  "events": [
    {"id": 1, "ms_ago": 2766, "kind": "connection", "status": "disconnected"},
    {"id": 2, "ms_ago": 2766, "kind": "connection", "status": "connecting"},
    {"id": 3, "ms_ago": 2764, "kind": "connection", "status": "connected"},
    {
      "id": 4,
      "ms_ago": 2762,
      "kind": "game_event",
      "type": "GAME_EVENT_TYPE_ACTOR_SPAWN",
      "frame_sequence": 1000,
      "game_time_unix_ms": 31083609600000
    },
    {
      "id": 5,
      "ms_ago": 2661,
      "kind": "game_event",
      "type": "GAME_EVENT_TYPE_ACTOR_ENTER_SEAT",
      "frame_sequence": 1002,
      "game_time_unix_ms": 31083609600100
    }
  ],
  "latest_id": 5,
  "next": "Call telemetry_events with since 5 later for what comes after.",
  ...
}
```

### `telemetry_contract`

Shows the contract the player tracks: its title, who gave it, the objective, the progress
and the time limit. The game sends these details only when they change, and the SDK keeps
the last ones.

It takes no arguments.

```json
{
  "from": "mock",
  "tracked": true,
  "revision": 2,
  "details_revision": 2,
  "pending": false,
  "details": {
    "contract_id": "mock_delivery_contract",
    "title": "Mock Delivery",
    "giver_name": "Mock Logistics",
    "current_objective": {"text": "Deliver 3/3 boxes to Mock Outpost"},
    "objectives_completed": 1,
    "objectives_total": 2,
    "ends_at_unix_ms": 31083613200000
  },
  "reading": "The game sends a contract's details once per revision; the frames after carry the revision only. The SDK's ContractLatch keeps the last details, and this is what it holds. A client that reads frames itself must do the same."
}
```

## Actions

An action is something the game can be asked to do, such as lowering the landing gear.
Against the fake game an action is sent at once and nothing happens anywhere. Against your
own game it needs `--live-actions` and your confirmation in a window, for every single
action: see [live-mode.md](live-mode.md).

### `telemetry_actions`

Lists the actions the service allows, each with its category, whether it can be held, and
the catalog fields it changes. Needs `telemetry_connect` first.

| Argument | Type | What it does |
|---|---|---|
| `refresh` | true or false | true: ask the service again now. Left out, the list from when the connection opened. |
| `query` | text | Only actions whose name or category holds this text, such as "landing". |
| `limit` | whole number | The most actions, from 1 to 2000. Left out, 100. |

`categories` counts every action that matches, also the ones that `limit` leaves out. Ask with
a category as the `query` to see its actions.

```json
{"query": "landing"}
```

```json
{
  "from": "mock",
  "source": "the list the SDK's task fetched when the session opened",
  "total": 194,
  "matching": 3,
  "shown": 3,
  "categories": {"spaceship_movement": 3},
  "actions": [
    {
      "action_name": "v_toggle_landing_system",
      "category": "spaceship_movement",
      "holdable": false,
      "changes_catalog_fields": ["gear"]
    },
    {
      "action_name": "v_deploy_landing_system",
      "category": "spaceship_movement",
      "holdable": false
    },
    {
      "action_name": "v_retract_landing_system",
      "category": "spaceship_movement",
      "holdable": false
    }
  ],
  "note": "The list is the game's allowlist: only these can be triggered, and it changes between game patches, so read it at run time and never hard-code it."
}
```

### `telemetry_trigger_action`

Sends one action and explains the status that comes back. It is there to test how a client
handles each status. Needs `telemetry_connect` first.

| Argument | Type | What it does |
|---|---|---|
| `action_name` | text, required | The action's name, exactly as `telemetry_actions` lists it. |
| `hold_ms` | whole number | Press now and release after this many milliseconds, from 1 to 10000. Only for actions listed as holdable. Left out, a normal press. |
| `via` | text | Which client sends it. `sdk_client` (when left out): the SDK client's own function, which returns the status. `generated_client`: the client generated from the schema, which also returns the message that came with the status. |

```json
{"action_name": "v_toggle_landing_system"}
```

```json
{
  "sent_to": "mock",
  "action_name": "v_toggle_landing_system",
  "hold_ms": null,
  "status": "OK",
  "status_number": 1,
  "meaning": "The game fired the action.",
  "what_a_client_should_do": "Nothing. Read the field the action changes to see the new state: the status says the action fired, not what it changed.",
  "via": "the SDK client's trigger_game_action: it returns the status only. Use via \"generated_client\" to see the response's message too.",
  ...
}
```

Against the fake game nothing happens anywhere: it counts the call and answers with the
status it was set to give. `telemetry_mock_status` lists the call.

## Capture files

A capture file holds recorded frames. The fake game can replay it, so a test runs the same
way every time. Paths must be full paths. A capture of your own game holds your own data:
it is written where you say and nowhere else.

Captures are read and written only on this computer. Every capture tool, and
`telemetry_mock_start` with `capture_path`, refuses a path on another computer, and then
reads and writes nothing:

- A path that starts with two slashes or backslashes, such as `\\nas\share\flight.bin` or
  `//nas/share/flight.bin`. It names a folder that another computer shares, or it is a
  Windows device path, which can lead there too. It is refused on its text, before
  anything looks at it.
- A path on a network drive (Windows), or on a file system mounted from the network, such
  as NFS or SMB (macOS, Linux). The system is asked which kind of drive or file system
  holds the folder, and no file there is opened.
- On Windows, a path through a link, a name that stands for another folder, when the link
  leads to one of these. The link is asked where it leads and is not followed. This was
  tested with made-up links, not on a Windows computer.

A capture is read only when it is at most 256 MiB and holds at most 200,000 frames, which
is nearly three hours at the game's own pace.

To use a capture from another computer, copy it to this one first. A path of the first
kind, given to `telemetry_capture_inspect`:

```json
{"path": "\\\\nas\\share\\captures\\flight.bin"}
```

```json
{
  "error": "The path `\\\\nas\\share\\captures\\flight.bin` starts with two slashes or backslashes, so it names a folder on another computer or a Windows device path. This server reads and writes captures only on this computer, so it did not look at that path.",
  "next": "Give the full path of a file in a folder on this computer, for example /home/me/project/captures/flight.bin or C:\\project\\captures\\flight.bin. To use a capture from another computer, copy it to this computer first."
}
```

The two tools that write a capture refuse three more things, and then write nothing:

- A name that does not end in `.bin`, in capitals or not, or that starts with a dot or
  holds a colon. A capture is written only as a `.bin` file, never as a file of another
  kind, such as a script or a settings file, that another program might read.
- A path inside the game's folder, which is any folder that holds `Bin64` or `Data.p4k`.
  A path that leads there through a link, a name that stands for another folder, is refused
  too. Keep captures in your app's own folder.
- A file that is already there. With `overwrite` set to true, a file is replaced only when
  it is empty or an earlier capture; any other file is still refused. An earlier capture is
  told by its content: it reads as frames, and at least one of them has something in it.

No write follows a link. A new capture is made only where nothing is, not even a link.
With `overwrite`, the capture is written into a new file beside the old one, which then
takes the old one's place.

A name that does not end in `.bin`, given to `telemetry_capture_write_sample`:

```json
{"path": "/home/me/app/captures/notes.txt"}
```

```json
{
  "error": "`notes.txt` is not a name this server writes a capture to: the name of a capture file ends in .bin, does not start with a dot and holds no colon. Nothing was written.",
  "next": "Name the file like <project>/captures/flight.bin, for example /home/me/project/captures/flight.bin or C:\\project\\captures\\flight.bin."
}
```

A path in the game's folder, given to `telemetry_capture_write_sample`:

```json
{"path": "/home/me/StarCitizen/LIVE/flight.bin"}
```

```json
{
  "error": "/home/me/StarCitizen/LIVE/flight.bin is inside the game's folder /home/me/StarCitizen/LIVE. Nothing was written.",
  "next": "Write captures into the app's own folder, for example <project>/captures/flight.bin, never into the game's folder."
}
```

A file of your own that is no capture, with `overwrite` set to true:

```json
{"path": "/home/me/app/captures/notes.bin", "overwrite": true}
```

```json
{
  "error": "/home/me/app/captures/notes.bin exists and is not a capture, so it was not replaced. Nothing was written.",
  "next": "overwrite replaces only an earlier capture. Choose a new path for this one."
}
```

### `telemetry_capture_record`

Records the open connection into a capture file. It stops after the number of frames or
the time you give, whichever comes first, also when the game hangs and sends nothing.
Needs `telemetry_connect` first.

| Argument | Type | What it does |
|---|---|---|
| `path` | text, required | The full path of the file to write, in a folder on this computer. Its name ends in `.bin` and does not start with a dot. |
| `frames` | whole number | Stop after this many frames, from 1 to 20000. Left out, only the time stops it. |
| `duration_ms` | whole number | Stop after this many milliseconds, from 100 to 30000. Left out, 5000. |
| `overwrite` | true or false | true: replace an existing file, if it is empty or an earlier capture. Any other file is refused. Left out, an existing file is refused. |

```json
{"path": "/home/me/app/captures/recorded.bin", "frames": 40}
```

```json
{
  "path": "/home/me/app/captures/recorded.bin",
  "frames": 40,
  "bytes": 28412,
  "recorded_from": "mock",
  "seconds": 2.0,
  "stopped_because": "the number of frames asked for was reached",
  "sequences": [1000, 1039],
  "privacy": "Recorded from the fake game: made-up data. A capture of a real game would hold the player's own data and must stay on this PC.",
  "next": "Look into it with telemetry_capture_inspect. Replay it with telemetry_mock_start and capture_path. The format keeps no timing: a replay sends the frames at the fake game's interval."
}
```

You can also give the fake game its frames, with `capture_path` or `frames_json`. Those may
come from your own game, so `privacy` then does not call them made up. It says that they
must stay on this PC if they came from a real game.

### `telemetry_capture_inspect`

Says what a capture file holds before it is replayed: how many frames, which parts they
carry, the range of sequence numbers and of game time, the events and the contract
revisions. It also says when a file is not a readable capture, and where it breaks.

| Argument | Type | What it does |
|---|---|---|
| `path` | text, required | The full path of the capture file, in a folder on this computer. |

```json
{"path": "/home/me/app/captures/flight.bin"}
```

```json
{
  "path": "/home/me/app/captures/flight.bin",
  "frames": 60,
  "bytes": 43372,
  "frames_with_each_section": {
    "header": 60,
    "vehicle": 60,
    "weapons": 60,
    "events": 2,
    "actor": 60,
    "force_feedback": 60,
    "turret": 0,
    "game": 60
  },
  "sequences": [1000, 1059],
  "repeated_frames": 0,
  "frames_missing_by_sequence": 0,
  "streams": 1,
  "game_time_unix_ms": [31083609600000, 31083609602950],
  "game_seconds_covered": 2.95,
  "events": {"GAME_EVENT_TYPE_ACTOR_SPAWN": 1, "GAME_EVENT_TYPE_ACTOR_ENTER_SEAT": 1},
  "life_events": {"count": 1, "last": "revived"},
  "contract_revisions": [1, 2],
  "contract_at_end": {"revision": 2, "details_pending": false, "title": "Mock Delivery"},
  "catalog_fields_with_data": "126 of 138",
  "heart_rate_first_and_last": [68.0, 96.0],
  "privacy": "If this file was recorded from a real game, it holds the player's own data and must stay on this PC.",
  "next": "Read one frame with telemetry_capture_frame. Replay the file with telemetry_mock_start and capture_path."
}
```

### `telemetry_capture_frame`

Shows one frame of a capture file as JSON, in the same shape as `telemetry_frame`.

| Argument | Type | What it does |
|---|---|---|
| `path` | text, required | The full path of the capture file, in a folder on this computer. |
| `index` | whole number | Which frame, counted from 0. Left out, 0. |
| `sections` | list of texts | The parts to return, as for `telemetry_frame`. Left out, the whole frame. |

```json
{"path": "/home/me/app/captures/flight.bin", "index": 12, "sections": ["header", "actor.vitals"]}
```

```json
{
  "path": "/home/me/app/captures/flight.bin",
  "index": 12,
  "of": 60,
  "sequence": 1012,
  "sections_present": ["header", "vehicle", "weapons", "actor", "force_feedback", "game"],
  "frame": {
    "header": {"sequence": 1012, "game_time_unix_ms": 31083609600600},
    "actor.vitals": {
      "health": {"current": 100.0, "max": 100.0},
      "oxygen": {"current": 1.0, "max": 1.0},
      "hunger": {"current": 82.0, "max": 100.0},
      "thirst": {"current": 76.0, "max": 100.0},
      "body_temperature": {"current": 36.6, "max": 45.0},
      "heart_rate": 71.0,
      "gravity": 1.0,
      "pressure": 1.0,
      "intoxication_level": 0
    }
  },
  ...
  "privacy": "If this file was recorded from a real game, it holds the player's own data and must stay on this PC."
}
```

### `telemetry_capture_write_sample`

Writes a capture file of made-up frames, with no game and no connection. Such a file is
safe to keep in a project as a fixture for its tests.

| Argument | Type | What it does |
|---|---|---|
| `path` | text, required | The full path of the file to write, in a folder on this computer. Its name ends in `.bin` and does not start with a dot. |
| `frames` | whole number | How many frames. For `flight`, `on_foot` and `all_readings`: at most the scenario's length; left out, all of it. For `sdk_sample`: from 1 to 5000; left out, 10. |
| `source` | text | Which frames: `flight` (when left out), `on_foot`, `all_readings`, or `sdk_sample`, the SDK's sample frames that carry only a heart rate. |
| `overwrite` | true or false | true: replace an existing file, if it is empty or an earlier capture. Any other file is refused. Left out, an existing file is refused. |

```json
{"path": "/home/me/app/captures/flight.bin"}
```

```json
{
  "path": "/home/me/app/captures/flight.bin",
  "frames": 60,
  "bytes": 43372,
  "from": "the made-up scenario \"flight\"",
  "heart_rate_first_and_last": [68.0, 96.0],
  "note": "Made-up data, safe to keep in a repository as a test fixture.",
  "next": "Replay it with telemetry_mock_start and capture_path, or read it in your own tests with the SDK's capture::read_file."
}
```

## For a client in another language

CIG's SDK is for Rust. These two give a client in TypeScript, Go, Python or C# what the
Rust client has built in. Both work without a connection.

### `telemetry_client_constants`

Returns every number of the SDK's client, read from the SDK's own code: the timeouts, the
largest message, the passphrase rule, the waits between two tries, every connection status,
every error and every action status with its meaning. It also says where the game keeps the
passphrase on the player's computer, so that an app can read it there.

| Argument | Type | What it does |
|---|---|---|
| `attempts` | whole number | How many rows the table of waits has, from 1 to 16. Left out, 8. |

```json
{"attempts": 3}
```

```json
{
  "sdk_release": "sc-5.0.4",
  ...
  "address": {
    "default": "127.0.0.1:2942",
    ...
  },
  "passphrase": {
    "PASSPHRASE_MAX": 128,
    "rule": "Trim what the player pasted. Empty after trimming means no passphrase. Only printable ASCII (0x20 to 0x7E), at most PASSPHRASE_MAX bytes.",
    ...
    "where_in_game": "Options > Comms, FOIP, VR & Head Tracking > Game Telemetry Passphrase",
    ...
  },
  "timeouts_ms": {
    "CONNECT_TIMEOUT": 5000,
    "RPC_TIMEOUT": 5000,
    ...
    "AUTH_RETRY_GAP": 1000,
    ...
  },
  "limits": {
    "MAX_MESSAGE_BYTES": 1048576,
    ...
    "hold_ms_max": 10000,
    ...
  },
  "backoff": {
    "BACKOFF_MIN_ms": 1000,
    "BACKOFF_MAX_ms": 30000,
    "BACKOFF_JITTER": 0.2,
    "LAUNCH_RETRY_CAP_ms": 2000,
    ...
    "table": [
      {
        "attempt": 0,
        "backoff_base_ms": 1000,
        "backoff_delay_ms": {"from": 800, "to": 1200},
        "retry_delay_ms_in_launch_window": {"from": 800, "to": 1200},
        "retry_delay_ms_outside": {"from": 800, "to": 1200}
      },
      {
        "attempt": 1,
        "backoff_base_ms": 2000,
        "backoff_delay_ms": {"from": 1600, "to": 2400},
        "retry_delay_ms_in_launch_window": {"from": 1600, "to": 2000},
        "retry_delay_ms_outside": {"from": 1600, "to": 2400}
      },
      {
        "attempt": 2,
        "backoff_base_ms": 4000,
        "backoff_delay_ms": {"from": 3200, "to": 4800},
        "retry_delay_ms_in_launch_window": {"from": 2000, "to": 2000},
        "retry_delay_ms_outside": {"from": 3200, "to": 4800}
      }
    ],
    "table_note": "Each delay is a band, from the shortest to the longest wait. Before every attempt, draw a new random wait inside the band of that attempt."
  },
  ...
}
```

The waits have a random part, so the table gives each one as a band: the shortest and the
longest wait. A client picks a new random wait inside the band before every try.

### `telemetry_passphrase_check`

Applies the SDK's passphrase rule to a made-up text and says what the SDK would do with it:
valid, empty, too long, or not printable ASCII. A client's own check should behave the same.
It is for made-up texts only. Never give it the passphrase of a real game. The answer never
repeats the text.

| Argument | Type | What it does |
|---|---|---|
| `text` | text, required | A made-up text to check. |

```json
{"text": "pässphrase"}
```

```json
{
  "result": "not_printable_ascii",
  "meaning": "Passphrase::parse refuses it: it holds a character outside printable ASCII (letters, digits, punctuation and spaces from 0x20 to 0x7E).",
  "sdk_error_text": "the passphrase may hold only printable ASCII characters",
  "rule": "Trimmed; then only printable ASCII (0x20 to 0x7E) and at most 128 bytes.",
  "reminder": "This tool is for made-up texts, to test a client's own check. Never put a real game's passphrase into a tool call."
}
```
