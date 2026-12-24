---
title: Testing without the game
summary: Read this before you test a client or an app. The fake game and its scenarios, every failure it can make, capture files, how to check what your app did, and a recipe for testing an app.
order: 60
---
# Testing without the game

The fake game is the SDK's own mock server, the crate `sc-telemetry-mock`, run by this
server. It speaks the telemetry protocol on this computer and sends made-up data. Nothing
real happens in it, so it needs no game, no passphrase of a real game and no `--live`.

Everything on this page was run on a Mac. Nothing was tried on Windows.

## Two ways to start it

**From you, as a tool:** `telemetry_mock_start`. This way has every failure below. It
answers with the address:

```
"address": "127.0.0.1:63750",
"frames_from": "the made-up scenario \"flight\", played 20 times in a row",
"settings": { "frames": 1200, "interval_ms": 50, ... "actions_listed": 194 }
```

**From the person or a test script, as a command:**

```
sc-blackbox-mcp mock --passphrase test-passphrase
```

```
Fake game listening at 127.0.0.1:63702
  Frames: 1200 frames of a made-up flight, one every 50 ms. Every name and number is made up.
  Passphrase: demanded (the one you gave).
  Point your client at that address. Press Ctrl-C to stop.
```

The command has four options: `--passphrase TEXT`, `--frames SCENARIO` with `flight`,
`on_foot` or `all_readings`, `--capture FILE` to replay a capture file, and
`--interval-ms N`. It makes no failures. When it stops, it says what it counted:

```
Stopped. Streams opened: 1, frames sent: 60, actions triggered: 0, calls refused for the passphrase: 1.
```

The port is a free one, different each time. So the app under test needs a way to be told
the address, such as `--mock HOST:PORT`.

## When your app cannot reach the fake game

`telemetry_mock_status` says that the fake game runs, and `telemetry_connect` works, but the
app or the tests that you start get no connection, or may not open a port. Then your agent
probably runs your commands in a sandbox: a closed-off space, often without network. The
address `127.0.0.1`, this computer itself, counts as network there. The server runs outside
the sandbox, so its tools work.

The error can tell the two cases apart. This is what a program in Node got on a Mac, first in
a sandbox without network, then outside it with nothing at the address:

```
connect EPERM 127.0.0.1:57164 - Local (0.0.0.0:0)
connect ECONNREFUSED 127.0.0.1:57164
```

`EPERM`, "operation not permitted", points to a sandbox. `ECONNREFUSED` points to a wrong
address, or to a fake game that has stopped.

When it is the sandbox, do not change the app: it is not at fault. Ask the person to allow this command to run
outside the sandbox, or with network access. If they do not want that, give them the command
that runs the tests, to type in a terminal of their own, and ask what it prints.

The sandbox above was made with macOS's own `sandbox-exec`. The sandboxes of agents were not
tried.

## What it sends

Set `frames` in `telemetry_mock_start`:

| `frames` | What a stream sends |
|---|---|
| `"flight"` (default) | A ship takes off, leaves the atmosphere (altitude becomes absent), spools its quantum drive and travels. A tracked contract appears and changes. 60 frames, played `loops` times in a row: 20 by default, which is one minute at 50 ms. |
| `"on_foot"` | On foot with no vehicle. Vitals fall, then the events downed, dead and respawn arrive. 40 frames. |
| `"all_readings"` | A test card. Every reading of the SDK has data, every number moves, every switch is on and off, and every state takes each of its values. 200 frames. |
| `"sdk_sample"` | The SDK's own sample frames, which carry only a heart rate. |
| `"capture"` | A capture file: set `capture_path`. |
| `"json"` | Frames of your own: set `frames_json` to a JSON array in the shape `telemetry_frame` returns. |
| `"none"` | No frames: every stream ends at once. |

Use `"all_readings"` to see every part of a screen filled, and to check that your app has a
word for every state. It is no real situation: a turret, the pilot's seat and a loading
screen come within ten seconds, and nothing is ever absent. So test with the flight and on
foot as well: they show what your app does when a reading is missing.

The fake game lists 194 actions: every one that CIG publishes, with its category and whether
it can be held. 193 are on the list of CIG's Stream Deck plugin
(<https://github.com/cig-oss/sc-stardeck-plugin>, release v1.0.1, file `actions.toml`), which
CIG calls "A snapshot of the game's triggerable-action list". The one more,
`v_master_mode_set_stealth`, only the SDK names: its category here is `mock`. A running game
may list others, so read the list at run time. To test with other actions, give them in
`actions`.

Every stream starts the frames from the beginning. `interval_ms` sets the time between two
frames; the default is 50, the game's own default.

## Every failure it can make

Set these in `telemetry_mock_start`, or later with `telemetry_mock_reconfigure`.

| A client must survive | Setting | What this server's own connection then shows |
|---|---|---|
| The game ends the stream | `after_frames: "end_stream"` | `disconnected`, "The stream ended cleanly" |
| The game breaks off | `after_frames: "abort"`; `abort_code` picks the status, `UNAVAILABLE` by default | `disconnected`, `error_kind` `rpc:UNAVAILABLE` |
| The stream stays open and silent | `after_frames: "hang"` | `connected` with `frames_stalled: true` after 2 seconds |
| The same frame again and again | `after_frames: "freeze"`, the default | `connected`; the `sequence` stops rising |
| A frame that cannot be decoded | `corrupt_frames: [3]` | `disconnected`, `error_kind` `malformed_frame`, then a new try |
| A passphrase is demanded | `passphrase: "test-passphrase"` | `unauthenticated` when another one is sent |
| The passphrase changes in the middle | `telemetry_mock_reconfigure` with a new `passphrase` | `unauthenticated`, "after it had accepted it" |
| The list of actions fails | `list_actions: "fail"`; `list_actions_code` picks the status | `disconnected`, `error_kind` `rpc:UNAVAILABLE` |
| The list of actions never answers | `list_actions: "hang"` | `disconnected` after 5 seconds, `rpc:DEADLINE_EXCEEDED` |
| The list works once, then fails | `list_actions: "ok_then_fail"` | the first connection is `connected`; the next one is `disconnected`, `rpc:UNAVAILABLE` |
| An action is refused | `trigger_status`, or `trigger_status_for` for single actions | the status you set |
| An action call fails | `trigger_error_code: "UNAVAILABLE"` | an error with that status |
| Nothing listens | `telemetry_mock_stop`, then use the old address | your client's connect error |

**Nothing listens, then the game is back.** A real game comes back at the same address,
`127.0.0.1:2942`. The fake game cannot: each start takes a new free port, and neither
`telemetry_mock_start` nor `mock` lets you choose one. So test the two halves apart:

- That the app tries again by itself and comes back: `after_frames: "abort"`. The fake game
  breaks off the stream and stays at its address, so the app's next try works.
- What the app says when nothing listens: `telemetry_mock_stop`, and leave the app at the
  old address.

To test both in one run, put a small forwarder between the app and the fake game in the
app's tests. It listens on one port that stays the same, passes each connection on to the
fake game of the moment, and can stop listening and start again on that port. The example
`examples/phone-dashboard` has one in about 70 lines of TypeScript: the class `Forwarder`
in `test/run.ts`. Its test "when nothing listens it says that the game is not running, and
it comes back by itself" shows how it is used.

What `telemetry_mock_reconfigure` changes when:

- `frames`, `interval_ms`, `after_frames` and `corrupt_frames` apply to the next stream. An
  open stream keeps what it started with. To see them on this server's connection, call
  `telemetry_disconnect`, then `telemetry_connect`. To see how your own client takes them,
  let it open a new stream: start it again, for example.
- The passphrase, the list of actions and the action statuses apply from the next call.
- A status set for one action with `trigger_status_for` stays until you name that action
  again.

## Check what your app did

`telemetry_mock_status` shows what the fake game received:

```
"counters": { "stream_opens": 1, "frames_sent": 25, "frames_corrupted": 0, "rejected_calls": 0,
              "list_actions_calls": 1, ... "trigger_calls": 2,
              "last_triggers": [ { "action_name": "v_invoke_ping", "hold_ms": 800 },
                                 { "action_name": "v_lights", "hold_ms": null } ] },
"waited": "reached: at least 2 trigger_calls"
```

With `wait_for` it waits until a counter reaches `count`: `stream_opens`, `frames_sent`,
`list_actions_calls` or `trigger_calls`. That is how to check that your app connected, or
that one press sent one action.

`stream_opens` also shows a client that tries again too fast: count the opens over ten
seconds against the waits in the guide `connection`.

## Capture files

A capture file is "a sequence of length-delimited `TelemetryStreamResponse` messages" (SDK,
`docs/rust-crates.md`, lines 296 to 297). It has no header and stores no times of its own.
A replay sends its frames at the fake game's interval.

| Tool | What it does |
|---|---|
| `telemetry_capture_write_sample` | Writes made-up frames: the flight, on foot, every reading, or the SDK's samples. Safe to keep in a repository as a test fixture. |
| `telemetry_capture_record` | Records the open connection to a file: up to 20,000 frames or 30 seconds. |
| `telemetry_capture_inspect` | Says what a file holds: frames, parts, the range of `sequence`, events, contract revisions. Also says where a damaged file breaks. |
| `telemetry_capture_frame` | Shows one frame of a file as JSON. |
| `telemetry_mock_start` with `frames: "capture"` | Replays a file. |

Paths must be absolute, and in a folder on this computer: a path to a folder that another
computer shares is refused. A capture is written only to a file whose name ends in `.bin`
and does not start with a dot. An existing file is refused unless `overwrite` is true.
`telemetry_capture_record` with `frames` set to 40 answered:

```
"frames": 40, "bytes": 10464, "recorded_from": "mock", "seconds": 2.0,
"stopped_because": "the number of frames asked for was reached", "sequences": [1000, 1039],
```

A capture of a real game holds the player's own data. It stays on the player's PC: do not
put it into a repository, an issue or a message. Use `telemetry_capture_write_sample` for
fixtures.

In Rust, the SDK reads and writes the same files with `sc_telemetry_mock::capture`, and
replays one with `MockServer::builder().replay_file(path)` (`docs/rust-crates.md`, lines 297
to 299).

## A recipe for testing an app

1. **Give the app a switch for the fake game**, such as `--mock HOST:PORT`, with a
   made-up passphrase. In that mode the app must not read the real passphrase.
2. **The good path.** `telemetry_mock_start`, start the app against the address, and check
   that it shows values. Compare a few with `telemetry_fields` for the same moment.
3. **No data is not zero.** With the flight, the altitude becomes absent after two seconds.
   The app must show "—" or "no data", not 0. With `frames: "on_foot"` there is no vehicle
   at all.
4. **The connection.** One by one: `"end_stream"`, `"abort"`, `"hang"`, the default freeze,
   a corrupt frame, nothing listening. Each time the app must say what happened, in words a
   player understands, and recover by itself when the fake game is back. After
   `telemetry_mock_stop` the fake game cannot come back at the same address: "Nothing
   listens, then the game is back" above says how to test that case.
5. **The passphrase.** A wrong one, and a new one in the middle of a stream. The app must
   stop calling, and `rejected_calls` in `telemetry_mock_status` must stay small: one or two,
   not a number that grows.
6. **Actions**, if the app sends any. Every status with `trigger_status_for`. One press must
   be one entry in `last_triggers`. No entry may appear without a press.
7. **Leave nothing behind.** `telemetry_disconnect` and `telemetry_mock_stop` when you are
   done.
8. **Write the same checks as the app's own tests**, so that they run again after every
   change. The tests in `test/` of `examples/phone-dashboard` start this server themselves
   and drive the fake game through it. The guide `building-apps`, under "Where the example's
   files are", says where you have them.

In a Rust project, the tests can use the SDK's mock directly. `telemetry_mock_start` shows
the builder calls that make the same fake game:

```
MockServer::builder().frames(<1200 frames>).interval(Duration::from_millis(50)).list_actions(ListActions::Ok(<194 actions>)).start().await
```

## What the fake game cannot tell you

- Every name and number is made up. Places are called "Mock Spaceport", and the place does
  not change during quantum travel.
- It answers an action with the status you set. It does not check the action's name or
  whether the action can be held.
- It has no one-second refusal after wrong passphrases. To see how a client takes that
  status, end the stream with it: `after_frames: "abort"` and `abort_code:
  "RESOURCE_EXHAUSTED"`.
- It changes no reading when an action was sent, and it loses no reading when the power goes.
  What a real game did there is in the guide `real-game`, which ends with an order for the
  first try.
- How a real game behaves in its main menu, while loading, or under load was not seen. Try the
  app once with the real game before you call it finished, and say so if you could not.
