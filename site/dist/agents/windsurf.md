# SC Blackbox in Windsurf

How to add the SC Blackbox server and its skill to Windsurf, see that they are there, and
remove them again.

Windsurf's documentation now leads to Devin's: on 2026-12-23 the addresses under
docs.windsurf.com led to docs.devin.ai, which says that Windsurf became Devin Desktop on
2 June 2026. Its agent is called Devin Local and shares its configuration with the program
`devin`. This page uses those names.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-23:

- MCP configuration: <https://docs.devin.ai/cli/extensibility/mcp/configuration>
- MCP servers, skills and rules in Devin Local: <https://docs.devin.ai/desktop/devin-local/customizations>
- The `devin` commands: <https://docs.devin.ai/cli/reference/commands>
- Permissions: <https://docs.devin.ai/desktop/devin-local/permissions>
- What Devin reads from other agents: <https://docs.devin.ai/cli/reference/configuration/read-config-from>

Not run: Windsurf (Devin Desktop) is not installed on the computer this page was written on, a Mac.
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

Devin needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place. In a JSON file
on Windows, write each `\` of the path twice:
`C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

## 1. Add the server

Devin keeps its servers in the file `mcp_config.json`. Open it, and create it if it is not
there:

| System | File |
|---|---|
| macOS and Linux | `~/.config/devin/mcp_config.json` |
| Windows | `%APPDATA%\devin\mcp_config.json` |

Devin Desktop can open it too: click **Customize** in the agent sidebar, then **MCPs**, and
set **Install MCPs for** to **This computer**.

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

Save the file and refresh the list under **MCPs**.

If you have the program `devin` (Devin CLI, which most people install separately), this
command writes the same entry. `--scope user` makes it count in all your projects:

```
devin mcp add --scope user sc-blackbox -- "PROGRAM"
```

An older Windsurf keeps its servers in `~/.codeium/windsurf/mcp_config.json`, in the same
format. Devin reads that file too, and the servers you added to Claude Code, Cursor, OpenCode
or Zed. If `sc-blackbox` is in one of them, Devin may list it before you add anything.

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

## 2. See that it is connected

In a chat with Devin Local, or in a session of `devin`, type `/mcp`. It lists the servers and
their status, and `sc-blackbox` is one of them. In Devin Desktop, **Customize**, then
**MCPs** lists it too, with its switch on.

Devin asks you before it uses a tool of the server. You can allow the one tool or every tool
of `sc-blackbox`, for this session or for good. An action in a real game needs your yes in
this server's own window as well, each time.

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

Devin has a skills folder of its own, and the documentation says that it reads
`~/.agents/skills` as well. **Customize**, then **Skills** lists the skill. In a chat,
`/sc-blackbox` calls it.

## Remove it again

Delete the entry `sc-blackbox`, and only that entry, from the file `mcp_config.json` that
step 1 names, and refresh the list under **MCPs**. With the program `devin`, this command does
the same:

```
devin mcp remove --scope user sc-blackbox
```

If `sc-blackbox` is still listed, it comes from another agent's file:
`devin mcp get sc-blackbox` names that file on the line `Source:`.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.agents/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.agents/skills/sc-blackbox"`

Other agents that read `~/.agents/skills` lose the skill too.
