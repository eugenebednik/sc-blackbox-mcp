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

This page holds the rules and the seven steps. The page for your agent is a separate short
file: step 1 links it. The page's last part is "Where to get help". If what you have ends
before that, or reads like a summary, your tool did not give you the text, and the
commands in the steps must be exact. Then take the same text as files:

- <https://blackbox.development.sc/skill/references/install.md> is the rules and the seven steps alone, about
  18,500 characters. Start with it.
- The page for one agent is in the folder `agents/` of this site, as `NAME.md`. Step 1 links
  each one.
- <https://blackbox.development.sc/install.md> is this page as Markdown.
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
   nothing about the person or their game anywhere. Once a day at most it asks the
   project's site which version is newest; `sc-blackbox-mcp setup --version-check off`
   switches that off.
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
Windows line was not tried. The Windows lines on this page are for PowerShell. If your
commands run in the Command Prompt (`cmd.exe`), start each with
`powershell -NoProfile -Command`.

| `uname -sm` says | System | Ready-made program |
|---|---|---|
| `Darwin arm64` | macOS, Apple silicon | yes |
| `Darwin x86_64` | macOS, Intel | yes |
| `Linux x86_64` | Linux, 64-bit Intel or AMD | yes |
| (Windows, `AMD64`) | Windows, 64-bit Intel or AMD | yes |
| anything else | | no: build it from source in step 3 |

If the answer starts with `Linux` and the person's PC runs Windows, you run inside WSL,
the Linux inside Windows. The Linux program is right for building and testing with the
fake game. Tell the person that by default it cannot reach the game on Windows: for that,
the server and the finished app must run on Windows. This was not tried.

**The agent.** You know which agent you are. If you do not, ask the person which program
they are talking to. Find its page:

| Agent | Page |
|---|---|
| Claude Code | [agents/claude-code.md](https://blackbox.development.sc/agents/claude-code.md) |
| Claude Desktop | [agents/claude-desktop.md](https://blackbox.development.sc/agents/claude-desktop.md) |
| Codex (CLI, IDE extension, ChatGPT desktop app) | [agents/codex.md](https://blackbox.development.sc/agents/codex.md) |
| Cursor, now Grok Build (the desktop app) | [agents/cursor.md](https://blackbox.development.sc/agents/cursor.md) |
| Grok Build in a terminal (the command `grok`) | [agents/grok.md](https://blackbox.development.sc/agents/grok.md) |
| VS Code with GitHub Copilot, GitHub Copilot CLI | [agents/vscode-copilot.md](https://blackbox.development.sc/agents/vscode-copilot.md) |
| Visual Studio with GitHub Copilot | [agents/visual-studio.md](https://blackbox.development.sc/agents/visual-studio.md) |
| Google Antigravity (App, CLI, IDE) | [agents/antigravity.md](https://blackbox.development.sc/agents/antigravity.md) |
| Gemini CLI | [agents/gemini-cli.md](https://blackbox.development.sc/agents/gemini-cli.md) |
| Windsurf (Devin Desktop) | [agents/windsurf.md](https://blackbox.development.sc/agents/windsurf.md) |
| Cline | [agents/cline.md](https://blackbox.development.sc/agents/cline.md) |
| Zed | [agents/zed.md](https://blackbox.development.sc/agents/zed.md) |
| goose | [agents/goose.md](https://blackbox.development.sc/agents/goose.md) |
| JetBrains IDEs: Air, Junie, AI Assistant | [agents/jetbrains.md](https://blackbox.development.sc/agents/jetbrains.md) |
| Kiro (IDE and CLI) | [agents/kiro.md](https://blackbox.development.sc/agents/kiro.md) |
| OpenCode | [agents/opencode.md](https://blackbox.development.sc/agents/opencode.md) |
| Any other agent | [agents/other.md](https://blackbox.development.sc/agents/other.md) |

**Check:** you can name one row of each table.

## Step 2. Is the program already there?

```
sc-blackbox-mcp --version
```

When it is there, it prints its name and version, with the number in place of `VERSION`:

```
sc-blackbox-mcp VERSION
```

Then skip step 3. If it prints a second line, `SC Blackbox ... is out (you have ...)`, a
newer version is out: tell the person, and with their yes run `sc-blackbox-mcp update`,
which replaces the program after checking its checksum.

If it prints `sc-blackbox-mcp 0.1.0`, that version is older than `update` and never prints
that line. Tell the person that a newer version is out, and with their yes put it over the
old one with step 3a, then go on with step 4:

- If the first install left the folder `sc-blackbox-download` here, remove it first, so
  that step 3a starts in an empty folder: `rm -r sc-blackbox-download`, on Windows
  `Remove-Item -Recurse sc-blackbox-download`.
- On Windows a program that runs cannot be replaced, but it can be renamed. Before the
  `Move-Item` line, rename the old one:
  `Rename-Item "$HOME\.local\bin\sc-blackbox-mcp.exe" sc-blackbox-mcp.old.exe`. The new
  version removes that file when it next starts.
- In step 6 the old skill is there: the line answers `Nothing was written`, and with the
  person's yes you run it again with `--replace`.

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

With release 0.1.0, these steps were followed as written on a Mac with Apple silicon, by
an agent installing the program for a person, and they worked. Nothing here was tried on
Windows or Linux by a person; the tests run on both with every change.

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
sc-blackbox-mcp VERSION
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

On Windows that line was not tried. There, the proof is that you can call the tool
`sdk_overview` after the agent was restarted. If it is not in your list of tools, search for
it: some agents load a server's tools only when you ask for them, or put the server's name in
front, as in `sc-blackbox__sdk_overview`.

**Check:** the count is 28, or `sdk_overview` answered you.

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
  New: 68 files.
  The skill starts at skills/sc-blackbox/SKILL.md
An assistant finds the skill when that folder is inside its skills folder. Start a new session in the assistant so that it reads it.
```

If it answers `Nothing was written` and lists files, an older or changed copy of the skill
is there. Tell the person, and run the line again with `--replace` only after their yes.

If your agent has no skills folder, as the plain Chat mode of JetBrains AI Assistant has
none, skip the line. Its page says how the short block from `agents-snippet.md` goes into
a rules file of a project instead. Offer that, and do it only after a yes.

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
3. **What it can reach.** Only the fake game, and once a day at most the project's own
   site, to see whether a new version is out; that request sends nothing about them, and
   `PROGRAM setup --version-check off` switches it off. To use their real game, they run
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

Steps 4 and 6 send you to the page for your agent, which the table of step 1 links. Each
is a short file of its own: how the server and the skill are added there, how to see that
they are there, and how to remove them again. Read only the one for your agent.

## Using it

This part is for after the install. The skill's first file says how to work with the
server: an agent that has the skill has read it already. An agent without the skill, and
anybody who wants to see how their agent will work, reads it at
<https://blackbox.development.sc/skill/SKILL.md>. <https://blackbox.development.sc/skill/> lists every file of the skill.

## What SC Blackbox does and does not do on your computer

SC Blackbox is one program, `sc-blackbox-mcp`. Your agent starts it and talks to it
through the program's input and output, not over the network.

**What it connects to.** It connects to your game, and once a day to the project's own
site to see whether a new version is out. It has no account, no statistics and no
telemetry of its own, and it sends nothing about you or your game anywhere.

- The version check: once a day at most, when your agent starts the server, the program
  asks `https://blackbox.development.sc/latest.json` which version is newest. The request
  names the program and its version, and nothing else: no ID, no cookie. Like any visit,
  it shows the site's host your IP address. When a newer version is out, your agent tells
  you. `sc-blackbox-mcp setup --version-check off`, or the environment variable
  `SC_BLACKBOX_VERSION_CHECK=off`, switches the check off.
- `sc-blackbox-mcp update`, which runs only when you type it or your agent does with your
  yes, downloads the newest release from GitHub.

As it comes, the server reaches only its fake game, which runs inside the program at `127.0.0.1`, an address that
only programs on your computer can reach. It reaches your real game only when you start it
with `--live`: then it connects to the game's telemetry service at `127.0.0.1:2942` on your
computer, and to the address you named with `--game-address`, if you named one. It sends
your game's passphrase, the secret text a program needs to read your telemetry, to no other
address: not even to `localhost` or another address of your computer, unless you named it.
To find out why a connection fails, it may also try another port of your own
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
  `sc-blackbox-mcp skill FOLDER`. It replaces no file there unless you add `--replace`,
  and it writes through no link;
- a capture file, a recording of telemetry, at the full path that your agent names, on
  your computer and only as a file whose name ends in `.bin`. It replaces no file unless
  the agent asks for that;
- with `sc-blackbox-mcp setup`: the passphrase you type, in your system's key store (the
  Keychain on macOS, Credential Manager on Windows, the Secret Service on Linux), and a
  small settings file without the passphrase. `sc-blackbox-mcp setup --forget` removes
  both;
- with `sc-blackbox-mcp update`: the new program in the place of the old one, and the new
  skill over an unchanged copy of the old one in your agent's skills folder.

One more small file comes by itself: `version-check.json`, beside the settings file, where
the version check notes when it last asked and the newest version it heard of.
`sc-blackbox-mcp setup --version-check off` removes it, and so does
`sc-blackbox-mcp setup --forget`. With the environment variable alone it stays.

It writes no log file, and no other cache. It reads your game's files only in `setup`, and later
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
