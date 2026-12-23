// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The connection: the SDK's game task, and what this server keeps beside it.
//!
//! `telemetry_connect` starts the SDK client's own task (`stream::spawn`), the same one
//! CIG's tools use. The task connects, asks for the list of actions, streams frames and
//! reconnects with backoff. It publishes six `watch` channels, and the tools read all of
//! them: the newest frame, the status, the live channel, the list of actions, the life
//! events and the tracked contract.
//!
//! A `watch` channel keeps only the newest value, so a reader that is slower than the
//! game misses frames and the events in them. A small collector task therefore watches
//! the frame channel all the time and keeps what a tool call would miss: an event log,
//! frame counters and gaps in the sequence numbers.
//!
//! One connection is open at a time.
//!
//! # A real game
//!
//! A connection to anything but the fake game of this server is a connection to a game. It
//! needs `--live`, the address must be on this computer (unless the person named another
//! with `--game-address`), and the passphrase comes from the environment variable, the
//! game's own profile (if the person chose that in `setup`) or the key store: never from a
//! tool argument.
//!
//! # A refused passphrase
//!
//! When the game refuses a passphrase, the SDK's task stops dialling for good, so that
//! wrong tries do not feed the game's throttle. This server adds one thing, and only for
//! a passphrase that came from the game's own profile: it reads the profile again, and if
//! the profile now holds another passphrase it makes one second try, after the SDK's own
//! gap (`AUTH_RETRY_GAP`).
//!
//! - A refusal at a dial: the profile is read again once, at once.
//! - A refusal that ends a session (the player made a new passphrase): the profile file is
//!   watched for [`PROFILE_PATIENCE`] and read again when it was written again.
//!
//! A refusal of the second try is final: the status says what the person has to do.
//! Nothing here tries a third time, and nothing but the profile is read for it.
//!
//! CIG's rust-crates.md says: "When the game rejects the passphrase, a retry with the same
//! passphrase can only fail again." So the server remembers, in memory, what an address
//! refused ([`Refusals`]). A later `telemetry_reconnect_now` or `telemetry_connect` to
//! that game reads the passphrase again, and when it is still the refused one, it sends
//! nothing and says what the person has to do. The game at an address can be another one
//! later (the player started another install), so a refusal holds only for
//! [`REFUSAL_HOLD`]: then the same passphrase is tried once more. The time counts from the
//! refusal itself, and each address has its own.

use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex, Weak},
    time::{Duration, Instant},
};

use sc_telemetry_client::{
    connect, service_client, stream, with_rpc_timeout, ClientError, ConnectionStatus, GameTask,
    LifeEvent, Link, Passphrase, Receivers, BACKOFF_MAX, CONNECT_TIMEOUT, LAUNCH_RETRY_CAP,
};
use sc_telemetry_proto::v1::{
    game_event::GameEventType, ListTriggerableActionsRequest, TelemetryStreamResponse,
};
use serde_json::{json, Map, Value};
use tokio::{sync::watch, task::JoinHandle};
use tonic::Code;

use super::{
    frames,
    status::{
        classify_last_error, client_error, code_name, count_of_actions, failed_call,
        is_no_grpc_answer, last_error_help, passphrase_error, LastError, Target, ASK_FOR_SETUP,
    },
    Telemetry,
};
use crate::{
    env::{parse_address, plain_text_warning, GameAddress, DEFAULT_GAME_ADDRESS},
    game_profile::{Found, ProfileLookup, Stamp},
    redact::Redactor,
    secrets::{game_passphrase, PassphraseProblem, PassphraseSource, PASSPHRASE_ENV},
    tool::{clip, ArgSpec, Args, Reply, ToolDef, ToolError, ToolResult},
};

/// How many entries the event log keeps.
const LOG_CAPACITY: usize = 500;

/// How long `telemetry_connect` waits for the first result when not told otherwise.
const DEFAULT_WAIT: Duration = Duration::from_millis(3000);

/// After the game closed a session because the player made a new passphrase: how long the
/// server watches the game's profile for the new one before it stops looking.
pub const PROFILE_PATIENCE: Duration = Duration::from_secs(3);

/// For how long a passphrase that a game refused is not sent to that game's address
/// again. It is the longest wait of the SDK's own backoff ([`BACKOFF_MAX`]): the SDK's
/// task never retries a refused passphrase at all, and this server does it at most once
/// in that time, so that a game that was started anew is not locked out for good.
pub const REFUSAL_HOLD: Duration = BACKOFF_MAX;

/// How often the profile file is looked at during that time. Only its date and length are
/// looked at; it is read again when they changed.
const PROFILE_LOOK_EVERY: Duration = Duration::from_millis(250);

/// How long `telemetry_connect` with target "mock" waits for a fake game that is not
/// running yet. A client may send `telemetry_mock_start` and `telemetry_connect` together,
/// and this server runs them at the same time.
pub const MOCK_START_WAIT: Duration = Duration::from_secs(2);

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What an entry of the event log is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryKind {
    /// A game event from a frame's `events` part.
    GameEvent {
        /// The event type's name in the schema, or its number when the schema has no name.
        name: String,
    },
    /// The connection changed its status.
    Connection {
        /// The new status, as `telemetry_status` names it.
        status: String,
        /// The error that came with it, if any.
        detail: Option<String>,
    },
}

/// One entry of the event log.
#[derive(Debug, Clone)]
pub struct Entry {
    /// Rises by one with every entry. Pass the last one seen as `since`.
    pub id: u64,
    /// When this server saw it.
    pub at: Instant,
    /// The sequence number of the frame that carried it, when the frame had a header.
    pub sequence: Option<u64>,
    /// The game clock of that frame.
    pub game_time_unix_ms: Option<i64>,
    /// What happened.
    pub kind: EntryKind,
}

#[derive(Default)]
struct LogInner {
    frames_received: u64,
    repeated_frames: u64,
    frames_missed: u64,
    last_frame: Option<TelemetryStreamResponse>,
    last_frame_at: Option<Instant>,
    /// As `last_frame_at`, but only for a frame of the session that is open now.
    session_frame_at: Option<Instant>,
    entries: VecDeque<Entry>,
    next_id: u64,
    dropped: u64,
    sessions: u64,
    last_status: Option<String>,
}

/// What the collector keeps: frame counters and the event log.
pub struct Log {
    inner: Mutex<LogInner>,
    tick: watch::Sender<u64>,
    /// Removes the passphrase from what the other side said, before that text is cut.
    redactor: Redactor,
}

/// A copy of the counters.
#[derive(Debug, Clone, Default)]
pub struct LogCounters {
    /// Frames the SDK's frame channel published, repeats included.
    pub frames_received: u64,
    /// Frames that were the same frame again (same sequence number).
    pub repeated_frames: u64,
    /// Frames this server never saw, by the gaps in the sequence numbers.
    pub frames_missed: u64,
    /// Milliseconds since the newest frame.
    pub last_frame_ms_ago: Option<u64>,
    /// The same, when that frame came in the session that is open now.
    pub session_frame_ms_ago: Option<u64>,
    /// How often the status became connected.
    pub sessions: u64,
    /// Entries the log dropped because it was full.
    pub dropped: u64,
    /// The id of the newest log entry.
    pub latest_id: u64,
}

/// What the event log holds after one id, all of it as it was at one moment.
#[derive(Debug, Clone)]
pub struct LogPage {
    /// The entries, oldest first, at most as many as were asked for.
    pub entries: Vec<Entry>,
    /// How many entries there are after that id, those above the limit too.
    pub total: usize,
    /// The id of the newest log entry.
    pub latest_id: u64,
    /// The oldest id still in the log, or 0 when it is empty.
    pub oldest_id: u64,
    /// Entries the log dropped because it was full.
    pub dropped: u64,
}

impl Default for Log {
    fn default() -> Self {
        Self::new(Redactor::new())
    }
}

impl Log {
    /// An empty log. `redactor` knows the secrets of this process.
    pub fn new(redactor: Redactor) -> Self {
        Self {
            inner: Mutex::new(LogInner::default()),
            tick: watch::channel(0).0,
            redactor,
        }
    }

    /// What the other side said, scrubbed first and cut to `max` characters afterwards.
    pub fn said(&self, text: &str, max: usize) -> String {
        self.redactor.scrub_then_clip(text, max)
    }

    fn push(inner: &mut LogInner, sequence: Option<u64>, game_time: Option<i64>, kind: EntryKind) {
        inner.next_id += 1;
        if inner.entries.len() == LOG_CAPACITY {
            inner.entries.pop_front();
            inner.dropped += 1;
        }
        inner.entries.push_back(Entry {
            id: inner.next_id,
            at: Instant::now(),
            sequence,
            game_time_unix_ms: game_time,
            kind,
        });
    }

    /// Takes in one frame from the frame channel.
    ///
    /// A frame with the same sequence number as the one before is the same frame sent
    /// again (the schema says so): its events were logged already and are not logged twice.
    pub fn absorb_frame(&self, frame: &TelemetryStreamResponse) {
        let mut inner = lock(&self.inner);
        inner.frames_received += 1;
        inner.last_frame_at = Some(Instant::now());
        inner.session_frame_at = inner.last_frame_at;
        let sequence = frames::sequence(frame);
        let repeated = match (&inner.last_frame, sequence) {
            (Some(last), Some(sequence)) => match frames::sequence(last) {
                Some(last_sequence) => {
                    // The number comes from the other side, so it can be any number.
                    let gap = sequence.saturating_sub(last_sequence).saturating_sub(1);
                    inner.frames_missed = inner.frames_missed.saturating_add(gap);
                    sequence == last_sequence
                }
                None => false,
            },
            // Without a header, an identical frame counts as the same frame again.
            (Some(last), None) => last == frame,
            (None, _) => false,
        };
        if repeated {
            inner.repeated_frames += 1;
        } else if let Some(events) = &frame.events {
            let game_time = frame.header.as_ref().map(|header| header.game_time_unix_ms);
            for event in &events.events {
                let name = GameEventType::try_from(event.r#type).map_or_else(
                    |_| event.r#type.to_string(),
                    |kind| kind.as_str_name().to_owned(),
                );
                Self::push(
                    &mut inner,
                    sequence,
                    game_time,
                    EntryKind::GameEvent { name },
                );
            }
        }
        inner.last_frame = Some(frame.clone());
        let received = inner.frames_received;
        drop(inner);
        self.tick.send_replace(received);
    }

    /// Notes that the session ended: the next frame is not compared with the last one, and
    /// a session that follows is not silent because this one ended long ago.
    pub fn session_ended(&self) {
        let mut inner = lock(&self.inner);
        inner.last_frame = None;
        inner.session_frame_at = None;
    }

    /// Takes in a status from the status channel. Only a change is logged.
    pub fn absorb_status(&self, status: &ConnectionStatus) {
        let (name, detail) = match status {
            ConnectionStatus::Disconnected { last_error } => ("disconnected", last_error.clone()),
            ConnectionStatus::Connecting => ("connecting", None),
            ConnectionStatus::Connected => ("connected", None),
            ConnectionStatus::Stale => ("stale", None),
            ConnectionStatus::Unauthenticated => ("unauthenticated", None),
        };
        let mut inner = lock(&self.inner);
        let shown = match &detail {
            Some(detail) => format!("{name}: {detail}"),
            None => name.to_owned(),
        };
        if inner.last_status.as_deref() == Some(shown.as_str()) {
            return;
        }
        inner.last_status = Some(shown);
        if matches!(status, ConnectionStatus::Connected) {
            inner.sessions += 1;
        }
        Self::push(
            &mut inner,
            None,
            None,
            EntryKind::Connection {
                status: name.to_owned(),
                detail: detail.map(|detail| self.said(&detail, 300)),
            },
        );
    }

    /// When the passphrase was refused, if that was after `opened`.
    fn refused_at(&self, opened: Instant) -> Option<Instant> {
        let inner = lock(&self.inner);
        let refusal = inner.entries.iter().rev().find(|entry| {
            matches!(&entry.kind, EntryKind::Connection { status, .. } if status == "unauthenticated")
        })?;
        Some(refusal.at).filter(|at| *at >= opened)
    }

    /// The counters now.
    pub fn counters(&self) -> LogCounters {
        let inner = lock(&self.inner);
        let ms_ago = |at: Instant| at.elapsed().as_millis() as u64;
        LogCounters {
            frames_received: inner.frames_received,
            repeated_frames: inner.repeated_frames,
            frames_missed: inner.frames_missed,
            last_frame_ms_ago: inner.last_frame_at.map(ms_ago),
            session_frame_ms_ago: inner.session_frame_at.map(ms_ago),
            sessions: inner.sessions,
            dropped: inner.dropped,
            latest_id: inner.next_id,
        }
    }

    /// The entries with an id above `since`, oldest first, at most `limit`, with the numbers that belong
    /// to them. The lock is taken once: an entry logged a moment later is in none of them,
    /// so `latest_id` never points past an entry that this page does not count.
    pub fn page_since(&self, since: u64, limit: usize) -> LogPage {
        let inner = lock(&self.inner);
        let newer = inner.entries.iter().filter(|entry| entry.id > since);
        LogPage {
            entries: newer.clone().take(limit).cloned().collect(),
            total: newer.count(),
            latest_id: inner.next_id,
            oldest_id: inner.entries.front().map_or(0, |entry| entry.id),
            dropped: inner.dropped,
        }
    }

    /// A receiver that changes with every frame taken in.
    pub fn ticks(&self) -> watch::Receiver<u64> {
        self.tick.subscribe()
    }
}

/// Which passphrase a connection sends. The text is never kept here in readable form.
#[derive(Clone)]
pub enum PassphraseChoice {
    /// The fake game's own passphrase, read from its settings at every dial.
    MockOwn,
    /// A passphrase given for the fake game (`None`: send none).
    MockGiven(Option<Passphrase>),
    /// The real game's passphrase: from the environment variable, the game's own profile
    /// or the key store.
    Game,
}

/// What a dial sends as the passphrase, and where it came from.
struct Resolved {
    passphrase: Option<Passphrase>,
    /// Whether a passphrase is sent and where it came from, for answers. Never the text.
    note: String,
    /// For a game: where the passphrase came from.
    source: Option<PassphraseSource>,
    /// What was read, when the passphrase came from the game's profile.
    profile: Option<Found>,
}

impl Resolved {
    /// A passphrase, or none, that did not come from a source of the game's passphrase.
    fn plain(passphrase: Option<Passphrase>, note: &str) -> Self {
        Self {
            passphrase,
            note: note.to_owned(),
            source: None,
            profile: None,
        }
    }

    /// The passphrase the game's profile holds now, for the one second try.
    fn read_again(found: Found) -> Self {
        Self {
            passphrase: Some(found.passphrase().clone()),
            note: format!(
                "sent: from {}, read again after the game refused the one before",
                found.describe()
            ),
            source: Some(PassphraseSource::GameProfile(found.channel.clone())),
            profile: Some(found),
        }
    }
}

/// What was refused, and when.
struct Refused {
    /// The connection it was refused to: [`Connection::id`].
    connection: u64,
    /// What was sent and refused. `None`: nothing was sent, and the game demands one.
    sent: Option<Passphrase>,
    at: Instant,
}

/// The last refusal of a passphrase by each address: what it refused and when.
///
/// It lives in memory only and is never written or shown. The SDK's `Passphrase` shows
/// its text nowhere (neither `Debug` nor `Display`); here it is compared with the next
/// one, and nothing else.
#[derive(Default)]
pub struct Refusals {
    by_address: HashMap<String, Refused>,
}

impl Refusals {
    /// Remembers that `address` refused what `connection` sent. A connection is refused
    /// once, so looking at the same one again changes nothing: the hold gets no longer.
    fn remember(&mut self, address: &str, connection: u64, sent: Option<&Passphrase>, at: Instant) {
        let known = self
            .by_address
            .get(address)
            .is_some_and(|refused| refused.connection == connection);
        if known {
            return;
        }
        // Every new fake game has a new address, so what no longer holds is dropped.
        self.by_address
            .retain(|_, refused| refused.at.elapsed() < REFUSAL_HOLD);
        self.by_address.insert(
            address.to_owned(),
            Refused {
                connection,
                sent: sent.cloned(),
                at,
            },
        );
    }

    /// Forgets the refusal by `address`, which accepted a passphrase.
    fn accepted(&mut self, address: &str) {
        self.by_address.remove(address);
    }

    /// Whether the last dial to `address` was refused.
    fn is_known(&self, address: &str) -> bool {
        self.by_address.contains_key(address)
    }

    /// How long `sent` is still held back from `address`: `None` when that address refused
    /// nothing or another passphrase, or when [`REFUSAL_HOLD`] is over.
    fn holds(&self, address: &str, sent: Option<&Passphrase>, now: Instant) -> Option<Duration> {
        let refused = self.by_address.get(address)?;
        if refused.sent.as_ref() != sent {
            return None;
        }
        REFUSAL_HOLD
            .checked_sub(now.saturating_duration_since(refused.at))
            .filter(|left| !left.is_zero())
    }
}

/// What the server did by itself after the game refused a passphrase that came from the
/// game's own profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecondLook {
    /// The profile still holds the passphrase the game refused: nothing more was sent.
    Same,
    /// The profile was read again and gave no other passphrase; the text says why.
    Nothing(String),
    /// The profile held another passphrase: this connection is the one second try.
    SecondTry,
}

/// What a second look at the game's profile gave.
enum Look {
    /// Another passphrase than the one the game refused.
    Another(Found),
    /// The passphrase the game refused.
    Same,
    /// No passphrase; the text says why.
    Nothing(String),
}

/// An open connection.
pub struct Connection {
    /// A number that is different for every dial.
    pub id: u64,
    /// What it is connected to.
    pub target: Target,
    /// The address.
    pub address: String,
    /// The SDK's game task.
    pub task: GameTask,
    /// The SDK's six receivers.
    pub receivers: Receivers,
    /// What the collector keeps.
    pub log: Arc<Log>,
    collector: JoinHandle<()>,
    /// When it was opened.
    pub opened: Instant,
    /// Whether a passphrase was sent, and where it came from. Never the text.
    pub passphrase_note: String,
    /// Whether a passphrase is sent at all.
    pub passphrase_sent: bool,
    /// The passphrase this connection sends, to compare it with the next one after a
    /// refusal. The SDK's type shows its text nowhere.
    sent: Option<Passphrase>,
    /// Whether the task waited before its first call because the last passphrase was refused.
    pub after_rejection: bool,
    /// For how long after the dial retries stay fast.
    pub fast_retry: Option<Duration>,
    /// For a game: where the passphrase came from.
    pub source: Option<PassphraseSource>,
    /// What was read from the game's profile, when the passphrase came from there.
    profile: Option<Found>,
    /// What the server did by itself after the game refused that passphrase.
    second_look: Mutex<Option<SecondLook>>,
    /// How many sessions the log had counted before this connection was opened.
    sessions_before: u64,
    choice: PassphraseChoice,
}

impl Connection {
    /// The SDK's status now.
    pub fn status(&self) -> ConnectionStatus {
        self.receivers.status.borrow().clone()
    }

    /// The live channel, when a session is open.
    pub fn link(&self) -> Option<Link> {
        self.receivers.channel.borrow().clone()
    }

    /// The newest frame, when a session is open and a frame arrived.
    pub fn frame(&self) -> Option<TelemetryStreamResponse> {
        self.receivers.frames.borrow().clone()
    }

    fn stop(&self) {
        self.task.abort();
        self.collector.abort();
    }

    /// What the server did by itself after the game refused a passphrase from its profile.
    pub fn second_look(&self) -> Option<SecondLook> {
        lock(&self.second_look).clone()
    }

    fn note_second_look(&self, look: SecondLook) {
        *lock(&self.second_look) = Some(look);
    }

    /// How many sessions this connection itself had.
    fn own_sessions(&self, counters: &LogCounters) -> u64 {
        counters.sessions.saturating_sub(self.sessions_before)
    }
}

/// Watches a connection whose passphrase came from the game's profile until the game
/// refuses that passphrase, then looks at the profile again.
///
/// - Refused at the dial: the tool call that dialled looks again itself while it waits
///   for the result. This task does it for a refusal that came after that wait was over.
///   When the connection is itself the second try, the refusal is final.
/// - Refused after a session (the player made a new passphrase): the profile file is
///   watched for [`PROFILE_PATIENCE`], and read again when it was written again and once
///   more when the time is over.
///
/// A second try is a new connection with a watcher of its own, so this task ends then.
async fn watch_for_refusal(
    state: Weak<Telemetry>,
    id: u64,
    mut status: watch::Receiver<ConnectionStatus>,
    refused: Found,
    is_second_try: bool,
) {
    let mut had_session = false;
    loop {
        let now = status.borrow_and_update().clone();
        match now {
            ConnectionStatus::Connected => had_session = true,
            ConnectionStatus::Unauthenticated => break,
            _ => {}
        }
        if status.changed().await.is_err() {
            return;
        }
    }
    if is_second_try && !had_session {
        return;
    }
    let patience = if had_session {
        PROFILE_PATIENCE
    } else {
        Duration::ZERO
    };
    let give_up = tokio::time::Instant::now() + patience;
    let mut seen = refused.stamp;
    loop {
        let stamp = Stamp::of(&refused.file);
        let written_again = stamp != seen;
        let over = tokio::time::Instant::now() >= give_up;
        if written_again || over {
            seen = stamp;
            let Some(state) = state.upgrade() else {
                return;
            };
            if state.after_a_refusal(id, &refused, had_session, over).await {
                return;
            }
        }
        tokio::time::sleep(PROFILE_LOOK_EVERY).await;
    }
}

async fn collect(mut receivers: Receivers, log: Arc<Log>) {
    // The log can be one that an earlier connection used.
    log.session_ended();
    log.absorb_status(&receivers.status.borrow_and_update().clone());
    loop {
        tokio::select! {
            changed = receivers.frames.changed() => {
                if changed.is_err() {
                    break;
                }
                let frame = receivers.frames.borrow_and_update().clone();
                match frame {
                    Some(frame) => log.absorb_frame(&frame),
                    None => log.session_ended(),
                }
            }
            changed = receivers.status.changed() => {
                if changed.is_err() {
                    break;
                }
                let status = receivers.status.borrow_and_update().clone();
                log.absorb_status(&status);
            }
        }
    }
}

fn not_connected() -> ToolError {
    ToolError::new(
        "There is no connection.",
        "Call telemetry_mock_start, then telemetry_connect with target \"mock\".",
    )
}

/// What a caller asked `telemetry_connect` for.
pub struct ConnectRequest {
    /// The target.
    pub target: Target,
    /// The address, for a game. `None` is the default address.
    pub address: Option<String>,
    /// The passphrase argument, for the fake game only.
    pub passphrase: Option<String>,
    /// For how long retries stay fast.
    pub fast_retry: Option<Duration>,
    /// How long to wait for the first result.
    pub wait: Duration,
}

impl Telemetry {
    /// The open connection, if any.
    pub fn connection(&self) -> Option<Arc<Connection>> {
        lock(&self.connection).clone()
    }

    /// The open connection, or the error that says how to open one.
    pub fn require_connection(&self) -> Result<Arc<Connection>, ToolError> {
        self.connection().ok_or_else(not_connected)
    }

    /// Refuses a real game unless the person started the server with `--live`.
    fn require_live(&self, what: &str) -> Result<(), ToolError> {
        if self.env.live {
            return Ok(());
        }
        Err(ToolError::new(
            format!(
                "{what} needs a real game, and this server was started without --live. A fresh \
                 install reaches only the fake game."
            ),
            "Use the fake game: telemetry_mock_start, then telemetry_connect with target \"mock\". \
             For a real game, ask the person to start this server with --live (in the MCP \
             client's configuration); you cannot switch it on.",
        ))
    }

    /// Checks the address the game's passphrase would be sent to: the game's default
    /// address, or the one the person named.
    fn check_game_address(&self, address: &str) -> Result<GameAddress, ToolError> {
        let parsed = read_address(address)?;
        if self.env.allows_game_address(&parsed) {
            return Ok(parsed);
        }
        let allowed = match self.env.other_named_game_address() {
            Some(named) => format!(
                "{DEFAULT_GAME_ADDRESS}, or {named}, the address the person named with --game-address"
            ),
            None => DEFAULT_GAME_ADDRESS.to_owned(),
        };
        Err(ToolError::new(
            format!(
                "The game's passphrase is sent only to the game's own address, {allowed}. {} is another address, so nothing was sent.",
                clip(address, 80)
            ),
            "Leave `address` out with target \"game\". Write this computer as 127.0.0.1: \
             localhost, [::1] and its other addresses are refused unless the person named \
             them. If the game listens somewhere else (another port, or another computer), \
             the person must start this server with --game-address <host:port>; you cannot \
             set it.",
        ))
    }

    /// Checks an address for a probe, which sends no passphrase: on this computer, or the
    /// one the person named.
    fn check_probe_address(&self, address: &str) -> Result<GameAddress, ToolError> {
        let parsed = read_address(address)?;
        if self.env.allows_probe_address(&parsed) {
            return Ok(parsed);
        }
        Err(ToolError::new(
            format!(
                "The address {} is not on this computer. The game hosts its telemetry service \
                 on the player's own computer.",
                clip(address, 80)
            ),
            "Probe 127.0.0.1 with the game's port (2942 by default). If the game really runs \
             on another computer, the person must start this server with --game-address \
             <host:port>.",
        ))
    }

    /// Resolves the passphrase for a dial: the passphrase, and where it came from. The
    /// note never holds the text.
    fn resolve_passphrase(
        &self,
        choice: &PassphraseChoice,
        address: &str,
    ) -> Result<Resolved, ToolError> {
        match choice {
            PassphraseChoice::MockGiven(None) => Ok(Resolved::plain(
                None,
                "none sent (you passed an empty passphrase)",
            )),
            PassphraseChoice::MockGiven(Some(passphrase)) => Ok(Resolved::plain(
                Some(passphrase.clone()),
                "sent: the one you passed",
            )),
            PassphraseChoice::MockOwn => {
                let own = self.mock().and_then(|mock| mock.passphrase());
                match own {
                    None => Ok(Resolved::plain(
                        None,
                        "none sent: the fake game demands none",
                    )),
                    Some(text) => match Passphrase::parse(&text) {
                        Ok(Some(passphrase)) => Ok(Resolved::plain(
                            Some(passphrase),
                            "sent: the fake game's own, taken from its settings",
                        )),
                        Ok(None) => Ok(Resolved::plain(
                            None,
                            "none sent: the fake game's passphrase is blank",
                        )),
                        Err(error) => Err(ToolError::new(
                            format!(
                                "The fake game's passphrase cannot be sent by the SDK client: {}.",
                                passphrase_error(error)
                            ),
                            "Give the fake game another passphrase with telemetry_mock_reconfigure.",
                        )),
                    },
                }
            }
            PassphraseChoice::Game => {
                match game_passphrase(
                    self.env.env_passphrase.as_ref(),
                    || self.env.game_profile(address),
                    self.env.secrets.as_ref(),
                    &self.env.redactor,
                ) {
                    Ok(found) => {
                        let mut note = format!("sent: from {}", found.source.describe());
                        if let Some(miss) = &found.profile_miss {
                            note.push_str(&format!(
                                ". The game's own profile is the chosen source, but it gave none: {}",
                                miss.what()
                            ));
                        }
                        Ok(Resolved {
                            passphrase: Some(found.passphrase),
                            note,
                            source: Some(found.source),
                            profile: found.profile,
                        })
                    }
                    Err(PassphraseProblem::NotStored) => Ok(Resolved::plain(
                        None,
                        "none sent: no passphrase is stored on this computer",
                    )),
                    Err(PassphraseProblem::Profile(miss)) => Err(ToolError::new(
                        format!(
                            "The game's own profile is the chosen source of the passphrase, but it gave none. {} Nothing was sent.",
                            miss.what()
                        ),
                        format!(
                            "Tell the person what to do: {} Do not ask them to tell you the passphrase. Then call this tool again.",
                            miss.fix()
                        ),
                    )),
                    Err(PassphraseProblem::Settings(error)) => Err(ToolError::new(
                        format!(
                            "It is not known where the passphrase is to come from: {} Nothing was sent.",
                            clip(&error.0, 400)
                        ),
                        "Ask the person to run `sc-blackbox-mcp setup` in a terminal. Do not ask them to tell you the passphrase. Then call this tool again.",
                    )),
                    Err(PassphraseProblem::Invalid(source, error)) => Err(ToolError::new(
                        format!(
                            "The passphrase in {} cannot be used: {}.",
                            source.describe(),
                            passphrase_error(error)
                        ),
                        ASK_FOR_SETUP,
                    )),
                    Err(PassphraseProblem::Store(error)) => Err(ToolError::new(
                        format!(
                            "The stored passphrase could not be read: {}.",
                            clip(&error.0, 200)
                        ),
                        format!(
                            "Ask the person to run `sc-blackbox-mcp doctor` in a terminal. As an \
                             alternative they can set the environment variable {PASSPHRASE_ENV} \
                             for this server."
                        ),
                    )),
                }
            }
        }
    }

    /// Resolves the passphrase, then starts the SDK's game task and the collector.
    fn dial(
        self: &Arc<Self>,
        target: Target,
        address: String,
        choice: PassphraseChoice,
        fast_retry: Option<Duration>,
        log: Arc<Log>,
    ) -> Result<Arc<Connection>, ToolError> {
        let resolved = self.resolve(target, &address, &choice)?;
        Ok(self.open(target, address, choice, resolved, fast_retry, log, None))
    }

    /// Resolves the passphrase for a dial. For a game, refuses to send again what that
    /// game's address has just refused.
    fn resolve(
        &self,
        target: Target,
        address: &str,
        choice: &PassphraseChoice,
    ) -> Result<Resolved, ToolError> {
        let resolved = self.resolve_passphrase(choice, address)?;
        if target == Target::Game {
            self.not_the_refused_one(address, &resolved)?;
        }
        Ok(resolved)
    }

    /// Refuses a dial that would send to a game what that game refused a moment ago: the
    /// same passphrase, or again none. The answer says what the person has to do.
    fn not_the_refused_one(&self, address: &str, resolved: &Resolved) -> Result<(), ToolError> {
        let left = lock(&self.rejected).as_ref().and_then(|refusal| {
            refusal.holds(address, resolved.passphrase.as_ref(), Instant::now())
        });
        let Some(left) = left else {
            return Ok(());
        };
        let ago = match REFUSAL_HOLD.saturating_sub(left).as_secs() {
            0 | 1 => "a moment ago".to_owned(),
            seconds => format!("{seconds} seconds ago"),
        };
        // Rounded up: after that many seconds the call goes out.
        let seconds = left.as_millis().div_ceil(1000);
        let error = match (&resolved.passphrase, &resolved.source) {
            (None, _) => format!(
                "The game at {address} demanded a passphrase {ago}, and there is still none to send. Nothing was sent."
            ),
            (Some(_), source) => format!(
                "The game at {address} refused the passphrase {ago}, and the one from {} is still the same. It was not sent again: a retry with the same passphrase can only fail again.",
                source
                    .as_ref()
                    .map_or_else(|| "the same source".to_owned(), PassphraseSource::describe)
            ),
        };
        let what_to_do = match &resolved.source {
            Some(PassphraseSource::Environment) => format!(
                "The passphrase comes from the environment variable {PASSPHRASE_ENV}, which this server read when it started. Ask the person to set it to the passphrase the game shows now, or to remove it and run `sc-blackbox-mcp setup` in a terminal, and then to start this server again. Do not ask them to tell you the passphrase."
            ),
            Some(PassphraseSource::GameProfile(_)) => format!(
                "The game's own profile still holds the passphrase that was refused. If the person has just made a new one in the game, the game may not have saved it yet. {ASK_FOR_SETUP}"
            ),
            Some(PassphraseSource::KeyStore) | None => ASK_FOR_SETUP.to_owned(),
        };
        Err(ToolError::new(
            error,
            format!(
                "{what_to_do} If the game was started again in the meantime, or another install of it runs now, call this tool again in {seconds} seconds: then the same passphrase is tried once more."
            ),
        ))
    }

    /// Starts the SDK's game task and the collector with a passphrase that was resolved.
    #[allow(clippy::too_many_arguments)]
    fn open(
        self: &Arc<Self>,
        target: Target,
        address: String,
        choice: PassphraseChoice,
        resolved: Resolved,
        fast_retry: Option<Duration>,
        log: Arc<Log>,
        second_look: Option<SecondLook>,
    ) -> Arc<Connection> {
        let Resolved {
            passphrase,
            note: passphrase_note,
            source,
            profile,
        } = resolved;
        let passphrase_sent = passphrase.is_some();
        let sent = passphrase.clone();
        // The game throttles every call for a second after a burst of wrong passphrases.
        // When the last dial to this address was refused, let the SDK wait that second.
        let after_rejection = lock(&self.rejected)
            .as_ref()
            .is_some_and(|refusal| refusal.is_known(&address));
        let fast_until = fast_retry.map(|window| tokio::time::Instant::now() + window);

        let (senders, receivers) = stream::channels();
        let task = stream::spawn(
            stream::Dial {
                addr: address.clone(),
                passphrase,
                after_rejection,
                fast_until,
            },
            senders,
        );
        let collector = tokio::spawn(collect(receivers.clone(), log.clone()));
        let id = {
            let mut next = lock(&self.next_connection_id);
            *next += 1;
            *next
        };
        if let Some(read) = &profile {
            tokio::spawn(watch_for_refusal(
                Arc::downgrade(self),
                id,
                receivers.status.clone(),
                read.clone(),
                second_look.is_some(),
            ));
        }
        let sessions_before = log.counters().sessions;
        let connection = Arc::new(Connection {
            id,
            target,
            address,
            task,
            receivers,
            log,
            collector,
            opened: Instant::now(),
            passphrase_note,
            passphrase_sent,
            sent,
            after_rejection,
            fast_retry,
            source,
            profile,
            second_look: Mutex::new(second_look),
            sessions_before,
            choice,
        });
        *lock(&self.connection) = Some(connection.clone());
        connection
    }

    /// Reads the game's profile again after the game refused the passphrase from it.
    /// Nothing else is read: the one second try is for another passphrase from the
    /// profile and for nothing else.
    fn look_again(&self, refused: &Found, address: &str) -> Look {
        match self.env.game_profile(address) {
            ProfileLookup::Found(found) if found.passphrase() != refused.passphrase() => {
                Look::Another(found)
            }
            ProfileLookup::Found(_) => Look::Same,
            ProfileLookup::Missed(miss) => Look::Nothing(miss.what()),
            ProfileLookup::NotChosen => Look::Nothing(
                "The game's own profile is no longer the chosen source of the passphrase."
                    .to_owned(),
            ),
            ProfileLookup::Unknown(error) => Look::Nothing(clip(&error.0, 400)),
        }
    }

    /// Replaces a refused connection by the one second try, with the passphrase the
    /// profile holds now. The SDK's task waits its own gap before the first call, because
    /// the address has just refused a passphrase.
    fn second_try(self: &Arc<Self>, refused: &Connection, found: Found) -> Arc<Connection> {
        self.remember_rejection(refused);
        refused.stop();
        self.open(
            refused.target,
            refused.address.clone(),
            refused.choice.clone(),
            Resolved::read_again(found),
            refused.fast_retry,
            refused.log.clone(),
            Some(SecondLook::SecondTry),
        )
    }

    /// Looks at the profile again for a refused connection, and makes the one second try
    /// if the profile holds another passphrase. `last_look` says that no later look
    /// follows. Returns the second try, if one was made.
    fn look_again_and_try(
        self: &Arc<Self>,
        refused: &Arc<Connection>,
        read: &Found,
        last_look: bool,
    ) -> Option<Arc<Connection>> {
        match self.look_again(read, &refused.address) {
            Look::Another(found) => Some(self.second_try(refused, found)),
            Look::Same => {
                if last_look {
                    refused.note_second_look(SecondLook::Same);
                }
                None
            }
            Look::Nothing(why) => {
                refused.note_second_look(SecondLook::Nothing(why));
                None
            }
        }
    }

    /// Waits for the result of a dial. When the game refused a passphrase that came from
    /// its own profile, looks at the profile again and makes the one second try if it
    /// holds another passphrase. Returns the connection that is open afterwards.
    async fn settle_and_look_again(
        self: &Arc<Self>,
        connection: Arc<Connection>,
        wait: Duration,
        second_wait: Duration,
    ) -> Arc<Connection> {
        self.settle(&connection, wait).await;
        if !matches!(connection.status(), ConnectionStatus::Unauthenticated) {
            return connection;
        }
        let Some(read) = connection.profile.clone() else {
            return connection;
        };
        match self.look_again_and_try(&connection, &read, true) {
            Some(second) => {
                self.settle(&second, second_wait + stream::AUTH_RETRY_GAP)
                    .await;
                second
            }
            None => connection,
        }
    }

    /// The game refused the passphrase of connection `id`, which came from the game's
    /// profile: looks at the profile again, for the task that watches the connection.
    /// Returns whether the watching is over.
    async fn after_a_refusal(
        self: &Arc<Self>,
        id: u64,
        read: &Found,
        had_session: bool,
        last_look: bool,
    ) -> bool {
        let _lifecycle = self.lifecycle.lock().await;
        let Some(open) = self.connection().filter(|open| open.id == id) else {
            return true;
        };
        if !matches!(open.status(), ConnectionStatus::Unauthenticated) {
            return true;
        }
        // Refused at the dial, and the tool call that dialled has looked already.
        if !had_session && open.second_look().is_some() {
            return true;
        }
        self.look_again_and_try(&open, read, last_look).is_some() || last_look
    }

    /// Waits until the status says how the dial went, or until `wait` is over.
    async fn settle(&self, connection: &Connection, wait: Duration) {
        let mut status = connection.receivers.status.clone();
        let settled = |status: &ConnectionStatus| {
            matches!(
                status,
                ConnectionStatus::Connected
                    | ConnectionStatus::Unauthenticated
                    | ConnectionStatus::Disconnected {
                        last_error: Some(_)
                    }
            )
        };
        let waiting = async {
            loop {
                if settled(&status.borrow_and_update()) {
                    return;
                }
                if status.changed().await.is_err() {
                    return;
                }
            }
        };
        let started = Instant::now();
        let _ = tokio::time::timeout(wait, waiting).await;
        if matches!(connection.status(), ConnectionStatus::Connected) {
            // Connected says nothing about frames. Give the first one a short moment, so
            // that the answer can say whether frames arrive.
            let mut frames_in = connection.receivers.frames.clone();
            let left = wait
                .saturating_sub(started.elapsed())
                .min(Duration::from_millis(400));
            let first_frame = async {
                while frames_in.borrow_and_update().is_none() {
                    if frames_in.changed().await.is_err() {
                        return;
                    }
                }
            };
            let _ = tokio::time::timeout(left, first_frame).await;
            // Let the collector take in what just arrived.
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        self.remember_rejection(connection);
    }

    /// Remembers that an address refused the passphrase, for the next dial to it, or
    /// that it accepted one.
    fn remember_rejection(&self, connection: &Connection) {
        let mut rejected = lock(&self.rejected);
        match connection.status() {
            ConnectionStatus::Unauthenticated => {
                // A refusal can be older than this first look at it.
                let at = connection
                    .log
                    .refused_at(connection.opened)
                    .unwrap_or_else(Instant::now);
                rejected.get_or_insert_default().remember(
                    &connection.address,
                    connection.id,
                    connection.sent.as_ref(),
                    at,
                );
            }
            ConnectionStatus::Connected => {
                if let Some(refusal) = rejected.as_mut() {
                    refusal.accepted(&connection.address);
                }
            }
            _ => {}
        }
    }

    /// Opens the connection.
    pub async fn connect(
        self: &Arc<Self>,
        request: ConnectRequest,
    ) -> Result<Arc<Connection>, ToolError> {
        if request.target == Target::Mock && self.connection().is_none() {
            // Outside the lifecycle lock, which the start of a fake game needs.
            self.wait_for_mock(MOCK_START_WAIT).await;
        }
        let _lifecycle = self.lifecycle.lock().await;
        if let Some(open) = self.connection() {
            // A fake game that was stopped leaves its connection behind: say so, since
            // "already open" alone reads as if it still worked.
            let fake_game_gone = open.target == Target::Mock
                && self
                    .mock()
                    .is_none_or(|mock| mock.address.to_string() != open.address);
            if fake_game_gone {
                return Err(ToolError::new(
                    format!(
                        "The connection to the fake game at {} is still open, but that fake game was stopped. Only one connection is open at a time.",
                        open.address
                    ),
                    "Call telemetry_disconnect first. Then telemetry_mock_start, if no fake game is running, and telemetry_connect.",
                ));
            }
            return Err(ToolError::new(
                format!(
                    "A connection to {} at {} is already open. Only one is open at a time.",
                    open.target.name(),
                    open.address
                ),
                "Call telemetry_disconnect first, then telemetry_connect.",
            ));
        }
        let (address, choice) = match request.target {
            Target::Mock => {
                let Some(mock) = self.mock() else {
                    return Err(ToolError::new(
                        format!(
                            "No fake game is running, so there is nothing to connect to. This call waited {} seconds for one to start.",
                            MOCK_START_WAIT.as_secs()
                        ),
                        "Call telemetry_mock_start first and wait for its answer, then call telemetry_connect with target \"mock\".",
                    ));
                };
                let address = mock.address.to_string();
                if let Some(given) = &request.address {
                    if given.trim().trim_start_matches("http://") != address {
                        return Err(ToolError::new(
                            format!(
                                "The fake game listens at {address}, not at {}.",
                                clip(given, 80)
                            ),
                            "Leave `address` out with target \"mock\": it is filled in for you.",
                        ));
                    }
                }
                let choice =
                    match &request.passphrase {
                        None => PassphraseChoice::MockOwn,
                        Some(text) => match Passphrase::parse(text) {
                            Ok(passphrase) => PassphraseChoice::MockGiven(passphrase),
                            Err(error) => return Err(ToolError::new(
                                format!(
                                    "The SDK client refuses this passphrase before it is sent: {}.",
                                    passphrase_error(error)
                                ),
                                "Use a shorter text of printable ASCII, or leave `passphrase` out.",
                            )),
                        },
                    };
                (address, choice)
            }
            Target::Game => {
                self.require_live("Connecting to a game")?;
                if request.passphrase.is_some() {
                    return Err(ToolError::new(
                        "The game's passphrase is never a tool argument. Nothing was sent.",
                        "Call telemetry_connect with target \"game\" and no `passphrase`. The \
                         person sets the passphrase up with `sc-blackbox-mcp setup` in a terminal; \
                         do not ask them to tell it to you.",
                    ));
                }
                let given = request
                    .address
                    .clone()
                    .filter(|address| !address.trim().is_empty())
                    .unwrap_or_else(|| self.env.default_game_address());
                // What is dialled is the address as it was read, not the text that came in.
                let address = self.check_game_address(&given)?.to_string();
                (address, PassphraseChoice::Game)
            }
        };
        let connection = self.dial(
            request.target,
            address,
            choice,
            request.fast_retry,
            Arc::new(Log::new(self.env.redactor.clone())),
        )?;
        let wait = if connection.after_rejection {
            request.wait + stream::AUTH_RETRY_GAP
        } else {
            request.wait
        };
        Ok(self
            .settle_and_look_again(connection, wait, request.wait)
            .await)
    }

    /// Makes the connection try again now.
    ///
    /// The SDK's `reconnect_now` skips the backoff. After the passphrase was refused it
    /// has no effect, because the SDK's task has stopped dialling for good: then the task
    /// is aborted and a new one is spawned, as the SDK's documentation says, with the
    /// passphrase read again.
    pub async fn reconnect_now(
        self: &Arc<Self>,
        wait: Duration,
    ) -> Result<(Arc<Connection>, &'static str), ToolError> {
        let _lifecycle = self.lifecycle.lock().await;
        let open = self.require_connection()?;
        if open.target == Target::Game {
            self.require_live("Reconnecting to a game")?;
        }
        let refused = matches!(open.status(), ConnectionStatus::Unauthenticated);
        if !refused && !open.task.is_finished() {
            open.task.reconnect_now();
            // Give the task a moment to leave its backoff, then wait for the result.
            tokio::time::sleep(Duration::from_millis(50)).await;
            self.settle(&open, wait).await;
            return Ok((
                open,
                "The SDK's reconnect_now was called: it skips the backoff and dials now. During a live session it has no visible effect: it only makes the next redial immediate.",
            ));
        }
        self.remember_rejection(&open);
        // The passphrase is read again first. When it is still the one the game refused,
        // nothing is sent and the connection stays as it is.
        let resolved = self.resolve(open.target, &open.address, &open.choice)?;
        open.stop();
        // The new connection takes the place of the old one in one step: a status that is
        // asked for meanwhile never says that no connection is open.
        let connection = self.open(
            open.target,
            open.address.clone(),
            open.choice.clone(),
            resolved,
            open.fast_retry,
            open.log.clone(),
            None,
        );
        let connection = self
            .settle_and_look_again(connection, wait + stream::AUTH_RETRY_GAP, wait)
            .await;
        Ok((
            connection,
            "The SDK's task had stopped for good (the passphrase was refused, or the task ended), so it was aborted and a new one was spawned with the passphrase read again. The SDK waits one second before its first call after a refusal.",
        ))
    }

    /// Closes the connection. Returns it, or `None` when none was open.
    pub async fn disconnect(&self) -> Option<Arc<Connection>> {
        let _lifecycle = self.lifecycle.lock().await;
        let open = lock(&self.connection).take()?;
        if open.target == Target::Game && matches!(open.status(), ConnectionStatus::Connecting) {
            // The passphrase is on its way: wait for the answer, so that a refusal is known
            // and the same passphrase is not sent again at once. In any other state a wait
            // would only give the SDK's task the time to dial once more.
            self.settle(&open, Duration::from_secs(2)).await;
        }
        self.remember_rejection(&open);
        open.stop();
        for _ in 0..100 {
            if open.task.is_finished() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        Some(open)
    }
}

/// Reads an address a caller gave. Refuses an https:// address (the game's telemetry
/// service does not use encryption) and text that is more than a host and a port.
fn read_address(address: &str) -> Result<GameAddress, ToolError> {
    parse_address(address).map_err(|refused| {
        ToolError::new(
            format!("{refused} Nothing was sent."),
            "Call again with the address as host:port, or leave `address` out.",
        )
    })
}

/// A connection whose last frame is older than this is reported as stalled.
pub const STALLED_AFTER: Duration = Duration::from_secs(2);

/// The name of a status in answers.
pub fn status_name(status: &ConnectionStatus) -> &'static str {
    match status {
        ConnectionStatus::Disconnected { .. } => "disconnected",
        ConnectionStatus::Connecting => "connecting",
        ConnectionStatus::Connected => "connected",
        ConnectionStatus::Stale => "stale",
        ConnectionStatus::Unauthenticated => "unauthenticated",
    }
}

/// Everything about the connection, as JSON: the status, what it means and what to do.
pub fn status_json(connection: &Connection) -> Value {
    let status = connection.status();
    let mut counters = connection.log.counters();
    if matches!(status, ConnectionStatus::Connected) {
        // The collector may be a moment behind the status channel.
        counters.sessions = counters.sessions.max(1);
    }
    let target = connection.target;
    // Read once: the watcher of the game's profile may note its look at any moment, and
    // the status must not tell of the look in one field and wait for it in another.
    let second_look = connection.second_look();
    let mut out = Map::new();
    out.insert("connected_to".into(), json!(target.as_str()));
    out.insert("address".into(), json!(connection.address));
    out.insert("status".into(), json!(status_name(&status)));
    let elsewhere = parse_address(&connection.address)
        .ok()
        .and_then(|address| plain_text_warning(&address));
    if let Some(warning) = elsewhere.filter(|_| target == Target::Game) {
        out.insert("not_encrypted".into(), json!(warning));
    }

    let (meaning, next): (String, String) = match &status {
        ConnectionStatus::Connected => {
            let silent_for = counters
                .session_frame_ms_ago
                .filter(|ms| *ms >= STALLED_AFTER.as_millis() as u64);
            if let Some(ms) = silent_for {
                // The SDK has a status for this (Stale) but its task never sets it.
                out.insert("frames_stalled".into(), json!(true));
                (
                    format!(
                        "The channel is open, but no frame has arrived for {} seconds. The SDK still says \"connected\": its task does not notice a stream that went silent (ConnectionStatus::Stale exists, but this SDK release never sets it). A client must watch the time since its last frame itself.",
                        ms / 1000
                    ),
                    match target {
                        Target::Mock => "The fake game is set to stop sending (after_frames \"hang\"), or its interval is long: telemetry_mock_status shows its settings. telemetry_disconnect and telemetry_connect open a new stream.".to_owned(),
                        Target::Game => "The game may be loading. If it stays silent, call telemetry_disconnect and telemetry_connect to open a new stream.".to_owned(),
                    },
                )
            } else {
                let meaning = "The service answered: the channel is open and the list of actions was fetched. \"connected\" does not mean a frame arrived.".to_owned();
                let next = if counters.session_frame_ms_ago.is_none() {
                    "No frame has arrived yet in this session. Call telemetry_frame with wait_ms to wait for one. The game may be in its main menu or loading. If none comes, telemetry_disconnect and telemetry_connect open a new stream."
                        .to_owned()
                } else {
                    "Read with telemetry_frame, telemetry_fields, telemetry_sample or telemetry_events."
                        .to_owned()
                };
                (meaning, next)
            }
        }
        ConnectionStatus::Connecting => (
            "The SDK's task is dialling, or waiting for the list of actions.".to_owned(),
            "Call telemetry_status again in a moment.".to_owned(),
        ),
        ConnectionStatus::Stale => (
            "Reserved by the SDK: this SDK release never sets it.".to_owned(),
            "Treat it like connected. Call telemetry_status again.".to_owned(),
        ),
        ConnectionStatus::Unauthenticated => {
            let own_sessions = connection.own_sessions(&counters);
            let meaning = if !connection.passphrase_sent {
                format!(
                    "{} demands a passphrase and none was sent.",
                    capital(target.name())
                )
            } else if own_sessions == 0 && second_look == Some(SecondLook::SecondTry) {
                format!(
                    "{} refused the passphrase from its own profile twice: once, and once more after the profile held another one and was read again. The server made no third try.",
                    capital(target.name())
                )
            } else if own_sessions > 0 {
                format!(
                    "{} refused the passphrase after it had accepted it: the passphrase was changed (in the game: the player made a new one). Open streams end this way.",
                    capital(target.name())
                )
            } else {
                format!(
                    "{} refused the passphrase: it is wrong.",
                    capital(target.name())
                )
            };
            let next = match target {
                Target::Mock => match connection.choice {
                    PassphraseChoice::MockGiven(_) => "The SDK's task has stopped dialling for good. You passed this passphrase yourself: call telemetry_disconnect, then telemetry_connect with the passphrase the fake game demands, or with no passphrase argument to send the fake game's own.".to_owned(),
                    _ => "The SDK's task has stopped dialling for good. Call telemetry_reconnect_now: it reads the fake game's passphrase again and dials with it.".to_owned(),
                },
                Target::Game => refused_by_the_game_next(connection, second_look.as_ref(), own_sessions),
            };
            (meaning, next)
        }
        ConnectionStatus::Disconnected { last_error: None } => {
            // The status before the first try is the same as after a clean end. A short
            // session can end uncounted, so the time decides too.
            let first_try_within = if connection.after_rejection {
                stream::AUTH_RETRY_GAP + Duration::from_secs(1)
            } else {
                Duration::from_secs(1)
            };
            if connection.own_sessions(&counters) == 0
                && connection.opened.elapsed() < first_try_within
            {
                (
                    if connection.after_rejection {
                        "The SDK's task has not made its first try yet: it waits one second before it, because the last passphrase was refused."
                    } else {
                        "The SDK's task has not made its first try yet."
                    }
                    .to_owned(),
                    "Call telemetry_status again in a moment.".to_owned(),
                )
            } else {
                (
                    "The stream ended cleanly: the service closed it with status OK. The SDK's task redials after a backoff.".to_owned(),
                    match target {
                        Target::Mock => "A fake game with no frames, or with after_frames \"end_stream\", ends every stream. Change it with telemetry_mock_reconfigure, or call telemetry_reconnect_now to dial at once.".to_owned(),
                        Target::Game => "Wait: the SDK's task redials by itself. telemetry_reconnect_now dials at once.".to_owned(),
                    },
                )
            }
        }
        ConnectionStatus::Disconnected {
            last_error: Some(error),
        } => {
            let kind = classify_last_error(error);
            let (meaning, next) = last_error_help(&kind, error, target);
            out.insert("last_error".into(), json!(connection.log.said(error, 300)));
            out.insert(
                "error_kind".into(),
                json!(match &kind {
                    LastError::InvalidEndpoint => "invalid_endpoint".to_owned(),
                    LastError::Connect => "connect".to_owned(),
                    LastError::MalformedFrame => "malformed_frame".to_owned(),
                    LastError::Rpc(Some(code)) => format!("rpc:{}", code_name(*code)),
                    LastError::Rpc(None) => "rpc".to_owned(),
                    LastError::Other => "other".to_owned(),
                }),
            );
            (
                format!("{meaning} The SDK's task redials by itself, with a backoff from 1 to 30 seconds."),
                next,
            )
        }
    };
    out.insert("meaning".into(), json!(meaning));
    out.insert("next".into(), json!(next));
    out.insert("passphrase".into(), json!(connection.passphrase_note));
    if let Some(look) = second_look {
        out.insert(
            "profile_read_again".into(),
            json!(match look {
                SecondLook::SecondTry => "The game refused the passphrase that was read from its own profile. The profile then held another one, so it was read again and one second try was made, after the SDK's one-second gap (AUTH_RETRY_GAP). The server never makes a third try.".to_owned(),
                SecondLook::Same => "After the refusal the server looked at the game's profile again: it holds the same passphrase, so nothing more was sent.".to_owned(),
                SecondLook::Nothing(why) => format!("After the refusal the server read the game's profile again and it gave no other passphrase, so nothing more was sent: {why}"),
            }),
        );
    }

    out.insert("frames_received".into(), json!(counters.frames_received));
    if let Some(ms) = counters.last_frame_ms_ago {
        out.insert("last_frame_ms_ago".into(), json!(ms));
    }
    if counters.repeated_frames > 0 {
        out.insert("repeated_frames".into(), json!(counters.repeated_frames));
    }
    if counters.frames_missed > 0 {
        out.insert("frames_missed".into(), json!(counters.frames_missed));
    }
    out.insert("sessions".into(), json!(counters.sessions));
    out.insert(
        "actions_listed".into(),
        match connection.receivers.actions.borrow().as_ref() {
            Some(actions) => json!(actions.len()),
            None => Value::Null,
        },
    );
    let life = *connection.receivers.life.borrow();
    let mut life_events = json!({
        "count": life.seq,
        "last": match life.last {
            None => Value::Null,
            Some(LifeEvent::Died) => json!("died"),
            Some(LifeEvent::Revived) => json!("revived"),
        },
    });
    if counters.repeated_frames > 0 && life.seq > 0 {
        life_events["note"] = json!("To count events, use telemetry_events: it lists each event once, and logs a frame that is sent again (same sequence) only once.");
    }
    out.insert("life_events".into(), life_events);
    out.insert(
        "contract_tracked".into(),
        json!(connection.receivers.contract.borrow().current().is_some()),
    );
    out.insert("latest_event_id".into(), json!(counters.latest_id));
    if connection.task.is_finished() {
        out.insert(
            "task".into(),
            json!("The SDK's task has ended, which it never does by itself. Call telemetry_reconnect_now to spawn a new one."),
        );
    }
    if connection.after_rejection {
        out.insert(
            "after_rejection".into(),
            json!("The passphrase was refused on the last dial to this address, so the SDK's task waited one second before its first call (Dial::after_rejection, AUTH_RETRY_GAP)."),
        );
    }
    if let Some(window) = connection.fast_retry {
        out.insert(
            "fast_retry".into(),
            json!(format!(
                "For {} seconds after the dial, retries wait at most {} seconds (Dial::fast_until, LAUNCH_RETRY_CAP).",
                window.as_secs(),
                LAUNCH_RETRY_CAP.as_secs()
            )),
        );
    }
    Value::Object(out)
}

/// What to do after a game refused the passphrase: it depends on where the passphrase
/// came from.
fn refused_by_the_game_next(
    connection: &Connection,
    second_look: Option<&SecondLook>,
    own_sessions: u64,
) -> String {
    const STOPPED: &str = "The SDK's task has stopped dialling for good, so that wrong tries do not feed the game's throttle.";
    match &connection.source {
        Some(PassphraseSource::Environment) => format!(
            "{STOPPED} The passphrase came from the environment variable {PASSPHRASE_ENV}, which comes before every other source. Ask the person to set it to the passphrase the game shows now, or to remove it and run `sc-blackbox-mcp setup` in a terminal, and then to start this server again. Do not ask them to tell you the passphrase."
        ),
        Some(PassphraseSource::GameProfile(_)) => match second_look {
            Some(SecondLook::Same) => format!(
                "{STOPPED} The passphrase came from the game's own profile, and the profile still holds the same one, so the server made no second try. If the person has just made a new passphrase in the game, the game may not have saved it in its profile yet. {ASK_FOR_SETUP}"
            ),
            Some(SecondLook::Nothing(_)) => format!(
                "{STOPPED} The game's own profile gave no other passphrase (see profile_read_again). {ASK_FOR_SETUP}"
            ),
            None | Some(SecondLook::SecondTry) if own_sessions > 0 => format!(
                "{STOPPED} The passphrase came from the game's own profile, and the server watches that file now: if the game saves another passphrase there within {} seconds, the server makes one second try by itself. Call telemetry_status again in a few seconds.",
                PROFILE_PATIENCE.as_secs()
            ),
            None | Some(SecondLook::SecondTry) => format!("{STOPPED} {ASK_FOR_SETUP}"),
        },
        Some(PassphraseSource::KeyStore) | None => format!("{STOPPED} {ASK_FOR_SETUP}"),
    }
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn parse_target(args: &Args) -> Result<Target, ToolError> {
    Ok(match args.str("target")?.as_deref() {
        Some("game") => Target::Game,
        _ => Target::Mock,
    })
}

async fn connect_tool(state: Arc<Telemetry>, args: Args) -> ToolResult {
    let request = ConnectRequest {
        target: parse_target(&args)?,
        address: args
            .str("address")?
            .filter(|address| !address.trim().is_empty()),
        passphrase: args.str("passphrase")?,
        fast_retry: match args.u64_in("fast_retry_seconds", 0, 0, 600)? {
            0 => None,
            seconds => Some(Duration::from_secs(seconds)),
        },
        wait: Duration::from_millis(args.u64_in(
            "wait_ms",
            DEFAULT_WAIT.as_millis() as u64,
            0,
            10_000,
        )?),
    };
    let connection = state.connect(request).await?;
    Ok(Reply::Json(status_json(&connection)))
}

async fn status_tool(state: Arc<Telemetry>, _args: Args) -> ToolResult {
    match state.connection() {
        Some(connection) => Ok(Reply::Json(status_json(&connection))),
        None => Ok(Reply::Json(json!({
            "status": "not_connected",
            "meaning": "No connection is open.",
            "next": "Call telemetry_mock_start, then telemetry_connect with target \"mock\".",
        }))),
    }
}

async fn reconnect_tool(state: Arc<Telemetry>, args: Args) -> ToolResult {
    let wait = Duration::from_millis(args.u64_in(
        "wait_ms",
        DEFAULT_WAIT.as_millis() as u64,
        0,
        10_000,
    )?);
    let (connection, what) = state.reconnect_now(wait).await?;
    let mut out = status_json(&connection);
    out["did"] = json!(what);
    Ok(Reply::Json(out))
}

async fn disconnect_tool(state: Arc<Telemetry>, _args: Args) -> ToolResult {
    let Some(closed) = state.disconnect().await else {
        return Ok(Reply::Json(json!({
            "status": "not_connected",
            "note": "No connection was open.",
        })));
    };
    let counters = closed.log.counters();
    Ok(Reply::Json(json!({
        "status": "not_connected",
        "closed": format!("the connection to {} at {}", closed.target.name(), closed.address),
        "frames_received": counters.frames_received,
        "sessions": counters.sessions,
        "task_ended": closed.task.is_finished(),
        "note": format!(
            "The SDK's task was aborted. Its channels keep the last values it published (the status channel still says \"{}\"): after an abort, do not read them as live.",
            status_name(&closed.status())
        ),
    })))
}

async fn probe_tool(state: Arc<Telemetry>, args: Args) -> ToolResult {
    let mock_address = state.mock().map(|mock| mock.address.to_string());
    let given = args
        .str("address")?
        .filter(|address| !address.trim().is_empty());
    // What is probed is the address as it was read, not the text that came in.
    let address = match (&given, &mock_address) {
        (Some(address), _) => read_address(address)?.to_string(),
        (None, Some(mock)) => mock.clone(),
        (None, None) => state.env.default_game_address(),
    };
    let target = if mock_address.as_deref() == Some(address.as_str()) {
        Target::Mock
    } else {
        Target::Game
    };
    if given.is_none() && mock_address.is_none() && !state.env.live {
        return Err(ToolError::new(
            "There is nothing to probe: no fake game is running, and this server was started \
             without --live, so it may not reach a real game.",
            "Call telemetry_mock_start, then telemetry_probe again with no address. For a real \
             game, ask the person to start this server with --live (in the MCP client's \
             configuration); you cannot switch it on.",
        ));
    }
    if target == Target::Game {
        state.require_live("Probing an address that is not the fake game's")?;
        state.check_probe_address(&address)?;
    }
    if target == Target::Mock {
        return Ok(Reply::Json(probe(&state, &address, target).await));
    }

    // A probe of a game is a call without a passphrase. CIG's telemetry-service.md says
    // that after a burst of wrong passphrases every call fails for up to one second. So
    // probes of a game go one at a time, with the SDK's gap for that case between the
    // end of one and the start of the next.
    let mut last_probe = state.last_game_probe.lock().await;
    let waited = last_probe
        .map(|at| stream::AUTH_RETRY_GAP.saturating_sub(at.elapsed()))
        .filter(|wait| !wait.is_zero());
    if let Some(wait) = waited {
        tokio::time::sleep(wait).await;
    }
    let mut out = probe(&state, &address, target).await;
    *last_probe = Some(Instant::now());
    if let Some(wait) = waited {
        out["waited_ms"] = json!(wait.as_millis() as u64);
    }
    out["note"] = json!(format!(
        "A probe is one call without a passphrase. This server leaves at least {} second between two probes of a game, because the game can refuse every call for up to one second after wrong passphrases: do not probe in a loop.",
        stream::AUTH_RETRY_GAP.as_secs()
    ));
    Ok(Reply::Json(out))
}

/// One probe: the SDK's `connect`, then one call without a passphrase.
async fn probe(state: &Telemetry, address: &str, target: Target) -> Value {
    // The SDK's `connect` opens the channel and makes no call. No passphrase is given to
    // it, so none can be sent.
    let link = match connect(address, None).await {
        Ok(link) => link,
        Err(error) => {
            let listens = !matches!(error, ClientError::Connect { .. });
            let described = client_error("The probe", &error, target, &state.env.redactor);
            return json!({
                "address": address,
                "listening": listens,
                "telemetry_service": false,
                "result": described.error,
                "next": described.next,
                "waited_at_most_seconds": CONNECT_TIMEOUT.as_secs(),
            });
        }
    };
    // One call with the generated client and the SDK's timeout, without a passphrase.
    let mut client = service_client(&link);
    let answer =
        with_rpc_timeout(client.list_triggerable_actions(ListTriggerableActionsRequest {})).await;
    let mut out = Map::new();
    out.insert("address".into(), json!(address));
    out.insert("listening".into(), json!(true));
    out.insert("passphrase_sent".into(), json!(false));
    match answer {
        Ok(response) => {
            out.insert("telemetry_service".into(), json!(true));
            out.insert("needs_passphrase".into(), json!(false));
            out.insert(
                "result".into(),
                json!(format!(
                    "A telemetry service answers and demands no passphrase. It lists {}.",
                    count_of_actions(response.into_inner().actions.len())
                )),
            );
            out.insert("next".into(), json!(connect_hint(target)));
        }
        Err(status) => {
            let code = status.code();
            // A web server that speaks HTTP/2 answers without a gRPC status. The code is
            // then made from the HTTP status, and says nothing about a telemetry service.
            let no_grpc = is_no_grpc_answer(status.message());
            let is_service = !no_grpc
                && matches!(
                    code,
                    Code::Unauthenticated | Code::ResourceExhausted | Code::Unavailable
                );
            out.insert("telemetry_service".into(), json!(is_service));
            out.insert("grpc_status".into(), json!(code_name(code)));
            if !status.message().is_empty() {
                out.insert(
                    "message".into(),
                    json!(state.env.redactor.scrub_then_clip(status.message(), 200)),
                );
            }
            let (result, next) = match code {
                Code::Unauthenticated if !no_grpc => (
                    "A telemetry service answers and demands a passphrase. That is the normal answer of a game.".to_owned(),
                    connect_hint(target),
                ),
                _ => {
                    let (meaning, next) = failed_call(code, status.message(), target);
                    (meaning.to_owned(), next)
                }
            };
            out.insert(
                "needs_passphrase".into(),
                json!(!no_grpc && code == Code::Unauthenticated),
            );
            out.insert("result".into(), json!(result));
            out.insert("next".into(), json!(next));
        }
    }
    Value::Object(out)
}

fn connect_hint(target: Target) -> String {
    match target {
        Target::Mock => "Call telemetry_connect with target \"mock\".".to_owned(),
        Target::Game => "Call telemetry_connect with target \"game\". The passphrase comes from where the person set it up: the environment variable, the game's own profile or the key store.".to_owned(),
    }
}

/// The connection tools.
pub fn tools(state: Arc<Telemetry>) -> Vec<ToolDef> {
    vec![
        {
            let state = state.clone();
            ToolDef::new(
                "telemetry_probe",
                "Check whether a telemetry service answers",
                "Use this to find out why a connection fails, without a passphrase: is anything \
                 listening at the address, is it the telemetry service, does it demand a \
                 passphrase. It opens a channel with the SDK's connect and makes one call with no \
                 passphrase. With no address it probes the fake game if one runs, else the \
                 game's address. An address that is not the fake game's needs --live and must \
                 be on this computer. Two probes of a game are at least one second apart: the \
                 second one waits.",
                move |args| probe_tool(state.clone(), args),
            )
            .arg(ArgSpec::string(
                "address",
                "host:port on this computer to probe. Leave out for the fake game's address, or the game's address (127.0.0.1:2942) when no fake game runs.",
            ))
            // Not marked read-only: a probe of a game is a call the game answers.
            .not_destructive()
        },
        {
            let state = state.clone();
            ToolDef::new(
                "telemetry_connect",
                "Connect to the fake game or a game",
                "Use this before any reading tool. Starts the SDK client's own task, which \
                 connects, fetches the list of actions, streams frames and reconnects by itself. \
                 Target \"mock\" (the default) is the fake game of telemetry_mock_start. Target \
                 \"game\" is a real game and works only when the person started this server with \
                 --live; its passphrase comes from where the person set it up (the environment \
                 variable, the game's own profile or the key store), never from you. One \
                 connection is open at a time. Returns the status, what it means and what to \
                 do next.",
                move |args| connect_tool(state.clone(), args),
            )
            .arg(
                ArgSpec::string(
                    "target",
                    "\"mock\": the fake game this server started (default). \"game\": a real game; needs --live.",
                )
                .choices(&["mock", "game"]),
            )
            .arg(ArgSpec::string(
                "address",
                "Leave out. The fake game's address is filled in for target \"mock\". For target \"game\" the address is 127.0.0.1:2942, or the one the person named with --game-address; the passphrase is sent to no other address.",
            ))
            .arg(ArgSpec::secret(
                "passphrase",
                "For target \"mock\" only: a made-up passphrase to send. Leave out to send the fake game's own passphrase. An empty text sends none, to see how a missing passphrase looks. Never the real game's passphrase: with target \"game\" this argument is refused.",
            ))
            .arg(ArgSpec::integer(
                "fast_retry_seconds",
                "For this many seconds after the dial, failed tries are repeated at most 2 seconds apart, not with the full backoff. Use it while a game is starting. From 0 to 600. Default 0.",
            ))
            .arg(ArgSpec::integer(
                "wait_ms",
                "How long to wait for the first result before answering, from 0 to 10000 milliseconds. Default 3000.",
            ))
            .not_destructive()
        },
        {
            let state = state.clone();
            ToolDef::new(
                "telemetry_status",
                "The connection's status",
                "Use this whenever a reading tool fails or returns nothing. Returns the SDK's \
                 connection status (connected, connecting, disconnected, unauthenticated), what \
                 it means, the last error with its kind, and the one thing to do next. Also \
                 frame counters, life events and the id of the newest event.",
                move |args| status_tool(state.clone(), args),
            )
            .read_only()
        },
        {
            let state = state.clone();
            ToolDef::new(
                "telemetry_reconnect_now",
                "Dial again now",
                "Use this to skip the wait between two tries, for example right after the game \
                 or the fake game came back, or after the person ran `sc-blackbox-mcp setup` \
                 again. Calls the SDK's reconnect_now; when the passphrase was refused, it \
                 spawns a new task with the passphrase read again, as the SDK asks. When a \
                 game refused the passphrase and it is still the same one, nothing is sent: \
                 the answer says what the person has to do.",
                move |args| reconnect_tool(state.clone(), args),
            )
            .arg(ArgSpec::integer(
                "wait_ms",
                "How long to wait for the result before answering, from 0 to 10000 milliseconds. Default 3000.",
            ))
            .not_destructive()
        },
        {
            let state = state.clone();
            ToolDef::new(
                "telemetry_disconnect",
                "Close the connection",
                "Use this when you are done reading, or before connecting somewhere else. Aborts \
                 the SDK's task. The fake game keeps running.",
                move |args| disconnect_tool(state.clone(), args),
            )
            .not_destructive()
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::{Secret, SecretError};
    use sc_telemetry_proto::v1::{EventsFrame, FrameHeader, GameEvent};

    fn frame(sequence: u64, events: &[GameEventType]) -> TelemetryStreamResponse {
        TelemetryStreamResponse {
            header: Some(FrameHeader {
                sequence,
                game_time_unix_ms: 1_000 + sequence as i64,
            }),
            events: (!events.is_empty()).then(|| EventsFrame {
                events: events
                    .iter()
                    .map(|kind| GameEvent {
                        r#type: (*kind).into(),
                    })
                    .collect(),
            }),
            ..TelemetryStreamResponse::default()
        }
    }

    #[test]
    fn a_refusal_holds_the_same_passphrase_back_from_the_same_address_for_a_while() {
        let refused = Passphrase::parse("made-up-and-refused")
            .expect("it parses")
            .expect("it is not blank");
        let other = Passphrase::parse("another-made-up-one").expect("it parses");
        let at = Instant::now();
        let mut refusal = Refusals::default();
        refusal.remember("127.0.0.1:2942", 1, Some(&refused), at);
        let held = |refusal: &Refusals, address: &str, sent, after: Duration| {
            refusal.holds(address, sent, at + after)
        };
        let the_same = Some(&refused);
        // The same passphrase to the same address: held, for the SDK's longest backoff.
        assert_eq!(
            held(&refusal, "127.0.0.1:2942", the_same, Duration::ZERO),
            Some(REFUSAL_HOLD)
        );
        assert_eq!(
            held(
                &refusal,
                "127.0.0.1:2942",
                the_same,
                Duration::from_secs(10)
            ),
            Some(REFUSAL_HOLD - Duration::from_secs(10))
        );
        // Another passphrase, none at all, or another address: not held.
        for (address, sent) in [
            ("127.0.0.1:2942", other.as_ref()),
            ("127.0.0.1:2942", None),
            ("127.0.0.1:2943", the_same),
        ] {
            assert_eq!(held(&refusal, address, sent, Duration::ZERO), None);
        }
        // When the time is over, the same passphrase may be tried once more. Looking at the
        // same connection again does not change that.
        let over = REFUSAL_HOLD + Duration::from_secs(1);
        refusal.remember("127.0.0.1:2942", 1, the_same, at + over);
        for after in [REFUSAL_HOLD, over] {
            assert_eq!(held(&refusal, "127.0.0.1:2942", the_same, after), None);
        }
        // A new connection that is refused is a new refusal.
        refusal.remember("127.0.0.1:2942", 2, the_same, at + over);
        assert_eq!(
            held(&refusal, "127.0.0.1:2942", the_same, over),
            Some(REFUSAL_HOLD)
        );
        assert_eq!(REFUSAL_HOLD, Duration::from_secs(30));
    }

    #[test]
    fn each_address_has_a_refusal_of_its_own() {
        let refused = Passphrase::parse("made-up-and-refused").expect("it parses");
        let now = Instant::now();
        let mut refusal = Refusals::default();
        refusal.remember("127.0.0.1:2942", 1, refused.as_ref(), now);
        refusal.remember("127.0.0.1:2943", 2, refused.as_ref(), now);
        for address in ["127.0.0.1:2942", "127.0.0.1:2943"] {
            assert_eq!(
                refusal.holds(address, refused.as_ref(), now),
                Some(REFUSAL_HOLD),
                "{address}"
            );
        }
        // One of them accepts a passphrase: that says nothing about the other.
        refusal.accepted("127.0.0.1:2943");
        assert!(!refusal.is_known("127.0.0.1:2943"));
        assert!(refusal
            .holds("127.0.0.1:2942", refused.as_ref(), now)
            .is_some());
    }

    /// The state of a server that may reach the game at `address`, with this made-up
    /// passphrase as if from the environment variable. No key store, no window.
    fn live_state(address: &str, passphrase: &str) -> Arc<Telemetry> {
        struct NoStore;
        impl crate::secrets::SecretStore for NoStore {
            fn get(&self) -> Result<Option<Secret>, SecretError> {
                Ok(None)
            }
            fn set(&self, _passphrase: &Secret) -> Result<(), SecretError> {
                Ok(())
            }
            fn forget(&self) -> Result<bool, SecretError> {
                Ok(false)
            }
            fn name(&self) -> String {
                "no store".to_owned()
            }
        }
        struct NoWindow;
        impl crate::confirm::Confirm for NoWindow {
            fn ask(
                &self,
                _request: crate::confirm::ConfirmRequest,
            ) -> crate::tool::BoxFuture<crate::confirm::Confirmation> {
                Box::pin(async { crate::confirm::Confirmation::Cancelled })
            }
            fn describe(&self) -> String {
                "no window".to_owned()
            }
        }
        let mut env = crate::env::Env::new(Arc::new(NoWindow), Arc::new(NoStore))
            .with_env_passphrase(Some(Secret::new(passphrase)));
        env.live = true;
        env.game_address = Some(address.to_owned());
        Arc::new(Telemetry::new(Arc::new(env)))
    }

    #[tokio::test]
    async fn a_refused_passphrase_is_tried_once_more_when_the_hold_is_over_and_only_once() {
        // CIG's mock server stands in for the game. It demands another passphrase.
        let game = sc_telemetry_mock::MockServer::builder()
            .passphrase("made-up-and-right")
            .start()
            .await;
        let address = game.addr().to_string();
        let state = live_state(&address, "made-up-and-refused");
        let wait = Duration::from_secs(5);
        let request = || ConnectRequest {
            target: Target::Game,
            address: None,
            passphrase: None,
            fast_retry: None,
            wait,
        };
        let refused = |connection: Arc<Connection>| {
            assert_eq!(connection.status(), ConnectionStatus::Unauthenticated);
        };
        refused(state.connect(request()).await.expect("a first dial"));
        assert_eq!(game.counters().rejected_calls, 1);

        // Within the hold nothing is sent, however often the tool is called.
        for _ in 0..3 {
            let held = state.reconnect_now(wait).await.err().expect("held back");
            assert!(held.error.contains("It was not sent again"), "{held:?}");
        }
        assert_eq!(game.counters().rejected_calls, 1);

        // The hold is over: the same passphrase goes out once, as the answer said.
        lock(&state.rejected)
            .as_mut()
            .and_then(|refusal| refusal.by_address.get_mut(&address))
            .expect("a refusal")
            .at -= REFUSAL_HOLD;
        refused(state.reconnect_now(wait).await.expect("one more try").0);
        assert_eq!(game.counters().rejected_calls, 2);

        // That try was refused too, which holds the passphrase back anew: for this tool
        // and for a new connection.
        for _ in 0..3 {
            state.reconnect_now(wait).await.err().expect("held back");
        }
        state.disconnect().await.expect("a connection was open");
        for _ in 0..3 {
            state.connect(request()).await.err().expect("held back");
        }
        assert_eq!(game.counters().rejected_calls, 2);
        game.shutdown().await;
    }

    #[tokio::test]
    async fn the_hold_counts_from_the_refusal_and_not_from_the_first_look_at_it() {
        let game = sc_telemetry_mock::MockServer::builder()
            .passphrase("made-up-and-right")
            .start()
            .await;
        let state = live_state(&game.addr().to_string(), "made-up-and-refused");
        // The refusal comes after the tool call stopped waiting for it.
        let connection = state
            .connect(ConnectRequest {
                target: Target::Game,
                address: None,
                passphrase: None,
                fast_retry: None,
                wait: Duration::ZERO,
            })
            .await
            .expect("a first dial");
        let mut status = connection.receivers.status.clone();
        status
            .wait_for(|status| matches!(status, ConnectionStatus::Unauthenticated))
            .await
            .expect("the game refuses it");
        tokio::time::sleep(Duration::from_millis(2_200)).await;

        let held = state
            .reconnect_now(Duration::ZERO)
            .await
            .err()
            .expect("held back");
        assert!(held.error.contains("seconds ago"), "{held:?}");
        assert!(!held.next.contains("in 30 seconds"), "{held:?}");
        assert_eq!(game.counters().rejected_calls, 1);
        game.shutdown().await;
    }

    #[tokio::test]
    async fn closing_a_connection_waits_for_an_answer_on_its_way_and_never_dials_again() {
        let request = |wait| ConnectRequest {
            target: Target::Game,
            address: None,
            passphrase: None,
            fast_retry: None,
            wait,
        };

        // The connection is closed while the passphrase is on its way: the refusal counts,
        // so the same passphrase does not go out again.
        let game = sc_telemetry_mock::MockServer::builder()
            .passphrase("made-up-and-right")
            .start()
            .await;
        let state = live_state(&game.addr().to_string(), "made-up-and-refused");
        state
            .connect(request(Duration::ZERO))
            .await
            .expect("a first dial");
        state.disconnect().await.expect("a connection was open");
        let held = state
            .connect(request(Duration::ZERO))
            .await
            .err()
            .expect("held back");
        assert!(held.error.contains("It was not sent again"), "{held:?}");
        assert_eq!(game.counters().rejected_calls, 1);
        game.shutdown().await;

        // The game has ended the stream, and the SDK would dial again after a second.
        // Closing the connection does not wait for that.
        let game = sc_telemetry_mock::MockServer::builder()
            .passphrase("made-up-and-right")
            .after_frames(sc_telemetry_mock::AfterFrames::EndStream)
            .start()
            .await;
        let state = live_state(&game.addr().to_string(), "made-up-and-right");
        let connection = state
            .connect(request(Duration::ZERO))
            .await
            .expect("a first dial");
        let mut status = connection.receivers.status.clone();
        status
            .wait_for(|status| matches!(status, ConnectionStatus::Disconnected { .. }))
            .await
            .expect("the stream ends");
        let calls = game.counters().list_actions_calls.len();
        state.disconnect().await.expect("a connection was open");
        tokio::time::sleep(Duration::from_millis(1_500)).await;
        assert_eq!(game.counters().list_actions_calls.len(), calls);
        game.shutdown().await;
    }

    #[test]
    fn a_repeated_frame_does_not_log_its_events_twice() {
        let log = Log::default();
        log.absorb_frame(&frame(7, &[GameEventType::ActorDead]));
        log.absorb_frame(&frame(7, &[GameEventType::ActorDead]));
        log.absorb_frame(&frame(7, &[GameEventType::ActorDead]));
        let LogPage { entries, total, .. } = log.page_since(0, 10);
        assert_eq!(total, 1, "the same frame again carries the same event");
        assert_eq!(
            entries[0].kind,
            EntryKind::GameEvent {
                name: "GAME_EVENT_TYPE_ACTOR_DEAD".to_owned()
            }
        );
        let counters = log.counters();
        assert_eq!(counters.frames_received, 3);
        assert_eq!(counters.repeated_frames, 2);
    }

    #[test]
    fn gaps_in_the_sequence_are_counted_as_missed_frames() {
        let log = Log::default();
        log.absorb_frame(&frame(10, &[]));
        log.absorb_frame(&frame(11, &[]));
        log.absorb_frame(&frame(15, &[]));
        assert_eq!(log.counters().frames_missed, 3);
    }

    #[test]
    fn the_highest_sequence_number_stops_nothing() {
        let log = Log::default();
        log.absorb_frame(&frame(u64::MAX - 3, &[]));
        log.absorb_frame(&frame(u64::MAX, &[]));
        log.absorb_frame(&frame(u64::MAX, &[]));
        // A sequence that starts anew is no gap.
        log.absorb_frame(&frame(1, &[]));
        let counters = log.counters();
        assert_eq!(counters.frames_received, 4);
        assert_eq!(counters.repeated_frames, 1);
        assert_eq!(counters.frames_missed, 2);
    }

    #[test]
    fn a_new_session_does_not_count_as_a_gap_or_a_repeat() {
        let log = Log::default();
        log.absorb_frame(&frame(10, &[GameEventType::ActorSpawn]));
        log.session_ended();
        log.absorb_frame(&frame(10, &[GameEventType::ActorSpawn]));
        let counters = log.counters();
        assert_eq!(counters.repeated_frames, 0);
        assert_eq!(counters.frames_missed, 0);
        assert_eq!(log.page_since(0, 10).total, 2);
    }

    #[test]
    fn status_changes_are_logged_once_each() {
        let log = Log::default();
        log.absorb_status(&ConnectionStatus::Connecting);
        log.absorb_status(&ConnectionStatus::Connecting);
        log.absorb_status(&ConnectionStatus::Connected);
        log.absorb_status(&ConnectionStatus::Disconnected {
            last_error: Some("gone".to_owned()),
        });
        let entries = log.page_since(0, 10).entries;
        let statuses: Vec<String> = entries
            .iter()
            .map(|entry| match &entry.kind {
                EntryKind::Connection { status, .. } => status.clone(),
                EntryKind::GameEvent { name } => name.clone(),
            })
            .collect();
        assert_eq!(statuses, ["connecting", "connected", "disconnected"]);
        assert_eq!(log.counters().sessions, 1);
    }

    #[test]
    fn the_log_keeps_the_newest_entries_and_says_how_many_it_dropped() {
        let log = Log::default();
        for sequence in 0..(LOG_CAPACITY as u64 + 20) {
            log.absorb_frame(&frame(sequence, &[GameEventType::ActorEnterSeat]));
        }
        let counters = log.counters();
        assert_eq!(counters.dropped, 20);
        assert_eq!(log.page_since(0, 1).oldest_id, 21);
        assert_eq!(counters.latest_id, LOG_CAPACITY as u64 + 20);
    }
}
