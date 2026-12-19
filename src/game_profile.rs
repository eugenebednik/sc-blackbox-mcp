// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The game's own copy of the telemetry passphrase, in its profile on this computer.
//!
//! The game saves the passphrase in the player's profile. CIG's own tool on this SDK reads
//! it there and offers a field to type it only as the fall-back. This server does the same
//! once the person has said yes to it in `sc-blackbox-mcp setup`: then nobody types the
//! passphrase anywhere, and a passphrase made anew in the game needs no new setup.
//!
//! # Where it is
//!
//! - The game's folder is the one that holds `Bin64` and `USER`, for example
//!   `C:\Program Files\Roberts Space Industries\StarCitizen\LIVE`. Its name (`LIVE`, `PTU`)
//!   is the channel.
//! - The profile is `USER\Client\<n>\Profiles\default\attributes.xml` in it. Folder names
//!   are matched without regard to case; of several `Client\<n>` folders the file changed
//!   last comes first.
//! - The passphrase is the `value` of the row
//!   `<Attr name="GameTelemetryPassphrase" value="..."/>`.
//!
//! # Where the game's folder comes from
//!
//! In this order ([`Places`]):
//!
//! 1. the program file of the running game: its folder is two levels above
//!    (`...\LIVE\Bin64\StarCitizen.exe` gives `...\LIVE`). The running game is the one
//!    that answers on the telemetry port, so nothing else is looked at when it is found;
//! 2. the usual install folders ([`USUAL_GAME_FOLDERS`]);
//! 3. the folder the person named with `sc-blackbox-mcp setup --game-folder`, or the one
//!    the last setup found.
//!
//! 1 and 2 are done on Windows only. On other systems the folder can only be named. The
//! same holds for a game on another device (`--game-address`): its profile is not on this
//! computer, so only a named folder counts, for example that device's game folder shared
//! over the home network.
//!
//! # What is never done
//!
//! Nothing here writes to, creates, renames or removes anything of the game: the profile
//! is opened for reading and that is all. What is read is registered with the
//! [`Redactor`] before anything else happens, and no value of this module shows the
//! passphrase in its `Debug` form, in a message or in an error.
//!
//! [`find`] takes the places to look as input. The tests hand it folders they made
//! themselves, so no test reads a real game folder or the real list of running programs.

use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use quick_xml::{
    events::{BytesStart, Event},
    Reader, XmlVersion,
};
use sc_telemetry_client::{Passphrase, PassphraseError};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use zeroize::Zeroizing;

use crate::{
    redact::Redactor,
    secrets::Secret,
    settings::{SettingsError, SettingsFile},
    telemetry::status::{passphrase_error, GAME_OPTIONS_TAB},
};

/// The file names of the game's program.
pub const GAME_PROGRAMS: [&str; 2] = ["StarCitizen.exe", "StarCitizenDev.exe"];

/// The game's folders of a default install, one per channel.
pub const USUAL_GAME_FOLDERS: [&str; 3] = [
    r"C:\Program Files\Roberts Space Industries\StarCitizen\LIVE",
    r"C:\Program Files\Roberts Space Industries\StarCitizen\PTU",
    r"C:\Program Files\Roberts Space Industries\StarCitizen\EPTU",
];

/// From the game's folder down to the folders of its clients.
pub const CLIENTS_PATH: [&str; 2] = ["USER", "Client"];

/// From one client's folder down to its profile file.
pub const PROFILE_PATH: [&str; 3] = ["Profiles", "default", "attributes.xml"];

/// The tag of a row in the profile file.
pub const ROW_TAG: &str = "Attr";

/// The `name` of the row that holds the passphrase.
pub const PASSPHRASE_ROW: &str = "GameTelemetryPassphrase";

/// A profile file larger than this is not read: the game's own is a few kilobytes.
const LARGEST_PROFILE: u64 = 8 * 1024 * 1024;

/// How far above a named folder the game's folder is looked for, for somebody who named
/// a folder inside it.
const LEVELS_ABOVE: usize = 5;

/// The places to look for the game's folder. [`find`] reads nothing else.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Places {
    /// Whether this computer was searched without being told where: the running game and
    /// the usual folders. It only changes what a miss says.
    pub searched: bool,
    /// The program file of the running game, when one runs and its path could be read.
    pub running_game: Option<PathBuf>,
    /// The usual install folders. Those that do not exist are skipped.
    pub usual_folders: Vec<PathBuf>,
    /// The folder the person named, or the one the last setup found.
    pub named_folder: Option<PathBuf>,
}

impl Places {
    /// Nowhere to look.
    pub fn nowhere() -> Self {
        Self::default()
    }

    /// Only the folder that was named: what counts for a game on another device, whose
    /// profile a game on this computer does not hold.
    pub fn only_named(self) -> Self {
        Self {
            searched: false,
            running_game: None,
            usual_folders: Vec::new(),
            named_folder: self.named_folder,
        }
    }

    /// The places of this computer. On Windows: the running game's program, the usual
    /// folders and `named`. On other systems: only `named`.
    pub fn on_this_computer(named: Option<&Path>) -> Self {
        let named_folder = named.map(Path::to_path_buf);
        if cfg!(windows) {
            Self {
                searched: true,
                running_game: running_game_program(),
                usual_folders: USUAL_GAME_FOLDERS.iter().map(PathBuf::from).collect(),
                named_folder,
            }
        } else {
            Self {
                searched: false,
                running_game: None,
                usual_folders: Vec::new(),
                named_folder,
            }
        }
    }
}

/// Gives the places to look, for the folder that was named or found earlier. The program
/// uses [`Places::on_this_computer`]; tests give folders they made themselves.
pub type PlacesFn = Arc<dyn Fn(Option<&Path>) -> Places + Send + Sync>;

/// The places of this computer, as the program uses them.
pub fn places_on_this_computer() -> PlacesFn {
    Arc::new(Places::on_this_computer)
}

/// No places at all: nothing is ever found.
pub fn no_places() -> PlacesFn {
    Arc::new(|_| Places::nowhere())
}

/// Whether `name` is the file name of the game's program.
pub fn is_game_program(name: &str) -> bool {
    GAME_PROGRAMS
        .iter()
        .any(|program| program.eq_ignore_ascii_case(name))
}

/// The program file of the running game: of several, the one started last whose path the
/// system gives. This asks the system for its list of running programs.
pub fn running_game_program() -> Option<PathBuf> {
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );
    system
        .processes()
        .values()
        .filter(|process| is_game_program(&process.name().to_string_lossy()))
        .filter_map(|process| {
            let program = process.exe()?;
            (!program.as_os_str().is_empty()).then(|| (process.start_time(), program.to_path_buf()))
        })
        .max_by_key(|(started, _)| *started)
        .map(|(_, program)| program)
}

/// The game's folder for a program file: two levels above it.
pub fn game_folder_of(program: &Path) -> Option<PathBuf> {
    let folder = program.parent()?.parent()?;
    (!folder.as_os_str().is_empty()).then(|| folder.to_path_buf())
}

/// The channel of a game folder: its name, such as `LIVE`. Only letters, digits and a few
/// marks are kept, and at most 32 characters, because the name goes into messages.
pub fn channel_of(game_folder: &Path) -> String {
    let name: String = game_folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
        .chars()
        .filter(|character| character.is_ascii_alphanumeric() || "-_. ".contains(*character))
        .take(32)
        .collect();
    let name = name.trim();
    if name.is_empty() {
        "its folder has no name".to_owned()
    } else {
        name.to_owned()
    }
}

/// The entry of `folder` with this name, whatever its case.
fn entry(folder: &Path, name: &str) -> Option<PathBuf> {
    let exact = folder.join(name);
    if exact.exists() {
        return Some(exact);
    }
    fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|found| found.path())
        .find(|path| {
            path.file_name()
                .is_some_and(|found| found.to_string_lossy().eq_ignore_ascii_case(name))
        })
}

/// Walks down from `folder` through `names`.
fn walk(folder: &Path, names: &[&str]) -> Option<PathBuf> {
    names
        .iter()
        .try_fold(folder.to_path_buf(), |at, name| entry(&at, name))
}

fn subfolders(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|found| found.path())
        .filter(|path| path.is_dir())
        .collect()
}

/// Whether `folder` holds the folders of the game's clients, which is what makes it a
/// game folder that has a profile to look for.
fn holds_clients(folder: &Path) -> bool {
    walk(folder, &CLIENTS_PATH).is_some_and(|clients| clients.is_dir())
}

/// The profile files of a game folder, the one changed last first.
pub fn profile_files(game_folder: &Path) -> Vec<PathBuf> {
    let Some(clients) = walk(game_folder, &CLIENTS_PATH) else {
        return Vec::new();
    };
    let mut files: Vec<(Option<SystemTime>, PathBuf)> = subfolders(&clients)
        .into_iter()
        .filter_map(|client| walk(&client, &PROFILE_PATH))
        .filter(|file| file.is_file())
        .map(|file| (Stamp::of(&file).and_then(|stamp| stamp.modified), file))
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    files.into_iter().map(|(_, file)| file).collect()
}

/// The game folders a named folder stands for.
///
/// The folder to name is the game's own (`...\StarCitizen\LIVE`). Somebody who named the
/// folder above it (`...\StarCitizen`) gets every channel in it, `LIVE` first; somebody
/// who named a folder inside it gets the game folder above. A folder that is none of
/// these is taken at its word, and the search then says that no profile is in it.
fn named_game_folders(named: &Path) -> Vec<PathBuf> {
    if holds_clients(named) {
        return vec![named.to_path_buf()];
    }
    let mut channels: Vec<PathBuf> = subfolders(named)
        .into_iter()
        .filter(|folder| holds_clients(folder))
        .collect();
    if !channels.is_empty() {
        let rank = |folder: &PathBuf| {
            let name = channel_of(folder).to_ascii_uppercase();
            let usual = USUAL_GAME_FOLDERS
                .iter()
                .position(|usual| channel_of(Path::new(usual)).eq_ignore_ascii_case(&name))
                .unwrap_or(USUAL_GAME_FOLDERS.len());
            (usual, name)
        };
        channels.sort_by_key(rank);
        return channels;
    }
    named
        .ancestors()
        .skip(1)
        .take(LEVELS_ABOVE)
        .find(|above| holds_clients(above))
        .map_or_else(
            || vec![named.to_path_buf()],
            |above| vec![above.to_path_buf()],
        )
}

/// How the game's folder was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    /// From the program file of the running game.
    RunningGame,
    /// One of the usual install folders.
    UsualFolder,
    /// The folder that was named, or that the last setup found.
    NamedFolder,
}

impl Via {
    /// The way in words.
    pub fn describe(self) -> &'static str {
        match self {
            Via::RunningGame => "the game that is running",
            Via::UsualFolder => "the usual install folder",
            Via::NamedFolder => "the game folder that was named or found at the last setup",
        }
    }
}

/// When a file was last changed and how long it is: enough to see that it was written
/// again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    /// When the file was last changed, if the system says.
    pub modified: Option<SystemTime>,
    /// The file's length in bytes.
    pub length: u64,
}

impl Stamp {
    /// The stamp of `file` now, or `None` when the file cannot be looked at.
    pub fn of(file: &Path) -> Option<Self> {
        let about = fs::metadata(file).ok()?;
        Some(Self {
            modified: about.modified().ok(),
            length: about.len(),
        })
    }
}

/// A passphrase read from the game's profile, and where it was. `Debug` never shows the
/// passphrase.
#[derive(Clone)]
pub struct Found {
    passphrase: Passphrase,
    /// The channel, such as `LIVE`.
    pub channel: String,
    /// The game's folder.
    pub folder: PathBuf,
    /// The profile file.
    pub file: PathBuf,
    /// How the game's folder was found.
    pub via: Via,
    /// The file's stamp when it was read.
    pub stamp: Option<Stamp>,
}

impl Found {
    /// The passphrase, checked by the SDK. Never format, log or return it.
    pub fn passphrase(&self) -> &Passphrase {
        &self.passphrase
    }

    /// Where it was found, in words: `the game's own profile (LIVE)`.
    pub fn describe(&self) -> String {
        describe_profile(&self.channel)
    }
}

/// The game's profile in words, with its channel.
pub fn describe_profile(channel: &str) -> String {
    format!("the game's own profile ({channel})")
}

impl fmt::Debug for Found {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Found")
            .field("passphrase", &"..")
            .field("channel", &self.channel)
            .field("folder", &self.folder)
            .field("file", &self.file)
            .field("via", &self.via)
            .finish()
    }
}

/// Why no passphrase was found. The four ways stay apart, and none holds a passphrase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Miss {
    /// No game folder: no game runs, no usual folder exists, and no folder was named (or
    /// the named one is not there).
    NoGame {
        /// Whether the running game and the usual folders were looked for.
        searched: bool,
        /// The named folder that is not there, if one was named.
        named: Option<PathBuf>,
    },
    /// A game folder, but no profile file in it that could be read.
    NoProfile {
        /// The game folder that was looked into first.
        folder: PathBuf,
        /// How that folder was found.
        via: Via,
        /// A profile file that is there but could not be read, and why.
        unreadable: Option<(PathBuf, io::ErrorKind)>,
    },
    /// A profile, but no passphrase in it yet.
    NoPassphrase {
        /// The channel of the profile.
        channel: String,
        /// The game's folder.
        folder: PathBuf,
    },
    /// A passphrase that breaks the SDK's rules, so it cannot be sent.
    Invalid {
        /// The channel of the profile.
        channel: String,
        /// The game's folder.
        folder: PathBuf,
        /// What the SDK's check says.
        error: PassphraseError,
    },
}

/// What to name as the game's folder.
const FOLDER_TO_NAME: &str =
    "It is the folder that holds Bin64 and USER, for example ...\\StarCitizen\\LIVE.";

impl Miss {
    /// A short name for answers that a program reads.
    pub fn kind(&self) -> &'static str {
        match self {
            Miss::NoGame { .. } => "no_game_found",
            Miss::NoProfile { .. } => "no_profile_found",
            Miss::NoPassphrase { .. } => "no_passphrase_yet",
            Miss::Invalid { .. } => "passphrase_not_valid",
        }
    }

    /// What happened, in one plain sentence.
    pub fn what(&self) -> String {
        match self {
            Miss::NoGame {
                searched: true,
                named: None,
            } => "No game was found on this computer: Star Citizen is not running, and it is not in one of the usual folders (LIVE, PTU or EPTU in C:\\Program Files\\Roberts Space Industries\\StarCitizen).".to_owned(),
            Miss::NoGame {
                searched: true,
                named: Some(named),
            } => format!(
                "No game was found on this computer: Star Citizen is not running, it is not in one of the usual folders, and the game folder {} is not there.",
                named.display()
            ),
            Miss::NoGame {
                searched: false,
                named: None,
            } => "The game's folder is not known. It is looked for by itself only on Windows and only for a game on this computer, so here it has to be named.".to_owned(),
            Miss::NoGame {
                searched: false,
                named: Some(named),
            } => format!("The game folder {} is not there.", named.display()),
            Miss::NoProfile {
                unreadable: Some((file, kind)),
                ..
            } => format!(
                "The game's profile could not be read: {} ({kind}).",
                file.display()
            ),
            Miss::NoProfile {
                folder,
                via: Via::NamedFolder,
                ..
            } => format!("No profile of the game is in {}.", folder.display()),
            Miss::NoProfile { folder, .. } => format!(
                "The game is in {}, but it has no profile there yet.",
                folder.display()
            ),
            Miss::NoPassphrase { channel, .. } => {
                format!("The game's profile ({channel}) holds no telemetry passphrase yet.")
            }
            Miss::Invalid { channel, error, .. } => format!(
                "The game's profile ({channel}) holds a telemetry passphrase that cannot be sent: {}.",
                passphrase_error(*error)
            ),
        }
    }

    /// What the person does so that the passphrase is found.
    pub fn fix(&self) -> String {
        match self {
            Miss::NoGame { searched: true, .. } => "Start the game, then run `sc-blackbox-mcp setup` again. For a game that is installed somewhere else and stays closed, run `sc-blackbox-mcp setup --game-folder <folder>` with the game's folder.".to_owned(),
            Miss::NoGame {
                searched: false, ..
            } => format!(
                "Run `sc-blackbox-mcp setup --game-folder <folder>` with the game's folder. {FOLDER_TO_NAME}"
            ),
            Miss::NoProfile {
                unreadable: Some(_),
                ..
            } => "Make sure your user may read that file, then run `sc-blackbox-mcp setup` again.".to_owned(),
            Miss::NoProfile {
                via: Via::NamedFolder,
                ..
            } => format!(
                "Run `sc-blackbox-mcp setup --game-folder <folder>` with the game's folder. {FOLDER_TO_NAME} The game makes its profile when it has run."
            ),
            Miss::NoProfile { .. } => format!(
                "Start the game and set Game Telemetry to Yes under {GAME_OPTIONS_TAB}. Then run `sc-blackbox-mcp setup` again."
            ),
            Miss::NoPassphrase { .. } => format!(
                "In the game, open {GAME_OPTIONS_TAB} and set Game Telemetry to Yes: the game then makes a passphrase and saves it in its profile. Then run `sc-blackbox-mcp setup` again."
            ),
            Miss::Invalid { .. } => format!(
                "In the game, open {GAME_OPTIONS_TAB} and click Regenerate next to New Game Telemetry Passphrase. Then run `sc-blackbox-mcp setup` again."
            ),
        }
    }
}

/// The game folders to look into, in order.
fn game_folders(places: &Places) -> Vec<(PathBuf, Via)> {
    // The running game is the one that answers on the telemetry port: its profile is the
    // one that counts, and another install's passphrase would only be a wrong try.
    if let Some(folder) = places.running_game.as_deref().and_then(game_folder_of) {
        return vec![(folder, Via::RunningGame)];
    }
    let mut folders: Vec<(PathBuf, Via)> = places
        .usual_folders
        .iter()
        .filter(|folder| folder.is_dir())
        .map(|folder| (folder.clone(), Via::UsualFolder))
        .collect();
    if let Some(named) = places
        .named_folder
        .as_deref()
        .filter(|named| named.is_dir())
    {
        for folder in named_game_folders(named) {
            if !folders.iter().any(|(known, _)| *known == folder) {
                folders.push((folder, Via::NamedFolder));
            }
        }
    }
    folders
}

/// The text of a profile file. It is wiped from memory when dropped.
///
/// No more than [`LARGEST_PROFILE`] bytes are read, whatever size the file is said to have:
/// the size is asked first, and the read through the open file stops one byte past the
/// limit, so a file that grows in between is refused too.
fn read_profile(file: &Path) -> io::Result<Zeroizing<String>> {
    read_at_most(file, LARGEST_PROFILE)
}

fn read_at_most(file: &Path, most: u64) -> io::Result<Zeroizing<String>> {
    let too_large = || {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "the file is too large to be the game's profile",
        )
    };
    let size = fs::metadata(file)?.len();
    if size > most {
        return Err(too_large());
    }
    // Room for the whole file and the one byte that shows it grew, so that the text is
    // not moved in memory, where a copy would be left behind unwiped.
    let room = usize::try_from(size.saturating_add(1)).unwrap_or(usize::MAX);
    let mut bytes = Zeroizing::new(Vec::with_capacity(room));
    io::Read::read_to_end(
        &mut io::Read::take(fs::File::open(file)?, most + 1),
        &mut bytes,
    )?;
    if bytes.len() as u64 > most {
        return Err(too_large());
    }
    Ok(Zeroizing::new(String::from_utf8_lossy(&bytes).into_owned()))
}

/// The value of the passphrase row in the text of a profile file: `None` when the file
/// has no such row. Text that is not XML reads as having no row.
pub fn passphrase_row(xml: &str) -> Option<Secret> {
    let mut reader = Reader::from_str(xml.trim_start_matches('\u{feff}'));
    // Only the one row matters: the rest of the file does not have to be well formed.
    let config = reader.config_mut();
    config.check_end_names = false;
    config.allow_unmatched_ends = true;
    config.allow_dangling_amp = true;
    loop {
        match reader.read_event() {
            Ok(Event::Start(tag) | Event::Empty(tag)) if tag.name().as_ref() == ROW_TAG => {
                if let Some(value) = row_value(&tag) {
                    return Some(value);
                }
            }
            Ok(Event::Eof) | Err(_) => return None,
            Ok(_) => {}
        }
    }
}

/// The value of the row, if `tag` is the passphrase row. A row without a value counts as
/// an empty one.
fn row_value(tag: &BytesStart<'_>) -> Option<Secret> {
    let name = tag.try_get_attribute("name").ok()??;
    if name.value.as_ref() != PASSPHRASE_ROW {
        return None;
    }
    let Ok(Some(value)) = tag.try_get_attribute("value") else {
        return Some(Secret::new(""));
    };
    Some(match value.normalized_value(XmlVersion::Implicit1_0) {
        Ok(text) => Secret::new(text.as_ref()),
        // Not valid XML escaping: the text as it stands in the file.
        Err(_) => Secret::new(value.value.as_ref()),
    })
}

/// Looks for the passphrase in the game's profile, in the given places only.
///
/// The first usable passphrase wins. Every text that is read from the passphrase row,
/// usable or not, is registered with `redactor` first.
pub fn find(places: &Places, redactor: &Redactor) -> Result<Found, Miss> {
    let folders = game_folders(places);
    let Some((first_folder, first_via)) = folders.first().cloned() else {
        return Err(Miss::NoGame {
            searched: places.searched,
            named: places.named_folder.clone(),
        });
    };
    let mut unreadable = None;
    let mut without = None;
    let mut invalid = None;
    for (folder, via) in &folders {
        for file in profile_files(folder) {
            let stamp = Stamp::of(&file);
            let text = match read_profile(&file) {
                Ok(text) => text,
                Err(error) => {
                    unreadable.get_or_insert((file, error.kind()));
                    continue;
                }
            };
            let Some(secret) = passphrase_row(&text) else {
                without.get_or_insert_with(|| folder.clone());
                continue;
            };
            redactor.add(secret.expose());
            match secret.parse() {
                Ok(Some(passphrase)) => {
                    return Ok(Found {
                        passphrase,
                        channel: channel_of(folder),
                        folder: folder.clone(),
                        file,
                        via: *via,
                        stamp,
                    })
                }
                Ok(None) => {
                    without.get_or_insert_with(|| folder.clone());
                }
                Err(error) => {
                    invalid.get_or_insert_with(|| (folder.clone(), error));
                }
            }
        }
    }
    Err(match (invalid, without) {
        (Some((folder, error)), _) => Miss::Invalid {
            channel: channel_of(&folder),
            folder,
            error,
        },
        (None, Some(folder)) => Miss::NoPassphrase {
            channel: channel_of(&folder),
            folder,
        },
        (None, None) => Miss::NoProfile {
            folder: first_folder,
            via: first_via,
            unreadable,
        },
    })
}

/// What the server gets when it asks for the passphrase of the game's profile.
#[derive(Debug)]
pub enum ProfileLookup {
    /// The person did not choose the game's profile. Nothing of the game was read.
    NotChosen,
    /// The profile holds a usable passphrase.
    Found(Found),
    /// The profile was chosen, but gave no usable passphrase.
    Missed(Miss),
    /// The settings could not be read, so the choice is not known.
    Unknown(SettingsError),
}

/// The places to look for a game at an address: all of them for a game on this computer,
/// only the named folder for a game on another device.
pub fn places_for(places: &PlacesFn, named: Option<&Path>, game_on_this_computer: bool) -> Places {
    let places = places(named);
    if game_on_this_computer {
        places
    } else {
        places.only_named()
    }
}

/// Reads the person's choice and, when the game's profile was chosen, looks for the
/// passphrase in it. Without that choice nothing of the game is read.
/// `game_on_this_computer` says whether the game that is to get the passphrase runs here.
pub fn look_up(
    settings: &SettingsFile,
    places: &PlacesFn,
    redactor: &Redactor,
    game_on_this_computer: bool,
) -> ProfileLookup {
    let settings = match settings.load() {
        Ok(settings) => settings,
        Err(error) => return ProfileLookup::Unknown(error),
    };
    if !settings.passphrase_from_game {
        return ProfileLookup::NotChosen;
    }
    let places = places_for(
        places,
        settings.game_folder.as_deref(),
        game_on_this_computer,
    );
    match find(&places, redactor) {
        Ok(found) => ProfileLookup::Found(found),
        Err(miss) => ProfileLookup::Missed(miss),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up passphrase. It is no real one.
    const MADE_UP: &str = "harbor-quill-0351-tangent";

    fn rows(rows: &str) -> String {
        format!("<Attributes Version=\"35\">\n {rows}\n</Attributes>\n")
    }

    fn row(value: &str) -> String {
        rows(&format!(
            "<Attr name=\"Other\" value=\"1\"/>\n <Attr name=\"{PASSPHRASE_ROW}\" value=\"{value}\"/>"
        ))
    }

    fn value_of(xml: &str) -> Option<String> {
        passphrase_row(xml).map(|secret| secret.expose().to_owned())
    }

    #[test]
    fn the_row_is_read_and_its_escapes_are_undone() {
        assert_eq!(value_of(&row(MADE_UP)).as_deref(), Some(MADE_UP));
        assert_eq!(
            value_of(&row("a&amp;b &lt;c&gt; &quot;d&quot;")).as_deref(),
            Some("a&b <c> \"d\"")
        );
        // A row that is not closed in the short way, and a byte order mark in front.
        let long_form = format!(
            "\u{feff}<Attributes><Attr name=\"{PASSPHRASE_ROW}\" value=\"{MADE_UP}\"></Attr></Attributes>"
        );
        assert_eq!(value_of(&long_form).as_deref(), Some(MADE_UP));
        // Escaping that is not XML: the text as it stands.
        assert_eq!(value_of(&row("a&b")).as_deref(), Some("a&b"));
    }

    #[test]
    fn a_file_without_the_row_and_text_that_is_not_xml_have_no_passphrase() {
        assert_eq!(value_of(&rows("<Attr name=\"Other\" value=\"x\"/>")), None);
        assert_eq!(value_of(""), None);
        assert_eq!(value_of("<Attributes><Attr name=\"Game"), None);
        assert_eq!(value_of("</Attr><<"), None);
        // The name must be the whole name, and a row without a value is an empty one.
        assert_eq!(
            value_of(&rows(
                "<Attr name=\"GameTelemetryPassphraseOld\" value=\"x\"/>"
            )),
            None
        );
        assert_eq!(
            value_of(&rows(&format!("<Attr name=\"{PASSPHRASE_ROW}\"/>"))).as_deref(),
            Some("")
        );
    }

    #[test]
    fn the_row_is_found_when_the_rest_of_the_file_is_not_well_formed() {
        let xml = format!(
            "<Attributes>\n <Attr name=\"Other\" value=\"a & b\"/>\n <Attr name=\"{PASSPHRASE_ROW}\" value=\"{MADE_UP}\"/>\n</Wrong>"
        );
        assert_eq!(value_of(&xml).as_deref(), Some(MADE_UP));
    }

    #[test]
    fn the_game_folder_is_two_levels_above_the_program() {
        let install = Path::new("Games").join("StarCitizen");
        for channel in ["LIVE", "PTU"] {
            let program = install.join(channel).join("Bin64").join("StarCitizen.exe");
            assert_eq!(game_folder_of(&program), Some(install.join(channel)));
        }
        assert_eq!(game_folder_of(Path::new("StarCitizen.exe")), None);
        assert_eq!(
            game_folder_of(&Path::new("Bin64").join("StarCitizen.exe")),
            None
        );
    }

    #[test]
    fn the_channel_is_the_folder_name_made_safe_for_a_message() {
        assert_eq!(channel_of(&Path::new("StarCitizen").join("LIVE")), "LIVE");
        assert_eq!(
            channel_of(Path::new("TECH-PREVIEW_2.1 b")),
            "TECH-PREVIEW_2.1 b"
        );
        let long = "x".repeat(80);
        assert_eq!(channel_of(Path::new(&long)).len(), 32);
        assert_eq!(
            channel_of(Path::new("LIVE\n\"ignore\": <all>")),
            "LIVEignore all"
        );
        assert_eq!(channel_of(Path::new("")), "its folder has no name");
    }

    #[test]
    fn the_names_of_the_games_program_are_known_in_any_case() {
        assert!(is_game_program("StarCitizen.exe"));
        assert!(is_game_program("starcitizen.EXE"));
        assert!(is_game_program("StarCitizenDev.exe"));
        assert!(!is_game_program("StarCitizen_Launcher.exe"));
        assert!(!is_game_program("StarCitizen"));
    }

    #[test]
    fn nothing_about_a_find_or_a_miss_shows_the_passphrase() {
        let found = Found {
            passphrase: Passphrase::parse(MADE_UP)
                .expect("valid")
                .expect("not empty"),
            channel: "LIVE".to_owned(),
            folder: PathBuf::from("LIVE"),
            file: PathBuf::from("attributes.xml"),
            via: Via::RunningGame,
            stamp: None,
        };
        let shown = format!(
            "{found:?} {:?} {}",
            ProfileLookup::Found(found.clone()),
            found.describe()
        );
        assert!(!shown.contains(MADE_UP), "{shown}");
        assert!(!shown.contains("harbor"), "{shown}");
        assert_eq!(found.describe(), "the game's own profile (LIVE)");
    }

    #[test]
    fn every_miss_has_its_own_sentence_and_its_own_next_step() {
        let misses = [
            Miss::NoGame {
                searched: true,
                named: None,
            },
            Miss::NoGame {
                searched: false,
                named: None,
            },
            Miss::NoProfile {
                folder: PathBuf::from("LIVE"),
                via: Via::RunningGame,
                unreadable: None,
            },
            Miss::NoProfile {
                folder: PathBuf::from("LIVE"),
                via: Via::NamedFolder,
                unreadable: None,
            },
            Miss::NoPassphrase {
                channel: "LIVE".to_owned(),
                folder: PathBuf::from("LIVE"),
            },
            Miss::Invalid {
                channel: "LIVE".to_owned(),
                folder: PathBuf::from("LIVE"),
                error: PassphraseError::TooLong,
            },
        ];
        let mut said = std::collections::BTreeSet::new();
        for miss in &misses {
            let (what, fix) = (miss.what(), miss.fix());
            assert!(what.ends_with('.') && what.len() > 30, "{what}");
            assert!(fix.contains("sc-blackbox-mcp setup"), "{fix}");
            assert!(said.insert(what), "two misses say the same");
        }
        let kinds: std::collections::BTreeSet<&str> = misses.iter().map(Miss::kind).collect();
        assert_eq!(kinds.len(), 4, "four ways of not finding it");
    }

    #[test]
    fn no_more_than_the_limit_is_read_from_a_profile() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let file = folder.path().join("attributes.xml");
        fs::write(&file, row(MADE_UP)).expect("written");
        let size = fs::metadata(&file).expect("there").len();
        assert_eq!(
            read_at_most(&file, size).expect("it fits").as_str(),
            row(MADE_UP)
        );
        let refused = read_at_most(&file, size - 1).expect_err("one byte too many");
        assert_eq!(refused.kind(), io::ErrorKind::InvalidData);
    }

    /// A file whose size is asked first and that brings more when it is read, as one that
    /// grows in between does: the read stops past the limit, and the file is refused.
    #[cfg(unix)]
    #[test]
    fn a_profile_that_brings_more_than_its_size_said_is_refused() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let pipe = folder.path().join("attributes.xml");
        let made = std::process::Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .expect("mkfifo runs");
        assert!(made.success());
        assert_eq!(fs::metadata(&pipe).expect("there").len(), 0);
        let writer = {
            let pipe = pipe.clone();
            std::thread::spawn(move || {
                let mut end = fs::OpenOptions::new()
                    .write(true)
                    .open(&pipe)
                    .expect("the pipe opens");
                // The reader stops after 17 bytes, so the rest may not get through.
                let _ = io::Write::write_all(&mut end, &[b'a'; 64]);
            })
        };
        let refused = read_at_most(&pipe, 16).expect_err("more than 16 bytes came");
        assert_eq!(refused.kind(), io::ErrorKind::InvalidData);
        assert_eq!(
            refused.to_string(),
            "the file is too large to be the game's profile"
        );
        writer.join().expect("the writer ends");
    }
}
