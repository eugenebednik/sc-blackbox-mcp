# SC Blackbox in Gemini CLI

How to add the SC Blackbox server and its skill to Gemini CLI, see that they are there, and
remove them again.

**Use this page only if you still have Gemini CLI.** Since 18 June 2026 Google offers it to
organizations with a Gemini Code Assist Standard or Enterprise licence or Code Assist for
GitHub, and to people who use a paid key of the Gemini API or Vertex AI. If you sign in with
a personal Google account, free or with Google AI Pro or Ultra, Google has moved you to
Antigravity: read [antigravity.md](https://blackbox.development.sc/agents/antigravity.md) instead.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-23:

- MCP servers: <https://geminicli.com/docs/tools/mcp-server/>
- Skills: <https://geminicli.com/docs/cli/skills/>
- Trusted folders: <https://geminicli.com/docs/cli/trusted-folders/>
- Context files: <https://geminicli.com/docs/cli/gemini-md/>
- Extensions: <https://geminicli.com/docs/extensions/reference/>
- Who can use Gemini CLI: <https://github.com/google-gemini/gemini-cli>

The commands `gemini mcp add` and `gemini mcp list`, the second in a folder that was not
trusted, were run on a Mac on 2026-12-23 with Gemini CLI 0.74.1, and `gemini skills list` found
the skill of step 3. Nothing else was: no conversation, and nothing on Windows. The rest
follows the documentation above.
Step 2 follows the source of Gemini CLI 0.74.1 where the documentation says something else.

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
gemini mcp add --scope user sc-blackbox "PROGRAM"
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

Gemini CLI starts a local server only in a folder that you trust.

1. Start `gemini` in the folder of your project. If it asks whether you trust the folder,
   choose **Trust folder**.
2. Type `/mcp`. It shows `sc-blackbox` as "Ready", with its tools. (Google's documentation
   shows `CONNECTED` there.)

If it did not ask and `sc-blackbox` is not ready, type `/permissions trust`, choose **Trust
this folder** and let Gemini CLI restart. Google's documentation also names a command
`gemini trust`; version 0.74.1 does not have it.

In a terminal, `gemini mcp list` shows `sc-blackbox` as "Connected" in a trusted folder. In
any other folder it shows "Disabled" and warns that the folder is untrusted: the server's
tools are missing there until you trust it.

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
entry together. Use either the steps above or the extension, not both. The one exception is
the entry for a real game, below.

```
gemini extensions install https://github.com/eugenebednik/sc-blackbox-mcp
```

Its entry starts the program by its short name, so `sc-blackbox-mcp` must be on your `PATH`.
The extension does not bring the program itself. To remove it:
`gemini extensions uninstall sc-blackbox`.

The extension's entry starts the program with no arguments. Do not edit it: an update writes
the extension's files again. For a real game, add an entry of your own with the same name by
step 1 above, and add `--live` to that entry. An entry in your `settings.json` wins over the
extension's, and the extension's skill stays.

The extension also gives Gemini CLI one short file in every session, in every project:
`gemini-extension.md`, the block from [agents-snippet.md](https://blackbox.development.sc/skill/references/agents-snippet.md) that says
when to use the server and what never to do. The repository's own `GEMINI.md` and
`AGENTS.md` are for people who work on the repository, and the extension does not load them.

This was not run. By its documentation, Gemini CLI needs `git` on your computer for it. It
installs the newest release of this repository, not the newest commit. The extension's file,
`gemini-extension.json`, was written from the reference named above and holds only the fields
that page describes.
