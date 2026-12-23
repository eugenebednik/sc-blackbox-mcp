# SC Blackbox in Goose

How to add the SC Blackbox server and its skill to goose, see that they are there, and
remove them again. goose calls an MCP server an extension.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-23:

- Extensions: <https://goose-docs.ai/docs/getting-started/using-extensions>
- Configuration files: <https://goose-docs.ai/docs/guides/config-files>
- Skills: <https://goose-docs.ai/docs/guides/context-engineering/using-skills>
- Project instructions: <https://goose-docs.ai/docs/guides/context-engineering/using-goosehints>

Not run: goose is not installed on the computer this page was written on, a Mac.
The steps follow the documentation above. Nothing on this page was tried on Windows.
The questions in step 1 are those in the source of goose 1.64.0: the documentation leaves
one out. The addresses under block.github.io/goose lead to goose-docs.ai now.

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

goose needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place.

## 1. Add the server

In a terminal:

```
goose configure
```

Answer its questions like this:

| Question | Answer |
|---|---|
| What would you like to configure? | `Add Extension` |
| What type of extension would you like to add? | `Command-line Extension` |
| What would you like to call this extension? | `sc-blackbox` |
| What command should be run? | `PROGRAM` |
| Please set the timeout for this tool (in secs): | `300` |
| Enter a description for this extension: | `Build and test apps for Star Citizen` |
| Would you like to add environment variables? | `No` |

If the path has a space in it, write it in double quotes:
`"C:\Users\First Last\.local\bin\sc-blackbox-mcp.exe"`. goose splits the answer at spaces
otherwise.

goose writes the entry into its `config.yaml`:

| System | File |
|---|---|
| macOS and Linux | `~/.config/goose/config.yaml` |
| Windows | `%APPDATA%\Block\goose\config\config.yaml` |

This is the entry, under `extensions`:

```yaml
extensions:
  sc-blackbox:
    name: sc-blackbox
    description: Build and test apps for Star Citizen
    cmd: PROGRAM
    args: []
    enabled: true
    type: stdio
    timeout: 300
```

In goose Desktop: open the sidebar, click **Extensions**, then **Add custom extension**.
Give `sc-blackbox` as the name, choose the type **Standard IO (STDIO)**, give `PROGRAM` as
the command, and click **Add Extension**. If your version also asks for an ID, give
`sc-blackbox` there too.

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

## 2. See that it is connected

In goose Desktop, `sc-blackbox` is in the list under **Extensions**, switched on. In the
terminal, start a session with `goose session` and ask: "Call sdk_overview from
sc-blackbox." The answer shows the tool call.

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

To see that goose found it, run this. `sc-blackbox` is in the list:

```
goose skills list
```

goose reads the skills when a session starts, so start a new one.

## Remove it again

Run `goose configure`, choose `Toggle Extensions` and switch `sc-blackbox` off: goose removes
only extensions that are off. Run `goose configure` again and choose `Remove Extension`.
In goose Desktop: under **Extensions**, click the settings button of `sc-blackbox` and
choose **Remove Extension**.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.agents/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.agents/skills/sc-blackbox"`

Other agents that read `~/.agents/skills` lose the skill too.
