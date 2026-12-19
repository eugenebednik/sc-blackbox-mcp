# Rust crates

The SDK contains four Rust crates for the game telemetry service. They
are in `crates/`.

| Crate | Use it to |
|---|---|
| `sc-telemetry-client` | Connect to the game with the passphrase, stream frames, reconnect after a failure, and trigger game actions. |
| `sc-field-catalog` | Read a field value from a frame and format it for display: label, unit, limits and display rules. |
| `sc-telemetry-mock` | Test your client without the game: a fake telemetry server that can replay capture files and simulate failures. |
| `sc-telemetry-proto` | Use the message types and the gRPC client generated from the `.proto` schemas. The other crates use it. |

Most clients need `sc-telemetry-client` and `sc-field-catalog`, and
`sc-telemetry-mock` for their tests.

## Add the crates to your project

The crates are not on crates.io. Use them as git dependencies.

Pin the dependency to the tag of the SDK release that matches your game
version. The tag is `sc-` and the game version, for example `sc-5.0.0`
for Star Citizen Alpha 5.0.0. Use the same tag for all the SDK crates.
In your `Cargo.toml`:

```toml
[dependencies]
sc-telemetry-client = { git = "https://github.com/cig-oss/starcitizen-sdk", tag = "sc-5.0.0" }
sc-field-catalog = { git = "https://github.com/cig-oss/starcitizen-sdk", tag = "sc-5.0.0" }
tokio = { version = "1", features = ["macros", "rt-multi-thread", "time"] }

[dev-dependencies]
sc-telemetry-mock = { git = "https://github.com/cig-oss/starcitizen-sdk", tag = "sc-5.0.0" }
```

Prerequisites:

- Rust 1.88 or later.
- The Protocol Buffers compiler (`protoc`) on your `PATH`. The build
  script of `sc-telemetry-proto` runs it.

## Quick start

This program connects to the game and prints three field values once a
second for ten seconds. It is the example
`crates/sc-telemetry-client/examples/quickstart.rs`, without the
`--mock` option.

```rust
use std::time::Duration;

use sc_field_catalog::{field, format, Surface, NO_DATA};
use sc_telemetry_client::{stream, Passphrase};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The passphrase that the player copied from the game options.
    let pasted = std::env::args().nth(1).unwrap_or_default();

    // The task connects, streams frames and reconnects after a failure.
    let (senders, receivers) = stream::channels();
    let task = stream::spawn(
        stream::Dial {
            addr: "127.0.0.1:2942".to_owned(),
            passphrase: Passphrase::parse(&pasted)?,
            after_rejection: false,
            fast_until: None,
        },
        senders,
    );

    let mut tick = tokio::time::interval(Duration::from_secs(1));
    for _ in 0..10 {
        tick.tick().await;
        println!("status: {:?}", *receivers.status.borrow());
        if let Some(frame) = receivers.frames.borrow().as_ref() {
            for id in ["speed", "alt", "heart_rate"] {
                let def = field(id).expect("the id is in fields.toml");
                let text = def.read(frame).map_or(NO_DATA.to_owned(), |value| {
                    format(def, value, Surface::Title)
                });
                println!("  {:<8} {text}", def.label);
            }
        }
    }

    // Dropping the task doesn't stop it.
    task.abort();
    Ok(())
}
```

To run the example with no game, against the mock server:

```
cargo run -p sc-telemetry-client --example quickstart -- --mock
```

```
status: Connecting
status: Connected
  SPEED    —
  ALT      —
  HR       109 BPM
```

The mock sends only the heart rate, so the other fields show `—`.

To run it against the game, turn on the telemetry service (see
[Telemetry service](telemetry-service.md#turn-on-the-telemetry-service)),
load into the universe, and give the passphrase from **Options > Comms,
FOIP, VR & Head Tracking**:

```
cargo run -p sc-telemetry-client --example quickstart -- <passphrase>
```

## API reference

Each public item has a doc comment. To read them in a browser:

```
cargo doc --no-deps --open -p sc-telemetry-client -p sc-field-catalog -p sc-telemetry-mock
```

The sections below explain how the parts work together.

## sc-telemetry-client

### Passphrase

The game rejects every call that doesn't send the passphrase. The player
copies the passphrase from **Options > Comms, FOIP, VR & Head Tracking**
in the game. See
[Passphrase](telemetry-service.md#passphrase).

To check the text that the player pastes, use `Passphrase::parse`:

- It trims the whitespace at the start and at the end.
- It returns `Ok(None)` for empty text. A connection with no passphrase
  fails.
- It returns a `PassphraseError` for text longer than 128 characters
  (`PASSPHRASE_MAX`), or for text with a character that isn't printable
  ASCII.

The `Debug` output of a `Passphrase` doesn't show the passphrase. Don't
log or store the passphrase in clear text.

### Read the telemetry stream

`stream::spawn` starts a task that connects to the game, streams frames
and reconnects after a failure. Give it a `Dial` and the `Senders` from
`stream::channels()`. Read the results from the `Receivers`, which are
`tokio::sync::watch` receivers. Each receiver holds the last value. You
can clone `Receivers` to read them from more than one place.

| Receiver | Value |
|---|---|
| `frames` | The last frame received, or `None`. |
| `status` | The connection status. See the next table. |
| `channel` | The live `Link`, or `None` while there is no connection. Use it with `list_triggerable_actions` and `trigger_game_action`. |
| `actions` | The game actions that clients can trigger, or `None` before the game sends the list. |
| `life` | The last death or revive event, with a sequence number. |
| `contract` | The tracked contract. The receiver keeps the contract details between the frames that carry only the revision. |

| `ConnectionStatus` | Meaning |
|---|---|
| `Disconnected { last_error }` | No connection. `last_error` gives the reason of the last failure. It is `None` before the first attempt and after the game ends the stream normally. The task tries again after a delay. |
| `Connecting` | The task is connecting. |
| `Connected` | Frames arrive. |
| `Unauthenticated` | The game rejected the passphrase. The task stops trying. |
| `Stale` | Declared for clients that detect a stream with no frames. The task doesn't set it in this release. |

`Dial` has these fields:

| Field | Description |
|---|---|
| `addr` | The address of the service, for example `127.0.0.1:2942`. |
| `passphrase` | The passphrase from `Passphrase::parse`. |
| `after_rejection` | If `true`, the task waits one second before its first call. Set it when the game rejected the previous passphrase, because the game can refuse all calls for up to one second after wrong passphrases. |
| `fast_until` | Until this instant, the task retries sooner after a failure. `None` uses the usual retry delays. |

The `GameTask` that `spawn` returns controls the task:

- `abort()` stops the task. Dropping the `GameTask` doesn't stop it.
- `reconnect_now()` skips the current retry delay.
- `is_finished()` tells if the task has stopped.

When the game rejects the passphrase, a retry with the same passphrase
can only fail again. When the player gives a new passphrase, abort the
task and spawn a new one with `after_rejection: true`.

### Trigger game actions

```rust
use sc_telemetry_client::{list_triggerable_actions, trigger_game_action};

let link = receivers.channel.borrow().clone();
if let Some(link) = link {
    let actions = list_triggerable_actions(&link).await?;
    let status = trigger_game_action(&link, "v_toggle_landing_system", None).await?;
}
```

- The game must have `server.game.telemetry.trigger.actions.enabled`
  set to `1`. See
  [Trigger game actions](telemetry-service.md#trigger-game-actions).
- Trigger only an action that the game lists. The `actions` receiver
  holds the list, so you don't need to call `list_triggerable_actions`
  yourself.
- To hold an action, give `Some(milliseconds)`. Only actions with
  `holdable` set accept a hold. The game limits a hold to 10 seconds.
- The licence allows only actions that the player deliberately starts,
  for example with a button. Never trigger an action from telemetry
  alone. See section 4 of [LICENSE](../LICENSE).

### Errors

The functions of the crate return `ClientError`:

| Variant | Cause |
|---|---|
| `InvalidEndpoint` | The address isn't a valid endpoint. |
| `Connect` | Nothing answered at the address within `CONNECT_TIMEOUT` (5 seconds). The game might not run, or the telemetry service is off. |
| `Unauthenticated` | The passphrase is missing or wrong. Its message tells the player where to copy the passphrase. |
| `Rpc` | The call failed with another gRPC status. |
| `MalformedFrame` | A frame couldn't be decoded. The task drops the stream and connects again. |

## sc-field-catalog

`sc-field-catalog` contains the field definitions from
`crates/sc-field-catalog/fields.toml`. Use it instead of reading the
frame fields yourself: your tool then shows the same values as the
Telemetry Viewer and StarDeck.

- `field(id)` returns the definition of one field. `FIELDS` contains
  all the definitions.
- Each `FieldDef` has a stable `id`, a `label` of 8 characters or fewer,
  an optional `long_label` and `unit`, a `kind`, and `low` and `high`
  limits that give the warning, danger and critical values.
- `def.read(&frame)` returns the value, or `None` when the frame has no
  data for the field. A `None` doesn't mean zero. Show `NO_DATA` (`—`)
  for it.
- `format(def, value, surface)` applies the display rules of the field.

| `Surface` | Output |
|---|---|
| `Title` | Full text. A number shows its unit, except a scaled number such as `12.5k`. |
| `Touch` | The same text as `Title`. |
| `Key` | Compact text for a small display, such as a Stream Deck key, with no unit except `%`. Long words change to their short forms. |

The build of the crate fails if a field path in `fields.toml` doesn't
exist in the schemas. To change how a field shows its value, change
`fields.toml`. Don't format the value again in your own code.

## sc-telemetry-mock

`sc-telemetry-mock` starts a telemetry server on a free loopback port.
Your tests connect to it as they connect to the game.

```rust
use sc_telemetry_client::{stream, Passphrase};
use sc_telemetry_mock::{sample_frames, MockServer};

let mock = MockServer::builder()
    .frames(sample_frames(100))
    .passphrase("test-passphrase")
    .start()
    .await;

let (senders, receivers) = stream::channels();
let task = stream::spawn(
    stream::Dial {
        addr: mock.addr().to_string(),
        passphrase: Passphrase::parse("test-passphrase")?,
        after_rejection: false,
        fast_until: None,
    },
    senders,
);
```

- With `.passphrase(...)`, the mock refuses every call that doesn't send
  that passphrase. Without it, the mock accepts all calls.
- The server stops when you drop the `MockServer`.
- `.interval(...)` sets the time between frames. The default is 20 ms.
- `.actions(...)` sets the list that `ListTriggerableActions` returns.
  `.trigger_status(...)` and `.trigger_status_for(...)` set the result of
  `TriggerGameAction`.
- To test how your client recovers, the builder can simulate failures:
  `end_stream`, `abort`, `hang`, `freeze`, `corrupt_frames`,
  `fail_list_actions` and `fail_trigger`.
- `counters()` tells how many calls the mock received.

### Capture files

A capture file is a sequence of length-delimited
`TelemetryStreamResponse` messages. To replay one, use
`MockServer::builder().replay_file(path)`. To write and read capture
files, use the functions in `sc_telemetry_mock::capture`.

## sc-telemetry-proto

`sc-telemetry-proto` compiles the schemas in
`crates/sc-telemetry-proto/proto/` with `tonic`. The module
`sc_telemetry_proto::v1` contains the message types, such as
`TelemetryStreamResponse`, and the generated client
`game_telemetry_service_client::GameTelemetryServiceClient`.

You need it directly only to read frame fields that `sc-field-catalog`
doesn't cover, or to call the service without `sc-telemetry-client`.
In that case, send the passphrase yourself in the `authorization`
metadata of each call. See [Passphrase](telemetry-service.md#passphrase).

The `server` feature adds the generated server code. Only
`sc-telemetry-mock` needs it.

Read [SCHEMAS.md](../SCHEMAS.md) before you release a client. The
schemas can change in each game patch.
