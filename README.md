<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="logo/logo.svg">
    <img src="logo/logo-light.svg" alt="The logo of SC Blackbox: a fighter spaceship on the dial of an instrument" width="160" height="160">
  </picture>
</p>

# SC Blackbox

[![CI](https://github.com/eugenebednik/sc-blackbox-mcp/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/eugenebednik/sc-blackbox-mcp/actions/workflows/ci.yml?query=branch%3Amain)
[![Latest release](https://img.shields.io/github/v/release/eugenebednik/sc-blackbox-mcp)](https://github.com/eugenebednik/sc-blackbox-mcp/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/eugenebednik/sc-blackbox-mcp/total)](https://github.com/eugenebednik/sc-blackbox-mcp/releases)
[![Coverage](https://img.shields.io/endpoint?url=https://blackbox.development.sc/badges/coverage.json)](docs/development.md#coverage)
[![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/eugenebednik/sc-blackbox-mcp/badge)](https://scorecard.dev/viewer/?uri=github.com/eugenebednik/sc-blackbox-mcp)
[![OpenSSF Best Practices](https://www.bestpractices.dev/projects/18380/badge)](https://www.bestpractices.dev/projects/18380)
[![Licence](https://img.shields.io/github/license/eugenebednik/sc-blackbox-mcp)](LICENSING.md)
[![Rust 1.89 or newer](https://img.shields.io/badge/Rust-1.89%20or%20newer-informational)](Cargo.toml)
[![Stars](https://img.shields.io/github/stars/eugenebednik/sc-blackbox-mcp)](https://github.com/eugenebednik/sc-blackbox-mcp/stargazers)
[![Open issues](https://img.shields.io/github/issues/eugenebednik/sc-blackbox-mcp)](https://github.com/eugenebednik/sc-blackbox-mcp/issues)
[![Last commit](https://img.shields.io/github/last-commit/eugenebednik/sc-blackbox-mcp/main)](https://github.com/eugenebednik/sc-blackbox-mcp/commits/main)

SC Blackbox helps an AI coding assistant build apps and tools for Star Citizen. These
pages call the assistant your agent. Its program is named `sc-blackbox-mcp`, and its
server, skill and plugin `sc-blackbox`.

Cloud Imperium Games (CIG) publishes an SDK, a kit for developers, with which a program on
your gaming PC can read the game's telemetry: live data about your ship and your character,
such as speed, fuel and shields. This project gives your agent what it needs to build on
that SDK without guessing: the exact definition of every message and field, CIG's own
documents, guides for each part of the job, and a fake game that sends made-up telemetry,
so that an app can be built and tested with no game running.

This project is unofficial and independent. It is neither endorsed nor supported by Roberts Space Industries or Cloud Imperium Games.

It is for developers, and for players who let an agent such as Claude Code, Codex or Cursor
do the programming. It is an MCP server: MCP, the Model Context Protocol, is the way an
agent uses helper programs. You add it to your agent once, and the agent starts it when it
needs it.

It is not a tool for playing. It cannot play for you or automate anything in the game. It
knows one part of the SDK, the game telemetry of release sc-5.0.4, which a game patch can
change. Its tests run on Windows, macOS and Linux with every change, but so far a person
has used it only on macOS and only against the fake game: not yet on Windows or Linux, and
not with a real game. From release 0.3.2, the ready-made program for Windows is
signed, and from release 0.3.3 the ones for macOS are signed and notarized by Apple; the
one for Linux is not.

The contact for support and for questions about your data is the issue tracker:
<https://github.com/eugenebednik/sc-blackbox-mcp/issues>. It is public: never post your
passphrase or a recording of your own game there. A security problem is reported
privately: [SECURITY.md](SECURITY.md) says how.

## What SC Blackbox does and does not do on your computer

SC Blackbox is one program, `sc-blackbox-mcp`. Your agent starts it and talks to it
through the program's input and output, not over the network.

**What it connects to.** It connects to your game, and once a day to the project's own
site to see whether a new version is out. It has no account, no statistics and no
telemetry of its own, and it sends nothing about you or your game anywhere.

- The version check: once a day at most, when your agent starts the server, the program
  asks `https://blackbox.development.sc/latest.json` which version is newest. The request
  names the program and its version, and nothing else: no ID, no cookie. Like any visit,
  it shows the site's host your IP address. When a newer version is out, your agent tells
  you. `sc-blackbox-mcp setup --version-check off`, or the environment variable
  `SC_BLACKBOX_VERSION_CHECK=off`, switches the check off.
- `sc-blackbox-mcp update`, which runs only when you type it or your agent does with your
  yes, downloads the newest release from GitHub.

As it comes, the server reaches only its fake game, which runs inside the program at `127.0.0.1`, an address that
only programs on your computer can reach. It reaches your real game only when you start it
with `--live`: then it connects to the game's telemetry service at `127.0.0.1:2942` on your
computer, and to the address you named with `--game-address`, if you named one. It sends
your game's passphrase, the secret text a program needs to read your telemetry, to no other
address: not even to `localhost` or another address of your computer, unless you named it.
To find out why a connection fails, it may also try another port of your own
computer, without the passphrase. Two commands that you run yourself in a terminal,
`sc-blackbox-mcp setup` and `sc-blackbox-mcp doctor --game`, ask your game whether it
accepts the passphrase.

**What your agent gets.** What the program answers becomes part of your agent's
conversation. If the agent's model runs in a cloud, the conversation leaves your computer,
and with it what the program told the agent. From the fake game that is made-up telemetry,
unless the fake game replays a recording of your own game. With `--live` it is your game's
data: [docs/live-mode.md](docs/live-mode.md) says what that means. The passphrase is never
part of it. No tool takes it, and no answer, log line or error shows it.

**What it writes.** Only what you or your agent ask for:

- the skill, into a folder `sc-blackbox` inside the one named in
  `sc-blackbox-mcp skill FOLDER`. It replaces no file there unless you add `--replace`,
  and it writes through no link;
- a capture file, a recording of telemetry, at the full path that your agent names, on
  your computer and only as a file whose name ends in `.bin`. It replaces no file unless
  the agent asks for that;
- with `sc-blackbox-mcp setup`: the passphrase you type, in your system's key store (the
  Keychain on macOS, Credential Manager on Windows, the Secret Service on Linux), and a
  small settings file without the passphrase. `sc-blackbox-mcp setup --forget` removes
  both;
- with `sc-blackbox-mcp update`: the new program in the place of the old one, and the new
  skill over an unchanged copy of the old one in your agent's skills folder.

One more small file comes by itself: `version-check.json`, beside the settings file, where
the version check notes when it last asked and the newest version it heard of.
`sc-blackbox-mcp setup --version-check off` removes it, and so does
`sc-blackbox-mcp setup --forget`. With the environment variable alone it stays.

It writes no log file, and no other cache. It reads your game's files only in `setup`, and later
only if you said yes there: then it reads the passphrase from your game's profile, and on
Windows it looks at the list of running programs to find the game's folder. It never
changes a file of the game.

**What is off until you switch it on.**

- `--live` lets the server read your own game.
- `--live-actions`, together with `--live`, lets it send actions to your game, such as
  moving the landing gear. Even then, each single action waits until you press Confirm
  (on Windows: OK) in a window on your screen that names the action. Cancel is the default
  button, no answer within 20 seconds counts as Cancel, and when no window can be shown,
  nothing is sent.
- One limit: a program that your agent runs on your computer runs as you, and could press
  the button in your place. If your agent may run commands without asking you first, leave
  `--live-actions` off.

**Who makes it.** It is unofficial: CIG neither made it nor supports it. Its source is
open, under the MIT License. The files copied from CIG's SDK stay under CIG's licence:
[LICENSING.md](LICENSING.md) says which are which. Each file of a release can be checked
against its checksum and against the record of where it was built:
[Check your download](docs/install.md#check-your-download).

## Install

Say this to your agent:

> Install SC Blackbox for me. Follow the instructions at https://blackbox.development.sc

The instructions there tell it to ask you before it downloads anything and before it
changes its own configuration. To do it by hand, follow [docs/install.md](docs/install.md).

## A first result

Without any agent, the program checks itself against the fake game:

```
sc-blackbox-mcp doctor
```

It worked if the output has this line:

```
[ok]   Fake game: started, connected, listed actions and read 3 frames.
```

With your agent, say:

> Start the fake game with SC Blackbox and tell me the ship's speed, altitude, fuel and
> landing gear.

The agent calls three of the server's tools: `telemetry_mock_start`,
`telemetry_connect` and `telemetry_fields`. The last one answers with made-up values:

```json
{
  "from": "mock",
  ...
  "fields": {
    "speed": {"text": "0.0 km/h", "value": 0.0, "unit": "km/h", "raw": 0.0},
    "alt": {"text": "190 m", "value": 190.0, "unit": "m"},
    "h2_fuel": {"text": "97%", "value": 97.0, "unit": "%", "raw": 0.97},
    "gear": {"text": "DEPLOYED", "value": {"ordinal": 3, "name": "DEPLOYED"}}
  },
  ...
}
```

That answer was copied from a call made directly to the server. Then say what you want
built, for example "Build me an app that shows my ship's speed and fuel on my phone".
[docs/usage.md](docs/usage.md) shows what happens next.

## Where to read on

- [docs/install.md](docs/install.md): installing, for each system and each agent.
- [docs/usage.md](docs/usage.md): what to say, what comes back, and what to do when
  something goes wrong.
- [docs/tools.md](docs/tools.md): every tool with its arguments and a real example.
- [docs/live-mode.md](docs/live-mode.md): your own game and your data.
- [guides/](guides/): what the agent reads before it builds. You can read it too.
- [examples/phone-dashboard](examples/phone-dashboard): a finished app, your ship's
  instruments on your phone. [examples/typescript](examples/typescript): a telemetry client
  in TypeScript.
- [skills/sc-blackbox](skills/sc-blackbox): the skill, a folder of instructions that tells
  an agent how to work with the server.
- [docs/development.md](docs/development.md) and [CONTRIBUTING.md](CONTRIBUTING.md):
  building, testing and changing this project.
- [docs/architecture.md](docs/architecture.md): how the program is put together.
- [docs/security-model.md](docs/security-model.md): what the program promises about
  security, what it does not, and why the promises hold.
- [GOVERNANCE.md](GOVERNANCE.md): who decides, who does what, and how the project goes on
  without a maintainer.
- [ROADMAP.md](ROADMAP.md): what the project plans for the next year, and what it will not
  do.
- [CHANGELOG.md](CHANGELOG.md): what changed in each version.
- [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md): how everyone who takes part here behaves.
- [LICENSING.md](LICENSING.md): which files are this project's, under the MIT License, and
  which are CIG's, under CIG's licence.

## Keeping up with CIG's SDK

CIG releases a new version of its SDK when the game changes, and may add new APIs to it.
This project is built on one release at a time, today sc-5.0.4, and moves to a new one in
a new version of the program. A check runs each week and opens an issue in this repository
when CIG has released a newer version. Whoever does the move follows
[guides/general/updating-the-sdk.md](guides/general/updating-the-sdk.md), and for a new API
[guides/general/adding-an-api.md](guides/general/adding-an-api.md). To get the new version
on your computer, update as [docs/install.md](docs/install.md#update) says.

## The tools

A tool is one thing the agent can ask the server to do. In the table, a frame is one
message of telemetry from the game, a capture file is a recording of frames, and an action
is something the game can be asked to do, such as moving the landing gear.

| Tool | What it does |
|---|---|
| [`sdk_overview`](docs/tools.md#sdk_overview) | Says what the server knows, what is switched on, and the rules. |
| [`sdk_reference_search`](docs/tools.md#sdk_reference_search) | Finds a message, field, enum value or call by a word. |
| [`sdk_describe`](docs/tools.md#sdk_describe) | Gives the exact definition of one thing in the API. |
| [`sdk_docs`](docs/tools.md#sdk_docs) | Returns CIG's own documents, by heading. |
| [`sdk_guide`](docs/tools.md#sdk_guide) | Returns this project's guides for building an app. |
| [`telemetry_mock_start`](docs/tools.md#telemetry_mock_start) | Starts the fake game. |
| [`telemetry_mock_reconfigure`](docs/tools.md#telemetry_mock_reconfigure) | Changes the running fake game, to make it fail in a chosen way. |
| [`telemetry_mock_status`](docs/tools.md#telemetry_mock_status) | Says what the fake game received. |
| [`telemetry_mock_stop`](docs/tools.md#telemetry_mock_stop) | Stops the fake game. |
| [`telemetry_probe`](docs/tools.md#telemetry_probe) | Finds out why a connection fails, without a passphrase. |
| [`telemetry_connect`](docs/tools.md#telemetry_connect) | Connects the server to the fake game, or to your game in live mode. |
| [`telemetry_status`](docs/tools.md#telemetry_status) | Says how the connection is, and what to do next. |
| [`telemetry_reconnect_now`](docs/tools.md#telemetry_reconnect_now) | Connects again at once. |
| [`telemetry_disconnect`](docs/tools.md#telemetry_disconnect) | Closes the connection. |
| [`telemetry_frame`](docs/tools.md#telemetry_frame) | Shows the newest frame exactly as it was sent. |
| [`telemetry_field_catalog`](docs/tools.md#telemetry_field_catalog) | Searches the SDK's 138 named values. |
| [`telemetry_fields`](docs/tools.md#telemetry_fields) | Reads values the way CIG's own tools show them. |
| [`telemetry_sample`](docs/tools.md#telemetry_sample) | Watches values for a few seconds and says how they changed. |
| [`telemetry_events`](docs/tools.md#telemetry_events) | Lists the game's events and the connection's changes, in order. |
| [`telemetry_contract`](docs/tools.md#telemetry_contract) | Shows the contract the player tracks. |
| [`telemetry_actions`](docs/tools.md#telemetry_actions) | Lists the actions the game allows. |
| [`telemetry_trigger_action`](docs/tools.md#telemetry_trigger_action) | Sends one action. Against your own game, only after you confirm it in a window. |
| [`telemetry_capture_record`](docs/tools.md#telemetry_capture_record) | Records telemetry into a capture file. |
| [`telemetry_capture_inspect`](docs/tools.md#telemetry_capture_inspect) | Says what a capture file holds. |
| [`telemetry_capture_frame`](docs/tools.md#telemetry_capture_frame) | Shows one frame of a capture file. |
| [`telemetry_capture_write_sample`](docs/tools.md#telemetry_capture_write_sample) | Writes a capture file of made-up frames. |
| [`telemetry_client_constants`](docs/tools.md#telemetry_client_constants) | Returns the timeouts, waits and statuses a client needs. |
| [`telemetry_passphrase_check`](docs/tools.md#telemetry_passphrase_check) | Applies the SDK's passphrase rule to a made-up text. |
