# SC Blackbox in OpenCode

How to add the SC Blackbox server and its skill to OpenCode, see that they are there, and
remove them again.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-23:

- MCP servers: <https://opencode.ai/docs/mcp-servers/>
- The commands: <https://opencode.ai/docs/cli/commands/>
- Skills: <https://opencode.ai/docs/skills/>
- Permissions: <https://opencode.ai/docs/permissions/>

The commands `opencode mcp add` and `opencode mcp list` were run on a Mac on 2026-12-23 with
OpenCode 2.6.7. Nothing else was: no conversation, and nothing on Windows. The rest follows
the documentation above.
What the command in step 1 writes, and where, was read in the source of OpenCode 2.6.7.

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

OpenCode needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place. In a JSON file
on Windows, write each `\` of the path twice:
`C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

The steps are for OpenCode 2: `opencode --version` shows a number that starts with `2.`. In
version 1 the entry looks different: <https://opencode.ai/v1/docs/mcp-servers/>.

## 1. Add the server

```
opencode mcp add sc-blackbox --global -- "PROGRAM"
```

`--global` makes the server available in all your projects. OpenCode writes the entry into
the file `opencode.json` in the folder `.config/opencode` of your home folder, or into
`opencode.jsonc` there when you have that one instead. This is what it holds then:

```json
{
  "mcp": {
    "servers": {
      "sc-blackbox": {
        "type": "local",
        "command": ["PROGRAM"]
      }
    }
  }
}
```

The program and its arguments stand in one list, `command`: there is no `args`.

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

## 2. See that it is connected

```
opencode mcp list
```

`sc-blackbox` is in the list, with the word `connected`. The first time in a folder it takes
some seconds: if it says `No MCP servers configured` or `pending`, wait five seconds and run it
again. Inside OpenCode, `/mcps` shows the same.

OpenCode does not show the server's tools one by one in the agent's own list: the agent calls
them through a tool named `execute`. If it says that it has no tool `sdk_overview`, ask:
"Call sdk_overview from sc-blackbox."

OpenCode does not ask you before it uses a tool, unless you set a rule for it. An action in a
real game always needs your yes in this server's own window.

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

OpenCode picks the skill by itself when your request matches its description. To use it by
name, write `@sc-blackbox` in your request.

## Remove it again

Delete the entry `sc-blackbox`, and only that entry, from the file that step 1 names. The
documentation names no command for it.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.agents/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.agents/skills/sc-blackbox"`

Other agents that read `~/.agents/skills` lose the skill too.
