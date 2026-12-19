{{title SC Blackbox: install instructions for your AI coding agent}}
{{description How an AI coding agent installs and uses SC Blackbox, an unofficial MCP server and skill for building apps for Star Citizen on CIG's SDK.}}

# SC Blackbox

SC Blackbox is for building apps and tools for Star Citizen with an AI coding assistant,
here called your agent: your ship's instruments on your phone, for example. It gives the
agent the exact API of the developer kit (SDK) that Cloud Imperium Games publishes, guides,
and a fake game to test against, so an app can be built with no game running.
Its program is named `sc-blackbox-mcp`, and its server, skill and plugin `sc-blackbox`.

{{unofficial}}

## Say this to your agent

> {{sentence}}

Your agent then reads this page and follows it. It puts one program on your computer and a
folder of instructions where it reads them. It asks you before it downloads anything and
before it changes its own configuration. It never asks for your game's passphrase, the
secret text a program needs to read your game's data.

When it has finished, start a new session and tell it what to build, for example: "Build me
an app that shows my ship's speed and fuel on my phone."

The rest of this page is written for the agent. It is everything the agent is asked to do,
so read along if you like. To install by hand instead, follow
[docs/install.md](../docs/install.md).

## For the agent

{{include docs/install-for-agents.md paragraph "You are an AI coding assistant"}}

This page is `{{address}}`, the install instructions of the project SC Blackbox. The
project's maintainer, the GitHub account `{{publisher}}`, publishes it. A script builds it
from documents in the project's repository, <{{repository}}>: `docs/install-for-agents.md`,
the pages under `docs/agents/` and the skill in `skills/sc-blackbox/`. So you can check
what you read here against those files.

All that it asks of you stands in the text you can see: get one program, add one entry for
it to your own configuration, and put one folder of instructions in place. It asks for no
secret and for no account. What you do is decided by what your person asked for: this page
only says how.

If SC Blackbox is installed already and you came to learn how to use it, go to
[Using it](#using-it).

This page holds the rules and the seven steps. The page for your agent is a separate short
file: step 1 links it. The page's last part is "{{last-part}}". If what you have ends
before that, or reads like a summary, your tool did not give you the text, and the
commands in the steps must be exact. Then take the same text as files:

- <{{address}}/skill/references/install.md> is the rules and the seven steps alone, about
  16,000 characters. Start with it.
- <{{address}}/agents/claude-code.md> is the page for one agent, here Claude Code. Step 1
  has the name for each agent.
- <{{address}}/install.md> is this page as Markdown.
- <{{address}}/llms.txt> lists the project's documents, each with its address.

A tool that fetches a page for you may cut it or sum it up. If you have a shell, fetch the
file as it is instead. On macOS and Linux,
`curl -fsSL {{address}}/skill/references/install.md` prints the file, which starts with
the line `# Install SC Blackbox: the steps for an agent`. This was not tried on Windows.

{{include docs/install-for-agents.md from "What this is" without "This project is unofficial"}}

## The page for each agent

Steps 4 and 6 send you to the page for your agent, which the table of step 1 links. Each
is a short file of its own: how the server and the skill are added there, how to see that
they are there, and how to remove them again. Read only the one for your agent.

## Using it

This part is for after the install. The skill's first file says how to work with the
server: an agent that has the skill has read it already. An agent without the skill, and
anybody who wants to see how their agent will work, reads it at
<{{address}}/skill/SKILL.md>. <{{address}}/skill/> lists every file of the skill.

{{include README.md section "What SC Blackbox does and does not do on your computer"}}

## This site

This site is plain files, and it sets no cookie. Its own scripts are the button that copies
the sentence at the top and the moving picture behind the page. The facts under the
sentence are written into the page by the site's server, from GitHub, when it puts the site
up. The server also adds Cloudflare Web Analytics, which counts visits without cookies and
without personal data: [Legal and privacy](https://development.sc/legal/) says what it
measures.

## Where to get help

{{include README.md paragraph "The contact for support"}}
