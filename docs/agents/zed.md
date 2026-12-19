# SC Blackbox in Zed

How to add the SC Blackbox server and its skill to Zed, see that they are there, and remove
them again.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-18:

- MCP servers: <https://zed.dev/docs/ai/mcp>
- Skills: <https://zed.dev/docs/ai/skills>
- Instruction files: <https://zed.dev/docs/ai/instructions>

Not run: Zed is not installed on the computer this page was written on, a Mac.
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

Zed needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place. In a JSON file
on Windows, write each `\` of the path twice:
`C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

## 1. Add the server

1. In Zed, open **Settings**, then **AI**, then **MCP Servers**.
2. Click **Add Server**, then **Add Local Server**.
3. Give the name `sc-blackbox` and the command `PROGRAM`, with no arguments, and confirm.

Zed writes the entry under `context_servers` in its settings file. The action
`zed: open settings file` opens that file; the documentation shows it as
`~/.config/zed/settings.json` and names no path for Windows. The entry is this:

```json
{
  "context_servers": {
    "sc-blackbox": {
      "command": "PROGRAM",
      "args": [],
      "env": {}
    }
  }
}
```

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

## 2. See that it is connected

In **Settings**, **AI**, **MCP Servers**, the dot beside `sc-blackbox` is green, and its
tooltip says "Server is active".

## 3. Add the skill

A skill is a folder of instructions that the agent reads when a task calls for it. This one
tells it how to build an app with the server. The program writes it:

```
sc-blackbox-mcp skill "$HOME/.agents/skills"
```

It answers `Wrote the skill sc-blackbox to`, then the folder, then how many files are new.
The skill is now in `~/.agents/skills/sc-blackbox`.

After you update the program, run the same line again: it says which files differ, and
changes nothing until you add `--replace`.

`~/.agents/skills` is a folder that several agents read. The skill is there for all of them.

Zed reads the folder while it runs. The skill is listed under **Settings**, **AI**,
**Skills**.

## Remove it again

Delete the entry `sc-blackbox`, and only that entry, from `context_servers` in the settings
file.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.agents/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.agents/skills/sc-blackbox"`

Other agents that read `~/.agents/skills` lose the skill too.
