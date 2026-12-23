# SC Blackbox in JetBrains IDEs: Air, Junie and AI Assistant

How to add the SC Blackbox server and its skill to the JetBrains IDEs, see that they are
there, and remove them again. Do the part for the one that you use:

- **JetBrains Air**: the place for agents in the IDE now, and the part to take if you are not
  sure. IDE version 2026.3 brings it. For 2026.2 you install it from JetBrains Marketplace. It
  is not there for Android Studio. JetBrains' own agent, Junie, runs in it.
- **Junie in a terminal**: the program `junie`.
- **AI Assistant**: the older chat in the IDE. It gets no updates after 8 January 2027. The old
  Junie plugin stops working on that day.

An MCP server is a helper program that an AI coding assistant starts and talks to. This
one talks over its standard input and output ("stdio"): the assistant starts it as a local
program, and no network port is opened.

Checked against the official documentation on 2026-12-23:

- Air in the IDEs: <https://www.jetbrains.com/help/air/air-in-ides-overview.html>
- MCP and skills in Air: <https://www.jetbrains.com/help/air/air-in-ides-extend-agent-capabilities.html>
- Moving from AI Assistant to Air: <https://www.jetbrains.com/help/ai-assistant/switch-to-air.html>
- Junie in Air: <https://junie.jetbrains.com/docs/junie-in-air.html>
- The old Junie plugin: <https://plugins.jetbrains.com/plugin/26104-junie-the-ai-coding-agent-by-jetbrains>
- MCP in Junie: <https://junie.jetbrains.com/docs/junie-cli-mcp-configuration.html>
- Skills in Junie: <https://junie.jetbrains.com/docs/agent-skills.html>
- MCP in AI Assistant: <https://www.jetbrains.com/help/ai-assistant/mcp.html>
- Agents in AI Assistant: <https://www.jetbrains.com/help/ai-assistant/agents.html>
- Skills in AI Assistant: <https://www.jetbrains.com/help/ai-assistant/agent-skills.html>
- Rules in AI Assistant: <https://www.jetbrains.com/help/ai-assistant/configure-project-rules.html>

Not run: no JetBrains IDE with these agents is installed on the computer this page was
written on, a Mac.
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

The IDE needs the program's full path. This prints it:

- macOS and Linux: `command -v sc-blackbox-mcp`
- Windows, in PowerShell: `(Get-Command sc-blackbox-mcp).Source`

If it prints nothing, the shell does not find the program by its short name. Installed by
this project's steps, it is the file `.local/bin/sc-blackbox-mcp` in your home folder.

Below, `PROGRAM` stands for the full path. Write the real path in its place. In a JSON file
on Windows, write each `\` of the path twice:
`C:\\Users\\you\\.local\\bin\\sc-blackbox-mcp.exe`.

## 1. Add the server

The entry is the same in all three. It has no `--live`, so the server reaches only the fake
game. That is all you need to build and test an app. Who may add `--live` or
`--live-actions`, and when, is written in the guide `getting-started`, under "Rules that
always apply"; `sc-blackbox-mcp --help` says what they do.

### JetBrains Air

1. Open **Settings**, then **AI**, then **Air**, then **MCP Servers**. In version 2026.2,
   **Air** is under **Other Settings** instead of **AI**.
2. Click **Edit MCPs**. That opens the file `mcp.json` in the folder `.jetbrains/mcp` of your
   home folder (`~/.jetbrains/mcp/mcp.json`).
3. Add the entry `sc-blackbox` to `mcpServers`. If the file is empty, this is the whole file.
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

4. Save the file. On the settings page, click the reload button: `sc-blackbox` is in the list,
   with its checkbox on. Click **OK**.
5. Start a new session, on your own computer. Air gives it the server. A session that you run
   in the cloud reaches neither the server nor the fake game here.

### Junie in a terminal

Junie in Air has the server from the part above. For the program `junie`, add the entry to the
file `mcp.json` in the folder `.junie/mcp` of your home folder (`~/.junie/mcp/mcp.json`).
Create the file if it is not there. If it already has servers, add only the entry beside them:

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

### AI Assistant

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
6. If you use an agent in the chat, such as Claude Agent or Codex, open **Settings**,
   **Tools**, **AI Assistant**, **Agents** and switch on **Pass custom MCP servers**. Without
   it, the agent does not get the servers of this list.

## 2. See that it is connected

- JetBrains Air: ask in the new session: "Call sdk_overview from sc-blackbox." If the agent is
  Junie, `/mcp` lists the server too, and `/mcp sc-blackbox` shows its tools.
- Junie in a terminal: type `/mcp`. It opens a list with `sc-blackbox` and its status. `Active`
  means that it is connected.
- AI Assistant: on the same settings page, the **Status** column shows the connection.
  Click the icon in that column to see the server's tools.

## 3. Add the skill

If you put the skill into `~/.agents/skills` for another agent, Junie has it already: it reads
that folder too. Other agents that you run in Air read their own skills folder: for Claude
Agent do step 3 of [claude-code.md](https://blackbox.development.sc/agents/claude-code.md), for Codex step 3 of [codex.md](https://blackbox.development.sc/agents/codex.md).

A skill is a folder of instructions that the agent reads when a task calls for it. This one
tells it how to build an app with the server. The program writes it:

```
sc-blackbox-mcp skill "$HOME/.junie/skills"
```

It answers `Wrote the skill sc-blackbox to`, then the folder, then how many files are new.
The skill is now in `~/.junie/skills/sc-blackbox`.

After you update the program, run the same line again: it says which files differ, and
changes nothing until you add `--replace`.

That is Junie's folder for skills, in Air and in a terminal. `/skills` there lists it.

### The skill in AI Assistant

In its chat, only Claude Agent and Codex use skills. Write the skill with the line above. Then
open **Settings**, **Tools**, **AI Assistant**, **Skills**, click **Skills Settings**, then
**Manage Skill Directories**, and add the folder `.junie/skills` of your home folder under
**Global**. Select `sc-blackbox` in the list and click **Install**.

The plain Chat mode has no skills. The server gives it the same rules and guides through its
own tools, starting with `sdk_overview`. To give it the short guidance as well, put the block
from [agents-snippet.md](https://blackbox.development.sc/skill/references/agents-snippet.md) into a rules file of the project. The Chat mode
reads its rules from Markdown files in the folder `.aiassistant/rules` of the project:

1. Open **Settings**, then **Tools**, then **AI Assistant**, then **Rules**.
2. Click **New Project Rules File** and give it the name `sc-blackbox`. That makes the file
   `.aiassistant/rules/sc-blackbox.md` in the project.
3. Paste the block into it. In the file's editor, set the rule's type to **Always**, so that
   every chat in the Chat mode gets it.

The documentation names no rules file for all projects, so do this in each project in which
you build an app. The agents in the chat do not read these rules. For one that uses no
skills, such as GitHub Copilot, put the block into the file `AGENTS.md` in the project's
folder.

## Remove it again

- JetBrains Air: click **Edit MCPs** as in step 1, delete the entry `sc-blackbox`, and only that
  entry, save, and click the reload button.
- Junie in a terminal: delete the entry `sc-blackbox`, and only that entry, from
  `~/.junie/mcp/mcp.json`.
- AI Assistant: on the settings page, select `sc-blackbox`, click **Remove**, then **Apply**. If
  you installed the skill there, uninstall it on the page **Skills**.
- AI Assistant's rules: delete `.aiassistant/rules/sc-blackbox.md` in each project you made
  it in. If you copied the block into `AGENTS.md`, delete it there: it is everything between
  the lines `<!-- sc-blackbox: start -->` and `<!-- sc-blackbox: end -->`.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.junie/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.junie/skills/sc-blackbox"`
