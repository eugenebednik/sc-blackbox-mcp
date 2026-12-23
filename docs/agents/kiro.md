# SC Blackbox in Kiro (IDE and CLI)

How to add the SC Blackbox server and its skill to Kiro, see that they are there, and remove
them again. The Kiro IDE and the Kiro CLI share the files on this page, so one entry and one
skill serve both. Do not use Kiro on the web or on a phone for this: it works in the cloud,
away from your computer.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-23:

- MCP servers: <https://kiro.dev/docs/mcp/>
- Skills: <https://kiro.dev/docs/skills/>
- Permissions: <https://kiro.dev/docs/permissions/>
- The commands of the CLI: <https://kiro.dev/docs/reference/cli-commands/>

Not run: Kiro is not installed on the computer this page was written on, a Mac.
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

Kiro needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place. In a JSON file
on Windows, write each `\` of the path twice:
`C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

## 1. Add the server

Open the file `mcp.json` in the folder `.kiro/settings` of your home folder
(`~/.kiro/settings/mcp.json`), and create it if it is not there. The IDE opens it for you:
open the command palette (`Cmd+Shift+P` on macOS, `Ctrl+Shift+P` elsewhere) and choose
**Kiro: Open user MCP config (JSON)**.

Add the entry `sc-blackbox` to `mcpServers`. If the file is new, this is the whole file. If it
already has servers, add only the entry beside them:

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

Save the file. Kiro starts the server by itself.

With the Kiro CLI, this command writes the same entry:

```
kiro-cli mcp add --name sc-blackbox --scope global --command PROGRAM
```

If your path has a space in it, write the entry by hand: the documentation gives a program
and its argument to `--command` in one text, so Kiro may cut the path at the space.

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

## 2. See that it is connected

In the IDE, the MCP servers tab of the Kiro panel shows `sc-blackbox` as connected. In a
session of the CLI, `/mcp` lists it with its state.

If the IDE says "Kiro starts this MCP server after you trust this workspace.", trust the
folder you opened. If the server does not start for another reason, open the Output tab in the
Kiro panel and choose "Kiro - MCP Logs".

Kiro asks you before it uses a tool of the server. **Always allow** stops the question for
good, for the tools you choose. An action in a real game needs your yes in this server's own
window as well.

## 3. Add the skill

A skill is a folder of instructions that the agent reads when a task calls for it. This one
tells it how to build an app with the server. The program writes it:

```
sc-blackbox-mcp skill "$HOME/.kiro/skills"
```

It answers `Wrote the skill sc-blackbox to`, then the folder, then how many files are new.
The skill is now in `~/.kiro/skills/sc-blackbox`.

After you update the program, run the same line again: it says which files differ, and
changes nothing until you add `--replace`.

In the IDE, the section **Agent Steering & Skills** of the Kiro panel lists it. The CLI finds
it when you start a new session. Kiro picks it by itself when your request matches its
description. To use it by name, type `/sc-blackbox` and then what you want.

## Remove it again

Delete the entry `sc-blackbox`, and only that entry, from `~/.kiro/settings/mcp.json`. With
the Kiro CLI, this command does the same:

```
kiro-cli mcp remove --name sc-blackbox --scope global
```

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.kiro/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.kiro/skills/sc-blackbox"`
