---
title: Reading a frame
summary: Read this before you read values out of a frame. Which part is present when, absent against zero, values the game sends only when they change, and events.
order: 30
---
# Reading a frame

A frame is one message of the telemetry stream: a `TelemetryStreamResponse`. The game sends
one every 50 ms by default, about 20 a second (SDK, `docs/telemetry-service.md`, line 60).

Look at real frames before you write code: `telemetry_frame` shows the newest one as JSON,
with `null` for every part the game did not send. `sdk_describe` shows every field of a
message.

## Which part is present when

From `docs/telemetry-service.md`, lines 110 to 122: "A sub-frame is present only while its
data applies."

| Part | Present |
|---|---|
| `header` | "Always. `sequence` increases by 1 for each frame." |
| `game` | "Always. Game state, menu state and game mode." |
| `vehicle` | "While you control a vehicle." |
| `weapons` | "While weapon controls are available." |
| `turret` | "While you operate a manned turret." |
| `actor` | "While your player character exists. Vitals, location, contract and economy state." |
| `events` | "Discrete events since the last frame, such as spawn, death and seat changes." |
| `force_feedback` | "Force feedback and haptic data for input devices." |

So a frame on foot has no `vehicle`, and a frame in the main menu may have only `header`
and `game`. The fake game's scenario `on_foot` sends frames without a vehicle.
`telemetry_frame` answers for its first frame, which carries a spawn event:

```
"sections_present": ["header", "events", "actor", "game"],
"sections_absent": ["vehicle", "weapons", "force_feedback", "turret"],
"frame": { "header": { "sequence": 1000, ... }, "vehicle": null, "weapons": null,
           "events": { "events": [ { "type": "GAME_EVENT_TYPE_ACTOR_SPAWN" } ] }, ... }
```

`game.state` tells where the player is: `GAME_STATE_FRONT_END` ("Main menu, or no game
session running"), `GAME_STATE_LOADING`, `GAME_STATE_IN_GAME` (SDK, `types.proto`, lines 614
to 622). Use it to say "The game is in its main menu" where there are no instruments to
show.

## Absent is not zero

Three things look alike and are not:

1. **A part is absent.** No `vehicle`: the player controls no vehicle. Show "You are not in
   a vehicle", not a dashboard full of zeros.
2. **A field marked `optional` in the schema is absent.** The game did not send it, and
   that has a meaning. For example `altitude` is "only set near a planet", and
   `quantum_fuel` is "Not set when the vehicle has no quantum fuel capacity." Show "—".
3. **A field not marked `optional` reads zero.** Protocol Buffers sends nothing for a zero,
   so "zero" and "not sent" cannot be told apart for these fields. `speed` is one.

`sdk_describe` says which is which for every field, as `presence`. With the name
`VehicleFlightInstruments` it answers, among others:

```
{ "number": 1, "name": "speed", "type": "float", "presence": false,
  "comment": "Current speed in meters per second" },
{ "number": 6, "name": "altitude", "type": "float", "label": "optional", "presence": true,
  "comment": "Altitude above sea level in meters, only set near a planet" },
```

What this asks of a client:

- Keep "absent" all the way to the screen. In Rust, a `None` from the field catalog "doesn't
  mean zero. Show `NO_DATA` (`—`) for it." (SDK, `docs/rust-crates.md`, lines 240 to 242)
- In another language, load the schemas so that an absent `optional` field stays absent and
  is not filled with a default. The guide `other-languages` has the settings for each.
- Never compute with an absent value. An absent altitude is not "0 m".

Seen with the fake game's flight: near the ground `telemetry_fields` answers `"alt": {
"text": "190 m" }`; once the ship has left the atmosphere it answers `"alt": { "text": "—",
"no_data": true }`.

## Values the game sends only when they change

"Some data changes rarely. For example, the game sends `ActorContract.details` only when
`ActorContract.revision` changes. Keep the last value that you received."
(`docs/telemetry-service.md`, lines 124 to 126)

For the tracked contract:

- Every frame with a tracked contract carries its `revision`. Only the frame where the
  revision changed carries `details`.
- Keep the details you received, together with the revision they belong to.
- When a frame's revision is newer than the one your details belong to, the new details
  are on their way: show the old ones until they arrive.
- A revision of 0, or no tracked contract, clears what you kept (SDK,
  `crates/sc-telemetry-client/src/contract.rs`, lines 43 to 55).
- A new stream starts with nothing kept.

In Rust the `contract` receiver does this for you (`docs/rust-crates.md`, line 163).
`telemetry_contract` shows what it holds. Two and a half seconds into the fake game's
flight, and half a second later:

```
"tracked": true, "revision": 1, "details_revision": 1, "pending": false,
"details": { "contract_id": "mock_delivery_contract", "title": "Mock Delivery", ...
             "current_objective": { "text": "Collect 0/3 boxes at Mock Depot" }, ... }
```

```
"tracked": true, "revision": 2, "details_revision": 2, "pending": false,
"details": { ... "current_objective": { "text": "Deliver 3/3 boxes to Mock Outpost" }, ... }
```

## Events

The `events` part lists what happened "since the last frame". Each event is in one frame.
A client that needs events must look at every frame as it arrives.

In Rust, the `frames` receiver holds one frame, "The last frame received", so a reader on
a timer sees only the newest. For death and revive, use the `life` receiver: "The last
death or revive event, with a sequence number." (`docs/rust-crates.md`, lines 158 and
162) For other events, read the stream yourself with the generated client.

`telemetry_events` lists the events this server's connection saw, with the frame each was
in:

```
{ "id": 5, "kind": "game_event", "type": "GAME_EVENT_TYPE_ACTOR_DOWNED", "frame_sequence": 1028, ... },
{ "id": 6, "kind": "game_event", "type": "GAME_EVENT_TYPE_ACTOR_DEAD", "frame_sequence": 1032, ... },
```

## Values that mean something else than their name says

In a real game some readings need care: `speed` during quantum travel, `enabled` of a switch
that is off, `hydrogen_fuel` with the engines off, `radar_altitude` in space. The guide
`real-game` says what was sent and what an app does about it.

## The header

- `sequence` rises by 1 for each frame the game builds and "never resets while the game
  runs. A repeated value means the same frame was sent again." (`types.proto`, line 626) Use
  it to tell a new frame from a repeated one (guide `connection`, "A stale stream").
- `game_time_unix_ms`: "Server-synced game clock when the frame was built, in UTC
  milliseconds since the Unix epoch" (`types.proto`, line 628). It is the game's clock, not
  the PC's.

## Units

Read the schema's comment for each field before you show it: `sdk_describe`. Speed is in
metres per second, fuel is a fraction from 0 to 1, altitude is in metres. The field catalog
turns these into what the player expects: km/h and percent (guide `fields`).

## Try it against the fake game

- The flight, where altitude becomes absent: `telemetry_mock_start`, then `telemetry_fields`
  with `ids: ["alt"]` a few times.
- Every reading of the SDK, each with data: `frames: "all_readings"`. It is a test card, not
  a situation of the game.
- On foot, with no vehicle and with events: `frames: "on_foot"`, then `telemetry_frame` and
  `telemetry_events`.
- Frames of your own, to reach a case you need: `frames: "json"` with `frames_json`, in the
  shape `telemetry_frame` returns. Leave a part out, or set it to `null`, for absent.
