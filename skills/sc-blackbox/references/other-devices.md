---
title: A phone, tablet or second computer
summary: Read this before you design an app that shows telemetry on another device of the player's. What CIG's documents say, what follows for the app, what no document says, and what to do when the phone cannot open the page.
order: 80
---
# A phone, tablet or second computer

This guide is for an app that shows the player's own telemetry on the player's own phone,
tablet or second computer. It is no legal advice.

Nothing here was tried with a real phone, on a real home network, on Windows or with a
real game. The example named below was run on a Mac against the fake game, and its page was
opened from that same Mac.

## What CIG's documents say

**The licence, section 5:** "Keep telemetry on the player’s device and connected local
peripherals unless the documentation expressly permits a specific transfer and the player
enables it." (SDK, `LICENSE`, line 49)

**The telemetry document** describes one way for another device to read telemetry: the
game's option **Local Services Access**. "**Local Only**: accept connections from this
computer only (`127.0.0.1`). **External**: accept connections from all network interfaces
(`0.0.0.0`)." The default is Local Only (SDK, `docs/telemetry-service.md`, line 59). It
comes with this warning (lines 63 to 69):

> "The service requires a passphrase, but it doesn't encrypt the connection. If you set
> Local Services Access to External, a device on the network path can read the passphrase
> and your telemetry. With the passphrase, any device that can reach your computer on the
> service port can read your telemetry. If you also turn on trigger actions, that device
> can send game actions. Use this setting only on a network that you trust."

**What no document says:**

- No document permits sending telemetry to any service on the internet.
- No document says whether CIG counts a phone on the home network as a "connected local
  peripheral".

Do not say or write that CIG approved or allows an app of this kind. Say what the two
documents say.

## What follows for an app

1. **The home network only.** The telemetry goes from the player's PC to the player's own
   device over the network at home, and nowhere else.
2. **Nothing through the internet.** No internet server, no cloud service, no account.
3. **Nothing to other people.** The player's own devices only.
4. **The player switches it on.** Until then the app sends nothing to any other device.
5. **Before it is switched on, the app tells the player what is sent where.** Which values,
   to which devices, over which network, and that the connection is not encrypted.
6. **A page served on the home network is protected**, with a pairing code or something
   like it, because of CIG's warning: without it, any device on that network could read
   the page.
7. **The app tells the player the open point, in one sentence**, before they switch it on:
   "No CIG document says whether a phone on your home network counts as a connected local
   peripheral."

For you, the agent: say point 7 to the person too, once, when they ask for an app of this
kind. Then build it as they decide.

## How this project's example does it

`examples/phone-dashboard` is a program for the gaming PC that reads the telemetry there
and serves one page to the home network. You have its files already: the guide
`building-apps`, under "Where the example's files are", says where. It is worked through in
that guide.

- The game's own option stays at **Local Only**. The program connects to `127.0.0.1` on
  the PC, and the passphrase never leaves the PC.
- It listens on one address of the PC, and only on an address of a private network
  (10.x.x.x, 172.16.x.x to 172.31.x.x, 192.168.x.x). It answers a request only when it
  comes from such an address or from the PC itself.
- Before it serves anything it prints what it will do and waits for Enter. From a run:

  ```
  What you should know
    - The page is not encrypted, like the game's own telemetry. Others on the same
      network could read it. Use this only on a network that you trust, such as your own
      at home.
    - Nothing is sent to the internet. There is no account and nobody's server.
    - The page only shows values. It cannot do anything in the game.
    - CIG's licence asks to keep telemetry on the player's device and connected local
      peripherals. No CIG document says whether a phone on your home network counts as
      one. You decide whether to switch this on.
  ```

- A device sees values only after the player typed the pairing code from the PC's window
  into the page: 6 digits, good for one device and for 5 minutes. A device that types 5
  wrong codes waits 30 seconds, twice as long each time it does so again, up to an hour;
  other devices need not wait. At most 8 devices are paired. Before that, the page's data
  address answers `401` "This device is not paired."
- The page only shows values. It has no button that sends an action.
- When the program stops, it serves nothing any more.

## When the phone cannot open the page

On a Windows gaming PC this is the likeliest first failure, and nothing on the phone says
why. So the app's README has a part "If the phone cannot open the page" with the points
below, and when the app serves on the home network, it says the first two itself, before
the pairing code. These are the points of the example's README, for a program run with
Node.js:

- **The same Wi-Fi.** The phone must be on the same Wi-Fi as the PC. "A guest Wi-Fi often
  keeps devices apart."
- **The question of the Windows firewall.** The first time the program listens on the home
  network, Windows may ask about Node.js. "Allow it for private networks. If you chose
  otherwise: Windows Security > Firewall & network protection > Allow an app through
  firewall, and tick Node.js for Private."
- **A private network.** "Does Windows treat your network as private? Settings > Network &
  Internet, your connection, network profile: Private."
- **More than one address.** On a PC with more than one home-network address, the app
  says so when it starts, names the others, and takes `--host` to choose one.
- **The QR code.** If the camera does not read it, the player types the address from the
  app's window into the phone's browser, then the code.
- **The port.** If the port is taken, the app says so and takes another with `--port`.

The example's program says the first point ("On your phone, on the same Wi-Fi as this PC")
and the fourth, but not the second. When you copy it, add a line such as "If Windows asks
about Node.js, allow it for private networks, or the phone cannot open the page." Its
README, which has all six points, is not in the skill. None of this was tried on Windows
here.

## What to ask the person, and what to decide yourself

Ask:

- Is the other device theirs, and on the same network at home as the gaming PC?
- Do they want it switched on, after you told them points 5 and 7?

Decide without asking: everything in the list "What follows for an app". None of it is a
matter of taste.

If the person asks for something this guide rules out, such as a dashboard for a friend in
another house, a web site, or a cloud relay, say that no document of CIG's permits sending
telemetry to a service on the internet, quote the licence's sentence, and offer the
home-network version.
