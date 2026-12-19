# Changelog

This file says what changed in each version of SC Blackbox, newest first. Each version is
a release on <https://github.com/eugenebednik/sc-blackbox-mcp/releases>.

It keeps to [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the version
numbers keep to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- Each source file of the project starts with two SPDX lines: its copyright holder and
  its licence, the MIT License. A test fails for a file without them.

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

[Unreleased]: https://github.com/eugenebednik/sc-blackbox-mcp/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/eugenebednik/sc-blackbox-mcp/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/eugenebednik/sc-blackbox-mcp/releases/tag/v0.1.0
