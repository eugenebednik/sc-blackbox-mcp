# Using SC Blackbox

You use SC Blackbox through your agent: the AI coding assistant you type your requests
into. You say what you want in plain words. The agent decides which of the server's tools
to call, and tells you what came back. A tool is one thing the server can do for the agent;
[tools.md](tools.md) lists all 28.

If the program is not installed yet, start with [install.md](install.md).

Three words come up all the time:

- **Telemetry** is the live data the game sends about your ship and your character: speed,
  fuel, shields and so on. The game sends it as frames, about 20 a second.
- **The fake game** is a stand-in for the game that the server starts on your computer. It
  speaks the game's telemetry protocol and sends made-up data: a ship named "Mock Runner"
  that takes off and flies. In the tools it is called the mock.
- **The passphrase** is a secret text the game makes. A program must send it with every
  call to read your telemetry.

Everything up to [Your own game](#your-own-game) needs no game, no account and no
passphrase.

The answers on this page were copied from real calls to the server, made on macOS on
2026-12-18 with version 0.1.0. Some are newer, such as those with 194 actions: they are from
version 0.4.0, on 2026-12-23. They are laid out for reading, and `...` stands where a part
was left out. The calls were made directly, not through an agent, so no agent's own words
are shown: your agent asks and answers in its own way.

## Build me an app

Say what the app should do, for example:

> Build me an app that shows my ship's speed, fuel and shields on my phone.

This is what the agent then does. The steps come from the guide
[building-apps](../guides/general/building-apps.md), which the server gives it.

1. It asks you what only you know, one question at a time: what the app should show or do,
   on which device, whether it is only for you or for others too, and what it shall be
   called. The name must not contain "Star Citizen". If the app is to press controls in the
   game, it asks whether you really want that.
2. It looks up the values you named and reads the list back to you.
3. It writes the app and tests it against the fake game, also for the ways the game can
   fail.
4. It hands the app over with one command that starts it, and a README that says what the
   app does and what it sends where.
5. Only then, with you at your gaming PC, you try the app with the game.

The agent never asks for your game's passphrase. An app finds it by itself, in the game's
own files on your PC.

### The example: your ship's instruments on your phone

[`examples/phone-dashboard`](../examples/phone-dashboard) is such an app, finished. A small
program runs on the PC you play on and serves one page. Your phone opens the page in its
browser, on your home network. The page only shows values.

<img src="../examples/phone-dashboard/screenshots/01-pair.png" width="230" alt="The page asks for the pairing code from the program's window"> <img src="../examples/phone-dashboard/screenshots/03-flight.png" width="230" alt="The instruments: speed, fuel, shields, hull, quantum drive, power, warnings and the place"> <img src="../examples/phone-dashboard/screenshots/08-warnings.png" width="230" alt="The same page with low fuel, weak shields and two warnings">

To try it with the fake game you need two things besides SC Blackbox. One is Node.js
22.18 or newer, the program that runs the app: `node --version` prints yours, and
<https://nodejs.org> has the installer. The other is this repository on your computer:
download it from <https://github.com/eugenebednik/sc-blackbox-mcp> and unpack it.

1. Start the fake game. In a terminal, type:

   ```
   sc-blackbox-mcp mock --passphrase test-passphrase
   ```

   It answers, and keeps running:

   ```
   Fake game listening at 127.0.0.1:50601
     Frames: 1200 frames of a made-up flight, one every 50 ms. Every name and number is made up.
     Passphrase: demanded (the one you gave).
     Point your client at that address. Press Ctrl-C to stop.
   ```

   The number after the colon is different every time. The passphrase here is made up, so
   it may be seen.

2. Open a second terminal and go to the example's folder inside the repository. Fetch the
   packages the app uses:

   ```
   cd examples/phone-dashboard
   npm install --omit=dev
   ```

   It worked if one line starts with `added 34 packages`. Lines that start with `npm warn`
   may follow. They need nothing from you.

3. Start the app, with the address your fake game printed:

   ```
   node src/server.ts --mock 127.0.0.1:50601 --passphrase test-passphrase --host 127.0.0.1
   ```

   The app says what it will do and what it will send where, and ends with
   `Press Enter to start, or Ctrl-C to stop.` Press Enter. It goes on:

   ```
   Serving the page at http://127.0.0.1:8472

   Open http://127.0.0.1:8472 in a browser on this PC and type this code: 990 990

   Leave this window open while you play. Press Ctrl-C to stop.

   [15:30:46] Connected to the fake game.
   ```

4. Open that address in a browser on the same computer and type the code. Your code is a
   different one. It worked if you see a large speed that changes, and the app's window adds
   a line such as:

   ```
   [15:30:48] Paired a device at 127.0.0.1. Devices paired: 1.
   ```

5. Stop both programs with Ctrl-C. The app says `Stopped. Nothing is served any more.` The
   fake game says what it saw:

   ```
   Stopped. Streams opened: 1, frames sent: 103, actions triggered: 0, calls refused for the passphrase: 0.
   ```

These steps were run on a Mac. There, npm took the packages from its own store on that
Mac, not from the internet, and a script fetched the page and sent the code in a browser's
place.

To use the app with your own game and your phone, follow
[the example's README](../examples/phone-dashboard/README.md). In short: switch telemetry
on in the game, type `node src/server.ts` on the gaming PC, read what it says, press Enter,
and point your phone's camera at the picture it draws. That part was not tried: there was
no game and no phone where this page was written.

Before you put telemetry on a phone, know what CIG's licence says: "Keep telemetry on the
player’s device and connected local peripherals unless the documentation expressly permits
a specific transfer and the player enables it." No document says whether CIG counts a phone
on the home network as a "connected local peripheral". So the example stays on your home
network, sends nothing through the internet, and starts only after you have read what it
sends where and pressed Enter. The guide
[other-devices](../guides/telemetry/other-devices.md) has the whole of it.

## Single tasks

Each task below has a request you can say as it stands, the tools the agent calls for it,
and what comes back.

### Look something up in the API

The API is the set of messages, fields and calls through which a program talks to the game.

> Which field says whether the landing gear is down, and which values can it have?

The agent calls `sdk_reference_search` with the words "landing gear" and gets two fields.
The first:

```json
{
  "query": "landing gear",
  "total": 2,
  "shown": 2,
  "results": [
    {
      "api": "telemetry",
      "kind": "field",
      "name": "VehicleFlightState.gear",
      "is": "optional VehicleComponentDeploymentState",
      "comment": "Landing gear deployment state"
    },
    ...
  ],
  "next": "Call sdk_describe with a name for its full definition."
}
```

Then it calls `sdk_describe` with the name of that type, `VehicleComponentDeploymentState`:

```json
{
  "api": "telemetry",
  "kind": "enum",
  "name": "VehicleComponentDeploymentState",
  "full_name": "sc.game.telemetry.v1.VehicleComponentDeploymentState",
  "file": "sc/game/telemetry/v1/types.proto",
  "comment": "Deployment state of a mechanical vehicle component (gear, VTOL, etc.)",
  "values": [
    {"number": 0, "name": "VEHICLE_COMPONENT_DEPLOYMENT_STATE_UNSPECIFIED"},
    {"number": 1, "name": "VEHICLE_COMPONENT_DEPLOYMENT_STATE_RETRACTED"},
    {"number": 2, "name": "VEHICLE_COMPONENT_DEPLOYMENT_STATE_DEPLOYING"},
    {"number": 3, "name": "VEHICLE_COMPONENT_DEPLOYMENT_STATE_DEPLOYED"},
    {"number": 4, "name": "VEHICLE_COMPONENT_DEPLOYMENT_STATE_RETRACTING"}
  ],
  "used_in": [
    "VehicleFlightState.gear", "VehicleFlightState.vtol", "VehicleFlightState.transformation"
  ]
}
```

These names and numbers come from CIG's schema files for SDK release sc-5.0.4. They can
change with a game patch, which is why the agent looks them up and does not rely on what it
remembers.

### Start the fake game and connect your own app

> Start the fake game with the passphrase "test-passphrase". I want to point my own app at
> it.

The agent calls `telemetry_mock_start`. The answer says where the fake game listens:

```json
{
  "running": true,
  "address": "127.0.0.1:50577",
  ...
  "frames_from": "the made-up scenario \"flight\", played 20 times in a row",
  ...
  "next": "Call telemetry_connect with target \"mock\" to read it with this server's tools. Your own client can connect to the address directly. It is a fake: every name and number in its frames is made up. To see every reading of the SDK with data, use frames \"all_readings\"."
}
```

Give your app that address in place of the game's `127.0.0.1:2942`. Here the app was this
project's TypeScript example, run for two seconds in the folder `examples/typescript`:

```
node src/main.ts --mock 127.0.0.1:50577 --passphrase test-passphrase --seconds 2
```

```
Schemas: CIG's SDK release sc-5.0.4, loaded from sdk/sc-5.0.4/
status: connecting to the fake game
actions: 194 can be triggered, 7 of them can be held (foip_pushtotalk, foip_pushtotalk_proximity, foip_viewownplayer, v_ifcs_speed_limiter_down, v_ifcs_speed_limiter_up, v_invoke_ping, v_scanning_trigger_scan)
  v_lights  [lights_controller]
  v_lights_off  [lights_controller]
  v_lights_on  [lights_controller]
  mobiglas  [player]
  toggleEquipHelmet  [player]
  ... and 189 more
status: connected
event: GAME_EVENT_TYPE_ACTOR_SPAWN (frame 1000)
event: GAME_EVENT_TYPE_ACTOR_ENTER_SEAT (frame 1002)
frame 1019 | speed 237.6 km/h | altitude 22262 m | hydrogen fuel 96 % | quantum drive QUANTUM_TRAVEL_STATE_IDLE | at Mock Spaceport
status: stopped
Received 40 frames.
```

Then ask whether your app really connected:

> What did the fake game see?

The agent calls `telemetry_mock_status`. One stream was opened, the list of actions was
asked for once, and 40 frames went out:

```json
{
  "running": true,
  "address": "127.0.0.1:50577",
  ...
  "counters": {
    "stream_opens": 1,
    "frames_sent": 40,
    "frames_corrupted": 0,
    "rejected_calls": 0,
    "list_actions_calls": 1,
    "last_list_actions_call_ms_ago": 1980,
    "trigger_calls": 0,
    "last_triggers": []
  }
}
```

The fake game stops when the agent calls `telemetry_mock_stop`, or when your agent's session
ends. To run a fake game without any agent, see
[Commands without an agent](#commands-without-an-agent).

### Watch values change

> Connect to the fake game and watch speed and altitude for two and a half seconds.

The agent calls `telemetry_connect`, then `telemetry_sample`:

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

From 1.75 seconds on, the made-up frames carry no altitude. The answer then says "—", not
zero. Your app must keep the two apart in the same way.

### Make the fake game fail in each way

> Make the fake game drop the connection with an error, and tell me what my app should show
> then.

The agent changes the running fake game with `telemetry_mock_reconfigure` and reads the
result with `telemetry_status`. Each way a game can fail has a setting:

| What goes wrong | The setting | What `telemetry_status` said |
|---|---|---|
| The stream ends normally | `after_frames` set to `end_stream` | `disconnected`, "The stream ended cleanly" |
| The stream breaks with an error | `after_frames` set to `abort` | `disconnected`, error kind `rpc:UNAVAILABLE` |
| The game stays connected and goes silent | `after_frames` set to `hang` | `connected`, with `frames_stalled` true after 2 seconds |
| A frame arrives damaged | `corrupt_frames` set to `[3]` | `disconnected`, error kind `malformed_frame` |
| The list of actions cannot be fetched | `list_actions` set to `fail` | `disconnected`, error kind `rpc:UNAVAILABLE` |
| The game closes | `telemetry_mock_stop` | `disconnected`, error kind `connect` |
| The passphrase is wrong | see [the passphrase](#test-how-your-app-handles-the-passphrase) | `unauthenticated` |
| An action is refused | `trigger_status_for` with a status such as `RATE_LIMITED` | the action's answer carries that status |

For example, after a damaged frame:

```json
{
  "connected_to": "mock",
  ...
  "status": "disconnected",
  "last_error": "malformed telemetry frame, stream abandoned: failed to decode Protobuf message: invalid varint",
  "error_kind": "malformed_frame",
  "meaning": "A frame did not decode, so the SDK client dropped the stream. It reconnects by itself. The SDK's task redials by itself, with a backoff from 1 to 30 seconds.",
  "next": "The fake game was told to corrupt this frame (corrupt_frames). The SDK client drops the stream and reconnects, which is what you see. Change it with telemetry_mock_reconfigure.",
  ...
}
```

The guide [testing](../guides/telemetry/testing.md) says what an app should show in each
case.

### Record a capture and replay it

A capture is a file of recorded frames. The fake game can replay it, so that a test sees
the same flight every time.

> Record 40 frames of the fake game into captures/recorded.bin in my project. Then replay
> that file.

The agent calls `telemetry_capture_record` with the full path of the file:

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

Then it stops the fake game and starts a new one with `telemetry_mock_start`, with `frames`
set to `capture` and `capture_path` set to the file. The new fake game says what it plays:

```json
{
  "running": true,
  "address": "127.0.0.1:50050",
  ...
  "frames_from": "the capture file /home/me/app/captures/recorded.bin (40 frames)",
  ...
}
```

`telemetry_capture_inspect` says what is in a capture file without replaying it. A capture
of made-up frames is safe to keep in your project. A capture of your own game holds your own
data: see [Your own game](#your-own-game).

### Test how your app handles the passphrase

> Start the fake game with a passphrase and connect with a wrong one. Then connect with the
> right one and change the passphrase while connected.

Every passphrase in this task is made up. Your game's real passphrase never goes into a
request or a tool call.

With a wrong passphrase, `telemetry_connect` answers:

```json
{
  "connected_to": "mock",
  ...
  "status": "unauthenticated",
  "meaning": "The fake game refused the passphrase: it is wrong.",
  ...
  "passphrase": "sent: the one you passed",
  ...
}
```

When the passphrase changes while a client is connected, as when you click Regenerate in
the game, the agent calls `telemetry_mock_reconfigure` with a new `passphrase`, and
`telemetry_status` then says:

```json
{
  "connected_to": "mock",
  ...
  "status": "unauthenticated",
  "meaning": "The fake game refused the passphrase after it had accepted it: the passphrase was changed (in the game: the player made a new one). Open streams end this way.",
  ...
}
```

To test the check your app makes on a passphrase before it sends it, the agent calls
`telemetry_passphrase_check` with a made-up text. For one of 129 characters:

```json
{
  "result": "too_long",
  "meaning": "Passphrase::parse refuses it: it is longer than 128 characters after trimming; the game refuses a longer one.",
  ...
  "rule": "Trimmed; then only printable ASCII (0x20 to 0x7E) and at most 128 bytes.",
  ...
}
```

### Trigger an action against the fake game

An action is something the game can be asked to do, such as moving the landing gear.

> Which actions have to do with landing? Trigger the one for the landing gear against the
> fake game.

The agent calls `telemetry_actions` with the query "landing":

```json
{
  "from": "mock",
  ...
  "total": 194,
  "matching": 3,
  ...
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
  ...
}
```

Then `telemetry_trigger_action` with that name:

```json
{
  "sent_to": "mock",
  "action_name": "v_toggle_landing_system",
  ...
  "status": "OK",
  ...
  "meaning": "The game fired the action.",
  ...
}
```

Nothing happens anywhere: the fake game counts the call and answers with the status it was
told to give. `telemetry_mock_status` lists the call, so you can check that your app sent
exactly one action for one press. Sending an action to your own game is another matter: see
[Actions, and the window that asks you](#actions-and-the-window-that-asks-you).

### Write a client in another language

CIG's SDK has a ready-made client for Rust only. For any other language the client is
written from the two schema files.

> Write me a telemetry client in Go, and test it against the fake game.

The agent reads the guide [other-languages](../guides/telemetry/other-languages.md), takes
every timeout and wait from `telemetry_client_constants`, the definitions from
`sdk_describe`, and tests the client against the fake game as in the tasks above.

[`examples/typescript`](../examples/typescript) is a finished client in TypeScript: it is
the app in "Start the fake game and connect your own app" above. No client in Go, Python or
C# was built for this project.

## Your own game

Up to here nothing touched your game. This part is for when you want your agent to look at
what your own game really sends, for example to find out why your app shows a wrong value.

You do not need it to use an app you built. An app reads the game by itself, on your PC,
and has nothing to do with this.

Nothing in this part was tried with a real game: there was none where this page was
written. What is shown comes from runs with a fake game in the game's place.

### What it means for your data

Whatever your agent reads through this server becomes part of its conversation. If the
agent's model runs in a cloud, your telemetry leaves your PC that way. CIG's licence says:
"Keep telemetry on the player’s device and connected local peripherals unless the
documentation expressly permits a specific transfer and the player enables it." CIG has
been asked whether a developer may do this with their own telemetry, and has not answered
yet. Until then, reaching a real game is switched off, and only you can switch it on.
[live-mode.md](live-mode.md) has this in full. Read it first.

### 1. Switch telemetry on in the game

On the PC the game runs on, in the game:

1. Open **Options > Comms, FOIP, VR & Head Tracking** and scroll to the end of the list.
2. Set **Game Telemetry** to **Yes**. The game then makes a passphrase and saves it in your
   profile.
3. Leave **Local Services Access** on **Local Only**, and **Game Telemetry Actions** on
   **No**.

These steps are from CIG's document `docs/telemetry-service.md` in the SDK.

### 2. Run setup, once

Open a terminal yourself, on the PC the game runs on, and type:

```
sc-blackbox-mcp setup
```

Setup looks for the passphrase in the game's own profile. When it finds it, it asks one
question. Press Enter for yes:

```
sc-blackbox-mcp setup: give the server your game's telemetry passphrase

First it looks for the passphrase in the game's own profile on this computer.
  Found the passphrase in the game's profile (LIVE).
  Game folder: <the game's folder> (the game that is running).
  The server can read it there each time it connects. A new passphrase made in the game then needs no new setup, and this tool keeps no copy of it. It only reads the game's file and never writes to anything of the game.
  Use the game's own passphrase from now on? [Y/n]
  Yes: from now on the server reads the passphrase from the game's profile each time it connects.
  No passphrase was stored. The choice is kept in <the settings file> (the choice and the game's folder, never the passphrase).

Testing it against the game at 127.0.0.1:49527
  The game accepted the passphrase. It lists 194 actions.

Done. What to do next:
  In your MCP client's configuration, start the server with --live, so that it may connect to your game:
    sc-blackbox-mcp serve --live
  Without --live the server reaches only the fake game.
```

It worked if you see `The game accepted the passphrase.` The passphrase itself is never
shown, and the agent never sees it.

That run was made in a test on macOS, with a made-up game folder, a fake game in the
game's place and a stand-in for the settings file. The two names in angle brackets stand
for the test's temporary folders. The port is the fake game's.

When setup does not find the game, it says so and lets you paste the passphrase instead.
What you paste stays hidden, and it is kept in your system's key store: the Windows
Credential Manager, the macOS Keychain, or the Secret Service on Linux. The steps it prints
then:

```
Step 1 of 4: copy the passphrase in the game
  In Star Citizen, open Options > Comms, FOIP, VR & Head Tracking > Game Telemetry Passphrase.
  Copy the passphrase shown there. (The telemetry service is switched on in the same place.)

Step 2 of 4: paste it here
  What you paste stays hidden. Press Enter when done, or only Enter to stop.
  Passphrase:

Step 3 of 4: store it
  Stored in the macOS Keychain. It is not written to any file of this tool.

Step 4 of 4: test it
  Is the game running? Test the passphrase against 127.0.0.1:49532 now? [Y/n]
  The game accepted the passphrase. It lists 194 actions.
```

In that test a stand-in took the key store's place: nothing was written to a real key
store while this page was written.

At the question about the test, only Enter, `y` or `yes` sends the passphrase to the
address in the question. With any other answer nothing is sent, and also when you give no
answer and press Ctrl-D (on Windows, Ctrl-Z and Enter). If the address is not on this
computer, setup first says that the connection is not encrypted.

Two things can go wrong at the test:

- `Nothing answers at 127.0.0.1:2942: the game is not running, or its telemetry service is
  off.` Start the game, check step 1, then run `sc-blackbox-mcp doctor --game`.
- `The game refused the passphrase. It was stored, but it is not the one the game has now.`
  Copy it again in the game and run `sc-blackbox-mcp setup` once more.

### 3. Let the server reach the game

Your agent's configuration has an entry for `sc-blackbox`. It names the program and the
arguments the agent starts it with, which are none so far.
[Your agent's page](install.md#add-it-to-your-agent) says where the entry is. Where it
reads

```json
"args": []
```

write

```json
"args": ["--live"]
```

Where the entry is one command line, write `--live` after the program's path. Then start
your agent again.

If your game does not listen at the usual address, `127.0.0.1:2942`, and you named its
address in setup with `--game-address`, name it here too, in place of `HOST:PORT`. Setup
does not keep it:

```json
"args": ["--live", "--game-address", "HOST:PORT"]
```

If you installed SC Blackbox as a plugin of Claude Code or VS Code, its entry is in the
plugin's own files: you cannot add `--live` to it, and an update would write it again. Remove
the plugin, add the server by the steps on your agent's page, and change that entry. The part
"The same as a plugin" of the page says so too. If you installed it as an extension of Gemini
CLI, keep the extension and add an entry of your own with `--live`: the part "The same as an
extension" of [its page](agents/gemini-cli.md#the-same-as-an-extension) says how.

To see that it worked, ask:

> Is a real game switched on in SC Blackbox?

The agent calls `sdk_overview`, and the answer holds:

```json
{
  ...
  "switched_on": {
    "real_game": "on: the person started this server with --live, so telemetry_connect with target \"game\" works",
    "actions_against_a_real_game": "off: actions can be sent to the fake game only. For a real game the person must start the server with --live-actions as well"
  },
  ...
}
```

Now you can ask for your game:

> Connect to my game and tell me my speed and whether the landing gear is down.

The agent calls `telemetry_connect` with `target` set to `game`, then `telemetry_fields`.
The answer names its source and carries a reminder for the agent:

```json
{
  "from": "game",
  ...
  "fields": {
    "speed": {"text": "0.0 km/h", "value": 0.0, "unit": "km/h", "raw": 0.0},
    "gear": {"text": "DEPLOYED", "value": {"ordinal": 3, "name": "DEPLOYED"}}
  },
  ...
  "privacy": "This is the player's own data from their game. It stays on this computer: do not send it anywhere."
}
```

A capture of your game is written only where you ask for it, and says the same:

```json
{
  "path": "/home/me/app/captures/from-game.bin",
  "frames": 20,
  ...
  "recorded_from": "game",
  ...
  "privacy": "This file holds the player's own telemetry from their game. It stays on this PC: do not upload it, send it or commit it to a repository.",
  ...
}
```

### Actions, and the window that asks you

With `--live` alone, the agent can read your game and cannot send anything to it:

```json
{
  "error": "This server was started without --live-actions, so it never sends an action to a real game. Nothing was sent.",
  "next": "Test the action against the fake game: telemetry_disconnect, telemetry_mock_start, telemetry_connect with target \"mock\". To allow actions against the game, the person must start this server with --live and --live-actions; you cannot switch it on."
}
```

To allow actions, three things are needed, and all three are yours to do:

1. In the game, set **Game Telemetry Actions** to **Yes**.
2. In the agent's entry, write `"args": ["--live", "--live-actions"]`, and start the agent
   again.
3. For every single action, press **Confirm** in a window that the server puts on your
   screen. Its title is `sc-blackbox-mcp: send this action to your game?`, and it names the
   action:

   ```
   An assistant asks to send ONE action to your game:

       v_toggle_landing_system

   Pressed once.
   Game at 127.0.0.1:49568.

   Confirm sends this one action, once. Cancel sends nothing.
   No answer within 20 seconds counts as Cancel.
   ```

Cancel is the default button. One confirmation covers one action: the next action brings
a new window. There is no "always allow", and no setting, flag or environment variable of
the server that skips the window. The agent cannot press it through the server.

That promise is about the server's own switches. Many agents can also run programs on your
computer, and those programs run as you: such a program could press Confirm in your place,
or change how the agent starts the server. If your agent may run commands without asking
you first, do not start the server with `--live-actions`.

After Cancel the agent gets:

```json
{
  "error": "The person pressed Cancel in the confirmation window. Nothing was sent.",
  "next": "Do not send it again by yourself. Tell the person that nothing was sent, and ask whether they want it."
}
```

After no answer for 20 seconds:

```json
{
  "error": "Nobody answered the confirmation window within 20 seconds, which counts as Cancel. Nothing was sent.",
  "next": "Do not send it again by yourself. Tell the person that a window asked for their confirmation, and ask whether they want the action."
}
```

After Confirm, the action goes out once, and the answer ends with:

```json
{
  "sent_to": "game",
  "action_name": "v_toggle_landing_system",
  ...
  "status": "OK",
  ...
  "confirmed": "The person confirmed this one action in a window. The next action needs a new confirmation."
}
```

The window itself was never put on a screen while this page was written. Its text and the
three answers were printed in a test in which a stand-in answered in the window's place.
The address in the text is that test's fake game; yours is your game's. On Windows the
window is a system message box with OK and Cancel, where OK confirms. On Linux it is the
program `zenity`, and only a `zenity` at `/usr/bin/zenity` or `/bin/zenity` that belongs to
root: one anywhere else on your PATH is never used. Neither was tried.

On Linux the window also needs your desktop session, and an agent may start the server
without it. Then the action is refused, and the answer says that the server has no desktop
session and what to do: add `DISPLAY` (or `WAYLAND_DISPLAY` and `XDG_RUNTIME_DIR`) to the
`"env"` of the server's entry in your agent, with the values that
`echo $DISPLAY $WAYLAND_DISPLAY $XDG_RUNTIME_DIR` prints in a terminal on your desktop, and
start the agent again. `sc-blackbox-mcp doctor` on Linux says the same. The values can be
others after you sign in again: when they lead to no desktop session any more, the action is
refused too, and the answer says to set them anew. This was not tried: there was no Linux
computer where this page was written.

### Switch it all off again

1. Take `--live` and `--live-actions` out of the agent's entry, and start the agent again.
   The server then reaches only the fake game.
2. Remove what setup stored:

   ```
   sc-blackbox-mcp setup --forget
   ```

   ```
   The passphrase was removed from the macOS Keychain. The server cannot connect to your game until you run `sc-blackbox-mcp setup` again.
   ```

   If you had chosen the game's own profile, it says instead: `The server no longer reads
   the passphrase from the game's profile.`
3. In the game, set **Game Telemetry Actions** and **Game Telemetry** to **No**. To make
   the old passphrase worthless, click **Regenerate** next to **New Game Telemetry
   Passphrase**.

## Commands without an agent

The program has a few commands of its own. Type them in a terminal.

`sc-blackbox-mcp doctor` checks the install and changes nothing.
[install.md](install.md#macos) shows what it prints. It contacts no game and sends your
passphrase nowhere.

`sc-blackbox-mcp doctor --game` does the same and then asks your game whether it accepts
the passphrase. That sends the passphrase to the game, so it works only when its input and
output are a terminal, as in a terminal you opened yourself: started by a program, such as
your agent, it sends nothing and says so. A program that runs as you could still open a
terminal of its own and pass that check.
Once setup has run and the game is running, its lines about the game change. In the test
that made the setup run above, they read:

```
[ok]   Passphrase in use: the one from the game's own profile (LIVE).
[ok]   Game at 127.0.0.1:49527: accepted the passphrase from the game's own profile (LIVE). It lists 194 actions.

Result: the server works with the fake game. Your game accepts the passphrase. To use it, start the server with --live in your MCP client's configuration (`sc-blackbox-mcp serve --live`).
```

`sc-blackbox-mcp mock` runs the fake game until you press Ctrl-C, for an app you want to
try by hand:

```
Fake game listening at 127.0.0.1:49401
  Frames: 1200 frames of a made-up flight, one every 50 ms. Every name and number is made up.
  Passphrase: none, every call is accepted.
  Point your client at that address. Press Ctrl-C to stop.
```

It takes four options. `--passphrase TEXT` makes it demand a made-up passphrase.
`--frames NAME` plays another made-up scenario than the flight: `on_foot`, or
`all_readings`, where every reading has data and every state takes each of its values.
`--capture FILE` replays a capture file instead. A file on another computer is refused: copy
it to this one first. `--interval-ms N` sets the time between two frames; 50 is the game's
own pace.

`sc-blackbox-mcp setup` gives the server your game's passphrase, and
`sc-blackbox-mcp setup --forget` removes it again. Both are described under
[Your own game](#your-own-game).

`sc-blackbox-mcp skill FOLDER` writes the skill, the folder of instructions for your agent,
into the skills folder you name. Your agent's page has the line for your agent.

`sc-blackbox-mcp update` puts the newest release in the program's place, after checking
its checksum, and brings the skill up to date. It runs only as a command, never from the
server. It does not check who typed it, so an agent that may run commands can run it
without asking you. Either way, it only ever puts in place a newer release whose checksum
matched. [install.md](install.md#update) says what it does, step by step.

`sc-blackbox-mcp setup --version-check off` switches the daily version check off, and
`--version-check on` switches it on again. It asks nothing else, so it also works when
your agent runs it.

`sc-blackbox-mcp --help` lists the commands, and `sc-blackbox-mcp --version` prints the
version. When the daily check found a newer one, `--version` says so on a second line:

```
sc-blackbox-mcp 0.1.0
SC Blackbox 0.2.0 is out (you have 0.1.0). To update, run: sc-blackbox-mcp update
```

`sc-blackbox-mcp` with no command is how your agent starts the server. If you type it
yourself, it says so and waits:

```
sc-blackbox-mcp is running as an MCP server and waits for an MCP client (an AI coding
assistant's program) to talk to it. Nothing more will appear here.
You do not start it by hand: the MCP client starts it, once it is in the client's
configuration.
Press Ctrl-C to stop. To check this install, run: sc-blackbox-mcp doctor
```

## When something goes wrong

Find what you see in the left column.

| What you see | Why | What to do |
|---|---|---|
| `command not found: sc-blackbox-mcp`, or on Windows that the name is not recognized | Your terminal does not look into the folder the program is in. | The fix is at the step "See that it runs" in [install.md](install.md). |
| Your agent has no tools named `sdk_...` or `telemetry_...` | The agent loads a server's tools only when they are asked for, or it did not start the server. | Ask it: "Call sdk_overview from sc-blackbox." If it cannot, run `sc-blackbox-mcp doctor`. If it ends with "the server works with the fake game", the entry in the agent is the problem: go through your agent's page again, and start the agent again. |
| `There is no connection.` | The agent tried to read before it connected. | Ask it to start the fake game and connect. It calls `telemetry_mock_start`, then `telemetry_connect`. |
| `No fake game is running, so there is nothing to connect to.` | The fake game was stopped, or the agent's session is a new one. | Ask it to start the fake game again. A new fake game has a new address. |
| `There is no frame, because the connection is "disconnected".` | The connection was lost. | Ask "what is the status?". `telemetry_status` says why and what to do. |
| `Connecting to a game needs a real game, and this server was started without --live.` | You asked for your game, and live mode is off. | Use the fake game, or see [Your own game](#your-own-game). |
| `none sent: no passphrase is stored on this computer` | Live mode is on, and setup has not run. | Run `sc-blackbox-mcp setup` in a terminal of your own. |
| `The game's passphrase is never a tool argument. Nothing was sent.` | The agent tried to pass a passphrase for your game. | Nothing: it was refused. If the agent asks you for the passphrase, do not give it. Run `sc-blackbox-mcp setup` yourself. |
| `[FAIL] Game at ...: refused the passphrase` from `doctor --game` | The stored passphrase is not the one the game has now. | Run `sc-blackbox-mcp setup` again. |
| `Game at 127.0.0.1:2942: nothing answers.` from `doctor --game` | The game is not running, or its telemetry is off. | That is fine if you only use the fake game. Otherwise see [step 1](#1-switch-telemetry-on-in-the-game). |
| `The server stops at the problem marked [FAIL] above and does not try the next source.` from `doctor` | The text in the environment variable `SC_BLACKBOX_TELEMETRY_PASSPHRASE` cannot be a passphrase, or the settings file cannot be read. The server then does not go on to a passphrase it could still use. | Do what the line under `[FAIL]` says. |
| `[FAIL] Game: not asked. --game sends the passphrase to the game, so it needs a person at a terminal, and there is none here. Nothing was sent.` | `doctor --game` was started by a program, such as your agent. | Open a terminal yourself and type `sc-blackbox-mcp doctor --game` there. |
| `error: the following required arguments were not provided: --live` | The entry has `--live-actions` without `--live`. | Write both. |
| `An https:// address cannot be used: the game's telemetry service does not use encryption` | `--game-address` was given an `https://` address. | Write it as `host:port`, for example `127.0.0.1:2942`. |
| `This server was started without --live-actions, so it never sends an action to a real game. Nothing was sent.` | The agent tried an action against your game. | Test the action against the fake game, or see [Actions](#actions-and-the-window-that-asks-you). |
| `The confirmation window could not be shown` | The server has no screen to show it on. On Linux: the agent started the server without your desktop session, or with the values of an earlier one, or there is no `zenity` owned by root in `/usr/bin` or `/bin`. | Nothing was sent. Do what the rest of the answer says. Without a desktop session, or with an earlier one, set `DISPLAY` (or `WAYLAND_DISPLAY` and `XDG_RUNTIME_DIR`) in the `"env"` of the server's entry, as [Actions](#actions-and-the-window-that-asks-you) says. `sc-blackbox-mcp doctor` says what the window needs. |
| `... exists already. Nothing was written.` | A capture file of that name is there. | Ask for another name, or say that the file may be replaced. |
| `... exists and is not a capture, so it was not replaced. Nothing was written.` | The file at that path is not a capture. Only an empty file or an earlier capture is replaced. | Ask for another name. |
| `... is inside the game's folder ... Nothing was written.` | The agent tried to write a capture into the game's folder. | Ask for a path in your app's own folder, such as `/home/me/app/captures`. |
| `The path ... is not absolute. This server does not guess a folder.` | The agent gave a file name without its folder. | Tell it the folder. |
| `This command asks you a question and may ask you to type the passphrase, so it must run in a terminal window that you opened yourself.` | `setup` was started by a program, such as your agent. | Open a terminal yourself and type `sc-blackbox-mcp setup` there. |
| `SC Blackbox 0.2.0 is out (you have 0.1.0).`, from your agent, `--version` or `doctor` | A new version is out. | Run `sc-blackbox-mcp update`, then start your agent again. |
| `The download of ... does not match its checksum in SHA256SUMS. It was not used, and nothing was changed.` from `update` | What came is not the release's file. | Run `sc-blackbox-mcp update` again. If it says this once more, do not install that release, and open an issue. |
| `This program was built from source with cargo, so update leaves it alone.` | You built the program yourself. | Do the steps that `update` prints: `git pull`, then the `cargo install` line. |

To see what the server itself does, set the environment variable `SC_BLACKBOX_LOG` to
`debug` in the agent's entry. The server then writes log lines to its error output. Where
you read them depends on your agent. The passphrase is never written there.

If none of this helps, open an issue at
<https://github.com/eugenebednik/sc-blackbox-mcp/issues>. Say what you asked for, what came
back, and what `sc-blackbox-mcp doctor` prints. Never paste your passphrase or a capture of
your own game: the page is public.

## Questions

### Does it need the game?

No. A fresh install reaches only the fake game, and that is enough to build and test an
app. You need the game only to try the finished app with it.

### Does it send my data anywhere?

The program sends nothing about you or your game anywhere. It has no account and no
statistics. It talks to your agent on your computer, to the fake game on your computer,
and, only if you switched live mode on, to your game.

Its one connection to the internet is the daily version check: once a day at most, when
your agent starts it, it asks `https://blackbox.development.sc/latest.json` which version
is newest. The request names the program and its version, and nothing else. Like any
visit, it shows the site's host your IP address. `sc-blackbox-mcp setup --version-check
off` switches it off: [install.md](install.md#the-daily-version-check) says more.
`sc-blackbox-mcp update` reaches GitHub, and only when you type it.

Your agent is another matter. What it reads through the server becomes part of its
conversation, and an agent with a cloud model sends its conversation to that model. With
the fake game that is made-up data. With your own game it is your telemetry, which is why
that is off until you switch it on: [live-mode.md](live-mode.md).

### Can it play for me?

No. It is a tool for building apps, not for playing. It cannot send anything to your game
unless you switched that on, and then you must confirm every single action in a window.
CIG's licence forbids tools that automate gameplay, and this one has no way to do it.

### Is it official?

No.
This project is unofficial and independent. It is neither endorsed nor supported by Roberts Space Industries or Cloud Imperium Games.
It is built on CIG's public SDK, release sc-5.0.4, under the SDK's licence.

### Does it cost anything?

No. It is free, and CIG's licence requires that tools built on the SDK stay free.

### Which agents work?

Any agent that can start a local MCP server. MCP, the Model Context Protocol, is the way
an agent uses helper programs. [install.md](install.md#add-it-to-your-agent) has a page for
Claude Code, Claude Desktop, Codex, Cursor and Grok Build, GitHub Copilot in VS Code, in
Visual Studio and in a terminal, Google Antigravity, Gemini CLI, Windsurf (Devin Desktop),
Cline, Zed, goose, the JetBrains IDEs, Kiro and OpenCode, and one for any other agent. Each
page says what was tried with that agent and what was not.

### Which version of the game does it fit?

It carries the API of SDK release sc-5.0.4. The game's telemetry can change with a patch.
The guide [versions](../guides/general/versions.md) says how to tell, and what to do then.
