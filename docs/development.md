# Working on SC Blackbox

This page is for people who change this project itself: how to build it, test it, check
its documents, and add to it. If you want to build an app with it, read
[usage.md](usage.md) instead.

How a change gets in, what CI checks, and how a release is made is in
[CONTRIBUTING.md](../CONTRIBUTING.md). How the program is put together is in
[architecture.md](architecture.md), and what it promises about security in
[security-model.md](security-model.md).

The commands on this page were run on macOS on 2026-12-18, in a clone of the repository.
Nothing was run on Windows or Linux.

## What you need

- Rust 1.89 or newer. `rustc --version` prints yours.
- The Protocol Buffers compiler, `protoc`, where your shell finds it. `protoc --version`
  prints yours. The build compiles CIG's schema files with it.
- Git.
- Python 3.8 or newer, for the check of the documents. It needs no package.
- Node.js 22.18 or newer, only for the two examples, the checks under `scripts/ci/` and
  the site's build.

The first build needs the internet: it fetches the crates from crates.io, and CIG's four
SDK crates from CIG's repository on GitHub, at the release tag named in `Cargo.toml`.

## Build

```
cargo build --locked
```

It ends with a line that starts with `Finished`. The program is then
`target/debug/sc-blackbox-mcp`. `cargo build --release --locked` makes the faster program
that a release carries, in `target/release/`.

To see that the program works:

```
target/debug/sc-blackbox-mcp doctor
```

It worked if one line reads
`[ok]   Fake game: started, connected, listed actions and read 3 frames.`

## Test

These three lines are what CI runs on every change:

```
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

`cargo fmt --check` prints nothing when the code is formatted. `cargo clippy` ends with a
line that starts with `Finished`. Every line of the tests that starts with `test result:`
says `ok` and `0 failed`. On the day this page was written that was 256 tests, and once
they were built they ran in about 20 seconds.

One failure has nothing to do with your change. If the tests say
`examples/phone-dashboard/state.json is new`, you have run that example in its folder: the
app remembers its paired devices in that file. Delete the file and run the tests again.

The tests need no game. They start the SDK's own fake game where they need one. No test
touches your system's key store, shows the confirmation window or reads a real game folder:
`tests/common/mod.rs` has the stand-ins they use instead. One test is marked `ignored`. It
is no test but a tool, and "The copies" below says what it does.

## Coverage

Coverage is the share of the lines of the Rust code in `src/` that the tests run. The
tests in `tests/` and the build script `build.rs` are not counted. The job `coverage` of
CI measures it on Linux whenever the code changed, and prints the total. It blocks
nothing: a low number fails no check. Each release measures it again, on its tagged
commit, and attaches the result as `coverage.json`. The coverage badge in the README shows
that file's number, through `/badges/coverage.json` on the site
([site/serving.md](../site/serving.md)).

To measure it yourself, you need [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov)
and the LLVM tools of your Rust. With Rust from rustup, these two lines install both:

```
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --locked
```

Then run the tests with it, and let the script of CI say the total:

```
cargo llvm-cov --locked --json --summary-only --output-path target/coverage-summary.json
node scripts/ci/coverage.mjs target/coverage-summary.json
```

```
Line coverage of the Rust code: 92.5% (9,846 of 10,639 lines).
```

`cargo llvm-cov --locked` alone prints a table with a line for each file instead.

Branch coverage is the share of the branches of that code that the tests take: both ways
of each `if`, each arm of each `match`. cargo-llvm-cov measures it only with a nightly
Rust. The job `branch-coverage` of CI uses a nightly of a fixed day, the one its `NIGHTLY`
names, and prints both totals; like `coverage`, it blocks nothing. To measure it yourself:

```
rustup toolchain install nightly-2026-12-15 --component llvm-tools-preview
cargo +nightly-2026-12-15 llvm-cov --locked --branch --json --summary-only --output-path target/branch-coverage-summary.json
node scripts/ci/coverage.mjs target/branch-coverage-summary.json
```

That run was on macOS with Rust 1.100.1 from Homebrew and cargo-llvm-cov 0.9.4, installed
into a scratch folder. Homebrew's Rust has no rustup, so the two lines above were not run:
the environment variables `LLVM_COV` and `LLVM_PROFDATA` named the `llvm-cov` and
`llvm-profdata` of Homebrew's LLVM instead, of the same version that `rustc -vV` names.
The number that CI measures on Linux may differ a little, because some of the code runs on
one system only.

## The examples' tests

Each of the two examples under `examples/` has its own tests. In the example's folder:

```
npm ci --ignore-scripts
npm run typecheck
npm test
```

The last line of each run names the numbers. Here they were `pass 29` and `fail 0` for
`examples/typescript`, and `pass 42` and `fail 0` for `examples/phone-dashboard`.

## Check the documents

After a build, one line compares the documents for people with the program:

```
python3 scripts/check-docs.py
```

```
docs/tools.md has a section for each of the 28 tools, with all 95 arguments.
README.md names every tool, and no page names a tool that does not exist.
All 179 links inside the repository lead to a file and a heading that exist.
```

It starts the program as an MCP client does, asks it for its tools, and fails when:

- a tool has no section in [tools.md](tools.md), or the page has a section for a tool that
  is gone;
- a tool's table lacks an argument, names one the tool does not have, or gives a wrong type
  or a wrong "required";
- `README.md` does not name a tool;
- `README.md` or a page under `docs/` names a tool that does not exist;
- a link in `README.md`, `LICENSING.md` or a page under `docs/` leads to a file or a
  heading that is not there.

Each failure says which file to change and how. The script looks for the program in
`target/release`, then `target/debug`, then on your `PATH`. To name another one, add
`--bin PATH` or set the environment variable `SC_BLACKBOX_MCP`.

So when you add a tool or an argument, the check fails until [tools.md](tools.md) has it.
Write the section like the ones around it: what the tool is for, a table of its arguments,
and one call with its answer from a real run. The script makes that call for you and lays
the answer out as the page shows it:

```
python3 scripts/check-docs.py --call telemetry_mock_start telemetry_connect telemetry_fields '{"ids": ["speed"]}'
```

It runs the calls in one session, in order. JSON after a tool's name is that tool's
arguments. `sleep=2` between two calls waits two seconds. Copy the answer into the page.
Cut it only where it is long, and put a line with `...` where you cut.

CI runs more checks over the documents, written in JavaScript under `scripts/ci/`. Each
says at its top what it checks and how to run it, and
[CONTRIBUTING.md](../CONTRIBUTING.md#what-ci-checks) lists them.

## The copies

Three things in this repository are made from other files: the skill, the copies of CIG's
files, and the site, which has its own section below. Change the source, never the copy.

The skill in `skills/sc-blackbox/` carries what an agent needs when it has nothing but that
folder: the guides, the pages for agents under `docs/`, the example
`examples/phone-dashboard`, this project's `LICENSE`, and CIG's schema files with CIG's
licence and notice. All of these are copies. Only `SKILL.md` and `references/sdk/README.md`
are written for the skill itself. The table at the top of `tests/skill_copies.rs` says
which copy comes from which file. After you changed a source, write the copies again:

```
cargo test --test skill_copies -- --ignored write_the_copies
```

It ends with `test write_the_copies ... ok`. `cargo test` fails when a copy differs from
its source, and names this command.

The same command writes one copy outside the skill: `gemini-extension.md` at the top of the
repository, the block of `docs/agents-snippet.md` between its two marker lines. The Gemini CLI
extension loads that file into every session of the people who install it, so it holds the
short guidance for building apps, and not `AGENTS.md`, which is for those who work here.

The files under `sdk/` are unchanged copies of CIG's files, all but `PROVENANCE.md`, which
says where each comes from: one folder for a release of the SDK, and one for the list of the
game's actions from CIG's Stream Deck plugin. Never change a copy.
`tests/sdk_copies.rs` fails when one no longer has the checksum written in
the `PROVENANCE.md` beside it. [LICENSING.md](../LICENSING.md) says which licence covers
them.

## The site

The site at <https://blackbox.development.sc> is the page a person sends their agent to. A
script builds it from this repository's own documents, so that the site cannot say
something other than they do:

| On the site | Made from |
|---|---|
| The front page, and the same text as `install.md` | `site/page.md`. It has the page's own words, and lines that take a part of `docs/install-for-agents.md` and `README.md`. It links the agents' pages and the skill, and takes no part of them. |
| `agents/` | The pages under `docs/agents/`, one file each. |
| `skill/` | The folder `skills/sc-blackbox/`, file for file, and a list of each folder. |
| `llms.txt` | `llms.txt`, with the addresses of the site where the site has the file. |

After you changed one of these documents, build the site. If the document has a copy in
the skill, write the copies first, as the section above says.

```
node site/build.mjs
```

```
Built site/dist: 107 files, 942 kB. Nothing had changed.
  index.html  44 kB. Read as text it has 28,314 characters.
  install.md  29 kB, the same text as Markdown.
  agents/     17 pages, one for each agent.
  skill/      the 68 files of the skill as they are, and 15 lists of them.
```

That run changed nothing. After a change to a document, the first line counts the files
that were `Written anew` instead. The sizes follow the documents, so yours differ a little.
The build needs no package. It stops, writes nothing and
says what to change when a document no longer has a part that the page takes from it, when
it meets Markdown that it cannot read, and when a built page breaks one of its rules: for
example a page without the line that says the project is unofficial, or a link that leads
nowhere. The first lines of `site/build.mjs` say what it reads and writes, and its last
part lists the rules.

The built pages are in `site/dist` and are committed. Look at `git diff -- site/dist`, and
commit it together with the document you changed. CI runs this check, which builds the
site again and fails when `site/dist` was not what the build makes:

```
node scripts/ci/check-site.mjs
```

Its last line, when nothing differs:

```
site/dist is what the build makes: 107 files, unchanged.
```

To look at the pages, start the preview and open <http://127.0.0.1:8480> in a browser:

```
node site/preview.mjs
```

```
Serving site/dist at http://127.0.0.1:8480
  Answered as site/serving.md asks of the real web server. Only this computer can reach it.
  Press Ctrl-C to stop.
```

Three more things are each in one place:

- **The address.** `ADDRESS` in `site/settings.mjs`. The sentence a person says to their
  agent is made from it, and the build stops when `README.md` has another sentence.
- **The look.** `site/look/site.css` has every colour, font and measure as a custom
  property in its first block. `site/look/copy.js` is the only script: the button that
  copies the sentence.
- **The web server.** It is not in this repository. [site/serving.md](../site/serving.md)
  says which headers it must send, and that robots and AI agents must be let in.

## Rebuild a release

The programs of a release are reproducible: build one from the release's tagged commit
with the same tools, and you get the same bytes as the program in the release. So anybody
can see that a program was made from that source, and from nothing else. The archives are
reproducible too.

This starts with the first release after 0.1.0. Release 0.1.0 was built before, and its
programs name the folders of the computers they were built on, so a rebuild elsewhere
gives other bytes.

### What the bytes depend on

`scripts/ci/build-release.sh` builds a program as a release does. Its first lines say
every point below in more detail.

| Part | What it is held to |
|---|---|
| Rust | 1.100.1, the official build that rustup installs. The script names it in `RUST_VERSION` and installs it with rustup. Homebrew's Rust is another build of the same version, and gives other bytes. |
| protoc | 37.0 from the protobuf project, checked against the SHA-256 that `scripts/ci/install-protoc.sh` writes down. The build script fetches it itself. |
| Folders | The program holds the paths of source files, for its panic messages. The build writes the checkout as `.` and `CARGO_HOME` as `/cargo`, so no folder of your computer gets into it. |
| Linux | The container image `rust:1.100.1-trixie`, named by its digest in the script. Its linker and its Rust are the same on every computer. |
| macOS | The version of Xcode, or of its command line tools: their SDK and their linker. Both versions are written into the program, and `vtool -show-build` prints them. |
| Windows | The version of Visual Studio's build tools (MSVC) and of the Windows SDK. The log of the release's build names them. |
| Archives | GNU tar, GNU gzip and Info-ZIP zip, on Linux. Every entry gets the time of the commit, the owner 0 and fixed permissions, in a fixed order. `scripts/ci/package.sh` makes them. |

Settings of your own can change the bytes. The script clears `RUSTFLAGS` and the `CARGO_`
variables that change a build, but not a `config.toml` of cargo's own in `CARGO_HOME` or in
a folder above the checkout: build without one.

### Rebuild a program and compare it

You need Git, bash and [rustup](https://rustup.rs). For the program for Linux you need
Docker in place of rustup. On a Mac you need Xcode or its command line tools, of the
version the release was built with. On Windows you need Git Bash and Visual Studio's build
tools.

1. Fetch the source of the release, with its tag in place of `v0.2.0`:

   ```
   git clone https://github.com/eugenebednik/sc-blackbox-mcp
   cd sc-blackbox-mcp
   git switch --detach v0.2.0
   ```

2. Build the program for one system: `linux-x86_64`, `macos-arm64`, `macos-x86_64` or
   `windows-x86_64`.

   ```
   bash scripts/ci/build-release.sh linux-x86_64
   ```

   It prints the tools it builds with, the build, and at the end the program's SHA-256 and
   its path. For the commit of the pull request that brought this section, it printed:

   ```
   ed28a6047d5c6fe7e201b1b543533b9c2ac8ef7db00dba0a87b31234dfecfa3e  target/x86_64-unknown-linux-musl/release/sc-blackbox-mcp
   target/x86_64-unknown-linux-musl/release/sc-blackbox-mcp
   ```

   It stops with a message when the program names a folder of your computer.

3. Take the program out of the release's archive, and compare the two:

   ```
   mkdir release
   curl -fL https://github.com/eugenebednik/sc-blackbox-mcp/releases/download/v0.2.0/sc-blackbox-mcp-linux-x86_64.tar.gz | tar -xzf - -C release sc-blackbox-mcp
   sha256sum release/sc-blackbox-mcp target/x86_64-unknown-linux-musl/release/sc-blackbox-mcp
   ```

   It worked if both lines start with the same 64 letters and digits. On macOS, type
   `shasum -a 256` in place of `sha256sum`, and the archive's name and the path of the
   program for your Mac. On Windows, in Git Bash:

   ```
   curl -fLO https://github.com/eugenebednik/sc-blackbox-mcp/releases/download/v0.2.0/sc-blackbox-mcp-windows-x86_64.zip
   unzip sc-blackbox-mcp-windows-x86_64.zip sc-blackbox-mcp.exe -d release
   sha256sum release/sc-blackbox-mcp.exe target/x86_64-pc-windows-msvc/release/sc-blackbox-mcp.exe
   ```

   From release 0.3.2, the program for Windows in the archive is signed, and from release
   0.3.3 the programs for macOS are too. A signature changes the bytes. So compare your
   rebuild of one of them with the program as it was built, before it was signed: the
   release's notes give its SHA-256 under "The signed programs", with the path where your
   rebuild is, and it has an attestation of its own, which the GitHub CLI finds by its
   checksum. For the program for Apple silicon:

   ```
   shasum -a 256 target/aarch64-apple-darwin/release/sc-blackbox-mcp
   gh attestation verify target/aarch64-apple-darwin/release/sc-blackbox-mcp --repo eugenebednik/sc-blackbox-mcp
   ```

   Save the notes' lines in a file, and `shasum -a 256 -c` with that file and
   `--ignore-missing` compares each rebuild there is with its line.

To check the archive too, make it on Linux from the program you built. This needs GNU tar,
GNU gzip, Info-ZIP zip, cargo and Node.js 22.18 or newer. Then compare it with the line in
the release's `SHA256SUMS`:

```
bash scripts/ci/package.sh linux-x86_64 target/x86_64-unknown-linux-musl/release/sc-blackbox-mcp dist
curl -fLO https://github.com/eugenebednik/sc-blackbox-mcp/releases/download/v0.2.0/SHA256SUMS
cd dist && sha256sum -c ../SHA256SUMS --ignore-missing
```

It worked if it prints `sc-blackbox-mcp-linux-x86_64.tar.gz: OK`. For the archive of
another system, copy the program you built there to the Linux computer, and give
`package.sh` that system's name. The archives for Windows and macOS hold the signed
programs: to make one again, give `package.sh` the program taken out of the release's
archive, not your rebuild. `bash scripts/ci/package.sh skill dist` makes
`sc-blackbox-skill.zip`.

Two files of a release are left out of this. `coverage.json` is a measurement of a test
run, not a build. `sc-blackbox-mcp.cdx.json`, the list of crates, names the folder it was
made in, `/home/runner/work/sc-blackbox-mcp/sc-blackbox-mcp`, so it can be the same only
when it is made in a folder of that path, with the version of cargo-cyclonedx that
`release.yml` names. That was not tried.

If your program differs, compare your tools with the release's first. On macOS,
`vtool -show-build` on both programs shows the SDK and linker versions. The log of the job
`build` of the release's run names every tool and version it built with, at the start of
the step "Build the program".

### How CI checks it

`scripts/ci/check-reproducible.sh` builds the program a second time: from a copy of the
files that git tracks, in another folder with another name, with another `CARGO_HOME`,
another `HOME`, and a Rust that rustup installs anew into another folder. It fails unless
both builds have the same SHA-256. For Linux the second build uses the same image, with
another `CARGO_HOME` inside it.

- The release workflow does this for all four programs before it publishes anything. It
  also makes every archive twice, and stops when the two differ.
- The job `reproducible` of CI does it on every change to the code, for the programs for
  Linux, Apple silicon and Windows. The one for Intel Macs is built with the same tools as
  the one for Apple silicon, so CI leaves it out to save time, and the release checks it.
  On Linux the job makes the archives twice too.

To run the same check yourself after step 2:

```
bash scripts/ci/check-reproducible.sh linux-x86_64 target/x86_64-unknown-linux-musl/release/sc-blackbox-mcp
```

It ends with `The two builds of linux-x86_64 are the same, byte for byte.` It takes about
as long as the build, and downloads the crates and Rust once more. It builds only files
that git tracks, so add a new file with `git add` first.

### What was tried

No release was made this way yet when this was written, so step 3 was not tried with a
release that is reproducible. Everything else was tried on 2026-12-19, on a Mac with Apple
silicon and in CI, with the commit of the pull request that brought this section:

- **Linux.** On the Mac, in Docker Desktop, which runs the image for `linux/amd64` through
  emulation, the build took 5 minutes 41 seconds. On GitHub's Ubuntu 26.04 runner it took
  1 minute 50 seconds. Both programs had the SHA-256 shown in step 2, and
  `check-reproducible.sh` passed in both places. The archive for Linux and the skill's
  archive, made on the Mac with GNU tar 1.35, gzip 1.13 and zip 3.0 in Debian 13, had the
  same bytes as the ones that CI made on Ubuntu 26.04, with gzip 1.14 there.
- **macOS.** Both programs, built twice on the Mac with `check-reproducible.sh`: the same
  bytes. The same on GitHub's macOS runner, with Xcode 26.6 (SDK 26.5, linker 1267). The
  Mac's own builds, with the command line tools of Xcode 27.3 (linker 27200), have other
  bytes than the runner's: with another Xcode you do not get the release's program.
- **Windows.** Only on GitHub's Windows runner, in CI. Not on a Windows computer of its
  own, and the commands for Windows in step 3 were not tried.

### Move releases to a newer Rust

The other jobs of CI build with the newest stable Rust and with the minimum version. A
release builds with the one version in `scripts/ci/build-release.sh`, until somebody moves
it. To move it, change two lines there in one pull request: `RUST_VERSION`, and
`LINUX_IMAGE`, the image of the same version with its digest. This command prints the
digest of the image for `linux/amd64`, the one to write down:

```
docker buildx imagetools inspect rust:1.100.1-trixie
```

## Add an API

CIG's SDK has one API today, game telemetry. A second one becomes one more module, and the
five tools whose names start with `sdk_` then cover it without a change. In short:

1. Copy the API's schema files and documents from the SDK into `sdk/<release>/`, unchanged,
   and add each with its SHA-256 to that folder's `PROVENANCE.md`.
2. Add one entry to `SCHEMA_SETS` in `build.rs`, so that the build compiles the schemas.
3. Write the module in `src/<id>/`: it implements the trait `ApiModule` from `src/api.rs`.
   `src/telemetry/mod.rs` is the model.
4. Add the module to the server in `build_server` in `src/cli.rs`.
5. Write its guides as files in `guides/<id>/`.
6. Give each new tool its section in [tools.md](tools.md).

The guide [adding-an-api](../guides/general/adding-an-api.md) has every step in full, and
`tests/second_api.rs` does all of it with a made-up API as the proof.

When CIG releases a new version of the SDK, the guide
[versions](../guides/general/versions.md) says how to tell what changed, and
`sdk/sc-5.0.4/PROVENANCE.md` ends with the steps to move to it.

## Rules that the code keeps

A change must not weaken these. `src/lib.rs` names the code for each.

- The fake game is the default. A real game needs `--live`.
- An action reaches a real game only with `--live-actions`, and only after the person
  confirmed that one action in a window on their own screen. No flag, environment variable
  or setting skips the window.
- The passphrase of a real game is never an argument of a tool and never part of an
  answer, a log line or an error.
- The server sends nothing about the person or their game anywhere. Its only request of
  its own is the daily version check to the project's site, which can be switched off
  (`src/version.rs`). Only `sc-blackbox-mcp update`, typed by a person, downloads
  anything.
- A capture file is written only where the person asked for it.

[live-mode.md](live-mode.md) says why.
