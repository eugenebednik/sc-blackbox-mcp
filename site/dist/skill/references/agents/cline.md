# SC Blackbox in Cline

How to add the SC Blackbox server and its skill to Cline, see that they are there, and
remove them again.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-23:

- MCP servers: <https://docs.cline.bot/mcp/mcp-overview>
- Where Cline keeps its settings: <https://docs.cline.bot/getting-started/config>
- Skills: <https://docs.cline.bot/customization/skills>
- Rules: <https://docs.cline.bot/customization/cline-rules>
- Cline accounts end: <https://docs.cline.bot/joining-replit>

Not run: Cline is not installed on the computer this page was written on, a Mac.
The steps follow the documentation above. Nothing on this page was tried on Windows.
What the command in step 1 writes was read in the source of the Cline CLI 3.0.77.

## Before you start

Cline needs a model provider of your own, such as OpenRouter, or a model on your computer.
New Cline accounts are closed, and Cline credits and ClinePass end on 15 January 2027:
<https://docs.cline.bot/joining-replit> says how to connect a provider. Your MCP servers stay
as they are.

The program `sc-blackbox-mcp` must be on this computer. Check it in a terminal:

```
sc-blackbox-mcp --version
```

```
sc-blackbox-mcp VERSION
```

In place of `VERSION` it shows its version number. If the program is not on this computer, get it first. The steps are in
`docs/install-for-agents.md` of the repository, and in `references/install.md` of the skill.

Cline needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place. In a JSON file
on Windows, write each `\` of the path twice:
`C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

## 1. Add the server

With the Cline CLI:

```
cline mcp add sc-blackbox --yes -- "PROGRAM"
```

It writes the entry into `cline_mcp_settings.json` in the folder `.cline/data/settings` of
your home folder (`~/.cline/data/settings/cline_mcp_settings.json`). The IDE extension reads
the same file, so do this once for both.

Without the CLI: in the Cline panel click the **MCP Servers** icon in the top toolbar, open
the **Configure** tab and click **Configure MCP Servers**. That opens the file. Add the entry
`sc-blackbox` beside the servers that are there, and save:

```json
{
  "mcpServers": {
    "sc-blackbox": {
      "command": "PROGRAM",
      "args": []
    }
  }
}
```

The command writes it in a longer form, with `command` inside an object `transport`. Cline
reads both.

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

## 2. See that it is connected

Click the **MCP Servers** icon in the Cline panel. `sc-blackbox` is in the list, and its
tools are shown when you open it. In a terminal, `cline config mcp` prints the list.

Then ask in a chat: "Call sdk_overview from sc-blackbox."

## 3. Add the skill

If you put the skill into `~/.agents/skills` for another agent, skip this step: Cline reads
that folder too.

A skill is a folder of instructions that the agent reads when a task calls for it. This one
tells it how to build an app with the server. The program writes it:

```
sc-blackbox-mcp skill "$HOME/.cline/skills"
```

It answers `Wrote the skill sc-blackbox to`, then the folder, then how many files are new.
The skill is now in `~/.cline/skills/sc-blackbox`.

After you update the program, run the same line again: it says which files differ, and
changes nothing until you add `--replace`.

Cline finds it by itself. Click the scale icon at the bottom of the Cline panel and open the
**Skills** tab: `sc-blackbox` is there with its switch on.

## Remove it again

```
cline mcp remove sc-blackbox
```

That removes it from the IDE extension too. Without the CLI: delete the entry `sc-blackbox`,
and only that entry, from the file that **Configure MCP Servers** opens.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.cline/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.cline/skills/sc-blackbox"`
