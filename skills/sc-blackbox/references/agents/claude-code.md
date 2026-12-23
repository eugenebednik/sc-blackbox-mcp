# SC Blackbox in Claude Code

How to add the SC Blackbox server and its skill to Claude Code, see that they are there, and
remove them again. The steps also cover the **Code** tab of the Claude Desktop app, in
sessions that run on your computer: it reads the same files.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-23:

- MCP servers: <https://code.claude.com/docs/en/mcp>
- MCP servers, where the entries are: <https://code.claude.com/docs/en/mcp-quickstart>
- Skills: <https://code.claude.com/docs/en/skills>
- Plugins: <https://code.claude.com/docs/en/plugins/install>
- The commands for plugins: <https://code.claude.com/docs/en/plugins/cli-reference>
- The Code tab of Claude Desktop: <https://code.claude.com/docs/en/desktop>
- VS Code: <https://code.claude.com/docs/en/vs-code-guide>

The commands below change Claude Code's own configuration, so the real configuration on the
computer this page was written on, a Mac, was left alone. Steps 1 and 2, and the command that
removes the server, were run with Claude Code 2.1.357, with a scratch home folder in its
place. What was run of the plugin is said in "The same as a plugin" below. The rest follows
the documentation above. Nothing on this page was tried on Windows.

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

Claude Code needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place.

## 1. Add the server

```
claude mcp add --scope user sc-blackbox -- "PROGRAM"
```

Claude Code prints a line that starts with `Added`. `--scope user` makes the server
available in all your projects. The entry goes into the file `.claude.json` in your home
folder (`~/.claude.json`), on every system. If you have set the environment variable
`CLAUDE_CONFIG_DIR`, it goes into the file `.claude.json` in that folder instead: the line
`File modified:` names the file.

If you use Claude Code in VS Code and have no command `claude`, type `/mcp` in the prompt
box, click **Add server**, and give the name `sc-blackbox`, the transport stdio, the command
`PROGRAM` and the scope for all your projects.

To share the server with everyone who works on one project, put this into the file
`.mcp.json` in the project's folder instead. There the program must be on everyone's `PATH`,
so the entry names it without a path:

```json
{
  "mcpServers": {
    "sc-blackbox": {
      "command": "sc-blackbox-mcp",
      "args": []
    }
  }
}
```

Claude Code reads this file when a session starts, and asks each person once whether to use
the server. Until they agree, `claude mcp get sc-blackbox` shows `⏸ Pending approval`: start
`claude` in the project and approve it. If you said no by mistake, run
`claude mcp reset-project-choices` in the project's folder and start `claude` again.

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

## 2. See that it is connected

```
claude mcp get sc-blackbox
```

```
sc-blackbox:
  Scope: User config (available in all your projects)
  Status: ✔ Connected
  Type: stdio
  Command: PROGRAM

To remove this server, run: claude mcp remove sc-blackbox -s user
```

The line `Status:` says `✔ Connected`. The default console of Windows 10 shows `√` in place of
`✔`. Inside Claude Code, `/mcp` lists the server with the number of its tools: 28.

Claude Code starts the server for this check only in a folder it trusts. In the home folder
it did. In a folder that Claude Code was never opened in, the line reads instead:

```
  Status: - Not checked (folder not trusted; run `claude` here)
```

That is no failure. Run the line again in a project you use Claude Code in, or start
`claude` in a project and type `/mcp`.

## 3. Add the skill

A skill is a folder of instructions that the agent reads when a task calls for it. This one
tells it how to build an app with the server. The program writes it:

```
sc-blackbox-mcp skill "$HOME/.claude/skills"
```

It answers `Wrote the skill sc-blackbox to`, then the folder, then how many files are new.
The skill is now in `~/.claude/skills/sc-blackbox`.

After you update the program, run the same line again: it says which files differ, and
changes nothing until you add `--replace`.

Claude Code finds a new skill in a running session. `/skills` lists it as `sc-blackbox`. If it
does not appear, type `/reload-skills`.

## Remove it again

```
claude mcp remove sc-blackbox
```

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.claude/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.claude/skills/sc-blackbox"`

## The same as a plugin

This repository is also a plugin marketplace for Claude Code with one plugin, which brings
the skill and the server's entry together. Use either the steps above or the plugin, not
both: with both, the skill is there twice, and so is the server unless both entries name the
program in the same way.

```
claude plugin marketplace add eugenebednik/sc-blackbox-mcp
claude plugin install sc-blackbox@sc-blackbox
```

The plugin has one setting: the path of the program. Its default, `sc-blackbox-mcp`, works
when the program is on your `PATH`, so the install's note that the setting is not set yet
needs nothing. Otherwise give the full path with `/plugin configure sc-blackbox@sc-blackbox`
in Claude Code. The plugin does not bring the program itself.

After you update the program, update the plugin too: Claude Code does not do it by itself for
this marketplace. The new skill is there in your next session:

```
claude plugin update sc-blackbox@sc-blackbox
```

To remove it: `claude plugin uninstall sc-blackbox@sc-blackbox`, then
`claude plugin marketplace remove sc-blackbox`.

The plugin's entry starts the program with no arguments, and it cannot take `--live`: the
entry is in the plugin's own files, which an update writes again. For a real game, remove
the plugin, add the server by steps 1 to 3 above, and add `--live` to that entry.

The two lines that add the plugin were run on 19 December 2026 with release 0.3.0 and Claude
Code 2.1.353, in a Claude Code setup of their own, with the program on the `PATH`. The line
that updates it was not run. The first ended with
`✔ Successfully added marketplace: sc-blackbox`, the second installed the plugin's version
0.3.0, and `claude mcp list` then showed `plugin:sc-blackbox:sc-blackbox` as `✔ Connected`.
The check of the plugin's files was run too:

```
claude plugin validate .
```

Its last line is `✔ Validation passed with warnings`. The warning says that `CLAUDE.md` at
the plugin's root is not loaded for people who install the plugin. That is intended: the
file is for those who work on this repository.
