// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! Capture files: record a stream, look into a file, replay it.
//!
//! A capture file is the SDK's own format (`sc_telemetry_mock::capture`): the frames of a
//! stream, one after the other, each with its length in front. It has no header and no
//! timestamps. The fake game replays one with `telemetry_mock_start` and `capture_path`,
//! which makes a recorded session a repeatable test.
//!
//! A capture of a real game holds the player's own data. It is written only where the
//! caller asked, never anywhere else, and every answer about it says that it stays on this
//! computer.

use std::{
    fs::File,
    io::{BufWriter, Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use sc_field_catalog::FIELDS;
use sc_telemetry_client::{service_client, ContractLatch, LifeEvent, LifeEvents, TrackedContract};
use sc_telemetry_mock::{
    capture::{self, CaptureError},
    sample_frame_heart_rate, sample_frames,
};
use sc_telemetry_proto::v1::{
    game_event::GameEventType, TelemetryStreamRequest, TelemetryStreamResponse,
};
use serde_json::{json, Map, Value};

use super::{
    actions::live_link,
    frames::{self, READING},
    scenario,
    status::{rpc_error, Target},
    Telemetry,
};
use crate::{
    files,
    redact::Redactor,
    tool::{clip, ArgSpec, Args, Reply, ToolDef, ToolError, ToolResult},
};

/// The largest capture file a tool reads into memory.
pub const MAX_CAPTURE_BYTES: u64 = 256 * 1024 * 1024;

/// The most frames a capture may hold for a tool to read it: nearly three hours at the
/// game's own pace, and ten times the longest recording. A frame takes more than 1 KB in
/// memory however short it is in the file, down to one byte, so the limit on bytes alone
/// would let a file filled with zeros take all of the memory.
const MAX_CAPTURE_FRAMES: usize = 200_000;

/// The most frames one recording holds.
const MAX_RECORD_FRAMES: u64 = 20_000;

/// The longest one recording runs.
const MAX_RECORD_MS: u64 = 30_000;

/// What every answer about a capture of a real game says.
pub const CAPTURE_PRIVACY: &str = "This file holds the player's own telemetry from their game. It stays on this PC: do not upload it, send it or commit it to a repository.";

/// What is said about frames that the fake game was given, in a capture file or as
/// `frames_json`: nobody can tell from the frames whether they were made up.
pub const REPLAY_PRIVACY: &str = "If those frames came from a real game, they are the player's own data and must stay on this PC.";

/// What every refusal of a path on another computer says next.
const USE_THIS_COMPUTER: &str = "Give the full path of a file in a folder on this computer, for example /home/me/project/captures/flight.bin or C:\\project\\captures\\flight.bin. To use a capture from another computer, copy it to this computer first.";

/// Refuses a path on another computer, for the tools and for `sc-blackbox-mcp mock`.
///
/// A path that starts with two slashes or backslashes is refused on its text alone, before
/// anything looks at it: looking would already reach another computer, and on Windows make
/// the system sign in to it. A path on a network drive, or through a link to another
/// computer (Windows), or on a file system mounted from the network (macOS, Linux) is
/// refused before any file there is opened.
pub fn check_on_this_computer(path: &Path) -> Result<(), ToolError> {
    let text = path.to_string_lossy();
    if files::names_another_computer(&text) {
        return Err(ToolError::new(
            format!(
                "The path `{}` starts with two slashes or backslashes, so it names a folder on another computer or a Windows device path. This server reads and writes captures only on this computer, so it did not look at that path.",
                clip(&text, 120)
            ),
            USE_THIS_COMPUTER,
        ));
    }
    // A person may type a path that starts in the folder they are in.
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    if let Some(place) = files::on_another_computer(&full) {
        return Err(ToolError::new(
            format!(
                "{} is on {place}: a folder of another computer. This server reads and writes captures only on this computer, so nothing was read or written there.",
                clip(&text, 120)
            ),
            USE_THIS_COMPUTER,
        ));
    }
    Ok(())
}

/// Checks a capture path: absolute, on this computer ([`check_on_this_computer`]), and not
/// a folder.
pub fn check_capture_path(path: &str) -> Result<PathBuf, ToolError> {
    let text = path.trim();
    let path = PathBuf::from(text);
    if !path.is_absolute() && !files::names_another_computer(text) {
        return Err(ToolError::new(
            format!(
                "The path `{}` is not absolute. This server does not guess a folder.",
                clip(&path.display().to_string(), 120)
            ),
            "Give the full path, for example /home/me/project/captures/flight.bin or C:\\project\\captures\\flight.bin.",
        ));
    }
    check_on_this_computer(&path)?;
    if path.is_dir() {
        return Err(ToolError::new(
            format!("`{}` is a folder, not a file.", path.display()),
            "Give the full path of a file inside it.",
        ));
    }
    Ok(path)
}

/// Checks the name of a capture file about to be written: it ends in `.bin`, in any case,
/// and does not start with a dot. A colon is refused too: on Windows it would name a
/// hidden stream of another file. So a capture, whose frames carry texts the agent may
/// have chosen through the fake game, never becomes a file of another kind, such as a
/// script, a settings file or a hidden file that other programs read.
fn check_capture_name(path: &Path) -> Result<(), ToolError> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let fits = name.to_ascii_lowercase().ends_with(".bin")
        && !name.starts_with('.')
        && !name.contains(':');
    if fits {
        return Ok(());
    }
    Err(ToolError::new(
        format!(
            "`{}` is not a name this server writes a capture to: the name of a capture file ends in .bin, does not start with a dot and holds no colon. Nothing was written.",
            clip(&name, 80)
        ),
        "Name the file like <project>/captures/flight.bin, for example /home/me/project/captures/flight.bin or C:\\project\\captures\\flight.bin.",
    ))
}

/// One of the SDK's capture errors as a tool error. Both variants are handled.
pub fn describe_capture_error(path: &Path, error: &CaptureError) -> ToolError {
    match error {
        CaptureError::Io(source) => ToolError::new(
            format!("The capture file {} could not be used: {source}.", path.display()),
            match source.kind() {
                std::io::ErrorKind::NotFound => {
                    "Check the path. Record a capture with telemetry_capture_record, or write a sample with telemetry_capture_write_sample.".to_owned()
                }
                std::io::ErrorKind::PermissionDenied => {
                    "Choose a path this user may read and write.".to_owned()
                }
                _ => "Check the path and the disk, then try once more.".to_owned(),
            },
        ),
        CaptureError::Decode { index, source } => ToolError::new(
            format!(
                "{} is not a capture this SDK release can read: the frame at index {index} does not decode ({source}).",
                path.display()
            ),
            "The file is cut short, is not a capture file, or was recorded with other schemas. Frames before that index may be fine; record the capture again.",
        ),
    }
}

/// Reads a capture file for a tool: on a thread for blocking work, so that a slow disk
/// does not hold up the server's other calls.
pub async fn read_capture(path: &Path) -> Result<Vec<TelemetryStreamResponse>, ToolError> {
    let owned = path.to_path_buf();
    match tokio::task::spawn_blocking(move || read_capture_now(&owned)).await {
        Ok(read) => read,
        Err(_) => Err(ToolError::new(
            format!(
                "Reading the capture file {} stopped unexpectedly.",
                path.display()
            ),
            "Try once more. If it happens again, this is a bug in sc-blackbox-mcp.",
        )),
    }
}

/// Reads a capture file with the SDK's reader.
///
/// Only a regular file is opened: a pipe or a device never ends, or never answers. No more
/// than [`MAX_CAPTURE_BYTES`] are read, whatever the file's size is said to be, and a file
/// with more than [`MAX_CAPTURE_FRAMES`] is refused before a frame of it is decoded.
pub fn read_capture_now(path: &Path) -> Result<Vec<TelemetryStreamResponse>, ToolError> {
    read_at_most(path, MAX_CAPTURE_BYTES)
}

fn read_at_most(path: &Path, most: u64) -> Result<Vec<TelemetryStreamResponse>, ToolError> {
    let io = |error| describe_capture_error(path, &CaptureError::Io(error));
    // Asked before the file is opened: opening a pipe waits for its other end.
    if !std::fs::metadata(path).map_err(io)?.is_file() {
        return Err(not_a_regular_file(path));
    }
    let file = File::open(path).map_err(io)?;
    // And asked of the open file, in case the path leads elsewhere by now.
    if !file.metadata().map_err(io)?.is_file() {
        return Err(not_a_regular_file(path));
    }
    let mut bytes = Vec::new();
    file.take(most + 1).read_to_end(&mut bytes).map_err(io)?;
    if bytes.len() as u64 > most {
        return Err(ToolError::new(
            format!(
                "{} is larger than {} MiB, the most this server reads from a capture.",
                path.display(),
                most / (1024 * 1024)
            ),
            "Record a shorter capture.",
        ));
    }
    if holds_more_frames_than(MAX_CAPTURE_FRAMES, &bytes) {
        return Err(ToolError::new(
            format!(
                "{} holds more than {MAX_CAPTURE_FRAMES} frames, the most this server reads from a capture.",
                path.display()
            ),
            "Check that the path is the right one: a file filled with zeros reads as empty frames, one for each byte. If it is a capture, record a shorter one.",
        ));
    }
    capture::read(&mut bytes.as_slice()).map_err(|error| describe_capture_error(path, &error))
}

/// Whether these bytes of a capture file hold more than `most` frames. Only the length in
/// front of each frame is read. A damaged length ends the count: the SDK's reader stops
/// there too, and says at which frame.
fn holds_more_frames_than(most: usize, mut bytes: &[u8]) -> bool {
    let mut frames = 0;
    while !bytes.is_empty() && frames <= most {
        let Ok(length) = prost::decode_length_delimiter(&mut bytes) else {
            break;
        };
        let Some(rest) = bytes.get(length..) else {
            break;
        };
        bytes = rest;
        frames += 1;
    }
    frames > most
}

fn not_a_regular_file(path: &Path) -> ToolError {
    ToolError::new(
        format!(
            "{} is not a regular file, so it was not opened.",
            path.display()
        ),
        "Give the path of a capture file: one that telemetry_capture_record or telemetry_capture_write_sample wrote, or the SDK's capture functions.",
    )
}

/// What a refusal of a path in the game's folder says next.
const OUTSIDE_THE_GAME_FOLDER: &str = "Write captures into the app's own folder, for example <project>/captures/flight.bin, never into the game's folder.";

/// The folder of a Star Citizen installation that holds `path`, if any: an ancestor with a
/// `Bin64` folder or a `Data.p4k` file. A capture is never written there.
fn game_folder_holding(path: &Path) -> Option<PathBuf> {
    path.ancestors().skip(1).find_map(|folder| {
        let looks_like_game = folder.join("Bin64").is_dir()
            || folder.join("Data.p4k").is_file()
            || folder.join("data.p4k").is_file();
        looks_like_game.then(|| folder.to_path_buf())
    })
}

/// Checks a path that a capture is about to be written to. Its name must end in `.bin`
/// ([`check_capture_name`]), it must not be inside the game's folder, also not through a
/// link, its folder must exist, and with `overwrite` an existing file is replaced only when it is empty or
/// [`is_a_capture`], so a mistaken path does not replace another file of the player.
fn check_write_target(path: &Path, overwrite: bool) -> Result<(), ToolError> {
    check_capture_name(path)?;
    if let Some(folder) = game_folder_holding(path) {
        return Err(ToolError::new(
            format!(
                "{} is inside the game's folder {}. Nothing was written.",
                path.display(),
                folder.display()
            ),
            OUTSIDE_THE_GAME_FOLDER,
        ));
    }
    if let Some(parent) = path.parent() {
        if !parent.is_dir() {
            return Err(ToolError::new(
                format!("The folder {} does not exist.", parent.display()),
                "Create the folder first, or choose a path in a folder that exists.",
            ));
        }
        // The path as written says nothing of a link on the way. The folder it really leads
        // to is used for this question only: Windows writes it in a form of its own.
        let through_a_link = parent
            .canonicalize()
            .is_ok_and(|folder| game_folder_holding(&folder.join("flight.bin")).is_some());
        if through_a_link {
            return Err(ToolError::new(
                format!(
                    "{} is inside the game's folder: a link in the path leads there. Nothing was written.",
                    path.display()
                ),
                OUTSIDE_THE_GAME_FOLDER,
            ));
        }
    }
    if !overwrite {
        return Ok(());
    }
    let Ok(metadata) = std::fs::symlink_metadata(path) else {
        return Ok(());
    };
    if !metadata.file_type().is_file() {
        return Err(not_a_regular_file(path));
    }
    if metadata.len() == 0 || is_a_capture(path) {
        return Ok(());
    }
    Err(ToolError::new(
        format!(
            "{} exists and is not a capture, so it was not replaced. Nothing was written.",
            path.display()
        ),
        "overwrite replaces only an earlier capture. Choose a new path for this one.",
    ))
}

/// Whether the file at `path` is an earlier capture: it reads as one, and at least one
/// frame has something in it. Zeros, and the records of another program whose parts the
/// schemas do not know, read as frames with nothing in them.
fn is_a_capture(path: &Path) -> bool {
    let nothing = TelemetryStreamResponse::default();
    read_at_most(path, MAX_CAPTURE_BYTES)
        .is_ok_and(|frames| frames.iter().any(|frame| *frame != nothing))
}

/// Makes the file for a new capture, where nothing is yet. It is made at once, without
/// following a link ([`files::create_new`]), and written through the handle returned.
fn create(path: &Path) -> Result<File, ToolError> {
    check_write_target(path, false)?;
    files::create_new(path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            ToolError::new(
                format!("{} exists already. Nothing was written.", path.display()),
                "Choose another path, or call again with overwrite set to true.",
            )
        } else {
            describe_capture_error(path, &CaptureError::Io(error))
        }
    })
}

/// Ends the writing of the new capture that [`create`] made at `path`, and returns its
/// file. `written` is how the writing went so far. When it failed, now or before, for
/// example on a full disk, the unfinished file is removed: it would not read as a capture,
/// and it would stand in the way of the next try.
fn finish(
    path: &Path,
    out: BufWriter<File>,
    written: std::io::Result<()>,
) -> Result<File, ToolError> {
    let (error, out) = match written {
        Ok(()) => match out.into_inner() {
            Ok(file) => return Ok(file),
            Err(error) => error.into_parts(),
        },
        Err(error) => (error, out),
    };
    // Taken out of the writer, so that nothing more is written.
    let (file, _) = out.into_parts();
    let mut failed = describe_capture_error(path, &CaptureError::Io(error));
    failed
        .error
        .push_str(if files::remove_if_still_ours(path, file) {
            " The unfinished file was removed."
        } else {
            " An unfinished file may still be there."
        });
    Err(failed)
}

/// Writes `frames` as a capture in place of the file at `path`, after the checks of
/// `overwrite`. The frames go into a new file beside it, which is renamed over it at the
/// end ([`files::replace`]): a link put at the path is replaced, never followed. Returns
/// the size of the new file.
fn replace(path: &Path, frames: &[TelemetryStreamResponse]) -> Result<u64, ToolError> {
    check_write_target(path, true)?;
    files::replace(path, |file| {
        let mut out = BufWriter::new(file);
        capture::write(&mut out, frames)?;
        out.flush()
    })
    .map_err(|error| describe_capture_error(path, &CaptureError::Io(error)))
}

fn file_size(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |metadata| metadata.len())
}

fn no_frame_within(duration: Duration) -> ToolError {
    ToolError::new(
        format!(
            "No frame arrived within {} milliseconds, so no file was written.",
            duration.as_millis()
        ),
        "Call telemetry_status. A game outside a session may send few frames; a fake game may have none (telemetry_mock_status).",
    )
}

async fn record_tool(state: Arc<Telemetry>, args: Args) -> ToolResult {
    let connection = state.require_connection()?;
    let path = check_capture_path(&args.required_str("path")?)?;
    check_capture_name(&path)?;
    let overwrite = args.flag("overwrite", false)?;
    let frames_wanted = args.u64_in("frames", MAX_RECORD_FRAMES, 1, MAX_RECORD_FRAMES)?;
    let duration = Duration::from_millis(args.u64_in("duration_ms", 5000, 100, MAX_RECORD_MS)?);
    let link = live_link(&connection)?;
    let target = connection.target;
    // Asked now: the stream opened below sends the frames that the fake game has now.
    let made_up = state.mock().is_some_and(|mock| mock.frames_are_made_up());

    if overwrite {
        // Before the time counts: this reads the old file.
        check_write_target(&path, true)?;
    }

    // A stream of its own, with the generated client: every frame of it is written. (The
    // SDK's frame channel keeps only the newest frame, so it would skip some.) The time
    // asked for counts from here: a game that hangs does not even say that the stream is
    // open.
    let started = Instant::now();
    let mut client = service_client(&link);
    let opening = client.telemetry_stream(TelemetryStreamRequest {});
    let mut stream = match tokio::time::timeout(duration, opening).await {
        Ok(Ok(opened)) => opened.into_inner(),
        Ok(Err(status)) => {
            return Err(rpc_error(
                "Opening a stream to record",
                &status,
                target,
                &state.env.redactor,
            ))
        }
        Err(_) => return Err(no_frame_within(duration)),
    };

    // Without overwrite the file is made now, and each frame is written into it as it
    // arrives, with the SDK's write_frame. With overwrite the frames are kept, and a new
    // file replaces the old one at the end, so a failed recording keeps the old file.
    let mut writer = if overwrite {
        None
    } else {
        Some(BufWriter::new(create(&path)?))
    };
    let mut kept: Vec<TelemetryStreamResponse> = Vec::new();
    let mut writing = Ok(());
    let mut written: u64 = 0;
    let mut first_sequence = None;
    let mut last_sequence = None;
    let mut ended = "the time was over";
    let mut stream_error = None;
    while written < frames_wanted {
        let Some(left) = duration.checked_sub(started.elapsed()) else {
            break;
        };
        match tokio::time::timeout(left, stream.message()).await {
            Err(_) => break,
            Ok(Ok(Some(frame))) => {
                if let Some(sequence) = frames::sequence(&frame) {
                    first_sequence.get_or_insert(sequence);
                    last_sequence = Some(sequence);
                }
                match writer.as_mut() {
                    Some(writer) => writing = capture::write_frame(writer, &frame),
                    None => kept.push(frame),
                }
                if writing.is_err() {
                    break;
                }
                written += 1;
                if written == frames_wanted {
                    ended = "the number of frames asked for was reached";
                }
            }
            Ok(Ok(None)) => {
                ended = "the service ended the stream";
                break;
            }
            Ok(Err(status)) => {
                ended = "the stream failed";
                stream_error = Some(rpc_error(
                    "The stream",
                    &status,
                    target,
                    &state.env.redactor,
                ));
                break;
            }
        }
    }
    drop(stream);
    let bytes = match writer {
        Some(writer) => {
            let file = finish(&path, writer, writing)?;
            if written == 0 {
                // Leave no empty file behind: the one made above, and nothing else.
                files::remove_if_still_ours(&path, file);
                0
            } else {
                file.metadata().map_or(0, |metadata| metadata.len())
            }
        }
        None if written > 0 => replace(&path, &kept)?,
        None => 0,
    };
    if written == 0 {
        return Err(stream_error.unwrap_or_else(|| no_frame_within(duration)));
    }

    let mut out = Map::new();
    out.insert("path".into(), json!(path.display().to_string()));
    out.insert("frames".into(), json!(written));
    out.insert("bytes".into(), json!(bytes));
    out.insert("recorded_from".into(), json!(target.as_str()));
    out.insert(
        "seconds".into(),
        json!((started.elapsed().as_millis() as f64 / 100.0).round() / 10.0),
    );
    out.insert("stopped_because".into(), json!(ended));
    if let (Some(first), Some(last)) = (first_sequence, last_sequence) {
        out.insert("sequences".into(), json!([first, last]));
    }
    if let Some(error) = stream_error {
        out.insert("stream_error".into(), json!(error.error));
    }
    out.insert(
        "privacy".into(),
        json!(match target {
            Target::Game => CAPTURE_PRIVACY.to_owned(),
            Target::Mock if made_up => "Recorded from the fake game: made-up data. A capture of a real game would hold the player's own data and must stay on this PC.".to_owned(),
            Target::Mock => format!("Recorded from the fake game, which sent frames it was given. {REPLAY_PRIVACY}"),
        }),
    );
    out.insert(
        "next".into(),
        json!("Look into it with telemetry_capture_inspect. Replay it with telemetry_mock_start and capture_path. The format keeps no timing: a replay sends the frames at the fake game's interval."),
    );
    Ok(Reply::Json(Value::Object(out)))
}

fn event_name(number: i32) -> String {
    GameEventType::try_from(number)
        .map_or_else(|_| number.to_string(), |kind| kind.as_str_name().to_owned())
}

/// What the SDK's latch holds for a contract: its revision, and whether the details of
/// that revision have arrived.
fn contract_summary(tracked: &TrackedContract, redactor: &Redactor) -> Value {
    json!({
        "revision": tracked.revision,
        "details_pending": tracked.pending(),
        // Text from a file: scrubbed first, cut afterwards.
        "title": tracked
            .details
            .as_ref()
            .map(|details| redactor.scrub_then_clip(&details.title, 80)),
    })
}

async fn inspect_tool(state: Arc<Telemetry>, args: Args) -> ToolResult {
    let path = check_capture_path(&args.required_str("path")?)?;
    let bytes = file_size(&path);
    let captured = read_capture(&path).await?;

    let names = frames::section_names();
    let mut sections: Vec<(&str, usize)> = names.iter().map(|name| (name.as_str(), 0)).collect();
    let mut sequences: (Option<u64>, Option<u64>) = (None, None);
    let mut game_times: (Option<i64>, Option<i64>) = (None, None);
    let mut repeated = 0u64;
    let mut gaps = 0u64;
    let mut streams = 1u64;
    let mut previous: Option<u64> = None;
    let mut events: Vec<(String, usize)> = Vec::new();
    // The SDK's own folds, the ones its game task applies to a live stream.
    let mut life = LifeEvents::default();
    let mut contract = ContractLatch::default();
    let mut contract_revisions: Vec<u32> = Vec::new();
    let mut with_data = vec![false; FIELDS.len()];

    for frame in &captured {
        for present in frames::sections_present(frame) {
            if let Some(slot) = sections.iter_mut().find(|slot| slot.0 == present) {
                slot.1 += 1;
            }
        }
        if let Some(header) = &frame.header {
            sequences.0.get_or_insert(header.sequence);
            sequences.1 = Some(header.sequence);
            game_times.0.get_or_insert(header.game_time_unix_ms);
            game_times.1 = Some(header.game_time_unix_ms);
            if let Some(previous) = previous {
                // Compared before anything is added or subtracted: a damaged file may hold
                // any number.
                if header.sequence == previous {
                    repeated += 1;
                } else if header.sequence > previous {
                    gaps = gaps.saturating_add(header.sequence - previous - 1);
                } else {
                    // The sequence starts again: another stream begins here (two
                    // recordings in one file, or the game was started again). The SDK's
                    // game task forgets the kept contract when a session ends, so that the
                    // details of one session are never shown for the next. The same here.
                    streams += 1;
                    contract.clear();
                }
            }
            previous = Some(header.sequence);
        }
        if let Some(frame_events) = &frame.events {
            for event in &frame_events.events {
                let name = event_name(event.r#type);
                match events.iter_mut().find(|(known, _)| *known == name) {
                    Some((_, count)) => *count += 1,
                    None => events.push((name, 1)),
                }
            }
        }
        life.absorb(frame);
        if contract.absorb(frame) {
            if let Some(tracked) = contract.current() {
                if contract_revisions.last() != Some(&tracked.revision) {
                    contract_revisions.push(tracked.revision);
                }
            }
        }
        for (seen, def) in with_data.iter_mut().zip(FIELDS) {
            if !*seen && def.read(frame).is_some() {
                *seen = true;
            }
        }
    }

    let mut section_counts = Map::new();
    for (name, count) in &sections {
        section_counts.insert((*name).to_owned(), json!(count));
    }
    let mut event_counts = Map::new();
    for (name, count) in &events {
        event_counts.insert(name.clone(), json!(count));
    }
    let fields_with_data = with_data.iter().filter(|seen| **seen).count();
    let mut out = Map::new();
    out.insert("path".into(), json!(path.display().to_string()));
    out.insert("frames".into(), json!(captured.len()));
    out.insert("bytes".into(), json!(bytes));
    out.insert(
        "frames_with_each_section".into(),
        Value::Object(section_counts),
    );
    if let (Some(first), Some(last)) = sequences {
        out.insert("sequences".into(), json!([first, last]));
        out.insert("repeated_frames".into(), json!(repeated));
        out.insert("frames_missing_by_sequence".into(), json!(gaps));
        out.insert("streams".into(), json!(streams));
    }
    if let (Some(first), Some(last)) = game_times {
        out.insert("game_time_unix_ms".into(), json!([first, last]));
        out.insert(
            "game_seconds_covered".into(),
            json!((last as f64 - first as f64) / 1000.0),
        );
    }
    out.insert("events".into(), Value::Object(event_counts));
    out.insert(
        "life_events".into(),
        json!({
            "count": life.seq,
            "last": match life.last {
                None => Value::Null,
                Some(LifeEvent::Died) => json!("died"),
                Some(LifeEvent::Revived) => json!("revived"),
            },
        }),
    );
    out.insert("contract_revisions".into(), json!(contract_revisions));
    out.insert(
        "contract_at_end".into(),
        contract.current().map_or(Value::Null, |tracked| {
            contract_summary(tracked, &state.env.redactor)
        }),
    );
    out.insert(
        "catalog_fields_with_data".into(),
        json!(format!("{fields_with_data} of {}", FIELDS.len())),
    );
    if captured.len() >= 2 {
        if let (Some(first), Some(last)) = (
            sample_frame_heart_rate(&captured[0]),
            sample_frame_heart_rate(&captured[captured.len() - 1]),
        ) {
            out.insert("heart_rate_first_and_last".into(), json!([first, last]));
        }
    }
    out.insert("privacy".into(), json!(FILE_PRIVACY));
    out.insert(
        "next".into(),
        json!("Read one frame with telemetry_capture_frame. Replay the file with telemetry_mock_start and capture_path."),
    );
    Ok(Reply::Json(Value::Object(out)))
}

/// What an answer with data read from a capture file says: the file keeps no word of
/// where it was recorded.
const FILE_PRIVACY: &str = "If this file was recorded from a real game, it holds the player's own data and must stay on this PC.";

async fn frame_tool(_state: Arc<Telemetry>, args: Args) -> ToolResult {
    let path = check_capture_path(&args.required_str("path")?)?;
    let index = args.u64("index")?.unwrap_or(0) as usize;
    let sections = args.str_list("sections")?.unwrap_or_default();
    let captured = read_capture(&path).await?;
    let Some(frame) = captured.get(index) else {
        return Err(ToolError::new(
            format!(
                "The capture has {} frames, so there is no frame at index {index}.",
                captured.len()
            ),
            if captured.is_empty() {
                "The file holds no frames. Record it again.".to_owned()
            } else {
                format!("Use an index from 0 to {}.", captured.len() - 1)
            },
        ));
    };
    let shown = frames::select(frame, &sections)?;
    Ok(Reply::Json(json!({
        "path": path.display().to_string(),
        "index": index,
        "of": captured.len(),
        "sequence": frames::sequence(frame),
        "sections_present": frames::sections_present(frame),
        "frame": shown,
        "reading": READING,
        "privacy": FILE_PRIVACY,
    })))
}

async fn write_sample_tool(_state: Arc<Telemetry>, args: Args) -> ToolResult {
    let path = check_capture_path(&args.required_str("path")?)?;
    check_capture_name(&path)?;
    let overwrite = args.flag("overwrite", false)?;
    let source = args.str("source")?.unwrap_or_else(|| "flight".to_owned());
    let (sample, from) = if source == "sdk_sample" {
        let count = args.u64_in("frames", 10, 1, 5000)? as usize;
        (
            sample_frames(count),
            format!("the SDK's sample_frames({count})"),
        )
    } else {
        let all = match scenario::frames(&source, 1) {
            Some(Ok(all)) => all,
            _ => {
                return Err(ToolError::new(
                    format!("There is no sample source \"{}\".", clip(&source, 40)),
                    format!("Use one of: {}, sdk_sample.", scenario::names().join(", ")),
                ))
            }
        };
        let count = args.u64_in("frames", all.len() as u64, 1, all.len() as u64)? as usize;
        (
            all.into_iter().take(count).collect::<Vec<_>>(),
            format!("the made-up scenario \"{source}\""),
        )
    };

    let bytes = if overwrite {
        replace(&path, &sample)?
    } else {
        // The SDK's write, into a file made just now, through its handle.
        let mut out = BufWriter::new(create(&path)?);
        let written = capture::write(&mut out, &sample);
        let file = finish(&path, out, written)?;
        file.metadata().map_or(0, |metadata| metadata.len())
    };
    let mut out = Map::new();
    out.insert("path".into(), json!(path.display().to_string()));
    out.insert("frames".into(), json!(sample.len()));
    out.insert("bytes".into(), json!(bytes));
    out.insert("from".into(), json!(from));
    if let (Some(first), Some(last)) = (
        sample.first().and_then(sample_frame_heart_rate),
        sample.last().and_then(sample_frame_heart_rate),
    ) {
        out.insert("heart_rate_first_and_last".into(), json!([first, last]));
    }
    out.insert(
        "note".into(),
        json!("Made-up data, safe to keep in a repository as a test fixture."),
    );
    out.insert(
        "next".into(),
        json!("Replay it with telemetry_mock_start and capture_path, or read it in your own tests with the SDK's capture::read_file."),
    );
    Ok(Reply::Json(Value::Object(out)))
}

/// The capture tools.
pub fn tools(state: Arc<Telemetry>) -> Vec<ToolDef> {
    let path_arg = |what: &str| {
        ArgSpec::string(
            "path",
            format!("The absolute path of the capture file {what}, in a folder on this computer."),
        )
        .required()
    };
    let written_path = || {
        ArgSpec::string(
            "path",
            "The absolute path of the capture file to write, in a folder on this computer. The file's name ends in .bin and does not start with a dot, for example /home/me/project/captures/flight.bin.",
        )
        .required()
    };
    vec![
        {
            let state = state.clone();
            ToolDef::new(
                "telemetry_capture_record",
                "Record the stream into a capture file",
                "Use this to keep a stretch of telemetry as a file that the fake game can replay \
                 later, so that a test repeats exactly. Opens a stream of its own on the open \
                 connection and writes every frame, in the SDK's capture format, to the path you \
                 give and nowhere else, never inside the game's folder. Stops after the frames \
                 or the time asked for, whichever comes first. A capture of a real game holds the \
                 player's own data and stays on this PC. Needs telemetry_connect first.",
                move |args| record_tool(state.clone(), args),
            )
            .arg(written_path())
            .arg(ArgSpec::integer(
                "frames",
                "Stop after this many frames, from 1 to 20000. Default: no limit but the time.",
            ))
            .arg(ArgSpec::integer(
                "duration_ms",
                "Stop after this many milliseconds, from 100 to 30000. Default 5000.",
            ))
            .arg(ArgSpec::boolean(
                "overwrite",
                "true: replace an existing file, if it is empty or an earlier capture; any other file is refused. Default false: an existing file is refused.",
            ))
        },
        {
            let state = state.clone();
            ToolDef::new(
                "telemetry_capture_inspect",
                "Summarize a capture file",
                "Use this to see what a capture file holds before replaying it: how many frames \
                 and streams, which parts they carry, the sequence and game-time range, the \
                 events, life events and contract revisions in it, and how many catalog fields \
                 have data. \
                 Also tells when a file is not a readable capture, and at which frame it breaks.",
                move |args| inspect_tool(state.clone(), args),
            )
            .arg(path_arg("to read"))
            .read_only()
        },
        {
            let state = state.clone();
            ToolDef::new(
                "telemetry_capture_frame",
                "Read one frame of a capture file",
                "Use this to look at a single frame of a capture file as JSON, in the same shape \
                 as telemetry_frame. Pass sections to get only the parts you need.",
                move |args| frame_tool(state.clone(), args),
            )
            .arg(path_arg("to read"))
            .arg(ArgSpec::integer(
                "index",
                "Which frame, counted from 0. Default 0.",
            ))
            .arg(ArgSpec::string_list(
                "sections",
                "The parts to return: top-level names (header, vehicle, weapons, events, actor, force_feedback, turret, game) or dotted paths such as \"actor.vitals\". Leave out for the whole frame.",
            ))
            .read_only()
        },
        {
            let state = state.clone();
            let mut sources = scenario::names();
            sources.push("sdk_sample");
            ToolDef::new(
                "telemetry_capture_write_sample",
                "Write a made-up capture file",
                "Use this to get a capture file without a game, for example as a fixture for a \
                 project's own tests. Writes made-up frames in the SDK's capture format: one of \
                 this server's scenarios, or the SDK's own sample frames. Never inside the \
                 game's folder.",
                move |args| write_sample_tool(state.clone(), args),
            )
            .arg(written_path())
            .arg(ArgSpec::integer(
                "frames",
                "How many frames. For a scenario: at most its length, default all of it. For sdk_sample: from 1 to 5000, default 10.",
            ))
            .arg(
                ArgSpec::string(
                    "source",
                    "Which frames: \"flight\" (default), \"on_foot\" or \"all_readings\" (every reading of the schemas has data), this server's made-up scenarios, or \"sdk_sample\", the SDK's sample frames that carry only a heart rate.",
                )
                .choices(&sources),
            )
            .arg(ArgSpec::boolean(
                "overwrite",
                "true: replace an existing file, if it is empty or an earlier capture; any other file is refused. Default false: an existing file is refused.",
            ))
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_capture_is_never_written_into_the_game_folder() {
        let root = std::env::temp_dir().join(format!("sc-blackbox-game-{}", std::process::id()));
        let profile = root.join("LIVE/USER/Client/0/Profiles/default");
        std::fs::create_dir_all(&profile).expect("folders");
        std::fs::create_dir_all(root.join("LIVE/Bin64")).expect("Bin64");
        let attributes = profile.join("attributes.xml");
        std::fs::write(&attributes, b"<Attributes/>").expect("profile file");
        let empty = profile.join("empty.bin");
        std::fs::write(&empty, b"").expect("an empty file");

        let new = root.join("LIVE/flight.bin");
        for error in [
            create(&new).expect_err("a new file inside the game folder"),
            check_write_target(&empty, true).expect_err("an empty file inside the game folder"),
        ] {
            assert!(
                error.error.contains("inside the game's folder"),
                "{}",
                error.error
            );
        }
        // A file of the game is not even a name a capture is written to.
        let error = check_write_target(&attributes, true).expect_err("not a .bin file");
        assert!(error.error.contains("ends in .bin"), "{}", error.error);

        assert_eq!(
            std::fs::read(&attributes).expect("still there"),
            b"<Attributes/>"
        );
        assert!(!new.exists());
        std::fs::remove_dir_all(&root).expect("clean up");
    }

    #[test]
    fn overwrite_replaces_only_an_empty_file_or_a_capture() {
        let root =
            std::env::temp_dir().join(format!("sc-blackbox-overwrite-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("folder");
        let frames = sample_frames(3);
        let notes = root.join("notes.bin");
        std::fs::write(&notes, b"my own notes").expect("notes");
        let error = replace(&notes, &frames).expect_err("not a capture");
        assert!(error.error.contains("is not a capture"), "{}", error.error);
        assert_eq!(std::fs::read(&notes).expect("kept"), b"my own notes");
        // Two files that the SDK's reader takes, as frames with nothing in them: records of
        // another program, with a part (field 15, a text) that the schemas do not have, and
        // zeros.
        let mut scores = Vec::new();
        for _ in 0..2 {
            scores.extend_from_slice(b"\x14\x7a\x12my own high scores");
        }
        for (name, content) in [("scores.bin", scores), ("zeros.bin", vec![0; 4096])] {
            let other = root.join(name);
            std::fs::write(&other, &content).expect("written");
            capture::read_file(&other).expect("it reads as frames");
            let error = replace(&other, &frames).expect_err(name);
            assert!(error.error.contains("is not a capture"), "{}", error.error);
            assert_eq!(std::fs::read(&other).expect("kept"), content, "{name}");
        }
        let empty = root.join("empty.bin");
        std::fs::write(&empty, b"").expect("empty");
        replace(&empty, &frames).expect("an empty file may be replaced");
        assert_eq!(read_capture_now(&empty).expect("a capture now"), frames);
        let earlier = root.join("earlier.bin");
        capture::write_file(&earlier, &sample_frames(2)).expect("write a capture");
        let bytes = replace(&earlier, &frames).expect("an earlier capture may be replaced");
        assert_eq!(bytes, file_size(&earlier));
        assert_eq!(read_capture_now(&earlier).expect("the new capture"), frames);
        std::fs::remove_dir_all(&root).expect("clean up");
    }

    #[test]
    fn a_capture_is_written_only_as_a_bin_file() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        for name in [
            "flight.bin",
            "FLIGHT.BIN",
            "flight.Bin",
            "2026-12-19 flight.bin",
        ] {
            check_capture_name(&folder.path().join(name)).expect(name);
        }
        for name in [
            "notes.txt",
            "flight.bin.sh",
            "Makefile",
            "flight",
            ".bin",
            ".hidden.bin",
            ".bashrc",
            "notes.txt:stream.bin",
        ] {
            let path = folder.path().join(name);
            let error = check_capture_name(&path).expect_err(name);
            assert!(
                error
                    .error
                    .contains("the name of a capture file ends in .bin, does not start with a dot and holds no colon. Nothing was written."),
                "{name}: {}",
                error.error
            );
            assert!(
                error.next.contains("<project>/captures/flight.bin"),
                "{}",
                error.next
            );
            let error = create(&path).expect_err(name);
            assert!(error.error.contains("ends in .bin"), "{}", error.error);
            assert!(!path.exists(), "{name} was not made");
        }
    }

    #[test]
    fn a_path_on_another_computer_is_refused_before_anything_looks_at_it() {
        for text in [
            r"\\host\share\flight.bin",
            "//host/share/flight.bin",
            r"\\?\UNC\host\share\flight.bin",
            r"\\.\pipe\flight.bin",
            r"\\?\C:\captures\flight.bin",
            r" \\host\share\flight.bin",
        ] {
            let error = check_capture_path(text).expect_err(text);
            assert!(
                error
                    .error
                    .contains("starts with two slashes or backslashes, so it names a folder on another computer or a Windows device path."),
                "{text}: {}",
                error.error
            );
            assert!(
                error.error.contains("did not look at that path"),
                "{}",
                error.error
            );
            assert!(
                error.next.contains("a folder on this computer"),
                "{}",
                error.next
            );
        }
        // The text decides, before anything looks at the place. This is a folder of this
        // computer: had anything looked at it, the answer would be that it is a folder.
        let folder = tempfile::tempdir().expect("a temporary folder");
        #[cfg(windows)]
        let text = format!(r"\\?\{}", folder.path().display());
        #[cfg(not(windows))]
        let text = format!("/{}", folder.path().display());
        let error = check_capture_path(&text).expect_err("two slashes in front");
        assert!(
            error.error.contains("starts with two slashes"),
            "{}",
            error.error
        );
        // Written as usual, it is a folder of this computer.
        let error = check_capture_path(&folder.path().display().to_string()).expect_err("a folder");
        assert!(
            error.error.ends_with("is a folder, not a file."),
            "{}",
            error.error
        );
    }

    #[test]
    fn a_relative_path_is_refused_with_an_example() {
        let error = check_capture_path("captures/flight.bin").expect_err("relative");
        assert!(error.error.contains("not absolute"), "{error:?}");
    }

    #[test]
    fn both_capture_errors_say_what_to_do() {
        let path = Path::new("/nowhere/flight.bin");
        let missing = describe_capture_error(
            path,
            &CaptureError::Io(std::io::Error::from(std::io::ErrorKind::NotFound)),
        );
        assert!(
            missing.next.contains("telemetry_capture_record"),
            "{missing:?}"
        );

        let broken = capture::read(&mut &[0x05u8, 0xff, 0xff][..]).expect_err("a cut record");
        let described = describe_capture_error(path, &broken);
        assert!(!described.next.is_empty());
    }

    /// Runs a read on a thread of its own, so that a read that never ends fails the test
    /// and does not hold it.
    #[cfg(unix)]
    fn read_within_five_seconds(path: PathBuf) -> Result<Vec<TelemetryStreamResponse>, ToolError> {
        let (done, result) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = done.send(read_capture_now(&path));
        });
        result
            .recv_timeout(Duration::from_secs(5))
            .expect("the read did not end: it waits for a file that never ends or never answers")
    }

    #[cfg(unix)]
    #[test]
    fn only_a_regular_file_is_opened_as_a_capture() {
        let folder = tempfile::tempdir().expect("a temporary folder");

        // A pipe nobody writes to: opening it would wait for ever.
        let pipe = folder.path().join("pipe.bin");
        let made = std::process::Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .expect("mkfifo runs");
        assert!(made.success());
        let error = read_within_five_seconds(pipe.clone()).expect_err("a pipe");
        assert!(error.error.contains("is not a regular file"), "{error:?}");
        assert!(error.error.contains("was not opened"), "{error:?}");
        assert!(error.next.contains("telemetry_capture_record"), "{error:?}");

        // A device that never ends, whose size reads as 0.
        let error = read_within_five_seconds(PathBuf::from("/dev/zero")).expect_err("a device");
        assert!(
            error.error.contains("/dev/zero is not a regular file"),
            "{error:?}"
        );

        // A link to one of them is no better.
        let link = folder.path().join("link.bin");
        std::os::unix::fs::symlink("/dev/zero", &link).expect("a link");
        let error = read_within_five_seconds(link).expect_err("a link to a device");
        assert!(error.error.contains("is not a regular file"), "{error:?}");

        // A folder.
        let error = read_within_five_seconds(folder.path().to_path_buf()).expect_err("a folder");
        assert!(error.error.contains("is not a regular file"), "{error:?}");
    }

    #[test]
    fn no_more_than_the_limit_is_read_whatever_the_size() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let path = folder.path().join("three.bin");
        capture::write_file(&path, &sample_frames(3)).expect("written");
        let bytes = file_size(&path);
        assert_eq!(read_at_most(&path, bytes).expect("it fits").len(), 3);
        let error = read_at_most(&path, bytes - 1).expect_err("one byte too many");
        assert!(error.error.contains("is larger than"), "{error:?}");
        assert_eq!(error.next, "Record a shorter capture.");
        assert_eq!(read_capture_now(&path).expect("read").len(), 3);
    }

    #[test]
    fn a_new_capture_that_cannot_be_written_in_full_is_removed() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let path = folder.path().join("flight.bin");
        // One frame fails when the writer is emptied at the end, a thousand before that.
        for count in [1, 1000] {
            create(&path).expect("made");
            // Open for reading only, so that the system refuses every write.
            let mut out = BufWriter::new(File::open(&path).expect("opened"));
            let written = capture::write(&mut out, &sample_frames(count));
            assert_eq!(written.is_err(), count == 1000);
            let error = finish(&path, out, written).expect_err("nothing can be written");
            assert!(
                error.error.contains("flight.bin could not be used: "),
                "{error:?}"
            );
            assert!(
                error.error.ends_with(" The unfinished file was removed."),
                "{error:?}"
            );
            assert!(!path.exists(), "no part of a capture is left");
        }
    }

    #[test]
    fn a_file_of_zeros_is_refused_before_it_fills_the_memory() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let path = folder.path().join("zeros.bin");
        std::fs::write(&path, vec![0; MAX_CAPTURE_FRAMES + 1]).expect("written");
        let error = read_capture_now(&path).expect_err("one frame too many");
        assert!(
            error
                .error
                .contains("zeros.bin holds more than 200000 frames"),
            "{error:?}"
        );
        assert!(error.next.contains("filled with zeros"), "{error:?}");
    }

    #[test]
    fn frames_are_counted_by_their_lengths_alone() {
        let mut bytes = Vec::new();
        capture::write(&mut bytes, &sample_frames(3)).expect("written");
        assert!(holds_more_frames_than(2, &bytes));
        assert!(!holds_more_frames_than(3, &bytes));
        assert!(!holds_more_frames_than(0, &[]));
        // A cut frame, and a length that never ends: the count stops, and the SDK's reader
        // says what is wrong.
        assert!(!holds_more_frames_than(2, &bytes[..bytes.len() - 1]));
        assert!(!holds_more_frames_than(0, &[0xff; 20]));
        assert!(!holds_more_frames_than(0, &[0x05, 0x01]));
    }
}
