# Contributing to SC Blackbox

This page is for you if you want to change this project: correct a mistake, improve a
document, add a tool.

Three words come up all over it. The server is this project's program, `sc-blackbox-mcp`.
An agent is an AI coding assistant, which starts the server and talks to it. CIG is Cloud
Imperium Games, the company that makes Star Citizen and the SDK that this project builds
on.

Everyone who takes part here, in issues, pull requests and anywhere else in this project,
keeps to the [Code of Conduct](CODE_OF_CONDUCT.md). A report about someone's conduct goes
through the contact page at <https://eugenebednik.com>, never into an issue.

Two things go another way than this page describes:

- A security problem is never an issue and never a pull request.
  [SECURITY.md](SECURITY.md) says how to report it privately.
- Before a larger change, such as a new tool or a change in how the server behaves, open an
  issue and say what you plan, so that you do not build something that cannot be taken in.
  A small fix needs no issue.

## A first change

If you look for something small to start with, any of these is a good first change:

- An issue with the label `good first issue`, at
  <https://github.com/eugenebednik/sc-blackbox-mcp/labels/good%20first%20issue>. Each one
  says what to change and how to tell that it worked. The list may be empty: then take one
  of the two below.
- A step that a page marks as not tried, on a system that you have. Many steps were not
  tried on Windows or Linux yet. Try it, and send what it printed: in an issue of the kind
  "Problem in a document", or in a pull request that corrects the page. Leave out every
  passphrase.
- A sentence in a document that is no longer true, or that is hard to follow.

## Set up, build and test

You need Git, Rust and the Protocol Buffers compiler, `protoc`, which the build uses to
compile CIG's schema files.

1. See that Rust and `protoc` are there:

   ```
   cargo --version
   protoc --version
   ```

   ```
   cargo 1.100.1 (3acc79c0c 2026-11-05) (Homebrew)
   libprotoc 37.0
   ```

   Your versions may differ. Rust must be at least the version that the line `rust-version`
   in `Cargo.toml` names.

   If `cargo` is not found, install Rust from <https://www.rust-lang.org/tools/install>.
   If `protoc` is not found, install it with Homebrew on a Mac (`brew install protobuf`) or
   with apt on Debian and Ubuntu (`sudo apt install protobuf-compiler`). On Windows,
   download `protoc-37.0-win64.zip` from
   <https://github.com/protocolbuffers/protobuf/releases>, unpack it, and add its folder
   `bin` to your `PATH`. The builds for this page used the `protoc` from Homebrew. The apt
   and the Windows way were not tried.

2. Make your own copy of the repository on GitHub: open
   <https://github.com/eugenebednik/sc-blackbox-mcp> and press **Fork**. Then fetch your
   copy, with your account name in place of `YOUR-ACCOUNT`:

   ```
   git clone https://github.com/YOUR-ACCOUNT/sc-blackbox-mcp
   cd sc-blackbox-mcp
   ```

   This step was not tried with a fork yet.

3. Build the program:

   ```
   cargo build --locked
   ```

   It worked if the last line starts with `Finished`:

   ```
   Finished `dev` profile [unoptimized + debuginfo] target(s) in 20.18s
   ```

   The first build needs the internet. It fetches the crates, among them CIG's four SDK
   crates from CIG's repository on GitHub.

4. Run the tests, so that you know the state you start from:

   ```
   cargo test --locked
   ```

   It prints many lines. It worked if every line that starts with `test result:` says `ok`
   and `0 failed`, like this one:

   ```
   test result: ok. 78 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.15s
   ```

   The tests need no game. They use the fake game: a stand-in for the game, part of CIG's
   SDK, that sends made-up data.

5. Make a branch for your change, named after it:

   ```
   git switch -c fix-the-speed-example
   ```

   ```
   Switched to a new branch 'fix-the-speed-example'
   ```

6. When your change is done, run what CI runs. CI is the set of checks that GitHub runs on
   every pull request.

   ```
   cargo fmt --check
   cargo clippy --all-targets --locked -- -D warnings
   cargo test --locked
   ```

   `cargo fmt --check` prints nothing when the code is formatted. If it prints something,
   run `cargo fmt` and it formats the code for you. `cargo clippy` ends with a line that
   starts with `Finished`. If it ends with `error`, the lines above say which line of code
   to change and how.

7. If you changed a document, check its links as well. This needs Node.js 22.18 or newer.

   ```
   node scripts/ci/check-links.mjs
   ```

   It worked if the last line is:

   ```
   Every checked link resolves.
   ```

   Otherwise each line above it names a file, a line and a link that leads nowhere.

Steps 1 and 3 to 7 were run on a Mac on 2026-12-18. Nothing was run on Windows or Linux.

[docs/development.md](docs/development.md) has the rest: the examples' tests, the check of
the documents against the program, the copies in the skill, and how to add an API. When CIG
releases a new version of its SDK, the guide
[guides/general/updating-the-sdk.md](guides/general/updating-the-sdk.md) has every step of
the move.

## What a good pull request is

- It makes one change. A fix and a clean-up of something else are two pull requests. One
  change can be reviewed in one sitting, and undone without undoing anything else.
- Its description says what changes and why, in words that somebody can follow without
  reading the code.
- It says how you tested it: what you ran, on which system, and what you could not try.
  "Not tried on Windows" is a good sentence. A guess written down as a result is not.
- It has a test when it changes what the program does, so that a later change cannot undo
  yours unnoticed.
- It keeps the documents in step. A new or changed tool gets its section in
  `docs/tools.md`. After a change to a guide or to a page for agents, the copies in the
  skill are written again. After a change to a page that the site shows, the site is built
  again. [docs/development.md](docs/development.md) has the line to type for each, and CI
  fails when one was forgotten.
- Its text for people is written the way the documents here are: "you", short sentences,
  plain words, each term explained where it first appears. A step says what to type, shows
  what comes back, copied from a real run, and says how to tell that it worked.

What you send becomes part of the project under its licence, the MIT License in
[LICENSE](LICENSE). So send only what you wrote yourself or have the right to give. By
sending a pull request, you confirm what the
[Developer Certificate of Origin 1.1](https://developercertificate.org/) says, in short:
you wrote the change, or have the right to send it under the project's licence, and you
know that it and your account name stay public. You do not need to add a `Signed-off-by`
line to your commits.

You answer for what you send, whatever you wrote it with. You do not have to say which
tools you used, and commits, code and documents here carry no line that credits a tool.

## Coding standards

Code here keeps to the usual style of its language. CI checks what a tool can check, on
every pull request, and a pull request that fails a check is not merged.

| Code | The standard | What checks it |
|---|---|---|
| Rust: `src/`, `tests/`, `build.rs` | The [Rust Style Guide](https://doc.rust-lang.org/style-guide/), as `rustfmt` writes it, with no settings of its own. clippy's default lints, with every warning an error. A doc comment on every public item (`#![warn(missing_docs)]` in `src/lib.rs`). | `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings`, in the job `rust`. |
| Rust: `fuzz/` | The same as above. It is a crate of its own, so the two commands above do not reach it. | The workflow `fuzz` builds it. Run `cargo fmt` in `fuzz/` yourself. |
| TypeScript: the two examples | TypeScript's strict mode, with `noUncheckedIndexedAccess`, and only the syntax that Node.js runs without a build step (`erasableSyntaxOnly`). Each example's `tsconfig.json` has the settings. | `npm run typecheck`, in the job `examples`. |
| JavaScript and Python: `scripts/` and `site/` | Plain scripts for Node.js 22.18 or newer and Python 3.8 or newer, with no package beyond what the language brings. Each says at its top what it does and how to run it. | The job `documents` runs them. No tool checks their style: the review does. |

Four rules hold for all of it:

- Each source file starts with two lines that name its copyright holder and its licence,
  as SPDX tags in the file's comment syntax, after a `#!` line or the doctype if it has
  one. `tests/source_headers.rs` fails for a file without them, and says which:

  ```
  // SPDX-FileCopyrightText: 2026 eugenebednik and contributors
  // SPDX-License-Identifier: MIT
  ```

- `unsafe` Rust only where there is no safe way, with a `// SAFETY:` comment that says why
  it is sound, like the one in `src/confirm.rs`.
- An exception to a lint stands where it applies, as `#[allow(...)]` on that one item, and
  stays rare. Say why in the pull request.
- The program starts another program only by its full path, with each piece of text as
  an argument of its own, never through a shell. That is how it starts the confirmation
  window on macOS and Linux.

## The test policy

Tests go into the automated suite: `cargo test` for the program, `npm test` for an
example. CI runs both on every pull request that can change them.

- **New functionality comes with tests.** A new tool, a new argument, a new command, a new
  API module, and every change in what a tool answers or refuses, comes with tests in the
  same pull request. A pull request that adds such functionality without tests is not
  merged.
- **A bug fix comes with a regression test** that fails before the fix and passes after
  it, where that is practical. Where it is not, for example when only a real game shows the
  bug, the pull request says why.
- **A rule built into the code keeps its test.** `tests/live_rules.rs` tests the limits on a
  real game and on the passphrase. A change near one of them keeps those tests passing, and
  adds one for what it changes.
- **Tests use stand-ins and made-up data**, as rules 4 and 5 below say.

## Rules that may not be broken

A pull request that breaks one of these is not merged, whatever else it does. Rules 1 to 4
come from the licence under which CIG lets everybody use its SDK,
[sdk/sc-5.0.4/LICENSE](sdk/sc-5.0.4/LICENSE). This project cannot decide otherwise.

1. The limits built into the server stay. The fake game is the default, and a real game
   needs `--live`. An action reaches a real game only with `--live-actions`, and only after
   the person confirmed that one action in a window on their own screen. Nothing skips that
   window. The passphrase of a real game never passes through the agent. The server sends
   nothing about the person or their game anywhere: its only request of its own is the daily
   version check to the project's site, which can be switched off. A capture of a real game
   stays on the person's computer.
   Sections 4 and 5 of the licence ask for this: the player controls each action, and
   telemetry stays on the player's device.
2. The project stays free and keeps its own name. It has no fee, no advertising, no
   sponsorship and no paid extra (section 2). The names "Star Citizen", "Star Citizen SDK"
   and "Telemetry Viewer" are in no name that this project gives: not the program's, a
   tool's, a package's or a file's. A sentence may say that something is for Star Citizen.
   No logo and no artwork of CIG or of the game comes into the repository (section 3).
3. CIG's files stay as CIG released them. The folders named `sdk` hold copies of files
   from CIG's SDK and from CIG's Stream Deck plugin, and [LICENSING.md](LICENSING.md) lists them. Never change one, and never
   remove CIG's licence or notice from beside them (section 1). `cargo test` fails when one
   differs.
4. No secrets and no player data come into the project. That means no passphrase, key or
   token, no capture and no log of a real game, and no name of a player. It holds for code,
   tests, documents, issues and pull requests (sections 4 and 5). Data in a test is made up
   or comes from the fake game.
5. Tests use stand-ins. No test touches your system's key store, where a real passphrase is
   kept. No test shows the real confirmation window or reads a real game folder.
   `tests/common/mod.rs` has the stand-ins: `MemoryStore`, `ScriptedConfirm` and
   `MadeUpGame`. A stand-in for the confirmation window exists in test code only, never in
   the program.
6. A weakness in the game or in CIG's SDK is not written down here: not in code, a test, a
   document, an issue or a commit message. It goes to CIG, privately.
   [SECURITY.md](SECURITY.md) has the address.
7. No names of real people. In code, documents and metadata a person is named by their
   GitHub account.

## What CI checks

CI runs on every pull request and on every push to `main`. These are its jobs:

| Job | What it does | The same on your computer |
|---|---|---|
| `rust` | On Linux, macOS and Windows: formatting, clippy with every warning as an error, and the tests. | The three lines of step 6. |
| `msrv` | Builds with the oldest Rust that the project supports, the `rust-version` in `Cargo.toml`. | Nothing, unless you have that version of Rust. |
| `reproducible` | On Linux, macOS and Windows: builds the program as a release does, then a second time in another folder with other homes, and fails unless both have the same bytes. On Linux it also makes the archives twice. | `bash scripts/ci/build-release.sh macos-arm64`, then `bash scripts/ci/check-reproducible.sh macos-arm64 target/aarch64-apple-darwin/release/sc-blackbox-mcp`, with your system: [docs/development.md](docs/development.md#rebuild-a-release). |
| `examples` | Checks the types of both examples and runs their tests against the fake game. | In an example's folder: `npm ci --ignore-scripts`, `npm run typecheck`, `npm test`. |
| `documents` | Links inside the repository lead somewhere. The documents name the files that a release has. The site is what its build makes. The weekly checks for a new SDK release and a new list of actions work, and the checklist has the steps of the guide. `docs/tools.md` matches the program. | `node scripts/ci/check-links.mjs`, `node scripts/ci/check-release-names.mjs`, `node scripts/ci/check-site.mjs`, `node --test scripts/ci/sdk-watch.test.mjs scripts/ci/actions-watch.test.mjs`, `python3 scripts/check-docs.py`. |
| `dependencies` | No crate and no npm package has a known vulnerability, or a licence that does not fit a free tool. Crates come from crates.io or from CIG's repository. | `node scripts/ci/check-npm-licences.mjs`. With [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) installed: `cargo deny check`. |
| `coverage` | On Linux: runs the tests and prints how many lines of the Rust code in `src/` they run. It reports and blocks nothing: a low number fails no check. | With [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) installed: `cargo llvm-cov --locked`. |
| `ci` | Passes only when every job above passed, `coverage` left aside. | |

When a change touches documents only, `msrv`, `reproducible`, `examples`, `coverage` and
the macOS and Windows runs of `rust` are left out, to save time.

When a job fails, open it on the pull request's page. The last lines say what is wrong and
what to do.

A pull request that changes the Rust code or the fuzz targets also runs the workflow
`fuzz`, which fuzzes the change for five minutes: see [Fuzz testing](#fuzz-testing). It is
not part of `ci`, so it does not decide whether the pull request can be merged. When it
fails, open it: the last lines say what crashed, or what did not build. Say in the pull
request what you found out.

Two more workflows run by themselves.

`scorecard` runs OpenSSF Scorecard on every push to `main` and each Monday. Scorecard is an
outside check of how the repository is kept: whether `main` is protected, whether the
workflows ask for more rights than they need, whether actions are pinned, and more. It
publishes the scores at
<https://scorecard.dev/viewer/?uri=github.com/eugenebednik/sc-blackbox-mcp>, and its
findings appear under **Security**, **Code scanning**. It works only while the repository
is public.

Each Monday, `sdk-watch` compares CIG's newest SDK
release with the one that `Cargo.toml` pins, and opens an issue when CIG's is newer or has
an API that the server does not cover. It also compares the list of the game's actions that
the fake game has with the one in CIG's newest release of its Stream Deck plugin, and names
every new action. It opens one issue for each release, never a second.
The issue has the steps of [guides/general/updating-the-sdk.md](guides/general/updating-the-sdk.md)
as a checklist. You can also open that checklist yourself: **New issue**, then **New SDK
release**.

Two jobs can fail for a reason that is not in your change. `dependencies` fails when a
vulnerability was published yesterday in a crate that the project already uses. `rust`
fails when a new release of Rust brings a new clippy warning. In both cases say so in the
pull request. A maintainer corrects it on `main`, and you update your branch.

If your change adds a crate or an npm package, its licence must be one that `deny.toml`
lists (for npm: `scripts/ci/check-npm-licences.mjs`). The server reaches web addresses only
through the system's curl (`src/web.rs`), so `deny.toml` also refuses the usual crates for
them. Ask in an issue before you add
something that either check refuses. `osv-scanner.toml` lists the few advisories that the
OpenSSF Scorecard should not count, each with its reason and the day it counts again.

You do not need to send updates of dependencies. They arrive by themselves on the first day
of each month, as one pull request each for the Rust crates, the GitHub Actions, the npm
packages of the examples and the image that the fuzz targets are built in.

These workflows run on GitHub since 18 December 2026: CI on Windows, macOS and Linux with
every change, and the release workflow made release 0.1.0. A job can still fail now and
then for a reason that has nothing to do with your change, such as a test that waits for
time on a slow runner. If that happens to you, say so in the pull request.

## Fuzz testing

A fuzz target is a small program that feeds made-up input to one part of the code, many
thousands of times a second. It changes the input a little at a time to reach more of the
code, and it fails when the code panics or breaks a rule that the target checks. The
targets are in `fuzz/fuzz_targets/`:

| Target | The code | What it checks |
|---|---|---|
| `redact` | `src/redact.rs` | Once a passphrase is registered, no text that the redactor lets out holds it: not as it is, and not escaped once or twice the ways JSON and Rust escape text. A part of it is left as it is, so that no answer says that a part is right. The passphrases are what the game accepts: 1 to 128 printable ASCII characters. |
| `game_profile` | `passphrase_row` in `src/game_profile.rs` | Reading any file as the game's profile never panics, and a passphrase it finds comes from a row that is in the file. |
| `game_address` | `parse_address` in `src/env.rs` | Reading any text as a telemetry address never panics, and an address it accepts is written again as the same host and port, and nothing else. |
| `release_archive` | `tar_entry`, `zip_entry` and `take_out` in `src/update.rs` | Reading any bytes as a release archive never panics, and a file taken out of a tar archive is no larger than the archive. |
| `latest_version` | `read_latest` and `Version::parse` in `src/version.rs` | Reading any answer of the site never panics, and a version it reads is written again as the same version, in 64 characters at most, with only letters, digits, dots and `-`. |

A target calls only this project's code, never CIG's SDK. Keep it so when you add one:
what a fuzzer finds is attached to the run on GitHub, where everybody can read it, and a
weakness of the SDK is never made public here (rule 6 above).

The workflow `fuzz` runs the targets with
[ClusterFuzzLite](https://google.github.io/clusterfuzzlite/): for five minutes on a pull
request that changes the Rust code or the fuzz targets, and for 30 minutes on `main` each
Tuesday. The inputs that reached new code are kept, and later runs start from them. When a
run finds a crash, the job fails and its last lines show the panic. The input that caused
it is attached to the run: on the run's page, under **Artifacts**, the one named
`crashes-` and the target's name. The weekly run and the monthly clean-up of the kept
inputs were not tried when this was written: GitHub starts them only from `main`.

### Run the targets on your computer

These steps build and run the targets with Docker, in the image that CI uses. That image
brings the nightly Rust and the tool cargo-fuzz that fuzzing needs. Run them at the top of
the repository.

1. Build the image. The first time, Docker downloads OSS-Fuzz's image for Rust, about
   4 GB.

   ```
   docker build --platform linux/amd64 -t sc-blackbox-mcp-fuzz -f .clusterfuzzlite/Dockerfile .
   ```

   It worked if one of the last lines is:

   ```
   #10 naming to docker.io/library/sc-blackbox-mcp-fuzz:latest done
   ```

2. Build the targets into the folder `target/fuzz-out`. This runs
   `.clusterfuzzlite/build.sh`, as CI does.

   ```
   docker run --rm --platform linux/amd64 -e FUZZING_ENGINE=libfuzzer -e SANITIZER=address -e ARCHITECTURE=x86_64 -e FUZZING_LANGUAGE=rust -v "$PWD/target/fuzz-out:/out" sc-blackbox-mcp-fuzz compile
   ```

   It prints many lines. It worked if the last one copies the last target:

   ```
   + cp fuzz/target/x86_64-unknown-linux-gnu/release/redact /out/
   ```

3. Run one target for a minute. Put the target's name in place of `redact`.

   ```
   docker run --rm --platform linux/amd64 -v "$PWD/target/fuzz-out:/out" -w /out sc-blackbox-mcp-fuzz /out/redact -max_total_time=60
   ```

   It worked if the last line says how many inputs it tried:

   ```
   Done 118391 runs in 61 second(s)
   ```

   When it finds a crash, it stops early and prints the panic. It saves the input in
   `target/fuzz-out`, in a file whose name starts with `crash-`.

4. To try one input again, for example one that a run on GitHub attached, put the file in
   `target/fuzz-out` and give its name after the target. An artifact `crashes-redact`
   holds inputs for the target `redact`.

   ```
   docker run --rm --platform linux/amd64 -v "$PWD/target/fuzz-out:/out" -w /out sc-blackbox-mcp-fuzz /out/redact /out/crash-file
   ```

   When the input no longer crashes, the last lines are:

   ```
   Executed /out/crash-file in 56 ms
   ***
   *** NOTE: fuzzing was not performed, you have only
   ***       executed the target code on a fixed set of inputs.
   ***
   ```

   When it still crashes, it prints the panic, a line such as
   `thread '<unnamed>' (1) panicked at fuzz_targets/redact.rs:90:13:` with the message
   below it, and its last line is:

   ```
   SUMMARY: libFuzzer: deadly signal
   ```

On a Mac with Apple silicon, Docker runs the image's programs for Intel processors through
emulation. There, step 2 took about 14 minutes, and the targets run several times slower
than on GitHub. These steps were run on such a Mac on 2026-12-18, step 4 with an input that
crashes and with one that does not. They were not run on Linux or Windows.

With nightly Rust and cargo-fuzz on your computer, the same works without Docker:

```
cargo install cargo-fuzz
cp Cargo.lock fuzz/Cargo.lock
cargo +nightly fuzz run redact -- -max_total_time=60
```

That way was not tried: the Mac these steps were written on has no nightly Rust.

## How a change gets in

If this is your first change here, add your GitHub account name to
[CONTRIBUTORS.md](CONTRIBUTORS.md) in the same pull request. That page says how.

1. Push your branch to your copy on GitHub, with your branch's name:

   ```
   git push -u origin fix-the-speed-example
   ```

   Git answers with an address that opens a new pull request. Open it. The pull request
   goes into the branch `main` of `eugenebednik/sc-blackbox-mcp`.
2. Fill in the form that opens. It asks what changes, how you tested it, and has a short
   list to tick.
3. CI runs. On your first pull request here, GitHub waits until a maintainer has allowed
   it to run.
4. A maintainer reads your change and approves it or asks for changes. If you push again
   after an approval, the change needs a new approval.
5. If `main` has moved on in the meantime, the pull request shows the button
   **Update branch**. Press it. CI runs again.
6. When `ci` has passed and the change is approved, a maintainer merges it. The merge is
   a squash: your commits become one commit on `main`, and the pull request's title is its
   first line. So write the title as a sentence that says what changes.

These steps were not tried from a fork yet: the maintainers' own pull requests come from
branches of this repository.

The maintainers work on this project in their own time. If you hear nothing for
two weeks, write a comment on the pull request.

## How a pull request is reviewed

Every pull request is reviewed on GitHub before it is merged. The reviewer is a code owner
who did not write the change: one of the two maintainers. The reviewer reads the whole change, and runs it where
reading is not enough. Each point the reviewer raises is a comment on the line it is about.
You answer each one, with a change or with a reason.

The reviewer checks all of this:

1. **One change, said plainly.** The description says what changes and why, and how it was
   tested, including what could not be tried.
2. **CI passed.** The check `ci` is green. If the workflow `fuzz` ran and failed, the
   pull request says why, and a crash in this project's code is fixed before the merge.
3. **The rules that may not be broken hold.** Above all the limits on a real game and on
   the passphrase, CIG's files unchanged, and no secret and no player data.
4. **Security.** Input from the agent, a file or the game is checked before it is used. The
   change opens no network connection, writes no file and starts no program that the
   documents do not describe. The passphrase cannot reach an answer, a log line, an error
   or a file. No new `unsafe` without its `// SAFETY:` comment, and no shell.
5. **Tests**, as the test policy above asks.
6. **Dependencies.** A new crate or npm package is needed, kept up by its authors, and under
   a licence that `deny.toml` or `scripts/ci/check-npm-licences.mjs` allows.
7. **The documents are true and in step.** Every sentence about the program matches the
   code. A new or changed tool has its section in `docs/tools.md`. The copies in the skill
   and the site are written again where their source changed.
8. **The coding standards** above.

A change is accepted when every point holds and the reviewer approves it on GitHub. The
rules on `main` then let it be merged. A new push removes the approval, and the reviewer
looks again.

The maintainers' own pull requests are held to the same list. GitHub does not let the
author of a pull request approve it, so a pull request by one maintainer is reviewed by the
other. Nobody may merge past the rules, as [How main is protected](#how-main-is-protected)
says.

## Who decides

The maintainers, [enigm4ticcode](https://github.com/enigm4ticcode) and
[eugenebednik](https://github.com/eugenebednik), decide what is merged and what is released.
`.github/CODEOWNERS` names both for every file. enigm4ticcode leads the project, and
eugenebednik develops it with them.

If you disagree with a decision, say why in the issue or the pull request. The maintainers
read it and decide. What the maintainers cannot decide is rules 1 to 4 above: they are
CIG's terms for everybody who builds on the SDK.

[GOVERNANCE.md](GOVERNANCE.md) has the whole of it: how decisions are made, who has which
role, how somebody becomes a maintainer, and how the project goes on if a maintainer is
gone.

## How main is protected

These are the rules for the branch `main`:

- A change reaches `main` only through a pull request. Nobody pushes to `main` directly.
- The check `ci` must have passed on the pull request, and the pull request's branch must
  contain the newest `main`.
- One approval is needed, from a code owner: `.github/CODEOWNERS` names the two
  maintainers for every file. It must come after the newest push, and from somebody other
  than the person who pushed it. A new push to the pull request removes the approval, and a new one
  is needed.
- A pull request is merged as a squash only: one commit on `main` for each pull request.
- Nobody force-pushes to `main`, and nobody deletes it.
- The rules hold for everybody, administrators included: nobody may merge past them.

The file [.github/rulesets/main.json](.github/rulesets/main.json) holds exactly these
rules, in the form that GitHub imports.

The rules are in force since 18 December 2026. The approval must come from a code owner,
after the newest push, since 19 December 2026, and nobody may merge past the rules since
19 December 2026 too. Before that, the administrators' bypass merged the maintainer's own
pull requests. GitHub does not let the author of a pull request approve it, so a pull
request by one maintainer is approved by the other.

Some settings of the repository go with the rules. No file switches them on: they were
switched on by hand, and are written here so that they stay on.

- Under **Settings**, **General**, **Pull Requests**: allow squash merging only, and
  switch on **Automatically delete head branches**.
- Under **Settings**, **Advanced Security**: **Private vulnerability reporting**, which
  [SECURITY.md](SECURITY.md) sends people to, **Secret scanning** with **Push
  protection**, **Dependabot alerts** and **Dependabot security updates**, and **Code
  scanning** with CodeQL's default setup.
- Under **Settings**, **Actions**, **General**: leave **Require approval for first-time
  contributors** chosen, and leave the workflow permissions at read only. Both are what
  GitHub sets for a new repository.

## How a release is made

Only the maintainer makes a release. Release 0.1.0 was made with these steps on 18 December
2026, Pacific time.

1. With a pull request, set the new version in `Cargo.toml`, the one place where it is
   kept. Then write it into the files that each agent reads for itself (the plugin files,
   the Gemini extension's file and the skill), build the site again, and run the tests:

   ```
   cargo test --test agent_files -- --ignored write_the_version
   node site/build.mjs
   cargo test
   ```

   Cargo writes the version into `Cargo.lock` on the way. The pages need no change: where
   they show what the program prints, they show `VERSION`. If a file was missed, `cargo
   test` names it. In the same pull request, move what [CHANGELOG.md](CHANGELOG.md) has
   under `Unreleased` into a new part `## [0.2.0] - YYYY-MM-DD`, with the version and the day of the release,
   and add its link at the foot of the file.
2. When it is merged, put a tag with a message on that commit of `main`, and push the tag.
   The tag is `v` and the version. Its message becomes the text of the release, so write it
   for the people who use the program: what is new, what changed, what they have to do.

   ```
   git switch main
   git pull
   git tag -a v0.2.0 -m "What is new in 0.2.0, for the people who use it"
   git push origin v0.2.0
   ```

3. The workflow `release` starts. Watch it on the repository's page under **Actions**. It
   builds the program for Windows, for macOS on Apple silicon and on Intel, and for Linux,
   signs the program for Windows with Microsoft Artifact Signing, and signs the programs
   for macOS with an Apple Developer ID and has Apple notarize them. It measures the coverage of the tests on the tagged commit, writes the list of the Rust
   crates the program is built from (an SBOM, in the CycloneDX format), and the checksum of
   each file. It has GitHub attest each file: a signed record that this workflow built it,
   which `gh attestation verify` checks. Then it publishes a release with the files that
   [scripts/ci/release-files.txt](scripts/ci/release-files.txt) lists.
   It builds each program twice, the second time in another folder, and makes each archive
   twice, so that the release is reproducible: anybody can rebuild it and get the same
   bytes ([docs/development.md](docs/development.md#rebuild-a-release)).

   It stops before it publishes anything when the tag is not the version in `Cargo.toml`,
   when the tagged commit is not on `main`, when the tag has no message, when
   `CHANGELOG.md` has no part for the version, when a build fails, when a program could
   not be signed, when Apple did not notarize the programs for macOS, or when the two
   builds of a program or of an archive differ. Its last lines say which. Correct the cause with
   a pull request, then remove the tag and make it again on the new commit:

   ```
   git tag -d v0.2.0
   git push origin :refs/tags/v0.2.0
   ```

4. Open the release on GitHub and see that it has the eight files of that list, and a
   ninth, `sc-blackbox-mcp.intoto.jsonl`: the attestations of the eight as one file
   (release 0.1.0 got it on 2026-12-19, from `gh attestation download`). GitHub adds two
   archives of the source code by itself. Then follow
   [docs/install.md](docs/install.md) once with a downloaded file, as a new user would,
   with its part [Check your download](docs/install.md#check-your-download).

A version with a hyphen, such as `v0.2.0-rc.1`, becomes a pre-release: GitHub does not
offer it as the newest one.

The signing needs two things that are not in the repository's files. On GitHub, the
repository's environment `release`, which only tags `v*` may use, holds five variables:
`AZURE_CLIENT_ID`, `AZURE_TENANT_ID`, `ARTIFACT_SIGNING_ENDPOINT`,
`ARTIFACT_SIGNING_ACCOUNT` and `ARTIFACT_SIGNING_PROFILE`. In Azure, the app registration
they name has the role Artifact Signing Certificate Profile Signer on the signing account,
and a federated credential for the issuer `https://token.actions.githubusercontent.com` and
the subject `repo:eugenebednik@16110229/sc-blackbox-mcp@1502859309:environment:release`.
That is the form GitHub sends for this repository: with the numbers of the account and of
the repository. No secret is stored for Windows: the job signs in with a token that GitHub
makes for that run.

For macOS, the same environment holds three secrets and three variables of the Apple
Developer Program membership. The secrets: `APPLE_DEVELOPER_ID_P12`, the Developer ID
Application certificate with its private key as a `.p12` file in base64;
`APPLE_DEVELOPER_ID_P12_PASSWORD`, that file's password; and `APPLE_NOTARY_KEY`, the
text of an App Store Connect team API key (`.p8`) with the role Developer, with which
`notarytool` signs in. The variables: `APPLE_TEAM_ID`, `APPLE_NOTARY_KEY_ID` and
`APPLE_NOTARY_ISSUER_ID`. Only the membership's Account Holder can make a Developer ID
certificate.
