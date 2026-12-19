# What is in this folder

This file is the only file in this folder that sc-blackbox-mcp wrote. Every other file is an
unchanged copy from the Star Citizen SDK by Cloud Imperium Games, release tag `sc-5.0.4` of
<https://github.com/cig-oss/starcitizen-sdk>, taken from the release archive
`starcitizen-sdk-sc-5.0.4`. Each copy keeps the path it has in the SDK.

The copies are covered by CIG's Star Citizen Developer Terms and Licence, which is the file
`LICENSE` in this folder, and by CIG's `NOTICE` beside it. Both are copied unchanged. They
are not the licence of sc-blackbox-mcp's own code.

No copy was changed. The SHA-256 of each file, as released:

| File | SHA-256 |
|---|---|
| `LICENSE` | `0c8c5653507da2702ba365acb91acfc7faa9aba90262e61e332877b484e52cfa` |
| `NOTICE` | `2768e0b52437138d59fc10339c6837956302ba7eb9d89cd0b0b38fa206da678f` |
| `README.md` | `e7538d1fadccf0b14b3556e232932c172eb7da8964b7890f0912a199047aaaca` |
| `SCHEMAS.md` | `0861888deaf8592d4e7469ea3dd77b44ef8f1ffa8e9bfa5949cf62603ea4e9fd` |
| `SDK_VERSION.md` | `c62ae229b850cc0760a55c16803f240699d90cc98f7ca48c8e14d9ac47d53190` |
| `TRADEMARKS.md` | `874e98a3561d73e3460ecdb3fd2d87b7bf2bab6d841a05ff2c9b5958b52c6e49` |
| `CONTRIBUTING.md` | `6036496d329f6f91767b5b8048b82c25f3f176e5c1b292e389756434141c59ce` |
| `docs/telemetry-service.md` | `262e4fb35629b3861426a6ac44fb034d73174c853008ed67287dd263d71d48af` |
| `docs/rust-crates.md` | `831fd72eaf2f9ee597df4cb7b7c2889e604a054184bed38fadfb34f56d596dea` |
| `crates/sc-telemetry-proto/proto/sc/game/telemetry/v1/api.proto` | `85c348cc15324809d43e403554faf7ef18e73f792a7d3105b565582a6a8b1544` |
| `crates/sc-telemetry-proto/proto/sc/game/telemetry/v1/types.proto` | `52d0aa4ed484207633dca653a7a72a3fbc09ceac88e0cec52b2a4676f3c22eca` |

A test (`tests/sdk_copies.rs`) fails when a file here no longer has its hash.

## What these copies are used for

- The two `.proto` files are compiled at build time, with their comments, into a descriptor
  set that is embedded in the program. The tools `sdk_reference_search` and `sdk_describe`
  answer from it.
- The documents are embedded as text. The tool `sdk_docs` returns them by heading.

## What was not copied

Nothing else from the SDK is in this repository: not the Telemetry Viewer, not the files
under `assets/`, not the picture `docs/images/telemetry-options.png` that
`docs/telemetry-service.md` shows, and not `CLA.md`, `SECURITY.md` or the third-party licence
lists. The SDK's four Rust crates are not copied either: the build fetches them from CIG's
repository at the same tag (see `Cargo.toml`).

## Updating to a new SDK release

The guide `guides/general/updating-the-sdk.md` in this project's repository has every step,
with the commands to type and what they print. In short:

1. Copy the same files from the new release into a new folder `sdk/<tag>/`, unchanged.
2. Write that folder's `PROVENANCE.md` with the new hashes.
3. Point `build.rs`, the module's document list and the four crate tags in `Cargo.toml` at
   the new tag.
