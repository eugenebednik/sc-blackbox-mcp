# SC Blackbox in VS Code with GitHub Copilot

How to add the SC Blackbox server and its skill to GitHub Copilot in Visual Studio Code,
see that they are there, and remove them again.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-18:

- Adding MCP servers: <https://code.visualstudio.com/docs/agent-customization/mcp-servers>
- MCP configuration reference: <https://code.visualstudio.com/docs/agents/reference/mcp-configuration>
- Managing MCP servers: <https://code.visualstudio.com/docs/agents/run/manage-mcp-servers>
- Skills: <https://code.visualstudio.com/docs/agents/reference/agent-skills-reference>
- Plugins: <https://code.visualstudio.com/docs/agent-customization/agent-plugins>

Not run: VS Code is not installed on the computer this page was written on, a Mac.
The steps follow the documentation above. Nothing on this page was tried on Windows.
The addresses under code.visualstudio.com/docs/copilot/customization lead to these pages now.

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

VS Code needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place. In a JSON file
on Windows, write each `\` of the path twice:
`C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

## 1. Add the server

1. Open a chat and select **Copilot** as the agent.
2. Open the Command Palette (`Shift+Cmd+P` on macOS, `Ctrl+Shift+P` on Windows and Linux)
   and run **MCP: Add Server**.
3. Choose **Command (stdio)** and give `PROGRAM` as the command.
4. Give `sc-blackbox` as the server ID.
5. Select **Global**, then **Copilot Global**.
6. Read the trust request and accept it.

VS Code writes the entry into `mcp-config.json` in the folder `.copilot` of your home folder
(`~/.copilot/mcp-config.json`; the documentation names no other path for Windows). When the
environment variable `COPILOT_HOME` is set, the file is in that folder instead. This is what
it holds then:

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

The file `.vscode/mcp.json` with a `servers` object belongs to the older "Local" agent,
which the documentation says will be removed in February 2027. Do not use it for a new
entry.

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

## 2. See that it is connected

Run **MCP: List Servers** from the Command Palette. `sc-blackbox` is in the list; select it
and choose **Show Output** to read what the server wrote when it started.

Then ask in the chat: "Call sdk_overview from sc-blackbox." Expand the tool call in the
answer. It names the tool `sdk_overview`. An answer without a tool call proves nothing.

## 3. Add the skill

A skill is a folder of instructions that the agent reads when a task calls for it. This one
tells it how to build an app with the server. The program writes it:

```
sc-blackbox-mcp skill "$HOME/.copilot/skills"
```

It answers `Wrote the skill sc-blackbox to`, then the folder, then how many files are new.
The skill is now in `~/.copilot/skills/sc-blackbox`.

After you update the program, run the same line again: it says which files differ, and
changes nothing until you add `--replace`.

## Remove it again

Run **MCP: List Servers**, select `sc-blackbox` and choose **Uninstall**. If **Uninstall** is
not offered, delete the entry `sc-blackbox`, and only that entry, from
`~/.copilot/mcp-config.json`.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.copilot/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.copilot/skills/sc-blackbox"`

## The same as a plugin

This repository is also a plugin in the Agent Plugins format, which brings the skill and the
server's entry together. Use either the steps above or the plugin, not both.

Run **Chat: Install Plugin from Source** from the Command Palette and give the address
`https://github.com/eugenebednik/sc-blackbox-mcp`. VS Code clones the repository and
installs the plugin. Its entry starts the program by its short name, so `sc-blackbox-mcp`
must be on your `PATH`. The plugin does not bring the program itself.

The plugin's entry starts the program with no arguments, and it cannot take `--live`: the
entry is in the plugin's own files, which an update writes again. For a real game, remove
the plugin, add the server by steps 1 to 3 above, and add `--live` to that entry.

That needs the repository to be public, which it was not when this page was written, so it
was not run. The plugin's two files, `plugin.json` and `mcp.json`, were checked against the
schemas the format publishes at <https://agent-plugins.org/schemas>.
