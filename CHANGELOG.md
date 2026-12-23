# Changelog

This file says what changed in each version of SC Blackbox, newest first. Each version is
a release on <https://github.com/eugenebednik/sc-blackbox-mcp/releases>.

It keeps to [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the version
numbers keep to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- The fake game has a new scenario, `all_readings`: every reading of CIG's SDK has data,
  every number moves, every switch is on and off, and every state takes each of its values.
  Use it to see every part of an app filled. It is there in `telemetry_mock_start`, in
  `telemetry_capture_write_sample` and in a terminal, as
  `sc-blackbox-mcp mock --frames all_readings`. The flight stays the default.
- The fake game lists every action that CIG's SDK names: 36, up from 31. New are
  `v_flight_advanced_hud_toggle`, `v_ifcs_reset_gmeter_max`, `v_master_mode_set_scm`,
  `v_master_mode_set_stealth` and `v_operator_mode_cycle_forward`. A running game may list
  more: only the game has the full list.
- When CIG releases a new SDK, the weekly check names every new reading, state and action in
  the issue it opens, to add to the fake game, and tests fail until the ones of the schemas
  are there.

### Changed

- The tools that change only the fake game or this server's own connection say so to the
  AI assistant (`destructiveHint` is false). Codex, by its source code, asked before each
  start of the fake game, or refused it when it was set never to ask.
- The descriptions of the fake game's settings are shorter. Codex drops the descriptions
  of all of a tool's settings when they are too long together, and two tools were over
  that limit. A test keeps every tool under it.

### Fixed

- An answer has only a whole passphrase removed from it, and any part of one is treated
  like other text ([docs/security-model.md](docs/security-model.md#what-the-redactor-removes)).
- The example apps connect to the game itself, also when the computer has a proxy set
  (`http_proxy` and its like). They would have sent the passphrase through the proxy.
  [The guide for other languages](guides/telemetry/other-languages.md) shows the setting
  for Node, Python and C#. If you copied an example before, copy its
  `src/telemetry-client.ts` again.
- The phone dashboard asks again, or goes on watching the game's profile, when a second
  passphrase in a row is refused. `--forget-devices` says so when it could not unpair the
  devices. Ctrl-C and Ctrl-D at its first questions stop it without an error text. It works
  at port 80. When too many pages are open, the next one says so and waits. A phone that
  slept gets the newest values, not all the old ones first.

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

[Unreleased]: https://github.com/eugenebednik/sc-blackbox-mcp/compare/v0.3.4...HEAD
[0.3.4]: https://github.com/eugenebednik/sc-blackbox-mcp/compare/v0.3.3...v0.3.4
[0.3.3]: https://github.com/eugenebednik/sc-blackbox-mcp/compare/v0.3.2...v0.3.3
[0.3.2]: https://github.com/eugenebednik/sc-blackbox-mcp/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/eugenebednik/sc-blackbox-mcp/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/eugenebednik/sc-blackbox-mcp/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/eugenebednik/sc-blackbox-mcp/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/eugenebednik/sc-blackbox-mcp/releases/tag/v0.1.0
