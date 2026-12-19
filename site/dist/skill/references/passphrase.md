---
title: The passphrase
summary: Read this before you write the part of an app that gets the passphrase. Its rules, the player's steps in the game, where the game keeps it, every refusal and what to tell the player, and a setup step that asks the player for nothing in the common case.
order: 10
---
# The passphrase

The passphrase is a secret text that the game makes. Every call to the telemetry service
must carry it. It is the only thing that keeps other programs and devices from reading the
player's telemetry, so an app treats it like a password.

Nothing in this guide was tried with a real game or on Windows. The fake game was used for
every refusal described here.

## The rules

| Rule | Where it comes from |
|---|---|
| "Up to 128 printable ASCII characters, with no space at either end." | SDK, `docs/telemetry-service.md`, line 56 |
| Before use: trim the text; empty after trimming means "no passphrase"; only bytes 0x20 to 0x7E; at most 128 bytes (`PASSPHRASE_MAX`). | SDK, `crates/sc-telemetry-client/src/auth.rs`, lines 17 and 46 to 58 |
| Every call sends it in a header, which gRPC (the protocol the service speaks) calls metadata: `authorization: Bearer <passphrase>`. "`Bearer ` is case-sensitive." | `docs/telemetry-service.md`, lines 88 to 94 |
| "Don't log or store the passphrase in clear text." | SDK, `docs/rust-crates.md`, lines 145 to 146 |

`telemetry_passphrase_check` applies the second rule to a made-up text and says which part
fails. Never give it a real passphrase.

## The player's steps in the game

From `docs/telemetry-service.md`, lines 18 to 31:

1. Open **Options > Comms, FOIP, VR & Head Tracking** and scroll to the end of the list.
2. Set **Game Telemetry** to **Yes**. "If Game Telemetry Passphrase is empty when you turn
   on Game Telemetry, the game makes a passphrase and saves it in your profile."
3. The **Game Telemetry Passphrase** button copies it.
4. **Regenerate**, next to **New Game Telemetry Passphrase**, replaces it. "Clients that
   use the old passphrase must then use the new one."

An app that reads the passphrase from the game's profile needs only step 2 from the player.

## Where the game keeps it

CIG's documents say only "saves it in your profile". CIG's own Stream Deck plugin reads it
from that profile, and its source shows where
(<https://github.com/cig-oss/sc-stardeck-plugin>, release v1.0.1, file
`crates/sc-streamdeck/src/game_install.rs`):

- **The file:** `<game folder>\USER\Client\<n>\Profiles\default\attributes.xml` (lines 63
  to 78). Folder names are matched without regard to case (lines 84 to 95). Of several
  `Client\<n>` folders, the file changed last comes first (line 80).
- **The row:** `<Attr name="GameTelemetryPassphrase" value="..."/>` (lines 21 and 114 to
  130). The value has its XML escapes undone, then goes through the rules above.
- **The game folder** is the one that holds `Bin64` and `USER`: two levels above the
  running game's program file (line 51). The programs are `StarCitizen.exe` and
  `StarCitizenDev.exe` (`game_process.rs`, line 3). Of several running, the one started
  last counts (lines 140 to 157).
- **With no game running**, the plugin tries the folders of a default install that exist
  (lines 15 to 19 and 190 to 201):
  `C:\Program Files\Roberts Space Industries\StarCitizen\LIVE`, `...\PTU`, `...\EPTU`.

Only read this file. An app never writes to anything of the game: "Do not ... change game
files or game state directly" (SDK, `LICENSE`, line 41).

The file's place is not in any document of CIG's, so look at it again after a game patch.
`telemetry_client_constants` returns all of this as data, under
`passphrase.in_the_games_profile`.

## A setup step for an app

One clear action at a time, and in the common case no action at all.

**1. Look in the game's profile, without asking.** First the running game's folder, then
the usual folders, then a folder the player named earlier. When a passphrase is there, use
it and say where it came from, never what it is:

```
Passphrase: read from the game's own profile file (LIVE).
```

**2. If none is found, say which of four things is the matter, and the one thing to do.**
The plugin tells the same four apart (`game_install.rs`, lines 42 to 47 and 183 to 187):

| What was found | Tell the player |
|---|---|
| No game folder | "The game was not found on this PC. Start the game, then start this app again." For a game in another place that stays closed, let the player name the folder once. |
| A game folder with no profile | "The game has no profile yet. Start the game and set Game Telemetry to Yes under Options > Comms, FOIP, VR & Head Tracking." |
| A profile with no passphrase | "Game Telemetry was never switched on. In the game, open Options > Comms, FOIP, VR & Head Tracking and set Game Telemetry to Yes." |
| A passphrase that breaks the rules | "The game's passphrase cannot be sent. In the game, click Regenerate next to New Game Telemetry Passphrase." |

**3. Only as the fall-back, let the player type it.** One field in the app's own window,
with hidden input, and the game's menu path beside it. Check the text with the rules before
you use it. Never take it from a command line: a command line can be seen by other programs
and stays in the history.

**4. Keep it nowhere, if you can.** An app that reads the game's file each time it connects
stores nothing. A typed passphrase belongs in the system's key store (on Windows, the
Credential Manager), never in a settings file, a log, an error text or the app's code.

The example `examples/phone-dashboard` does steps 1 to 3 in its file `src/passphrase.ts`.
The guide `building-apps`, under "Where the example's files are", says where you have it. This server does the same in its `setup` command, with one question
before it relies on the game's file.

## Every refusal, and what to tell the player

The status codes are from `docs/telemetry-service.md`, lines 98 to 106.

| What the client sees | What it means | What the app does | What it tells the player |
|---|---|---|---|
| `UNAUTHENTICATED` | "The passphrase is missing or wrong." | Stops calling. Looks for a new passphrase. | "The game refused the passphrase." Then what the app is doing about it. |
| `RESOURCE_EXHAUSTED` | "A client sent a burst of wrong passphrases. For up to one second after the burst, every call fails with this code, even a call with the right passphrase." | Waits one second, then tries once. | Nothing, if the next try works. |
| `UNAVAILABLE` | "The game doesn't have a passphrase yet." The same code also comes when the game goes away in the middle of a call. | Tries again with the usual waits (guide `connection`). | "The game's telemetry is not ready. Set Game Telemetry to Yes in the game." |
| No connection within 5 seconds | Nothing listens: the game is not running, or the service is off. | Tries again with the usual waits. | "The game is not running, or its telemetry is off." |

The SDK's own text for a refusal is `PASSPHRASE_HINT`: "Wrong or missing passphrase. Copy it
from Options > Comms, FOIP, VR & Head Tracking in the game." (`auth.rs`, lines 20 to 21) An
app that reads the game's file should not send the player to copy anything while the file
can still give the answer.

## When the player makes a new passphrase

"When the player clicks Regenerate, the game closes the open streams with
`UNAUTHENTICATED`. Your client must then get the new passphrase from the player. A retry
with the old passphrase fails again." (`docs/telemetry-service.md`, lines 104 to 106)

So after `UNAUTHENTICATED`:

1. **Stop.** Make no further call with that passphrase. The SDK's own task waits for ever
   at this point (`crates/sc-telemetry-client/src/stream.rs`, lines 269 to 276).
2. **Read the game's file again.** The plugin looks every 2 seconds, and reads the file
   only when its modification time changed (`crates/sc-streamdeck/src/deck.rs`, lines 107
   and 118 to 141).
3. **When the file holds another passphrase, wait one second, then try once.** The second
   is `AUTH_RETRY_GAP` (`stream.rs`, line 215). In Rust: abort the task and spawn a new one
   with `after_rejection: true` (`docs/rust-crates.md`, lines 179 and 188 to 190).
4. **If that is refused too, stop and tell the player.** Never try in a loop: each wrong
   try counts towards the one-second refusal.

## How this server gets the passphrase

You never see it. The person runs `sc-blackbox-mcp setup` once, in a terminal. The server
then takes the passphrase, in this order, from the environment variable
`SC_BLACKBOX_TELEMETRY_PASSPHRASE`, from the game's profile if the person chose that in
setup, or from the system's key store. No tool takes it as an argument, and no answer
contains it.

If the person offers to paste the passphrase into the conversation, say no, and ask them to
run `sc-blackbox-mcp setup`.

## Test it against the fake game

- A fake game that demands a passphrase: `telemetry_mock_start` with `passphrase` set to a
  made-up text such as `"test-passphrase"`.
- A wrong one: `telemetry_connect` with another `passphrase`. The status is
  `unauthenticated`, and `telemetry_frame` then fails after its wait.
- A new one in the middle of a stream: `telemetry_mock_reconfigure` with a new `passphrase`.
  The open stream ends, and `telemetry_status` says the passphrase was refused "after it
  had accepted it". `telemetry_reconnect_now` recovers, after the one-second wait.
- What the fake game counted: `telemetry_mock_status` shows `rejected_calls`.

The fake game has no one-second refusal of its own. To see how a client takes
`RESOURCE_EXHAUSTED`, end the stream with it: `after_frames: "abort"` and `abort_code:
"RESOURCE_EXHAUSTED"`.
