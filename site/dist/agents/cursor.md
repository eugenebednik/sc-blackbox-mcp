# SC Blackbox in Cursor, now Grok Build

How to add the SC Blackbox server and its skill to Cursor, which is now called Grok Build,
see that they are there, and remove them again.

The new name stands at the top of cursor.com, and the documentation is at docs.grok.com. The
files keep their names under `.cursor`. This page is for the desktop app with the editor,
which the documentation calls the Agents Window. For the program `grok` in a terminal, read
[grok.md](https://blackbox.development.sc/agents/grok.md).

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-23:

- MCP: <https://docs.grok.com/build/agents-window/mcp>
- MCP, the help page: <https://docs.grok.com/build/agents-window/help/customization/mcp>
- Skills: <https://docs.grok.com/build/agents-window/skills>

Not run: Grok Build is not installed on the computer this page was written on, a Mac.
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

Grok Build needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place. In a JSON file
on Windows, write each `\` of the path twice:
`C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

## 1. Add the server

Open the file `mcp.json` in the folder `.cursor` of your home folder (`~/.cursor/mcp.json`,
on every system). Create it if it is not there. Add the entry `sc-blackbox` to `mcpServers`.
If the file is new, this is the whole file. If it already has servers, add only the entry
beside them:

```json
{
  "mcpServers": {
    "sc-blackbox": {
      "type": "stdio",
      "command": "PROGRAM",
      "args": []
    }
  }
}
```

Save the file and restart Grok Build.

The documentation contradicts itself on `"type"`: its table of the fields of a local
server marks it as required, with the value `"stdio"`, and its examples leave it out. The
entry above has it, which fits both.

For one project only, the same content goes into `.cursor/mcp.json` in the project's folder.

Start the agent on this computer, not as a Cloud Agent. A Cloud Agent runs on the vendor's
computers: it reads neither this file nor the skill of step 3, and cannot reach the fake game
here.

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

## 2. See that it is connected

Open **Customize** in the sidebar, then **MCPs**. `sc-blackbox` is listed with its switch on,
and its tools are under `Available Tools` in a chat. If it does not start, open the Output
panel (`Cmd+Shift+U` on macOS, `Ctrl+Shift+U` elsewhere) and choose "MCP Logs".

The app asks you before it uses a tool of the server, or lets its automatic review decide.
**Settings**, **Agents**, **Execution and Approvals** says which. An action in a real game
needs your yes in this server's own window as well.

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

**Customize**, then **Skills** lists it.

## Remove it again

Delete the entry `sc-blackbox`, and only that entry, from `~/.cursor/mcp.json`, and restart
Grok Build.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.agents/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.agents/skills/sc-blackbox"`

Other agents that read `~/.agents/skills` lose the skill too.
