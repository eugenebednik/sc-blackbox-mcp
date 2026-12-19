# Contributing

Thank you for your interest in the Star Citizen SDK.

## Contributor Agreement

You must sign the Contributor Agreement before you submit a pull
request. Read it in [CLA.md](CLA.md). You sign it privately, not on the
pull request. To get the signing form, email
legal@cloudimperiumgames.com.

You don't need to sign to download or fork the SDK, or to open an
issue.

## License of contributions

You keep ownership of your contribution. The Contributor Agreement
grants Roberts Space Industries (RSI) and its group a license to use it.
RSI distributes the SDK, with your contribution, under the license in
[LICENSE](LICENSE).

## Assets

Do not submit:

- CIG art, icons, UI elements, fonts or logos that you did not get
  from this repository.
- Third-party art, icons, fonts or other assets that you do not have
  the rights to contribute. For other third-party material, get RSI's
  written approval first.
- Secrets, credentials or private player data.

## Pull requests

To report a security vulnerability, don't open a pull request or an
issue. See [SECURITY.md](SECURITY.md).

- Keep each pull request to one change.
- Describe what the change does and how you tested it.
- Build the Telemetry Viewer before you submit a change to it. See
  [docs/telemetry-viewer.md](docs/telemetry-viewer.md).
- Do not edit the files in `crates/sc-telemetry-proto/proto/`. They are copies of the schemas
  that ship with the game. Each SDK release replaces them.
