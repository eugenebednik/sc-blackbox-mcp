# SC Blackbox in Windsurf

How to add the SC Blackbox server and its skill to Windsurf, see that they are there, and
remove them again.

Windsurf's documentation now leads to Devin's: on 2026-12-18 the addresses under
docs.windsurf.com led to docs.devin.ai, which says that Windsurf became Devin Desktop on
2 June 2026. Its agent is called Devin Local and shares its configuration with the program
`devin`. This page uses those names.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-18:

- MCP configuration: <https://docs.devin.ai/cli/extensibility/mcp/configuration>
- MCP servers, skills and rules in Devin Local: <https://docs.devin.ai/desktop/devin-local/customizations>

Not run: Windsurf (Devin Desktop) is not installed on the computer this page was written on, a Mac.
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

Devin needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place. In a JSON file
on Windows, write each `\` of the path twice:
`C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

## 1. Add the server

```
devin mcp add --scope user sc-blackbox -- PROGRAM
```

`--scope user` makes the server available in all your projects. The entry goes into the file
`mcp_config.json`:

| System | File |
|---|---|
| macOS and Linux | `~/.config/devin/mcp_config.json` |
| Windows | `%APPDATA%\devin\mcp_config.json` |

This is what it holds then:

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

Without the program `devin`: open that file from the **Customize** page of the Agents
window, under **MCPs**, write the entry by hand and click refresh.

An older Windsurf keeps its servers in `~/.codeium/windsurf/mcp_config.json`, in the same
format.

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

## 2. See that it is connected

```
devin mcp get sc-blackbox
```

It shows the entry. In Devin Desktop, the **Customize** page of the Agents window lists
`sc-blackbox` under **MCPs**, with its switch on.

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

Devin's own folder for skills is `~/.config/devin/skills`; the documentation says that
`~/.agents/skills` is read as well. In a chat, `/sc-blackbox` calls the skill.

## Remove it again

```
devin mcp remove sc-blackbox
```

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.agents/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.agents/skills/sc-blackbox"`

Other agents that read `~/.agents/skills` lose the skill too.
