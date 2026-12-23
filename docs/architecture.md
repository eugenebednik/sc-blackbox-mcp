# How SC Blackbox is put together

This page is for you if you want to know how the program works inside: its parts, the way a
request from an agent reaches the fake game or your game, where the passphrase is kept, and
how the site and the releases are made. It is the high-level design. The details are in the
code: `src/lib.rs` is the map, and each file of `src/` starts with what it does.

A few words come up all over it:

- An **agent** is an AI coding assistant, such as Claude Code, Codex or Cursor.
- **MCP**, the Model Context Protocol, is the way an agent talks to a helper program such as
  this one. The agent's program is the MCP client. This program is the MCP server.
- A **tool** is one thing the server can do for the agent. [tools.md](tools.md) lists all of
  them.
- **Telemetry** is the live data the game sends about your ship and your character, as
  frames, one message each.
- The **fake game** is a stand-in for the game: CIG's mock server from the SDK, which sends
  made-up telemetry.
- The **passphrase** is the secret text a program must send to the game to read its
  telemetry.

[security-model.md](security-model.md) says what the program promises about security, and
why those promises hold. [development.md](development.md) says how to build and test it.

## The picture

```
Your agent (the MCP client)
   |
   |  MCP: JSON messages over the program's standard input and output
   v
sc-blackbox-mcp  ------------------------------------------------------------
   server      checks each call, runs its tool, removes the passphrase from
               the answer
   sdk_ tools  the API reference, CIG's documents, this project's guides
   telemetry   the fake game, the connection, reading, actions, capture files
   Env         the switches the person set at start, where the passphrase
               comes from, the confirmation window
   |                                        |
   |  gRPC to 127.0.0.1, a free port        |  gRPC to 127.0.0.1:2942, or to the
   |                                        |  address named with --game-address.
   |                                        |  Only with --live.
   v                                        v
the fake game, which the program         the game's telemetry service, in
runs itself                              Star Citizen on your PC
```

gRPC is the protocol the game's telemetry service speaks. The program opens connections only
to these two, and, to find out why a connection fails, to another port of this computer
without the passphrase. It has no account and no statistics. Its web requests are two, both
through the system's own curl: once a day at most, the daily version check asks
`https://blackbox.development.sc/latest.json` which version is newest, and sends nothing
about the person; and `sc-blackbox-mcp update`, only when it is typed, downloads the newest
release from GitHub.

## The parts

The program is one binary, `sc-blackbox-mcp`, built from one Rust crate. Its library is in
`src/`, and `src/main.rs` only puts the real services together: the system's key store, the
real confirmation window, the environment variable, the settings file and the places where
the game's profile is.

| Part | Files | What it does |
|---|---|---|
| Commands | `src/cli.rs` | The command line: `serve` (the default), `setup`, `doctor`, `mock`, `skill` and `update`. Everything that talks to a person goes through a terminal that tests can replace. |
| Server | `src/server.rs` | The MCP server over standard input and output. It offers tools and nothing else. Every answer passes the redactor before it leaves. |
| Tools | `src/tool.rs` | What a tool is: a name, a description, the schema of its arguments and a handler. It checks the arguments before the handler sees them. |
| APIs | `src/api.rs` | One module for each API of CIG's SDK, and the registry that holds them. Telemetry is the only API today. A new one is one more module. |
| The `sdk_` tools | `src/generic.rs`, `src/reference.rs`, `src/docs.rs` | `sdk_overview`, `sdk_reference_search`, `sdk_describe`, `sdk_docs` and `sdk_guide`. They answer from the schemas, CIG's documents and the guides that the build put into the program. |
| Telemetry | `src/telemetry/` | The telemetry API: the fake game (`mock.rs`, `scenario.rs`), the actions that CIG publishes (`published.rs`), the connection (`connection.rs`), reading frames, fields and events (`read.rs`, `frames.rs`), actions (`actions.rs`), capture files (`capture.rs`), the client's numbers (`constants.rs`), and what each status means (`status.rs`). |
| Frames as JSON | `src/dynjson.rs` | Turns a message of the schema into JSON with the schema's own names, so that nothing is mapped by hand. |
| Switches | `src/env.rs` | `--live`, `--live-actions` and `--game-address`, fixed for the life of the process, and the rule for which address may get the passphrase. |
| Passphrase | `src/secrets.rs`, `src/game_profile.rs`, `src/settings.rs` | Where the passphrase comes from: the environment variable, the game's own profile or the key store. The settings file keeps the person's choice, never the passphrase. |
| Redactor | `src/redact.rs` | Removes every passphrase the process knows from every answer and every log line. |
| Confirmation window | `src/confirm.rs` | The window on the person's screen that asks about one action. |
| Skill | `src/skill.rs` | The skill for agents, put into the program by the build, and the code that writes it into a folder. |
| Files | `src/files.rs` | How a file that a caller names is made or replaced without following a link: a new file only where nothing is, a replacement as a new file renamed over the old one. And how a path on another computer is told: two slashes or backslashes in front, a network drive, a file system mounted from the network, or on Windows a link that leads to another computer. |
| Version check | `src/version.rs` | Once a day at most, at the start of the server and in a thread of its own, asks the project's site for the newest version and keeps the answer in `version-check.json`. When a newer one is out, the next tool answer carries one more line for the agent, once in a session. Off with `SC_BLACKBOX_VERSION_CHECK=off` or `setup --version-check off`. |
| Update | `src/update.rs` | `sc-blackbox-mcp update`: the newest release's archive for this system, checked against its `SHA256SUMS`, unpacked, tried, and put in the program's place (on Windows by renaming the running program first); then the skill. |
| Web | `src/web.rs` | The one way to a web address: the system's curl at its fixed place, https only. Tests put a stand-in in its place. |
| Build script | `build.rs` | Compiles CIG's schema files with `protoc` into a description of the API, and puts it, the guides and the skill into the program. |

CIG's SDK comes in as four Rust crates from CIG's repository, all pinned to one release tag
in `Cargo.toml`: the client, the field catalog, the mock server and the schema types. The
program uses the client's own connection task and the mock server as they are. It does not
write its own client for the game.

Other crates do the general work: `rmcp` speaks MCP, `tonic` and `prost` speak gRPC and
read the schema's messages, `clap` reads the command line, `keyring` reaches the key store
and `tracing` writes the log lines to standard error. `Cargo.toml` lists every one.

## A tool call, from the agent to the answer

1. The agent's MCP client starts the program as `sc-blackbox-mcp`, with the switches that
   stand in its configuration. The switches are read once. No tool can change them.
2. The client sends a call: a tool's name and its arguments, as JSON.
3. The server looks the name up. An unknown name gets an answer that names the closest
   tools.
4. The tool checks the arguments against its schema. An argument it does not know, a
   missing one and one of the wrong type get an answer that says what to change, and the
   handler never runs.
5. The handler checks the rest, such as ranges and allowed values, and does the work. If it
   panics, the server catches that and answers that the tool hit a bug. The server keeps
   running.
6. The server removes every known passphrase from the answer, first from each value of the
   JSON and then from the whole text, and sends it back.

A failure is an answer too: `{"error": what happened, "next": what to do}`, marked as an
error. So the agent's model reads the reason, and the next step, in plain words.

## The fake game and the real game

**The fake game** starts with `telemetry_mock_start`. The program runs CIG's mock server on
a free port of `127.0.0.1`, an address that only programs on this computer can reach. It
runs on its own small runtime and thread, so that stopping it also cuts the open streams, as
a game that went away does. One fake game runs at a time. `telemetry_mock_reconfigure` makes
it fail in a chosen way while it runs, so that a client can be tested against each failure.
`sc-blackbox-mcp mock` runs the same fake game in a terminal, for a client of your own.

**A connection** starts with `telemetry_connect`. It starts the SDK client's own task, the
one CIG's tools use. The task connects, asks for the list of actions, reads the stream of
frames and connects again after a break. A small task of this program watches the frames
beside it and keeps an event log, counters and gaps, so that a slow reader misses nothing.
One connection is open at a time.

**A real game** is anything that is not this program's fake game. A connection to it needs
all of this:

- The person started the server with `--live`.
- The address is the game's default, `127.0.0.1:2942`, or exactly the one the person named
  with `--game-address`. The address is read into a host and a port, and the text built from
  those two parts is what is dialled, not the text the agent wrote.
- The passphrase comes from where the person set it up. It is never an argument.

`telemetry_probe` finds out why a connection fails. It sends no passphrase, so it may try
any port of this computer. It reaches another computer only at the address the person
named.

## Where the passphrase is

The passphrase comes from the first of these that has one, at the moment a connection is
made:

| Where | Who puts it there | What the program does with it |
|---|---|---|
| The environment variable `SC_BLACKBOX_TELEMETRY_PASSPHRASE` | The person, in the configuration of their agent or their system | Reads it once at start. |
| The game's own profile on this computer | The game | Reads the file at each connection, and only when the person said yes to that in `sc-blackbox-mcp setup`. It never writes to it. |
| The system's key store: the Keychain on macOS, Credential Manager on Windows, the Secret Service on Linux | `sc-blackbox-mcp setup`, from what the person typed with hidden input | Reads it at each connection. `setup --forget` removes it. |

The settings file of `setup` keeps only the person's choice and the game's folder. In
memory, the passphrase is held in a type that never shows it when it is printed, and whose
memory is wiped when it is dropped. Every passphrase the process reads is first registered
with the redactor, which then removes it from every answer and every log line, in the forms
that [the security model lists](security-model.md#what-the-redactor-removes). On macOS and
Linux, the program that shows the confirmation window is started without the environment
variable, and so are curl and the new program that `update` tries, on every system.

`sc-blackbox-mcp setup` and `sc-blackbox-mcp doctor --game` send the passphrase to the game
to test it. Both run only when their input and output are a terminal. That stops an agent
that starts them as a plain command, but not a program that runs as you: such a program can
open a terminal of its own and pass the check. `sc-blackbox-mcp update` checks nothing of
the kind. It only ever puts in place a newer release whose checksum matched.

## The confirmation window

`telemetry_trigger_action` sends one action, such as moving the landing gear. Against the
fake game it is sent at once. Against a real game, it is checked in this order:

1. The server was started with `--live`.
2. The server was started with `--live-actions` too.
3. The action is in the list the game itself sent, and a hold is asked only for an action
   the game lists as holdable.
4. The person pressed Confirm in a window on their own screen that names this one action.
5. The connection is still the one the window named.

The window is the operating system's own: a message box on Windows, a dialog through
`osascript` on macOS, `zenity` on Linux. Its default button is Cancel, and no answer within
20 seconds counts as Cancel. One window is shown at a time. When no window can be shown,
nothing is sent. The program always uses this window. Only the tests can hand it another
one, a stand-in that answers from a list.

## Capture files

A capture file is a recording of frames, in the SDK's own format.
`telemetry_capture_record` records one, `telemetry_capture_write_sample` writes one of
made-up frames, `telemetry_capture_inspect` and `telemetry_capture_frame` read one, and the
fake game can replay one. A capture is written
only at the full path the agent names. It is never written inside the game's folder, it
replaces no file unless the agent asks for that, and then only an earlier capture or an
empty file. One recording holds at most 20,000 frames or 30 seconds, and a file is read only
up to 256 MiB and 200,000 frames.

## What the build puts into the program

`build.rs` runs before the code is compiled:

1. It compiles CIG's schema files from `sdk/` with `protoc` into a description of the API,
   with the comments of the schema files kept. The reference tools answer from that, so
   they cannot say something other than the schema files.
2. It puts every guide under `guides/` into the program. Adding a guide is adding a file.
3. It puts every file of the skill under `skills/sc-blackbox/` into the program, for the
   command `skill`.

CIG's documents in `sdk/` are put in unchanged, for `sdk_docs`, and so is CIG's list of the
game's actions, for the fake game and the reference tools. So one program file holds
everything the server says, and it fits the program's version.

## The site

The site at <https://blackbox.development.sc> is the page a person sends their agent to.
`site/build.mjs` builds it into `site/dist` from this repository's own documents:
`site/page.md` with the parts it takes from `docs/install-for-agents.md` and `README.md`, the
pages under `docs/agents/`, the skill and `llms.txt`. The built files are
committed, and CI builds the site again and fails when they differ. The web server that
serves them is not in this repository: [site/serving.md](../site/serving.md) says what it
must send. [development.md](development.md#the-site) has the details.

## The release pipeline

A release starts when a maintainer pushes a tag such as `v0.2.0` with a message.
`.github/workflows/release.yml` then:

1. checks that the tag is the version in `Cargo.toml`, that the commit is on `main`, that
   the tag has a message and that `CHANGELOG.md` has a part for the version;
2. builds the program for Windows, for macOS on Apple silicon and on Intel, and for Linux,
   from the tagged commit, with nothing cached. It builds each program a second time in
   another folder, makes each archive twice on Linux, and stops when two builds differ: the
   same commit gives the same bytes ([development.md](development.md#rebuild-a-release));
3. signs the program for Windows with Microsoft Artifact Signing, signs the programs for
   macOS with an Apple Developer ID and has Apple notarize them, and notes the checksum of
   each from before, which the release's notes give;
4. measures the coverage of the tests, and writes the list of the Rust crates in the program
   (an SBOM, in the CycloneDX format);
5. writes the SHA-256 checksum of each file into `SHA256SUMS`;
6. has GitHub attest each file, and each program for Windows and macOS as it was built: a
   signed record that this workflow built it from that commit;
7. publishes the release with these files.

Only the two jobs that attest and publish may write anything. The job that signs for
Windows may get a token that signs in to Azure, which can sign files and nothing else, and
the job that signs for macOS may read the Developer ID and the notary service's key. Every
other job only reads.
[CONTRIBUTING.md](../CONTRIBUTING.md#how-a-release-is-made) has the steps for a
maintainer, and [install.md](install.md#check-your-download) says how you check a
download.

## How the parts are tested

The tests in `tests/` start the server in the same process, or the built program, and talk
to it as an MCP client does. Where they need a game, they start CIG's mock server. They
never use the real key store, the real window or a real game folder:
`tests/common/mod.rs` has the stand-ins. The fuzz targets in `fuzz/` feed made-up input to
the code that reads text from outside: the redactor, the reader of the game's profile and
the reader of addresses. [CONTRIBUTING.md](../CONTRIBUTING.md#what-ci-checks) says what CI
runs.

## What was not tried

The parts on this page were read from the code on 2026-12-19. What the program does with a
real game, the confirmation window on a screen, and anything on Windows or Linux by a person
were not tried: the tests run on all three systems, with stand-ins.
[live-mode.md](live-mode.md#what-was-tried) has the list.
