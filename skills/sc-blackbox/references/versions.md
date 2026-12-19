---
title: Versions and game patches
summary: Read this before you release a client, and when the game was patched. How to pin to an SDK release, what may change between patches, and how to build a client that survives a patch.
order: 40
---
# Versions and game patches

## One SDK release matches one game version

"Each SDK release matches one game version. `SDK_VERSION.md` names the game version that this
copy of the SDK was taken from. Use the SDK release that matches the game version you play."
(SDK, `SCHEMAS.md`, lines 15 to 17)

A release has a tag: "The tag is `sc-` and the game version" (SDK, `docs/rust-crates.md`,
line 21).

This server is built against one SDK release. `sdk_overview` names it under `sdk_release`:
today `sc-5.0.4`. Everything its reference tools, documents and `telemetry_client_constants`
return comes from that release. For a newer game, the person needs a newer release of this
server, from <https://github.com/eugenebednik/sc-blackbox-mcp/releases>.

## What may change

- **The schemas.** "Telemetry schemas are versioned and may change between game patches
  without notice. Pin to a schema version and expect breaking changes." (`SCHEMAS.md`, lines
  3 to 4)
- **Inside one schema version**, which is the package name `sc.game.telemetry.v1`: "a game
  patch can add fields, deprecate fields and reserve the numbers of removed fields. A new
  package version, such as `v2`, marks a change that breaks existing clients." (`SCHEMAS.md`,
  lines 19 to 21)
- **The list of actions.** It comes from the running game. Read it each time the client
  connects, and never write action names into the code as a fixed list.
- **The interfaces themselves.** "RSI may change or retire interfaces, fields or commands.
  We will give advance notice of material changes where practicable. Stop using retired
  functionality." (SDK, `LICENSE`, line 61)
- **Where the game keeps the passphrase.** CIG's documents say only that the game "saves it
  in your profile". The file's place and its row are known from CIG's Stream Deck plugin
  (guide `passphrase`). Check them again after a patch.

## Pin a Rust client

"Pin the dependency to the tag of the SDK release that matches your game version. ... Use
the same tag for all the SDK crates." (`docs/rust-crates.md`, lines 20 to 22) For release
`sc-5.0.4`:

```toml
[dependencies]
sc-telemetry-client = { git = "https://github.com/cig-oss/starcitizen-sdk", tag = "sc-5.0.4" }
sc-field-catalog = { git = "https://github.com/cig-oss/starcitizen-sdk", tag = "sc-5.0.4" }
tokio = { version = "1", features = ["macros", "rt-multi-thread", "time"] }

[dev-dependencies]
sc-telemetry-mock = { git = "https://github.com/cig-oss/starcitizen-sdk", tag = "sc-5.0.4" }
```

The crates are not on crates.io. They need Rust 1.88 or later and the Protocol Buffers
compiler `protoc` on the `PATH` (`docs/rust-crates.md`, lines 18 and 35 to 39). This
server's own `Cargo.toml` pins the SDK crates in the same way, with this tag.

## Pin a client in another language

Copy the two schema files of the release into the project, unchanged, each under the path
it has in the SDK:

```
crates/sc-telemetry-proto/proto/sc/game/telemetry/v1/api.proto
crates/sc-telemetry-proto/proto/sc/game/telemetry/v1/types.proto
```

Put CIG's `LICENSE` and `NOTICE` beside them, unchanged: "Include this licence and required
notices with every copy. Identify changes." (`LICENSE`, line 13) Write down the release tag
and a checksum of each file. `sdk/sc-5.0.4/PROVENANCE.md` of the example
`examples/phone-dashboard` shows one way, and its test fails when a copy was changed (guide
`building-apps`, "Where the example's files are").

## Build a client that survives a patch

- Read the frame so that a field you do not know is ignored. Generated protobuf code does
  that by itself.
- Expect an enum value you do not know. Show it as unknown, do not crash. The SDK's field
  catalog shows `UNKNOWN` for it.
- Treat the action status `UNSPECIFIED` (0) as "not fired". A newer game may send a status
  your client does not know.
- Take the list of actions from the game at run time.
- Keep "no data" apart from zero (guide `frames`), so that a part the game stops sending
  shows as "—" and not as a wrong 0.
- Say in the app which game version it was built for.

## When the game was patched

1. Get the SDK release with the new tag, and the release of this server that is built
   against it. `sdk_overview` must name the new tag.
2. Rust: change the tag in `Cargo.toml` for all the SDK crates and build. The build of
   `sc-field-catalog` "fails if a field path in `fields.toml` doesn't exist in the schemas"
   (`docs/rust-crates.md`, lines 251 to 252), so a removed field shows at once.
3. Other languages: copy the new schema files into a new folder and compare them with the
   old ones.
4. Look up every field your client reads with `sdk_describe`, and every catalog id with
   `telemetry_field_catalog`.
5. Run your tests against the fake game.
6. Try it once with the real game before you tell others to update.

"Read SCHEMAS.md before you release a client. The schemas can change in each game patch."
(`docs/rust-crates.md`, lines 317 to 318)
