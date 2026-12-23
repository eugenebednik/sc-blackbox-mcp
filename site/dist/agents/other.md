# SC Blackbox in any other MCP client

How to add the SC Blackbox server and its guidance to an agent that has no page of its own
here. Every agent that can start a local MCP server can use it.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-23:

- The stdio transport of MCP: <https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio>
- The Agent Skills format: <https://agentskills.io/specification>
- `AGENTS.md`: <https://agents.md/>
- Agents that read plugins: <https://agent-plugins.org/compatible-clients>
- For the table in step 1: the page that each agent's name leads to

Run on the computer this page was written on, a Mac: the check in step 2, with the built
program. None of the agents in the table was run. Nothing on this page was tried on Windows.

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

If the file has other servers already, add only the part `sc-blackbox` beside them.

For these agents, this is where it goes. `~` is your home folder.

| Agent | Where | What is different |
|---|---|---|
| [Amp](https://ampcode.com/docs/customize/mcp) | `~/.config/amp/settings.json` | the key is `amp.mcpServers`, not `mcpServers` |
| [Factory Droid](https://docs.factory.com/harness/mcp) | `~/.factory/mcp.json` | nothing |
| [Kilo Code](https://kilo.ai/docs/automate/mcp/using-in-kilo-code) | `~/.config/kilo/kilo.jsonc` | the shape: see below |
| [Kimi Code CLI](https://moonshotai.github.io/kimi-code/en/customization/mcp) | `~/.kimi-code/mcp.json` | nothing |
| [LM Studio](https://lmstudio.ai/docs/app/mcp) | the tab **Program**, **Install**, **Edit mcp.json** | nothing, but give a local model a large context: the list of the server's tools is long |
| [Mistral Vibe](https://docs.mistral.ai/vibe/code/cli/mcp-servers) | `~/.vibe/config.toml` | no JSON. Run `vibe mcp add sc-blackbox --transport stdio --command "PROGRAM"`, which writes it |
| [Qwen Code](https://qwenlm.github.io/qwen-code-docs/en/users/features/mcp/) | `~/.qwen/settings.json` | nothing |
| [Warp](https://docs.warp.dev/agents/capabilities/mcp/) | `~/.warp/.mcp.json` | nothing |

Kilo Code takes it in this shape:

```json
{
  "mcp": {
    "sc-blackbox": {
      "type": "local",
      "command": ["PROGRAM"],
      "enabled": true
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
asks the program for its tools, as an agent does, and counts them:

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

In the Windows Command Prompt, which does not know `$HOME`, write it like this:

```
sc-blackbox-mcp skill "%USERPROFILE%\.agents\skills"
```

It answers `Wrote the skill sc-blackbox to`, then the folder, then how many files are new.
The skill is now in `~/.agents/skills/sc-blackbox`.

After you update the program, run the same line again: it says which files differ, and
changes nothing until you add `--replace`.

`~/.agents/skills` is a folder that several agents read. The skill is there for all of them.

Of the agents in the table of step 1, all but LM Studio read it. If your agent's
documentation names another skills folder, name that one in the command.

If your agent has no skills, it has a rules file: `AGENTS.md` in a project's folder, or a
file of its own. Copy the block from [agents-snippet.md](https://blackbox.development.sc/skill/references/agents-snippet.md) into it. In
LM Studio, copy the block into the system prompt.

## Remove it again

Delete the entry `sc-blackbox`, and only that entry, from the place you added it to.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.agents/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.agents/skills/sc-blackbox"`

Other agents that read `~/.agents/skills` lose the skill too.

If you copied the block into a rules file, delete it there: it is everything between the
lines `<!-- sc-blackbox: start -->` and `<!-- sc-blackbox: end -->`.

## The same as a plugin

This repository is also a plugin in the Agent Plugins format, which brings the server's entry
and the skill together. Use either steps 1 to 3 or the plugin, not both.

Look for your agent at <https://agent-plugins.org/compatible-clients>. It must be there with
"stdio", and it must run on this computer, not in a cloud. Follow the agent's own steps,
which that page links to. Where they ask for the plugin's address, give
`https://github.com/eugenebednik/sc-blackbox-mcp`.

The plugin does not bring the program itself: `sc-blackbox-mcp` must be on your `PATH`. This
was not tried with any agent on that page.
