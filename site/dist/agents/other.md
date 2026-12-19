# SC Blackbox in any other MCP client

How to add the SC Blackbox server and its guidance to an agent that has no page of its own
here. Every agent that can start a local MCP server can use it.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-18:

- The stdio transport of MCP: <https://modelcontextprotocol.io/specification/2025-06-18/basic/transports>
- The Agent Skills format: <https://agentskills.io/specification>
- `AGENTS.md`: <https://agents.md/>

Run on the computer this page was written on, a Mac: the check in step 2, with the built
program. Nothing on this page was tried on Windows.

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

Your agent needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place. In a JSON file
on Windows, write each `\` of the path twice:
`C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

## 1. Add the server

Your agent's documentation says where its MCP servers are listed: look there for "MCP
server", "stdio" or "local server". What the agent needs to know is always the same:

| What | Value |
|---|---|
| Name | `sc-blackbox` |
| Kind | a local program, over stdio |
| Command | `PROGRAM` |
| Arguments | none |
| Environment variables | none |

Most agents take it as JSON in this shape:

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

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

## 2. See that it is connected

The agent shows a server named `sc-blackbox` with 28 tools. Their names start with `sdk_`
and `telemetry_`. Ask the agent: "Call sdk_overview from sc-blackbox."

To see that the program itself answers, without any agent, run this on macOS or Linux. It
says what an MCP client says first, and counts the tools in the answer:

```
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"check","version":"0"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
  | PROGRAM | grep -o '"name":"[a-z_]*"' | wc -l
```

```
      28
```

## 3. Add the guidance

If your agent reads skills in the Agent Skills format, give it the skill.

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

If your agent's documentation names another skills folder, name that one in the command.

If your agent has no skills, it has a rules file: `AGENTS.md` in a project's folder, or a
file of its own. Copy the block from [agents-snippet.md](https://blackbox.development.sc/skill/references/agents-snippet.md) into it.

## Remove it again

Delete the entry `sc-blackbox`, and only that entry, from the place you added it to.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.agents/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.agents/skills/sc-blackbox"`

Other agents that read `~/.agents/skills` lose the skill too.

If you copied the block into a rules file, delete it there: it is everything between the
lines `<!-- sc-blackbox: start -->` and `<!-- sc-blackbox: end -->`.
