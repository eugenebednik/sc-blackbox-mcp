# Roadmap

This page says what SC Blackbox means to do, and what it will not do, from December 2026 to
the end of 2027. It is a plan, not a promise: the project's two maintainers work on it in
their own time, and the game and CIG's SDK can change what is possible. CIG is Cloud
Imperium Games, the company that makes Star Citizen and the SDK.

The maintainers change this page when the plan changes, with a pull request like any other.
To suggest something, open an issue of the kind "Feature or new API" at
<https://github.com/eugenebednik/sc-blackbox-mcp/issues/new/choose>.

## What the project means to do

**Tell you when a new version is out.** This is built, and stays:

- A check for a new version, once a day at most. It asks the project's site,
  blackbox.development.sc, for one small file, `latest.json`, and sends nothing about you.
  It is on by default. `sc-blackbox-mcp setup --version-check off`, or the environment
  variable `SC_BLACKBOX_VERSION_CHECK=off`, turns it off.
- When a newer version exists, the program says so through your agent, and in
  `--version` and `doctor`.
- A command, `sc-blackbox-mcp update`, which updates the program and the skill. It runs
  only when you type it, or your agent does after your yes.

**Keep up with CIG's SDK.** Each Monday a check compares CIG's newest SDK release with the
one this project is built on, and opens an issue when CIG's is newer. The issue names every
new reading, state and action, because each belongs in the fake game. A second check does the
same for the list of the game's actions that CIG publishes. The project then moves
to the new release, as [guides/general/updating-the-sdk.md](guides/general/updating-the-sdk.md)
says, and makes a new release of the program. When CIG adds an API to the SDK, the project
adds it as a module of its own, as
[guides/general/adding-an-api.md](guides/general/adding-an-api.md) says.

**Try what has not been tried, and correct the pages.** The documents say plainly what was
not tried yet. These are the parts to try next, each followed by a correction of the pages
that describe it:

- the program on Windows and on Linux, used by a person, not only by the tests;
- live mode with a real game: `setup`, reading telemetry, and an action with the
  confirmation window on a real screen;
- `--game-address` with the game on another computer;
- the two examples on Windows, with a real game, and the phone dashboard on a real phone;
- a pull request from a fork, the way an outside contributor sends one.

**Follow CIG's answer about telemetry in an agent's conversation.** CIG has been asked
whether a developer may let their own telemetry go into an agent's conversation, which may
be sent to a cloud. Until CIG answers, live mode stays off unless the person switches it on.
When CIG answers, [docs/live-mode.md](docs/live-mode.md) and the program follow the answer.

**Make the build repeatable.** Building the same tagged commit again, in the same way,
should give the same program file, byte for byte, so that anybody can check a release
against its source.

**Keep the checks running.** Tests on Windows, macOS and Linux with every change, fuzzing,
the checks of the dependencies, CodeQL and the OpenSSF Scorecard stay on. Security problems
are answered as [SECURITY.md](SECURITY.md) says. The project aims at the silver level of the
OpenSSF Best Practices badge.

## What the project will not do

These follow from CIG's licence for the SDK, from what the documents already promise, and
from the maintainers' decisions.

- **No account and no statistics.** The program will not get telemetry of its own, a
  login, or anything else that sends data about you. The daily check for a new version
  sends nothing about you either.
- **No silent and no forced updates.** The program will not replace itself unless you type
  `sc-blackbox-mcp update`, and it will not stop working to make you update.
- **No web service.** The program runs no service on the internet. Telemetry and captures
  of a real game stay on the player's computer; the project will not offer a way to upload
  or share them.
- **No playing for the player.** The program is a tool for developers. It will not automate
  the game, and it will not send an action to a real game without the player's yes in the
  window: no "always allow", no batches, no switch that skips the window.
- **The passphrase stays out of the agent's reach.** No tool will take it, and no answer will
  show it.
- **No money.** No fee, no advertising, no sponsorship and no paid extra.
- **No CIG names in its own names, and no CIG artwork.** The project keeps its own name.
- **No changes to CIG's files, and no fixes for the game or the SDK.** CIG's files stay as
  CIG released them. Bugs and weaknesses of the game or the SDK go to CIG.
- **No corrections for older releases.** A correction comes as a new release. Only the
  newest release is corrected.
- **No claim to be official.** The project stays unofficial and independent. It is neither
  endorsed nor supported by Roberts Space Industries or Cloud Imperium Games.
