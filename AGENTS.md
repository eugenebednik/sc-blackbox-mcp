# AGENTS.md

SC Blackbox is an MCP server, with a skill, for developers who build apps and tools for
Star Citizen on CIG's Star Citizen SDK. An MCP server is a helper program that an AI coding
assistant, here called an agent, starts and talks to. This one gives an agent the SDK's API
reference, CIG's documents, guides, a fake game to test against, and tools to look at the
game's telemetry. It is not for playing the game.

This project is unofficial and independent. It is neither endorsed nor supported by Roberts
Space Industries or Cloud Imperium Games.

This file is for agents. It has three parts. Read the part for what you were asked to do.

| You were asked to | Read |
|---|---|
| install SC Blackbox for a person | [Part 1](#part-1-you-install-sc-blackbox-for-a-person) |
| build, test or fix an app that uses the game's telemetry or actions | [Part 2](#part-2-you-build-an-app-with-sc-blackbox) |
| change this repository: its code, its tests or its documents | [Part 3](#part-3-you-work-on-this-repository) |
| move this repository to a new release of CIG's SDK, or add a new API of it | [Part 3, "When CIG releases a new SDK version or a new API"](#when-cig-releases-a-new-sdk-version-or-a-new-api) |

Three rules hold in every part:

- Never ask for the game's passphrase, and never type it into a tool call, a file or a
  command. The person gives it to the program themselves, with `sc-blackbox-mcp setup` in a
  terminal of their own.
- Never switch on `--live` or `--live-actions` before you have read who may do it, and
  when: "Rules that always apply" in
  [guides/general/getting-started.md](guides/general/getting-started.md#rules-that-always-apply).
  Without them the server reaches only the fake game, which is enough to build and test.
- Never trigger an action in a real game that the person did not ask for by name.

## Part 1. You install SC Blackbox for a person

**First: open [docs/install-for-agents.md](docs/install-for-agents.md) and follow it from
the top.** It is the whole job: the rules, then seven steps that each end with a check.

- Ask the person before you download anything and before you change any configuration.
- The entry for your agent, and where it goes, is on your agent's page in
  [docs/agents/](docs/agents/). [docs/agents/other.md](docs/agents/other.md) is for an
  agent without a page.
- The skill is written by the program: `sc-blackbox-mcp skill FOLDER`, with your agent's
  skills folder. An agent that has no skills gets the block in
  [docs/agents-snippet.md](docs/agents-snippet.md) in its rules file instead.
- Do nothing the steps do not list.

## Part 2. You build an app with SC Blackbox

**First: find the tool `sdk_overview` and call it.** If it is not in your list of tools,
search for it: some agents load a server's tools only when you ask for them, or put the
server's name, `sc-blackbox`, in front of each. If you cannot find it, the server is not
connected: do Part 1, then come back.

Then read [skills/sc-blackbox/SKILL.md](skills/sc-blackbox/SKILL.md), unless your agent has
loaded the skill `sc-blackbox` already. It has the order of work for "build me an app that
...", the rules, and a line for each reference that says when to read it. In short:

1. Read the guide `building-apps` before you ask or write anything: `sdk_guide` with that
   topic, or [guides/general/building-apps.md](guides/general/building-apps.md).
2. Ask the person only what only they know. Decide the rest yourself.
3. Look up every name, number and type with `sdk_reference_search`, `sdk_describe` and
   `telemetry_client_constants`. Do not guess.
4. Build and test against the fake game, failures included: `telemetry_mock_start`. You
   need no game and no passphrase.
5. Hand over one command that starts the app, and a README.

What you build keeps to CIG's licence: free, for Star Citizen only, its own name, no game
artwork, marked unofficial, telemetry on the player's own devices only, and every action
started by a press of the player. [guides/general/licence-checklist.md](guides/general/licence-checklist.md)
has every point.

Two example apps are in [examples/](examples/): a client in TypeScript, and a dashboard for
a phone on the home network. Copy from them.

## Part 3. You work on this repository

**First: build and run the tests before you change anything**, so that you know the state
you start from:

```
cargo build --locked
cargo test --locked
```

The build ends with a line that starts with `Finished`. Every line of the tests that starts
with `test result:` says `ok` and `0 failed`. You need Rust 1.89 or newer, the Protocol
Buffers compiler `protoc` where your shell finds it, and the internet for the first build:
CIG's SDK crates come from GitHub.

Before you commit, run what CI runs on the code:

```
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

`cargo fmt --check` prints nothing when the code is formatted. These five lines were run in
a fresh clone on macOS on 2026-12-18. They were not run on Windows or Linux.

CI checks the documents and the site on every change too. After a change to a document
(`README.md`, `llms.txt`, or anything under `docs/`, `guides/`, `skills/` or `site/`), first
write the copies and build the site, as rule 4 below says. Then run the four checks of the
documents:

```
node scripts/ci/check-links.mjs
node scripts/ci/check-release-names.mjs
node scripts/ci/check-site.mjs
python3 scripts/check-docs.py
```

Each ends with a line that says that all is well, such as
`site/dist is what the build makes: 107 files, unchanged.` They need Node.js 22.18 or newer
and Python 3.8 or newer, and `check-docs.py` needs the program built. These four lines were
run on macOS on 2026-12-18.

[docs/development.md](docs/development.md) has the rest: what each check compares, the
examples' tests and the site. [CONTRIBUTING.md](CONTRIBUTING.md) says how a change gets in.

### Where things are

| Path | What it is |
|---|---|
| `src/` | The program: one binary, `sc-blackbox-mcp`. `src/lib.rs` says how it is put together. |
| `tests/` | The tests. `tests/common/mod.rs` has the stand-ins they share. |
| `guides/` | The guides the server gives through `sdk_guide`. Adding a guide is adding a file. |
| `sdk/` | Unchanged copies of CIG's files, with CIG's licence: the SDK's for one release, and the list of the game's actions from CIG's Stream Deck plugin. |
| `skills/sc-blackbox/` | The skill. All but `SKILL.md` and one note are copies: see below. |
| `docs/` | The documents for people, and under `docs/agents/` one page for each agent. |
| `docs/architecture.md`, `docs/security-model.md` | How the program is put together; what it promises about security, and why the promises hold. Change them with the code they describe. |
| `GOVERNANCE.md`, `ROADMAP.md` | Who decides and who does what, and how the project goes on without a maintainer; what the project plans for the next year, and what it will not do. |
| `examples/` | Two example apps, with their own tests. |
| `fuzz/`, `.clusterfuzzlite/` | The fuzz targets, a crate of its own, and how ClusterFuzzLite builds them for CI. A target calls only this project's code, never CIG's SDK. CONTRIBUTING.md, "Fuzz testing", says how to run them. |
| `site/` | The site at <https://blackbox.development.sc>. |
| `.claude-plugin/`, `plugin.json`, `mcp.json`, `gemini-extension.json`, `gemini-extension.md` | The packaging for agents that install plugins. `.claude-plugin/icon.png` is the project's logo, `logo/icon.svg`, drawn at 1024 pixels with `rsvg-convert -w 1024 -h 1024`. |
| `logo/` | The logo: the drawings for a dark and a light ground, and as an icon. `logo/README.md` says which file is for what. |

### The rules for a change

1. **Keep the five rules that are built into the code.** The fake game is the default and a
   real game needs `--live`. An action reaches a real game only with `--live-actions` and
   after the person confirmed that one action in a window on their screen. The passphrase
   of a real game is never a tool argument and never part of an answer, a log line or an
   error. The server sends nothing about the person or their game anywhere: its only
   request of its own is the daily version check to the project's site, which can be
   switched off, and only `sc-blackbox-mcp update`, typed by a person, downloads anything.
   A capture file stays on the computer. `src/lib.rs` names the code for each.
2. **Tests use the stand-ins.** No test touches the real key store, shows the real
   confirmation window, reads a real game folder or leaves anything behind. A stand-in for
   the confirmation window exists only in test code.
3. **CIG's files stay as released.** Never change a file under `sdk/` or
   `skills/sc-blackbox/references/sdk/`, except the one note in each that this project
   wrote. `tests/sdk_copies.rs` checks the hashes.
4. **Change the source, not the copy.** The skill carries copies: under `references/` the
   guides, `docs/install-for-agents.md`, `docs/agents/`, `docs/agents-snippet.md` and
   CIG's schema files; under `assets/` the example `examples/phone-dashboard`; and
   `LICENSE`. One more copy is at the top: `gemini-extension.md`, the block of
   `docs/agents-snippet.md`, which the Gemini CLI extension loads for the people who install
   it. After you change a source, write the copies again:

   ```
   cargo test --test skill_copies -- --ignored write_the_copies
   ```

   `cargo test` fails when a copy differs, and names this command. The site in `site/dist`
   is made from the documents and the skill. After a change to either, build it, and commit
   `site/dist` with your change. `node scripts/ci/check-site.mjs` fails when it differs.

   ```
   node site/build.mjs
   ```
5. **A new or changed tool gets its section in `docs/tools.md`**, and a guide when an agent
   needs to know how to use it. `python3 scripts/check-docs.py` compares the page with the
   program.
6. **Write for people the way the documents here do.** "You", short sentences, plain words,
   each term explained where it first appears. Every step says what to type, shows what
   comes back, copied from a real run, and says how to tell that it worked. Say in the text
   what you could not try.
7. **Do not write down a weakness of CIG's SDK or of the game**, in code, a test, a
   document or a commit message, and write no test that shows one. If you notice one, tell
   the person. [SECURITY.md](SECURITY.md) says where a report goes.
8. **No names of real people** in code, documents or metadata. An author is named by the
   GitHub account.
9. **No credit to an AI tool or a model**: no co-author line, no "generated with" line, in
   commits, code, documents or metadata.
10. **Small commits.** Each message says what changed and why.

### When CIG releases a new SDK version or a new API

Follow the guide that fits from its first step to its last, and do nothing that it does not
list:

- **A new release of CIG's SDK**, a new tag `sc-...`:
  [guides/general/updating-the-sdk.md](guides/general/updating-the-sdk.md). It moves the
  copies in `sdk/`, the four crates in `Cargo.toml`, the examples and every other place
  that names the release, in one pull request, and says what each command prints.
- **A new API in the SDK**, a crate or a schema package that the server does not cover:
  first the move above, then [guides/general/adding-an-api.md](guides/general/adding-an-api.md),
  in a pull request of its own.

**Every new reading, every new value of a state and every new action goes into the fake
game**, in the same pull request as the move, so that people can build with all of the SDK.
The scenario `all_readings` carries them, and tests fail when the schemas have one that it
does not.

Each Monday the workflow `.github/workflows/sdk-watch.yml` compares CIG's newest release
with `Cargo.toml` and opens an issue with the steps as a checklist. The issue names each
new reading, state and action. To make the same
comparison yourself, run `node scripts/ci/sdk-watch.mjs`. It also compares the list of the
game's actions in `sdk/` with the newest one that CIG publishes; by hand that is
`node scripts/ci/actions-watch.mjs`. The last part of the first guide says how to take over a
new list.

## The pointer files

Most agents read this file. Some read a file of their own name and not this one. For each of
those there is a pointer file: one line that makes the agent read this file, and nothing
else. Instructions are written here only.

| File | For | Why it is needed | Its one line |
|---|---|---|---|
| `CLAUDE.md` | Claude Code | It reads `CLAUDE.md`. It reads `AGENTS.md` by itself only from version 2.1.277 on, and not in every kind of session. | `@AGENTS.md` |
| `GEMINI.md` | Gemini CLI | It reads `GEMINI.md`, and `AGENTS.md` only when its setting `context.fileName` names it. | `@./AGENTS.md` |

The Gemini CLI extension does not load `GEMINI.md`: `gemini-extension.json` names
`gemini-extension.md` instead, the short block for people who build apps. So this file
reaches those who work on this repository, and not everyone who installs the extension.

No pointer file is needed for the agents whose documentation says they read `AGENTS.md`
itself: Codex, Cursor and Grok Build, GitHub Copilot in VS Code and in Visual Studio 2026
(from version 18.12 on), Google Antigravity, Windsurf (Devin), Cline, Zed, goose, Junie, Kiro
and OpenCode. That was checked against each product's documentation on 2026-12-23.

One chat with a page in `docs/agents/` reads neither: the plain Chat mode of JetBrains AI
Assistant. Its documentation names only rules files in `.aiassistant/rules/` of a project, so
it gets none of these rules in this repository, and there is no pointer file for it. The
agents in the JetBrains IDEs do read instruction files: Junie, Codex and GitHub Copilot read
`AGENTS.md`, and Claude Agent reads `CLAUDE.md`.

`tests/agent_files.rs` fails when a pointer file holds more than its line, when this file
does not name a pointer file, and when another instruction file for agents appears at the
top of the repository.
