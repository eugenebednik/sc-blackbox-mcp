---
title: Getting started
summary: Read this first. What this server is for, the words it uses, a first session against the fake game, and which guide to read next.
order: 10
---
# Getting started

This server helps you build apps and tools for Star Citizen on CIG's Star Citizen SDK. Today
the SDK has one API: game telemetry, the live data the game sends about the player's ship and
character. The server is a tool for developers. It is not for playing the game. It is
unofficial and independent of CIG.

"You" in these guides is the agent that calls this server's tools. "The person" is whoever you
work for.

If the person asked you to build an app, read `sdk_guide` with topic `building-apps` next.

## The words

- **Telemetry service**: a service inside the game on the player's PC. It is off until the
  player switches it on. It listens at `127.0.0.1:2942`.
- **Frame**: one message of the telemetry stream. The game sends about 20 a second.
- **Passphrase**: a secret text the game makes. Every call to the service must carry it.
- **Action**: something the game can be asked to do, such as lowering the landing gear. The
  game lists the actions it accepts.
- **Fake game** (mock): the SDK's own stand-in for the game. It speaks the same protocol and
  sends made-up data, so you can test with no game running. Nothing real happens in it.
- **Capture file**: a file of recorded frames that the fake game can replay.
- **Field catalog**: the SDK's list of 138 values with a name, a unit and display rules for
  each, so that every tool shows a value the same way.

## What this server gives you

1. The API, exactly. Do not guess names, numbers or types.
   - `sdk_reference_search`: find a message, field, enum value or call by any word.
   - `sdk_describe`: every field of a message, every value of an enum, every call.
   - `sdk_docs`: CIG's own documents and licence, unchanged, by heading.
   - `sdk_guide`: these guides.
2. A fake game to test against: `telemetry_mock_start`. It can fail in the ways a client must
   survive, and `telemetry_mock_status` shows what your client did to it.
3. A client of its own, so that you can look at what the service sends: `telemetry_connect`,
   then `telemetry_frame`, `telemetry_fields`, `telemetry_sample`, `telemetry_events`,
   `telemetry_contract`, `telemetry_actions`.
4. Capture files: `telemetry_capture_write_sample`, `telemetry_capture_record`,
   `telemetry_capture_inspect`, `telemetry_capture_frame`.
5. The numbers a client needs, read from the SDK's code: `telemetry_client_constants`.

## A first session

Call these in order. The answers below are copied from a run; the port is different each
time.

1. `telemetry_mock_start` with no arguments. It answers with the address and what it sends:

   ```
   "address": "127.0.0.1:63750",
   "frames_from": "the made-up scenario \"flight\", played 20 times in a row",
   "settings": { "frames": 1200, "interval_ms": 50, ... "actions_listed": 194 }
   ```

2. `telemetry_connect` with `target` set to `"mock"`:

   ```
   "status": "connected",
   "meaning": "The service answered: the channel is open and the list of actions was fetched. \"connected\" does not mean a frame arrived.",
   ```

3. `telemetry_fields` with `ids` set to `["speed", "alt", "h2_fuel", "gear"]`:

   ```
   "speed":   { "text": "0.0 km/h", "value": 0.0, "unit": "km/h", "raw": 0.0 },
   "alt":     { "text": "190 m", "value": 190.0, "unit": "m" },
   "h2_fuel": { "text": "97%", "value": 97.0, "unit": "%", "raw": 0.97 },
   "gear":    { "text": "DEPLOYED", "value": { "ordinal": 3, "name": "DEPLOYED" } }
   ```

   Two seconds later the made-up ship has left the atmosphere, and the same call answers:

   ```
   "speed": { "text": "792.0 km/h", "value": 792.0, "unit": "km/h", "raw": 220.0 },
   "alt":   { "text": "—", "no_data": true },
   ```

   The frame carries no altitude now. That is "no data", not zero. A client that shows 0
   here is wrong. The guide `frames` explains it.

4. `telemetry_disconnect`, then `telemetry_mock_stop`.

When a call fails, its answer has two parts: `error` says what happened and `next` says what
to do.

## Which guide to read

| You want to | Guide |
|---|---|
| Build an app for the person | `building-apps` |
| Know what an app may and may not do | `licence-checklist` |
| Get the passphrase into an app | `passphrase` |
| Connect, reconnect, and tell the player what is wrong | `connection` |
| Read a frame correctly | `frames` |
| Show a value the way CIG's tools do | `fields` |
| Send an action | `actions` |
| Test the app without the game | `testing` |
| Write the client in TypeScript, Go, Python or C# | `other-languages` |
| Show telemetry on a phone, tablet or second computer | `other-devices` |
| See how CIG's own two tools do all this | `cig-tools` |
| Pin to a game version | `versions` |
| Move this server to a new release of CIG's SDK | `updating-the-sdk` |
| Add another API to this server | `adding-an-api` |

## Rules that always apply

- The fake game is the default. A real game can be reached only when the person started this
  server with `--live`.
- **Who may switch on live mode, and when.** Live mode is two arguments in this server's
  entry in your agent's configuration: `--live` lets the server reach a real game, and
  `--live-actions` lets it send actions to one. The entry that the install writes has
  neither. Never switch on `--live` or `--live-actions` unless the person asked for exactly
  that. "Use my game" asks for `--live` only, not for `--live-actions`. Do not suggest
  `--live-actions`, and do not ask for `--live` before the app works against the fake game.
  The person may add either to the entry themselves at any time. A change to the entry
  takes effect when the agent is started again. This rule is written here only; other
  documents point here.
- Never ask the person for the game's passphrase, and never pass it to a tool. The person
  runs `sc-blackbox-mcp setup` once in a terminal: it finds the passphrase in the game's own
  profile, or lets them type it there, hidden. Only a made-up passphrase for the fake game
  may be a tool argument.
- An action reaches a real game only when the person started this server with
  `--live-actions` and then confirms that one action in a window on their own screen. You
  cannot confirm it. Never trigger an action because of telemetry alone.
- Telemetry and capture files of a real game are the player's own data. They stay on this
  computer.
