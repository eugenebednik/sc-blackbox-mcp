# SC Blackbox in Cline

How to add the SC Blackbox server and its skill to Cline, see that they are there, and
remove them again.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-18:

- MCP servers: <https://docs.cline.bot/mcp/mcp-overview>
- Skills: <https://docs.cline.bot/customization/skills>
- Rules: <https://docs.cline.bot/customization/cline-rules>

Not run: Cline is not installed on the computer this page was written on, a Mac.
The steps follow the documentation above. Nothing on this page was tried on Windows.

## Before you start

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
cline mcp add sc-blackbox --yes -- PROGRAM
```

It writes the entry into `cline_mcp_settings.json` in the folder `.cline/data/settings` of
your home folder (`~/.cline/data/settings/cline_mcp_settings.json`). This is what it holds
then:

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

In the IDE extension without the CLI: in the Cline panel click the **MCP Servers** icon in
the top toolbar, open the **Configure** tab and click **Configure MCP Servers**. That opens
the extension's own settings file in the same format. Add the entry `sc-blackbox` beside
the servers that are there, and save.

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

## 2. See that it is connected

Click the **MCP Servers** icon in the Cline panel. `sc-blackbox` is in the list, and its
tools are shown when you open it. In the CLI, `cline mcp` opens the same list.

## 3. Add the skill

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

In the IDE extension: delete the entry `sc-blackbox`, and only that entry, from the file
that **Configure MCP Servers** opens.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.cline/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.cline/skills/sc-blackbox"`
