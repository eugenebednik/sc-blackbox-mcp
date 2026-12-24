# A small telemetry client in TypeScript

This example reads the game's telemetry from a program of your own, written in TypeScript
for Node. Telemetry is the live data the game sends about your ship and your character.

The example connects, prints a few values each second and lists the actions the game can
be asked to do. It triggers none of them. It is about 700 lines you can copy into your own
project: `src/telemetry-client.ts`.

This project is unofficial and independent. It is neither endorsed nor supported by Roberts
Space Industries or Cloud Imperium Games.

Tested against the fake game on macOS on 2026-12-18; not yet run on Windows or against a
real game.

## What you need

- **Node 22.18 or newer.** Node runs the TypeScript files as they are, so there is no build
  step. Type `node --version` to see what you have.
- **sc-blackbox-mcp**, for its fake game. The fake game is a stand-in that speaks the game's
  telemetry protocol and sends made-up data, so you can try a client with no game running.
  The README at the top of this repository says how to install it.

## Install the packages

In this folder, type:

```
npm install --omit=dev
```

It answers:

```
added 33 packages, and audited 34 packages in 570ms

3 packages are looking for funding
  run `npm fund` for details

found 0 vulnerabilities
```

Newer versions of npm add a warning that names an install script of `protobufjs`. You can
leave it: the script only compares version numbers, and the example does not need it.

The packages are `@grpc/grpc-js` and `@grpc/proto-loader`, which speak the protocol of the
telemetry service, and what those two need.

## Run it against the fake game

**1. Start the fake game.** In one terminal, type:

```
sc-blackbox-mcp mock --passphrase test-passphrase
```

It answers, and keeps running:

```
Fake game listening at 127.0.0.1:58970
  Frames: 1200 frames of a made-up flight, one every 50 ms. Every name and number is made up.
  Passphrase: demanded (the one you gave).
  Point your client at that address. Press Ctrl-C to stop.
```

The passphrase is the secret text every call to the telemetry service must carry. Here it
is made up, so it may be seen. The number after the colon is different each time.

**2. Start the example.** In a second terminal, in this folder, type the line below with
the address the fake game printed:

```
node src/main.ts --mock 127.0.0.1:58970 --passphrase test-passphrase --seconds 4
```

It answers:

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
frame 1039 | speed 765.7 km/h | altitude no data | hydrogen fuel 95 % | quantum drive QUANTUM_TRAVEL_STATE_IDLE | at Mock Spaceport
contract: "Mock Delivery", Collect 0/3 boxes at Mock Depot (0 of 2 done)
contract: "Mock Delivery", Deliver 3/3 boxes to Mock Outpost (1 of 2 done)
frame 1059 | speed no data | altitude no data | hydrogen fuel 93 % | quantum drive QUANTUM_TRAVEL_STATE_TRAVELING | at Mock Spaceport
contract: none tracked
event: GAME_EVENT_TYPE_ACTOR_SPAWN (frame 1060)
event: GAME_EVENT_TYPE_ACTOR_ENTER_SEAT (frame 1062)
status: stopped
Received 80 frames.
```

It worked if you see `status: connected` and lines that begin with `frame`. A frame is one
message of the stream: the game sends about twenty each second.

`altitude no data` is right: that frame carries no altitude, and the example says so
instead of printing zero. `speed no data` during quantum travel is right too: a real game
keeps sending the last speed from before the travel, so the example does not show it.

**3. See a refused passphrase.** Type the same line with a wrong passphrase:

```
node src/main.ts --mock 127.0.0.1:58970 --passphrase wrong --seconds 4
```

It answers, and stops:

```
Schemas: CIG's SDK release sc-5.0.4, loaded from sdk/sc-5.0.4/
status: connecting to the fake game
status: the fake game refused the passphrase
Give this program the passphrase you gave the fake game: --passphrase TEXT
```

Stop the fake game with Ctrl-C in its terminal when you are done.

## Use it with the real game

Do this on the computer the game runs on.

1. In the game, open Options > Comms, FOIP, VR & Head Tracking and set **Game Telemetry**
   to **Yes**. Leave **Local Services Access** on **Local Only**.
2. In this folder, type:

   ```
   node src/main.ts --game
   ```

3. The program asks for the passphrase. Copy it in the game from the same options page
   (**Game Telemetry Passphrase**), paste it into the terminal and press Enter. What you
   paste is not shown.

Paste the passphrase only into this program's own terminal. Do not paste it into a chat
with an AI assistant, and do not put it on a command line: `--passphrase` is refused
together with `--game` for that reason.

If you would rather not be asked, set the environment variable
`SC_BLACKBOX_TELEMETRY_PASSPHRASE` before you start the program.

If you changed the port in the game, add `--port` and the number. `--seconds 0` runs until
you press Ctrl-C.

## What it sends where

- With `--game` the program talks only to the game on this computer, at `127.0.0.1:2942`.
  It sends the passphrase to that address and to nowhere else.
- With `--mock` it talks only to the address you give it, and that address must be on
  this computer. It refuses the game's own port, 2942. It never reads the real passphrase
  in this mode, so the real one cannot reach a fake game.
- It sends nothing to the internet. It writes no file. It never prints or logs a
  passphrase.
- It only reads. It contains no code that triggers an action in the game.

## What the client does for you

CIG's documents say what a client of the telemetry service must do. `src/telemetry-client.ts`
does it, with the same numbers as CIG's own client for Rust. Each number has a comment with
the file and line of the SDK it comes from.

- It sends the passphrase with every call, as `authorization: Bearer <passphrase>`.
- It gives up on connecting, and on a call that gets no answer, after 5 seconds.
- After a lost connection it waits and tries again: 1 second, then 2, 4, 8, 16, and from
  then on 30, each time a little more or less. A connection that held for a second starts
  the count again.
- After a refused passphrase it stops. It makes no further call until you give it a new
  passphrase, and it lets one second pass before it uses the new one. The game answers a
  burst of wrong passphrases by refusing every call for a while.
- It says "connected" when the game has answered, without waiting for a frame. In its main
  menu the game may send none.
- It keeps "the game did not send this value" apart from zero.
- It keeps the details of your tracked contract, which the game sends only when they
  change.
- It refuses an `https://` address: the telemetry service does not encrypt the connection.

## Where the schema files come from

The folder `sdk/sc-5.0.4/` holds two schema files. A schema file describes the messages of
the service. They are unchanged copies from the Star Citizen SDK by Cloud Imperium Games,
release `sc-5.0.4` of <https://github.com/cig-oss/starcitizen-sdk>, with CIG's `LICENSE`
and `NOTICE` beside them. `sdk/sc-5.0.4/PROVENANCE.md` lists each file with its checksum.
CIG's licence covers those copies. It is not the licence of the example's own code.

The example loads the two files when it starts and generates no code from them. The types
in `src/telemetry-client.ts` are written by hand and cover only what the example reads. If
you want every message as a TypeScript type, `@grpc/proto-loader` can write them:

```
npx proto-loader-gen-types --keepCase --longs=String --enums=String --defaults --oneofs --grpcLib=@grpc/grpc-js --includeDirs=sdk/sc-5.0.4/crates/sc-telemetry-proto/proto --outDir=generated sc/game/telemetry/v1/api.proto
```

The schemas can change with each game patch. `PROVENANCE.md` says how to move to a newer
release.

## Run the tests

The tests start sc-blackbox-mcp themselves and make its fake game fail in the ways a client
must survive: a refused passphrase, a stream that ends, a frame that cannot be read, a call
that never answers, nothing listening.

```
npm install
npm test
```

The last lines of the answer:

```
ℹ tests 29
ℹ suites 2
ℹ pass 29
ℹ fail 0
```

The tests take about half a minute. They look for sc-blackbox-mcp in a build of this
repository (`target/release`), then on your PATH. To name another one, set the environment
variable `SC_BLACKBOX_MCP` to the path of the program.

`npm run typecheck` checks the types and prints nothing when all is well.
