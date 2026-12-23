# SC Blackbox in Codex (CLI, IDE extension and ChatGPT desktop app)

How to add the SC Blackbox server and its skill to Codex, see that they are there, and
remove them again. The Codex CLI, the IDE extension and the ChatGPT desktop app share one
configuration file, so one entry serves all three.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-23:

- MCP servers: <https://learn.chatgpt.com/docs/extend/mcp>
- The `codex mcp` commands: <https://learn.chatgpt.com/docs/developer-commands?surface=cli>
- Skills: <https://learn.chatgpt.com/docs/build-skills>
- `AGENTS.md`: <https://learn.chatgpt.com/docs/agent-configuration/agents-md>
- Approvals and the sandbox: <https://learn.chatgpt.com/docs/agent-approvals-security>

The commands `codex mcp add`, `codex mcp list` and the one of step 3 were run on a Mac on
2026-12-23 with Codex 0.180.0. Nothing else was: no conversation, not the ChatGPT desktop app,
not the IDE extension, and nothing on Windows. The rest follows the documentation above.
When Codex asks, which variables it hands on, and that its sandbox also blocks connections
inside your own computer (on macOS and Linux) was read in the source of Codex 0.180.0.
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
codex mcp add sc-blackbox -- "PROGRAM"
```

Codex writes the entry into `~/.codex/config.toml`, the file `config.toml` in the folder
`.codex` of your home folder. This is what it holds then:

```toml
[mcp_servers.sc-blackbox]
command = "PROGRAM"
```

If you have set the environment variable `CODEX_HOME`, that folder takes the place of
`~/.codex` everywhere on this page.

If you write the entry by hand on Windows, put the path between single quotes
(`'C:\Users\you\.local\bin\sc-blackbox-mcp.exe'`): between double quotes, TOML reads a `\` as the
start of an escape.

In the ChatGPT desktop app without the CLI: open **Settings**, **MCP servers**,
**Add server**, give the name `sc-blackbox`, choose **STDIO**, give `PROGRAM` as the command,
save, and select **Restart**.

In the IDE extension without the CLI: open the gear menu, **MCP servers**, **Add server**,
give the name `sc-blackbox`, choose **STDIO**, give `PROGRAM` as the command, save, and select
**Restart extension**.

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

## 2. See that it is connected

```
codex mcp list
```

`sc-blackbox` is in the list. That shows that the entry is there, not yet that the server
starts. To see that, open Codex and type `/mcp`, in the terminal interface, the IDE extension
or the ChatGPT desktop app: `sc-blackbox` is among the connected servers. If it is not,
`/mcp verbose` in the terminal interface says more.

### When Codex asks before it runs a tool

Codex asks before it runs a tool that triggers an action or writes a capture file. In the
terminal interface, choose **Allow**, or **Allow for this session** to be asked only once. In
the ChatGPT desktop app, Codex may check the call itself instead of asking you:
**Approve for me** is the default there. If you start Codex with `--ask-for-approval never`,
it refuses these tools, unless you gave it full access to your computer.

Do not add `default_tools_approval_mode = "approve"` to the entry: Codex would then trigger
actions without asking.

An action in a real game also needs your yes in this server's own window. On Linux that
window needs your desktop session, which Codex does not hand on by itself. If you use
`--live-actions` there, add this line to the entry:

```toml
env_vars = ["DISPLAY", "WAYLAND_DISPLAY", "XDG_RUNTIME_DIR", "XAUTHORITY"]
```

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

Codex finds a new skill by itself; if it does not, restart Codex. `/skills` lists it in Codex
CLI and the IDE extension. In the ChatGPT desktop app, open **Skills** in the sidebar.

Codex CLI from version 0.176.0 on shows the model only the name and the place of each
skill, not its description, and the model picks a skill by itself when its name matches the
task. The name `sc-blackbox` does not say "build an app", so name the skill when you ask.
Typing `$` offers the skills in Codex, also in the ChatGPT desktop app (in a ChatGPT chat there
it is `@`):

```
Use $sc-blackbox to build me an app that shows my ship's speed and fuel in a browser.
```

The documentation on skills names two other ways. Either one makes the request work without
naming the skill:

- Put `omit_skill_descriptions = false` under `[features]` in `~/.codex/config.toml` and
  restart Codex. The model then sees each skill's description again.
- Copy the block from [agents-snippet.md](https://blackbox.development.sc/skill/references/agents-snippet.md) into `AGENTS.md` in the
  folder `.codex` of your home folder (`~/.codex/AGENTS.md`). Codex reads that file in every
  project. If a file `AGENTS.override.md` with text in it is in the same folder, Codex reads
  only that one: then put the block there.

## When the app cannot reach the fake game

Codex runs commands in a sandbox: a closed-off space, here without network access. This
server is not in it, but the app that Codex builds and starts is. Then the app cannot fetch
packages or connect to the fake game, and your browser cannot open it, although
`telemetry_connect` works.

When Codex asks to run the command with network access, allow it. Or start the app yourself,
in a terminal of your own.

To allow it for every command, put this into `~/.codex/config.toml` and restart Codex. It
opens the internet to those commands too, not only your own computer:

```toml
[sandbox_workspace_write]
network_access = true
```

## Remove it again

```
codex mcp remove sc-blackbox
```

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.agents/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.agents/skills/sc-blackbox"`

Other agents that read `~/.agents/skills` lose the skill too.

If you copied the block into `~/.codex/AGENTS.md` or `~/.codex/AGENTS.override.md`, delete it
there: it is everything between the lines `<!-- sc-blackbox: start -->` and
`<!-- sc-blackbox: end -->`. If you added `omit_skill_descriptions = false` or
`network_access = true`, delete that line too.
