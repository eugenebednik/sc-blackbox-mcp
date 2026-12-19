# SC Blackbox in Codex (CLI and IDE extension)

How to add the SC Blackbox server and its skill to Codex, see that they are there, and
remove them again. The Codex CLI, the IDE extension and the ChatGPT desktop app share one
configuration file, so one entry serves all three.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-18:

- MCP servers: <https://learn.chatgpt.com/docs/extend/mcp>
- The `codex mcp` commands: <https://learn.chatgpt.com/docs/developer-commands?surface=cli>
- Skills: <https://learn.chatgpt.com/docs/build-skills>
- `AGENTS.md`: <https://learn.chatgpt.com/docs/agent-configuration/agents-md>

Not run: Codex is not installed on the computer this page was written on, a Mac.
The steps follow the documentation above. Nothing on this page was tried on Windows.
The addresses under developers.openai.com/codex lead to these pages now.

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

Codex needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place.

## 1. Add the server

```
codex mcp add sc-blackbox -- PROGRAM
```

Codex writes the entry into `~/.codex/config.toml`, the file `config.toml` in the folder
`.codex` of your home folder. This is what it holds then:

```toml
[mcp_servers.sc-blackbox]
command = "PROGRAM"
```

If you write the entry by hand on Windows, put the path between single quotes
(`'C:\Users\you\.local\bin\sc-blackbox-mcp.exe'`): between double quotes, TOML reads a `\` as the
start of an escape.

In the IDE extension without the CLI: open the gear menu, **MCP servers**, **Add server**,
give the name `sc-blackbox`, choose **STDIO**, give `PROGRAM` as the command, **Save**, and
restart the extension.

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

## 2. See that it is connected

```
codex mcp list
```

`sc-blackbox` is in the list. Inside the Codex terminal interface, `/mcp` shows the server
and its tools.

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

Codex finds a new skill by itself; if it does not, restart Codex. `/skills` lists it.

Codex CLI from version 0.176.0 on shows the model only the name and the place of each
skill, not its description, and the model picks a skill by itself when its name matches the
task. The name `sc-blackbox` does not say "build an app", so name the skill when you ask. In
Codex CLI and the IDE extension, typing `$` offers the skills:

```
Use $sc-blackbox to build me an app that shows my ship's speed and fuel in a browser.
```

The documentation on skills names two other ways. Either one makes the request work without
naming the skill:

- Put `omit_skill_descriptions = false` under `[features]` in `~/.codex/config.toml` and
  restart Codex. The model then sees each skill's description again.
- Copy the block from [agents-snippet.md](https://blackbox.development.sc/skill/references/agents-snippet.md) into `AGENTS.md` in the
  folder `.codex` of your home folder (`~/.codex/AGENTS.md`). Codex reads that file in every
  project.

## Remove it again

```
codex mcp remove sc-blackbox
```

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.agents/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.agents/skills/sc-blackbox"`

Other agents that read `~/.agents/skills` lose the skill too.

If you copied the block into `~/.codex/AGENTS.md`, delete it there: it is everything between
the lines `<!-- sc-blackbox: start -->` and `<!-- sc-blackbox: end -->`. If you added
`omit_skill_descriptions = false`, delete that line too.
