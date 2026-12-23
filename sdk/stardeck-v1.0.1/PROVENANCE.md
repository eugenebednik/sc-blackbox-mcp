# What is in this folder

This file is the only file in this folder that sc-blackbox-mcp wrote. Every other file is an
unchanged copy from StarDeck, the Stream Deck plugin by Cloud Imperium Games, release tag
`v1.0.1` of <https://github.com/cig-oss/sc-stardeck-plugin>. Each copy keeps the path it has
there.

The copies are covered by CIG's Star Citizen Developer Terms and Licence, which is the file
`LICENSE` in this folder, and by CIG's `NOTICE` beside it. Both are copied unchanged. They
are not the licence of sc-blackbox-mcp's own code.

No copy was changed. The SHA-256 of each file, as released:

| File | SHA-256 |
|---|---|
| `actions.toml` | `7312f010f047b32d4d27e4361f354293d2416a6114100f11b49303adfc853726` |
| `LICENSE` | `0c8c5653507da2702ba365acb91acfc7faa9aba90262e61e332877b484e52cfa` |
| `NOTICE` | `b45b52eddbc373065c18ccf7490cb004999f1ef9e33a050c0b2ba1195f2fef95` |

A test (`tests/sdk_copies.rs`) fails when a file here no longer has its hash.

## What these copies are used for

`actions.toml` is CIG's list of the game's actions, each with its category and whether it can
be held. CIG calls it "A snapshot of the game's triggerable-action list" and says that the
game's own answer "is the authority". It is embedded in the program: the fake game lists
these actions, and `sdk_reference_search` and `sdk_describe` find them.

## What was not copied

Nothing else from StarDeck is in this repository: no code, no picture, no icon and no font.
`NOTICE` names files that CIG's licence does not cover. None of them is here.

## Updating to a new release of StarDeck

The guide `guides/general/updating-the-sdk.md` in this project's repository has the steps,
in its part "When only CIG's list of actions is new".
