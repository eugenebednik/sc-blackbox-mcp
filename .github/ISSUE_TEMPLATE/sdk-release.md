---
name: New SDK release
about: CIG released a new version of its SDK. The steps to move this project to it, as a checklist.
title: "New SDK release: sc-"
---

<!-- This page is public. Never paste a passphrase here, and never paste or attach a capture or a log of a real game. -->

These are the steps to move this project to a new release of CIG's SDK, all in one pull request. The guide [Updating to a new SDK release](https://github.com/eugenebednik/sc-blackbox-mcp/blob/main/guides/general/updating-the-sdk.md) has each of them in full, with the commands to type and what they print. Tick a step when it is done.

- [ ] 1. Find out that there is a new release: its tag is in the title of this issue.
- [ ] 2. Get the release, and check it: CIG's checksum says `OK`.
- [ ] 3. See what changed: what was added, changed and removed is listed in the pull request. A new crate or schema package is a new API, for a pull request of its own after this one.
- [ ] 4. Copy CIG's files into the new folder `sdk/<tag>/`, and remove the old folder.
- [ ] 5. Write the folder's PROVENANCE.md: every row of its table checks `OK`.
- [ ] 6. Point the program at the new release: `Cargo.toml`, `build.rs`, `src/telemetry/mod.rs` and `Cargo.lock`. Add every new reading, state and action to the fake game.
- [ ] 7. Move the examples to the new release: their copies, their `PROVENANCE.md` and `src/telemetry-client.ts`.
- [ ] 8. Change every other place that names the old release.
- [ ] 9. Write the copies and the site again.
- [ ] 10. Run every check: all pass, and `sdk_overview` names the new release.
- [ ] 11. Release a new version of this project.
