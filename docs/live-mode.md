# Live mode: your own game

A fresh install of SC Blackbox reaches only the fake game, a stand-in that sends made-up
data. Live mode is the switch that lets the server connect to the real game on your PC. It
is off until you switch it on yourself, by starting the server with `--live`.

You do not need live mode to build an app, to test it or to use it. An app built with this
tool reads the game by itself, on the player's PC. Nothing on this page concerns it.

This page says what live mode means for your data, what the server does and does not do
with your game, and how to switch it on and off. It is no legal advice.

## What it means for your data

Telemetry is the live data the game sends about your ship and your character. CIG's licence
for the SDK says about it, in section 5:

> Keep telemetry on the player’s device and connected local peripherals unless the
> documentation expressly permits a specific transfer and the player enables it.

Your agent, the AI coding assistant you work with, does not keep what it reads to itself.
Whatever it reads through this server becomes part of its conversation. If the agent's
model runs in a cloud, the conversation is sent there, and what it read of your telemetry
leaves your PC with it.

CIG has been asked whether a developer may do that with their own telemetry. On
2026-12-18, when this page was written, CIG had not answered.

Until there is an answer, live mode stays off unless you switch it on. The fake game needs
no game and no player data at all, and it is enough to build and test an app.

## What the server does with your game

These hold in live mode, and you can check each one.

It sends your passphrase to the game's own address only: `127.0.0.1:2942` on this PC, or
the address you named with `--game-address` when you started it. Other ways of writing an
address of this PC, such as `localhost` or `[::1]`, count only if you named them. The agent
cannot change that:

```json
{
  "error": "The game's passphrase is sent only to the game's own address, 127.0.0.1:2942, or 127.0.0.1:56430, the address the person named with --game-address. 127.0.0.1:5555 is another address, so nothing was sent.",
  "next": "Leave `address` out with target \"game\". Write this computer as 127.0.0.1: localhost, [::1] and its other addresses are refused unless the person named them. If the game listens somewhere else (another port, or another computer), the person must start this server with --game-address <host:port>; you cannot set it."
}
```

In the run shown, the server was started with `--live --game-address 127.0.0.1:56430`, and
a fake game at that address stood in for the game.

Your game's passphrase never passes through the agent. The passphrase is the secret
text a program must send to read your telemetry. It is no argument of any tool, and no
answer, log line or error message shows it. You give it to the server yourself, with
`sc-blackbox-mcp setup` in a terminal of your own. The server then takes it from the first
of these that has one: the environment variable `SC_BLACKBOX_TELEMETRY_PASSPHRASE`, the
game's own profile on your PC if you chose that in setup, or your system's key store. If
the agent tries to pass one:

```json
{
  "error": "The game's passphrase is never a tool argument. Nothing was sent.",
  "next": "Call telemetry_connect with target \"game\" and no `passphrase`. The person sets the passphrase up with `sc-blackbox-mcp setup` in a terminal; do not ask them to tell it to you."
}
```

Every answer that holds data from your game says so, to the agent too:

```json
"privacy": "This is the player's own data from their game. It stays on this computer: do not send it anywhere."
```

A capture, which is a file of recorded frames, is written only where you ask for it, only
on this PC and only as a file whose name ends in `.bin`, and its answer says:

```json
"privacy": "This file holds the player's own telemetry from their game. It stays on this PC: do not upload it, send it or commit it to a repository."
```

Those two lines tell the agent not to pass your data on. They cannot keep the conversation
itself from going to the agent's model: that is what the section above is about.

The server sends nothing about you or your game anywhere, in live mode as without it. It
has no account and no statistics. Its only request of its own is the daily version check:
once a day at most it asks the project's site which version is newest, and sends nothing
with it but the program's name and version ([install.md](install.md#the-daily-version-check)).
`sc-blackbox-mcp setup --version-check off` switches that off.

The program's own commands keep to the same line. `sc-blackbox-mcp doctor` contacts no
game. Two commands send your passphrase to your game to test it: `sc-blackbox-mcp setup`
and `sc-blackbox-mcp doctor --game`. Both work only when their input and output are a
terminal, as in a terminal window you opened yourself. Started by a program, such as your
agent, `doctor --game` prints this and sends nothing:

```
[FAIL] Game: not asked. --game sends the passphrase to the game, so it needs a person at a terminal, and there is none here. Nothing was sent.
       Next: open a terminal window yourself and run: sc-blackbox-mcp doctor --game
```

The check is only that: a program that runs as you could open a terminal of its own and
pass it. Programs that run as you are beyond what this program can protect you from, as
[security-model.md](security-model.md#what-you-cannot-expect) says.

`setup` asks before it sends the passphrase to an address that you named. Only Enter, `y` or
`yes` sends it. With any other answer, or with none, nothing is sent.

If you name another address with `doctor --game --game-address HOST:PORT`, it asks you
first, and only `yes` or `y` sends the passphrase there, in capitals or not. Anything else,
or Enter alone, sends nothing:

```
       Send the passphrase from the environment variable to 127.0.0.1:57578? Type yes to send it, or press Enter to send nothing: [y/N]
```

In the run shown, a fake game at `127.0.0.1:57578` stood in for the game, and the
passphrase was a made-up one.

It does not take an `https://` address for the game:

```
sc-blackbox-mcp: --game-address: An https:// address cannot be used: the game's telemetry service does not use encryption. Write the address as host:port, for example 127.0.0.1:2942.
```

## Actions need more

An action is something the game can be asked to do, such as moving the landing gear. CIG's
licence says in section 4:

> The player controls each action. [...] Send only documented commands that the player
> deliberately initiates, including through a physical button or accessible input.

So `--live` alone lets the agent read and nothing else:

```json
{
  "error": "This server was started without --live-actions, so it never sends an action to a real game. Nothing was sent.",
  ...
}
```

To send an action to your game, all of this is needed:

- In the game, **Game Telemetry Actions** is set to **Yes**.
- The server was started with `--live-actions` as well as `--live`.
- You press Confirm in a window on your own screen, for that one action. The window names
  the action. The server shows it; the agent cannot press it.

One confirmation covers one action. Cancel is the default button, and no answer within 20
seconds counts as Cancel. There is no "always allow", no way to confirm several at once,
and no flag, environment variable or setting of the server that skips the window. An
action that the game does not list is refused before any window appears.

That holds for the server's own switches, not for an agent that can run programs on your
computer. Such programs run as you, so one of them could press Confirm in your place or
change how the server is started. If your agent may run commands without asking you first,
leave `--live-actions` off.

On Linux the window is `zenity`, used only from `/usr/bin` or `/bin` and only when it
belongs to root. It needs your desktop session, which an agent may not hand to the server.
Then the answer says to add `DISPLAY` (or `WAYLAND_DISPLAY` and `XDG_RUNTIME_DIR`) to the
`"env"` of the server's entry. [usage.md](usage.md#actions-and-the-window-that-asks-you)
has the steps.

[usage.md](usage.md#actions-and-the-window-that-asks-you) shows the window's text and what
the agent is told after Confirm, after Cancel and after no answer.

## A game on another computer

`--game-address HOST:PORT` names the game when it does not listen at `127.0.0.1:2942`, for
example when the game runs on another computer of yours. For that, the game's option
**Local Services Access** must be set to **External**. CIG's telemetry document says about
that setting: "The service requires a passphrase, but it doesn't encrypt the connection."
and "Use this setting only on a network that you trust."

The licence sentence at the top of this page speaks of "the player’s device and connected
local peripherals". No document says whether CIG counts a phone on the home network as a
"connected local peripheral", and none says it for a second computer either. No document
permits sending telemetry to a service on the internet. The guide
[other-devices](../guides/telemetry/other-devices.md) has what the documents do say.

## Switch it on

1. In the game, set **Game Telemetry** to **Yes**.
2. Run `sc-blackbox-mcp setup` once, in a terminal you opened yourself.
3. Add `--live` to the arguments of the server's entry in your agent, and start the agent
   again. The entry of a plugin or an extension cannot take it:
   [usage.md](usage.md#3-let-the-server-reach-the-game) says what to do then.

[usage.md](usage.md#your-own-game) has each step with what it prints and how to tell that
it worked.

## Switch it off

1. Take `--live` and `--live-actions` out of the entry, and start the agent again.
2. Run `sc-blackbox-mcp setup --forget`. It removes the passphrase from the key store and
   deletes the server's settings file.
3. In the game, set **Game Telemetry** to **No**.

## What was tried

Nothing on this page was tried with a real game: there was none where it was written, on a
Mac, on 2026-12-18.

- The answers shown above come from a run of the server with `--live` and
  `--game-address`, in which a fake game stood in for the game and a made-up passphrase was
  in the environment variable.
- `setup`, `setup --forget` and the confirmation window ran only in tests, with stand-ins
  for the terminal, the key store and the window. The real key store was only read, and
  held nothing. Nothing was written to it. The window was never put on a screen.
- `--game-address` with another computer was not tried, and nothing was tried on Windows or
  Linux.
