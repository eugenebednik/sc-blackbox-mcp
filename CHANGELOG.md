# Changelog

This file says what changed in each version of SC Blackbox, newest first. Each version is
a release on <https://github.com/eugenebednik/sc-blackbox-mcp/releases>.

It keeps to [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the version
numbers keep to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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

[Unreleased]: https://github.com/eugenebednik/sc-blackbox-mcp/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/eugenebednik/sc-blackbox-mcp/releases/tag/v0.1.0
