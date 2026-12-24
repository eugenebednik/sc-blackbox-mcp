# Changelog

This file says what changed in each version of SC Blackbox, newest first. Each version is
a release on <https://github.com/eugenebednik/sc-blackbox-mcp/releases>.

It keeps to [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the version
numbers keep to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.0] - 2026-12-24

If your agent has the skill, `sc-blackbox-mcp update` brings it up to date with the program.

If you built an app from the example `phone-dashboard`, take over the changes in its files
`src/dashboard-model.ts` and `src/server.ts`: see "Fixed".

### Added

- A new guide, [What the real game sends](guides/telemetry/real-game.md): what a real game sent
  and answered on 24 December 2026 with two ships, and what an app does about it. It covers
  switches, power, shields, warning lamps, quantum travel, the loss of the ship, a changed
  passphrase, which actions change a reading and which do not, and an order for the first try
  with the real game. `sdk_guide` gives it by the name `real-game`, and it is in the skill.

### Changed

- The flight of the fake game travels as a real ship did: during quantum travel its `speed`
  keeps the last value from before the travel, and the distance left falls at half the speed of
  light, in step with the time left. Before, `speed` rose to 1,050 m/s there. An app that shows
  `speed` as it is during quantum travel is wrong in the real game too: the new guide says how
  to measure it.
- The guides on actions, frames, the connection and testing point to the new guide where the
  real game differs from the fake one.

### Fixed

- The example `phone-dashboard` shows the ship's real speed during quantum travel: it measures
  how fast the distance left falls. Before, it showed `speed` as the game sends it, which stays
  at the last value from before the travel. The example `typescript` prints `no data` there.
- The example `phone-dashboard` no longer warns of an empty tank while the engines are off, when
  the game sends zero for hydrogen fuel, nor of the thrusters while the ship aligns for quantum
  travel or travels, when their light is lit in a healthy ship.

## [0.4.0] - 2026-12-23

If you use the example apps' `telemetry-client.ts` in an app of your own, copy it again: see
"The example apps" below. If your agent has the skill, `sc-blackbox-mcp update` brings it up
to date with the program.

### Added

- The fake game has a new scenario, `all_readings`: every reading of CIG's SDK has data,
  every number moves, every switch is on and off, and every state takes each of its values.
  Use it to see every part of an app filled. It is there in `telemetry_mock_start`, in
  `telemetry_capture_write_sample` and in a terminal, as
  `sc-blackbox-mcp mock --frames all_readings`. The flight stays the default.
- The fake game lists every action that CIG publishes: 194, up from 31, and seven can be
  held. 193 are from the list in CIG's Stream Deck plugin StarDeck, each with the category
  the game lists it under. One more, `v_master_mode_set_stealth`, only the SDK names: its
  category here is `mock`. A running game may list others: its own list is the one that
  counts.
- `sdk_reference_search` finds these actions by a word of the name or by the category, and
  `sdk_describe` shows one by its name, with no fake game started.
- `telemetry_actions` counts the actions of each category, so that you see what there is when
  the list is longer than the answer.
- When CIG releases a new SDK, the weekly check names every new reading, state and action in
  the issue it opens, to add to the fake game, and tests fail until the ones of the schemas
  are there. A second weekly check does the same for CIG's list of actions.
- Pages for five more AI assistants: Grok Build (the command `grok`), Google Antigravity,
  OpenCode, Kiro, and GitHub Copilot in Visual Studio. [The page for any other MCP
  client](docs/agents/other.md) says where eight more keep their servers. The pages follow the
  vendors' documentation of 23 December 2026. The commands that add the server were run on a
  Mac with Codex, Grok Build, Gemini CLI and OpenCode, and no conversation was tried. Each
  page says what was run.
- The page for GitHub Copilot has a part for GitHub Copilot CLI, the one for Codex has the
  steps for the ChatGPT desktop app, and the one for the JetBrains IDEs has the steps for
  JetBrains Air.
- [The testing guide](guides/telemetry/testing.md) says what to do when your app cannot
  reach the fake game because the agent's sandbox blocks it.
- `sc-blackbox-mcp update` also brings the skill up to date in the folders of Kiro and
  Google Antigravity.

### Changed

- The tools that change only the fake game or this server's own connection say so to the
  AI assistant (`destructiveHint` is false). Codex, by its source code, asked before each
  start of the fake game, or refused it when it was set never to ask.
- The descriptions of the fake game's settings are shorter. Codex drops the descriptions
  of all of a tool's settings when they are too long together, and two tools were over
  that limit. A test keeps every tool under it.
- `telemetry_mock_start` and `telemetry_mock_reconfigure` refuse an argument that would do
  nothing, such as `sample_count` without `frames` set to `sdk_sample`, and say which value
  it needs. They dropped it without a word. `OK` is no longer a value of `abort_code` and
  `list_actions_code`, because it is no error.
- `sdk_describe` shows the full name of an enum value as protobuf has it, such as
  `sc.game.telemetry.v1.TRIGGER_GAME_ACTION_STATUS_OK`, and takes that name too. The name
  with the enum in it still works.
- `sc-blackbox-mcp skill` refuses a folder that starts with `$HOME` or `%USERPROFILE%` as it
  was typed, and says what to type in your shell. It wrote the skill into a folder really
  named `$HOME`.
- The pages for the assistants that were there before follow the vendors' documentation of
  23 December 2026. Cursor has the product's new name, Grok Build. The page for Claude
  Desktop says to build an app in the Code tab, which can run it.

### Fixed

The passphrase:

- An answer has only a whole passphrase removed from it, and any part of one is treated
  like other text ([docs/security-model.md](docs/security-model.md#what-the-redactor-removes)).
- `sc-blackbox-mcp setup` sends the passphrase to test it only after Enter, `y` or `yes`.
  Ctrl-D at the question counted as yes, and so did any answer that did not start with "n".
- When the fake game refused a passphrase, the server forgot what your game had refused, and
  could send that passphrase to your game again within the 30 seconds. Each address now has
  a refusal of its own.
- After a game refused the passphrase, `telemetry_reconnect_now` promised to try the same
  one once more after 30 seconds and never did. Now it does, once. Closing a
  connection to a game while the passphrase is on its way waits up to 2 seconds for the
  answer, so that a refusal counts there too.
- An error about a passphrase argument of the wrong type no longer repeats what was given.
- `doctor` no longer names the passphrase in the key store as the one in use, and no longer
  sends it with `--game`, when the server would stop at an unusable
  `SC_BLACKBOX_TELEMETRY_PASSPHRASE` or an unreadable settings file.

The example apps:

- Both connect to the game itself, also when the computer has a proxy set (`http_proxy` and
  its like). They would have sent the passphrase through the proxy. [The guide for other
  languages](guides/telemetry/other-languages.md) shows the setting for Node, Python and C#.
  If you copied an example before, copy its `src/telemetry-client.ts` again.
- The phone dashboard asks again, or goes on watching the game's profile, when a second
  passphrase in a row is refused. `--forget-devices` says so when it could not unpair the
  devices. Ctrl-C at its first questions, and Ctrl-D at "Press Enter to start", stop it
  without an error text. It works at port 80. When too many pages are open, the next one says
  so and waits. A phone that slept gets the newest values, not all the old ones first.

Every assistant:

- The skill, the short block for agents, AGENTS.md and the installation steps no longer take
  the server for missing when an agent does not list its tools. Some agents load tools only
  when asked for them, so they say to search first.
- The page for Windsurf (Devin Desktop) removed the server from the wrong place, so it
  stayed. The page for Gemini CLI says who can still use it and how to trust a folder so
  that the server starts there. The pages for goose, Zed, Claude Desktop on Windows and
  GitHub Copilot name steps and settings that were missing or have changed.

Setup, and a real game:

- `sc-blackbox-mcp setup --game-folder` keeps the full path of the folder. A folder such as
  `LIVE` or `.` was kept as you typed it, and the server, which your agent starts in another
  folder, did not find the game's profile there. If you named a folder that way, run the
  command once more.
- After `--game-address`, `setup` and `doctor --game` name the address in the commands to
  run next. Without it the server goes to the game's usual address.
- `doctor --game` says so when the service demands no passphrase and none was sent. It said
  that the passphrase was accepted.
- On Linux, when the confirmation window cannot open because `DISPLAY` or `WAYLAND_DISPLAY`
  leads to no desktop session, the answer says so and what to set. It said that you had
  pressed Cancel. No action was sent in either case.

Reading telemetry:

- `telemetry_sample` says when it leaves changes out: `changes_left_out` is the number of
  changes after the first 60 of a field. It also ends when its time is over. With a long
  `interval_ms` it ran up to 5 seconds longer.
- `telemetry_frame` with `wait_ms` waits for a newer frame. It took the same frame, sent
  again, for a newer one.
- `telemetry_events` no longer skips an event that is logged at the moment it answers. With
  a `since` higher than every id of the new connection, it shows that connection's events and
  says that the ids started at 1 again. Leave `since` out after a new `telemetry_connect`.
- `telemetry_status` no longer says that a new stream has gone silent, or that the service
  ended it, when it has only just begun. When another program, such as a web server, listens
  at the address, it and `telemetry_probe` say so. They blamed the schemas, or took some web
  servers for the game.
- When the call of `telemetry_trigger_action` fails without an answer, it says that the action
  may have fired all the same, and not to send it again. It said to try once more.
- While `telemetry_reconnect_now` replaces a connection, `telemetry_status` no longer says for
  a moment that none is open.

The fake game and captures:

- `telemetry_mock_reconfigure` says that `corrupt_frames` applies to the next stream. It
  said the next frame, so a test with a client that was already connected damaged nothing
  and seemed to pass.
- The fake game keeps the actions you gave it while its list of actions fails or hangs, and
  lists them again afterwards. It cuts the blanks around its made-up passphrase, as CIG's
  client does. A call that fills in every argument with its default, or a text argument with
  an empty text, is no longer refused. `telemetry_mock_status` with `wait_for` ends its wait when the fake game
  is stopped.
- When the fake game replays a capture file or `frames_json`, no answer calls the data made
  up any more. The answers say that it must stay on this PC if it came from a real game.
- A capture with more than 200,000 frames is refused before it is read into memory. A small
  file filled with zeros could use up the memory.
- `overwrite` replaces only an earlier capture with something in it, or an empty file. An
  unfinished new capture is removed. No capture is written into the game's folder through a
  link that leads there. On Windows, a path through a link that leads to another computer is
  refused: this was tested with made-up links, not on a Windows computer.
- `telemetry_capture_record` ends when its time is over, also when the game hangs and does
  not open the stream. `telemetry_capture_inspect` answers for a damaged capture with very
  large numbers. `sc-blackbox-mcp mock --capture` refuses a file on another computer.

The reference, and updates:

- `sdk_docs` serves the two sections of CIG's documents whose heading has the word
  "License". `sdk_reference_search` finds a full name, such as
  `sc.game.telemetry.v1.VehicleState`, and the gRPC path of a call.
- `sc-blackbox-mcp update` brings a skill that several skills folders share through a link up
  to date once, and no longer says that you changed it. The version check and `update` stop
  curl as soon as an answer is larger than allowed.
- The documents say which switch of the version check removes `version-check.json`, and that
  releases stop after a transfer of the repository until the new owner can sign the
  programs.

## [0.3.4] - 2026-12-21

### Added

- SC Blackbox has a logo of its own: a fighter spaceship on the dial of an instrument, one
  stretch of the dial lit like a live reading. The fighter is the project's own drawing,
  not a ship of the game. The README and the front page of the site show it, and it is the
  icon of the Claude Code plugin, in place of the icon of development.sc.
  [logo/README.md](logo/README.md) says which file is for what. The release archives carry
  the two drawings that the README shows, in a folder `logo/` beside it.

## [0.3.3] - 2026-12-20

### Added

- Releases sign the programs for macOS with an Apple Developer ID and have Apple notarize
  them, so that macOS lets them start also after a download with a browser: the step that
  took the download mark off with `xattr` is no longer needed. The signature uses the
  hardened runtime and a secure timestamp, and gives the program the name
  `sc.development.blackbox`, the same in every release. As with the program for Windows,
  the release's notes give the checksums of the programs as they were built, and those
  programs have attestations of their own, so a rebuild can still be compared with them
  ([docs/development.md](docs/development.md#rebuild-a-release)).
  [docs/install.md](docs/install.md#check-your-download) says how to check the
  notarization with `codesign`. The program for Linux is not signed.

## [0.3.2] - 2026-12-20

### Added

- Releases sign the program for Windows with Microsoft Artifact Signing, so that Windows
  shows who published it. Microsoft says that Smart App Control lets a program with a valid
  signature run, and it refused the unsigned ones. The signature changes the program's
  bytes, so the release's notes give the checksum of the program as it was built, and that
  program has an attestation of its own: a rebuild can still be compared with it
  ([docs/development.md](docs/development.md#rebuild-a-release)). The programs for macOS
  and Linux are not signed yet.

## [0.3.1] - 2026-12-19

### Changed

- The documents say what `setup` and `doctor --game` check: that their input and output
  are a terminal, which a program that runs as you can pass too. They said "a terminal
  that a person opened". They also say that `update` checks nothing of the kind, and only
  puts in place a newer release whose checksum matched. Note N-6 of the security review is
  fixed.
- [docs/security-model.md](docs/security-model.md#what-you-cannot-expect) says, at "Your
  agent sees the answers", that text from outside reaches the agent as it is, and that the
  agent's model may read it as instructions. Note N-2 of the security review is fixed.
- [docs/security-model.md](docs/security-model.md#what-the-redactor-removes) names the
  forms of the passphrase that the redactor removes, and the ones it does not. It said only
  "also when it was escaped or cut". Note N-1 of the security review is fixed.
- The install pages and the pages for each agent show `sc-blackbox-mcp VERSION` where they
  show what the program prints, so that no release has to change them; they still showed
  0.1.0. A test fails when such output shows a number.
- The version is set in `Cargo.toml` alone. One command writes it into the plugin files, the
  Gemini extension's file and the skill, which each agent reads for itself, and a test names
  any of them that still has the old one: [CONTRIBUTING.md](CONTRIBUTING.md#how-a-release-is-made).
- The plugin's section in [docs/agents/claude-code.md](docs/agents/claude-code.md) says what
  happened when its lines were run against the public repository: the plugin installs and
  its server connects. It said the lines had never been run.

### Security

- curl and the new program that `update` tries are started without the environment variable
  `SC_BLACKBOX_TELEMETRY_PASSPHRASE`, as the confirmation window's program already was.
  Neither uses the passphrase, so neither gets it. Note N-3 of the security review is fixed.

## [0.3.0] - 2026-12-19

### Added

- A written security review of 0.2.0, in
  [docs/security-review.md](docs/security-review.md): which promises hold, what was found
  and its state. This release fixes the findings F-1 to F-5 below.
- CI measures branch coverage too, with a nightly Rust of a fixed day:
  [docs/development.md](docs/development.md#coverage) says how.

### Changed

- Each source file of the project starts with two SPDX lines: its copyright holder and
  its licence, the MIT License. A test fails for a file without them.

### Security

- Capture files stay on your computer. Your agent could name a capture path in a folder
  that another computer shares, and the program would read or write there; on Windows,
  looking at such a path also makes the system sign in to that computer. Now every capture
  tool refuses a path that starts with two slashes or backslashes before anything looks at
  it, and a path on a network drive or on a file system mounted from the network before
  any file there is opened.
- Captures are written only as `.bin` files. Your agent could have a capture written to
  any new file name, with lines in it that it chose through the fake game, such as a
  script or a settings file that another program reads. Now the tools that write a
  capture refuse a name that does not end in `.bin`, that starts with a dot or that holds
  a colon.
- The passphrase goes only to `127.0.0.1:2942` or the address you named, as the security
  model promises. Your agent could send it to another address of your computer at the
  game's port, such as `localhost`, `[::1]` or `127.0.0.2`. Now those are refused unless you
  named them with `--game-address`.
- Writing a capture follows no link. Another account of your computer could put a link at
  a capture's path while a recording with `overwrite` ran, and have the capture replace a
  file of yours. Now a new capture is made at once where nothing is, a capture that
  replaces another is a new file renamed over it, and a recording that got no frame
  removes only the file it made.
- The skill command follows no link. A skills folder from somewhere else, such as a
  cloned project, could hold links that made `sc-blackbox-mcp skill` write outside it.
  Now it refuses a link in the skill's folder, makes new files only where nothing is, and
  with `--replace` puts a new file in place of the old one.
- Size limits hold while a file is read. The game's profile is refused once more than
  8 MiB come in, also when the file grew after its size was asked, and `update` sets
  aside no more memory for the program in an archive than it reads.

## [0.2.0] - 2026-12-19

### Added

- A daily version check, on as it comes. Once a day at most, when your agent starts the
  server, the program asks `https://blackbox.development.sc/latest.json` which version is
  newest. It sends nothing about you or your game. When a newer version is out, your agent
  tells you once in the session, and `--version` and `doctor` say it too.
  `sc-blackbox-mcp setup --version-check off`, or the environment variable
  `SC_BLACKBOX_VERSION_CHECK=off`, switches it off.
- The command `update`. It downloads the newest release for your system, refuses unless
  its checksum is the one in the release's `SHA256SUMS`, puts the new program in place
  (on Windows too, while the old one runs) and brings the skill up to date. It runs only
  when you type it.
- The Claude Code plugin has an icon, for the list of plugins in Claude Code.

### Changed

- Releases are reproducible: the programs and the archives built from a release's commit
  have the same bytes wherever they are built with the same tools.
  [docs/development.md](docs/development.md#rebuild-a-release) says how to rebuild a
  release and compare it. Each release is built with Rust 1.100.1 and protoc 37.0, the
  program for Linux in a container image named by its digest, and the release workflow
  builds every program twice and stops when the two differ.
- All archives are made on Linux: the Windows archive with Info-ZIP zip in place of
  7-Zip, which makes it about 3% larger, and the others with GNU tar and gzip at its
  strongest level, which makes them a little smaller. The programs in them do not change.
  Their entries have the time of the commit and the owner 0.
- The pages that said the program sends nothing anywhere by itself now name the version
  check, and say how to switch it off.

### Fixed

- `telemetry_status` could say in one answer that the game's profile holds the same
  passphrase and, in `next`, to call again in a few seconds. It now reads the profile's
  second look once and gives both fields from it.

## [0.1.0] - 2026-12-19

The first release.

### Added

- The program `sc-blackbox-mcp`, ready-made for Windows, for macOS on Apple silicon and on
  Intel, and for Linux. It is an MCP server with 28 tools for CIG's Star Citizen SDK,
  release sc-5.0.4: the API reference of the game telemetry, CIG's documents, this
  project's guides, a fake game to build and test against, capture files, and a
  connection to the game.
- The fake game is the default. Reading your own game needs `--live`. Sending an action to
  it needs `--live-actions` as well, and your press of Confirm in a window for each action.
- The commands `setup`, `doctor`, `mock` and `skill`. `setup` keeps your game's passphrase
  out of the agent's reach.
- The skill `sc-blackbox`, which the program writes into an agent's skills folder, and
  install pages for 12 agents.
- Two example apps: a telemetry client in TypeScript, and a dashboard for a phone on the
  home network.
- With each release: a SHA-256 checksum and a build provenance attestation for every file,
  the list of the Rust crates the program is built from (an SBOM), and the coverage of
  the tests.

[Unreleased]: https://github.com/eugenebednik/sc-blackbox-mcp/compare/v0.5.0...HEAD
[0.5.0]: https://github.com/eugenebednik/sc-blackbox-mcp/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/eugenebednik/sc-blackbox-mcp/compare/v0.3.4...v0.4.0
[0.3.4]: https://github.com/eugenebednik/sc-blackbox-mcp/compare/v0.3.3...v0.3.4
[0.3.3]: https://github.com/eugenebednik/sc-blackbox-mcp/compare/v0.3.2...v0.3.3
[0.3.2]: https://github.com/eugenebednik/sc-blackbox-mcp/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/eugenebednik/sc-blackbox-mcp/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/eugenebednik/sc-blackbox-mcp/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/eugenebednik/sc-blackbox-mcp/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/eugenebednik/sc-blackbox-mcp/releases/tag/v0.1.0
