# SC Blackbox in Gemini CLI

How to add the SC Blackbox server and its skill to Gemini CLI, see that they are there, and
remove them again.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-18:

- MCP servers: <https://geminicli.com/docs/tools/mcp-server/>
- Skills: <https://geminicli.com/docs/cli/skills/>
- Context files: <https://geminicli.com/docs/cli/gemini-md/>
- Extensions: <https://geminicli.com/docs/extensions/reference/>

Not run: Gemini CLI is not installed on the computer this page was written on, a Mac.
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

Gemini CLI needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place.

## 1. Add the server

```
gemini mcp add --scope user sc-blackbox PROGRAM
```

`--scope user` makes the server available in all your projects. Without it, Gemini CLI adds
the server to the project in the current folder only. The entry goes into `settings.json` in
the folder `.gemini` of your home folder (`~/.gemini/settings.json`, on every system). This
is what it holds then:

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

```
gemini mcp list
```

`sc-blackbox` is in the list. Inside Gemini CLI, `/mcp` shows it as `CONNECTED`, with its
tools.

`gemini mcp list` tests a local server, and shows it as "Connected", only in a folder that
Gemini CLI trusts. In any other folder it shows it as "Disconnected", although nothing is
wrong. Then run the line again in a project folder you trust, or trust the folder you are in
with `gemini trust`. The documentation on MCP servers named above says so.

## 3. Add the skill

A skill is a folder of instructions that the agent reads when a task calls for it. This one
tells it how to build an app with the server. The program writes it:

```
sc-blackbox-mcp skill "$HOME/.gemini/skills"
```

It answers `Wrote the skill sc-blackbox to`, then the folder, then how many files are new.
The skill is now in `~/.gemini/skills/sc-blackbox`.

After you update the program, run the same line again: it says which files differ, and
changes nothing until you add `--replace`.

Inside Gemini CLI, `/skills reload` reads it and `/skills list` shows `sc-blackbox`. Gemini
CLI asks for your consent the first time it uses a skill.

## Remove it again

```
gemini mcp remove --scope user sc-blackbox
```

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.gemini/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.gemini/skills/sc-blackbox"`

## The same as an extension

This repository is also a Gemini CLI extension, which brings the skill and the server's
entry together. Use either the steps above or the extension, not both.

```
gemini extensions install https://github.com/eugenebednik/sc-blackbox-mcp
```

Its entry starts the program by its short name, so `sc-blackbox-mcp` must be on your `PATH`.
The extension does not bring the program itself. To remove it:
`gemini extensions uninstall sc-blackbox`.

The extension's entry starts the program with no arguments, and it cannot take `--live`: the
entry is in the extension's own files, which an update writes again. For a real game, remove
the extension, add the server by steps 1 to 3 above, and add `--live` to that entry.

The extension also gives Gemini CLI one short file in every session, in every project:
`gemini-extension.md`, the block from [agents-snippet.md](https://blackbox.development.sc/skill/references/agents-snippet.md) that says
when to use the server and what never to do. The repository's own `GEMINI.md` and
`AGENTS.md` are for people who work on the repository, and the extension does not load them.

That needs the repository to be public, which it was not when this page was written, so it
was not run. The extension's file, `gemini-extension.json`, was written from the reference
named above and holds only the fields that page describes.
