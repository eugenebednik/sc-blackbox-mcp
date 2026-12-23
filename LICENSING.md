# Which licence covers what

Two licences apply in this repository. Which one covers a file depends on who wrote it.
This page is no legal advice.

## This project's own files: the MIT License

Everything that the next section does not list was written for this project: the Rust code,
the tests, the guides, the documents, the skill's own texts, the examples' code and the
scripts. It is under the MIT License in [LICENSE](LICENSE).

Each of its source files says so at its top, with two SPDX tags: the copyright holder,
`SPDX-FileCopyrightText: 2026 eugenebednik and contributors`, and the licence,
`SPDX-License-Identifier: MIT`. CIG's files below carry no such lines: they stay as CIG
made them.

## CIG's files: the Star Citizen Developer Terms and Licence

Some files are unchanged copies from the Star Citizen SDK by Cloud Imperium Games (CIG),
release `sc-5.0.4` of <https://github.com/cig-oss/starcitizen-sdk>. One more is from CIG's
Stream Deck plugin StarDeck, release `v1.0.1` of
<https://github.com/cig-oss/sc-stardeck-plugin>. They are CIG's. CIG's licence, the Star Citizen Developer Terms and Licence, and CIG's notice cover them, and
both lie unchanged beside each set of copies.

| Folder | CIG's files in it | CIG's licence and notice |
|---|---|---|
| `sdk/sc-5.0.4/` | Every file but `PROVENANCE.md`: CIG's documents, the two schema files `api.proto` and `types.proto`, and CIG's trademark page. | `sdk/sc-5.0.4/LICENSE` and `NOTICE` |
| `sdk/stardeck-v1.0.1/` | Every file but `PROVENANCE.md`: `actions.toml`, CIG's list of the game's actions. | `sdk/stardeck-v1.0.1/LICENSE` and `NOTICE` |
| `skills/sc-blackbox/references/sdk/` | Every file but `README.md`: the two schema files. | `LICENSE` and `NOTICE` in that folder |
| `examples/typescript/sdk/sc-5.0.4/` | Every file but `PROVENANCE.md`: the two schema files. | `LICENSE` and `NOTICE` in that folder |
| `examples/phone-dashboard/sdk/sc-5.0.4/` | Every file but `PROVENANCE.md`: the two schema files. | `LICENSE` and `NOTICE` in that folder |

The file named as the exception in each folder is this project's. It says where each copy
comes from. Tests fail when a copy differs from CIG's file.

## Code made from CIG's schemas

No generated code is kept in this repository. It is made when something is built or run:

- The build of the program compiles the two schema files into a description of the API
  and puts it, with CIG's documents and CIG's list of actions, into the program. The build also fetches CIG's four
  Rust crates from CIG's repository and compiles them in.
- The two examples read the schema files when they start. They write no generated code.

Code that you generate from the schema files in a project of your own is a compiled form
of CIG's files. CIG's licence covers it, not the MIT License.

## The built program

The program `sc-blackbox-mcp` holds CIG's crates, schemas and documents in compiled form. So
CIG's licence applies to every copy of the program, beside the MIT License for this
project's part. In CIG's words:

- "Use the materials and adaptations only for Star Citizen."
- "Keep the tools, documentation, applications and all features free."
- "Include this licence and required notices with every copy."

Every release archive therefore carries CIG's licence and notice, this project's `LICENSE`,
this page, and the file `THIRD-PARTY-NOTICES.txt` with the licences of the other crates
that are built into the program.

## Names

Star Citizen, Roberts Space Industries, Cloud Imperium, Star Citizen SDK and Telemetry
Viewer are trademarks of Cloud Imperium Games. Neither licence gives any right to them.
This project uses them only to say in plain text what it works with, as CIG's page
`sdk/sc-5.0.4/TRADEMARKS.md` allows.

This project is unofficial and independent. It is neither endorsed nor supported by Roberts Space Industries or Cloud Imperium Games.
