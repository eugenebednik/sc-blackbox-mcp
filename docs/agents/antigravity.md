# SC Blackbox in Google Antigravity

How to add the SC Blackbox server and its skill to Google Antigravity, see that they are
there, and remove them again. The Antigravity App, the Antigravity CLI (the command `agy`)
and the Antigravity IDE read the same files, so you do this once for all three.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened. So it works in sessions on your own computer, and
not in Remote Agents, which run in Google's cloud.

Checked against the official documentation on 2026-12-23:

- MCP servers: <https://antigravity.google/docs/mcp/>
- Skills: <https://antigravity.google/docs/skills/>
- Terminal sandbox: <https://antigravity.google/docs/sandbox/>
- Remote Agents: <https://antigravity.google/docs/remote-agents/>
- Coming from Gemini CLI: <https://antigravity.google/docs/cli/gcli-migration/>

Not run: Antigravity is not installed on the computer this page was written on, a Mac.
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

Antigravity needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place. In a JSON file
on Windows, write each `\` of the path twice:
`C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

## 1. Add the server

If you have the Antigravity CLI, run this in a terminal:

```
agy mcp add sc-blackbox "PROGRAM"
```

It writes the entry into `mcp_config.json` in the folder `.gemini/config` of your home folder
(`~/.gemini/config/mcp_config.json`). The entry is this:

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

If you have only the App or the IDE, write the entry into that file yourself. If the file has
other servers, add only `sc-blackbox` beside them. The App and the IDE lead you to the file:

- App: **Plugins**, **Installed**, **MCP Servers**, **Copy Config File Path**.
- IDE: **...** at the top of the agent side panel, **MCP Servers**, **Manage MCP Servers**,
  **View raw config**.

Do this also when you had SC Blackbox in Gemini CLI: Antigravity does not read the servers in
Gemini CLI's file `~/.gemini/settings.json`.

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

## 2. See that it is connected

- CLI: type `/mcp`. `sc-blackbox` is in the list, with `✓ connected`.
- App: `sc-blackbox` is under **Plugins**, **Installed**, **MCP Servers**. If you do not see
  **MCP Servers** there, set **Settings**, **General**, **Interface Layout** to **Software
  Engineering**.
- IDE: `sc-blackbox` is under **...**, **MCP Servers**, **Manage MCP Servers**.

If it is not there, quit Antigravity and start it again.

Then ask: "Call sdk_overview from sc-blackbox." Antigravity asks before it runs a tool of the
server: allow it. The answer shows the tool call.

## 3. Add the skill

A skill is a folder of instructions that the agent reads when a task calls for it. This one
tells it how to build an app with the server. The program writes it:

```
sc-blackbox-mcp skill "$HOME/.gemini/config/skills"
```

It answers `Wrote the skill sc-blackbox to`, then the folder, then how many files are new.
The skill is now in `~/.gemini/config/skills/sc-blackbox`.

After you update the program, run the same line again: it says which files differ, and
changes nothing until you add `--replace`.

Start a new conversation. In the App and the CLI, type `/`: `sc-blackbox` is in the list. In
the IDE, it is in the **Customizations** menu of the agent side panel.

If you had the skill in Gemini CLI and no longer use Gemini CLI, delete the folder
`~/.gemini/skills/sc-blackbox`. The Antigravity CLI reads that folder too, and takes the copy
there first, even when it is older.

## When a command fails in the sandbox

Antigravity can run the agent's commands in a closed-off area, the terminal sandbox. The App
does so by default for personal accounts, the CLI in its mode `auto`. Commands there have no
network, and can write only to your project's folder and a few others. So the steps above may
fail when the agent runs them for you, and an app that the agent starts may not reach the
fake game. Tell the agent to run that command outside the sandbox, and allow it when
Antigravity asks. This was not tried.

## Remove it again

- CLI: `agy mcp remove sc-blackbox`
- App: **Plugins**, **Installed**, **MCP Servers**, then **More actions** (⋮) beside
  `sc-blackbox`, **Delete**.
- IDE: delete the entry `sc-blackbox`, and only that entry, from
  `~/.gemini/config/mcp_config.json`.

One of them is enough: the three read the same file.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.gemini/config/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.gemini/config/skills/sc-blackbox"`
