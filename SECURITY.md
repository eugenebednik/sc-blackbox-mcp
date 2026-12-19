# Security

Report a security problem in SC Blackbox privately. Never put it into an issue or a
pull request: both are public, and a problem that is public before it is corrected puts
the people who use the program at risk.

## What counts

A security problem is a way to make the program break one of its promises:

- It reaches a real game although it was started without `--live`.
- It sends an action to a real game without `--live-actions`, or without the person's yes
  in the confirmation window.
- The passphrase of a real game turns up where it must never be: in a tool's answer, a
  log line, an error message or a file.
- It sends something about the person or their game anywhere. Or it reaches an address
  by itself other than the daily version check's `https://blackbox.development.sc/latest.json`,
  or reaches that one while the check is switched off.
- `sc-blackbox-mcp update` puts a program in place whose archive does not have the
  checksum in the release's `SHA256SUMS`, or changes a file it does not say it changes.
- It reads, writes or runs something on the computer that the tool in use does not say it
  does.
- A file of a release is not what this project built.

A crate with a known vulnerability counts too, when the weak part can be reached through
the program.

[docs/security-model.md](docs/security-model.md) says what the program promises and what it
does not, and why the promises hold. [docs/security-review.md](docs/security-review.md) is
the latest review of the code against those promises, with what it found.

Anything else that is wrong, such as a wrong answer, a crash or an unclear page, is an
ordinary bug. Open an issue for it at
<https://github.com/eugenebednik/sc-blackbox-mcp/issues/new/choose>.

## A weakness in the game or in CIG's SDK goes to CIG

CIG is Cloud Imperium Games, the company that makes the game and the SDK. This project is
unofficial and independent. It is neither endorsed nor supported by Roberts Space
Industries or Cloud Imperium Games. So it cannot correct anything in the game, in the
game's telemetry service, in CIG's SDK or in CIG's Telemetry Viewer.

If what you found is in one of those, also when you found it with this program, email CIG
at <responsibledisclosure@cloudimperiumgames.com>.
[CIG's own page](https://github.com/cig-oss/starcitizen-sdk/blob/main/SECURITY.md) says
what to include. Do not describe it anywhere in this project.

If you cannot tell on which side the problem is, report it here, privately, as the next
section says. You are told when it belongs to CIG.

## How to report

1. Sign in to GitHub and open
   <https://github.com/eugenebednik/sc-blackbox-mcp/security/advisories/new>. A form opens.
2. Fill it in. Say which version you have (`sc-blackbox-mcp --version` prints it), on which
   system, the steps that show the problem, and what somebody could do with it.
3. Press **Submit report**. The report is private: it does not appear on the public pages of
   the repository.

Leave every real passphrase out of the report, and every capture or log of a real game.
Show the problem with the fake game where you can. The fake game is the stand-in for the
game that the program uses unless it is started with `--live`.

If no form opens at that address, private reporting is not switched on. That is a mistake
on this project's side. Open an issue of the kind "Problem in a document" and write only
that the form named in SECURITY.md does not open. Write nothing about what you found.

Private reporting was checked to be switched on on 18 December 2026. The form has not been
sent yet.

## What to expect

The maintainers work on this project in their own time. Your report is handled by the
project's security contact, [eugenebednik](https://github.com/eugenebednik), who owns the
repository on GitHub. [GOVERNANCE.md](GOVERNANCE.md#who-does-what) says who has which role.
A report goes through these steps:

1. Within seven days you get an answer that says whether the security contact could repeat
   the problem, and what happens next. If it is not a security problem of this project, the
   answer says so and why, and where it belongs instead: an issue, or CIG.
2. The security contact works out how serious it is: what somebody could do with it, and
   who is at risk. Questions and answers stay in the report, which stays private.
3. The correction is made in private, in the temporary private fork that GitHub offers for
   a report, with a test that shows the problem is gone. You may be asked to try it.
4. The correction comes as a new release. Only the newest release is corrected, so there is
   no corrected copy of an older one.
5. When the release is out, the security contact tells you, and publishes the report as a
   security advisory on the repository's page. It names you as the finder, by your GitHub
   account, unless you ask not to be named.
6. Please keep the problem to yourself until then.
7. If the problem puts players or the game at risk, the security contact also reports it to
   CIG, as section 5 of CIG's licence for the SDK asks.

No report has come in yet, so these steps have not been gone through.

Nobody is paid for a report. The project is free and takes no money.
