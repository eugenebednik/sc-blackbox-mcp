---
title: Adding an API to this server
summary: Read this only when you extend SC Blackbox itself. How a second API of the SDK becomes a module with its reference, documents, guides and tools.
order: 90
---
# Adding an API to this server

This guide is for people who work on SC Blackbox itself. If you are building an app, you
do not need it.

CIG's SDK has one API today, game telemetry. When it gets another, the server takes it as
one more module. The five generic tools (`sdk_overview`, `sdk_reference_search`,
`sdk_describe`, `sdk_docs`, `sdk_guide`) then cover the new API without any change.

The test `tests/second_api.rs` does all of this with a made-up API called "beacon". Read it
beside this guide: it is the proof that the steps work.

## 1. Copy the API's files from the SDK, unchanged

Put the schema files and the documents under `sdk/<release>/`, each under the path it has
in the SDK. CIG's `LICENSE` and `NOTICE` are already beside them for the release in use; a
new release gets its own folder with both files.

Add each file with its SHA-256 to `sdk/<release>/PROVENANCE.md`. The test
`tests/sdk_copies.rs` fails when a copy no longer has its checksum.

Never change a copied file. A correction belongs in a guide, with the file and line it is
about.

## 2. Compile the schemas

Add one entry to `SCHEMA_SETS` in `build.rs`:

```rust
SchemaSet {
    output: "beacon.desc",
    proto_root: "sdk/<release>/<folder that the imports start from>",
    files: &["<package path>/api.proto"],
},
```

The build runs `protoc` with `--include_source_info`, so the comments of the schema files
reach `sdk_reference_search` and `sdk_describe`.

## 3. Write the module

Make a folder `src/<id>/` and implement the trait `ApiModule` from `src/api.rs`:

| Method | What it returns |
|---|---|
| `id` | A short lowercase id, such as `beacon`. Every tool of the module starts with it. |
| `title`, `summary` | The API's name, and one or two sentences about it, for `sdk_overview`. |
| `sdk_release` | The SDK release the files were copied from. |
| `descriptor_set` | The bytes that step 2 compiled: `include_bytes!(concat!(env!("OUT_DIR"), "/beacon.desc"))`. |
| `documents` | The SDK's documents, each a `Document` with an id, a title and the copied text. |
| `guides` | `embedded_guides(self.id())`: the files in `guides/<id>/`. |
| `tools` | The module's tools. |
| `first_steps` | The first calls to make, for `sdk_overview`. |
| `beyond_the_schemas` | Optional. Where an agent finds the names that are not in the schemas, such as those of the SDK's crates. `sdk_describe` and `sdk_reference_search` add it to an answer that found nothing. |

`src/telemetry/mod.rs` is the model.

## 4. Register it

In `build_server` in `src/cli.rs`, beside the telemetry module:

```rust
registry.register(Arc::new(BeaconModule::new(env.clone())))?;
```

`register` refuses a module whose id is taken or reserved (`general`, `sdk`), whose
descriptor set does not decode, or whose tool names are not portable, start with `sdk_`, or
are taken.

## 5. Write its tools so that every client accepts them

The rules are checked by `tests/protocol.rs` for every tool:

- The name is lowercase letters, digits and underscores, at most 64 characters, and starts
  with the module's id.
- The description starts with "Use this" and says when to use the tool and what comes
  back.
- Arguments are built with `ArgSpec` (`src/tool.rs`): `string`, `integer`, `boolean`,
  `string_list`, `integer_list`, `object_list`, with `.required()` and `.choices(...)`.
  Every argument has a description. The schema that comes out is plain JSON Schema with an
  object at its root.
- A failure is a `ToolError` with two texts: what happened, and what to do next.
- Mark a tool that changes nothing with `.read_only()`.

## 6. Keep this project's rules

They hold for every API:

- The fake stand-in is the default. A real game needs `--live`.
- Anything that acts in a real game needs `--live-actions` and one confirmation by the
  person, in a window, for every single action.
- A secret of a real game is never a tool argument and appears in no answer, log line or
  error. Every answer passes the redactor.
- The server sends nothing about the person or their game anywhere. Its only request of
  its own is the daily version check to the project's site, which can be switched off
  (`src/version.rs`). Only `sc-blackbox-mcp update`, typed by a person, downloads
  anything.
- Tests use stand-ins from `tests/common/mod.rs` for the key store and the confirmation
  window. They never touch the real ones.

## 7. Write its guides

Add files to `guides/<id>/`. Each file is one guide, and adding a guide is adding a file:
`guides/README.md` says how. Write only what you saw work, give each number with the file
and line it comes from, and say what was not tried.

## 8. Check

```
cargo fmt --check
cargo clippy --all-targets
cargo test
```

Then start the server and call `sdk_overview`: the new API must be listed with its
documents, guides and tools.
