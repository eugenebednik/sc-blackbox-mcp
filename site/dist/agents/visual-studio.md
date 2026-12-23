# SC Blackbox in Visual Studio with GitHub Copilot

How to add the SC Blackbox server and its skill to GitHub Copilot in Visual Studio, see that
they are there, and remove them again. This page is for Visual Studio, Microsoft's IDE for
Windows. For Visual Studio Code, read [vscode-copilot.md](https://blackbox.development.sc/agents/vscode-copilot.md): it keeps its
servers in another file.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-23:

- MCP servers: <https://learn.microsoft.com/en-us/visualstudio/ide/mcp-servers?view=visualstudio>
- A server's entry with `stdio`: <https://learn.microsoft.com/en-us/dotnet/ai/quickstarts/build-mcp-server>
- Skills: <https://learn.microsoft.com/en-us/visualstudio/ide/copilot-agent-skills?view=visualstudio>
- Who may use MCP servers: <https://docs.github.com/en/copilot/concepts/customizations/mcp>
- Instructions: <https://learn.microsoft.com/en-us/visualstudio/ide/copilot-chat-context?view=visualstudio>

Not run: this page was written on a Mac, and Visual Studio runs on Windows only. The steps
follow the documentation above.

## Before you start

You need Visual Studio 2026, or Visual Studio 2022 version 17.14.

If your Copilot comes from a company or an organization (Copilot Business or Enterprise), its
administrator must have switched on the policy "MCP servers in Copilot". It is off by
default.

The program `sc-blackbox-mcp` must be on this computer. Check it in PowerShell:

```
sc-blackbox-mcp --version
```

```
sc-blackbox-mcp VERSION
```

In place of `VERSION` it shows its version number. If the program is not on this computer, get it first. The steps are in
`docs/install-for-agents.md` of the repository, and in `references/install.md` of the skill.

Visual Studio needs the program's full path. This prints it, in PowerShell:

```
(Get-Command sc-blackbox-mcp).Source
```

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local\bin\sc-blackbox-mcp.exe` in your user folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place, and write each
`\` of it twice: `C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

## 1. Add the server

Open the file `.mcp.json` in your user folder, `%USERPROFILE%\.mcp.json`, or create it. Put
this into it:

```json
{
  "servers": {
    "sc-blackbox": {
      "type": "stdio",
      "command": "PROGRAM",
      "args": []
    }
  }
}
```

The outer key is `servers`, not `mcpServers` as in many other programs. If the file has other
servers, add only `sc-blackbox` beside them. Save the file. The server is then there for all
your solutions.

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

## 2. Switch its tools on, and see that it is connected

Visual Studio leaves the tools of a new server switched off.

1. Open the Copilot Chat window and choose **Agent** at the bottom.
2. Select the **Tools** icon. `sc-blackbox` is in the list: select it, so that its tools are
   on.
3. Ask: "Call sdk_overview from sc-blackbox." Copilot asks before it runs the tool: allow it.
   The answer shows the tool call.

## 3. Add the skill

A skill is a folder of instructions that the agent reads when a task calls for it. This one
tells it how to build an app with the server. Skills need Visual Studio 2026, version 18.5 or
later. The program writes it. In PowerShell:

```
sc-blackbox-mcp skill "$HOME/.copilot/skills"
```

It answers `Wrote the skill sc-blackbox to`, then the folder, then how many files are new.
The skill is now in `.copilot\skills\sc-blackbox` in your user folder. GitHub Copilot in
Visual Studio Code reads the same folder.

After you update the program, run the same line again: it says which files differ, and
changes nothing until you add `--replace`.

From version 18.12 on, you can see the skill in **AI Customization**, under **Skills**.

An older Visual Studio reads no skills. Copy the block from
[agents-snippet.md](https://blackbox.development.sc/skill/references/agents-snippet.md) into the file `copilot-instructions.md` in your user
folder instead.

## Remove it again

Delete the entry `sc-blackbox`, and only that entry, from `%USERPROFILE%\.mcp.json`.

Delete the skill's folder, in PowerShell:
`Remove-Item -Recurse "$HOME/.copilot/skills/sc-blackbox"`. GitHub Copilot in Visual Studio
Code loses the skill too.

If you copied the block into `copilot-instructions.md`, delete it there: it is everything
between the lines `<!-- sc-blackbox: start -->` and `<!-- sc-blackbox: end -->`.
