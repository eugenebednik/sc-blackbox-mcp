# SC Blackbox in JetBrains AI Assistant and Junie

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

The IDE keeps this entry in its own settings. The documentation names no file for it.

### Junie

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

## 2. See that it is connected

- AI Assistant: on the same settings page, the **Status** column shows the connection.
  Click the icon in that column to see the server's tools.
- Junie: type `/mcp`. It lists `sc-blackbox` with its status, and `/mcp sc-blackbox` shows
  its tools.

## 3. Add the skill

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

## Remove it again

- AI Assistant: on the settings page, clear the checkbox of `sc-blackbox` and click
  **Apply**. That stops the server. The documentation describes no step that deletes the
  entry; if the page offers a remove button for the selected server, use it.
- Junie: delete the entry `sc-blackbox`, and only that entry, from `~/.junie/mcp/mcp.json`.
- AI Assistant's rules: delete `.aiassistant/rules/sc-blackbox.md` in each project you made
  it in.

Delete the skill's folder:

- macOS and Linux: `rm -r "$HOME/.junie/skills/sc-blackbox"`
- Windows, in PowerShell: `Remove-Item -Recurse "$HOME/.junie/skills/sc-blackbox"`
