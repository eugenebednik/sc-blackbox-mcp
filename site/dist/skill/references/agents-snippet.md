# The guidance for agents, as a short block

Some agents have no skills, or do not choose a skill by themselves. They read a rules file
instead: `AGENTS.md` in a project's folder, or a file of the agent's own. For those agents,
copy the block below into that file.

Three of the agents with a page in [agents/](agents/) are such agents, and their pages name
the file: the plain Chat mode of JetBrains AI Assistant, which has no skills
([agents/jetbrains.md](agents/jetbrains.md)), Visual Studio before version 18.5, which has
none either ([agents/visual-studio.md](agents/visual-studio.md)), and Codex, which does not
choose a skill by its description ([agents/codex.md](agents/codex.md)). For any other agent,
its own documentation names the file: look there for "rules", "instructions" or `AGENTS.md`.

Copy everything from the line `<!-- sc-blackbox: start -->` to the line
`<!-- sc-blackbox: end -->`, both included. The two lines mark the block, so that it can be
found and removed again.

The block holds the same guidance as the skill, in short. It names no agent and no model.

<!-- sc-blackbox: start -->
## SC Blackbox: apps and tools for Star Citizen on CIG's SDK

SC Blackbox is an MCP server for developers who build apps and tools on CIG's Star Citizen
SDK: game telemetry, and game actions the player triggers. Use it when you are asked to
build, test or fix an app or tool that reads the game's telemetry or triggers game actions.
It is not for playing the game. It is unofficial and independent of CIG.

First find the tool `sdk_overview`. If it is not in your list of tools, search for it: some
agents load a server's tools only when you ask for them, or put the server's name in front.
If you cannot find it, the server is not connected: say so, and offer to install it by the
steps at <https://blackbox.development.sc>.

When the person says "build me an app that ...":

1. Call `sdk_overview`, then `sdk_guide` with the topic `building-apps`. Read it before you
   ask or write anything. Copy from its example app; do not write its parts again. The
   program has the example and CIG's two schema files inside it:
   `sc-blackbox-mcp skill FOLDER` writes them to `FOLDER/sc-blackbox`, without the network.
   The guide's part "Where the example's files are" says which folder holds what.
2. If one of CIG's own tools does it already, such as StarDeck for keys on a Stream Deck,
   tell the person before you build: the guide's part "CIG's own tools first". Ask only
   what only the person knows: what the app shows or does, on which device, whether it is
   for them alone or for others, and its name. Decide the rest yourself.
3. Look up every name, number and type with `sdk_reference_search`, `sdk_describe` and
   `telemetry_client_constants`. Do not guess: the schemas change between game patches.
4. Build against the fake game: `telemetry_mock_start`, then point the app at the address it
   answers with. You need no game and no passphrase.
5. Test the failures too: `sdk_guide` with the topic `testing` lists them.
6. Hand over one command that starts the app, and a README. The list is under "Hand-over"
   in the guide `building-apps`.

If your commands run somewhere else than the person's computer, they cannot reach the fake
game. Then check values and failures with the `telemetry_` tools, hand over the files with
the command that runs the tests, ask the person what it prints, and say that you ran nothing
yourself.

Rules:

- Never ask for the real game's passphrase in the conversation, and never put it into a tool
  call, a file or a command. The person runs `sc-blackbox-mcp setup` in a terminal of their
  own. A made-up passphrase for the fake game may be used anywhere.
- Never trigger an action in a real game that the person did not ask for by name.
- Never build an app that triggers actions from telemetry or by itself: one press by the
  player sends one action.
- Telemetry stays on the player's own devices, on the home network: no upload, no internet
  service, no data of other players. Before you design for a phone, tablet or second
  computer, read `sdk_guide` with the topic `other-devices`.
- The fake game first: build and test against it. A real game can be reached only when the
  person started the server with `--live`. Who may switch on `--live` or `--live-actions`,
  and when: `sdk_guide` with the topic `getting-started`, under "Rules that always apply".
  Read it before you change the server's entry.
- What you build follows CIG's licence: free, for Star Citizen only, its own name, no game
  artwork, marked unofficial. `sdk_guide` with the topic `licence-checklist` has every point.
<!-- sc-blackbox: end -->
