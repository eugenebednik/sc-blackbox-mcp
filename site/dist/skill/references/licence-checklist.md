---
title: The licence as a checklist
summary: Read this before you design an app and again before you hand it over. Sections 3, 4 and 5 of CIG's licence as questions to answer, each with the licence's exact sentence.
order: 30
---
# The licence as a checklist

CIG's licence for the SDK is the "Star Citizen Developer Terms and Licence", the file
`LICENSE` in the SDK. Sections 4 and 5 "apply when you develop, test, distribute or operate a
tool that connects to Star Citizen, even if you distribute it without connecting yourself"
(line 31). An app that reads telemetry is such a tool.

This is a reading aid for developers. It is no legal advice, and it does not replace the
licence. Read the text itself with `sdk_docs` and topic `licence`. The line numbers below
are lines of `LICENSE` in SDK release sc-5.0.4.

Answer every question with yes before you hand an app over.

## Section 3: branding and artwork

- [ ] **Has the app its own name, with no name of CIG's in it?**
  "Use your own name and branding. Describe compatibility in plain text." (line 23)
  The SDK's `TRADEMARKS.md` allows the plain text "for Star Citizen" or "compatible with the
  Star Citizen SDK", and forbids CIG's names and logos in a project's "name, icon, store
  listing or branding".
- [ ] **Does it say that it is unofficial?**
  "Mark public forks as unofficial. Make clear on community releases that your project is
  independent and neither endorsed nor supported by RSI or Cloud Imperium Games." (line 23)
  `TRADEMARKS.md` gives the line for a README: "This project is unofficial and independent.
  It is neither endorsed nor supported by Roberts Space Industries or Cloud Imperium Games."
- [ ] **Is it free of game artwork, logos and fonts?**
  "No game artwork or logos are licensed except as expressly stated here." (line 25)
  The one exception is for the icons inside "an official StarDeck build distributed by
  RSI". It does not reach your app: "Keep them out of repositories, forks, community builds
  and hardware bundles." (line 27)

## Section 4: approved interfaces and player control

- [ ] **Is the developer an adult, with an account of their own where one is needed?**
  "You must be at least 18 and of legal age where you live. Accept these terms before
  integrating. Where an account is needed, use your own valid RSI account in good standing.
  Never collect players’ passwords or share credentials." (line 35)
  The app never asks for the player's RSI password. The telemetry passphrase is not an
  account password, but treat it with the same care: see the guide `passphrase`.
- [ ] **Does it reach the game only through the telemetry service, as documented?**
  "RSI gives you limited, worldwide, non-exclusive, non-transferable, royalty-free
  permission to build, test, distribute and operate free Star Citizen integrations through
  interfaces RSI expressly designates for third-party use. Follow the published limits,
  fields, purposes and commands for each version." (line 37)
- [ ] **Does it show data only to the player it concerns?**
  "The player controls each action. Display only permitted data to the player it concerns."
  (line 39)
- [ ] **Is every action started by the player, one press for one action?**
  "Send only documented commands that the player deliberately initiates, including through
  a physical button or accessible input." (line 39)
- [ ] **Can a change in telemetry never send an action?**
  "A display may update automatically in response to telemetry. That update must never
  trigger a gameplay action." (line 39)
- [ ] **Does it automate nothing and go around nothing?**
  "Do not automate gameplay, use bots or prohibited macros, change game files or game state
  directly, bypass security, intercept communications, scrape services, connect to
  unofficial servers or access hidden data or other players’ information." (line 41)
  So: no timers or loops that send actions, no reading of the game's memory, no writing to
  the game's files, no other players' data.
- [ ] **Does it keep its load on the game small, and stay out of gambling?**
  "Do not overload services, distribute malware, interfere with players or enable gambling,
  betting, lotteries or raffles." (line 41)
  So: one stream, the SDK's waits between retries, no retry loops (guide `connection`).
- [ ] **Does the README say, before the install steps, what it does, what it cannot do and
  how it uses data?**
  "Before installation, explain what the tool does, its limitations and how it uses data.
  Give a support and privacy contact." (line 43)
- [ ] **Does it name a support and privacy contact?** (the same sentence, line 43)
- [ ] **Were third-party rights and the Rules of Conduct checked?**
  "Check third-party rights, comply with applicable law and follow RSI’s Rules of Conduct."
  (line 43)
  So: check the licence of every library, font and picture the app uses.

## Section 5: player data and security

- [ ] **Does it read and keep only what its function needs?**
  "Process only what the player needs for their chosen function." (line 49)
- [ ] **Does telemetry stay on the player's device and connected local peripherals?**
  "Keep telemetry on the player’s device and connected local peripherals unless the
  documentation expressly permits a specific transfer and the player enables it." (line 49)
  No document permits sending telemetry to a service on the internet. For a phone, a tablet
  or a second computer, read the guide `other-devices`.
- [ ] **Is no player data sold, pooled, used to track or profile, or used for
  advertising?**
  "Do not sell player data, pool telemetry across players, track, profile or re-identify
  players, or use their data for advertising." (line 49)
  So: no shared server, no statistics across players, no leaderboard fed by telemetry.
- [ ] **Does it say what it does with data, who gets it, how long it is kept and how to
  delete it?**
  "Each party is responsible for its own processing. Explain purposes, recipients, retention
  and deletion. Establish a lawful basis, obtain required consent and respect individual
  rights." (line 51)
- [ ] **Is stored and sent data protected, and are secrets out of the code and the
  builds?**
  "Secure stored and transmitted data, restrict access, keep secrets out of public code and
  client builds, replace compromised keys and fix vulnerabilities promptly." (line 53)
  So: the passphrase is in no file of the project, no log and no error text. The SDK's
  document says the same: "Don't log or store the passphrase in clear text."
  (`docs/rust-crates.md`, lines 145 to 146)
- [ ] **Does the developer know what to do after an incident?**
  "Report incidents privately through RSI Support without undue delay and within 24 hours
  of becoming aware of an actual or reasonably suspected compromise that puts players, RSI
  or the game at risk." (line 55)
  Privately means: not in a public issue tracker.

## Also, from sections 1 and 2

- [ ] **Is it for Star Citizen only?**
  "Use the materials and adaptations only for Star Citizen. Use in another title, including
  Squadron 42, or in a general-purpose product needs RSI’s prior written permission."
  (line 11)
- [ ] **Do copies of SDK files carry the licence and notices, with changes marked?**
  "Include this licence and required notices with every copy. Identify changes." (line 13)
  So: keep `LICENSE` and `NOTICE` beside copied schema files, unchanged.
- [ ] **Is everything free?**
  "Keep the tools, documentation, applications and all features free. No fees, advertising,
  sponsorship, paywalls, paid bundles or tied purchases." (line 17)
  Donations have rules of their own in line 19: read them before you add a donation link.

## What the licence does not say

No document of CIG's says whether a phone on the player's home network counts as a
"connected local peripheral". The guide `other-devices` says what follows from that.

Whether a request typed or spoken to an assistant counts as an action "the player
deliberately initiates" is not said either. This server sends no action to a real game
without a confirmation by the person in a window on their own screen, one action at a time.
