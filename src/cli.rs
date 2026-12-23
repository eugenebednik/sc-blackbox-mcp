// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The commands for people: `serve`, `setup`, `doctor`, `mock`, `skill` and `update`.
//!
//! - `sc-blackbox-mcp` or `sc-blackbox-mcp serve [--live] [--live-actions]` runs the MCP
//!   server on standard input and output. An MCP client starts it this way.
//! - `sc-blackbox-mcp setup` gives the server the game's passphrase, one step at a time.
//!   It looks in the game's own profile first; when the person says yes, the server reads
//!   it there from then on and nothing is stored. Otherwise the person types it, with
//!   hidden input, and it is kept in the key store. `setup --forget` removes both.
//! - `sc-blackbox-mcp doctor` checks everything the server needs and says what to fix.
//! - `sc-blackbox-mcp mock` runs the fake game in the foreground, for a client under test.
//! - `sc-blackbox-mcp skill <folder>` writes the skill for agents, which is inside the
//!   program, into an agent's skills folder.
//! - `sc-blackbox-mcp update` puts the newest release in this program's place, and its
//!   skill where the old skill was ([`crate::update`]). It runs only when it is typed.
//! - `sc-blackbox-mcp setup --version-check off` switches the daily version check off
//!   ([`crate::version`]); `on` switches it on again.
//!
//! Everything that talks to a person goes through a [`Terminal`], everything that touches
//! the key store through a [`SecretStore`], and the game's profile is looked for only in
//! the places the [`Services`] give. So the tests run these commands with stand-ins and
//! never touch the real key store, a real game folder or the real settings file.

use std::{
    io::{self, BufRead, IsTerminal, Write},
    path::{Component, Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use clap::{Args, Parser, Subcommand};
use sc_telemetry_client::{
    connect, list_triggerable_actions, service_client, ClientError, Passphrase,
};
use sc_telemetry_mock::{sample_frames, ListActions, MockServer};
use sc_telemetry_proto::v1::TelemetryStreamRequest;

use crate::{
    api::Registry,
    confirm::Confirm,
    env::{parse_address, plain_text_warning, Env, GameAddress, DEFAULT_GAME_ADDRESS},
    game_profile::{self, Found, PlacesFn, Via},
    redact::{Redactor, ScrubbedWriter},
    secrets::{Secret, SecretStore, PASSPHRASE_ENV},
    server::BlackboxServer,
    settings::{Settings, SettingsFile},
    skill::{write_skill, SkillError, SKILL_NAME},
    telemetry::{
        capture::{check_on_this_computer, read_capture, REPLAY_PRIVACY},
        mock::{default_actions, DEFAULT_INTERVAL},
        scenario,
        status::{count_of_actions, passphrase_error, WHERE_IN_GAME},
        TelemetryModule, SDK_RELEASE,
    },
    update::{self, Updater},
    version::{
        day_of, DailyCheck, RecordFile, Switch, Version, LATEST_URL, RECORD_FILE, VERSION_CHECK_ENV,
    },
    web::Fetch,
    BUILD_TARGET, DISCLAIMER, VERSION,
};

/// The environment variable that sets how much the server logs to standard error.
pub const LOG_ENV: &str = "SC_BLACKBOX_LOG";

const SETUP_HELP: &str = "\
Run this once, in a terminal you opened yourself, on the computer the game runs on.

It looks for the passphrase in the game's own profile first. When it finds one, it asks
one question: use the game's own passphrase from now on? With yes, the server reads the
game's file each time it connects, and nothing is stored. Otherwise you paste the
passphrase, which stays hidden, and it is kept in your system's key store.

The passphrase is never shown and never passes through an assistant. At the end, setup
says how to start the server so that it may reach your game.

With --version-check off, setup does only this: it switches the daily version check off,
and asks nothing else. --version-check on switches it on again.";

const DOCTOR_HELP: &str = "\
Prints one line for each thing the server needs, marked [ok], [info] or [FAIL], with what
to do next under each [FAIL]. It tries the fake game and says where the game's passphrase
comes from (never the passphrase). The last line, Result, says what to do next. It
changes nothing.

Without --game it contacts no game and sends the passphrase nowhere. With --game it also
asks your game whether it accepts the passphrase. That sends the passphrase to the game,
so it runs only in a terminal you opened yourself. With --game-address it first asks you
whether the passphrase may go to that address.";

const MOCK_HELP: &str = "\
Use it to try a program of your own without the game. It prints the address it listens
at, on this computer only: point your program at that address. Without --capture it
sends a made-up flight of one minute and then repeats its last frame. With
--frames all_readings every reading of the SDK has data and every state takes each of its
values, so that you can see all of your screen. It lists every action that CIG publishes
and answers OK to each one; nothing happens in any game.

Examples:
  sc-blackbox-mcp mock --passphrase test-passphrase
  sc-blackbox-mcp mock --frames all_readings";

const UPDATE_HELP: &str = "\
It asks GitHub for the newest release. If it is newer than this program, it downloads
the archive for your system and SHA256SUMS, refuses unless the archive's checksum is the
one in SHA256SUMS, checks that the new program starts, and puts it in this program's
place. On Windows the old program is first renamed to sc-blackbox-mcp.old.exe, which a
later start removes. Then it writes the new skill where an unchanged copy of the old one
is, and says what to do next.

It runs only when you type it: the program never updates itself. A program you built
from source is left alone, and update tells you the git pull and cargo install steps.";

const SKILL_HELP: &str = "\
A skill is a folder of instructions that an AI coding assistant reads when a task calls
for it. This one tells the assistant how to build an app with this server. It is inside
the program, so it always fits the program's version.

FOLDER is your assistant's skills folder. The skill is written to the folder sc-blackbox
inside it. A file that is already there with other content is never replaced unless you
add --replace, and files that are not part of the skill are never touched.

Example, for the assistants that read the shared skills folder:
  sc-blackbox-mcp skill $HOME/.agents/skills";

/// What a person sees who starts the server in a terminal, where no MCP client talks to it.
const STARTED_BY_HAND: &str = "\
sc-blackbox-mcp is running as an MCP server and waits for an MCP client (an AI coding
assistant's program) to talk to it. Nothing more will appear here.
You do not start it by hand: the MCP client starts it, once it is in the client's
configuration.
Press Ctrl-C to stop. To check this install, run: sc-blackbox-mcp doctor";

const ABOUT: &str = "Development help for apps and tools built on CIG's SDK for Star Citizen: an MCP server with the API reference, a fake game to test against, and tools to inspect telemetry.";

const AFTER_HELP: &str = "\
MCP (Model Context Protocol) is the way an AI coding assistant uses helper programs such
as this one. The assistant's program, the MCP client, starts this server by itself: with
no command, the server runs on standard input and output and waits for the client. You
do not start it by hand.

To check an install, run `sc-blackbox-mcp doctor`.

A fresh install reaches only the fake game. A real game needs --live, and actions against
a real game need --live-actions as well; then each single action must be confirmed in a
window on your screen.

The game's passphrase is never given to an assistant. Run `sc-blackbox-mcp setup` once:
it finds the passphrase in the game's own profile, or lets you type it. The environment
variable SC_BLACKBOX_TELEMETRY_PASSPHRASE is the alternative.

Once a day at most, when an agent starts the server, the program asks
https://blackbox.development.sc/latest.json which version is newest, and sends nothing
about you. SC_BLACKBOX_VERSION_CHECK=off or `sc-blackbox-mcp setup --version-check off`
switches that off. `sc-blackbox-mcp update` installs a newer version.

This project is unofficial and independent. It is neither endorsed nor supported by
Roberts Space Industries or Cloud Imperium Games.";

/// The command line.
#[derive(Debug, Parser)]
#[command(
    name = "sc-blackbox-mcp",
    version,
    about = ABOUT,
    after_help = AFTER_HELP,
    args_conflicts_with_subcommands = true
)]
pub struct Cli {
    /// The command. Without one, the server runs.
    #[command(subcommand)]
    pub command: Option<Command>,

    /// The server's switches, when no command is given.
    #[command(flatten)]
    pub serve: ServeArgs,
}

/// The server's switches.
#[derive(Debug, Clone, Default, Args)]
pub struct ServeArgs {
    /// Allow connections to a real game. Without it only the fake game can be reached.
    #[arg(long)]
    pub live: bool,

    /// Allow actions to be sent to a real game. Needs --live. Every single action must
    /// still be confirmed in a window on your screen.
    #[arg(long, requires = "live")]
    pub live_actions: bool,

    /// Where the game's telemetry service listens, if not at 127.0.0.1:2942. Needs --live.
    /// The game's passphrase is sent only to this address. The connection is not
    /// encrypted: name another computer only on a network you trust.
    #[arg(long, value_name = "HOST:PORT", requires = "live")]
    pub game_address: Option<String>,
}

/// The commands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Run the MCP server on standard input and output (the default).
    Serve(ServeArgs),
    /// Give the server your game's telemetry passphrase: from the game's own profile, or
    /// typed with hidden input.
    #[command(after_help = SETUP_HELP)]
    Setup {
        /// Remove the stored passphrase and the choice to read the game's profile.
        #[arg(long)]
        forget: bool,
        /// Where the game's telemetry service listens, if not at 127.0.0.1:2942.
        #[arg(long, value_name = "HOST:PORT")]
        game_address: Option<String>,
        /// The game's folder, when setup does not find it by itself: the folder that
        /// holds Bin64 and USER (for a default install, the LIVE folder inside
        /// StarCitizen). It is only read.
        #[arg(long, value_name = "FOLDER")]
        game_folder: Option<PathBuf>,
        /// Switch the daily version check off or on, and do nothing else. Off, the
        /// program asks no site for the newest version.
        #[arg(
            long,
            value_name = "off|on",
            conflicts_with_all = ["forget", "game_address", "game_folder"]
        )]
        version_check: Option<OnOff>,
    },
    /// Check everything the server needs, and say what to fix.
    #[command(after_help = DOCTOR_HELP)]
    Doctor {
        /// Also ask your game whether it accepts the passphrase. This sends the
        /// passphrase to the game, so it needs you at a terminal.
        #[arg(long)]
        game: bool,
        /// Where the game's telemetry service listens, if not at 127.0.0.1:2942. Needs
        /// --game. Doctor asks you before it sends the passphrase to this address.
        #[arg(long, value_name = "HOST:PORT", requires = "game")]
        game_address: Option<String>,
    },
    /// Run the fake game in the foreground and print its address. Ctrl-C stops it.
    #[command(after_help = MOCK_HELP)]
    Mock {
        /// Replay this capture file. Without it a made-up scenario is sent.
        #[arg(long, value_name = "FILE")]
        capture: Option<PathBuf>,
        /// The made-up scenario to send: flight, on_foot, or all_readings, in which every
        /// reading has data.
        #[arg(
            long,
            value_name = "SCENARIO",
            conflicts_with = "capture",
            default_value = scenario::SCENARIOS[0].name,
            value_parser = clap::builder::PossibleValuesParser::new(scenario::names())
        )]
        frames: String,
        /// A made-up passphrase the fake game demands. Never the real game's.
        #[arg(long, value_name = "TEXT")]
        passphrase: Option<String>,
        /// Milliseconds between two frames.
        #[arg(long, value_name = "N", default_value_t = DEFAULT_INTERVAL.as_millis() as u64)]
        interval_ms: u64,
    },
    /// Write the skill for AI coding assistants, which is inside this program, into a
    /// skills folder.
    #[command(after_help = SKILL_HELP)]
    Skill {
        /// Your assistant's skills folder. The skill goes into `sc-blackbox` inside it.
        #[arg(value_name = "FOLDER")]
        folder: PathBuf,
        /// Replace files of the skill that are there with other content.
        #[arg(long)]
        replace: bool,
    },
    /// Put the newest release in this program's place, after checking its checksum.
    #[command(after_help = UPDATE_HELP)]
    Update,
}

/// A switch's two positions on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum OnOff {
    /// Switched off.
    Off,
    /// Switched on.
    On,
}

/// How a command talks to the person at the terminal.
pub trait Terminal: Send {
    /// Prints one line.
    fn say(&mut self, line: &str);

    /// Asks for a line that is not shown while it is typed.
    fn ask_hidden(&mut self, prompt: &str) -> io::Result<Secret>;

    /// Asks for a line. Input that ends without one is an error, never an empty answer.
    fn ask(&mut self, prompt: &str) -> io::Result<String>;

    /// Whether a person is there to type: standard input and output are a terminal.
    fn is_interactive(&self) -> bool;
}

/// The real terminal.
#[derive(Debug, Default)]
pub struct StdTerminal;

impl Terminal for StdTerminal {
    fn say(&mut self, line: &str) {
        println!("{line}");
    }

    fn ask_hidden(&mut self, prompt: &str) -> io::Result<Secret> {
        rpassword::prompt_password(prompt).map(Secret::new)
    }

    fn ask(&mut self, prompt: &str) -> io::Result<String> {
        print!("{prompt}");
        io::stdout().flush()?;
        let answer = read_answer(&mut io::stdin().lock());
        if answer.is_err() {
            // No Enter was typed, so what is said next would stand behind the question.
            println!();
        }
        answer
    }

    fn is_interactive(&self) -> bool {
        io::stdin().is_terminal() && io::stdout().is_terminal()
    }
}

/// Reads the line a person typed. When the input ends first (Ctrl-D, or a terminal that
/// was closed) nobody answered: that is an error, so that it cannot pass for Enter.
fn read_answer(input: &mut impl BufRead) -> io::Result<String> {
    let mut line = String::new();
    if input.read_line(&mut line)? == 0 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "the input ended without an answer",
        ));
    }
    Ok(line.trim().to_owned())
}

/// What a command needs from the outside. The program wires the real ones; tests wire
/// stand-ins.
pub struct Services {
    /// The key store.
    pub secrets: Arc<dyn SecretStore>,
    /// The confirmation window.
    pub confirm: Arc<dyn Confirm>,
    /// The passphrase from the environment variable, if set.
    pub env_passphrase: Option<Secret>,
    /// Where the game listens, for `setup` and `doctor`.
    pub game_address: GameAddress,
    /// Whether that address was named on the command line with `--game-address`. The
    /// passphrase goes to a named address only after the person at the terminal said
    /// yes to a question that names it.
    pub game_address_named: bool,
    /// What `setup` remembers between runs: the choice to read the game's profile. Never
    /// a passphrase.
    pub settings: SettingsFile,
    /// The places to look for the game's profile.
    pub game_places: PlacesFn,
    /// The game's folder the person named with `setup --game-folder`.
    pub game_folder: Option<PathBuf>,
    /// The way to web addresses: the daily version check and `update`.
    pub web: Arc<dyn Fetch>,
    /// The value of the environment variable SC_BLACKBOX_VERSION_CHECK at start.
    pub version_check_env: Option<String>,
    /// This program's own file, for `update`.
    pub program: Result<PathBuf, String>,
    /// The home folder, where `update` looks for the skill.
    pub home: Option<PathBuf>,
}

/// How a try against the game went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameCheck {
    /// The game accepted the passphrase; it lists this many actions.
    Accepted(usize),
    /// The game refused the passphrase.
    Refused,
    /// Nothing listens at the address.
    NothingListens,
    /// Something else went wrong; the text says what.
    Other(String),
}

/// Tries the game at `address` with `passphrase`: the SDK's `connect`, then its
/// `list_triggerable_actions`. This is what the SDK's own task does first.
pub async fn check_game(address: &GameAddress, passphrase: Option<&Passphrase>) -> GameCheck {
    let link = match connect(&address.to_string(), passphrase).await {
        Ok(link) => link,
        Err(ClientError::Connect { .. }) => return GameCheck::NothingListens,
        Err(error) => return GameCheck::Other(error.to_string()),
    };
    match list_triggerable_actions(&link).await {
        Ok(actions) => GameCheck::Accepted(actions.len()),
        Err(ClientError::Unauthenticated) => GameCheck::Refused,
        Err(error) => GameCheck::Other(error.to_string()),
    }
}

/// Whether the person agreed to a yes-or-no question whose default is yes: with Enter
/// alone, or with yes. Any other answer is a no, because the passphrase is sent after a yes.
fn agrees(answer: &str) -> bool {
    answer.trim().is_empty() || says_yes(answer)
}

/// What the person answered to a yes-or-no question whose default is no.
fn says_yes(answer: &str) -> bool {
    matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")
}

/// A sentence with its first letter in lower case, to follow a colon.
fn after_a_colon(sentence: &str) -> String {
    let mut letters = sentence.chars();
    match letters.next() {
        Some(first) => first.to_lowercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// `sc-blackbox-mcp setup --forget`: removes the stored passphrase and the choice to read
/// the game's profile.
fn forget_everything(terminal: &mut dyn Terminal, services: &Services) -> bool {
    let store = services.secrets.as_ref();
    let mut fine = true;
    // What the version check remembers, and the choice to switch it off, go too; the
    // record first, so that the settings folder is empty when the settings file goes.
    let earlier = services.settings.load();
    let version_check_was_off = earlier
        .as_ref()
        .is_ok_and(|settings| settings.version_check_off);
    let record_removed = match RecordFile::beside(&services.settings).remove() {
        Ok(removed) => removed,
        Err(error) => {
            terminal.say(&format!(
                "The record of the daily version check could not be removed: {error}."
            ));
            fine = false;
            false
        }
    };
    let choice = match services.settings.remove() {
        // A settings file that cannot be read may hold the choice: it counts as one.
        Ok(removed) => {
            removed
                && earlier
                    .as_ref()
                    .map_or(true, |settings| settings.passphrase_from_game)
        }
        Err(error) => {
            terminal.say(&format!(
                "The choice to read the game's profile could not be removed: {error}."
            ));
            fine = false;
            false
        }
    };
    match (store.forget(), choice) {
        (Ok(true), false) => terminal.say(&format!(
            "The passphrase was removed from {}. The server cannot connect to your game until you run `sc-blackbox-mcp setup` again.",
            store.name()
        )),
        (Ok(true), true) => terminal.say(&format!(
            "The passphrase was removed from {}, and the server no longer reads the game's profile. It cannot connect to your game until you run `sc-blackbox-mcp setup` again.",
            store.name()
        )),
        (Ok(false), true) => terminal.say(&format!(
            "The server no longer reads the passphrase from the game's profile. No passphrase was stored in {}. The server cannot connect to your game until you run `sc-blackbox-mcp setup` again.",
            store.name()
        )),
        (Ok(false), false) => {
            if fine && !record_removed && !version_check_was_off {
                terminal.say(&format!(
                    "No passphrase was stored in {}, and the game's profile was not chosen. Nothing to remove.",
                    store.name()
                ));
            } else if fine {
                terminal.say(&format!(
                    "No passphrase was stored in {}, and the game's profile was not chosen.",
                    store.name()
                ));
            }
        }
        (Err(error), choice) => {
            terminal.say(&format!("The passphrase could not be removed: {error}"));
            if choice {
                terminal.say("The server no longer reads the passphrase from the game's profile.");
            }
            fine = false;
        }
    }
    if record_removed {
        terminal.say(&format!(
            "What the daily version check found ({RECORD_FILE}) was removed."
        ));
    }
    if version_check_was_off && fine {
        terminal.say("The choice to switch the daily version check off was removed with the rest. `sc-blackbox-mcp setup --version-check off` switches it off again.");
    }
    fine
}

/// `sc-blackbox-mcp setup --version-check off|on`: keeps the choice, and nothing else.
pub fn set_version_check(terminal: &mut dyn Terminal, services: &Services, switch: OnOff) -> bool {
    let earlier = match services.settings.load() {
        Ok(settings) => settings,
        Err(error) => {
            terminal.say(&format!("The choice could not be kept: {error}"));
            return false;
        }
    };
    let chosen = Settings {
        version_check_off: switch == OnOff::Off,
        ..earlier
    };
    if let Err(error) = services.settings.save(&chosen) {
        terminal.say(&format!("The choice could not be kept: {error}."));
        terminal.say("  Next: run `sc-blackbox-mcp setup --forget`, then this command again.");
        return false;
    }
    match switch {
        OnOff::Off => {
            let record = RecordFile::beside(&services.settings);
            let removed = record.remove().is_ok_and(|removed| removed);
            terminal.say(&format!(
                "The daily version check is off: the program asks no site for the newest version. The choice is kept in {}.",
                services.settings.describe()
            ));
            if removed {
                terminal.say("  What earlier checks found was removed.");
            }
            terminal.say("  To switch it on again: sc-blackbox-mcp setup --version-check on");
        }
        OnOff::On
            if crate::version::environment_says_off(services.version_check_env.as_deref()) =>
        {
            terminal.say(&format!(
                "The choice is kept: the daily version check is on. But here the environment variable {VERSION_CHECK_ENV} switches it off, so it stays off where that variable is set."
            ));
            terminal.say(&format!(
                "  Next: remove {VERSION_CHECK_ENV} where you set it, if you want the check."
            ));
        }
        OnOff::On => {
            terminal.say(&format!(
                "The daily version check is on. Once a day at most, when your agent starts the server, the program asks {LATEST_URL} which version is newest. It sends nothing about you or your game."
            ));
            terminal.say("  To switch it off: sc-blackbox-mcp setup --version-check off");
        }
    }
    true
}

/// What a command that is named as the next step needs at its end to reach the same game:
/// the address, when the person named one that is not the game's usual one. Nothing keeps
/// that address, so without it the command would go to the usual one.
fn at_this_game(services: &Services) -> String {
    let address = &services.game_address;
    if services.game_address_named && !address.is_default_game_address() {
        format!(" --game-address {address}")
    } else {
        String::new()
    }
}

/// How the test against the game went, for the steps that follow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tested {
    /// The game accepted the passphrase.
    Accepted,
    /// The game refused the passphrase.
    Refused,
    /// The person skipped the test, or the game could not be asked.
    NotDone,
}

/// Tests the passphrase against the game, once. `kept` says where the passphrase is
/// now, for the messages about a test that could not be done. `redactor` knows the
/// passphrase: what the other side answers is printed without it.
async fn test_against_the_game(
    terminal: &mut dyn Terminal,
    services: &Services,
    passphrase: &Passphrase,
    kept: &str,
    redactor: &Redactor,
) -> Tested {
    let at = at_this_game(services);
    match check_game(&services.game_address, Some(passphrase)).await {
        GameCheck::Accepted(actions) => {
            terminal.say(&format!(
                "  The game accepted the passphrase. It lists {}.",
                count_of_actions(actions)
            ));
            Tested::Accepted
        }
        GameCheck::Refused => Tested::Refused,
        GameCheck::NothingListens => {
            terminal.say(&format!(
                "  Nothing answers at {}: the game is not running, or its telemetry service is off. {kept}; `sc-blackbox-mcp doctor --game{at}` tests it later.",
                services.game_address
            ));
            Tested::NotDone
        }
        GameCheck::Other(error) => {
            terminal.say(&format!(
                "  The test did not finish: {}. {kept}; `sc-blackbox-mcp doctor --game{at}` tests it later.",
                redactor.scrub(&error)
            ));
            Tested::NotDone
        }
    }
}

/// The person did not want the test now.
fn say_skipped(terminal: &mut dyn Terminal, services: &Services) {
    terminal.say(&format!(
        "  Skipped. `sc-blackbox-mcp doctor --game{}` tests it whenever you like.",
        at_this_game(services)
    ));
}

/// The last lines of a setup that ended well.
fn say_what_comes_next(terminal: &mut dyn Terminal, services: &Services) {
    terminal.say("");
    terminal.say("Done. What to do next:");
    terminal.say("  In your MCP client's configuration, start the server with --live, so that it may connect to your game:");
    let at = at_this_game(services);
    terminal.say(&format!("    sc-blackbox-mcp serve --live{at}"));
    if !at.is_empty() {
        terminal.say("  The server needs the address too: setup does not keep it.");
    }
    terminal.say("  Without --live the server reaches only the fake game.");
    let in_environment = services
        .env_passphrase
        .as_ref()
        .is_some_and(|secret| !secret.expose().trim().is_empty());
    if in_environment {
        terminal.say(&format!(
            "  Note: the environment variable {PASSPHRASE_ENV} is set here. It comes first: where it is set, the server uses it and not what you set up now."
        ));
    }
}

/// What the person decided about the game's own passphrase.
enum Decision {
    /// Setup is over; the value says whether it ended well.
    Done(bool),
    /// The person types the passphrase.
    Type,
}

/// The passphrase was found in the game's profile: says where, asks the one question,
/// and with yes keeps the choice and tests the passphrase.
async fn offer_the_games_own(
    terminal: &mut dyn Terminal,
    services: &Services,
    found: &Found,
    redactor: &Redactor,
) -> Decision {
    terminal.say(&format!(
        "  Found the passphrase in the game's profile ({}).",
        found.channel
    ));
    let how = match found.via {
        Via::NamedFolder if services.game_folder.is_some() => "the folder you named",
        Via::NamedFolder => "the game folder of the last setup",
        via => via.describe(),
    };
    terminal.say(&format!(
        "  Game folder: {} ({how}).",
        found.folder.display()
    ));
    terminal.say("  The server can read it there each time it connects. A new passphrase made in the game then needs no new setup, and this tool keeps no copy of it. It only reads the game's file and never writes to anything of the game.");
    let answer = match terminal.ask("  Use the game's own passphrase from now on? [Y/n] ") {
        Ok(answer) => answer,
        Err(error) => {
            terminal.say(&format!(
                "  Your answer could not be read: {error}. Nothing was changed."
            ));
            return Decision::Done(false);
        }
    };
    if !agrees(&answer) {
        // A yes from an earlier setup ends with this no.
        let chosen_earlier = services
            .settings
            .load()
            .map(|settings| settings.passphrase_from_game)
            .unwrap_or(true);
        if chosen_earlier {
            if let Err(error) = services.settings.save(&kept_without_profile(services)) {
                terminal.say(&format!(
                    "  The earlier choice to read the game's profile could not be taken back: {error}."
                ));
                terminal.say(&format!(
                    "  Run `sc-blackbox-mcp setup --forget`, then `sc-blackbox-mcp setup{}` again.",
                    at_this_game(services)
                ));
                return Decision::Done(false);
            }
            terminal.say("  No: the server no longer reads the game's profile. You type the passphrase instead (4 steps).");
        } else {
            terminal.say("  No: then you type it (4 steps).");
        }
        return Decision::Type;
    }
    let chosen = Settings {
        passphrase_from_game: true,
        game_folder: Some(found.folder.clone()),
        ..kept_without_profile(services)
    };
    if let Err(error) = services.settings.save(&chosen) {
        terminal.say(&format!("  That choice could not be kept: {error}."));
        terminal.say("  So you type the passphrase instead (4 steps).");
        return Decision::Type;
    }
    let store = services.secrets.as_ref();
    terminal.say("  Yes: from now on the server reads the passphrase from the game's profile each time it connects.");
    terminal.say(&format!(
        "  No passphrase was stored. The choice is kept in {} (the choice and the game's folder, never the passphrase).",
        services.settings.describe()
    ));
    if matches!(store.get(), Ok(Some(_))) {
        terminal.say(&format!(
            "  The passphrase you typed at an earlier setup stays in {}: the server takes it when the game's profile cannot be read. `sc-blackbox-mcp setup --forget` removes both.",
            store.name()
        ));
    }

    terminal.say("");
    let warning = plain_text_warning(&services.game_address);
    if warning.is_some() || services.game_address_named {
        // The passphrase would cross the network, or go to an address that is not the
        // game's usual one: the person decides about the test.
        if let Some(warning) = warning {
            terminal.say(&format!("  {warning}"));
        }
        // Without an answer nothing is sent.
        let wanted = terminal
            .ask(&format!(
                "  Test the passphrase against {} now? [Y/n] ",
                services.game_address
            ))
            .is_ok_and(|answer| agrees(&answer));
        if !wanted {
            say_skipped(terminal, services);
            say_what_comes_next(terminal, services);
            return Decision::Done(true);
        }
    }
    // For the game's usual address on this computer there is no second question: the
    // person has just said that the server is to send this passphrase to the game.
    terminal.say(&format!(
        "Testing it against the game at {}",
        services.game_address
    ));
    match test_against_the_game(
        terminal,
        services,
        found.passphrase(),
        "The server reads the passphrase from the game's profile",
        redactor,
    )
    .await
    {
        Tested::Accepted | Tested::NotDone => {
            say_what_comes_next(terminal, services);
            Decision::Done(true)
        }
        Tested::Refused => {
            terminal.say(&format!(
                "  The game at {} refused the passphrase that its profile ({}) holds. The game that runs may be another install than this one, or it has not saved its passphrase in the profile.",
                services.game_address, found.channel
            ));
            terminal.say("  So you type the passphrase the game shows (4 steps). The server then uses what you typed.");
            Decision::Type
        }
    }
}

/// The settings as they are, without the choice about the game's profile. Settings that
/// cannot be read keep nothing.
fn kept_without_profile(services: &Services) -> Settings {
    services
        .settings
        .load()
        .map(|settings| settings.without_profile())
        .unwrap_or_default()
}

/// The full path of a folder that a person named, perhaps as seen from the folder their
/// terminal is in. The server looks for it later from another folder.
fn full_path(folder: &Path) -> PathBuf {
    let Ok(full) = std::path::absolute(folder) else {
        return folder.to_path_buf();
    };
    // On macOS and Linux a ".." is still in the path: behind a link, only the system knows
    // where it leads. A folder that is not there keeps it, and setup says that it is not
    // there.
    if full.components().any(|part| part == Component::ParentDir) {
        return std::fs::canonicalize(&full).unwrap_or(full);
    }
    full
}

/// A text that names the command `setup`, with the address of this game added to it.
fn setup_at(text: &str, at: &str) -> String {
    text.replace(
        "sc-blackbox-mcp setup",
        &format!("sc-blackbox-mcp setup{at}"),
    )
}

/// `sc-blackbox-mcp setup`: gives the server the game's passphrase, one step at a time.
///
/// It looks in the game's own profile first. When a passphrase is there, it says where
/// (never the passphrase) and asks one question: use the game's own from now on? With
/// yes nothing is stored: the server reads the game's file each time it connects. With
/// no, or when nothing is found, the person types the passphrase, hidden, and it is kept
/// in the key store.
///
/// Returns whether it ended well.
pub async fn setup(terminal: &mut dyn Terminal, services: &Services, forget: bool) -> bool {
    let store = services.secrets.as_ref();
    if forget {
        return forget_everything(terminal, services);
    }
    let at = at_this_game(services);
    if !terminal.is_interactive() {
        terminal.say("This command asks you a question and may ask you to type the passphrase, so it must run in a terminal window that you opened yourself.");
        terminal.say(&format!(
            "Open a terminal and run: sc-blackbox-mcp setup{at}"
        ));
        return false;
    }
    let game_folder = services.game_folder.as_deref().map(full_path);
    if let Some(folder) = &game_folder {
        if !folder.is_dir() {
            terminal.say(&format!(
                "The folder you named is not there: {}",
                folder.display()
            ));
            terminal.say("Check the path and run the command again. The folder to name is the one that holds Bin64 and USER: for a default install, the LIVE folder inside StarCitizen.");
            return false;
        }
    }

    terminal.say("sc-blackbox-mcp setup: give the server your game's telemetry passphrase");
    terminal.say("");
    terminal.say("First it looks for the passphrase in the game's own profile on this computer.");

    // An earlier choice. Settings that cannot be read are written anew below.
    let (earlier, settings_readable) = match services.settings.load() {
        Ok(settings) => (settings, true),
        Err(_) => (Settings::default(), false),
    };
    let named = game_folder.or_else(|| earlier.game_folder.clone());
    // What is read from the game's file is known to this redactor, so that no line
    // printed here can hold it.
    let redactor = Redactor::new();
    // For a game on another device only a named folder is looked into: a game on this
    // computer is another game with another passphrase.
    let places = game_profile::places_for(
        &services.game_places,
        named.as_deref(),
        services.game_address.is_loopback(),
    );
    match game_profile::find(&places, &redactor) {
        Ok(found) => match offer_the_games_own(terminal, services, &found, &redactor).await {
            Decision::Done(ended_well) => return ended_well,
            Decision::Type => {}
        },
        Err(miss) => {
            terminal.say(&format!("  {}", miss.what()));
            terminal.say(&format!(
                "  To have it read from the game: {}",
                after_a_colon(&setup_at(&miss.fix(), &at))
            ));
            terminal.say("  This time you can type it instead. The 4 steps for that follow; to stop here, press only Enter at step 2.");
        }
    }
    // Whether the game's profile is the chosen source at this point: from an earlier
    // setup, or from the yes a moment ago that the game then refused.
    let profile_chosen = services
        .settings
        .load()
        .map(|settings| settings.passphrase_from_game)
        .unwrap_or(false);

    terminal.say("");
    terminal.say("Step 1 of 4: copy the passphrase in the game");
    terminal.say(&format!("  In Star Citizen, open {WHERE_IN_GAME}."));
    terminal.say("  Copy the passphrase shown there. (The telemetry service is switched on in the same place.)");
    terminal.say("");
    terminal.say("Step 2 of 4: paste it here");
    terminal.say("  What you paste stays hidden. Press Enter when done, or only Enter to stop.");

    let mut accepted = None;
    for attempt in 1..=3 {
        let typed = match terminal.ask_hidden("  Passphrase: ") {
            Ok(typed) => typed,
            Err(error) => {
                terminal.say(&format!(
                    "  The passphrase could not be read: {error}. Nothing was stored."
                ));
                return false;
            }
        };
        redactor.add(typed.expose());
        // The SDK's own check, the one its client applies.
        match typed.parse() {
            Ok(Some(passphrase)) => {
                accepted = Some((typed, passphrase));
                break;
            }
            Ok(None) => {
                terminal.say("  Nothing was entered. Nothing was stored.");
                if profile_chosen {
                    terminal
                        .say("  The server keeps taking the passphrase from the game's profile.");
                }
                return false;
            }
            Err(error) => {
                terminal.say(&format!(
                    "  That cannot be the passphrase: {}.",
                    passphrase_error(error)
                ));
                if attempt < 3 {
                    terminal.say("  Copy it again from the game and paste it once more.");
                }
            }
        }
    }
    let Some((typed, passphrase)) = accepted else {
        terminal.say(&format!(
            "  Nothing was stored. Run `sc-blackbox-mcp setup{at}` again when you have the passphrase."
        ));
        return false;
    };

    terminal.say("");
    terminal.say("Step 3 of 4: store it");
    // What is stored is the trimmed text, which is what the SDK sends.
    let trimmed = Secret::new(typed.expose().trim());
    if let Err(error) = store.set(&trimmed) {
        terminal.say(&format!("  It could not be stored: {error}"));
        terminal.say(&format!(
            "  As an alternative, set the environment variable {PASSPHRASE_ENV} for the server."
        ));
        return false;
    }
    terminal.say(&format!(
        "  Stored in {}. It is not written to any file of this tool.",
        store.name()
    ));
    // The game's profile comes before the key store, so a choice for it would hide what
    // was typed: the choice ends here.
    if profile_chosen || !settings_readable {
        if let Err(error) = services.settings.save(&kept_without_profile(services)) {
            terminal.say(&format!(
                "  The earlier choice to read the game's profile could not be taken back: {error}."
            ));
            terminal.say(&format!(
                "  Run `sc-blackbox-mcp setup --forget`, then `sc-blackbox-mcp setup{at}` again."
            ));
            return false;
        }
        if profile_chosen {
            terminal.say("  From now on the server uses the passphrase you typed, and no longer reads the game's profile.");
        }
    }

    terminal.say("");
    terminal.say("Step 4 of 4: test it");
    if let Some(warning) = plain_text_warning(&services.game_address) {
        terminal.say(&format!("  {warning}"));
    }
    // Without an answer nothing is sent.
    let wanted = terminal
        .ask(&format!(
            "  Is the game running? Test the passphrase against {} now? [Y/n] ",
            services.game_address
        ))
        .is_ok_and(|answer| agrees(&answer));
    let tested = if !wanted {
        say_skipped(terminal, services);
        Tested::NotDone
    } else {
        test_against_the_game(
            terminal,
            services,
            &passphrase,
            "The passphrase is stored",
            &redactor,
        )
        .await
    };
    if tested == Tested::Refused {
        terminal.say("  The game refused the passphrase. It was stored, but it is not the one the game has now.");
        terminal.say(&format!(
            "  Copy it again from {WHERE_IN_GAME} and run `sc-blackbox-mcp setup{}` once more.",
            at_this_game(services)
        ));
        return false;
    }

    say_what_comes_next(terminal, services);
    true
}

/// The source of the passphrase that `doctor` found in use. Never the passphrase.
enum InUse {
    Environment,
    GameProfile(String),
    KeyStore,
}

impl InUse {
    fn words(&self) -> String {
        match self {
            InUse::Environment => "the environment variable".to_owned(),
            InUse::GameProfile(profile) => profile.clone(),
            InUse::KeyStore => "the key store".to_owned(),
        }
    }
}

/// What `doctor` learned from the game.
enum GameAnswer {
    /// Nobody asked for the game to be contacted: nothing was sent.
    NotWanted,
    /// `--game` was given where no person can answer: nothing was sent.
    NoPerson,
    /// The person did not say yes to the address that was named: nothing was sent.
    Declined,
    /// The game was asked, and this is how it went.
    Game(GameCheck),
}

/// `sc-blackbox-mcp doctor`: checks what the server needs, and says which source of the
/// passphrase is in use (never the passphrase).
///
/// The game is contacted only with `ask_the_game` (`doctor --game`), and only when a
/// person is at the terminal: the passphrase leaves this program on a person's word and
/// on nothing else. When the address was named on the command line, the person is asked
/// first whether the passphrase may go there, and the default is no.
///
/// Returns whether the server can work at least with the fake game, and whether the
/// game was asked if that was wanted.
pub async fn doctor(terminal: &mut dyn Terminal, services: &Services, ask_the_game: bool) -> bool {
    terminal.say(&format!(
        "sc-blackbox-mcp {VERSION} for {BUILD_TARGET} (SDK release {SDK_RELEASE})"
    ));
    terminal.say(DISCLAIMER);
    terminal.say("");

    // For the commands to run next.
    let at = at_this_game(services);

    // 1. The fake game, end to end.
    let fake_game = fake_game_self_test().await;
    match &fake_game {
        Ok(frames) => terminal.say(&format!(
            "[ok]   Fake game: started, connected, listed actions and read {frames} frames."
        )),
        Err(error) => {
            terminal.say(&format!("[FAIL] Fake game: {error}"));
            terminal.say("       Next: check that this program may open a port on 127.0.0.1 (a firewall or a sandbox may forbid it).");
        }
    }

    // 2. The passphrase: every source in the order the server asks them, and which one
    // is in use. Never shown.
    // How many lines about the real game are marked [FAIL], for the last line.
    let mut failed = 0;
    let redactor = Redactor::new();
    let mut in_use: Option<(Passphrase, InUse)> = None;
    // Whether the server stops at a source that cannot be used, as `game_passphrase` in
    // src/secrets.rs does: then none of the sources after it is in use.
    let mut stopped = false;
    match &services.env_passphrase {
        Some(secret) => {
            redactor.add(secret.expose());
            match secret.parse() {
                Ok(Some(parsed)) => {
                    terminal.say(&format!(
                        "[ok]   Passphrase: found in the environment variable {PASSPHRASE_ENV}."
                    ));
                    in_use = Some((parsed, InUse::Environment));
                }
                Ok(None) => terminal.say(&format!(
                    "[info] Passphrase: {PASSPHRASE_ENV} is set but blank; it is ignored."
                )),
                Err(error) => {
                    failed += 1;
                    stopped = true;
                    terminal.say(&format!(
                        "[FAIL] Passphrase: the text in {PASSPHRASE_ENV} cannot be used: {}.",
                        passphrase_error(error)
                    ));
                    terminal.say(&format!("       Next: set it to the passphrase the game shows, or remove it and run `sc-blackbox-mcp setup{at}`."));
                }
            }
        }
        None => terminal.say(&format!(
            "[info] Passphrase: {PASSPHRASE_ENV} is not set (that is fine)."
        )),
    }
    match services.settings.load() {
        Err(error) => {
            failed += 1;
            // With a passphrase in the environment the server does not read the settings.
            stopped |= in_use.is_none();
            terminal.say(&format!("[FAIL] Settings: {error}"));
            terminal.say(&format!("       Next: run `sc-blackbox-mcp setup{at}` again. It writes the settings anew."));
        }
        Ok(settings) if !settings.passphrase_from_game => terminal.say(
            "[info] Passphrase: the game's own profile is not chosen as the source. `sc-blackbox-mcp setup` offers it when it finds the game.",
        ),
        Ok(settings) => {
            let places = game_profile::places_for(
                &services.game_places,
                settings.game_folder.as_deref(),
                services.game_address.is_loopback(),
            );
            match game_profile::find(&places, &redactor) {
                Ok(found) => {
                    terminal.say(&format!(
                        "[ok]   Passphrase: the game's own profile is chosen, and it holds one ({}).",
                        found.channel
                    ));
                    terminal.say(&format!(
                        "       Game folder: {} ({}).",
                        found.folder.display(),
                        found.via.describe()
                    ));
                    match &in_use {
                        None if stopped => {}
                        None => {
                            in_use = Some((
                                found.passphrase().clone(),
                                InUse::GameProfile(found.describe()),
                            ));
                        }
                        Some(_) => terminal.say(
                            "       The environment variable comes first, so the game's profile is not used.",
                        ),
                    }
                }
                Err(miss) => {
                    failed += 1;
                    terminal.say(&format!(
                        "[FAIL] Passphrase: the game's own profile is chosen, but it gave none. {}",
                        miss.what()
                    ));
                    terminal.say(&format!("       Next: {}", setup_at(&miss.fix(), &at)));
                }
            }
        }
    }
    let store = services.secrets.as_ref();
    match store.get() {
        Ok(Some(secret)) => {
            redactor.add(secret.expose());
            match secret.parse() {
                Ok(Some(parsed)) => {
                    terminal.say(&format!(
                        "[ok]   Passphrase: one is stored in {}.",
                        store.name()
                    ));
                    match &in_use {
                        None if stopped => {}
                        None => in_use = Some((parsed, InUse::KeyStore)),
                        Some((_, InUse::GameProfile(_))) => terminal.say(
                            "       The game's profile comes first, so the stored one is not used. The server takes it when the profile cannot be read.",
                        ),
                        Some(_) => terminal.say(
                            "       The environment variable comes first, so the stored one is not used.",
                        ),
                    }
                }
                _ => {
                    failed += 1;
                    terminal.say(&format!(
                        "[FAIL] Passphrase: the one stored in {} cannot be used.",
                        store.name()
                    ));
                    terminal.say(&format!(
                        "       Next: run `sc-blackbox-mcp setup{at}` again."
                    ));
                }
            }
        }
        Ok(None) => {
            terminal.say(&format!(
                "[info] Passphrase: none is stored in {}.",
                store.name()
            ));
            if in_use.is_none() && !stopped {
                terminal.say(&format!("       Next, only if you want to use a real game: run `sc-blackbox-mcp setup{at}`."));
            }
        }
        Err(error) => {
            failed += 1;
            terminal.say(&format!("[FAIL] Key store: {error}"));
            terminal.say(&format!(
                "       Next: unlock the key store, or set the environment variable {PASSPHRASE_ENV} for the server."
            ));
        }
    }
    match &in_use {
        Some((_, source)) => terminal.say(&format!(
            "[ok]   Passphrase in use: the one from {}.",
            source.words()
        )),
        None => {
            terminal.say("[info] Passphrase in use: none.");
            if stopped {
                terminal.say("       The server stops at the problem marked [FAIL] above and does not try the next source.");
            }
        }
    }

    // 3. The confirmation window. Described, never shown.
    terminal.say(&format!(
        "[info] Confirmation window (used only with --live-actions): {}.",
        services.confirm.describe()
    ));
    // A terminal has the desktop session; an agent may start the server without it.
    #[cfg(all(unix, not(target_os = "macos")))]
    terminal.say(
        "[info] An agent may start the server without your desktop session. If a confirmation \
         window is said to be unavailable there, add DISPLAY (or WAYLAND_DISPLAY and \
         XDG_RUNTIME_DIR) with the values from this terminal to the \"env\" of the server's entry.",
    );

    // 4. The game: only when the person asked for it, at a terminal.
    let address = &services.game_address;
    let passphrase = in_use.as_ref().map(|(passphrase, _)| passphrase);
    let source = in_use
        .as_ref()
        .map(|(_, source)| source.words())
        .unwrap_or_default();
    let doctor_game = format!("sc-blackbox-mcp doctor --game{at}");
    let asked = if !ask_the_game {
        terminal.say(
            "[info] Game: not asked. No game was contacted and the passphrase was sent nowhere.",
        );
        terminal.say(&format!(
            "       To ask your game whether it accepts the passphrase, run in a terminal you opened yourself: {doctor_game}"
        ));
        GameAnswer::NotWanted
    } else if !terminal.is_interactive() {
        terminal.say("[FAIL] Game: not asked. --game sends the passphrase to the game, so it needs a person at a terminal, and there is none here. Nothing was sent.");
        terminal.say(&format!(
            "       Next: open a terminal window yourself and run: {doctor_game}"
        ));
        GameAnswer::NoPerson
    } else {
        if let Some(warning) = plain_text_warning(address) {
            terminal.say(&format!("[info] {warning}"));
        }
        // An address from the command line is not known to be the game: the person says
        // whether the passphrase may go there. Without a passphrase nothing secret is sent.
        let allowed = !services.game_address_named
            || passphrase.is_none()
            || terminal
                .ask(&format!(
                    "       Send the passphrase from {source} to {address}? Type yes to send it, or press Enter to send nothing: [y/N] "
                ))
                .is_ok_and(|answer| says_yes(&answer));
        if allowed {
            GameAnswer::Game(check_game(address, passphrase).await)
        } else {
            terminal.say(&format!(
                "[info] Game at {address}: not asked. You did not say yes, so nothing was sent."
            ));
            GameAnswer::Declined
        }
    };
    match &asked {
        GameAnswer::NotWanted | GameAnswer::NoPerson | GameAnswer::Declined => {}
        GameAnswer::Game(GameCheck::Accepted(actions)) if passphrase.is_none() => {
            terminal.say(&format!(
                "[ok]   Game at {address}: answers and demands no passphrase, so none was sent. It lists {}.",
                count_of_actions(*actions)
            ));
        }
        GameAnswer::Game(GameCheck::Accepted(actions)) => terminal.say(&format!(
            "[ok]   Game at {address}: accepted the passphrase from {source}. It lists {}.",
            count_of_actions(*actions)
        )),
        GameAnswer::Game(GameCheck::Refused) if passphrase.is_some() => {
            failed += 1;
            terminal.say(&format!(
                "[FAIL] Game at {address}: refused the passphrase from {source}."
            ));
            terminal.say(&match in_use.as_ref().map(|(_, source)| source) {
                Some(InUse::Environment) => format!(
                    "       Next: copy it again from {WHERE_IN_GAME} and set {PASSPHRASE_ENV} to it."
                ),
                Some(InUse::GameProfile(_)) => format!(
                    "       Next: run `sc-blackbox-mcp setup{at}`. It reads the game's profile again and tests it, and lets you type the passphrase if the game still refuses it."
                ),
                _ => format!(
                    "       Next: copy it again from {WHERE_IN_GAME} and run `sc-blackbox-mcp setup{at}`."
                ),
            });
        }
        GameAnswer::Game(GameCheck::Refused) => {
            terminal.say(&format!(
                "[info] Game at {address}: its telemetry service answers and demands a passphrase."
            ));
            if !stopped {
                terminal.say(&format!("       Next: run `sc-blackbox-mcp setup{at}`."));
            }
        }
        GameAnswer::Game(GameCheck::NothingListens) => {
            terminal.say(&format!(
                "[info] Game at {address}: nothing answers. The game is not running, or its telemetry service is off."
            ));
            terminal.say(&format!(
                "       The service and its passphrase are in the game under {WHERE_IN_GAME}."
            ));
        }
        GameAnswer::Game(GameCheck::Other(error)) => {
            terminal.say(&format!(
                "[info] Game at {address}: {}",
                redactor.scrub(error)
            ));
        }
    }

    // 5. The version: what the last daily check found. Doctor asks no site itself.
    say_version(terminal, services);

    // The last line: what works, and the one thing to do next.
    terminal.say("");
    let with_live = format!(
        "start the server with --live in your MCP client's configuration (`sc-blackbox-mcp serve --live{at}`)"
    );
    match &fake_game {
        Err(_) => terminal.say("Result: the fake game does not work here, so the server cannot do its job. See [FAIL] above."),
        Ok(_) => {
            let for_a_real_game = if failed > 0 {
                "For a real game, first fix what is marked [FAIL] above.".to_owned()
            } else {
                match (&asked, in_use.is_some()) {
                    (GameAnswer::NotWanted, true) => format!(
                        "A passphrase is set up; your game was not asked whether it accepts it (`{doctor_game}` does that). To use a real game, {with_live}."
                    ),
                    (GameAnswer::NotWanted, false) => format!(
                        "For a real game, run `sc-blackbox-mcp setup{at}` once and start the server with --live."
                    ),
                    (GameAnswer::NoPerson, _) => format!(
                        "Your game was not asked: run `{doctor_game}` in a terminal you opened yourself."
                    ),
                    (GameAnswer::Declined, _) => format!(
                        "The game at {address} was not asked, because you did not say yes."
                    ),
                    (GameAnswer::Game(GameCheck::Accepted(_)), false) => format!(
                        "Your game answers and demands no passphrase. To use it, {with_live}."
                    ),
                    (GameAnswer::Game(GameCheck::Accepted(_)), true) => format!(
                        "Your game accepts the passphrase. To use it, {with_live}."
                    ),
                    (GameAnswer::Game(GameCheck::Refused), _) => format!(
                        "Your game answers. To use it, run `sc-blackbox-mcp setup{at}` once, then {with_live}."
                    ),
                    (GameAnswer::Game(GameCheck::NothingListens), true) => format!(
                        "A passphrase is set up, but no game answered. To use a real game, start the game with Game Telemetry set to Yes, then {with_live}."
                    ),
                    (GameAnswer::Game(GameCheck::NothingListens), false) => format!(
                        "For a real game, run `sc-blackbox-mcp setup{at}` once and start the server with --live."
                    ),
                    (GameAnswer::Game(GameCheck::Other(_)), _) => "The game could not be checked: see the line about the game above.".to_owned(),
                }
            };
            terminal.say(&format!(
                "Result: the server works with the fake game. {for_a_real_game}"
            ));
        }
    }
    fake_game.is_ok() && !matches!(asked, GameAnswer::NoPerson)
}

/// The line of `doctor` about the version and the daily check.
fn say_version(terminal: &mut dyn Terminal, services: &Services) {
    let current = Version::this_program();
    match Switch::read(services.version_check_env.as_deref(), &services.settings) {
        Switch::OffByEnvironment => terminal.say(&format!(
            "[info] Version check: off, because the environment variable {VERSION_CHECK_ENV} switches it off. No site is asked."
        )),
        Switch::OffBySetup => terminal.say(
            "[info] Version check: off, by `sc-blackbox-mcp setup --version-check off`. No site is asked.",
        ),
        Switch::SettingsUnreadable => terminal.say(
            "[info] Version check: off for now, because the settings file cannot be read (see [FAIL] above).",
        ),
        Switch::On => {
            let record = RecordFile::beside(&services.settings).load();
            match (&record.newest, record.last_answer) {
                (Some(newest), Some(at)) if *newest > current => {
                    terminal.say(&format!(
                        "[info] Version: {newest} is out, and you have {current} (the daily check of {}).",
                        day_of(at)
                    ));
                    terminal.say("       Next: run `sc-blackbox-mcp update`.");
                }
                (Some(_), Some(at)) => terminal.say(&format!(
                    "[ok]   Version: {current} is the newest (the daily check of {}).",
                    day_of(at)
                )),
                _ => terminal.say(&format!(
                    "[info] Version check: on. Once a day at most, when your agent starts the server, it asks {LATEST_URL} for the newest version. No answer yet."
                )),
            }
        }
    }
}

/// The line for `--version` when the last daily check found a newer version.
pub fn newer_version_line(services: &Services) -> Option<String> {
    let switch = Switch::read(services.version_check_env.as_deref(), &services.settings);
    if !switch.is_on() {
        return None;
    }
    let current = Version::this_program();
    let record = RecordFile::beside(&services.settings).load();
    record
        .newer_than(&current)
        .map(|newest| crate::version::notice_for_person(newest, &current))
}

/// Starts the SDK's mock, connects with the SDK's client and reads three frames.
async fn fake_game_self_test() -> Result<usize, String> {
    let wanted = 3;
    let run = async move {
        let server = MockServer::builder()
            .frames(sample_frames(wanted))
            .interval(Duration::from_millis(5))
            .actions([("mock_action", "mock")])
            .end_stream()
            .start()
            .await;
        let link = connect(&server.addr().to_string(), None)
            .await
            .map_err(|error| error.to_string())?;
        let actions = list_triggerable_actions(&link)
            .await
            .map_err(|error| error.to_string())?;
        if actions.len() != 1 {
            return Err("the fake game did not list its action".to_owned());
        }
        let mut stream = service_client(&link)
            .telemetry_stream(TelemetryStreamRequest {})
            .await
            .map_err(|status| status.to_string())?
            .into_inner();
        let mut frames = 0;
        while let Some(_frame) = stream
            .message()
            .await
            .map_err(|status| status.to_string())?
        {
            frames += 1;
        }
        drop(stream);
        server.shutdown().await;
        if frames == wanted {
            Ok(frames)
        } else {
            Err(format!("{frames} of {wanted} frames arrived"))
        }
    };
    // The SDK's mock panics when it cannot bind a port: run it in a task to catch that.
    match tokio::time::timeout(Duration::from_secs(10), tokio::spawn(run)).await {
        Ok(Ok(result)) => result,
        Ok(Err(_)) => Err("it could not start (no port on 127.0.0.1 could be opened)".to_owned()),
        Err(_) => Err("it did not finish within 10 seconds".to_owned()),
    }
}

/// What `sc-blackbox-mcp mock` was asked for.
#[derive(Debug, Clone)]
pub struct MockOptions {
    /// A capture file to replay.
    pub capture: Option<PathBuf>,
    /// The name of the made-up scenario to send when there is no capture file.
    pub frames: String,
    /// A made-up passphrase the fake game demands.
    pub passphrase: Option<String>,
    /// Milliseconds between two frames.
    pub interval_ms: u64,
}

/// `sc-blackbox-mcp mock`: runs the fake game until `stop` completes. Prints the address
/// first. Returns whether it ran.
pub async fn mock(
    terminal: &mut dyn Terminal,
    options: MockOptions,
    stop: impl std::future::Future<Output = ()>,
) -> bool {
    if options.interval_ms == 0 || options.interval_ms > 60_000 {
        terminal.say("--interval-ms must be from 1 to 60000.");
        return false;
    }
    // The same check as the tools', before anything looks at the path.
    if let Some(Err(error)) = options.capture.as_deref().map(check_on_this_computer) {
        terminal.say(&format!(
            "The capture file cannot be replayed. {}",
            error.error
        ));
        terminal.say(&error.next);
        terminal.say("Or leave --capture out for a made-up flight.");
        return false;
    }
    let (frames, frames_from) = match &options.capture {
        // The same reading as the tools': a regular file, of a size this program reads.
        Some(path) => match read_capture(path).await {
            Ok(frames) if frames.is_empty() => {
                terminal.say(&format!(
                    "The capture file {} holds no frames, so there is nothing to replay.",
                    path.display()
                ));
                terminal.say("Name a capture file with frames in it, or leave --capture out for a made-up flight.");
                return false;
            }
            Ok(frames) => {
                let count = frames.len();
                (
                    frames,
                    format!("{count} frames replayed from {}", path.display()),
                )
            }
            Err(_) if !path.exists() => {
                terminal.say(&format!(
                    "The capture file {} cannot be replayed: it is not there.",
                    path.display()
                ));
                terminal.say("Check the path, or leave --capture out for a made-up flight.");
                return false;
            }
            Err(error) => {
                terminal.say(&format!(
                    "The capture file cannot be replayed. {}",
                    error.error
                ));
                terminal.say(&error.next);
                terminal.say("Or leave --capture out for a made-up flight.");
                return false;
            }
        },
        None => match scenario::frames(&options.frames, 20) {
            Some(Ok(frames)) => {
                let count = frames.len();
                let what = match options.frames.as_str() {
                    "flight" => "a made-up flight".to_owned(),
                    name => format!("the made-up scenario {name}"),
                };
                (frames, format!("{count} frames of {what}"))
            }
            _ => {
                terminal.say(&format!(
                    "The made-up scenario {} could not be built. This is a bug in sc-blackbox-mcp.",
                    options.frames
                ));
                return false;
            }
        },
    };
    let mut builder = MockServer::builder()
        .frames(frames)
        .interval(Duration::from_millis(options.interval_ms))
        .list_actions(ListActions::Ok(default_actions()));
    // Without the blanks around it: the SDK's client cuts them off what it sends.
    let passphrase = options
        .passphrase
        .as_deref()
        .map(str::trim)
        .filter(|passphrase| !passphrase.is_empty());
    let demands = passphrase.is_some();
    if let Some(passphrase) = passphrase {
        builder = builder.passphrase(passphrase);
    }
    let server = match tokio::spawn(builder.start()).await {
        Ok(server) => server,
        Err(_) => {
            terminal.say("The fake game could not start: no port on 127.0.0.1 could be opened.");
            return false;
        }
    };
    terminal.say(&format!("Fake game listening at {}", server.addr()));
    terminal.say(&format!(
        "  Frames: {frames_from}, one every {} ms. {}",
        options.interval_ms,
        if options.capture.is_some() {
            REPLAY_PRIVACY
        } else {
            "Every name and number is made up."
        }
    ));
    terminal.say(&format!(
        "  Passphrase: {}.",
        if demands {
            "demanded (the one you gave)"
        } else {
            "none, every call is accepted"
        }
    ));
    terminal.say("  Point your client at that address. Press Ctrl-C to stop.");

    stop.await;

    let counters = server.counters();
    terminal.say("");
    terminal.say(&format!(
        "Stopped. Streams opened: {}, frames sent: {}, actions triggered: {}, calls refused for the passphrase: {}.",
        counters.stream_opens,
        counters.frames_sent,
        counters.trigger_calls.len(),
        counters.rejected_calls
    ));
    // The SDK's shutdown waits for open streams; do not wait for them for ever.
    let _ = tokio::time::timeout(Duration::from_secs(1), server.shutdown()).await;
    true
}

/// Sends the log to standard error, with secrets removed. Standard output belongs to the
/// MCP protocol.
///
/// The level comes from the environment variable `SC_BLACKBOX_LOG` (off, error, warn,
/// info, debug; default warn). The HTTP and gRPC crates are held at warn whatever the
/// level, because their detailed logs describe every header.
pub fn init_logging(redactor: Redactor) {
    use tracing::Level;
    use tracing_subscriber::{filter::Targets, layer::SubscriberExt, util::SubscriberInitExt};

    let level = match std::env::var(LOG_ENV)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "off" | "none" => return,
        "error" => Level::ERROR,
        "info" => Level::INFO,
        "debug" | "trace" => Level::DEBUG,
        _ => Level::WARN,
    };
    let targets = Targets::new()
        .with_default(level)
        .with_target("h2", Level::WARN)
        .with_target("hyper", Level::WARN)
        .with_target("hyper_util", Level::WARN)
        .with_target("tonic", Level::WARN)
        .with_target("tower", Level::WARN);
    let layer = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_writer(move || ScrubbedWriter::new(io::stderr(), redactor.clone()));
    let _ = tracing_subscriber::registry()
        .with(layer)
        .with(targets)
        .try_init();
}

/// A panic message goes to standard error through the redactor, like every log line.
pub fn install_panic_hook(redactor: Redactor) {
    std::panic::set_hook(Box::new(move |info| {
        let message = info
            .payload()
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| {
                info.payload()
                    .downcast_ref::<&str>()
                    .map(|text| (*text).to_owned())
            })
            .unwrap_or_else(|| "no message".to_owned());
        let place = info
            .location()
            .map(|location| format!("{}:{}", location.file(), location.line()))
            .unwrap_or_default();
        let _ = writeln!(
            io::stderr(),
            "sc-blackbox-mcp: a task stopped at {place}: {}",
            redactor.scrub(&message)
        );
    }));
}

/// Builds the server for these switches and services.
pub fn build_server(
    args: &ServeArgs,
    services: Services,
) -> Result<(BlackboxServer, Arc<TelemetryModule>, Arc<Env>), String> {
    let mut env = Env::new(services.confirm, services.secrets)
        .with_env_passphrase(services.env_passphrase)
        .with_game_profile(services.settings, services.game_places);
    // The address is kept as it was read: a host and a port, and nothing else.
    let game_address = match &args.game_address {
        Some(address) => Some(
            parse_address(address)
                .map_err(|refused| format!("--game-address: {refused}"))?
                .to_string(),
        ),
        None => None,
    };
    env.live = args.live;
    // Actions against a game need both switches.
    env.live_actions = args.live && args.live_actions;
    env.game_address = game_address.filter(|_| args.live);
    let env = Arc::new(env);
    let telemetry = Arc::new(TelemetryModule::new(env.clone()));
    let mut registry = Registry::new();
    registry.register(telemetry.clone())?;
    let server = BlackboxServer::new(Arc::new(registry), env.clone());
    Ok((server, telemetry, env))
}

/// `sc-blackbox-mcp serve`: runs the MCP server on standard input and output until the
/// client goes away.
pub async fn serve(args: ServeArgs, services: Services) -> Result<(), String> {
    let check = DailyCheck {
        fetch: services.web.clone(),
        settings: services.settings.clone(),
        record: RecordFile::beside(&services.settings),
        environment: services.version_check_env.clone(),
    };
    let program = services.program.clone();
    let (server, telemetry, env) = build_server(&args, services)?;
    install_panic_hook(env.redactor.clone());
    init_logging(env.redactor.clone());
    // What an update on Windows had to leave beside the program while it ran.
    if cfg!(windows) {
        if let Ok(program) = &program {
            update::remove_left_over(program);
        }
    }
    // Once a day at most, in a thread of its own: the server does not wait for it.
    check.start(server.notice());
    tracing::info!(
        version = VERSION,
        live = env.live,
        live_actions = env.live_actions,
        "sc-blackbox-mcp serves MCP on standard input and output"
    );
    if io::stdin().is_terminal() {
        // Standard output belongs to the protocol, so this goes to standard error.
        eprintln!("{STARTED_BY_HAND}");
    }
    let result = server
        .serve_on(tokio::io::stdin(), tokio::io::stdout())
        .await;
    telemetry.state().shut_down().await;
    result
}

/// `sc-blackbox-mcp skill`: writes the embedded skill into `folder` and says what it
/// wrote. Returns whether the skill is there now.
pub fn skill(terminal: &mut dyn Terminal, folder: &Path, replace: bool) -> bool {
    let count = |number: usize| match number {
        1 => "1 file".to_owned(),
        number => format!("{number} files"),
    };
    match write_skill(folder, replace) {
        Ok(report) => {
            let place = report.folder.display();
            if report.written.is_empty() && report.replaced.is_empty() {
                terminal.say(&format!(
                    "The skill {SKILL_NAME} is already in {place}: {}, all the same as in \
                     this program. Nothing was written.",
                    count(report.unchanged.len())
                ));
            } else {
                terminal.say(&format!("Wrote the skill {SKILL_NAME} to {place}"));
                if !report.written.is_empty() {
                    terminal.say(&format!("  New: {}.", count(report.written.len())));
                }
                if !report.replaced.is_empty() {
                    terminal.say(&format!(
                        "  Replaced: {} ({}).",
                        count(report.replaced.len()),
                        report.replaced.join(", ")
                    ));
                }
                if !report.unchanged.is_empty() {
                    terminal.say(&format!(
                        "  Already the same: {}.",
                        count(report.unchanged.len())
                    ));
                }
                terminal.say(&format!(
                    "  The skill starts at {}",
                    report.folder.join("SKILL.md").display()
                ));
            }
            if !report.left_alone.is_empty() {
                terminal.say(&format!(
                    "  Not part of the skill and left alone: {} ({}).",
                    count(report.left_alone.len()),
                    report.left_alone.join(", ")
                ));
            }
            terminal.say(
                "An assistant finds the skill when that folder is inside its skills folder. \
                 Start a new session in the assistant so that it reads it.",
            );
            true
        }
        Err(SkillError::Tilde) => {
            terminal.say(
                "Nothing was written. The folder starts with ~, and your shell did not turn \
                 that into your home folder.",
            );
            terminal.say("  Next: give the full path, or write $HOME in place of ~.");
            false
        }
        Err(SkillError::Link { path }) => {
            terminal.say(&format!(
                "Nothing was written. {} is a link to another place (a symbolic link or a \
                 junction). The skill command writes through no link, so that it cannot change \
                 a file outside the skill's folder.",
                path.display()
            ));
            terminal.say(
                "  Next: remove the link, or name a folder with no link in it, and run the \
                 command again.",
            );
            false
        }
        Err(SkillError::Differs {
            folder: place,
            files,
        }) => {
            terminal.say(&format!(
                "Nothing was written. {} in {} hold{} something other than this program's \
                 skill:",
                count(files.len()),
                place.display(),
                if files.len() == 1 { "s" } else { "" }
            ));
            for file in &files {
                terminal.say(&format!("  {file}"));
            }
            terminal.say(
                "They may be changes of your own, or the skill of another version of this \
                 program.",
            );
            terminal.say(&format!(
                "  Next: to replace them, run again with --replace: sc-blackbox-mcp skill \
                 {} --replace",
                folder.display()
            ));
            false
        }
        Err(SkillError::Io { path, error }) => {
            terminal.say(&format!(
                "The skill could not be written to {}: {error}",
                path.display()
            ));
            terminal.say(
                "  Next: correct that, or name a folder you may write to, and run the command \
                 again. It is safe to run twice.",
            );
            false
        }
    }
}

/// Runs the command line with these services. Returns the process's exit code.
pub async fn run(cli: Cli, mut services: Services) -> u8 {
    let mut terminal = StdTerminal;
    match cli.command {
        None => exit_code(serve(cli.serve, services).await),
        Some(Command::Serve(args)) => exit_code(serve(args, services).await),
        Some(Command::Setup {
            version_check: Some(switch),
            ..
        }) => u8::from(!set_version_check(&mut terminal, &services, switch)),
        Some(Command::Setup {
            forget,
            game_address,
            game_folder,
            version_check: None,
        }) => {
            if let Some(address) = game_address {
                match parse_address(&address) {
                    Ok(address) => {
                        services.game_address = address;
                        services.game_address_named = true;
                    }
                    Err(refused) => return exit_code(Err(format!("--game-address: {refused}"))),
                }
            }
            services.game_folder = game_folder;
            u8::from(!setup(&mut terminal, &services, forget).await)
        }
        Some(Command::Doctor { game, game_address }) => {
            if let Some(address) = game_address {
                match parse_address(&address) {
                    Ok(address) => {
                        services.game_address = address;
                        services.game_address_named = true;
                    }
                    Err(refused) => return exit_code(Err(format!("--game-address: {refused}"))),
                }
            }
            u8::from(!doctor(&mut terminal, &services, game).await)
        }
        Some(Command::Mock {
            capture,
            frames,
            passphrase,
            interval_ms,
        }) => {
            let stop = async {
                let _ = tokio::signal::ctrl_c().await;
            };
            let options = MockOptions {
                capture,
                frames,
                passphrase,
                interval_ms,
            };
            u8::from(!mock(&mut terminal, options, stop).await)
        }
        Some(Command::Skill { folder, replace }) => {
            u8::from(!skill(&mut terminal, &folder, replace))
        }
        Some(Command::Update) => {
            let updater = Updater {
                fetch: services.web.clone(),
                program: services.program.clone(),
                current: Version::this_program(),
                target: BUILD_TARGET.to_owned(),
                home: services.home.clone(),
                run: Arc::new(update::run_program),
                aside_first: cfg!(windows),
            };
            u8::from(!update::update(&mut terminal, &updater))
        }
    }
}

fn exit_code(result: Result<(), String>) -> u8 {
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("sc-blackbox-mcp: {error}");
            1
        }
    }
}

/// The game address the commands for people use.
pub fn default_game_address() -> GameAddress {
    parse_address(DEFAULT_GAME_ADDRESS).expect("the game's default address is host:port")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_that_ends_is_no_answer_and_enter_is_an_empty_one() {
        let read = |typed: &str| read_answer(&mut typed.as_bytes());
        assert_eq!(
            read("").expect_err("Ctrl-D").kind(),
            io::ErrorKind::UnexpectedEof
        );
        assert_eq!(read("\n").expect("Enter"), "");
        assert_eq!(read(" yes \r\nno\n").expect("one line"), "yes");
        assert_eq!(read("n").expect("a line without its end"), "n");
    }

    #[test]
    fn a_folder_that_was_named_gets_its_full_path() {
        // The tests run in this package's folder.
        let here = std::env::current_dir().expect("a folder");
        assert_eq!(full_path(Path::new("tests")), here.join("tests"));
        // "." and ".." get the name of the folder they mean.
        assert_eq!(full_path(Path::new(".")).file_name(), here.file_name());
        assert_eq!(
            full_path(Path::new("tests/common/..")).file_name(),
            Some("tests".as_ref())
        );
        // A full path stays as it was typed, and a folder that is not there is passed on.
        assert_eq!(full_path(&here), here);
        assert!(full_path(Path::new("not-there/LIVE")).ends_with("not-there/LIVE"));
        assert_eq!(full_path(Path::new("")), Path::new(""));
    }

    #[test]
    fn only_enter_and_yes_agree() {
        for yes in ["", "  ", "y", "Y", "yes", " Yes "] {
            assert!(agrees(yes), "{yes:?}");
        }
        for no in ["n", "no", "N", "q", "maybe", "later", "\u{4}"] {
            assert!(!agrees(no), "{no:?}");
        }
    }
}
