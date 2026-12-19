---
title: What CIG's own two tools do
summary: Read this when you design how an app gets the passphrase, what it does after a refusal or a lost connection, and how a button sends an action. It shows how CIG's Telemetry Viewer and its Stream Deck plugin do each, from their source, with file and line.
order: 90
---
# What CIG's own two tools do

CIG publishes two tools that use the telemetry service. Their source shows how CIG itself
handles the three hard parts of a client. Where your app has to choose, do what they do.

| Tool | What it is | Where its source is |
|---|---|---|
| **Telemetry Viewer** | A Windows desktop application that shows the live data. "The viewer is also a reference client." (SDK, `docs/telemetry-viewer.md`, lines 3 to 8) | In the SDK, release sc-5.0.4, folder `tools/telemetry-viewer/`. Below, `V/` stands for that folder. |
| **StarDeck** | A plugin for the Stream Deck, a pad of keys with small displays | <https://github.com/cig-oss/sc-stardeck-plugin>, release v1.0.1. Below, `S/` stands for its folder `crates/sc-streamdeck/src/`. |

Both are also ready for players to use. When the person asks for what one of them does,
offer it before you build anything: the guide `building-apps`, under "CIG's own tools
first", says what each does and how a player gets it. This guide is about their source.

The quotes from `docs/telemetry-viewer.md` are from CIG's page about the viewer. This server
does not carry that page, so `sdk_docs` cannot show it. Read it in CIG's repository:
<https://github.com/cig-oss/starcitizen-sdk/blob/sc-5.0.4/docs/telemetry-viewer.md>. The
viewer's source is there too, in the folder
<https://github.com/cig-oss/starcitizen-sdk/tree/sc-5.0.4/tools/telemetry-viewer>.

Everything here was read in the source. Neither tool was run: both are for Windows, and
one needs a Stream Deck.

## Where each gets the passphrase

**StarDeck reads it from the game.**

- Reading it from the game's profile is on by default: `passphrase_from_game: true`
  (`S/settings.rs`, line 268).
- It finds the game's folder from the running game, or else from the usual install
  folders, and reads the row `GameTelemetryPassphrase` in the profile file
  `attributes.xml` (`S/game_install.rs`, lines 15 to 21 and 160 to 219). The guide
  `passphrase` has the path and the rules.
- A passphrase the player typed into the plugin's settings is used only when reading from
  the game is switched off or found nothing (`S/deck.rs`, lines 1780 to 1787).
- Its README says it "never writes the passphrase to the log" (`README.md`, lines 234 to
  235).

**The Telemetry Viewer asks the player.**

- The player pastes it into a field: "The field hides the passphrase. To see it, click
  Show." (SDK, `docs/telemetry-viewer.md`, lines 21 to 22)
- The viewer checks it before use: trims it, then only printable ASCII, then at most 128
  characters, with a message for each case (`V/src/passphrase.ts`, lines 19 to 32). The
  Rust side checks it again with the SDK's `Passphrase::parse` (`V/src-tauri/src/grpc.rs`,
  lines 24 to 30).
- "The viewer stores the passphrase with its other settings. To change the passphrase
  later, click Passphrase in the top bar. The viewer then reconnects with the new
  passphrase." (`docs/telemetry-viewer.md`, lines 24 to 26)
- "Never log the passphrase." (`V/src/passphrase.ts`, line 10)

## What each does after the game refuses the passphrase

**Both stop. Neither tries the same passphrase again.**

The Telemetry Viewer:

- "If the game rejects the passphrase, the viewer doesn't reconnect."
  (`docs/telemetry-viewer.md`, lines 28 to 29)
- It closes the connection, "so that no other call sends the rejected passphrase", and
  its comment says "never retry with the same one" (`V/src/stores/telemetry.ts`, lines 142
  to 156).
- It goes back to its first screen, shows "Wrong or missing passphrase. Copy it from
  Options > Comms, FOIP, VR & Head Tracking in the game.", and puts the cursor into the
  passphrase field (`V/src/launch.ts`, lines 141 to 149; `V/src/passphrase.ts`, line 14).
- Its next call waits until 1000 ms after the refusal: `AUTH_RETRY_DELAY_MS`
  (`V/src/constants.ts`, lines 11 to 12; `V/src/stores/telemetry.ts`, lines 132 to 133).

StarDeck:

- The SDK's task has stopped. The plugin writes the SDK's hint to its log (`S/deck.rs`,
  lines 1574 to 1577).
- If it reads the passphrase from the game and the game is still running, it looks in the
  profile at once, and again every 2 seconds: `PASSPHRASE_POLL` (`S/deck.rs`, lines 107
  and 1578 to 1580). It reads the file only when the file's modification time changed
  (lines 118 to 141), and only while the status is still "refused" (lines 1671 to 1687).
- A passphrase equal to the refused one changes nothing. Another one stops the task and
  starts a new one (`S/game.rs`, lines 75 to 81 and 105 to 112).
- The new task is told that the last one was refused, `after_rejection`, so the SDK waits
  one second before its first call (`S/game.rs`, lines 114 to 121).

Read together, these lines mean: after the player clicks Regenerate in the game, the
plugin finds the new passphrase by itself, and the player types nothing. This was read,
not seen running.

## What each does after a lost connection

The Telemetry Viewer:

- It has one stream and no retry loop. When the stream ends, the Rust side tells the page
  (`V/src-tauri/src/grpc.rs`, lines 114 to 182), and the page goes back to the first
  screen (`V/src/launch.ts`, lines 141 to 143). The player clicks Connect again.
- Started with `--connect`, it connects by itself at start-up, with the stored passphrase
  (`docs/telemetry-viewer.md`, lines 36 to 44).

StarDeck:

- The SDK's task tries again by itself, on the SDK's schedule (guide `connection`). The
  plugin starts that task when the first key appears (`S/deck.rs`, lines 863 to 865).
- When it sees the game start, it asks for quick tries for 180 seconds, `LAUNCH_WINDOW`,
  and reads the passphrase again (`S/deck.rs`, lines 106 and 1641 to 1669).
- It writes each change to its log in plain words: "connected to the game at ...",
  "disconnected: ..." once for each different error, "the game closed the telemetry
  stream" (`S/deck.rs`, lines 1583 to 1616).
- It watches for a stale stream itself: 5 seconds of frames with the same `sequence`
  while the game is in play, `STALE_AFTER` (`S/stale.rs`, lines 13 and 111 to 116). Its
  log then says "telemetry frames stopped changing; the game may be at the main menu"
  (`S/deck.rs`, line 1599).

## How one press becomes one action, and nothing else does

StarDeck:

- The whole plugin calls the SDK's `trigger_game_action` in one place: the function
  `call` (`S/keys/trigger.rs`, lines 585 to 593). The way there starts at a key press:
  `on_key_down` (`S/deck.rs`, line 1218), then `press_key`, `press` and `press_for`
  (`S/keys/trigger.rs`, lines 263 to 356).
- Its README says: "It sends a game action only when you press a key or turn a dial. A
  key that changes on its own changes only its picture, and never sends an action."
  (`README.md`, lines 232 to 233)
- A press while the game is not connected sends nothing and starts no connection
  (`S/deck.rs`, lines 1273 to 1279).
- A second press of the same action while its call is still running, or within 200 ms of
  it, shares that one call: `DEFAULT_WINDOW` (`S/keys/trigger.rs`, lines 28 and 467 to
  481). The window is never longer than 2 seconds: `MAX_WINDOW` (line 30).
- A call that gets no answer is given up after 3 seconds: `RPC_TIMEOUT` (line 36).
- After the answer, the key shows the result and that is all: the "OK" mark for `OK`,
  nothing for `RATE_LIMITED`, the "alert" mark for everything else (lines 180 to 189). No
  status makes the plugin send again.
- An action marked destructive needs the key held for 1.5 seconds before anything is
  sent: `HOLD_DURATION` (lines 39 and 315 to 356). Letting go earlier cancels it (lines
  358 to 371). Four actions are marked so, with `hold_to_confirm = true`, in the plugin's
  file `assets.toml`: `v_eject`, `v_emergency_exit`, `v_self_destruct` and
  `v_jettison_volatile_cargo`.
- A hold "as long as the key is down" is measured from key down to key up, kept between
  50 and 10,000 ms, and sent as one call when the key is released (`S/deck.rs`, lines 907
  to 915). For an action that cannot be held, the press is a normal one (lines 1292 to
  1296).

The Telemetry Viewer:

- Its list of actions comes from the game, when it connects and when the player clicks
  Refresh (`V/src/actions/actions.ts`, lines 437 to 472).
- One click on an action's Trigger button makes one call: "Triggers one press of an
  action. A non-OK game status is a result, not an error." (`V/src-tauri/src/grpc.rs`,
  lines 204 to 219) It never sends a hold (line 213).
- The button is disabled during the call and for 900 ms after it: `RESULT_HOLD_MS`,
  "Comfortably past the server's ~200ms debounce, so a rested button also means 'safe to
  fire again'" (`V/src/actions/actions.ts`, lines 41 to 44 and 224 to 263).
- The button shows the status as a word (lines 27 to 38):

  | Status | Word |
  |---|---|
  | `OK` | Triggered |
  | `RATE_LIMITED` | Too fast |
  | `MAP_INACTIVE` | Not available |
  | `UNKNOWN_ACTION` | Not allowed |
  | `FAILED` | Failed |
  | `HOLD_NOT_ALLOWED` | Hold not allowed |
  | `FILTERED` | Blocked |
  | `UNSPECIFIED` | Unknown |

## What to take from them

1. Read the passphrase from the game's profile, as StarDeck does. A typed field is the
   fall-back.
2. Check a passphrase before sending it, and say which rule it breaks.
3. After a refusal, stop. Look for a new passphrase; wait one second before the next call.
4. After a lost connection, try again by itself, and say in plain words what is going on.
5. Take the list of actions from the game each time you connect.
6. One press, one call. Keep the same action from being sent twice within 200 ms. Never
   send again by yourself.
7. Show the status of each press as a word the player understands.
8. Make an action that cannot be undone need a held key.
