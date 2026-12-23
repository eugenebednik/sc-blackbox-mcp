# Security review of SC Blackbox 0.2.0

This page is the record of a security review of SC Blackbox: what was checked, how, and
what was found. It checks the code against the promises and the boundaries that
[security-model.md](security-model.md) sets out, and it looks for what they miss. It is
for you if you check or change the code, or if you want to know how far the promises were
checked.

To report a security problem, follow [SECURITY.md](../SECURITY.md). Never put it into an
issue.

## The review in short

- **Date.** 19 December 2026.
- **Version.** 0.2.0, the release of that day, at commit
  `e3d5f27d73a05352aec36bf4731222f4b85c9f70` on `main`.
- **Reviewed by.** A maintainer, with an AI coding assistant.
- **Result.** Of the seven promises, four hold and three hold with a gap. None is broken.
  Two findings are of medium severity, four are low, and seven are notes. No finding lets
  the agent get the passphrase, or send an action to a game without the person's Confirm.
- **State of the findings.** All were open on the day of the review. Each says what should
  be done. Version 0.3.0 fixes F-1 to F-5, each with a test that fails without the fix, and
  the mistakes in the documents that this page lists: [pull request #17](https://github.com/eugenebednik/sc-blackbox-mcp/pull/17). It fixes N-5 in part. In 0.3.1, [pull request #26](https://github.com/eugenebednik/sc-blackbox-mcp/pull/26)
  fixes N-1, [pull request #27](https://github.com/eugenebednik/sc-blackbox-mcp/pull/27) fixes N-2,
  [pull request #28](https://github.com/eugenebednik/sc-blackbox-mcp/pull/28) fixes N-6, and
  [pull request #29](https://github.com/eugenebednik/sc-blackbox-mcp/pull/29) fixes N-3. Version 0.4.0 fixes N-5, and N-7 for
  links. F-6 and N-4 are open.

## What was reviewed

In scope:

- The program's code: everything in `src/`, and `build.rs`, which puts the schemas, the
  guides and the skill into the program.
- As evidence: the tests in `tests/`, the unit tests in `src/` and the fuzz targets in
  `fuzz/`.
- How a release is built and checked: `.github/workflows/`, `scripts/ci/`, `deny.toml` and
  `Cargo.lock`.
- The promises in [security-model.md](security-model.md), [SECURITY.md](../SECURITY.md)
  and [live-mode.md](live-mode.md), the parts [Update](install.md#update) and
  [The daily version check](install.md#the-daily-version-check) of install.md, and the
  part of the [README](../README.md#what-sc-blackbox-does-and-does-not-do-on-your-computer)
  on what the program does on your computer.

Out of scope:

- CIG's SDK, its crates and its files in `sdk/`, and the game. This project does not
  review them, as [What you cannot expect](security-model.md#what-you-cannot-expect) says.
  A weakness there goes to CIG.
- The example apps in `examples/`, the site in `site/` and the web server that serves it.
- The agents, their models and their MCP clients.
- The code of the other crates the program uses. cargo-deny checks them for known
  vulnerabilities in CI; their code was not read.
- GitHub's settings, such as who may push a tag or merge into `main`. They are not in the
  repository, so they could not be checked here.

## How it was done

1. Each promise, and each place where trust changes, was traced to the code that keeps it:
   the function, its file and line, and the test that shows it.
2. For each party that is not trusted, the review asked what it could do that no promise
   names: an agent that was misled, a hostile answer from a web site or a local service, a
   release that is not what it should be, another account on the same computer, a link
   (a symbolic link) in a folder the program writes to, and the environment variables the
   program reads.
3. One finding, F-2, was confirmed by a run of the program against its own fake game, in a
   temporary folder. Nothing else was tried by hand.
4. `cargo test --locked` ran on macOS at the reviewed commit with this page added. Every
   test passed: [The test run](#the-test-run) has the numbers.

What was not done: no run on Windows or Linux, no real game, no confirmation window on a
screen, no fuzzing beyond what CI does, and no reading of other crates' code. The code for
Windows was read and not run.

## The security requirements and the boundary

The requirements are the seven promises in
[What you can expect](security-model.md#what-you-can-expect). Two matter most: the
passphrase never reaches the agent or any address but the game's, and nothing reaches a game
without the person's switches and, for an action, the person's Confirm.

The boundary is the program's own process and the files it writes. Inside it are the
program, the switches the person set at start, and the passphrase once it was read. Outside
it, and not trusted:

- the agent and everything it sends: tool names, arguments, addresses and paths;
- the game, the fake game and any service at an address the program dials;
- the web: the version check's answer, GitHub's answers and a release's files;
- the files the program reads: the game's profile, captures and its own settings.

Trusted, because the program has no way to check them: the person at the terminal and at
the window, and the system's own programs at their fixed places (curl, `osascript`,
`zenity`) and its key store.

Left out, because the program cannot keep them out: the programs that run under the
person's own account. [security-model.md](security-model.md#who-or-what-could-do-harm)
leaves them out of its case too, and so does this review.

The six places where trust changes are those of
[Where trust changes](security-model.md#where-trust-changes). Each has a row below.

## Do the promises hold?

"Holds" means that the code keeps the promise as the documents word it. "Holds with a gap"
means that it keeps it in the usual case, and a finding below names a case where it does
not, or where the words promise more than the code checks. "Does not hold" means it is
broken: no promise is.

| Promise | Result | Evidence |
|---|---|---|
| 1. The fake game is the default. | holds | `Env::new` starts with `live` off (`src/env.rs:55`). `Telemetry::require_live` (`src/telemetry/connection.rs:630`) stops `connect`, `reconnect_now` and `probe_tool` for anything but the fake game. `build_server` lets `--live-actions` and `--game-address` count only with `--live` (`src/cli.rs:1565`). Tests: `a_fresh_install_cannot_reach_a_game` (`tests/live_rules.rs`), `live_actions_without_live_stay_off_however_the_server_is_built` (`tests/cli.rs`), `no_packaged_entry_switches_a_real_game_on` (`tests/agent_files.rs`). |
| 2. An action needs your yes. | holds | `trigger_tool` (`src/telemetry/actions.rs:165`) checks `--live-actions` (line 195), the game's own list, one window at a time (line 228), the answer, and that the connection is still the one the window named (line 273). `NativeConfirm` (`src/confirm.rs`) makes Cancel the default on all three systems, counts no answer within `CONFIRM_TIMEOUT` (20 seconds) as Cancel, and sends nothing when no window can be shown. An action name is visible ASCII of at most 128 characters (`is_plain_action_name`). Tests: `an_action_reaches_a_game_only_after_the_person_confirmed_that_one_action` and `one_window_at_a_time_and_only_for_the_connection_it_named` (`tests/live_rules.rs`), `the_program_has_one_confirmation_window_and_it_is_the_real_one` (`tests/cli.rs`). The window on Windows was read, not run. |
| 3. The passphrase stays out of the agent's reach. | holds | `connect` refuses a `passphrase` argument for a game (`src/telemetry/connection.rs:1208`). `Secret` never prints its text and wipes it from memory (`src/secrets.rs`). `game_passphrase` and `Env::with_env_passphrase` (`src/env.rs:91`) give every passphrase to the redactor before it is used. `BlackboxServer::call` (`src/server.rs:105`) scrubs each value of an answer, then the whole text. `init_logging` and `install_panic_hook` (`src/cli.rs:1489` and `1522`) send log lines and panic messages through the redactor. What a service says is scrubbed before it is cut (`rpc_error`, `src/telemetry/status.rs`). Tests: in `tests/live_rules.rs`, among them `a_service_that_echoes_the_passphrase_does_not_get_it_into_an_answer` and `the_program_with_live_never_writes_the_passphrase_to_an_answer_or_a_log_line`; `the_program_never_writes_a_passphrase_from_the_profile_to_an_answer_or_a_log_line` (`tests/profile_connect.rs`); the fuzz target `redact`. N-1 says which forms the redactor does not find. |
| 4. The passphrase goes only to the game. | holds with a gap | `check_game_address` (`src/telemetry/connection.rs:647`) reads the address into a host and a port (`parse_address`, `src/env.rs:192`) and asks `Env::allows_game_address` (`src/env.rs:112`). What is dialled is built from those two parts. `setup` and `doctor --game` ask before they send the passphrase to an address that was named. Test: `with_live_the_passphrase_goes_from_the_key_store_to_the_games_address_only` (`tests/live_rules.rs`). Gap: F-3. |
| 5. It connects only where this list says. | holds with a gap | There is one way to the web, `SystemCurl` (`src/web.rs`), and only the version check and `update` use it: `only_the_version_check_and_update_reach_a_web_address_and_only_through_curl` and `no_crate_that_calls_home_is_among_the_dependencies` (`tests/cli.rs`). The check asks only when it is on, when it is due, and when its try could be noted first (`DailyCheck::run`, `src/version.rs:423`); see `tests/version_check.rs`. A probe of anything but the fake game needs `--live`. Gap: F-1. |
| 6. It writes only what you or your agent ask for. | holds with a gap | A test lists the files that write (`the_code_that_reads_the_games_profile_has_nothing_to_write_with`, `tests/cli.rs`). A new capture is made only where no file is (`create`, `src/telemetry/capture.rs:208`). With `overwrite`, only an empty file or a capture is replaced (`check_write_target`, line 175), and never inside the game's folder. The skill replaces a file only with `--replace` (`write_skill`, `src/skill.rs:85`). The settings file has no field for a passphrase (`Stored`, `src/settings.rs`). Gaps: F-2, F-4, F-5. |
| 7. A release file is what this project built. | holds | `.github/workflows/release.yml`: the tag must be the version and on `main`; nothing is cached; each program is built twice, the archives are made twice, and both must have the same bytes; `SHA256SUMS` is written, each file is attested, and the job that publishes checks the sums again first. Only the jobs `attest` and `publish` may write. Every action is pinned to a full commit. Who may push a tag is a setting of GitHub, and was not checked. |

## Where trust changes

| Place | Result | Evidence |
|---|---|---|
| 1. Agent and program | holds with a gap | `ToolDef::check` (`src/tool.rs:308`) refuses an unknown, a missing or a mistyped argument before the handler runs, and handlers check ranges with `Args::u64_in`. A panic in a handler becomes an answer. Every answer passes the redactor. Gaps: F-1 and F-2, about paths, and N-2, about text from outside. |
| 2. Person and program | holds | The switches are read once, at start, and no tool changes them. `zenity` is used only from `/usr/bin` or `/bin`, when root owns it and nobody else may write it (`src/confirm.rs:216`); `osascript` only as `/usr/bin/osascript`. The window's text is an argument and never part of a script. The window's program is started without the passphrase's variable (line 129). `setup` and `doctor --game` need a terminal (N-6). |
| 3. Program and the network | holds with a gap | `curl_arguments` (`src/web.rs`) puts `--disable` first, so curl reads no settings file; it allows https only, also after a redirect (`--proto`, `--proto-redir`), TLS 1.2 or newer, and sets a time and a size limit. curl is used only from its fixed place, and on macOS and Linux only when root owns it. The site's answer is read only as a version number (`read_latest`, `src/version.rs:369`). `update` checks the archive against `SHA256SUMS` before it unpacks it (`src/update.rs:658`), takes out one file of a fixed name, and starts the new program once before it puts it in place. Tests: `tests/update.rs`, `tests/version_check.rs`, the fuzz targets `latest_version` and `release_archive`. Gaps: F-1, F-6, N-4, N-5. |
| 4. Program and files | holds with a gap | The game's profile is only read: a test fails when `src/game_profile.rs` holds a call that writes. It is read only when it is a regular file of at most 8 MiB. Captures and the skill: as promise 6 says. Gaps: F-2, F-4, F-5, N-5, N-7. |
| 5. Project and outside code | holds | `deny.toml` refuses every registry but crates.io and every git source but CIG's repository at a tag. Jobs may only read, and check out without keeping credentials. The few rights to write are named and explained: `attest` and `publish` in the release, the Scorecard's upload, and the issue that `sdk-watch.yml` opens. Every action is pinned to a full commit. The Linux build runs in an image named by its digest, and `scripts/ci/install-protoc.sh` checks protoc against a SHA-256. |
| 6. Release and you | holds with a gap | As promise 7 says. `update` checks a checksum that comes from the same release, and not who built the file: F-6. |

## The common weaknesses

The rows of the table in [Common weaknesses](security-model.md#common-weaknesses), checked
against the code.

| Weakness | Result | Evidence |
|---|---|---|
| Memory errors (CWE-787, CWE-125, CWE-416, CWE-476) | holds | One `unsafe` block, the message box on Windows (`src/confirm.rs:361`). `#![forbid(unsafe_op_in_unsafe_fn)]` is set in `src/lib.rs`. |
| OS command and code injection (CWE-78, CWE-77, CWE-94) | holds | No shell. curl, `osascript` and `zenity` start from fixed paths, and texts and addresses go to them as arguments. |
| Improper input validation (CWE-20) | holds | As place 1 says. |
| Exposure of sensitive information (CWE-200, CWE-532, CWE-312) | holds | As promise 3 says. See N-1 and N-3. |
| Hard-coded credentials (CWE-798) | holds | None in the code or the tests; the passphrases in the tests are made up. Secret scanning is a setting of GitHub and was not checked. |
| Missing authorization (CWE-862, CWE-306) | holds | As promises 1 and 2 say. |
| The agent chooses where the program connects (CWE-918) | holds with a gap | F-1, F-3. |
| Path traversal (CWE-22) | holds with a gap | F-2, F-4, F-5, N-7. |
| Download of code without an integrity check (CWE-494) | holds with a gap | F-6. |
| Uncontrolled resource use (CWE-400) | holds with a gap | N-5. |
| Untrusted data read into structures (CWE-502) | holds | Frames are decoded into the schema's own types, and nothing from outside is run. |
| A vulnerable dependency (CWE-1395) | holds | cargo-deny in CI, and every build uses the lock file (`--locked`). |

## What the model leaves out

- **Other accounts on the same computer.** The model puts programs that run as you, and the
  network between two computers, outside its case. It says nothing of another account on a
  computer that people share. Such an account can make files and links in folders that
  everybody may write to. F-4 needs it.
- **What a capture holds.** The model limits where a capture may be written, not what is in
  it. Through the fake game, the agent decides much of a capture's content: F-2.
- **Paths that lead away from this computer.** A path can name a folder on another
  computer: F-1.
- **Text from outside in the agent's conversation.** The model treats the agent as not
  trusted, but says nothing about the text the program hands it: N-2.

## Findings

What each severity means here:

- **High**: somebody who is not at this computer, or a misled agent with no more than this
  program's tools, can get the passphrase or send an action without the window.
- **Medium**: a misled agent, with no more than this program's tools, can break promise 5
  or 6, or reach past the program.
- **Low**: it needs another account on the same computer, a release that is not what it
  should be, or an unusual setup.
- **Note**: no promise breaks. A change would make the code match its documents, or add a
  layer of defence.

| | Severity | Finding | What should be done | State |
|---|---|---|---|---|
| F-1 | medium | A capture's path can name another computer. | Refuse a path on another computer before anything looks at it. | fixed in 0.3.0 |
| F-2 | medium | A capture can carry lines the agent chose, in a new file anywhere the person may write. | Write captures only below a folder the person names, or only files of one fixed extension. | fixed in 0.3.0 |
| F-3 | low | The passphrase may go to any address of this computer at port 2942. | Allow `127.0.0.1:2942` and the named address, and nothing else. | fixed in 0.3.0 |
| F-4 | low | With `overwrite`, a capture's path is checked once and opened again later. | Open the file once, without following a link, and write into it. | fixed in 0.3.0 |
| F-5 | low | The skill command follows links in the folder it writes. | Refuse a link, and make new files only where nothing is. | fixed in 0.3.0 |
| F-6 | low | `update` trusts whoever can change a release's files. | Check the release's build attestation, or a signature, before the new program runs. | open |
| N-1 | note | The redactor finds the forms it knows. | Say in security-model.md which forms. | fixed in 0.3.1 |
| N-2 | note | Text from outside reaches the agent as it is. | Say so where the documents say that the agent sees the answers. | fixed in 0.3.1 |
| N-3 | note | curl and the program that `update` tries get the passphrase's variable. | Remove the variable there, as for the window. | fixed in 0.3.1 |
| N-4 | note | On Windows, curl's place comes from an environment variable. | Ask the system for its folder, or say so. | open |
| N-5 | note | Some size limits are checked after the read. | Read with a limit in each place. | fixed in 0.3.0 and 0.4.0 |
| N-6 | note | The program cannot tell a person from a program at a terminal. | Say what the check is. | fixed in 0.3.1 |
| N-7 | note | The check for the game's folder has edges. | Resolve the path first, and refuse the folder above a channel folder too. | fixed in 0.4.0 for links; the folder above a channel folder stays as it is |

### F-1. A capture's path can name another computer (medium)

State: fixed in 0.3.0, [pull request #17](https://github.com/eugenebednik/sc-blackbox-mcp/pull/17).

`check_capture_path` (`src/telemetry/capture.rs:56`) takes any absolute path. On Windows a
path of the form `\\host\share\file` is absolute, and so is a path on a network drive. On
every system, a folder where a share of another computer is mounted is a path like any
other. Every capture tool looks at the path at once (`path.is_dir()`). Then
`telemetry_capture_record`, `telemetry_capture_write_sample`, `telemetry_capture_inspect`,
`telemetry_capture_frame`, and `telemetry_mock_start` with `capture_path`, read or write
there.

So a misled agent can make the program connect to a computer that promise 5 does not list.
With `--live`, it can have the player's telemetry written there, which breaks the rule that
a capture file stays on this computer (`src/lib.rs`, rule 5). On Windows, opening a share
also makes the system prove the person's sign-in to that computer (NTLM), and that computer
can keep the proof and try to guess the password from it. This was read in the code and not
tried: there was no Windows computer.

What should be done: refuse a path on another computer before any call touches it. On
Windows, refuse a path that starts with two backslashes or two slashes, and a drive that
the system reports as remote. On macOS and Linux, refuse a file system that is mounted from
the network. A test with such a path should show that nothing was looked at.

### F-2. A capture can carry lines the agent chose, in a new file anywhere the person may write (medium)

State: fixed in 0.3.0 the second way, with the fixed extension `.bin`: [pull request #17](https://github.com/eugenebednik/sc-blackbox-mcp/pull/17).

The agent sets the fake game's frames (`frames_json` of `telemetry_mock_start`), and the
texts in a frame are written into a capture as they are. `telemetry_capture_record` then
writes those frames into a new file at any path the person may write to. In a run against
the fake game, a text with a line of the reviewer's choice was recorded into a new file in
a temporary folder, and that line stood whole, on a line of its own, in the file. With
`overwrite`, an existing empty file can be replaced the same way.

Some programs read a file line by line and pass over what they do not understand. A new
file in a place where such a program looks would make it act on the agent's line.
[Common weaknesses](security-model.md#common-weaknesses) accepts, under CWE-22, that the
agent may name any path, because "what the program does there is limited". The place is
limited; the content is not. This matters most where an agent may call this server's tools
without asking, but must ask before it writes a file itself.

What should be done: write captures only below one folder that the person names when the
server starts, as they name `--game-address`. If that is too much, write only files whose
name ends in one fixed extension and does not start with a dot.

### F-3. The passphrase may go to any address of this computer at port 2942 (low)

State: fixed in 0.3.0, [pull request #17](https://github.com/eugenebednik/sc-blackbox-mcp/pull/17).

`Env::allows_game_address` (`src/env.rs:112`) allows every address of this computer at port
2942: `127.0.0.1`, and also `localhost`, `[::1]` and the rest of `127.0.0.0/8`. The unit
test `the_passphrase_goes_only_to_the_default_address_or_the_named_one` (`src/env.rs`)
shows this. Promise 4 names `127.0.0.1:2942`; the threat table says "the game's default
port on this computer", which is what the code does.

When the agent names one of the other addresses, the passphrase goes to an address that
promise 4 does not name. Where `localhost` leads also depends on how the system resolves
the name.

What should be done: allow exactly `127.0.0.1:2942`, the default, and otherwise only the
address the person named. Or word promise 4 as the code is, and say why that is enough.

### F-4. With overwrite, a capture's path is checked once and opened again later (low)

State: fixed in 0.3.0, [pull request #17](https://github.com/eugenebednik/sc-blackbox-mcp/pull/17).

In `record_tool` (`src/telemetry/capture.rs`), `check_write_target` runs before the
recording starts. With `overwrite`, the path is opened again by name when the recording
ends, up to 30 seconds later (line 326), and a link put at the path in that time is
followed. In a folder that every account may write to, such as `/tmp` on
macOS, another account can put a link there and so have the capture replace a file of the
person's. `write_sample_tool` has the same gap, for a much shorter time. Without
`overwrite`, a recording that got no frame removes its file by name (line 334), which has
the same kind of gap.

What should be done: open the file once, when the recording starts, without following a
link, and write into that open file. Or write a new file beside it and rename it over the
path at the end.

### F-5. The skill command follows links in the folder it writes (low)

State: fixed in 0.3.0, [pull request #17](https://github.com/eugenebednik/sc-blackbox-mcp/pull/17).

`write_skill` (`src/skill.rs:85`) reads and writes each file of the skill by its name. A
file that is a link is followed. A link that leads to no file is written through without
`--replace` (line 142), and with `--replace` the file a link leads to is replaced. A
skills folder inside a project that somebody else made, such as one cloned from a
repository, can carry such links.

What should be done: look at each path with `symlink_metadata` before it is read or
written, refuse a link, and make a new file only where nothing is (`create_new`).

### F-6. `update` trusts whoever can change a release's files (low)

`update` (`src/update.rs:526`) takes `SHA256SUMS` and the archive from the same release.
Somebody who can change a release's files, for example with a stolen token, can change
both. The documents say this: the checksum is no signature, and `gh attestation verify`
shows who built a file. But `update` does not check that. It starts the new program once,
to see its version, and then puts it in place.

What should be done: before the new program is started, check the release's build
attestation, which each release carries as `sc-blackbox-mcp.intoto.jsonl`, against this
repository and its release workflow. Or sign `SHA256SUMS` with a key whose public half is in
the program.

### Notes

**N-1. The redactor finds the forms it knows.** It removes the passphrase as it is, as JSON
and `{:?}` escape it up to two times, and its first part in front of the ellipsis of a cut
(`src/redact.rs`). Other forms pass: the passphrase in upper case, in base64,
percent-encoded, or split over two values. Only a service that was sent the passphrase can
make them, and that service has it already. Say in security-model.md which forms are
covered.

State: fixed in 0.3.1: [security-model.md](security-model.md#what-the-redactor-removes)
names the forms that are removed and the ones that are not, [pull request #26](https://github.com/eugenebednik/sc-blackbox-mcp/pull/26).
Since 0.4.0 only a whole passphrase is removed, and that page says why.

**N-2. Text from outside reaches the agent as it is.** What the game, a capture or a local
service says becomes part of the agent's conversation: texts in frames, a service's status
message, up to 200 characters of what a probed port answers. So does the label of the
newest version from the site's answer: up to 64 letters, digits, dots and hyphens, in the
line that `call_tool` adds after the redactor (`src/server.rs:274`). That line cannot hold
the passphrase, since it is built from a version number. An agent's model may read words in
any of these as instructions. The program cannot prevent that, and no promise depends on
it, but the documents could say so where they say that the agent sees the answers.

State: fixed in 0.3.1: [security-model.md](security-model.md#what-you-cannot-expect) says
it at "Your agent sees the answers", [pull request #27](https://github.com/eugenebednik/sc-blackbox-mcp/pull/27).

**N-3. curl and the program that `update` tries get the passphrase's variable.** The
window's program starts without `SC_BLACKBOX_TELEMETRY_PASSPHRASE` (`src/confirm.rs:129`).
curl (`SystemCurl::get`, `src/web.rs`) and the new program that `update` starts
(`run_program`, `src/update.rs:459`) get it when it is set. Neither uses it. Remove it there
too.

State: fixed in 0.3.1: both are started without the variable, with a test each that fails
without the fix (`curl_is_started_without_the_passphrase` in `src/web.rs`, and
`tests/child_environment.rs`), [pull request #29](https://github.com/eugenebednik/sc-blackbox-mcp/pull/29).

**N-4. On Windows, curl's place comes from an environment variable.** `curl()`
(`src/web.rs:191`) builds the path from `SystemRoot`, and does not check who owns the file,
as it does on macOS and Linux. Whoever sets the server's environment can already change how
it starts, which is outside the model, so this changes no promise. But "a fixed place" is
fixed by the environment. Ask Windows for its system folder (`GetSystemDirectoryW`), or say
so in the documents.

**N-5. Some size limits are checked after the read.** `SystemCurl::get` reads all that curl
writes and compares its size afterwards (`src/web.rs:116`). `--max-filesize` stops curl
early only where curl knows the size, or is new enough to count during the transfer, so an
old curl could hand over more until the time limit. `zip_entry` reserves memory for the
size the archive names, up to 4 GiB, before it unpacks (`src/update.rs:318`); that runs
only after the checksum matched. The game's profile is measured and then read whole
(`read_profile`, `src/game_profile.rs:558`), so a file that grows in between is read whole.
Read with a limit in each place, and reserve no more than the program's own limit.

State: fixed. Since 0.3.0 the archive and the game's profile are read with a limit. Since
0.4.0 the program reads no more of curl's answer than the limit and one byte, and then stops
curl, or two seconds after curl's own time limit. The tests in `src/web.rs` start a stand-in
for curl that writes too much, and one that hangs.

**N-6. The program cannot tell a person from a program at a terminal.** `setup` and
`doctor --game` check that input and output are terminals (`StdTerminal::is_interactive`,
`src/cli.rs:309`). A program that runs as the person can open a terminal of its own and
pass. `update` checks nothing: an agent that may run commands can run it without the
person's yes, though it puts in place only a newer release whose checksum matched. Programs
that run as you are outside the model, so no promise breaks, but "a terminal that a person
opened" says more than the check does.

State: fixed in 0.3.1: [architecture.md](architecture.md), [live-mode.md](live-mode.md),
[usage.md](usage.md) and [security-model.md](security-model.md) say what the check is, and
that `update` checks nothing of the kind, [pull request #28](https://github.com/eugenebednik/sc-blackbox-mcp/pull/28).

**N-7. The check for the game's folder has edges.** `game_folder_holding`
(`src/telemetry/capture.rs:163`) looks for `Bin64` or `Data.p4k` in the folders above the
path, as it was written. It does not catch the folder above a channel folder, such as
`StarCitizen` above `LIVE`, or a path through a link into a folder inside the game's folder.
Resolve the path (`canonicalize`) before the check, and refuse a folder that holds a game
folder too.

State: fixed in 0.4.0 for links: the path is resolved before the check
(`no_capture_is_written_into_the_game_folder_through_a_link` in `tests/fake_game.rs`). The
folder above a channel folder is still allowed: the game's folder is the one that holds
`Bin64` or `Data.p4k`, and a new `.bin` file above it changes no file of the game.

## What the review found in the documents

Version 0.3.0 corrects all of these: [pull request #17](https://github.com/eugenebednik/sc-blackbox-mcp/pull/17).

- [Where trust changes](security-model.md#where-trust-changes), item 2, says: "The window
  belongs to the program's own process." That is so on Windows. On macOS and Linux the
  window is another program, `osascript` or `zenity`, which the server starts.
- Promise 4 names `127.0.0.1:2942`. The code allows every address of this computer at port
  2942: F-3.
- Item 4 of the same part says that the skill command replaces a file only with
  `--replace`, and that the game's profile is read only up to 8 MiB. F-5 and N-5 name the
  exceptions.
- [Secure design](security-model.md#secure-design), "Complete mediation", says that each
  answer passes the redactor. The line about a newer version is added after it (N-2).
- [live-mode.md](live-mode.md#what-the-server-does-with-your-game) says that only the word
  yes sends the passphrase to a named address in `doctor --game`. `y` does too (`says_yes`
  in `src/cli.rs`).
- A comment in the test `the_code_that_reads_the_games_profile_has_nothing_to_write_with`
  (`tests/cli.rs`) says that the program writes only its settings, captures and samples. The
  skill, `update` and the version check write too. The test's own checks are right.

## The test run

`cargo test --locked` ran on macOS on 19 December 2026, at the reviewed commit with this
page added. It needs no network and no game. 301 tests passed, none failed, and one was
left out on purpose: `write_the_copies` in `tests/skill_copies.rs`, which writes the skill's
copies and runs only when it is named.

The checks of the documents passed too: `python3 scripts/check-docs.py`,
`node scripts/ci/check-site.mjs` after `node site/build.mjs`, and
`node scripts/ci/check-links.mjs`.

## The next review

The next review is due when a promise changes, when the program gets a new kind of
connection or writes a new kind of file, and at the latest by 19 December 2031, five years
after this one. It starts with the findings above that are still open.
