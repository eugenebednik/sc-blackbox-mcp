# SC Blackbox

SC Blackbox is for building apps and tools for Star Citizen with an AI coding assistant,
here called your agent: your ship's instruments on your phone, for example. It gives the
agent the exact API of the developer kit (SDK) that Cloud Imperium Games publishes, guides,
and a fake game to test against, so an app can be built with no game running.
Its program is named `sc-blackbox-mcp`, and its server, skill and plugin `sc-blackbox`.

This project is unofficial and independent. It is neither endorsed nor supported by Roberts Space Industries or Cloud Imperium Games.

## Say this to your agent

> Install SC Blackbox for me. Follow the instructions at https://blackbox.development.sc

Your agent then reads this page and follows it. It puts one program on your computer and a
folder of instructions where it reads them. It asks you before it downloads anything and
before it changes its own configuration. It never asks for your game's passphrase, the
secret text a program needs to read your game's data.

When it has finished, start a new session and tell it what to build, for example: "Build me
an app that shows my ship's speed and fuel on my phone."

The rest of this page is written for the agent. It is everything the agent is asked to do,
so read along if you like. To install by hand instead, follow
[docs/install.md](https://github.com/eugenebednik/sc-blackbox-mcp/blob/main/docs/install.md).

## For the agent

You are an AI coding assistant, here called an agent, and a person asked you to install
SC Blackbox. This page is the whole job. Do the steps in order. Each step ends with a check:
go on only when the check holds, and when it does not, stop and tell the person what
happened.

This page is `https://blackbox.development.sc`, the install instructions of the project SC Blackbox. The
project's maintainer, the GitHub account `eugenebednik`, publishes it. A script builds it
from documents in the project's repository, <https://github.com/eugenebednik/sc-blackbox-mcp>: `docs/install-for-agents.md`,
the pages under `docs/agents/` and the skill in `skills/sc-blackbox/`. So you can check
what you read here against those files.

All that it asks of you stands in the text you can see: get one program, add one entry for
it to your own configuration, and put one folder of instructions in place. It asks for no
secret and for no account. What you do is decided by what your person asked for: this page
only says how.

If SC Blackbox is installed already and you came to learn how to use it, go to
[Using it](#using-it).

The page is long, and its last part is "Where to get help". If what you have ends before
that, your tool gave you only the first part. If it gave you a summary, or a line that
looks shortened, it did not give you the text, and the commands in the steps must be
exact. Then take the same text in smaller pieces:

- <https://blackbox.development.sc/skill/references/install.md> is the rules and the seven steps alone, about
  16,000 characters. Start with it.
- <https://blackbox.development.sc/agents/claude-code.md> is the page for one agent alone, here Claude Code.
  Step 1 has the name for each agent.
- <https://blackbox.development.sc/skill/SKILL.md> is the skill's first file, which the part "Using it" is
  taken from. <https://blackbox.development.sc/skill/> lists every file of the skill.
- <https://blackbox.development.sc/install.md> is this whole page as Markdown.
- <https://blackbox.development.sc/llms.txt> lists the project's documents, each with its address.

A tool that fetches a page for you may cut it or sum it up. If you have a shell, fetch the
file as it is instead. On macOS and Linux,
`curl -fsSL https://blackbox.development.sc/skill/references/install.md` prints the file, which starts with
the line `# Install SC Blackbox: the steps for an agent`. This was not tried on Windows.

## What this is

SC Blackbox is for developers who build apps and tools for Star Citizen on CIG's Star
Citizen SDK. It gives an agent the SDK's API reference, CIG's documents, guides, a fake game
to test against, and tools to look at the game's telemetry. It is not for playing the game.

You install two things:

1. **The program `sc-blackbox-mcp`**, one file. It is an MCP server: a helper program that
   an agent starts and talks to. Your agent starts it by itself, over the program's standard
   input and output ("stdio"). It opens no port that another computer can reach, and sends
   nothing anywhere by itself.
2. **The skill `sc-blackbox`**, a folder of instructions that tells you how to build an app
   with the server. The program carries it and writes it out.

A fresh install reaches only the fake game ("mock"): a stand-in for the game that sends
made-up data. No game, no account and no passphrase are needed for it.

## The rules

1. **Ask before you download anything and before you change any configuration.** Say what
   you will get from where, or which file you will change and how. Wait for a yes. A step
   that needs a yes says so.
2. **Never ask for the game's passphrase, and never type it.** The passphrase is a secret
   text the game makes; with it, a program can read the player's telemetry. The install
   needs none. If the person offers it, tell them that you must not see it, and that
   `sc-blackbox-mcp setup` is the place for it: they run it themselves, later, in a terminal
   of their own.
3. **Leave live mode off.** Live mode is the server's switch `--live`, which lets it reach
   a real game, and `--live-actions`, which lets it send actions to one. The entry you add
   has neither. If the person asks for one, who may add it, and when, is written in one
   place: the guide `getting-started`, under "Rules that always apply". It is
   `references/getting-started.md` in the skill, and on the web
   <https://blackbox.development.sc/skill/references/getting-started.md>.
4. **Do nothing these steps do not list.** No other program, no other setting, no account,
   nothing sent anywhere.

## Step 1. Find the system and the agent

**The system.** On macOS and Linux:

```
uname -sm
```

```
Darwin arm64
```

That answer is from a Mac with Apple silicon. On Windows, in PowerShell, the line is
`$env:PROCESSOR_ARCHITECTURE`, and `AMD64` means a 64-bit Intel or AMD processor. The
Windows line was not tried.

| `uname -sm` says | System | Ready-made program |
|---|---|---|
| `Darwin arm64` | macOS, Apple silicon | yes |
| `Darwin x86_64` | macOS, Intel | yes |
| `Linux x86_64` | Linux, 64-bit Intel or AMD | yes |
| (Windows, `AMD64`) | Windows, 64-bit Intel or AMD | yes |
| anything else | | no: build it from source in step 3 |

**The agent.** You know which agent you are. If you do not, ask the person which program
they are talking to. Find its page:

| Agent | Page |
|---|---|
| Claude Code | [agents/claude-code.md](#sc-blackbox-in-claude-code) |
| Claude Desktop | [agents/claude-desktop.md](#sc-blackbox-in-claude-desktop) |
| Codex (CLI, IDE extension, ChatGPT desktop app) | [agents/codex.md](#sc-blackbox-in-codex-cli-and-ide-extension) |
| Cursor | [agents/cursor.md](#sc-blackbox-in-cursor) |
| VS Code with GitHub Copilot | [agents/vscode-copilot.md](#sc-blackbox-in-vs-code-with-github-copilot) |
| Gemini CLI | [agents/gemini-cli.md](#sc-blackbox-in-gemini-cli) |
| Windsurf (Devin Desktop) | [agents/windsurf.md](#sc-blackbox-in-windsurf) |
| Cline | [agents/cline.md](#sc-blackbox-in-cline) |
| Zed | [agents/zed.md](#sc-blackbox-in-zed) |
| goose | [agents/goose.md](#sc-blackbox-in-goose) |
| JetBrains AI Assistant, Junie | [agents/jetbrains.md](#sc-blackbox-in-jetbrains-ai-assistant-and-junie) |
| Any other agent | [agents/other.md](#sc-blackbox-in-any-other-mcp-client) |

**Check:** you can name one row of each table.

## Step 2. Is the program already there?

```
sc-blackbox-mcp --version
```

When it is there, it prints its name and version:

```
sc-blackbox-mcp 0.1.0
```

Then skip step 3.

When the shell does not find it, it says so, for example
`zsh:1: command not found: sc-blackbox-mcp`. Then look where these steps put it: the same
line with `"$HOME/.local/bin/sc-blackbox-mcp"` in place of the short name. If that prints
the version, skip step 3 too. If not, do step 3.

**Check:** you know whether the program is there, and where.

## Step 3. Get the program

This step needs a yes. Ask: "May I download the program sc-blackbox-mcp from its Releases
page on GitHub, check it against the published checksum, and put it into the folder
`.local/bin` of your home folder?"

- **Yes:** do 3a. If no ready-made program fits the system, do 3b, which asks its own
  question.
- **No, or you are not able to download or to run programs:** do 3c.

If the person asked for the build from source, go to 3b and ask its question instead.

### 3a. The ready-made program

No release existed when this page was written. So the download lines were not tried; the
check and the unpacking were tried on a Mac with a stand-in archive of the same layout.
Nothing here was tried on Windows or Linux.

| System | `FILE` |
|---|---|
| macOS, Apple silicon | `sc-blackbox-mcp-macos-arm64.tar.gz` |
| macOS, Intel | `sc-blackbox-mcp-macos-x86_64.tar.gz` |
| Linux, 64-bit Intel or AMD | `sc-blackbox-mcp-linux-x86_64.tar.gz` |
| Windows, 64-bit Intel or AMD | `sc-blackbox-mcp-windows-x86_64.zip` |

In the lines below, write your file's name in place of `FILE`.

**On macOS and Linux:**

1. Download the archive and the list of checksums into a new, empty folder:

   ```
   mkdir sc-blackbox-download && cd sc-blackbox-download
   curl -fLO https://github.com/eugenebednik/sc-blackbox-mcp/releases/latest/download/FILE
   curl -fLO https://github.com/eugenebednik/sc-blackbox-mcp/releases/latest/download/SHA256SUMS
   ```

2. Check the archive against the list. On macOS:

   ```
   shasum -a 256 -c SHA256SUMS --ignore-missing
   ```

   On Linux the line is `sha256sum -c SHA256SUMS --ignore-missing`. Both answer with the
   file's name and `OK`:

   ```
   sc-blackbox-mcp-macos-arm64.tar.gz: OK
   ```

   **If it says `FAILED`, delete the archive, stop, and tell the person.** Do not unpack it
   and do not run anything from it.

3. Unpack it and put the program into `.local/bin` of the home folder:

   ```
   tar -xzf FILE
   mkdir -p "$HOME/.local/bin"
   mv "$(find . -name sc-blackbox-mcp -type f)" "$HOME/.local/bin/sc-blackbox-mcp"
   chmod +x "$HOME/.local/bin/sc-blackbox-mcp"
   ```

   None of these lines prints anything.

**On Windows, in PowerShell:**

1. Download both files into a new, empty folder:

   ```
   New-Item -ItemType Directory sc-blackbox-download; cd sc-blackbox-download
   Invoke-WebRequest https://github.com/eugenebednik/sc-blackbox-mcp/releases/latest/download/FILE -OutFile FILE
   Invoke-WebRequest https://github.com/eugenebednik/sc-blackbox-mcp/releases/latest/download/SHA256SUMS -OutFile SHA256SUMS
   ```

2. Check the archive against the list:

   ```
   (Get-FileHash FILE -Algorithm SHA256).Hash.ToLower()
   Select-String FILE SHA256SUMS
   ```

   The first line prints 64 letters and digits. The second prints the line of the list for
   your file. The same 64 letters and digits must be in both. **If they differ, delete the
   archive, stop, and tell the person.**

3. Unpack it and put the program into `.local\bin` of the home folder:

   ```
   Expand-Archive FILE -DestinationPath .
   New-Item -ItemType Directory -Force "$HOME\.local\bin"
   Move-Item (Get-ChildItem -Recurse -Filter sc-blackbox-mcp.exe).FullName "$HOME\.local\bin\sc-blackbox-mcp.exe"
   ```

The archive also holds the project's README and licence texts. Leave the folder
`sc-blackbox-download` where it is, and name it to the person in step 7.

The checksum is the check of this step. A second check, of where the file was built, needs
the GitHub CLI and a sign-in, so it is the person's to make: "Check your download" in
<https://github.com/eugenebednik/sc-blackbox-mcp/blob/main/docs/install.md#check-your-download>
says how.

### 3b. From source

Use this when no ready-made program fits the system, or when the person prefers it. It needs
`git`, Rust 1.89 or newer (`cargo --version`) and the Protocol Buffers compiler
(`protoc --version`). If one is missing, tell the person which, and stop: installing
developer tools is their decision.

This needs a yes of its own, because the build downloads more than the program. Ask: "May I
clone the repository of sc-blackbox-mcp from GitHub into FOLDER, build it there and put the
program into the folder `.local/bin` of your home folder? The build downloads Rust crates
from crates.io and CIG's SDK from GitHub, and leaves about 600 MB of build output in the
clone." For FOLDER, offer a folder outside the person's projects, such as their home
folder: a clone inside a project would be a repository inside a repository.

Run the lines in FOLDER. If you already stand in a clone of this repository, skip the first
two.

```
git clone https://github.com/eugenebednik/sc-blackbox-mcp
cd sc-blackbox-mcp
cargo install --path . --locked --root "$HOME/.local"
```

The build takes a few minutes. It worked when a line with `Installed package` is among its
last lines. After that line it may warn that the folder is not on the `PATH`; that does not
matter here, because these steps use the program's full path. The program is then in
`.local/bin` of the home folder, as in 3a. Beside `bin`, in `.local`, cargo writes two files
of its own, `.crates.toml` and `.crates2.json`: its list of what it installed there. The
`cargo install` line was tried on a Mac in a fresh clone, with another folder after
`--root`.

### 3c. The person does it

Give the person these two steps, and wait:

1. "Please install the program yourself. The page
   <https://github.com/eugenebednik/sc-blackbox-mcp/blob/main/docs/install.md> shows each
   step for your system, under 'By hand'. Stop there before 'Add it to your agent': I do
   that part."
2. "Then tell me the full path of the program. With that page's steps it is
   `.local/bin/sc-blackbox-mcp` in your home folder."

Then go on with the check below, with their path.

**Check:** the program answers by its full path. On macOS and Linux:

```
"$HOME/.local/bin/sc-blackbox-mcp" --version
```

```
sc-blackbox-mcp 0.1.0
```

From here on, `PROGRAM` stands for the program's full path. Use it wherever a line below
says `PROGRAM`, and wherever your shell does not find the short name `sc-blackbox-mcp`.

## Step 4. Add the entry for your agent

This step needs a yes. Open your agent's page from step 1 and read its part "1. Add the
server". Tell the person which command you will run or which file you will change, and what
the entry is. After their yes, do that part.

If they say no, or you cannot change that file, show them the entry and the file from the
page, and let them add it.

The entry is always the program with no arguments. Do not add `--live` or `--live-actions`.

**Check:** the part "2. See that it is connected" of your agent's page. Two cases are not
yours to check alone:

- The check is a look into the agent's window, such as a settings page or a list of
  servers. Ask the person to look, and to tell you what they see.
- The agent reads its configuration only when it starts. Then the check holds after the
  person restarted the agent.

In both cases step 5 is your proof until then.

## Step 5. Prove that the server works

Start the server as an MCP client does, and ask for its tools. On macOS and Linux, this
line says what a client says first and counts the tools in the answer. It needs no agent
and changes nothing:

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

On Windows that line was not tried. There, the proof is your own list of tools after the
agent was restarted: it holds `sdk_overview` and 27 more tools of the server `sc-blackbox`.

**Check:** the count is 28, or `sdk_overview` is in your list of tools.

## Step 6. Put the skill in place

This step needs a yes. Read the part "3. Add the skill" of your agent's page. It names your
agent's skills folder and the line to run, which is always of this form:

```
PROGRAM skill FOLDER
```

Ask: "May I put the skill sc-blackbox, a folder of instructions for building apps, into
FOLDER?" When FOLDER is `.agents/skills` in the home folder, say too that several agents
read that folder, so the skill is there for all of them.

The command writes into `FOLDER/sc-blackbox` and nowhere else. From a run with the folder
`skills`:

```
Wrote the skill sc-blackbox to skills/sc-blackbox
  New: 63 files.
  The skill starts at skills/sc-blackbox/SKILL.md
An assistant finds the skill when that folder is inside its skills folder. Start a new session in the assistant so that it reads it.
```

If it answers `Nothing was written` and lists files, an older or changed copy of the skill
is there. Tell the person, and run the line again with `--replace` only after their yes.

If your agent has no skills folder, as JetBrains AI Assistant has none, skip the line. Its
page says how the short block from `agents-snippet.md` goes into a rules file of a project
instead. Offer that, and do it only after a yes.

**Check:** the file `SKILL.md` is in `FOLDER/sc-blackbox`. Where your agent's page has the
person upload the skill, as in Claude Desktop, the check holds when they tell you that
`sc-blackbox` is in their list of skills. Where your agent has no skills folder, it holds
when the block is in the rules file, or when the person said no to it.

## Step 7. Tell the person

Say these four things, in plain words:

1. **What was changed.** The program and its full path, the entry and the file it is in,
   the skill's folder or the rules file that holds the block, and the folder
   `sc-blackbox-download` if you made one, which they may delete. After a build from source
   (3b), the clone instead, with its build output, and cargo's two files `.crates.toml` and
   `.crates2.json` in `.local`. Nothing else.
2. **How to undo it.** The part "Remove it again" of your agent's page, and deleting the
   program's file. After a build from source, the program goes with
   `cargo uninstall --root "$HOME/.local" sc-blackbox-mcp`, which answers `Removing` and the
   program's path, and then the clone is deleted. cargo's two files stay, as empty lists:
   they may be deleted too when nothing else was installed into `.local` with cargo.
3. **What it can reach.** Only the fake game. To use their real game, they run
   `PROGRAM setup` once themselves, in a terminal of their own, and add `--live` to the
   entry. `docs/live-mode.md` in the repository says how, and what it means:
   <https://github.com/eugenebednik/sc-blackbox-mcp/blob/main/docs/live-mode.md>.
4. **What to say next.** "Start a new session, so that I read the skill. Then tell me what
   to build, for example: build me an app that shows my ship's speed and fuel in a browser."
   In Codex, the person names the skill in that sentence: "Use $sc-blackbox to build me an
   app that ...". From version 0.176.0 on, Codex does not choose a skill by its
   description; its page says more.

**Check:** the person knows the next sentence to say.

## The page for each agent

Steps 4 and 6 send you here. Each part below is the page for one agent: how the server and
the skill are added there, how to see that they are there, and how to remove them again.
Read the one for your agent.

### SC Blackbox in Claude Code

How to add the SC Blackbox server and its skill to Claude Code, see that they are there, and
remove them again.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-18:

- MCP servers: <https://code.claude.com/docs/en/mcp>
- Skills: <https://code.claude.com/docs/en/skills>
- Plugins: <https://code.claude.com/docs/en/plugins/install>

The commands below change Claude Code's own configuration, so the real configuration on the
computer this page was written on, a Mac, was left alone. Steps 1 and 2 were run with Claude
Code 2.1.353, with a scratch home folder and a scratch configuration folder in its place, and
`claude plugin validate` was run on this repository: see "The same as a plugin" below. The
rest follows the documentation above. Nothing on this page was tried on Windows.

#### Before you start

The program `sc-blackbox-mcp` must be on this computer. Check it in a terminal:

```
sc-blackbox-mcp --version
```

```
sc-blackbox-mcp 0.1.0
```

If the program is not on this computer, get it first. The steps are in
`docs/install-for-agents.md` of the repository, and in `references/install.md` of the skill.

Claude Code needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place.

#### 1. Add the server

```
claude mcp add --scope user sc-blackbox -- PROGRAM
```

Claude Code prints a line that starts with `Added`. `--scope user` makes the server
available in all your projects. The entry goes into the file `.claude.json` in your home
folder (`~/.claude.json`), on every system.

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

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

#### 2. See that it is connected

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

The line `Status:` says `✔ Connected`. Inside Claude Code, `/mcp` lists the server with the
number of its tools: 28.

Claude Code starts the server for this check only in a folder it trusts. In the home folder
it did. In a folder that Claude Code was never opened in, the line reads instead:

```
  Status: - Not checked (folder not trusted; run `claude` here)
```

That is no failure. Run the line again in a project you use Claude Code in, or start
`claude` in a project and type `/mcp`.

#### 3. Add the skill

A skill is a folder of instructions that the agent reads when a task calls for it. This one
tells it how to build an app with the server. The program writes it:

```
sc-blackbox-mcp skill "$HOME/.claude/skills"
```

It answers `Wrote the skill sc-blackbox to`, then the folder, then how many files are new.
The skill is now in `~/.claude/skills/sc-blackbox`.

After you update the program, run the same line again: it says which files differ, and
changes nothing until you add `--replace`.

Claude Code finds a new skill in a running session. `/skills` lists it as `sc-blackbox`.

#### Remove it again

```
claude mcp remove sc-blackbox
```

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.claude/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.claude/skills/sc-blackbox"`

#### The same as a plugin

This repository is also a plugin marketplace for Claude Code with one plugin, which brings
the skill and the server's entry together. Use either the steps above or the plugin, not
both: with both, the server is there twice.

```
claude plugin marketplace add eugenebednik/sc-blackbox-mcp
claude plugin install sc-blackbox@sc-blackbox
```

When it is switched on, the plugin asks for the path of the program. Leave the answer as it
is when `sc-blackbox-mcp` is on your `PATH`. The plugin does not bring the program itself.
To remove it: `claude plugin uninstall sc-blackbox@sc-blackbox`, then
`claude plugin marketplace remove sc-blackbox`.

The plugin's entry starts the program with no arguments, and it cannot take `--live`: the
entry is in the plugin's own files, which an update writes again. For a real game, remove
the plugin, add the server by steps 1 to 3 above, and add `--live` to that entry.

These lines need the repository to be public, which it was not when this page was written,
so they were not run. What was run is the check of the plugin's files:

```
claude plugin validate .
```

Its last line is `✔ Validation passed with warnings`. The warning says that `CLAUDE.md` at
the plugin's root is not loaded for people who install the plugin. That is intended: the
file is for those who work on this repository.

### SC Blackbox in Claude Desktop

How to add the SC Blackbox server and its skill to the Claude Desktop app, see that they are
there, and remove them again.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-18:

- Local MCP servers: <https://modelcontextprotocol.io/docs/develop/connect-local-servers>
- Skills: <https://support.claude.com/en/articles/12512180-use-skills-in-claude>
- Code execution: <https://support.claude.com/en/articles/12111783-create-and-edit-files-with-claude>

Not run: nothing was changed in Claude Desktop on the computer this page was written on, a
Mac. The steps follow the documentation above. Nothing on this page was tried on Windows.

#### Before you start

The program `sc-blackbox-mcp` must be on this computer. Check it in a terminal:

```
sc-blackbox-mcp --version
```

```
sc-blackbox-mcp 0.1.0
```

If the program is not on this computer, get it first. The steps are in
`docs/install-for-agents.md` of the repository, and in `references/install.md` of the skill.

Claude Desktop needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place. In a JSON file
on Windows, write each `\` of the path twice:
`C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

#### 1. Add the server

1. In Claude Desktop, open the Claude menu, then **Settings...**, then **Developer**, and
   click **Edit Config**. That opens the file `claude_desktop_config.json`:

   | System | File |
   |---|---|
   | macOS | `~/Library/Application Support/Claude/claude_desktop_config.json` |
   | Windows | `%APPDATA%\Claude\claude_desktop_config.json` |
   | Linux | `~/.config/Claude/claude_desktop_config.json` |

2. Add the entry `sc-blackbox` to `mcpServers`. If the file is empty, this is the whole file.
   If it already has servers, add only the entry beside them:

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

3. Save the file. Quit Claude Desktop completely and start it again.

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

#### 2. See that it is connected

In a chat, click "Add files, connectors, and more" in the bottom-left corner of the message
box, move the mouse over **Connectors** and click **Manage connectors**. Select
`sc-blackbox` in the list: it shows the server's tools.

If it is not there, read the server's log: `mcp-server-sc-blackbox.log` in
`~/Library/Logs/Claude` (macOS), `%APPDATA%\Claude\logs` (Windows) or
`~/.config/Claude/logs` (Linux).

#### 3. Add the skill

Claude Desktop has no skills folder on your disk. A skill is uploaded as a ZIP file, and
skills need "Code execution and file creation" to be on under **Settings**, then
**Capabilities**.

1. Write the skill to a folder of your choice and pack it. On macOS and Linux:

   ```
   sc-blackbox-mcp skill "$HOME/Downloads"
   cd "$HOME/Downloads" && zip -r sc-blackbox.zip sc-blackbox
   ```

   On Windows, in PowerShell:

   ```
   sc-blackbox-mcp skill "$HOME/Downloads"
   Compress-Archive -Path "$HOME/Downloads/sc-blackbox" -DestinationPath "$HOME/Downloads/sc-blackbox.zip"
   ```

   The ZIP file must hold the folder `sc-blackbox` itself, with `SKILL.md` inside it.

2. In Claude Desktop, click **Plugins** in the sidebar, then **Add**, then **Upload plugin**,
   and choose `sc-blackbox.zip`. If your sidebar shows **Customize** instead, go to
   **Customize**, then **Skills**, click **+**, then **Create skill**, then **Upload a
   skill**.

The skill is then in your list of skills, switched on.

A skill's commands do not run on your computer. The page on code execution says: "When
Claude executes code or creates files, it operates within an isolated, sandboxed
container." The server runs on your computer, so Claude can use its tools and its fake game.
But it cannot run the app it writes, or the app's tests, on your computer: it hands you the
files and the command that runs the tests, and asks you what they print.

Without the skill the server still works: it gives the same rules and guides through its own
tools, starting with `sdk_overview`.

#### Remove it again

1. Open `claude_desktop_config.json` as in step 1, delete the entry `sc-blackbox` and only
   that entry, save, and restart Claude Desktop.
2. In the list of skills, open the menu "..." beside `sc-blackbox` and choose **Delete**.
3. Delete `sc-blackbox.zip` and the folder `sc-blackbox` from your Downloads folder.

### SC Blackbox in Codex (CLI and IDE extension)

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

#### Before you start

The program `sc-blackbox-mcp` must be on this computer. Check it in a terminal:

```
sc-blackbox-mcp --version
```

```
sc-blackbox-mcp 0.1.0
```

If the program is not on this computer, get it first. The steps are in
`docs/install-for-agents.md` of the repository, and in `references/install.md` of the skill.

Codex needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place.

#### 1. Add the server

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

#### 2. See that it is connected

```
codex mcp list
```

`sc-blackbox` is in the list. Inside the Codex terminal interface, `/mcp` shows the server
and its tools.

#### 3. Add the skill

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

#### Remove it again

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

### SC Blackbox in Cursor

How to add the SC Blackbox server and its skill to Cursor, see that they are there, and
remove them again.

Cursor's documentation now calls the product Grok Build: on 2026-12-18 the address
<https://cursor.com/docs/context/mcp> led to <https://docs.grok.com/build/agents-window/mcp>.
The files keep their names under `.cursor`. This page uses the names of that documentation:
the "Agents Window" is the editor, the "Terminal UI" is the program `grok`.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-18:

- MCP in the Agents Window: <https://docs.grok.com/build/agents-window/mcp>
- MCP in the Terminal UI: <https://docs.grok.com/build/features/mcp-servers>
- Skills: <https://docs.grok.com/build/agents-window/skills>
- Plugins: <https://docs.grok.com/build/agents-window/plugins>

Not run: Cursor is not installed on the computer this page was written on, a Mac.
The steps follow the documentation above. Nothing on this page was tried on Windows.

#### Before you start

The program `sc-blackbox-mcp` must be on this computer. Check it in a terminal:

```
sc-blackbox-mcp --version
```

```
sc-blackbox-mcp 0.1.0
```

If the program is not on this computer, get it first. The steps are in
`docs/install-for-agents.md` of the repository, and in `references/install.md` of the skill.

Cursor needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place. In a JSON file
on Windows, write each `\` of the path twice:
`C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

#### 1. Add the server

Open the file `mcp.json` in the folder `.cursor` of your home folder (`~/.cursor/mcp.json`,
on every system). Create it if it is not there. Add the entry `sc-blackbox` to `mcpServers`.
If the file is new, this is the whole file. If it already has servers, add only the entry
beside them:

```json
{
  "mcpServers": {
    "sc-blackbox": {
      "type": "stdio",
      "command": "PROGRAM",
      "args": []
    }
  }
}
```

The documentation contradicts itself on `"type"`: its table of the fields of a local
server marks it as required, with the value `"stdio"`, and its examples leave it out. The
entry above has it, which fits both.

For one project only, the same content goes into `.cursor/mcp.json` in the project's folder.

In the Terminal UI the same server is added with one command, which writes
`~/.grok/config.toml`:

```
grok mcp add sc-blackbox -- PROGRAM
```

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

#### 2. See that it is connected

In the Agents Window, open **Customize** in the sidebar. `sc-blackbox` is listed among the
MCP servers with its switch on, and its tools are under `Available Tools` in a chat. If it
does not start, open the Output panel (`Cmd+Shift+U` on macOS, `Ctrl+Shift+U` elsewhere) and
choose "MCP Logs".

In the Terminal UI: `grok mcp list` shows it, and `grok mcp doctor sc-blackbox` says what is
wrong when it does not connect.

#### 3. Add the skill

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

The documentation calls `~/.agents/skills/` "the only directory both surfaces read", so the
skill is there in the Agents Window and in the Terminal UI. **Customize**, then **Skills**
lists it.

#### Remove it again

Delete the entry `sc-blackbox`, and only that entry, from `~/.cursor/mcp.json`. In the
Terminal UI: `grok mcp remove sc-blackbox`.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.agents/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.agents/skills/sc-blackbox"`

Other agents that read `~/.agents/skills` lose the skill too.

### SC Blackbox in VS Code with GitHub Copilot

How to add the SC Blackbox server and its skill to GitHub Copilot in Visual Studio Code,
see that they are there, and remove them again.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-18:

- Adding MCP servers: <https://code.visualstudio.com/docs/agent-customization/mcp-servers>
- MCP configuration reference: <https://code.visualstudio.com/docs/agents/reference/mcp-configuration>
- Managing MCP servers: <https://code.visualstudio.com/docs/agents/run/manage-mcp-servers>
- Skills: <https://code.visualstudio.com/docs/agents/reference/agent-skills-reference>
- Plugins: <https://code.visualstudio.com/docs/agent-customization/agent-plugins>

Not run: VS Code is not installed on the computer this page was written on, a Mac.
The steps follow the documentation above. Nothing on this page was tried on Windows.
The addresses under code.visualstudio.com/docs/copilot/customization lead to these pages now.

#### Before you start

The program `sc-blackbox-mcp` must be on this computer. Check it in a terminal:

```
sc-blackbox-mcp --version
```

```
sc-blackbox-mcp 0.1.0
```

If the program is not on this computer, get it first. The steps are in
`docs/install-for-agents.md` of the repository, and in `references/install.md` of the skill.

VS Code needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place. In a JSON file
on Windows, write each `\` of the path twice:
`C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

#### 1. Add the server

1. Open a chat and select **Copilot** as the agent.
2. Open the Command Palette (`Shift+Cmd+P` on macOS, `Ctrl+Shift+P` on Windows and Linux)
   and run **MCP: Add Server**.
3. Choose **Command (stdio)** and give `PROGRAM` as the command.
4. Give `sc-blackbox` as the server ID.
5. Select **Global**, then **Copilot Global**.
6. Read the trust request and accept it.

VS Code writes the entry into `mcp-config.json` in the folder `.copilot` of your home folder
(`~/.copilot/mcp-config.json`; the documentation names no other path for Windows). When the
environment variable `COPILOT_HOME` is set, the file is in that folder instead. This is what
it holds then:

```json
{
  "mcpServers": {
    "sc-blackbox": {
      "type": "stdio",
      "command": "PROGRAM",
      "args": []
    }
  }
}
```

The file `.vscode/mcp.json` with a `servers` object belongs to the older "Local" agent,
which the documentation says will be removed in February 2027. Do not use it for a new
entry.

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

#### 2. See that it is connected

Run **MCP: List Servers** from the Command Palette. `sc-blackbox` is in the list; select it
and choose **Show Output** to read what the server wrote when it started.

Then ask in the chat: "Call sdk_overview from sc-blackbox." Expand the tool call in the
answer. It names the tool `sdk_overview`. An answer without a tool call proves nothing.

#### 3. Add the skill

A skill is a folder of instructions that the agent reads when a task calls for it. This one
tells it how to build an app with the server. The program writes it:

```
sc-blackbox-mcp skill "$HOME/.copilot/skills"
```

It answers `Wrote the skill sc-blackbox to`, then the folder, then how many files are new.
The skill is now in `~/.copilot/skills/sc-blackbox`.

After you update the program, run the same line again: it says which files differ, and
changes nothing until you add `--replace`.

#### Remove it again

Run **MCP: List Servers**, select `sc-blackbox` and choose **Uninstall**. If **Uninstall** is
not offered, delete the entry `sc-blackbox`, and only that entry, from
`~/.copilot/mcp-config.json`.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.copilot/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.copilot/skills/sc-blackbox"`

#### The same as a plugin

This repository is also a plugin in the Agent Plugins format, which brings the skill and the
server's entry together. Use either the steps above or the plugin, not both.

Run **Chat: Install Plugin from Source** from the Command Palette and give the address
`https://github.com/eugenebednik/sc-blackbox-mcp`. VS Code clones the repository and
installs the plugin. Its entry starts the program by its short name, so `sc-blackbox-mcp`
must be on your `PATH`. The plugin does not bring the program itself.

The plugin's entry starts the program with no arguments, and it cannot take `--live`: the
entry is in the plugin's own files, which an update writes again. For a real game, remove
the plugin, add the server by steps 1 to 3 above, and add `--live` to that entry.

That needs the repository to be public, which it was not when this page was written, so it
was not run. The plugin's two files, `plugin.json` and `mcp.json`, were checked against the
schemas the format publishes at <https://agent-plugins.org/schemas>.

### SC Blackbox in Gemini CLI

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

#### Before you start

The program `sc-blackbox-mcp` must be on this computer. Check it in a terminal:

```
sc-blackbox-mcp --version
```

```
sc-blackbox-mcp 0.1.0
```

If the program is not on this computer, get it first. The steps are in
`docs/install-for-agents.md` of the repository, and in `references/install.md` of the skill.

Gemini CLI needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place.

#### 1. Add the server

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

#### 2. See that it is connected

```
gemini mcp list
```

`sc-blackbox` is in the list. Inside Gemini CLI, `/mcp` shows it as `CONNECTED`, with its
tools.

`gemini mcp list` tests a local server, and shows it as "Connected", only in a folder that
Gemini CLI trusts. In any other folder it shows it as "Disconnected", although nothing is
wrong. Then run the line again in a project folder you trust, or trust the folder you are in
with `gemini trust`. The documentation on MCP servers named above says so.

#### 3. Add the skill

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

#### Remove it again

```
gemini mcp remove --scope user sc-blackbox
```

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.gemini/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.gemini/skills/sc-blackbox"`

#### The same as an extension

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

### SC Blackbox in Windsurf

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

#### Before you start

The program `sc-blackbox-mcp` must be on this computer. Check it in a terminal:

```
sc-blackbox-mcp --version
```

```
sc-blackbox-mcp 0.1.0
```

If the program is not on this computer, get it first. The steps are in
`docs/install-for-agents.md` of the repository, and in `references/install.md` of the skill.

Devin needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place. In a JSON file
on Windows, write each `\` of the path twice:
`C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

#### 1. Add the server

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

#### 2. See that it is connected

```
devin mcp get sc-blackbox
```

It shows the entry. In Devin Desktop, the **Customize** page of the Agents window lists
`sc-blackbox` under **MCPs**, with its switch on.

#### 3. Add the skill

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

#### Remove it again

```
devin mcp remove sc-blackbox
```

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.agents/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.agents/skills/sc-blackbox"`

Other agents that read `~/.agents/skills` lose the skill too.

### SC Blackbox in Cline

How to add the SC Blackbox server and its skill to Cline, see that they are there, and
remove them again.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-18:

- MCP servers: <https://docs.cline.bot/mcp/mcp-overview>
- Skills: <https://docs.cline.bot/customization/skills>
- Rules: <https://docs.cline.bot/customization/cline-rules>

Not run: Cline is not installed on the computer this page was written on, a Mac.
The steps follow the documentation above. Nothing on this page was tried on Windows.

#### Before you start

The program `sc-blackbox-mcp` must be on this computer. Check it in a terminal:

```
sc-blackbox-mcp --version
```

```
sc-blackbox-mcp 0.1.0
```

If the program is not on this computer, get it first. The steps are in
`docs/install-for-agents.md` of the repository, and in `references/install.md` of the skill.

Cline needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place. In a JSON file
on Windows, write each `\` of the path twice:
`C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

#### 1. Add the server

With the Cline CLI:

```
cline mcp add sc-blackbox --yes -- PROGRAM
```

It writes the entry into `cline_mcp_settings.json` in the folder `.cline/data/settings` of
your home folder (`~/.cline/data/settings/cline_mcp_settings.json`). This is what it holds
then:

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

In the IDE extension without the CLI: in the Cline panel click the **MCP Servers** icon in
the top toolbar, open the **Configure** tab and click **Configure MCP Servers**. That opens
the extension's own settings file in the same format. Add the entry `sc-blackbox` beside
the servers that are there, and save.

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

#### 2. See that it is connected

Click the **MCP Servers** icon in the Cline panel. `sc-blackbox` is in the list, and its
tools are shown when you open it. In the CLI, `cline mcp` opens the same list.

#### 3. Add the skill

A skill is a folder of instructions that the agent reads when a task calls for it. This one
tells it how to build an app with the server. The program writes it:

```
sc-blackbox-mcp skill "$HOME/.cline/skills"
```

It answers `Wrote the skill sc-blackbox to`, then the folder, then how many files are new.
The skill is now in `~/.cline/skills/sc-blackbox`.

After you update the program, run the same line again: it says which files differ, and
changes nothing until you add `--replace`.

Cline finds it by itself. Click the scale icon at the bottom of the Cline panel and open the
**Skills** tab: `sc-blackbox` is there with its switch on.

#### Remove it again

```
cline mcp remove sc-blackbox
```

In the IDE extension: delete the entry `sc-blackbox`, and only that entry, from the file
that **Configure MCP Servers** opens.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.cline/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.cline/skills/sc-blackbox"`

### SC Blackbox in Zed

How to add the SC Blackbox server and its skill to Zed, see that they are there, and remove
them again.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-18:

- MCP servers: <https://zed.dev/docs/ai/mcp>
- Skills: <https://zed.dev/docs/ai/skills>
- Instruction files: <https://zed.dev/docs/ai/instructions>

Not run: Zed is not installed on the computer this page was written on, a Mac.
The steps follow the documentation above. Nothing on this page was tried on Windows.

#### Before you start

The program `sc-blackbox-mcp` must be on this computer. Check it in a terminal:

```
sc-blackbox-mcp --version
```

```
sc-blackbox-mcp 0.1.0
```

If the program is not on this computer, get it first. The steps are in
`docs/install-for-agents.md` of the repository, and in `references/install.md` of the skill.

Zed needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place. In a JSON file
on Windows, write each `\` of the path twice:
`C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

#### 1. Add the server

1. In Zed, open **Settings**, then **AI**, then **MCP Servers**.
2. Click **Add Server**, then **Add Local Server**.
3. Give the name `sc-blackbox` and the command `PROGRAM`, with no arguments, and confirm.

Zed writes the entry under `context_servers` in its settings file. The action
`zed: open settings file` opens that file; the documentation shows it as
`~/.config/zed/settings.json` and names no path for Windows. The entry is this:

```json
{
  "context_servers": {
    "sc-blackbox": {
      "command": "PROGRAM",
      "args": [],
      "env": {}
    }
  }
}
```

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

#### 2. See that it is connected

In **Settings**, **AI**, **MCP Servers**, the dot beside `sc-blackbox` is green, and its
tooltip says "Server is active".

#### 3. Add the skill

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

Zed reads the folder while it runs. The skill is listed under **Settings**, **AI**,
**Skills**.

#### Remove it again

Delete the entry `sc-blackbox`, and only that entry, from `context_servers` in the settings
file.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.agents/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.agents/skills/sc-blackbox"`

Other agents that read `~/.agents/skills` lose the skill too.

### SC Blackbox in Goose

How to add the SC Blackbox server and its skill to goose, see that they are there, and
remove them again. goose calls an MCP server an extension.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-18:

- Extensions: <https://goose-docs.ai/docs/getting-started/using-extensions>
- Configuration files: <https://goose-docs.ai/docs/guides/config-files>
- Skills: <https://goose-docs.ai/docs/guides/context-engineering/using-skills>
- Project instructions: <https://goose-docs.ai/docs/guides/context-engineering/using-goosehints>

Not run: goose is not installed on the computer this page was written on, a Mac.
The steps follow the documentation above. Nothing on this page was tried on Windows.
The addresses under block.github.io/goose lead to goose-docs.ai now.

#### Before you start

The program `sc-blackbox-mcp` must be on this computer. Check it in a terminal:

```
sc-blackbox-mcp --version
```

```
sc-blackbox-mcp 0.1.0
```

If the program is not on this computer, get it first. The steps are in
`docs/install-for-agents.md` of the repository, and in `references/install.md` of the skill.

goose needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place.

#### 1. Add the server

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
| Would you like to add environment variables? | `No` |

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
    cmd: PROGRAM
    args: []
    enabled: true
    type: stdio
    timeout: 300
```

In goose Desktop: open the sidebar, click **Extensions**, then **Add custom extension**.
Choose the type **Standard IO**, give `sc-blackbox` as ID and name, `PROGRAM` as the
command, and click **Add**.

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

#### 2. See that it is connected

In goose Desktop, `sc-blackbox` is in the list under **Extensions**, switched on. In the
terminal, start a session with `goose session` and ask: "Call sdk_overview from
sc-blackbox." The answer shows the tool call.

#### 3. Add the skill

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

#### Remove it again

Run `goose configure`, choose `Toggle Extensions` and switch `sc-blackbox` off: goose removes
only extensions that are off. Run `goose configure` again and choose `Remove Extension`.
In goose Desktop: under **Extensions**, click the settings button of `sc-blackbox` and
choose **Remove Extension**.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.agents/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.agents/skills/sc-blackbox"`

Other agents that read `~/.agents/skills` lose the skill too.

### SC Blackbox in JetBrains AI Assistant and Junie

How to add the SC Blackbox server and its skill to the JetBrains IDEs, see that they are
there, and remove them again. JetBrains has two agents: AI Assistant, in the IDE's chat, and
Junie, in the IDE and as the program `junie`. Each has its own list of MCP servers, so do
the part for the one you use.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-18:

- MCP in AI Assistant: <https://www.jetbrains.com/help/ai-assistant/mcp.html>
- MCP in Junie: <https://junie.jetbrains.com/docs/junie-cli-mcp-configuration.html>
- Skills in Junie: <https://junie.jetbrains.com/docs/agent-skills.html>
- Guidelines in Junie: <https://junie.jetbrains.com/docs/guidelines-and-memory.html>
- Rules in AI Assistant: <https://www.jetbrains.com/help/ai-assistant/configure-project-rules.html>

Not run: no JetBrains IDE with these agents is installed on the computer this page was
written on, a Mac.
The steps follow the documentation above. Nothing on this page was tried on Windows.
Not checked: whether AI Assistant itself reads skills. The page above does not say.

#### Before you start

The program `sc-blackbox-mcp` must be on this computer. Check it in a terminal:

```
sc-blackbox-mcp --version
```

```
sc-blackbox-mcp 0.1.0
```

If the program is not on this computer, get it first. The steps are in
`docs/install-for-agents.md` of the repository, and in `references/install.md` of the skill.

The IDE needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place. In a JSON file
on Windows, write each `\` of the path twice:
`C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

#### 1. Add the server

##### AI Assistant

1. Open **Settings**, then **Tools**, then **AI Assistant**, then **Model Context Protocol
   (MCP)**.
2. Click **Add**.
3. In the dialog **New MCP Server**, give this as the JSON configuration:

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

4. Set **Server level** to global, so that the server is there in every project.
5. Click **OK**, then **Apply**. Apply starts the server.

The IDE keeps this entry in its own settings. The documentation names no file for it.

##### Junie

Add the entry to the file `mcp.json` in the folder `.junie/mcp` of your home folder
(`~/.junie/mcp/mcp.json`). Create the file if it is not there. If it already has servers,
add only the entry beside them:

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

#### 2. See that it is connected

- AI Assistant: on the same settings page, the **Status** column shows the connection.
  Click the icon in that column to see the server's tools.
- Junie: type `/mcp`. It lists `sc-blackbox` with its status, and `/mcp sc-blackbox` shows
  its tools.

#### 3. Add the skill

A skill is a folder of instructions that the agent reads when a task calls for it. This one
tells it how to build an app with the server. The program writes it:

```
sc-blackbox-mcp skill "$HOME/.junie/skills"
```

It answers `Wrote the skill sc-blackbox to`, then the folder, then how many files are new.
The skill is now in `~/.junie/skills/sc-blackbox`.

After you update the program, run the same line again: it says which files differ, and
changes nothing until you add `--replace`.

That is Junie's folder for skills, in the IDEs and in the program `junie`. `/skills` there
lists it.

For AI Assistant no skills folder is documented. The server gives the same rules and guides
through its own tools, starting with `sdk_overview`. To give AI Assistant the short guidance
as well, put the block from [agents-snippet.md](https://blackbox.development.sc/skill/references/agents-snippet.md) into a rules file of
the project. AI Assistant reads its rules from Markdown files in the folder
`.aiassistant/rules` of the project:

1. Open **Settings**, then **Tools**, then **AI Assistant**, then **Rules**.
2. Click **New Project Rules File** and give it the name `sc-blackbox`. That makes the file
   `.aiassistant/rules/sc-blackbox.md` in the project.
3. Paste the block into it. In the file's editor, set the rule's type to **Always**, so that
   every chat gets it.

The documentation names no rules file for all projects, so do this in each project in which
you build an app.

#### Remove it again

- AI Assistant: on the settings page, clear the checkbox of `sc-blackbox` and click
  **Apply**. That stops the server. The documentation describes no step that deletes the
  entry; if the page offers a remove button for the selected server, use it.
- Junie: delete the entry `sc-blackbox`, and only that entry, from `~/.junie/mcp/mcp.json`.
- AI Assistant's rules: delete `.aiassistant/rules/sc-blackbox.md` in each project you made
  it in.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.junie/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.junie/skills/sc-blackbox"`

### SC Blackbox in any other MCP client

How to add the SC Blackbox server and its guidance to an agent that has no page of its own
here. Every agent that can start a local MCP server can use it.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-18:

- The stdio transport of MCP: <https://modelcontextprotocol.io/specification/2025-06-18/basic/transports>
- The Agent Skills format: <https://agentskills.io/specification>
- `AGENTS.md`: <https://agents.md/>

Run on the computer this page was written on, a Mac: the check in step 2, with the built
program. Nothing on this page was tried on Windows.

#### Before you start

The program `sc-blackbox-mcp` must be on this computer. Check it in a terminal:

```
sc-blackbox-mcp --version
```

```
sc-blackbox-mcp 0.1.0
```

If the program is not on this computer, get it first. The steps are in
`docs/install-for-agents.md` of the repository, and in `references/install.md` of the skill.

Your agent needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place. In a JSON file
on Windows, write each `\` of the path twice:
`C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

#### 1. Add the server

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

The entry has no `--live`, so the server reaches only the fake game. That is all you need
to build and test an app. Who may add `--live` or `--live-actions`, and when, is written in
the guide `getting-started`, under "Rules that always apply"; `sc-blackbox-mcp --help` says
what they do.

#### 2. See that it is connected

The agent shows a server named `sc-blackbox` with 28 tools. Their names start with `sdk_`
and `telemetry_`. Ask the agent: "Call sdk_overview from sc-blackbox."

To see that the program itself answers, without any agent, run this on macOS or Linux. It
says what an MCP client says first, and counts the tools in the answer:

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

#### 3. Add the guidance

If your agent reads skills in the Agent Skills format, give it the skill.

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

If your agent's documentation names another skills folder, name that one in the command.

If your agent has no skills, it has a rules file: `AGENTS.md` in a project's folder, or a
file of its own. Copy the block from [agents-snippet.md](https://blackbox.development.sc/skill/references/agents-snippet.md) into it.

#### Remove it again

Delete the entry `sc-blackbox`, and only that entry, from the place you added it to.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.agents/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.agents/skills/sc-blackbox"`

Other agents that read `~/.agents/skills` lose the skill too.

If you copied the block into a rules file, delete it there: it is everything between the
lines `<!-- sc-blackbox: start -->` and `<!-- sc-blackbox: end -->`.

## Using it

This part is for after the install. It is taken from the skill's first file, `SKILL.md`, so
an agent that has the skill has read it already. It stands here for an agent that has no
skill, and for people who want to see how their agent will work. Where it names a file,
such as `references/building-apps.md`, that is a file of the skill. On this site the
skill's folder is <https://blackbox.development.sc/skill/>.

### First: is the server there?

Look at your own list of tools. The server is connected when you have tools named
`sdk_overview`, `sdk_guide` and `telemetry_mock_start` (your agent may put the server's name,
`sc-blackbox`, in front of each).

- **They are there:** call `sdk_overview`. It answers with the APIs, the guides and what is
  switched on. Then go on below.
- **They are not there:** read `references/install.md` and follow it. It asks the person
  before anything is downloaded or changed. Come back here when the tools are there.

### The rules

They hold for everything below. Each one comes from CIG's licence for the SDK or from the
care a player's passphrase needs.

1. **Never ask for the real game's passphrase in the conversation.** Do not read it, type
   it, or put it into a tool call, a file, a test or a command. The person runs
   `sc-blackbox-mcp setup` once, in a terminal they opened themselves: it finds the
   passphrase in the game's own profile, or lets them type it there, hidden. A made-up
   passphrase for the fake game, such as `test-passphrase`, may be seen and used anywhere.
2. **Never trigger an action in a real game that the person did not ask for by name.** One
   request, one action. The server sends an action to a real game only when the person
   started it with `--live-actions` and then confirms that one action in a window on their
   own screen. You cannot confirm it. Who may switch on `--live-actions`, and when: see
   rule 5.
3. **Never build an app that triggers actions from telemetry or by itself.** In an app, one
   press by the player sends one action. No timer, no loop, no "when fuel is low, do X". A
   display may follow telemetry. An action may not.
4. **Telemetry stays on the player's own devices, on the home network.** No upload, no
   internet service, no account, no data of other players. For a phone, tablet or second
   computer, read `references/other-devices.md` before you design anything, and never say
   that CIG approved such an app.
5. **The fake game first.** Build and test against the fake game. You need no game and no
   passphrase for it. A real game can be reached only when the person started the server
   with `--live`. Who may switch on `--live` or `--live-actions`, and when, is written in
   `references/getting-started.md`, under "Rules that always apply". Read it before you
   change the server's entry.

Two more, for the API itself:

- Do not guess a name, a number or a type. Look it up with `sdk_reference_search` and
  `sdk_describe`. The schemas change between game patches.
- What you build follows CIG's licence: free, for Star Citizen only, its own name with no
  name of CIG's in it, no game artwork, marked unofficial.
  `references/licence-checklist.md` has every point.

### When the person says "build me an app that ..."

Work in this order.

1. **Check the server.** As above. If you install it, finish the install steps first.
2. **Read `references/building-apps.md`.** It has the kinds of app, a sound design for
   each, and one app worked through from the first question to the hand-over. That app is
   in this skill: see "The example app in this skill" below.
3. **Offer CIG's own tool first, where CIG has one for it.** For keys on a Stream Deck,
   that is CIG's StarDeck, from the Elgato Marketplace. For the values on the gaming PC's
   own screen, it is CIG's Telemetry Viewer, from the SDK's release. Tell the person, and
   build only if they want what the tool does not do. "CIG's own tools first" in
   `references/building-apps.md` says what each does and where it comes from.
4. **Ask the person only what only they know**, one question at a time:
   - What should it show or do? Find their words in the SDK with `telemetry_field_catalog`
     (values) and `telemetry_actions` (actions), and read the list back to them.
   - On what: the gaming PC's own screen, a second screen, a phone or tablet?
   - Only for them, or to give to others?
   - What shall it be called? Offer a name without "Star Citizen" in it.
   - Only if it sends actions: "This app will be able to press controls in your game when
     you press its buttons. Is that what you want?"
5. **Decide the rest yourself:** the language, the address and the waits and retries of the
   connection (`telemetry_client_constants` has the numbers), how the app finds the
   passphrase by itself (`references/passphrase.md`), the text for every state of the
   connection (`references/connection.md`), and the tests. Look yourself whether Node, Rust
   or Go is installed before you ask the person to install anything.
6. **Learn the API from the server, not from memory.** `sdk_reference_search` finds a
   message, field or call by a word. `sdk_describe` gives its exact definition.
   `sdk_docs` gives CIG's own documents and licence by heading. The two schema files
   themselves are in `references/sdk/proto/`: copy them into the app when its language
   generates code from them, with `references/sdk/LICENSE` and `references/sdk/NOTICE`
   beside them, unchanged.
7. **Build it.** Every app has the same five parts: a telemetry client, a passphrase
   finder, a state the player can read, values read correctly ("no data" is not zero), and a
   switch for the fake game. `references/building-apps.md` describes each. In TypeScript,
   take them from the example app in this skill: do not write them again.
   `references/other-languages.md` says how to write the client in Go, Python or C#.
8. **Test it against the fake game, failures included.** Start it with
   `telemetry_mock_start`, or in a terminal with
   `sc-blackbox-mcp mock --passphrase test-passphrase`, and point the app at the address it
   prints. Then make the fake game fail and check that the app says what happened each
   time: the stream ends, breaks or goes silent, the passphrase is refused, nothing
   listens, the player is on foot and the ship's values are absent.
   `references/testing.md` has every case and the arguments for it.
9. **Hand it over.** One command starts the app, and on Windows a file the person can
   double-click runs it. Its README says, before the install steps, what it does, what it
   cannot do, what is sent where, and whom to ask. Tell the person what you tested and what
   you could not test: until step 10, nothing ran against a real game. The list is under
   "Hand-over" in `references/building-apps.md`.
10. **Only then, the real game**, with the person at their PC. They switch on Game
    Telemetry in the game, run `sc-blackbox-mcp setup` if you need the server's own tools
    against the game, and start the app. The app finds the passphrase itself.

If the person asks for something the licence forbids, say which sentence forbids it and
offer what is allowed instead. `references/building-apps.md` quotes the sentences.

### When you cannot run programs on the person's computer

The server, and the fake game it starts, run on the person's computer. Some agents run
their own commands somewhere else: a chat app may run a skill's commands in a container of
its own, apart from the person's computer. Your commands then cannot reach the fake game,
and the program `sc-blackbox-mcp` is not where they run. You can tell: the server's tools
answer, but your shell finds the program neither by its name nor by its full path. Then:

- Use the server's tools for what you would have run yourself. `telemetry_mock_start` and
  the other `telemetry_` tools show you the values and each failure.
- Write the app, and hand the person its files with the one command that runs its tests
  and the one that starts it.
- Ask them to run the tests and to tell you what they print. Fix what fails.
- Say plainly that you ran nothing yourself.

### The example app in this skill

`assets/phone-dashboard/` is a whole app with its tests: a program for the gaming PC, in
TypeScript on Node, that reads the game and serves one page with the ship's instruments to
a browser, on the same PC or on a phone in the home network, behind a pairing code. The
guides call it `examples/phone-dashboard`. Copy from it:

| In [`assets/phone-dashboard/`](https://blackbox.development.sc/skill/assets/phone-dashboard/) | Take it for |
|---|---|
| `src/telemetry-client.ts` | Every app in TypeScript: the client, with the waits, the retries and the stop after a refusal. The guides also call it `examples/typescript/src/telemetry-client.ts`: that is the same file. |
| `src/passphrase.ts`, `src/hidden-input.ts` | An app that finds the passphrase by itself. |
| `src/format.ts`, `src/dashboard-model.ts` | Values as ready texts, with "no data" kept apart from zero. |
| `src/web-server.ts`, `src/home-network.ts`, `src/pairing.ts`, `public/` | A page for a browser, on the PC or on a phone. |
| `src/server.ts` | The program that joins the parts and tells the player what it does. |
| `test/` | Tests that start the fake game through the server and make it fail. |

To start from the whole example, copy it and put CIG's files into the copy. `SKILL` stands
for this skill's folder and `APP` for the new app's folder:

```
cp -R SKILL/assets/phone-dashboard APP
mv APP/gitignore APP/.gitignore
mv APP/gitattributes APP/.gitattributes
mkdir -p APP/sdk/sc-5.0.4/crates/sc-telemetry-proto
cp -R SKILL/references/sdk/proto APP/sdk/sc-5.0.4/crates/sc-telemetry-proto/proto
cp SKILL/references/sdk/LICENSE SKILL/references/sdk/NOTICE APP/sdk/sc-5.0.4/
```

This skill carries no file whose name starts with a dot, so the two `mv` put the dots
back. `.gitignore` keeps the packages and the paired devices (`state.json`) out of git.
`.gitattributes` keeps git from changing the line ends of CIG's files, whose hashes the
tests check. `APP/sdk/sc-5.0.4/` then holds `LICENSE`, `NOTICE`, `PROVENANCE.md` and the
two schema files under `crates/sc-telemetry-proto/proto/sc/game/telemetry/v1/`. In another
shell, do the same with its own commands.

Then, in `APP`, fetch the packages at the versions in `package-lock.json`, which the tests
ran with, and run the tests, with the environment variable `SC_BLACKBOX_MCP` set to the
full path of the program `sc-blackbox-mcp`:

```
npm ci --omit=dev
npm test
```

The last lines of the tests must be:

```
ℹ pass 37
ℹ fail 0
```

The six commands and the two above were run on a Mac, in a new folder; nothing was run on
Windows. `npm ci` wrote `added 34 packages` and left `package-lock.json` as it was. The
tests take a little over a minute and need Chrome on the computer for the page. In the
copy they draw no pictures: only the example in the repository has the folder
`screenshots`. Start the app against the fake game as "Worked example" in
`references/building-apps.md` shows.

Then make it the person's app: its own name, the values they asked for, and a README of
its own.

- **The name** stands in `package.json` (`name`, `description`), in `public/index.html`
  (`<title>`, `apple-mobile-web-app-title` and the small print "An example for
  sc-blackbox-mcp"), in `public/manifest.webmanifest` (`name`, `short_name`,
  `description`), in the `aria-label` of `public/icon.svg`, and in three texts of
  `src/server.ts`: the comment at the top, `USAGE`, and the first line of `explain()`. The
  texts that tell the player what to do call it "the dashboard program": in
  `public/index.html`, `public/app.js`, `src/dashboard-model.ts` and `src/web-server.ts`.
- **The values.** Held upright, the page has no room to spare: a phone of 390 by 844 leaves
  it 763 points, and while the quantum drive travels the instruments take 757 of them. For
  each value you add, take as much away: leave out what the person did not ask for (the
  four sides of the shields, the place, a gauge), or set the speed smaller (`.speed-number`
  in `public/app.css`). The checks "in flight", "aligning" and "travelling" in
  `test/run.ts` say how tall the instruments are and how many points to take away. One test
  runs alone, with a word from its name: `node --test-name-pattern=aligning test/run.ts`.

The example's README and its pictures are not in this skill. They are in the repository,
<https://github.com/eugenebednik/sc-blackbox-mcp>, under `examples/phone-dashboard`, as is a
second, smaller example, `examples/typescript`. What a README must say is under "Hand-over"
in `references/building-apps.md`. The example's code is under the MIT License: keep a copy
of `LICENSE` from this skill's folder with what you take from it.

### When the person wants the server installed, checked or explained

- **Installed:** follow `references/install.md`.
- **Checked:** the person runs `sc-blackbox-mcp doctor` in a terminal. It prints one line
  for each thing the server needs and, in its last line, what to do next. It changes
  nothing, contacts no game and never prints a passphrase. To ask their game whether it
  accepts the passphrase, the person types `sc-blackbox-mcp doctor --game` in a terminal
  they opened themselves. Do not run that one for them: it sends nothing without a person.
- **Explained:** call `sdk_overview` and read `references/getting-started.md`.

### The references

Read a file when its line applies. Where a file says "the guide `frames`", that is
`references/frames.md`, and so for every guide. The server gives the same guides through
`sdk_guide`, with the guide's name as the topic.

| File | Read it when |
|---|---|
| [`references/install.md`](https://blackbox.development.sc/skill/references/install.md) | The server's tools are not in your tool list, or the person asks to install or remove it. |
| [`references/agents/`](https://blackbox.development.sc/skill/references/agents/) | The install steps send you there: one page for each agent, with the exact entry and where it goes. |
| [`references/agents-snippet.md`](https://blackbox.development.sc/skill/references/agents-snippet.md) | The person wants this guidance in a rules file of a project, for an agent that has no skills. |
| [`references/getting-started.md`](https://blackbox.development.sc/skill/references/getting-started.md) | You have not used this server before: the words, a first session against the fake game. |
| [`references/building-apps.md`](https://blackbox.development.sc/skill/references/building-apps.md) | The person asks for an app. Read it before you ask or write anything. |
| [`references/licence-checklist.md`](https://blackbox.development.sc/skill/references/licence-checklist.md) | Before you design, and again before you hand over: what an app may and may not do. |
| [`references/passphrase.md`](https://blackbox.development.sc/skill/references/passphrase.md) | The app must find the game's passphrase, or the game refuses it. |
| [`references/connection.md`](https://blackbox.development.sc/skill/references/connection.md) | You write the connection: the waits, the retries, and what to tell the player in each state. |
| [`references/frames.md`](https://blackbox.development.sc/skill/references/frames.md) | You read values from a frame: what is absent, what "no data" means, events. |
| [`references/fields.md`](https://blackbox.development.sc/skill/references/fields.md) | You show a value: its unit, its text and its limits, the way CIG's own tools show it. |
| [`references/actions.md`](https://blackbox.development.sc/skill/references/actions.md) | The app sends an action: one press, one call, and each answer the game can give. |
| [`references/testing.md`](https://blackbox.development.sc/skill/references/testing.md) | You test the app: every way the fake game can be made to fail. |
| [`references/other-languages.md`](https://blackbox.development.sc/skill/references/other-languages.md) | The client is not written in Rust. |
| [`references/other-devices.md`](https://blackbox.development.sc/skill/references/other-devices.md) | The app shows telemetry on a phone, tablet or second computer. Read it first. |
| [`references/cig-tools.md`](https://blackbox.development.sc/skill/references/cig-tools.md) | You want to see how CIG's own two tools solve the same problem. |
| [`references/versions.md`](https://blackbox.development.sc/skill/references/versions.md) | A game patch changed something, or you pin the app to an SDK release. |
| [`references/updating-the-sdk.md`](https://blackbox.development.sc/skill/references/updating-the-sdk.md) | You work on the server itself and CIG released a new version of the SDK. |
| [`references/adding-an-api.md`](https://blackbox.development.sc/skill/references/adding-an-api.md) | You work on the server itself and CIG released another API. |
| [`assets/phone-dashboard/`](https://blackbox.development.sc/skill/assets/phone-dashboard/) | You write an app in TypeScript, or one with a page for a browser: the example to copy from. |
| [`references/sdk/`](https://blackbox.development.sc/skill/references/sdk/) | You need the schema files themselves. `README.md` there says what was copied from which release; `LICENSE` and `NOTICE` are CIG's and cover those copies. |

## What SC Blackbox does and does not do on your computer

SC Blackbox is one program, `sc-blackbox-mcp`. Your agent starts it and talks to it
through the program's input and output, not over the network.

**What it connects to.** It sends nothing anywhere by itself: it has no account, no
statistics, no telemetry of its own and no check for updates. As it comes, the server
reaches only its fake game, which runs inside the program at `127.0.0.1`, an address that
only programs on your computer can reach. It reaches your real game only when you start it
with `--live`: then it connects to the game's telemetry service at `127.0.0.1:2942` on your
computer, and to the address you named with `--game-address`, if you named one. It sends
your game's passphrase, the secret text a program needs to read your telemetry, to no other
address. To find out why a connection fails, it may also try another port of your own
computer, without the passphrase. Two commands that you run yourself in a terminal,
`sc-blackbox-mcp setup` and `sc-blackbox-mcp doctor --game`, ask your game whether it
accepts the passphrase.

**What your agent gets.** What the program answers becomes part of your agent's
conversation. If the agent's model runs in a cloud, the conversation leaves your computer,
and with it what the program told the agent. From the fake game that is made-up telemetry,
unless the fake game replays a recording of your own game. With `--live` it is your game's
data: [docs/live-mode.md](https://github.com/eugenebednik/sc-blackbox-mcp/blob/main/docs/live-mode.md) says what that means. The passphrase is never
part of it. No tool takes it, and no answer, log line or error shows it.

**What it writes.** Only what you or your agent ask for:

- the skill, into a folder `sc-blackbox` inside the one named in
  `sc-blackbox-mcp skill FOLDER`. It replaces no file there unless you add `--replace`;
- a capture file, a recording of telemetry, at the full path that your agent names. It
  replaces no file unless the agent asks for that;
- with `sc-blackbox-mcp setup`: the passphrase you type, in your system's key store (the
  Keychain on macOS, Credential Manager on Windows, the Secret Service on Linux), and a
  small settings file without the passphrase. `sc-blackbox-mcp setup --forget` removes
  both.

It writes no log file and no cache. It reads your game's files only in `setup`, and later
only if you said yes there: then it reads the passphrase from your game's profile, and on
Windows it looks at the list of running programs to find the game's folder. It never
changes a file of the game.

**What is off until you switch it on.**

- `--live` lets the server read your own game.
- `--live-actions`, together with `--live`, lets it send actions to your game, such as
  moving the landing gear. Even then, each single action waits until you press Confirm
  (on Windows: OK) in a window on your screen that names the action. Cancel is the default
  button, no answer within 20 seconds counts as Cancel, and when no window can be shown,
  nothing is sent.
- One limit: a program that your agent runs on your computer runs as you, and could press
  the button in your place. If your agent may run commands without asking you first, leave
  `--live-actions` off.

**Who makes it.** It is unofficial: CIG neither made it nor supports it. Its source is
open, under the MIT License. The files copied from CIG's SDK stay under CIG's licence:
[LICENSING.md](https://github.com/eugenebednik/sc-blackbox-mcp/blob/main/LICENSING.md) says which are which. Each file of a release can be checked
against its checksum and against the record of where it was built:
[Check your download](https://github.com/eugenebednik/sc-blackbox-mcp/blob/main/docs/install.md#check-your-download).

## This site

This site is plain files, and it sets no cookie. Its own scripts are the button that copies
the sentence at the top and the moving picture behind the page. The facts under the
sentence are written into the page by the site's server, from GitHub, when it puts the site
up. The server also adds Cloudflare Web Analytics, which counts visits without cookies and
without personal data: [Legal and privacy](https://development.sc/legal/) says what it
measures.

## Where to get help

The contact for support and for questions about your data is the issue tracker:
<https://github.com/eugenebednik/sc-blackbox-mcp/issues>. It is public: never post your
passphrase or a recording of your own game there. A security problem is reported
privately: [SECURITY.md](https://github.com/eugenebednik/sc-blackbox-mcp/blob/main/SECURITY.md) says how.
