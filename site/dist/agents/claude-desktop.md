# SC Blackbox in Claude Desktop

How to add the SC Blackbox server and its skill to the Claude Desktop app, see that they are
there, and remove them again.

**To build an app, use the Code tab of Claude Desktop, not a chat.** The Code tab is Claude
Code. In a session that runs on your computer it can write the app into a folder there and
run the app and its tests. Do step 1 below for the server, and run the line in step 3 of
[claude-code.md](https://blackbox.development.sc/agents/claude-code.md) for the skill. Then ask in the Code tab: "Call sdk_overview
from sc-blackbox." Steps 2 and 3 below are for chats.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-23:

- Local MCP servers: <https://modelcontextprotocol.io/docs/develop/connect-local-servers>
- Local MCP servers, Anthropic's page: <https://support.claude.com/en/articles/10949351-getting-started-with-local-mcp-servers-on-claude-desktop>
- What changed in Claude Desktop: <https://claude.com/docs/cowork/changelog>
- The Code tab: <https://code.claude.com/docs/en/desktop>
- Skills: <https://support.claude.com/en/articles/12512180-use-skills-in-claude>
- Uploading a skill: <https://claude.com/docs/skills/how-to>
- Code execution: <https://support.claude.com/en/articles/12111783-create-and-edit-files-with-claude>

Not run: nothing was changed in Claude Desktop on the computer this page was written on, a
Mac. The steps follow the documentation above. Nothing on this page was tried on Windows.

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

Claude Desktop needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place. In a JSON file
on Windows, write each `\` of the path twice:
`C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

## 1. Add the server

1. In Claude Desktop, open the Claude menu, then **Settings...**, then **Developer**, and
   click **Edit Config**. That opens the file `claude_desktop_config.json`:

   | System | File |
   |---|---|
   | macOS | `~/Library/Application Support/Claude/claude_desktop_config.json` |
   | Windows | the file that **Edit Config** opens |
   | Linux | `~/.config/Claude/claude_desktop_config.json` |

   On Windows, do not look for the file by hand. In 2026 Claude Desktop moved its data to
   another folder on most computers, and the MCP documentation still names the old one,
   `%APPDATA%\Claude`. Update Claude Desktop first: before version 19.56994.1 (22 December
   2026) a server that was written into the old folder may not start.

   If your settings have no **Developer**, you have their newer layout. It shows these servers
   under **Desktop app**, **Manage** beside **Extensions**, **Local MCP servers**. The
   documentation does not say where **Edit Config** is in it.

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

## 2. See that it is connected

In a chat, click "Add files, connectors, and more" in the bottom-left corner of the message
box, move the mouse over **Connectors** and click **Manage connectors**. Select
`sc-blackbox` in the list: it shows the server's tools.

If it is not there, look at the place in the settings where step 1 found **Developer** or
**Local MCP servers**: it shows whether the server is connected, and its log. The log is the
file `mcp-server-sc-blackbox.log` in `~/Library/Logs/Claude` (macOS),
`%LOCALAPPDATA%\Claude\logs` (Windows) or `~/.config/Claude/logs` (Linux). The MCP
documentation names `%APPDATA%\Claude\logs` for Windows: if the file is not in the first
folder, look there.

## 3. Add the skill

For chats, a skill is uploaded as a ZIP file: they read no skills folder on your disk. Skills
need "Code execution and file creation" to be on under **Settings**, then **Capabilities**. In
the newer layout of the settings it is called "Create and edit files".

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

2. In Claude Desktop, click **Plugins** in the sidebar, or **Customize** and then **Skills** if
   your sidebar shows that. Click **Add**, then **Upload skill**, and choose
   `sc-blackbox.zip`. If the menu has no **Upload skill**, choose **Upload plugin**. If there is
   a **+** in place of **Add**, choose **Create skill**, then **Upload a skill**.

The skill is then in your list of skills. If its switch is off, turn it on. If a Team or
Enterprise plan shows you no upload, an owner of your organization has switched it off.

A skill that you uploaded is there in the Code tab too.

In a chat, a skill's commands do not run on your computer. The page on code execution says:
"When Claude executes code or creates files, it operates within an isolated, sandboxed
container." The server runs on your computer, so Claude can use its tools and its fake game.
But it cannot run the app it writes, or the app's tests, on your computer: it hands you the
files and the command that runs the tests, and asks you what they print.

Without the skill the server still works: it gives the same rules and guides through its own
tools, starting with `sdk_overview`.

## Remove it again

1. Open `claude_desktop_config.json` as in step 1, delete the entry `sc-blackbox` and only
   that entry, save, and restart Claude Desktop.
2. In the list of skills, click `sc-blackbox` to open it. Click "..." beside its switch, choose
   **Delete**, and confirm.
3. Delete `sc-blackbox.zip` and the folder `sc-blackbox` from your Downloads folder.
