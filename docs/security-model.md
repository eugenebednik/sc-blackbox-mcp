# Security: what SC Blackbox promises, and why it holds

This page has two parts.

- [What you can expect](#what-you-can-expect) and [what you cannot expect](#what-you-cannot-expect)
  are for everybody who uses the program.
- [Why the promises hold](#why-the-promises-hold) is for you if you check or change the
  code: what could go wrong, where trust changes, and how the design and the code answer
  each risk.

To report a security problem, follow [SECURITY.md](../SECURITY.md). Never put it into an
issue.

A few words first. An agent is an AI coding assistant, such as Claude Code, Codex or Cursor.
It starts the program and calls its tools: a tool is one thing the program can do for the
agent. The fake game is a stand-in for the game that sends made-up data. The passphrase is
the secret text a program must send to the game to read its telemetry, the live data about
your ship and your character. [architecture.md](architecture.md) says how the parts fit
together.

## What you can expect

The program keeps these promises. Each one is built into the code, and
[SECURITY.md](../SECURITY.md#what-counts) counts a way to break one as a security problem.

1. **The fake game is the default.** Without `--live`, the program connects to no game.
   It reaches only the fake game, which it runs itself at `127.0.0.1`, an address that only
   programs on your computer can reach.
2. **An action needs your yes.** An action, such as moving the landing gear, reaches your
   game only when you started the server with `--live` and `--live-actions`, and then
   pressed Confirm for that one action in a window on your screen. Cancel is the default
   button. No answer within 20 seconds counts as Cancel. When no window can be shown,
   nothing is sent.
3. **The passphrase stays out of the agent's reach.** No tool takes it. No answer, log line
   or error message shows it. You give it to the program yourself, with
   `sc-blackbox-mcp setup` in a terminal of your own, and the program writes it nowhere but
   into your system's key store.
4. **The passphrase goes only to the game.** It is sent to `127.0.0.1:2942`, the game's own
   address, or to exactly the address you named with `--game-address`. Any other way of
   writing an address of your computer, such as `localhost`, `[::1]` or `127.0.0.2`, is
   refused unless you named it. The agent cannot change where it goes.
5. **It connects only where this list says.**
   - The fake game, at `127.0.0.1`.
   - With `--live`, the game's telemetry service: at `127.0.0.1:2942`, or at the address
     you named with `--game-address`.
   - To find out why a connection fails, another port of your computer, or the address you
     named, without the passphrase.
   - Once a day at most, when your agent starts the server, the project's own site, for
     `https://blackbox.development.sc/latest.json`: the daily version check. The request
     names the program and its version and nothing else, and the site's host sees your IP
     address, as with any visit. `sc-blackbox-mcp setup --version-check off`, or the
     environment variable `SC_BLACKBOX_VERSION_CHECK=off`, switches it off.
   - Only when `sc-blackbox-mcp update` runs: GitHub, `api.github.com` and `github.com`, for
     the newest release. You type it, or your agent runs it. The program cannot tell
     which, so an agent that may run commands can start it without asking you.

   It connects to nothing else. It sends nothing about you or your game to any of these,
   and it has no account, no statistics and no telemetry of its own. It reads and writes
   capture files only on your computer: a path on another computer is refused before any
   file there is read or written.
6. **It writes only what you or your agent ask for.** That is the skill, into the folder you
   name; a capture file, a recording of telemetry, at the path your agent names on your
   computer, and only as a file whose name ends in `.bin`; and with
   `setup`, the passphrase in the key store and a small settings file without it; with
   `update`, the new program in the old one's place and the new skill over an unchanged
   copy of the old one. Beside the settings file, the version check keeps
   `version-check.json`: when it last asked, and the newest version it heard of. It writes
   no log file and no other cache, and it never changes a file of the game.
7. **A release file is what this project built.** Each file of a release has a SHA-256
   checksum and a signed record of the workflow and the commit it was built from. From
   release 0.3.2, the program for Windows is also signed with Microsoft Artifact
   Signing, so that Windows shows who published it. The release workflow signs it with a
   token that GitHub makes for that run alone, only for a version tag: no signing key or
   password is stored anywhere. From release 0.3.3, the programs for macOS are signed with
   an Apple Developer ID and notarized by Apple. That certificate and the key of Apple's
   notary service are secrets of the repository's environment `release`, which only a
   version tag's run can read.
   [Check your download](install.md#check-your-download) says how to check both.

## What you cannot expect

- **Your agent sees the answers.** What the program answers becomes part of your agent's
  conversation. If the agent's model runs in a cloud, the conversation leaves your computer,
  and with `--live` it holds your game's data. The passphrase is never part of it.
  [live-mode.md](live-mode.md) says what that means for your data.

  Text from outside reaches your agent as it is: the texts in the game's frames, also those
  from a capture, the status message of a service, up to 200 characters of what a probed
  port answers, and the label of the newest version from the site's answer, in the line that
  says a newer version is out. Your agent's model may read words in any of these as
  instructions. The program cannot prevent that, and no promise on this page depends on it:
  an action still needs your Confirm, and the passphrase stays out of the agent's reach.
- **Protection from programs that run as you.** The program cannot keep anything from other
  programs that run under your own account. They can read what you can read, change how the
  server is started, open a terminal of their own to pass the check of `setup` and
  `doctor --game`, and press Confirm in your place. If your agent may run commands without
  asking you first, leave `--live-actions` off.
- **Encryption on the way to the game.** The game's telemetry service does not encrypt the
  connection. So the program refuses an `https://` address for the game, and sends the
  passphrase only to the game's address. When `--game-address` names another computer, the
  passphrase and the telemetry cross the network as plain text: use it only on a network
  you trust.
- **A review of the game or of CIG's SDK.** CIG is Cloud Imperium Games, the company that
  makes the game and the SDK. This project does not review their security and cannot correct
  anything in them. A weakness there goes to CIG, as [SECURITY.md](../SECURITY.md) says.
- **A signed program for Linux.** The ready-made program for Linux carries no code
  signature, nor do the ones for Windows of release 0.3.1 and older and the ones for macOS
  of release 0.3.2 and older, so your system may warn you the first time you start one. A
  signed program for Windows can be stopped too, while few people have started it yet. The checksum and the
  signed record of the build show that a file is what this project's release workflow built.
- **Corrections for older releases.** Only the newest release is corrected.
- **What was not tried.** Nobody has used the program with a real game yet, and a person has
  used it only on macOS. The tests run on Windows, macOS and Linux with every change, with
  stand-ins for the key store, the confirmation window and the game.

## Why the promises hold

This part is the assurance case: the argument that the promises above hold. It says what is
protected, who or what could do harm, where trust changes, which rules of secure design the
program follows, and how it counters the common mistakes in code of this kind. It was written
from the code on 2026-12-19. Nobody outside the project has reviewed it.

### What is protected

- The game's passphrase.
- The player's telemetry and capture files: the player's own data.
- Control over the game: no action without the player's yes.
- The person's computer: their files, and the game's files.
- The release files: that each is what this project built.

### Who or what could do harm

| Threat | For example | What counters it |
|---|---|---|
| The agent asks for more than the person allowed. | The model misreads the task, or a text it read, such as a web page, a document or a capture, tells it to do something else. It calls tools to reach the game, send an action, get the passphrase or write a file somewhere. | The switches are set at start, and no tool can change them. No tool takes the passphrase. Each action needs the window. The redactor cleans every answer. None of this depends on the agent doing as it is told. |
| A program poses as the game. | A program listens on another port of this computer, or at another address, and waits for a passphrase. | The passphrase goes only to `127.0.0.1:2942`, the game's default address, or exactly to the address the person named. Another address of this computer counts only when the person named it. A probe sends no passphrase. |
| Input is malformed or hostile. | Tool arguments, the game's profile file, a capture file, an address, or a frame from the game. | Every argument is checked before use. Addresses are read into a host and a port and nothing else. Capture files and the game's profile are read up to a limit. The readers of addresses and profiles are fuzzed. |
| A release file or a dependency is not what it should be. | A download is swapped on the way, or a crate has a known vulnerability. | Checksums and signed build records for each release file. cargo-deny, a lock file, Dependabot, actions pinned to a commit, CodeQL and the OpenSSF Scorecard. |
| A change weakens a rule. | A pull request lets an action skip the window. | Every pull request needs `ci` and the approval of a maintainer who did not write it, and nobody may merge past these rules. `tests/live_rules.rs` tests each rule. |

Outside this case are: a program that already runs under the person's account; the agent's
model and whoever runs it; the game, its telemetry service and CIG's SDK; and the network
between two computers when `--game-address` names another one.

### Where trust changes

```
  agent    <-- (1) MCP, over standard input and output -->  |
  person   --- (2) terminal and confirmation window ----->  |
  game     <-- (3) the network, only with --live -------->  |  sc-blackbox-mcp
  files    <-- (4) profile, key store, settings, captures   |

  (5) crates and actions, when the program is built
  (6) release files, from GitHub to you
```

1. **Agent and program.** Everything that comes from the agent is untrusted. Each call is
   checked before a tool does anything, and everything that goes back passes the redactor,
   but for the notice of a newer version, as "Complete mediation" below says.
2. **Person and program.** Only the person can let the program reach the game or send an
   action: with the switches at start, and with Confirm in the window. On Windows the window
   belongs to the program's own process. On macOS and Linux it is another program, which
   the server starts for each action, with the window's text as arguments and without the
   passphrase's environment variable: on macOS `osascript`, only as `/usr/bin/osascript`;
   on Linux `zenity`, used only from `/usr/bin` or `/bin` and only when it belongs to root
   and nobody else may change it, never from a folder that `PATH` names.
3. **Program and the network.** The program connects only where promise 5 says. A
   connection to a game needs `--live` and an allowed address. What the game sends is shown
   as data and never run. The version check and `update` reach the web only through the
   system's own curl, run from its fixed place (`System32` on Windows, `/usr/bin` or `/bin`
   and owned by root elsewhere) and without the passphrase's environment variable, only over
   https, with the certificate checked by the
   system and no other protocol allowed, also after a redirect. The site's answer is read
   only as a version number, and only up to 4 KiB. `update` puts a program in place only
   when the archive's SHA-256 is the one in the release's `SHA256SUMS` and the new program
   starts and names the new version; that program, too, is started without the passphrase's
   environment variable. That checksum shows that the download is the file the
   release lists; it comes from the same release, so it is not a signature. `gh
   attestation verify`, in [Check your download](install.md#check-your-download), shows who
   built a file. Text from outside is cleaned of the
   passphrase first and cut to length after, so that a cut cannot leave half of it.
4. **Program and files.** The game's profile is only read, and only up to 8 MiB, counted as
   it is read. The settings file holds no passphrase. A capture is read and written only at
   a full path on this computer. It is written only to a file whose name ends in `.bin`,
   never inside the game's folder, also not through a link that leads there, and replaces
   no file unless the agent asks; even then only an earlier capture or an empty file. No
   write follows a link: a new capture is made only where nothing is, and a capture that
   replaces another is a new file renamed over it. The skill command writes only the
   skill's own files, refuses a link where the skill's folder, a folder in it or one of its
   files would be, makes a new file only where nothing is, and replaces one only with
   `--replace`, again by a new file renamed over it.
5. **Project and outside code.** Crates come only from crates.io, and CIG's from CIG's
   repository at a release tag: `deny.toml` refuses every other source. A workflow may read
   the code and do nothing more, unless a job needs a right of its own, which a comment
   beside it explains. Every action is pinned to a full commit.
6. **Release and you.** Releases come over HTTPS from GitHub, with checksums and signed build
   records that `gh attestation verify` checks. From the first release after 0.1.0 on, anybody
   can also build a program from its tag and get the same bytes
   ([development.md](development.md#rebuild-a-release)).

### Secure design

These are the principles of Saltzer and Schroeder, the usual list for secure design, and how
the program applies each.

| Principle | How the program applies it |
|---|---|
| Fail-safe defaults | The fake game is the default. `--live` and `--live-actions` are off until the person sets them. Cancel is the window's default, no answer is Cancel, and no window means nothing is sent. An `https://` address is refused. The packaging for agents that install plugins does not switch live mode on, and `tests/agent_files.rs` checks that. |
| Complete mediation | Each action is checked, in a fixed order, every time: `--live`, `--live-actions`, the game's own list, the window, the same connection. Each send of the passphrase checks the address. Each answer and each log line passes the redactor. One line is added to an answer after the redactor: the notice, once in a session, that a newer version is out. It is built from the version number that the project's site names, and the site never gets the passphrase, so the line cannot hold it. |
| Least privilege | No tool can change a switch. The program reads the game's profile and never writes to it. A probe sends no passphrase. In CI, every job may only read, and in the release workflow only the two jobs that attest and publish may write. |
| Separation of privilege | An action needs three things from the person: `--live`, `--live-actions`, and Confirm for that one action. |
| Economy of mechanism | One program, which speaks MCP over its standard input and output and offers tools only. Its connections are the few that promise 5 lists. |
| Least common mechanism | One fake game, one connection and one window at a time. The fake game runs on its own runtime, and the key store is asked on a thread of its own. |
| Open design | The source is open. No promise depends on keeping the code secret. |
| Psychological acceptability | `setup` asks one question at a time. Every refusal says what happened and what to do next. The window names the action in plain words. |

One more rule applies across them: defence in depth. The code never puts the passphrase into
an answer on purpose, and the redactor is the last line that removes it if a mistake did.

#### What the redactor removes

The redactor removes the passphrase:

- as it is, and without the blanks at its start and end;
- escaped once or twice, the way a JSON string, Rust's `{:?}`, `escape_debug` and
  `escape_default` escape it: they write quotes, backslashes and some other characters with
  a backslash in front;
- from the keys and the values of an answer in JSON, before the answer is written out.

It removes the whole passphrase only, never a part of it. What was removed can be seen in
the answer, and an agent can write text that an answer repeats. A rule that removed parts
would tell the agent which parts are right. So text from outside is scrubbed first and cut
to a length afterwards: then a cut leaves no part of the passphrase.

It does not find the passphrase in any other form, for example:

- with its letters in another case, such as upper case;
- in base64 or hexadecimal, or percent-encoded as in an address;
- escaped three times or more;
- split in two, such as over two values of an answer;
- cut, so that only a part of it is left.

Only a service that was sent the passphrase could write it in those forms, and that service
has it already. The tests in `src/redact.rs` check each form that is removed, and the fuzz
target `redact` checks the redactor.

### Common weaknesses

These are the common weaknesses of the CWE Top 25 that can touch a program of this kind, and
how each is countered. CWE is MITRE's list of kinds of weakness, and each has a number.

| Weakness | How it is countered |
|---|---|
| Memory errors: out-of-bounds write and read, use after free, NULL pointer (CWE-787, CWE-125, CWE-416, CWE-476) | The program is written in Rust, which prevents them in safe code. It has three small `unsafe` blocks, each a call of the system with a comment that says why it is sound: the Windows message box in `src/confirm.rs`, and in `src/files.rs` the question of where the folder of a capture is, `GetDriveTypeW` on Windows and `statfs` on macOS and Linux. `#![forbid(unsafe_op_in_unsafe_fn)]` is set. The fuzz targets run with AddressSanitizer. |
| OS command and code injection (CWE-78, CWE-77, CWE-94) | No shell is used. The window's helper programs and curl are started by a fixed path, curl only with https addresses that the program itself writes. The text of the window is handed over as an argument, never as part of a script. An action name must be visible ASCII of at most 128 characters, and the window shows the action and the address as visible ASCII only. |
| Improper input validation (CWE-20) | Each tool's arguments are checked against its schema, and the handler checks ranges and allowed values. An address must be a host and a port and nothing else. An action must be in the game's own list. A capture path must be a full path. Sizes and durations have limits. |
| Exposure of sensitive information, in logs and in storage (CWE-200, CWE-532, CWE-312) | The passphrase is held in a type that never prints it and whose memory is wiped. It is kept in the system's key store, never in the settings file. The redactor removes it from every answer, log line and panic message, in the forms that [What the redactor removes](#what-the-redactor-removes) lists. Tests check this, and a fuzz target checks the redactor. |
| Hard-coded credentials (CWE-798) | The repository holds no credential. Every passphrase in the tests is made up. GitHub's secret scanning with push protection is on. |
| Missing authorization for a critical function (CWE-862, CWE-306) | An action needs the two switches and the window. A connection to a game needs `--live`. |
| The agent chooses where the program connects (CWE-918) | The passphrase goes only to `127.0.0.1:2942`, the game's default address, or exactly to the one the person named. A probe reaches only this computer, or the named address. A capture's path that leads to another computer is refused before any file there is read or written. |
| Path traversal (CWE-22) | The agent may name the path of a capture. Captures are read and written only on this computer: a path that starts with two slashes or backslashes is refused on its text, before anything looks at it, and a path on a network drive, on a file system mounted from the network, or on Windows through a link that leads to another computer, before any file there is opened. A capture is written only as a file whose name ends in `.bin` and does not start with a dot, so it never becomes a file of another kind, such as a script or a settings file. What the program does there is limited too: no capture inside the game's folder, no file replaced unless asked, and then only an earlier capture or an empty file. No write follows a link: a new file is made only where nothing is, and a file is replaced by a new one renamed over it. The skill command, which a person runs, refuses a link in the skill's folder. `update` takes one file of a fixed name out of the archive and writes it only beside the program, whatever other names the archive holds. |
| Download of code without an integrity check (CWE-494) | `update` runs only as a command, never from the server, and it does not check who started it. It downloads only over https with the certificate checked, refuses an archive whose SHA-256 is not the one in the release's `SHA256SUMS`, and puts the new program in place only after it started and named the new version. The checksum comes from the same release, so it is no signature: `gh attestation verify` checks who built a file. |
| Uncontrolled resource use (CWE-400) | A capture file is read up to 256 MiB and 200,000 frames, which are counted before one is decoded, and a recording holds at most 20,000 frames or 30 seconds. The game's profile is read up to 8 MiB. The event log keeps 500 entries. The tools that read wait 10 seconds at most, and the ones that connect wait 10 seconds at most for one try. The version check reads 4 KiB at most and gives up after 5 seconds, once a day at most; `update` reads an archive of 100 MiB at most. |
| Untrusted data read into structures (CWE-502) | Frames are decoded into the schema's own types. Of the game's profile, one row is read. Nothing that comes from outside is run as code. |
| A vulnerable dependency (CWE-1395) | cargo-deny fails CI on a crate with a known vulnerability, and `npm audit` on an npm package of the examples. Dependabot sends updates each month. The build uses the lock file (`--locked`). |

Some weaknesses of the list cannot occur, because the program has no web pages, no
database, no uploads and no login: cross-site scripting and request forgery, SQL injection,
unrestricted upload, and improper authentication. The example phone dashboard serves a page
of its own, and its server sends a Content Security Policy.

### The evidence

- The tests run on Windows, macOS and Linux with every change. `tests/live_rules.rs` shows
  that a fresh install reaches no game, that the passphrase goes to the game's address only,
  that an action needs the window, and that the passphrase reaches no answer and no log line,
  not even when a service echoes it back. `tests/version_check.rs` and `tests/update.rs`
  show, with stand-ins for the sites, that the check asks once a day at most and not at all
  when it is off, that the agent hears of a new version once, that `update` refuses an
  archive with the wrong checksum, and that a running program is replaced.
- Five fuzz targets run on every pull request that changes the Rust code, and each week on
  `main`: the redactor, the reader of the game's profile, the reader of addresses, the
  readers of release archives and the reader of the version check's answer.
  [CONTRIBUTING.md](../CONTRIBUTING.md#fuzz-testing) says what each checks.
- clippy runs with every warning as an error, and CodeQL looks for common vulnerabilities in
  every pull request.
- The OpenSSF Scorecard checks how the repository is kept, each week:
  <https://scorecard.dev/viewer/?uri=github.com/eugenebednik/sc-blackbox-mcp>.
- [security-review.md](security-review.md) is a review of the code against these promises,
  of 19 December 2026: for each promise, whether it holds, the evidence, and what was found.

What this case does not cover: no outside review of the code, no test with a real game, and
no test of the confirmation window on a screen. The window on Windows was never run where it
was written. [live-mode.md](live-mode.md#what-was-tried) has the list.
