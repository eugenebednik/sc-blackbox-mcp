# SC Blackbox in Grok Build (the `grok` command)

How to add the SC Blackbox server and its skill to Grok Build, the coding agent that runs in
a terminal as the command `grok`, see that they are there, and remove them again.

The desktop app of the same name is what used to be Cursor: its steps are in
[cursor.md](https://blackbox.development.sc/agents/cursor.md). The Grok chat on grok.com and Grok Bot cannot use SC Blackbox for your
apps: they run away from your computer, and SC Blackbox is a program on it.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-23:

- MCP servers: <https://docs.grok.com/build/features/mcp-servers>
- Skills: <https://docs.grok.com/build/features/skills-plugins-marketplaces>
- Permissions: <https://docs.grok.com/build/features/permissions>
- The commands: <https://docs.grok.com/build/cli/reference>
- The published source and its user guide, older than version 2.0: <https://github.com/xai-org/grok-build>

The commands `grok mcp add`, `grok mcp doctor`, `grok mcp remove` and the one of step 3 were
run on a Mac on 2026-12-23 with Grok Build 2.0.25, and with 1.0.116. Nothing else was: no
conversation, and nothing on Windows. The rest follows the documentation above.
Which entry comes first when two files have one is from the user guide in the source.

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

Grok needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place.

The steps are for Grok Build 2.0 and later: `grok --version` shows a number that starts with
`2.`. The commands on this page also work in 1.0.116. The community project grok-cli (the package `grok-dev`) also
has the command `grok`, and is another program: for that one, read [other.md](https://blackbox.development.sc/agents/other.md).

## 1. Add the server

```
grok mcp add sc-blackbox -- "PROGRAM"
```

Grok writes the entry into `~/.grok/config.toml`, the file `config.toml` in the folder
`.grok` of your home folder. It counts in all your projects. This is what the file holds then:

```toml
[mcp_servers.sc-blackbox]
command = "PROGRAM"
args = []
enabled = true
```

If you write the entry by hand on Windows, put the path between single quotes
(`'C:\Users\you\.local\bin\sc-blackbox-mcp.exe'`): between double quotes, TOML reads a `\` as
the start of an escape.

Grok also reads the servers you added to Claude Code (`~/.claude.json`) and Cursor
(`~/.cursor/mcp.json`). Do this step even if `sc-blackbox` is there already: Grok's own entry
comes first, so an entry with `--live` in one of those files does not reach Grok.

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

## 2. See that it is connected

```
grok mcp doctor sc-blackbox
```

It tests the entry and the connection. All is well when it says `28 tools discovered` and
`Found 1 healthy, 0 failing.` Otherwise it says what is wrong. What the program itself wrote is then in
`~/.grok/logs/mcp/sc-blackbox.stderr.log`. Inside Grok, `/mcps` lists the server with its
switch.

Grok puts the server's name in front of each tool. If it says that it has no tool
`sdk_overview`, ask: "Call sc-blackbox__sdk_overview."

Grok runs the calls that it takes for safe without asking, and asks you about the others. An
action in a real game needs your yes in this server's own window as well.

Work in Grok on your own computer. A session that you send to the cloud has neither the
server nor your fake game.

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

Inside Grok, `/skills` lists it. Grok picks it by itself when your request matches its
description. To use it by name, type `/sc-blackbox` and then what you want:

```
/sc-blackbox build me an app that shows my ship's speed and fuel in a browser
```

## Remove it again

```
grok mcp remove sc-blackbox
```

If `grok inspect` still shows `sc-blackbox`, it comes from the file of Claude Code or Cursor.
Remove it there.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.agents/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.agents/skills/sc-blackbox"`

Other agents that read `~/.agents/skills` lose the skill too.
