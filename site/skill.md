{{title SC Blackbox: the skill, file by file}}
{{description Every file of the SC Blackbox skill with its address: the instructions that tell an AI coding agent how to build an app for Star Citizen with the SC Blackbox server.}}

# The SC Blackbox skill, file by file

A skill is a folder of instructions that an AI coding assistant, here called an agent,
reads when a task calls for it. This one tells an agent how to build an app for Star
Citizen with the SC Blackbox server. These are its files, exactly as the project's
repository has them in `skills/sc-blackbox/`. Start with
[SKILL.md](dist/skill/SKILL.md).

You need none of these addresses to install the skill. The program writes the same folder
with `sc-blackbox-mcp skill FOLDER`: step 6 of [the install steps](dist/) says how. The files are here for an agent that cannot run the program, so that it can
still read them.

The files under `references/sdk/` are copies from CIG's SDK. They are CIG's, and CIG's
licence covers them: `references/sdk/LICENSE` and `references/sdk/NOTICE` lie beside
them, unchanged, and `references/sdk/README.md` says what was copied from which release.
Every other file is this project's, under the MIT License in `LICENSE`.

{{unofficial}}

{{files}}
