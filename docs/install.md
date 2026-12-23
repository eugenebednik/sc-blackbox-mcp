# Install SC Blackbox

SC Blackbox is one program. It has no installer and needs nothing else on your computer.
Installing it means two things: putting the program on your computer, and telling your agent
where it is. Your agent is the AI coding assistant you type your requests into, such as
Claude Code, Codex or Cursor.

## The short way: ask your agent

Say this to your agent:

> Install SC Blackbox for me. Follow the instructions at https://blackbox.development.sc

The agent reads that page and works through its steps. The same steps are in
[install-for-agents.md](install-for-agents.md).

1. It finds out which system you have and whether the program is already there.
2. It asks you: "May I download the program sc-blackbox-mcp from its Releases page on
   GitHub, check it against the published checksum, and put it into the folder
   `.local/bin` of your home folder?" After your yes it does that. If the checksum does not
   match, it deletes the file and stops.
3. It tells you which entry it will add to its own configuration, and where. After your
   yes it adds it. The entry lets the agent start the program when it needs it.
4. It starts the program once and counts its tools. There are 28.
5. It writes the skill into its skills folder. The skill is a folder of instructions that
   tells the agent how to build an app with the program.
6. It tells you what it changed, how to undo it, and what to say next.

Nothing in the installation needs a password, an account, a payment or your game's
passphrase. The instructions tell the agent never to ask for the passphrase. If your agent
asks you for one of those, say no.

When it is done, start a new session in your agent, then go on with [usage.md](usage.md).

No agent was run through these steps while this page was written.

The rest of this page is for doing it by hand.

## By hand

Pick your system and follow its list. Then go to [Add it to your agent](#add-it-to-your-agent).

The lists use the ready-made program from the Releases page:
<https://github.com/eugenebednik/sc-blackbox-mcp/releases/latest>. You need no developer
tools for it. If you would rather build the program yourself, see
[Build it from source](#build-it-from-source).

From release 0.3.2, the program for Windows is signed: it carries a certificate
of Microsoft Artifact Signing, which tells Windows who published it. From release 0.3.3,
the programs for macOS are signed with an Apple Developer ID and notarized by Apple. The
program for Linux is not signed, nor are the older ones for Windows and macOS. So your
system may warn you, and each list says what to do then. What tells you that
your download is the file this project published is the checksum: a number worked out from
the file, which you compare with the published one. Do that step before anything else.
[Check your download](#check-your-download) says what it proves, and how to check also
where the file was built.

### Windows

These steps were written on a Mac and were not tried on Windows.

1. Open the Releases page and download two files into your Downloads folder:
   `sc-blackbox-mcp-windows-x86_64.zip` and `SHA256SUMS`.

2. Open PowerShell: press the Windows key, type `powershell`, press Enter.

3. Check the download. Type these three lines:

   ```powershell
   cd $HOME\Downloads
   (Get-FileHash .\sc-blackbox-mcp-windows-x86_64.zip -Algorithm SHA256).Hash.ToLower()
   Select-String "sc-blackbox-mcp-windows-x86_64.zip" .\SHA256SUMS
   ```

   The second line prints 64 letters and digits. The third prints the line of the list that
   belongs to your file. It worked if the same 64 letters and digits are in both. If they
   differ, delete the zip file and download it again. If they still differ, do not use the
   file, and tell us at <https://github.com/eugenebednik/sc-blackbox-mcp/issues>.

   To check also where the file was built, see [Check your download](#check-your-download).

4. Unpack the archive and put the program into the folder `.local\bin` of your home
   folder:

   ```powershell
   Expand-Archive .\sc-blackbox-mcp-windows-x86_64.zip -DestinationPath .\sc-blackbox-mcp
   New-Item -ItemType Directory -Force "$HOME\.local\bin"
   Move-Item .\sc-blackbox-mcp\sc-blackbox-mcp.exe "$HOME\.local\bin\sc-blackbox-mcp.exe"
   ```

   The program is now `C:\Users\<you>\.local\bin\sc-blackbox-mcp.exe`.

5. Let Windows find the program by its name. This adds the folder to the `Path` of your
   user account:

   ```powershell
   [Environment]::SetEnvironmentVariable("Path", [Environment]::GetEnvironmentVariable("Path", "User") + ";$HOME\.local\bin", "User")
   ```

   Close PowerShell and open it again. A window that was already open does not see the
   change.

6. See that it runs:

   ```powershell
   sc-blackbox-mcp --version
   ```

   ```
   sc-blackbox-mcp VERSION
   ```

   In place of `VERSION` it shows the number of the release you downloaded.

   Windows may stop it here. It is more likely for a program that is not signed, but a
   signed one can be stopped too, while few people have started it yet:

   - A blue window headed "Windows protected your PC": click **More info**, then **Run
     anyway**.
   - A message that the file is blocked: type
     `Unblock-File "$HOME\.local\bin\sc-blackbox-mcp.exe"` and try again.
   - If Smart App Control is switched on in Windows 11, it refuses programs it does not
     know and offers no "Run anyway". Microsoft says that it lets a program with a valid
     signature run, so a signed release should run there. One of release 0.3.1 or older
     cannot run on that PC.

   If PowerShell says that `sc-blackbox-mcp` is not recognized, you are in a window that
   was open before step 5. Open a new one.

7. Let the program check itself:

   ```powershell
   sc-blackbox-mcp doctor
   ```

   It prints about a dozen lines. It worked if one of them is

   ```
   [ok]   Fake game: started, connected, listed actions and read 3 frames.
   ```

   and the last one starts with `Result: the server works with the fake game.` The lines
   marked `[info]` are about your own game, which you have not set up. They need nothing
   from you.

### macOS

These steps were first tried on macOS 27 on a Mac with Apple silicon, with a program built
from source and an archive packed from it, before the first release. With release 0.1.0,
on 2026-12-18, the download with `curl -fLO` and the check of step 3 were tried again, and
the program unpacked from the release's archive was the same, byte for byte, as the one
installed.

1. Find out which file is yours. Open Terminal (press Command and Space, type `terminal`,
   press Enter) and type:

   ```
   uname -m
   ```

   `arm64` means a Mac with Apple silicon: your file is `sc-blackbox-mcp-macos-arm64.tar.gz`.
   `x86_64` means a Mac with an Intel processor: your file is
   `sc-blackbox-mcp-macos-x86_64.tar.gz`. The steps below use the first name. With an Intel
   Mac, type the second name instead.

2. Open the Releases page and download two files into your Downloads folder: your file from
   step 1 and `SHA256SUMS`.

3. Check the download:

   ```
   cd ~/Downloads
   shasum -a 256 -c SHA256SUMS --ignore-missing
   ```

   ```
   sc-blackbox-mcp-macos-arm64.tar.gz: OK
   ```

   If it says `FAILED` instead, with a line `shasum: WARNING: 1 computed checksum did NOT
   match`, delete the archive and download it again. If it fails again, do not use the
   file, and tell us at <https://github.com/eugenebednik/sc-blackbox-mcp/issues>.

   If it prints only the line `shasum: SHA256SUMS: no file was verified`, no file in your
   Downloads folder has exactly the name from step 1. Type `ls sc-blackbox*` to see what is
   there. Another name, such as one with `(1)` in it, or a folder in the archive's place,
   means that your browser renamed or unpacked the download. Delete what is there and fetch
   the archive in Terminal, which does neither. Then check again.

   ```
   curl -fLO https://github.com/eugenebednik/sc-blackbox-mcp/releases/latest/download/sc-blackbox-mcp-macos-arm64.tar.gz
   ```

   That line was tried with release 0.1.0: it saves the archive under its own name.

   To check also where the file was built, see [Check your download](#check-your-download).

4. Put the program into a folder of your user account:

   ```
   mkdir -p ~/.local/bin
   tar -xzf sc-blackbox-mcp-macos-arm64.tar.gz -C ~/.local/bin sc-blackbox-mcp
   ```

   Neither line prints anything. The program is now `~/.local/bin/sc-blackbox-mcp`.

5. From release 0.3.3, skip this step: the program is signed with an Apple Developer ID and
   notarized by Apple, so macOS lets it start although your browser marked the download.
   With an older release, take the download mark off the program:

   ```
   xattr -d com.apple.quarantine ~/.local/bin/sc-blackbox-mcp
   ```

   It prints nothing. If it says `No such xattr: com.apple.quarantine`, there was no mark,
   and that is fine too.

   Why: macOS marks every file a browser downloads, and `tar` passes the mark on to what it
   unpacks. A marked program is checked for an Apple developer signature and Apple's
   notarization when it starts. Releases before 0.3.3 have neither, so macOS would refuse
   them. Taking the mark off skips that check for this one file. Step 3 is the check that
   counts.

   If you start such a program with the mark still on, macOS shows a window saying that it
   could not verify the program, with no button to open it. Close the window and run the
   line above. That window was not brought up while writing this page.

6. See that it runs:

   ```
   sc-blackbox-mcp --version
   ```

   ```
   sc-blackbox-mcp VERSION
   ```

   In place of `VERSION` it shows the number of the release you downloaded.

   If it says `zsh: command not found: sc-blackbox-mcp`, your Terminal does not look into
   `~/.local/bin` yet. Type this line, then close the Terminal window, open a new one and
   try again:

   ```
   echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
   ```

7. Let the program check itself:

   ```
   sc-blackbox-mcp doctor
   ```

   ```
   sc-blackbox-mcp VERSION for aarch64-apple-darwin (SDK release sc-5.0.4)
   This project is unofficial and independent. It is neither endorsed nor supported by Roberts Space Industries or Cloud Imperium Games.

   [ok]   Fake game: started, connected, listed actions and read 3 frames.
   [info] Passphrase: SC_BLACKBOX_TELEMETRY_PASSPHRASE is not set (that is fine).
   [info] Passphrase: the game's own profile is not chosen as the source. `sc-blackbox-mcp setup` offers it when it finds the game.
   [info] Passphrase: none is stored in the macOS Keychain.
          Next, only if you want to use a real game: run `sc-blackbox-mcp setup`.
   [info] Passphrase in use: none.
   [info] Confirmation window (used only with --live-actions): a dialog of macOS (osascript, display dialog) with Cancel as the default button.
   [info] Game: not asked. No game was contacted and the passphrase was sent nowhere.
          To ask your game whether it accepts the passphrase, run in a terminal you opened yourself: sc-blackbox-mcp doctor --game
   [info] Version check: on. Once a day at most, when your agent starts the server, it asks https://blackbox.development.sc/latest.json for the newest version. No answer yet.

   Result: the server works with the fake game. For a real game, run `sc-blackbox-mcp setup` once and start the server with --live.
   ```

   It worked if the line about the fake game starts with `[ok]`. The fake game is a
   stand-in for the game that sends made-up data, and it is all you need to build and test
   an app. The lines marked `[info]` are about your own game, which you have not set up,
   and about the [daily version check](#the-daily-version-check). They need nothing from
   you.

### Linux

These steps were not tried: this page was written on a Mac.

1. Open the Releases page and download two files into your Downloads folder:
   `sc-blackbox-mcp-linux-x86_64.tar.gz` and `SHA256SUMS`.

2. Open a terminal and check the download:

   ```
   cd ~/Downloads
   sha256sum -c SHA256SUMS --ignore-missing
   ```

   It worked if it prints `sc-blackbox-mcp-linux-x86_64.tar.gz: OK`. If it says `FAILED`,
   delete the archive and download it again. If it fails again, do not use the file, and
   tell us at <https://github.com/eugenebednik/sc-blackbox-mcp/issues>.

   To check also where the file was built, see [Check your download](#check-your-download).

3. Put the program into a folder of your user account:

   ```
   mkdir -p ~/.local/bin
   tar -xzf sc-blackbox-mcp-linux-x86_64.tar.gz -C ~/.local/bin sc-blackbox-mcp
   ```

4. See that it runs:

   ```
   sc-blackbox-mcp --version
   ```

   ```
   sc-blackbox-mcp VERSION
   ```

   In place of `VERSION` it shows the number of the release you downloaded.

   If the shell says that the command is not found, it does not look into `~/.local/bin`
   yet. Many systems add that folder when you next log in, so log out and in again. If that
   does not help, add the line `export PATH="$HOME/.local/bin:$PATH"` to the file
   `~/.profile` and log in again.

5. Let the program check itself:

   ```
   sc-blackbox-mcp doctor
   ```

   It prints about a dozen lines. It worked if one of them is

   ```
   [ok]   Fake game: started, connected, listed actions and read 3 frames.
   ```

   and the last one starts with `Result: the server works with the fake game.`

### Check your download

The list for your system checks the download against `SHA256SUMS`. This part says what that
check proves, and how to check one more thing: where the file was built.

**The checksum.** `SHA256SUMS` holds the SHA-256 checksum of each file of the release: 64
letters and digits worked out from the file. A file that differs in a single byte has
another checksum. With `SHA256SUMS` in the same folder as your download:

- macOS: `shasum -a 256 -c SHA256SUMS --ignore-missing`
- Linux: `sha256sum -c SHA256SUMS --ignore-missing`
- Windows, in PowerShell, with the name of your file in place of `FILE`:

  ```powershell
  (Get-FileHash .\FILE -Algorithm SHA256).Hash.ToLower()
  Select-String "FILE" .\SHA256SUMS
  ```

On macOS and Linux it worked if the line of your file ends in `OK`. On Windows it worked if
both lines show the same 64 letters and digits. If not, delete the file and download it
again. If it fails again, do not use it, and tell us at
<https://github.com/eugenebednik/sc-blackbox-mcp/issues>.

The checksum proves that your file is the one in the list. It cannot prove who made the
list: both come from the same page.

**The signature, on Windows.** From release 0.3.2, the program for Windows is
signed. After step 4 of the list for Windows, type in PowerShell:

```powershell
(Get-AuthenticodeSignature "$HOME\.local\bin\sc-blackbox-mcp.exe").Status
```

It worked if it prints `Valid`. The signature tells Windows who published the program, and
that nobody changed it after it was signed. That it was built from this repository is what
the attestation below shows.

**The signature, on macOS.** From release 0.3.3, the programs for macOS are signed and
notarized. After step 4 of the list for macOS, type in Terminal:

```
codesign --verify --strict --check-notarization -R='notarized' -v ~/.local/bin/sc-blackbox-mcp
```

It asks Apple, so it needs the internet. It worked if its last line ends in
`explicit requirement satisfied`. For a program that is not notarized, it ends in
`code failed to satisfy specified code requirement(s)`.

**Where it was built.** Each file of a release also has a build provenance attestation: a
record, signed through GitHub while the file was built, that names the repository, the
workflow and the commit it was built from. The GitHub CLI checks it. Install the GitHub CLI
from <https://cli.github.com>, sign in once with `gh auth login`, and type, in the folder
of your download and with the name of your file in place of `FILE`:

```
gh attestation verify FILE --repo eugenebednik/sc-blackbox-mcp
```

It worked if it prints `✓ Verification succeeded!`, and the lines below it name the
workflow `.github/workflows/release.yml` of `eugenebednik/sc-blackbox-mcp`. If it prints
`Error: no attestations found`, or any other error, this project's release did not build
that file: do not use it, and tell us at
<https://github.com/eugenebednik/sc-blackbox-mcp/issues>.

For the macOS archive of release 0.1.0, on 2026-12-18, with GitHub CLI 2.107.0, it printed:

```
✓ Verification succeeded!

The following 1 attestation matched the policy criteria

- Attestation #1
  - Build repo:..... eugenebednik/sc-blackbox-mcp
  - Build workflow:. .github/workflows/release.yml@refs/tags/v0.1.0
  - Signer repo:.... eugenebednik/sc-blackbox-mcp
  - Signer workflow: .github/workflows/release.yml@refs/tags/v0.1.0
```

When its output does not go to a terminal, as when an agent runs it, that version printed
nothing at all on success, and its exit code was 0. So an agent checks the exit code, or
adds `--format json` and reads the answer, a list with one entry for each attestation that
matched. For a file that this repository never attested, it printed
`Error: HTTP 404: Not Found` and a web address, with and without `--format json`, and its
exit code was 1. `Error: no attestations found` is what it printed for a file of another
project that has none.

### Build it from source

This is the other way to get the program, for any system. You need:

- Rust 1.89 or newer. `rustc --version` prints your version, for example
  `rustc 1.100.1 (20ddd0171 2026-11-25)`.
- The Protocol Buffers compiler, `protoc`, where your shell finds it. `protoc --version`
  prints, for example, `libprotoc 37.0`.
- Git.

Then:

```
git clone https://github.com/eugenebednik/sc-blackbox-mcp
cd sc-blackbox-mcp
cargo install --path . --locked --root "$HOME/.local"
```

The build downloads the Rust packages it needs from crates.io and CIG's SDK from GitHub, so
it needs the internet. It worked if one of its last lines starts with `Installed package`.
A line may follow that warns you to add the folder to your `PATH`. The step "See that it
runs" takes care of that. The program is then `~/.local/bin/sc-blackbox-mcp`, on Windows
`C:\Users\<you>\.local\bin\sc-blackbox-mcp.exe`: the same place as in the lists above. A
program you built yourself has no download mark.

Go on in the list for your system at the step "See that it runs". On Windows, do the step
before it too, which adds the folder to your `Path`.

The build was tried on macOS, with the `--root` folder set to a scratch folder. It was not
tried on Windows or Linux.

## Add it to your agent

MCP, the Model Context Protocol, is the way an agent uses helper programs such as this one.
You never start the program yourself: once it is in the agent's configuration, the agent
starts it when it needs it.

Choose your agent. Its page says how to add the program, how to see that the agent found
it, how to add the skill, and how to take both out again.

- [Claude Code](agents/claude-code.md)
- [Claude Desktop](agents/claude-desktop.md)
- [Codex](agents/codex.md)
- [Cursor, now Grok Build](agents/cursor.md)
- [Grok Build in a terminal, the command `grok`](agents/grok.md)
- [VS Code with GitHub Copilot, and GitHub Copilot CLI](agents/vscode-copilot.md)
- [Visual Studio with GitHub Copilot](agents/visual-studio.md)
- [Google Antigravity](agents/antigravity.md)
- [Gemini CLI](agents/gemini-cli.md)
- [Windsurf (Devin Desktop)](agents/windsurf.md)
- [Cline](agents/cline.md)
- [Zed](agents/zed.md)
- [goose](agents/goose.md)
- [JetBrains IDEs, with Air, Junie or AI Assistant](agents/jetbrains.md)
- [Kiro](agents/kiro.md)
- [OpenCode](agents/opencode.md)
- [Any other agent that can use MCP servers](agents/other.md)

Then go on with [usage.md](usage.md).

## Update

When a new version is out, your agent tells you, once in a session: the program checks
once a day ([the daily version check](#the-daily-version-check)). `sc-blackbox-mcp
--version` and `sc-blackbox-mcp doctor` say it too. To update, type:

```
sc-blackbox-mcp update
```

Your agent may run it for you, but only after you said yes. It does this, and says each
step as it goes:

1. It asks GitHub for the newest release. If you have it already, it changes nothing.
2. It downloads the archive for your system and the release's `SHA256SUMS`, and refuses
   unless the archive's checksum is the one in `SHA256SUMS`, as in
   [Check your download](#check-your-download).
3. It takes the program out of the archive, writes it beside the old one and checks that
   it starts and prints the new version. Until then nothing was changed.
4. It puts the new program in the old one's place. On Windows a program that runs cannot
   be replaced, but it can be renamed: the old one becomes `sc-blackbox-mcp.old.exe`, and
   the next start of the server, or the next update, removes that file. So you need not
   close your agent first.
5. It brings the skill up to date in each skills folder that your agent's page names, if
   the copy there is the old version's own. A copy that you changed is left alone, and
   update prints the line that replaces it. If you uploaded the skill into Claude Desktop,
   upload the new one as step 3 of [its page](agents/claude-desktop.md) says.
6. It ends with `Done. Next: close your agent and start it again`. Do that, so that your
   agent starts the new version.

When something fails, update says what happened and what to do, and leaves the old
program as it was.

If you built from source, update changes nothing and tells you the steps instead: `git
pull` in the folder you cloned, then the `cargo install` line again.

Version 0.1.0 has no `update`, so from 0.1.0 you update by hand once, as below, or say
to your agent: `Update SC Blackbox for me. Follow the instructions at
https://blackbox.development.sc`.

To update by hand instead, close your agent and do the list for your system again, from
the download to `sc-blackbox-mcp --version`. On Windows, delete the folder
`sc-blackbox-mcp` in your Downloads folder first, and add ` -Force` to the end of the
`Move-Item` line so that it may replace the old program. Then run the line that adds the
skill, from your agent's page, once more with ` --replace` at the end, and start your
agent again.

### The daily version check

- **What it asks.** `https://blackbox.development.sc/latest.json`, a small file on the
  project's own site with the number of the newest version, its address and its day.
- **What it sends.** The request alone, with the header `User-Agent: sc-blackbox-mcp/`
  and the version. No ID, no cookie, nothing about you or your game. The site's host sees
  the request and the IP address it comes from, as with any visit, and no more. The site's
  [legal page](https://development.sc/legal/) says who that is.
- **When.** Once a day at most, when your agent starts the server. It runs beside the
  server, which does not wait for it, and gives up after 5 seconds. When the site cannot
  be reached, nothing is said and the server works as before.
- **What it keeps.** `version-check.json`, beside the settings file: when it last asked,
  and the newest version the site named.
- **How it reaches the site.** Through your system's own `curl`, which Windows 10 and 11,
  macOS and most Linux systems have: `%SystemRoot%\System32\curl.exe` on Windows,
  `/usr/bin/curl` or `/bin/curl` elsewhere. Without it the check stays quiet, and
  `sc-blackbox-mcp update` says to update by hand.
- **Switch it off** with either of these:

  ```
  sc-blackbox-mcp setup --version-check off
  ```

  or the environment variable `SC_BLACKBOX_VERSION_CHECK=off` where your agent starts the
  server. Off, the program asks no site. The command also removes `version-check.json`.
  With the variable that file stays, until you run the command or
  `sc-blackbox-mcp setup --forget`.
  `sc-blackbox-mcp setup --version-check on` switches the check on again.

`sc-blackbox-mcp update` is not part of the check: it reaches GitHub (`api.github.com`
and `github.com`) only when it is typed.

## Remove everything

1. Remove what the program stored. Do this first, while the program is still there:

   ```
   sc-blackbox-mcp setup --forget
   ```

   It removes your game's passphrase from your system's key store and deletes the
   program's settings file and the version check's `version-check.json`. If you never ran
   `sc-blackbox-mcp setup` and the server never ran either, it answers, on a Mac:

   ```
   No passphrase was stored in the macOS Keychain, and the game's profile was not chosen. Nothing to remove.
   ```

2. Take the program and the skill out of your agent: see "Remove it again" on
   [your agent's page](#add-it-to-your-agent).

3. Delete the program.

   - Windows, in PowerShell: `Remove-Item "$HOME\.local\bin\sc-blackbox-mcp*.exe"`. The
     `*` takes `sc-blackbox-mcp.old.exe` too, if an update left it there.
   - macOS and Linux: `rm ~/.local/bin/sc-blackbox-mcp`
   - Built from source: `cargo uninstall --root "$HOME/.local" sc-blackbox-mcp`, then delete
     the folder you cloned.

4. If you set the environment variable `SC_BLACKBOX_TELEMETRY_PASSPHRASE` yourself, remove
   it where you set it.

5. Capture files, which are recordings of telemetry that you asked for, are where you had
   them written. The program keeps no list of them. Delete them yourself.

6. If you switched telemetry on in the game only for this, switch it off: in the game,
   Options > Comms, FOIP, VR & Head Tracking, set **Game Telemetry** to **No**.

The program writes nothing else to your computer: no log files, and no cache besides
`version-check.json`.

## What was tried

This page was written on 2026-12-18 on a Mac, before the first release, and checked again
with release 0.1.0 the same day.

- Tried on macOS: the checksum check, with a stand-in list and with the release's
  `SHA256SUMS`; the download of the macOS archive from the release with `curl -fLO`;
  unpacking; the download mark and taking it off; `--version`; `doctor`; the build from
  source; writing the skill into a scratch folder, and again with `--replace`;
  `gh attestation verify` with the release's macOS archive.
- Not tried: anything on Windows or Linux by a person (the tests run on both with every
  change), a download through a browser, the windows that Windows and macOS show for an
  unsigned program, and `setup --forget` with a real key store. Its answer above was printed
  in a test that puts a stand-in in the key store's place.

The parts on `sc-blackbox-mcp update` and the daily version check were written on
2026-12-19 on a Mac (Apple silicon), before the release that brings them.

- Tried on macOS: `sc-blackbox-mcp update` from a build that called itself 0.0.9, in a
  scratch home folder: it found release 0.1.0, checked the archive against `SHA256SUMS`,
  put the release's own program in its place (the same bytes as in the archive) and
  brought the skill in `.claude/skills` up to date; then `update` again with the newest
  version, which changed nothing; and `update` from a `cargo build` and from a `cargo
  install`, which changed nothing and printed the steps for a build from source. The
  program's own readers took the same program out of each of the four archives of
  release 0.1.0 as `tar` and `unzip` do, and found each archive's checksum in its
  `SHA256SUMS`. The
  daily check, with the system's curl, against `blackbox.development.sc` before
  `latest.json` was there: the site answered 404, and nothing was said. With a newer
  version in `version-check.json`: the notice in the first tool answer and not in the
  second, the line of `--version` on standard error, the lines of `doctor`, and
  `setup --version-check off` and `on`.
- Tried by the tests on Windows, macOS and Linux with every change: the checksum refusal,
  the program put in place while the old one runs (on Windows by renaming the old one
  first), the removal of what an update leaves, and a whole update with a stand-in for
  GitHub. The tests reach no site.
- Not tried: an update on Windows or Linux by a person, an update in a folder where the
  person may not write, an answer of `latest.json` from the site itself (it is served from
  the next release of the site on), and a system without curl.
