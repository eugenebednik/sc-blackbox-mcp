# SC Blackbox in Cursor

How to add the SC Blackbox server and its skill to Cursor, see that they are there, and
remove them again.

Cursor's documentation now calls the product Grok Build: on 2026-12-18 the address
<https://cursor.com/docs/context/mcp> led to <https://docs.grok.com/build/agents-window/mcp>.
The files keep their names under `.cursor`. This page uses the names of that documentation:
the "Agents Window" is the editor, the "Terminal UI" is the program `grok`.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-18:

- MCP in the Agents Window: <https://docs.grok.com/build/agents-window/mcp>
- MCP in the Terminal UI: <https://docs.grok.com/build/features/mcp-servers>
- Skills: <https://docs.grok.com/build/agents-window/skills>
- Plugins: <https://docs.grok.com/build/agents-window/plugins>

Not run: Cursor is not installed on the computer this page was written on, a Mac.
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

Cursor needs the program's full path. This prints it:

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

The documentation contradicts itself on `"type"`: its table of the fields of a local
server marks it as required, with the value `"stdio"`, and its examples leave it out. The
entry above has it, which fits both.

For one project only, the same content goes into `.cursor/mcp.json` in the project's folder.

In the Terminal UI the same server is added with one command, which writes
`~/.grok/config.toml`:

```
grok mcp add sc-blackbox -- PROGRAM
```

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

## 2. See that it is connected

In the Agents Window, open **Customize** in the sidebar. `sc-blackbox` is listed among the
MCP servers with its switch on, and its tools are under `Available Tools` in a chat. If it
does not start, open the Output panel (`Cmd+Shift+U` on macOS, `Ctrl+Shift+U` elsewhere) and
choose "MCP Logs".

In the Terminal UI: `grok mcp list` shows it, and `grok mcp doctor sc-blackbox` says what is
wrong when it does not connect.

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

The documentation calls `~/.agents/skills/` "the only directory both surfaces read", so the
skill is there in the Agents Window and in the Terminal UI. **Customize**, then **Skills**
lists it.

## Remove it again

Delete the entry `sc-blackbox`, and only that entry, from `~/.cursor/mcp.json`. In the
Terminal UI: `grok mcp remove sc-blackbox`.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.agents/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.agents/skills/sc-blackbox"`

Other agents that read `~/.agents/skills` lose the skill too.
