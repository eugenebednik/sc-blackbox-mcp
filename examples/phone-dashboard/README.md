# Ship dashboard: your ship's instruments on your phone

A small program for the PC you play on, and a page for your phone.

The program reads the game's telemetry on your PC. Telemetry is the live data the game
sends about your ship and your character. The program serves one page to your own devices
on your home network. Your phone opens that page in its browser. There is no app store, no
account and nothing on the internet.

<img src="screenshots/03-flight.png" width="250" alt="The instruments on a phone held upright: speed, fuel, shields, hull, quantum drive, power, warnings and the place"> <img src="screenshots/08-warnings.png" width="250" alt="The same page with low fuel, weak shields, weapons off and two warnings">

<img src="screenshots/07-quantum-travelling-on-its-side.png" width="510" alt="The page on a phone on its side, during quantum travel">

The page only shows values. It cannot do anything in the game.

This project is unofficial and independent. It is neither endorsed nor supported by Roberts
Space Industries or Cloud Imperium Games.

Tested against the fake game on macOS on 2026-12-18; not yet run on Windows or against a
real game. The page was opened in a headless Chrome at the size of a phone, not yet on a
real phone. "What was not tried" at the end lists it all.

## What you need

On the PC (Windows):

- **Node.js 22.18 or newer.** Get the installer for Windows from <https://nodejs.org> and
  run it with its standard choices. To see what you have, open PowerShell and type
  `node --version`.
- **This folder.** Download this repository and unpack it, then open PowerShell in the
  folder `examples\phone-dashboard`.

That is all. The three packages the program uses are plain JavaScript: nothing is compiled,
so you need no build tools. There is no build step either: Node runs the TypeScript files as
they are.

On the phone: nothing. Any browser will do.

To try it without the game you also need **sc-blackbox-mcp**, for its fake game. The fake
game is a stand-in that speaks the game's telemetry protocol and sends made-up data. The
README at the top of this repository says how to install it.

## Install the packages

In this folder, type:

```
npm install --omit=dev
```

It answers:

```
added 34 packages, and audited 35 packages in 402ms

3 packages are looking for funding
  run `npm fund` for details

found 0 vulnerabilities
```

Newer versions of npm add a warning that names an install script of `protobufjs`. You can
leave it: the script only compares version numbers, and the program does not need it.

The packages are `@grpc/grpc-js` and `@grpc/proto-loader`, which speak the protocol of the
telemetry service, `qrcode-terminal`, which draws the picture your phone's camera reads,
and what those three need.

## Try it with the fake game

**1. Start the fake game.** In one PowerShell window, type:

```
sc-blackbox-mcp mock --passphrase test-passphrase
```

It answers, and keeps running:

```
Fake game listening at 127.0.0.1:64711
  Frames: 1200 frames of a made-up flight, one every 50 ms. Every name and number is made up.
  Passphrase: demanded (the one you gave).
  Point your client at that address. Press Ctrl-C to stop.
```

The passphrase is the secret text every call to the telemetry service must carry. This one
is made up, so it may be seen. The number after the colon is different each time.

**2. Start the dashboard, for this PC only.** In a second window, in this folder, type the
line below with the address the fake game printed:

```
node src/server.ts --mock 127.0.0.1:64711 --passphrase test-passphrase --host 127.0.0.1
```

It says what it will do, and waits:

```
Ship dashboard: your ship's instruments on your phone. Unofficial; for Star Citizen.

What this program does once you start it
  1. It reads the fake game at 127.0.0.1:64711. Every name and number it shows is made up.
  2. It serves one page at http://127.0.0.1:8472, to this PC only. A phone cannot open it.
     A device sees the instruments only after the pairing code from this window was
     typed into it.
  3. To each paired device it sends the values the page shows: speed, altitude, landing
     gear, fuel, shields, hull, the flight mode, power, warnings, the quantum drive, and
     the names of your ship and of the place you are in. It never sends the passphrase.

What you should know
  - Nothing leaves this PC: the page is served to this PC only. There is no account and
    nobody's server.
  - The page only shows values. It cannot do anything in the game.

Press Enter to start, or Ctrl-C to stop.
```

Served to this PC only, nothing crosses a network. Without `--host 127.0.0.1`, in step 4,
the program says what is sent over your home network instead.

Press Enter. It goes on:

```
Serving the page at http://127.0.0.1:8472

Open http://127.0.0.1:8472 in a browser on this PC and type this code: 502 665

Leave this window open while you play. Press Ctrl-C to stop.

[18:50:40] Connected to the fake game.
```

Your code is a different one.

**3. Open the page.** Open `http://127.0.0.1:8472` in a browser on the PC and type the code
from the window. You need not press the button: the page moves on when the sixth digit is
in.

It worked if you see a large speed that changes, with fuel, shields and hull below it. The
program's window adds a line such as `Paired a device at 127.0.0.1. Devices paired: 1.`
A code pairs one device, so the window then shows a new code for the next one.

To keep the instruments beside the game, move that browser window to a second monitor and
make it fill the screen. On a screen that large the page sets the instruments in three
columns, drawn larger.

The fake game's flight lasts one minute. After that it sends its last frame again and
again, and the page says `No new data for 5 s. These are the last values the game sent.`
That is right. To fly again, stop both programs with Ctrl-C and start them again.

**4. Now on your phone.** Stop the dashboard program with Ctrl-C. It says
`Stopped. Nothing is served any more.` Start it again without `--host 127.0.0.1`:

```
node src/server.ts --mock 127.0.0.1:64711 --passphrase test-passphrase
```

Press Enter as before. This time it serves the page on your home network and draws a
picture for your phone's camera, a QR code:

```
Serving the page at http://192.168.1.20:8472

On your phone, on the same Wi-Fi as this PC: point the camera at this picture and open the link.
(the picture is drawn here)
No camera? Open http://192.168.1.20:8472 in the phone's browser and type this code: 152 887
```

The address in these lines is an example. Yours is the address of your PC on your home
network.

The first time, Windows may ask whether Node.js may be reached from your network. Allow it
for private networks. Then point the phone's camera at the picture and open the link. The
phone pairs by itself and shows the instruments.

If the phone cannot open the page, see "If the phone cannot open the page" below.

## Use it with the real game

Do this on the PC the game runs on.

1. In the game, open Options > Comms, FOIP, VR & Head Tracking, scroll to the end of the
   list and set **Game Telemetry** to **Yes**. Leave **Local Services Access** on **Local
   Only**, and leave **Game Telemetry Actions** on **No**: the dashboard needs neither.
2. In this folder, type:

   ```
   node src/server.ts
   ```

3. Read what it says and press Enter.
4. Point your phone's camera at the picture and open the link.

The program finds the game's passphrase by itself, in the game's own files, and says so:

```
Passphrase: read from the game's own profile file (LIVE).
```

When it has connected, it says `Connected to the game.` and the phone shows the
instruments once you sit in a ship.

Those two lines were copied from a run with a made-up game folder and the fake game in the
game's place. This section has not yet been run with a real game.

**Put the page on your home screen.** On an iPhone, in Safari: the Share button, then "Add
to Home Screen". The page then opens like an app, without Safari's bars. On Android, in
Chrome: the menu, then "Add to Home screen". That adds a shortcut that opens the page in
Chrome: Chrome makes an app only of a page that is encrypted. If the page asks for the code
again when you open it from the home screen, type the code from the program's window once
more.

**Keep the screen on.** The page cannot stop your phone from turning its screen off: a
browser allows that only to pages that are encrypted, and this one is not. Set the phone's
auto-lock time longer while you play.

**The next time you play**, start the program again and open the page. A phone that was
paired stays paired: the program remembers it in the file `state.json` in this folder.

## What the page tells you

When there are no instruments to show, the page says why, and what to do.

| The page says | When | Picture |
|---|---|---|
| The instruments | You sit in a ship. | [upright](screenshots/03-flight.png), [on its side](screenshots/04-flight-on-its-side.png), [on a monitor](screenshots/20-second-monitor.png) |
| A value in amber or red, with "low" or "very low" | A fuel is at or below 50% or 20%. Those are the limits of the SDK's field catalog. | [picture](screenshots/08-warnings.png) |
| A dash | The game did not send that value: no altitude away from a planet, no quantum fuel in a ship without a quantum drive. Never zero. The speed is a dash for the first half second of a quantum travel, and hydrogen fuel while the engines are off. | [picture](screenshots/10-small-craft-landed.png) |
| You are not in a vehicle | You are on foot. | [picture](screenshots/11-not-in-a-vehicle.png) |
| The game is in its main menu | The game says so in what it sends. | no picture |
| The game is loading | The game says so in what it sends. | no picture |
| Connected. Waiting for data | The game answered but has sent nothing yet. In its main menu it may send nothing. | [picture](screenshots/12-waiting-for-data.png) |
| No new data for 5 s | The game sends the same frame again and again. The last values stay, dimmed. | [picture](screenshots/13-old-data.png) |
| Lost the connection to the game | The stream ended. The program tries again by itself, and the page counts down. | [picture](screenshots/14-connection-lost.png) |
| The game is not running, or its telemetry is off | Nothing answers on the PC. The page says where to switch telemetry on. | [picture](screenshots/19-game-not-running-real-game.png) |
| The game refused the passphrase | The passphrase is wrong, or you clicked Regenerate in the game. | [picture](screenshots/18-passphrase-refused-real-game.png) |
| This device lost the dashboard program | The program on the PC stopped, or the phone left the Wi-Fi. The page comes back by itself. | [picture](screenshots/17-program-stopped.png) |
| Too many pages are open | The dashboard is open on 16 pages already. Close one: this page then opens by itself. | no picture |

With the fake game the page says "the fake game" where this table says "the game".

After a lost connection the program waits before it tries again: 1 second, then 2, 4, 8,
16, and from then on 30. That is the schedule of CIG's own client. So after you start the
game, the page can take up to half a minute to notice.

After a refused passphrase the program makes no further call until it has a new
passphrase.

The texts of the values are made by the display rules of the SDK's field catalog, so they
read as in CIG's own tools: speed in km/h as on the game's HUD, fuel and shields in
percent.

Three readings mean something else than their name says, as an app saw in a real game on
24 December 2026. The page allows for them:

- **The speed in quantum travel.** The game keeps sending the last speed from before the
  travel. The program measures the speed instead: how fast the distance left falls.
- **Hydrogen fuel with the engines off.** The game sends zero. The page shows a dash and
  gives no warning.
- **The thrusters' warning light in quantum travel.** It is lit in a healthy ship, so the page
  leaves it out while the ship aligns or travels.

## What is sent where

- **From the game to this program, on your PC only:** the telemetry. The program sends the
  passphrase to the game at `127.0.0.1` and to nowhere else.
- **From this program to each device you paired, over your home network:** the values the
  page shows. That is speed, altitude, landing gear and whether the ship has landed, fuel,
  shields, hull, the flight mode, the quantum drive with its destination, power, warnings,
  the name of your ship, and the place you are in with its star system, its jurisdiction
  and whether it is an armistice zone. Not the passphrase, and nothing else of the
  telemetry.
- **To the internet:** nothing. The page loads only its own files from your PC.
- **Kept:** nothing of the telemetry, neither by the program nor by the page. The one file
  the program writes is `state.json`: a checksum for each paired device, so that the device
  stays paired. Delete the file, or start the program with `--forget-devices`, to unpair
  every device.

The page is not encrypted. Anyone on the same network could read what is sent to your
phone. Use it only on a network that you trust, such as your own at home, not in a hotel or
a café.

Three things protect the page:

- The program listens on one address of your PC, and only if it is a home-network address
  (it starts with `192.168.`, `10.` or `172.16.` to `172.31.`). It never listens on every
  address, and it answers no request that comes from outside the home network.
- A device gets values only after the pairing code from the program's window was typed
  into it. A code pairs one device, and only within five minutes. A code typed later is
  refused, and the window then shows a new one. A device that types five wrong codes must
  wait half a minute, and twice as long each time it does so again, up to an hour. Only
  that device waits: your phone can still pair with the code the window shows.
- Nothing is served until you have read what is sent where and pressed Enter.

CIG's licence for the SDK says: "Keep telemetry on the player's device and connected local
peripherals unless the documentation expressly permits a specific transfer and the player
enables it." CIG's telemetry document describes one way to reach the game from another
device, with the warning that the connection is not encrypted: "Use this setting only on a
network that you trust." No CIG document says whether a phone on your home network counts
as a connected local peripheral. So this example keeps to the home network, sends nothing
through any internet server, cloud or account, sends nothing to other people, and starts
only when you switch it on.

## Where the passphrase comes from

You never have to type the passphrase where somebody, or an AI assistant, can see it. The
program looks for it in this order:

1. **The game's own profile file.** The game saves its passphrase in your profile, a
   file named `attributes.xml` under `USER\Client` in the game's folder, and CIG's Stream
   Deck plugin reads it from there too. The program finds the folder of the game that runs, or
   the folder of a standard install. If your game is somewhere else and is not running,
   name its folder: `--game-folder "D:\Games\StarCitizen\LIVE"`. The file is only read.
2. **The environment variable `SC_BLACKBOX_TELEMETRY_PASSPHRASE`**, if you set it.
3. **A question in the program's own window.** What you paste there is not shown.

The program says where the passphrase came from, never what it is. It does not print it,
log it or send it to the phone. `--passphrase` is only for the fake game: with the real
game the program refuses it, because a command line can be seen and is kept in the
history.

If you click Regenerate in the game, the game refuses the old passphrase. The program then
watches the profile file and uses the new passphrase as soon as the game has saved it.
Should that not happen, stop the program and start it with `--ask-passphrase`.

## If the phone cannot open the page

- **Is the phone on the same Wi-Fi as the PC?** A guest Wi-Fi often keeps devices apart.
- **Did Windows ask about Node.js?** Allow it for private networks. If you chose otherwise:
  Windows Security > Firewall & network protection > Allow an app through firewall, and
  tick Node.js for Private.
- **Does Windows treat your network as private?** Settings > Network & Internet, your
  connection, network profile: Private.
- **Has the PC more than one network address?** The program then says so when it starts,
  and names the others. Start it again with `--host` and one of them.
- **Did the camera not read the picture?** Type the address from the program's window into
  the phone's browser, then the code.
- **Is port 8472 in use?** The program says so. Start it with another: `--port 8473`.

## Options

```
node src/server.ts --help
```

| Option | What it does |
|---|---|
| `--mock HOST:PORT` | Read the fake game at the address it printed, not the game. It must be on this PC: `127.0.0.1`, `localhost` or `[::1]`. |
| `--passphrase TEXT` | With `--mock` only: the made-up passphrase you gave the fake game. |
| `--game-port N` | The game's port, if you changed it in the game. Default 2942. |
| `--game-folder PATH` | The game's folder, if the program does not find it. |
| `--ask-passphrase` | Do not look for the passphrase: ask for it, with hidden input. |
| `--host ADDRESS` | The home-network address of this PC to serve on. `127.0.0.1` serves to this PC only. |
| `--port N` | The port of the page. Default 8472. |
| `--yes` | Start serving without waiting for Enter. |
| `--forget-devices` | Unpair every device, then start. |
| `--state-file PATH` | Where the paired devices are remembered. Default: `state.json` in this folder. |

## Where the schema files come from

The folder `sdk/sc-5.0.4/` holds two schema files. A schema file describes the messages of
the telemetry service. They are unchanged copies from the Star Citizen SDK by Cloud
Imperium Games, release `sc-5.0.4` of <https://github.com/cig-oss/starcitizen-sdk>, with
CIG's `LICENSE` and `NOTICE` beside them. `sdk/sc-5.0.4/PROVENANCE.md` lists each file with
its checksum. CIG's licence covers those copies. It is not the licence of the example's own
code.

The program loads the two files when it starts and generates no code from them.
`src/telemetry-client.ts` is the same client as in `examples/typescript`; that folder's
README says what it does for you.

The page uses no artwork and no font of the game. Its icon was drawn for this example.

## Run the tests

The tests need sc-blackbox-mcp and Chrome. They start the fake game through
sc-blackbox-mcp, start the dashboard program on `127.0.0.1` and open the page in a Chrome
without a window, at 390 by 844 upright and on its side, and at 1920 by 1080 as on a
monitor. They make the fake game fail (the stream ends, the game breaks off, nothing
listens, the passphrase is refused, the frames stop changing) and check that the page says
so. They compare each text of a value with what the SDK's own formatter shows for the same
frame, but for the readings that the page treats in its own way ("What the page tells you").
They draw the pictures in `screenshots/`.

```
npm install
npm test
```

The last lines of the answer:

```
ℹ tests 46
ℹ suites 2
ℹ pass 46
ℹ fail 0
```

The tests take a little over a minute. To run one alone, give a word from its name:
`node --test-name-pattern=aligning test/run.ts` takes about ten seconds. The tests draw the
pictures again, so git shows some of them as changed afterwards: a countdown or a moving bar
was caught a moment earlier or later. They look for sc-blackbox-mcp in a build of this
repository (`target/release`), then on your PATH; to name another one, set the environment
variable `SC_BLACKBOX_MCP`. They look for Chrome in its usual place; to name another one,
set `CHROME`. Without Chrome the tests of the page are skipped, and the tests say so.

No test touches a real game, its files or its passphrase. Every passphrase in the tests is
made up, and the "game folder" is a temporary folder the tests write themselves.

`npm run typecheck` checks the types and prints nothing when all is well.

## What was not tried

- **Windows.** Everything ran on macOS. Not tried on Windows: finding the folder of the
  running game (the program asks PowerShell for it), the question Windows asks about
  Node.js and the network, and the look of the QR code in a Windows terminal.
- **A real game.** The program never read a real game or a real profile file. The profile
  file's place and form are taken from CIG's Stream Deck plugin.
- **A real phone.** The page was opened in Chrome at the size of a phone. It was not yet
  opened on an iPhone or an Android phone, and not put on a home screen. On an iPhone the
  numbers are set in the system's rounded font; the pictures here show Chrome's.
- **Another device on the network.** The page was served on a home-network address and
  asked for from the same computer, not from a second device.
