# What is in this folder

This file is the only file in this folder that the example wrote. Every other file is an
unchanged copy from the Star Citizen SDK by Cloud Imperium Games, release tag `sc-5.0.4` of
<https://github.com/cig-oss/starcitizen-sdk>. Each copy keeps the path it has in the SDK.

The copies are covered by CIG's Star Citizen Developer Terms and Licence, which is the file
`LICENSE` in this folder, and by CIG's `NOTICE` beside it. Both are copied unchanged. They
are not the licence of the example's own code.

No copy was changed. The SHA-256 of each file, as released:

| File | SHA-256 |
|---|---|
| `LICENSE` | `0c8c5653507da2702ba365acb91acfc7faa9aba90262e61e332877b484e52cfa` |
| `NOTICE` | `2768e0b52437138d59fc10339c6837956302ba7eb9d89cd0b0b38fa206da678f` |
| `crates/sc-telemetry-proto/proto/sc/game/telemetry/v1/api.proto` | `85c348cc15324809d43e403554faf7ef18e73f792a7d3105b565582a6a8b1544` |
| `crates/sc-telemetry-proto/proto/sc/game/telemetry/v1/types.proto` | `52d0aa4ed484207633dca653a7a72a3fbc09ceac88e0cec52b2a4676f3c22eca` |

The example's tests fail when a file here no longer has its hash.

## What the copies are used for

The two `.proto` files are the schemas of the game's telemetry service. The example loads
them when it starts, as they are, and generates no code from them.

## Updating to a new SDK release

The schemas can change with each game patch (see `SCHEMAS.md` in the SDK). To move to a new
release, copy the same four files from it into a new folder `sdk/<tag>/`, write the new
hashes into that folder's `PROVENANCE.md`, and change `SDK_RELEASE` and `PROTO_ROOT` in
`src/telemetry-client.ts`.
