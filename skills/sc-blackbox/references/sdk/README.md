# CIG's schema files

This file is the only file in this folder that sc-blackbox-mcp wrote. Every other file here
is an unchanged copy from the Star Citizen SDK by Cloud Imperium Games, release tag
`sc-5.0.4` of <https://github.com/cig-oss/starcitizen-sdk>.

| File here | File in the SDK release |
|---|---|
| `LICENSE` | `LICENSE` |
| `NOTICE` | `NOTICE` |
| `proto/sc/game/telemetry/v1/api.proto` | `crates/sc-telemetry-proto/proto/sc/game/telemetry/v1/api.proto` |
| `proto/sc/game/telemetry/v1/types.proto` | `crates/sc-telemetry-proto/proto/sc/game/telemetry/v1/types.proto` |

The copies are covered by CIG's Star Citizen Developer Terms and Licence, which is the file
`LICENSE` here, and by CIG's `NOTICE` beside it. They are not the licence of
sc-blackbox-mcp's own files.

The two `.proto` files are the schema of the telemetry API: every message, field, enum and
call. The server's tools `sdk_reference_search` and `sdk_describe` answer from the same two
files, so use the tools to look something up and these files when an app needs the schema
itself.

## When an app needs the schema files

1. Copy the folder `proto` into the app as it is. `api.proto` imports the other file by the
   path `sc/game/telemetry/v1/types.proto`, so the folder `proto` is the import root.
2. Put `LICENSE` and `NOTICE` beside the copies, unchanged.
3. Say in the app's README that the files are from the Star Citizen SDK, release `sc-5.0.4`.
4. Do not change the copies. When the game is patched, take the files of the new release.
