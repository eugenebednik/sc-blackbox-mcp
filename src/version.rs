// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The daily version check, and the notice that a newer version is out.
//!
//! Once a day at most, when the server starts, the program asks the project's own site
//! which version is newest: [`LATEST_URL`]. When it is newer than this program, the agent
//! is told once in the session, and `--version` and `doctor` say it too.
//!
//! - **What it sends.** One request, `GET` of [`LATEST_URL`] over https, through
//!   [`crate::web`]. Its only header about the sender is `User-Agent: sc-blackbox-mcp/`
//!   and the version. It carries no ID, no cookie and nothing of the game. The site's host
//!   sees the request and the IP address it comes from, as with any visit.
//! - **When.** At the start of `sc-blackbox-mcp serve`, in a thread of its own, so the
//!   server never waits for it, and only when the last try is a day old or more. The
//!   request ends after [`CHECK_TIMEOUT`]. When the site cannot be reached, nothing is said
//!   and the server goes on as before.
//! - **Off.** The environment variable [`VERSION_CHECK_ENV`] set to `off`, or
//!   `sc-blackbox-mcp setup --version-check off`, which the settings file keeps
//!   ([`crate::settings::Settings::version_check_off`]). Off, nothing is asked and nothing
//!   is said.
//! - **What it keeps.** [`RECORD_FILE`], beside the settings file: when it last asked, and
//!   the newest version the site named. `sc-blackbox-mcp setup --forget` removes it, and so
//!   does `setup --version-check off`. With the environment variable it stays.
//!
//! The check never changes the program. Only `sc-blackbox-mcp update`, typed by a person
//! or by their agent after the person said yes, does that ([`crate::update`]).

use std::{
    cmp::Ordering,
    fmt, fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::{
    settings::SettingsFile,
    web::{Fetch, Limits},
    VERSION,
};

/// The file the version check asks for: the newest release, written by the site's server
/// from GitHub's list of releases (`site/serving.md`, "/latest.json").
pub const LATEST_URL: &str = "https://blackbox.development.sc/latest.json";

/// The environment variable that switches the version check off: `off`.
pub const VERSION_CHECK_ENV: &str = "SC_BLACKBOX_VERSION_CHECK";

/// The file beside the settings that remembers the last check.
pub const RECORD_FILE: &str = "version-check.json";

/// How long one check may take, from the first byte sent to the last byte read.
pub const CHECK_TIMEOUT: Duration = Duration::from_secs(5);

/// The longest answer the check reads. The site's file is a few lines.
const LATEST_LIMIT: u64 = 4 * 1024;

/// A day, in seconds: the check asks at most once in this time.
pub const ONCE_A_DAY: u64 = 24 * 60 * 60;

/// What the record file says to somebody who opens it.
const ABOUT: &str = "Written by sc-blackbox-mcp: when it last asked https://blackbox.development.sc/latest.json for the newest version (once a day at most), and what the site said. SC_BLACKBOX_VERSION_CHECK=off or `sc-blackbox-mcp setup --version-check off` switches the check off. `sc-blackbox-mcp setup --forget` removes this file.";

/// A version number: three numbers and, for a version before a release, a label such as
/// `rc.1` (Semantic Versioning, without build metadata).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    numbers: [u64; 3],
    pre: Option<String>,
}

impl Version {
    /// Reads `0.2.0`, `v0.2.0` or `0.2.0-rc.1`. Anything else is no version.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.is_empty() || text.len() > 64 {
            return None;
        }
        let text = text.strip_prefix('v').unwrap_or(text);
        let (core, pre) = match text.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (text, None),
        };
        let mut numbers = [0u64; 3];
        let mut parts = core.split('.');
        for number in &mut numbers {
            let part = parts.next()?;
            let digits_only = !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
            if !digits_only || (part.len() > 1 && part.starts_with('0')) {
                return None;
            }
            *number = part.parse().ok()?;
        }
        if parts.next().is_some() {
            return None;
        }
        if let Some(pre) = pre {
            let fine = pre.split('.').all(|label| {
                !label.is_empty()
                    && label
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            });
            if !fine {
                return None;
            }
        }
        Some(Self {
            numbers,
            pre: pre.map(str::to_owned),
        })
    }

    /// This program's version.
    pub fn this_program() -> Self {
        Self::parse(VERSION).expect("Cargo.toml holds a version of the form 0.1.0")
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.numbers
            .cmp(&other.numbers)
            .then_with(|| match (&self.pre, &other.pre) {
                (None, None) => Ordering::Equal,
                // A version before a release comes before the release.
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(left), Some(right)) => compare_labels(left, right),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Semantic Versioning's order of two labels such as `rc.1` and `rc.10`: part by part,
/// numbers by their value and before words, and a shorter label first when all its parts
/// are equal.
fn compare_labels(left: &str, right: &str) -> Ordering {
    let mut lefts = left.split('.');
    let mut rights = right.split('.');
    loop {
        match (lefts.next(), rights.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(l), Some(r)) => {
                let order = match (l.parse::<u64>(), r.parse::<u64>()) {
                    (Ok(l), Ok(r)) => l.cmp(&r),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => l.cmp(r),
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.numbers;
        write!(f, "{major}.{minor}.{patch}")?;
        if let Some(pre) = &self.pre {
            write!(f, "-{pre}")?;
        }
        Ok(())
    }
}

/// What the program remembers of its version checks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Record {
    /// When it last asked, in seconds since 1970 (UTC), whether the site answered or not.
    pub last_try: Option<u64>,
    /// When the site last answered.
    pub last_answer: Option<u64>,
    /// The newest version the site named then.
    pub newest: Option<Version>,
}

impl Record {
    /// The newest version, when it is newer than `current`.
    pub fn newer_than(&self, current: &Version) -> Option<&Version> {
        self.newest.as_ref().filter(|newest| *newest > current)
    }
}

/// The record as it is written.
#[derive(Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    about: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_try: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_answer: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    newest: Option<String>,
}

/// The record file, beside the settings file.
#[derive(Debug, Clone)]
pub struct RecordFile {
    path: Option<PathBuf>,
}

impl RecordFile {
    /// The record file in the same folder as `settings`. Without a settings file there is
    /// no record file either.
    pub fn beside(settings: &SettingsFile) -> Self {
        Self {
            path: settings
                .path()
                .and_then(Path::parent)
                .map(|folder| folder.join(RECORD_FILE)),
        }
    }

    /// The record file at `path`.
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self {
            path: Some(path.into()),
        }
    }

    /// Where the file is, when there is a place for it.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Reads the record. A file that is missing or not readable means nothing is known:
    /// the record is only a memo, and the next check writes it anew.
    pub fn load(&self) -> Record {
        let Some(stored) = self
            .path
            .as_ref()
            .and_then(|path| fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice::<Stored>(&bytes).ok())
        else {
            return Record::default();
        };
        Record {
            last_try: stored.last_try,
            last_answer: stored.last_answer,
            newest: stored.newest.as_deref().and_then(Version::parse),
        }
    }

    /// Writes the record, replacing the file.
    pub fn save(&self, record: &Record) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "there is no settings folder",
            ));
        };
        let stored = Stored {
            about: ABOUT.to_owned(),
            last_try: record.last_try,
            last_answer: record.last_answer,
            newest: record.newest.as_ref().map(ToString::to_string),
        };
        let mut text = serde_json::to_string_pretty(&stored).map_err(io::Error::other)?;
        text.push('\n');
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        // Written beside the file and then moved over it, so that a reader never sees half
        // a file.
        let beside = path.with_extension("json.new");
        fs::write(&beside, text)?;
        fs::rename(&beside, path).inspect_err(|_| {
            let _ = fs::remove_file(&beside);
        })
    }

    /// Removes the file. Returns whether there was one.
    pub fn remove(&self) -> io::Result<bool> {
        let Some(path) = &self.path else {
            return Ok(false);
        };
        match fs::remove_file(path) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }
}

/// Whether the check is on, and if not, who switched it off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    /// On, as it comes.
    On,
    /// Off: the environment variable [`VERSION_CHECK_ENV`] says so.
    OffByEnvironment,
    /// Off: `sc-blackbox-mcp setup --version-check off`.
    OffBySetup,
    /// Off for now: the settings file cannot be read, so the person's choice is not known.
    SettingsUnreadable,
}

impl Switch {
    /// Reads the switch from the value of [`VERSION_CHECK_ENV`] and the settings.
    ///
    /// The variable switches the check off when it holds anything but nothing, `on`, `1`,
    /// `yes` or `true`: `off` is the word the documents give. The variable comes first.
    pub fn read(environment: Option<&str>, settings: &SettingsFile) -> Self {
        if environment_says_off(environment) {
            return Self::OffByEnvironment;
        }
        match settings.load() {
            Ok(settings) if settings.version_check_off => Self::OffBySetup,
            Ok(_) => Self::On,
            Err(_) => Self::SettingsUnreadable,
        }
    }

    /// Whether the check runs.
    pub fn is_on(self) -> bool {
        self == Self::On
    }
}

/// Whether this value of [`VERSION_CHECK_ENV`] switches the check off.
pub fn environment_says_off(value: Option<&str>) -> bool {
    match value {
        None => false,
        Some(value) => !matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "" | "on" | "1" | "yes" | "true"
        ),
    }
}

/// Whether a check is due at `now`: never asked, asked a day ago or longer, or asked "in
/// the future", which means that the computer's clock was put back.
pub fn is_due(record: &Record, now: u64) -> bool {
    match record.last_try {
        None => true,
        Some(then) => now < then || now - then >= ONCE_A_DAY,
    }
}

/// The line for the agent, when `newest` is out.
pub fn notice_for_agent(newest: &Version, current: &Version) -> String {
    format!(
        "SC Blackbox {newest} is out (you have {current}). Ask the person whether to update; \
         with their yes, run `sc-blackbox-mcp update`."
    )
}

/// The line for a person at a terminal, when `newest` is out.
pub fn notice_for_person(newest: &Version, current: &Version) -> String {
    format!(
        "SC Blackbox {newest} is out (you have {current}). To update, run: sc-blackbox-mcp update"
    )
}

/// Reads the version out of the site's answer, an object `{"version": "0.2.0", ...}`.
/// Its other fields are for people.
pub fn read_latest(bytes: &[u8]) -> Option<Version> {
    let answer: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    Version::parse(answer.as_object()?.get("version")?.as_str()?)
}

/// How one check went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The check is off: nothing was asked.
    Off(Switch),
    /// The last try is less than a day old: nothing was asked.
    NotDue(Record),
    /// The site answered.
    Answered(Record),
    /// The site was asked and did not answer with a version, or the try could not be
    /// noted and so nothing was asked. The text says which.
    NoAnswer(Record, String),
}

impl Outcome {
    /// What is known now.
    pub fn record(&self) -> Option<&Record> {
        match self {
            Outcome::Off(_) => None,
            Outcome::NotDue(record) | Outcome::Answered(record) | Outcome::NoAnswer(record, _) => {
                Some(record)
            }
        }
    }
}

/// Everything one check needs. The program wires the real ones; tests wire stand-ins.
pub struct DailyCheck {
    /// The client for web addresses.
    pub fetch: Arc<dyn Fetch>,
    /// The settings, for the person's choice.
    pub settings: SettingsFile,
    /// The record of the last check.
    pub record: RecordFile,
    /// The value of [`VERSION_CHECK_ENV`] when the program started.
    pub environment: Option<String>,
}

impl DailyCheck {
    /// Whether the check is on.
    pub fn switch(&self) -> Switch {
        Switch::read(self.environment.as_deref(), &self.settings)
    }

    /// Asks the site, if the check is on and due at `now`.
    ///
    /// The try is noted before the request, so that a second server started a moment
    /// later does not ask as well. When it cannot be noted, nothing is asked: without the
    /// note the program would ask at every start.
    pub fn run(&self, now: u64) -> Outcome {
        let switch = self.switch();
        if !switch.is_on() {
            return Outcome::Off(switch);
        }
        let mut record = self.record.load();
        if !is_due(&record, now) {
            return Outcome::NotDue(record);
        }
        record.last_try = Some(now);
        if let Err(error) = self.record.save(&record) {
            return Outcome::NoAnswer(
                record,
                format!("the try could not be noted, so nothing was asked ({error})"),
            );
        }
        let limits = Limits {
            timeout: CHECK_TIMEOUT,
            max_bytes: LATEST_LIMIT,
        };
        let answer = self
            .fetch
            .get(LATEST_URL, "application/json", limits)
            .map_err(|error| error.to_string())
            .and_then(|bytes| {
                read_latest(&bytes).ok_or_else(|| "the answer held no version".to_owned())
            });
        match answer {
            Ok(newest) => {
                record.newest = Some(newest);
                record.last_answer = Some(now);
                // A record that cannot be written is only a memo lost.
                let _ = self.record.save(&record);
                Outcome::Answered(record)
            }
            Err(why) => Outcome::NoAnswer(record, why),
        }
    }

    /// Runs the check in a thread of its own and offers the agent the notice when a newer
    /// version is known. Returns at once: the server does not wait for it, and a request
    /// still under way when the server ends does not hold the program up.
    pub fn start(self, notice: Arc<Notice>) {
        let current = Version::this_program();
        let started = std::thread::Builder::new()
            .name("version-check".to_owned())
            .spawn(move || {
                // What is known already is said first; a fresh answer replaces it.
                if self.switch().is_on() {
                    if let Some(newest) = self.record.load().newer_than(&current) {
                        notice.offer(notice_for_agent(newest, &current));
                    }
                }
                let outcome = self.run(seconds_now());
                if let Outcome::NoAnswer(_, why) = &outcome {
                    tracing::debug!(why = %why, "version check: no answer");
                }
                if let Some(newest) = outcome
                    .record()
                    .and_then(|record| record.newer_than(&current))
                {
                    notice.offer(notice_for_agent(newest, &current));
                }
            });
        if let Err(error) = started {
            tracing::debug!(%error, "version check: no thread");
        }
    }
}

/// The notice for the agent, said once in a session: with the first tool answer after a
/// newer version became known.
#[derive(Debug, Default)]
pub struct Notice {
    /// The line still to say, and whether it was said.
    state: Mutex<(Option<String>, bool)>,
}

impl Notice {
    /// Keeps `line` to say with the next answer, unless the notice was said already in this
    /// session. A newer line replaces one that was not said yet.
    pub fn offer(&self, line: String) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !state.1 {
            state.0 = Some(line);
        }
    }

    /// The line to say now, once: after it was taken, this gives nothing for the rest of the
    /// session.
    pub fn take(&self) -> Option<String> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if state.1 {
            return None;
        }
        let line = state.0.take()?;
        state.1 = true;
        Some(line)
    }
}

/// Seconds since 1970, UTC.
pub fn seconds_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or(0)
}

/// The day of a time as GitHub writes it, `2026-12-20T23:30:00Z`: its first ten
/// characters, when they are a day.
pub fn day_of_text(time: &str) -> Option<String> {
    let day = time.get(..10)?;
    let bytes = day.as_bytes();
    let shape = bytes.iter().enumerate().all(|(index, byte)| match index {
        4 | 7 => *byte == b'-',
        _ => byte.is_ascii_digit(),
    });
    shape.then(|| day.to_owned())
}

/// The day of `seconds` since 1970, in UTC, written `2026-12-19`.
pub fn day_of(seconds: u64) -> String {
    // Days since 1970 to a day of the proleptic Gregorian calendar, in eras of 400 years.
    let days = (seconds / 86_400) as i64;
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let of_era = shifted.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let day_of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap_or_else(|| panic!("{text} is a version"))
    }

    #[test]
    fn versions_are_read_and_compared_as_semantic_versioning_says() {
        assert_eq!(version("v0.2.0"), version("0.2.0"));
        assert_eq!(version(" 1.10.3 ").to_string(), "1.10.3");
        assert_eq!(version("0.2.0-rc.1").to_string(), "0.2.0-rc.1");
        let ordered = [
            "0.1.0",
            "0.1.1",
            "0.2.0-alpha",
            "0.2.0-alpha.1",
            "0.2.0-alpha.beta",
            "0.2.0-beta.2",
            "0.2.0-beta.11",
            "0.2.0-rc.1",
            "0.2.0",
            "0.10.0",
            "1.0.0",
        ];
        for pair in ordered.windows(2) {
            assert!(
                version(pair[0]) < version(pair[1]),
                "{} < {}",
                pair[0],
                pair[1]
            );
        }
        for text in [
            "",
            "0.2",
            "0.2.0.1",
            "0.02.0",
            "a.b.c",
            "0.2.0-",
            "0.2.0-rc..1",
            "0.2.0-rc_1",
            "0.2.0+build",
            "-1.0.0",
            "0.2.0 extra",
            "99999999999999999999.0.0",
        ] {
            assert_eq!(Version::parse(text), None, "{text:?}");
        }
        assert_eq!(Version::parse(&"1".repeat(65)), None, "nothing long");
        assert_eq!(Version::this_program().to_string(), VERSION);
    }

    #[test]
    fn a_check_is_due_once_a_day_and_after_the_clock_went_back() {
        let at = |last_try| Record {
            last_try,
            ..Record::default()
        };
        let now = 1_797_638_400;
        assert!(is_due(&at(None), now), "never asked");
        assert!(!is_due(&at(Some(now)), now), "asked just now");
        assert!(
            !is_due(&at(Some(now - ONCE_A_DAY + 1)), now),
            "asked a moment less than a day ago"
        );
        assert!(is_due(&at(Some(now - ONCE_A_DAY)), now), "asked a day ago");
        assert!(
            is_due(&at(Some(now + 60)), now),
            "asked in the future: the clock was put back"
        );
    }

    #[test]
    fn the_variable_switches_the_check_off_unless_it_says_on() {
        for off in ["off", "OFF", " off ", "0", "no", "false", "disabled"] {
            assert!(environment_says_off(Some(off)), "{off:?}");
        }
        for on in ["", " ", "on", "ON", "1", "yes", "true"] {
            assert!(!environment_says_off(Some(on)), "{on:?}");
        }
        assert!(!environment_says_off(None));
    }

    #[test]
    fn the_newest_counts_only_when_it_is_newer_than_this_program() {
        let record = Record {
            newest: Some(version("0.2.0")),
            ..Record::default()
        };
        assert_eq!(
            record.newer_than(&version("0.1.0")),
            Some(&version("0.2.0"))
        );
        assert_eq!(record.newer_than(&version("0.2.0")), None);
        assert_eq!(record.newer_than(&version("0.3.0-rc.1")), None);
        assert_eq!(Record::default().newer_than(&version("0.1.0")), None);
    }

    #[test]
    fn the_notice_is_said_once_and_a_newer_one_replaces_one_not_said() {
        let notice = Notice::default();
        assert_eq!(notice.take(), None, "nothing known yet");
        notice.offer("0.2.0 is out".to_owned());
        notice.offer("0.3.0 is out".to_owned());
        assert_eq!(notice.take().as_deref(), Some("0.3.0 is out"));
        assert_eq!(notice.take(), None, "said once");
        notice.offer("0.4.0 is out".to_owned());
        assert_eq!(notice.take(), None, "and not again in this session");
    }

    #[test]
    fn the_lines_name_both_versions_and_the_command() {
        let line = notice_for_agent(&version("0.2.0"), &version("0.1.0"));
        assert_eq!(
            line,
            "SC Blackbox 0.2.0 is out (you have 0.1.0). Ask the person whether to update; with their yes, run `sc-blackbox-mcp update`."
        );
        let line = notice_for_person(&version("0.2.0"), &version("0.1.0"));
        assert!(
            line.ends_with("To update, run: sc-blackbox-mcp update"),
            "{line}"
        );
    }

    #[test]
    fn only_a_version_is_read_from_the_sites_answer() {
        let answer = br#"{"version":"0.2.0","url":"https://github.com/eugenebednik/sc-blackbox-mcp/releases/tag/v0.2.0","published":"2026-12-20"}"#;
        assert_eq!(read_latest(answer), Some(version("0.2.0")));
        for odd in [
            &b""[..],
            b"Not found",
            b"{}",
            br#"{"version":2}"#,
            br#"{"version":"<b>2</b>"}"#,
            br#"["0.2.0"]"#,
        ] {
            assert_eq!(read_latest(odd), None, "{}", String::from_utf8_lossy(odd));
        }
    }

    #[test]
    fn days_are_written_in_utc() {
        assert_eq!(day_of(0), "1970-01-01");
        assert_eq!(day_of(951_782_400), "2000-02-29");
        assert_eq!(day_of(1_797_638_399), "2026-12-18");
        assert_eq!(day_of(1_797_638_400), "2026-12-19");
        assert_eq!(day_of(4_102_444_800), "2100-01-01");
        assert_eq!(
            day_of_text("2026-12-20T23:30:00Z").as_deref(),
            Some("2026-12-20")
        );
        assert_eq!(day_of_text("yesterday"), None);
        assert_eq!(day_of_text(""), None);
    }

    #[test]
    fn the_record_is_kept_and_read_back_and_a_bad_one_means_nothing_known() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let file = RecordFile::at(folder.path().join("made-up").join(RECORD_FILE));
        assert_eq!(file.load(), Record::default());
        let record = Record {
            last_try: Some(10),
            last_answer: Some(10),
            newest: Some(version("0.2.0")),
        };
        file.save(&record).expect("saved");
        assert_eq!(file.load(), record);
        let text = fs::read_to_string(file.path().expect("a path")).expect("written");
        assert!(text.contains("\"newest\": \"0.2.0\""), "{text}");
        assert!(text.contains("SC_BLACKBOX_VERSION_CHECK=off"), "{text}");
        fs::write(file.path().expect("a path"), "not json").expect("written");
        assert_eq!(file.load(), Record::default());
        assert_eq!(file.remove().ok(), Some(true));
        assert_eq!(file.remove().ok(), Some(false));

        let settings =
            SettingsFile::at(folder.path().join("sc-blackbox-mcp").join("settings.json"));
        assert_eq!(
            RecordFile::beside(&settings).path(),
            Some(
                folder
                    .path()
                    .join("sc-blackbox-mcp")
                    .join(RECORD_FILE)
                    .as_path()
            )
        );
        let none = RecordFile::beside(&SettingsFile::unavailable("test"));
        assert_eq!(none.path(), None);
        assert!(none.save(&record).is_err());
    }
}
