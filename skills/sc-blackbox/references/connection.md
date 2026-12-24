---
title: The life of a connection
summary: Read this before you write a client's connect and reconnect logic, or its status texts. The address, the timeouts, the retry schedule, every status with what to tell the player, and what a stale stream is.
order: 20
---
# The life of a connection

In Rust, the SDK's task does everything on this page: `stream::spawn` in the crate
`sc-telemetry-client`. In another language you write it yourself, with the same numbers.
`telemetry_client_constants` returns them, read from the SDK's code. The file names below
are in `crates/sc-telemetry-client/src/` of the SDK, release sc-5.0.4.

Everything here was seen against the fake game. The guide `real-game` says what a real game
did when its passphrase or its setting for other devices was changed.

## Where the service is

- The address is `127.0.0.1:2942`. The port can be changed in the game, from 1024 to 65535
  (SDK, `docs/telemetry-service.md`, line 61). By default the game accepts connections "from
  this computer only" (line 59).
- The service is off until the player sets **Game Telemetry** to **Yes** (line 9).
- The connection is plain gRPC. "The service requires a passphrase, but it doesn't encrypt
  the connection." (line 63) So a client uses no TLS, and must not offer `https://`.

## One session, step by step

This is the order of the SDK's task (`stream.rs`, lines 331 to 347):

1. **Connect.** Give up after 5 seconds: `CONNECT_TIMEOUT` (`conn.rs`, line 14).
2. **Ask for the list of actions**, `ListTriggerableActions`. A call that gets no answer is
   given up after 5 seconds: `RPC_TIMEOUT` (`rpc.rs`, line 20). This first call is also the
   one that shows whether the passphrase is right.
3. **Say "connected".** The task publishes the list and the channel first, then the status.
4. **Open the stream**, `TelemetryStream`, and read frames until it ends. The stream has no
   timeout. A message larger than 1 MiB is refused: `MAX_MESSAGE_BYTES` (`rpc.rs`, line 17).

"Connected" means the game answered. It does not mean a frame arrived: "never wait for a
frame, which a game on the main menu may not send" (`conn.rs`, line 23).

## After a failure: wait, then try again

| Try after a failure | Wait |
|---|---|
| 1st | 1 s |
| 2nd | 2 s |
| 3rd | 4 s |
| 4th | 8 s |
| 5th | 16 s |
| 6th and later | 30 s |

- The wait doubles from `BACKOFF_MIN` (1 s) up to `BACKOFF_MAX` (30 s), and each wait is
  made up to 20% longer or shorter at random: `BACKOFF_JITTER` (`backoff.rs`, lines 12, 15
  and 18).
- A session that lasted at least one second starts the count again (`stream.rs`, lines 212
  and 291 to 293).
- `reconnect_now()` skips the wait that is running and starts the count again (`stream.rs`,
  lines 300 to 303). Use it when the player presses a "try again" button.
- While the game is starting, a client can ask for quick tries: until the instant
  `fast_until`, no wait is longer than 2 seconds: `LAUNCH_RETRY_CAP` (`backoff.rs`, line 36).
  CIG's Stream Deck plugin does this for 180 seconds after it sees the game start.

What this means for the player: after they start the game, a waiting app can take up to
half a minute to notice. Show a countdown or a "try now" button.

## Every status, and what to tell the player

The five statuses are the SDK's `ConnectionStatus` (SDK, `docs/rust-crates.md`, lines 165 to
171).

| Status | What it means | What the client does | What to tell the player |
|---|---|---|---|
| `Connecting` | The task is connecting or waits for the list of actions. | Nothing. | "Connecting to the game." |
| `Connected` | The game answered and accepted the passphrase. | Reads frames. | Nothing, or the values. If no frame came yet: "Connected. Waiting for data." |
| `Disconnected` with no error | Before the first try, or the game ended the stream normally. | Tries again after the wait. | "The game closed the connection. Trying again in N s." |
| `Disconnected` with an error | The last session failed. The error text says why. | Tries again after the wait. | See the next table. |
| `Unauthenticated` | "The game rejected the passphrase. The task stops trying." | Stops. Gets a new passphrase (guide `passphrase`). | "The game refused the passphrase." |
| `Stale` | "Declared for clients that detect a stream with no frames. The task doesn't set it in this release." | See "A stale stream" below. | |

The errors behind `Disconnected` are the SDK's `ClientError` (`docs/rust-crates.md`, lines
220 to 226):

| Error | What happened | What to tell the player |
|---|---|---|
| `Connect` | "Nothing answered at the address within `CONNECT_TIMEOUT` (5 seconds). The game might not run, or the telemetry service is off." | "The game is not running, or its telemetry is off. In the game: Options > Comms, FOIP, VR & Head Tracking, Game Telemetry: Yes." |
| `Rpc` with `UNAVAILABLE` | The game has no passphrase yet, or it went away during a call. | "Lost the connection to the game. Trying again in N s." |
| `Rpc` with `RESOURCE_EXHAUSTED` | Too many wrong passphrases a moment ago. | Nothing: wait a second and try once. |
| `Rpc` with `DEADLINE_EXCEEDED` | No answer within 5 seconds. | "The game does not answer. Trying again in N s." |
| `MalformedFrame` | "A frame couldn't be decoded. The task drops the stream and connects again." | Nothing, unless it keeps happening. Then: "This app does not match your game version." |
| `InvalidEndpoint` | The address is not valid. Do not try again. | "The address is not valid." Say what a valid one looks like: `127.0.0.1:2942`. |

`telemetry_status` shows the status, the error kind, what it means and what to do, for this
server's own connection.

## A stale stream

A stale stream is one that is open but brings nothing new. There are two kinds:

- **No frame arrives.** The game can do this in its main menu.
- **The same frame arrives again and again.** The schema says of the header's `sequence`:
  "Increases by 1 for each built frame and never resets while the game runs. A repeated
  value means the same frame was sent again." (SDK, `types.proto`, line 626)

The SDK's task reports neither: its status stays `Connected`. A client watches for it
itself:

- Keep the time of the last frame whose `sequence` differs from the one before.
- When that is too long ago, keep the last values on screen, mark them as old, and say so:
  "No new data for 5 s. These are the last values the game sent."
- Do not count a still frame as stale in the menus or on a loading screen. There it is
  expected.

CIG's Stream Deck plugin does exactly this: 5 seconds of the same `sequence`
(`STALE_AFTER`), and only while the frame's `game` part says in game with no menu open
(<https://github.com/cig-oss/sc-stardeck-plugin>, release v1.0.1,
`crates/sc-streamdeck/src/stale.rs`, lines 13, 51 to 60 and 111 to 116).

This server marks its own connection with `frames_stalled` when no frame came for 2
seconds.

## When the task ends, and when it does not

In Rust: "`abort()` stops the task. Dropping the `GameTask` doesn't stop it."
(`docs/rust-crates.md`, line 184) After an abort, the receivers keep the last values they
held. Do not read them as live.

After `Unauthenticated`, `reconnect_now()` does nothing. Abort the task and spawn a new one
with the new passphrase and `after_rejection: true` (`docs/rust-crates.md`, lines 188 to
190).

## Try it against the fake game

| To see | Do |
|---|---|
| The stream ends normally | `telemetry_mock_start` with `after_frames: "end_stream"` |
| The game breaks off | `after_frames: "abort"`; add `abort_code` for another status |
| An open stream that goes silent | `after_frames: "hang"` |
| The same frame again and again | The default: after its last frame the fake game repeats it |
| A frame that cannot be decoded | `corrupt_frames: [3]` |
| The list of actions fails or never answers | `list_actions: "fail"` or `"hang"` |
| Nothing listens | `telemetry_mock_stop`, then point your client at the old address |
| A refused passphrase | See the guide `passphrase` |

Then `telemetry_status` for this server's connection, or your own client's output for
yours. `telemetry_mock_status` counts the streams your client opened: a client that retries
too fast shows there.
