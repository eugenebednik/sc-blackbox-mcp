// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The confirmation window for an action sent to a real game.
//!
//! CIG's licence (section 4) says: "The player controls each action. [...] Send only
//! documented commands that the player deliberately initiates". An assistant is not the
//! player. So before this server sends an action to a real game, the person at the computer
//! must press the confirm button in a window that names the action:
//!
//! - one confirmation, one action: there is no "always allow", no batch, and no flag,
//!   environment variable or setting that skips the window;
//! - Cancel is the default button;
//! - no answer within [`CONFIRM_TIMEOUT`] is a cancel;
//! - the window belongs to this server's process, so the assistant cannot answer it;
//! - when no window can be shown, the action is not sent.
//!
//! [`Confirm`] is the interface and [`NativeConfirm`] the real window. The binary always
//! uses [`NativeConfirm`]. Tests implement [`Confirm`] themselves and hand it to the
//! library; nothing in the binary can select another implementation.
//!
//! # Platforms
//!
//! - **Windows**: a system-modal, topmost message box (`MessageBoxTimeoutW`, OK and Cancel,
//!   Cancel as default). This code could not be run where it was written: it is untested.
//! - **macOS**: AppleScript's `display dialog`, run through `osascript`.
//! - **Linux**: `zenity --question`. Without zenity, or without a display, the action is
//!   refused with a message that says why.

use std::time::Duration;

use crate::tool::BoxFuture;

/// How long the window waits for an answer before it counts as a cancel.
pub const CONFIRM_TIMEOUT: Duration = Duration::from_secs(20);

/// What the person is asked to confirm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmRequest {
    /// The action, as the game lists it.
    pub action_name: String,
    /// How long the action would be held, or `None` for a press.
    pub hold_ms: Option<u32>,
    /// The address of the game.
    pub address: String,
}

/// How the person answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Confirmation {
    /// The confirm button was pressed. Exactly one action may be sent.
    Confirmed,
    /// Cancel was pressed or the window was closed.
    Cancelled,
    /// Nobody answered within [`CONFIRM_TIMEOUT`].
    TimedOut,
    /// No window could be shown; the text says why and what to do.
    Unavailable(String),
}

/// Asks the person at the computer to confirm one action.
pub trait Confirm: Send + Sync {
    /// Shows the window and waits for the answer.
    fn ask(&self, request: ConfirmRequest) -> BoxFuture<Confirmation>;

    /// How the window is shown on this computer, for `doctor`. Must not show anything.
    fn describe(&self) -> String;
}

/// The title of the window.
pub const WINDOW_TITLE: &str = "sc-blackbox-mcp: send this action to your game?";

/// The label of the confirm button where the platform lets us name it.
pub const CONFIRM_BUTTON: &str = "Confirm";

/// The text of the window. It names the action, the hold and the game's address.
pub fn window_text(request: &ConfirmRequest) -> String {
    let hold = match request.hold_ms {
        Some(ms) if ms > 0 => format!("Held for {ms} milliseconds."),
        _ => "Pressed once.".to_owned(),
    };
    format!(
        "An assistant asks to send ONE action to your game:\n\n    {}\n\n{hold}\nGame at {}.\n\n\
         Confirm sends this one action, once. Cancel sends nothing.\n\
         No answer within {} seconds counts as Cancel.",
        printable(&request.action_name),
        printable(&request.address),
        CONFIRM_TIMEOUT.as_secs()
    )
}

/// Replaces everything but visible ASCII, so a name cannot hide text or break the window.
pub fn printable(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_ascii_graphic() { c } else { '?' })
        .collect()
}

/// Whether an action name is safe to show and send: visible ASCII only, at most 128
/// characters, not empty.
pub fn is_plain_action_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 128 && name.chars().all(|c| c.is_ascii_graphic())
}

/// The real window. See the module documentation for what it is on each platform.
#[derive(Debug, Default, Clone, Copy)]
pub struct NativeConfirm;

impl Confirm for NativeConfirm {
    fn ask(&self, request: ConfirmRequest) -> BoxFuture<Confirmation> {
        Box::pin(platform::ask(request))
    }

    fn describe(&self) -> String {
        platform::describe()
    }
}

/// Runs a dialog program and returns its exit code and output, or `None` when it did not
/// finish in time (it is then killed).
#[cfg(not(windows))]
async fn run_dialog(
    mut command: tokio::process::Command,
) -> Result<Option<(i32, String, String)>, String> {
    use std::process::Stdio;

    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // The dialog program has no use for the game's passphrase.
        .env_remove(crate::secrets::PASSPHRASE_ENV)
        .kill_on_drop(true);
    let child = command.spawn().map_err(|error| error.to_string())?;
    // The dialog has its own timeout; this one is the backstop.
    let limit = CONFIRM_TIMEOUT + Duration::from_secs(5);
    match tokio::time::timeout(limit, child.wait_with_output()).await {
        Err(_) => Ok(None),
        Ok(Err(error)) => Err(error.to_string()),
        Ok(Ok(output)) => Ok(Some((
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).trim().to_owned(),
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ))),
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;

    /// The AppleScript. The text and the title arrive as arguments, never as script text,
    /// so nothing in an action name can run as code.
    pub(super) fn script() -> Vec<String> {
        vec![
            "on run argv".to_owned(),
            format!(
                "set answer to display dialog (item 1 of argv) with title (item 2 of argv) \
                 buttons {{\"Cancel\", \"{CONFIRM_BUTTON}\"}} default button \"Cancel\" \
                 cancel button \"Cancel\" with icon caution giving up after {}",
                CONFIRM_TIMEOUT.as_secs()
            ),
            "if gave up of answer then return \"timeout\"".to_owned(),
            "return button returned of answer".to_owned(),
            "end run".to_owned(),
        ]
    }

    /// Reads the result of `osascript`: its exit code, standard output and standard error.
    pub(super) fn read_answer(code: i32, stdout: &str, stderr: &str) -> Confirmation {
        match (code, stdout) {
            (0, CONFIRM_BUTTON) => Confirmation::Confirmed,
            (0, "timeout") => Confirmation::TimedOut,
            // -128 is AppleScript's "User canceled".
            (_, _) if stderr.contains("-128") => Confirmation::Cancelled,
            (0, _) => Confirmation::Cancelled,
            _ => Confirmation::Unavailable(format!(
                "macOS could not show the confirmation window ({}). The server must run in \
                 your own desktop session.",
                printable_line(stderr)
            )),
        }
    }

    pub(super) async fn ask(request: ConfirmRequest) -> Confirmation {
        let mut command = tokio::process::Command::new("/usr/bin/osascript");
        for line in script() {
            command.arg("-e").arg(line);
        }
        command.arg(window_text(&request)).arg(WINDOW_TITLE);
        match run_dialog(command).await {
            Ok(Some((code, stdout, stderr))) => read_answer(code, &stdout, &stderr),
            Ok(None) => Confirmation::TimedOut,
            Err(error) => Confirmation::Unavailable(format!(
                "macOS could not start osascript to show the confirmation window: {error}."
            )),
        }
    }

    pub(super) fn describe() -> String {
        "a dialog of macOS (osascript, display dialog) with Cancel as the default button".to_owned()
    }

    fn printable_line(text: &str) -> String {
        let line = text.lines().next().unwrap_or("no message");
        crate::tool::clip(line, 160)
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use super::*;

    /// The places zenity is looked for. Never PATH: a program of that name earlier on PATH
    /// would answer the window in place of the person.
    pub(super) const ZENITY_PATHS: [&str; 2] = ["/usr/bin/zenity", "/bin/zenity"];

    /// zenity at one of [`ZENITY_PATHS`], owned by root and writable by nobody else.
    fn zenity() -> Option<std::path::PathBuf> {
        use std::os::unix::fs::MetadataExt;
        ZENITY_PATHS
            .iter()
            .map(std::path::PathBuf::from)
            .find(|candidate| {
                std::fs::metadata(candidate).is_ok_and(|metadata| {
                    metadata.is_file() && metadata.uid() == 0 && metadata.mode() & 0o022 == 0
                })
            })
    }

    /// What the person reads when the server has no desktop session. An MCP client hands a
    /// server only a few variables, so the fix is in the server's entry.
    pub(crate) const NO_DISPLAY: &str = "The server has no desktop session (DISPLAY and \
        WAYLAND_DISPLAY are not set), so no confirmation window can be shown. Your agent did not \
        hand the server your desktop session: add DISPLAY (or WAYLAND_DISPLAY and \
        XDG_RUNTIME_DIR) with the values `echo $DISPLAY $WAYLAND_DISPLAY $XDG_RUNTIME_DIR` \
        prints in your terminal to the \"env\" of the server's entry, and start the agent again.";

    /// What the person reads when the variables are set and lead to no desktop session.
    const DISPLAY_NOT_OPENED: &str = "The desktop session that DISPLAY or WAYLAND_DISPLAY \
        names could not be opened, so no confirmation window was shown. The values may be from \
        an earlier session. In the \"env\" of the server's entry, set them to what \
        `echo $DISPLAY $WAYLAND_DISPLAY $XDG_RUNTIME_DIR` prints in your terminal now, and \
        start the agent again. If they are the same already, add XAUTHORITY too, with what \
        `echo $XAUTHORITY` prints.";

    pub(crate) fn has_display() -> bool {
        names_a_display(std::env::var_os("DISPLAY"))
            || names_a_display(std::env::var_os("WAYLAND_DISPLAY"))
    }

    /// Whether a variable names a display. An empty one names none.
    pub(super) fn names_a_display(value: Option<std::ffi::OsString>) -> bool {
        value.is_some_and(|value| !value.is_empty())
    }

    /// Reads zenity's exit code and its standard error: 0 is the confirm button, 5 the
    /// timeout, anything else a cancel. But zenity also ends with 1, the code of Cancel,
    /// when it cannot open the display and shows no window. Only its message tells that
    /// apart: "cannot open display" (GTK 3) or "Failed to open display" (GTK 4).
    pub(super) fn read_answer(code: i32, stderr: &str) -> Confirmation {
        match code {
            0 => Confirmation::Confirmed,
            5 => Confirmation::TimedOut,
            _ if stderr.contains("open display") => {
                Confirmation::Unavailable(DISPLAY_NOT_OPENED.to_owned())
            }
            _ => Confirmation::Cancelled,
        }
    }

    pub(super) async fn ask(request: ConfirmRequest) -> Confirmation {
        if !has_display() {
            return Confirmation::Unavailable(NO_DISPLAY.to_owned());
        }
        let Some(zenity) = zenity() else {
            return Confirmation::Unavailable(
                "The confirmation window on Linux needs the program `zenity` in /usr/bin, owned \
                 by root, and it is not there. Install zenity with your package manager."
                    .to_owned(),
            );
        };
        let mut command = tokio::process::Command::new(zenity);
        command
            .arg("--question")
            .arg("--no-markup")
            .arg("--default-cancel")
            .arg(format!("--title={WINDOW_TITLE}"))
            .arg(format!("--text={}", window_text(&request)))
            .arg(format!("--ok-label={CONFIRM_BUTTON}"))
            .arg("--cancel-label=Cancel")
            .arg(format!("--timeout={}", CONFIRM_TIMEOUT.as_secs()));
        match run_dialog(command).await {
            Ok(Some((code, _, stderr))) => read_answer(code, &stderr),
            Ok(None) => Confirmation::TimedOut,
            Err(error) => Confirmation::Unavailable(format!(
                "zenity could not be started to show the confirmation window: {error}."
            )),
        }
    }

    pub(super) fn describe() -> String {
        match (zenity(), has_display()) {
            (Some(path), true) => format!("a zenity question window ({})", path.display()),
            (Some(_), false) => {
                "not available: there is no desktop session (DISPLAY is not set)".to_owned()
            }
            (None, _) => {
                "not available: the program `zenity` is not in /usr/bin, owned by root".to_owned()
            }
        }
    }
}

#[cfg(windows)]
mod platform {
    //! Untested: this code was written on a computer that cannot run it.
    use super::*;
    use std::{ffi::c_void, os::windows::ffi::OsStrExt};

    // `MessageBoxTimeoutW` is exported by user32.dll on every supported Windows but is in
    // no header. `raw-dylib` imports it straight from the DLL.
    #[link(name = "user32", kind = "raw-dylib")]
    extern "system" {
        fn MessageBoxTimeoutW(
            window: *mut c_void,
            text: *const u16,
            caption: *const u16,
            flags: u32,
            language_id: u16,
            milliseconds: u32,
        ) -> i32;
    }

    const MB_OKCANCEL: u32 = 0x0000_0001;
    const MB_ICONWARNING: u32 = 0x0000_0030;
    /// The second button, Cancel, is the default.
    const MB_DEFBUTTON2: u32 = 0x0000_0100;
    const MB_SYSTEMMODAL: u32 = 0x0000_1000;
    const MB_SETFOREGROUND: u32 = 0x0001_0000;
    const MB_TOPMOST: u32 = 0x0004_0000;
    const IDOK: i32 = 1;
    const TIMED_OUT: i32 = 32000;

    fn wide(text: &str) -> Vec<u16> {
        std::ffi::OsStr::new(text)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    /// Reads the message box's result: only OK confirms.
    pub(super) fn read_answer(result: i32) -> Confirmation {
        match result {
            IDOK => Confirmation::Confirmed,
            TIMED_OUT => Confirmation::TimedOut,
            0 => Confirmation::Unavailable(
                "Windows could not show the confirmation window. The server must run in your \
                 own desktop session."
                    .to_owned(),
            ),
            _ => Confirmation::Cancelled,
        }
    }

    pub(super) async fn ask(request: ConfirmRequest) -> Confirmation {
        let text = format!(
            "{}\n\nOK is the confirm button. Cancel is the default.",
            window_text(&request)
        );
        let shown = tokio::task::spawn_blocking(move || {
            let text = wide(&text);
            let caption = wide(WINDOW_TITLE);
            let flags = MB_OKCANCEL
                | MB_ICONWARNING
                | MB_DEFBUTTON2
                | MB_SYSTEMMODAL
                | MB_SETFOREGROUND
                | MB_TOPMOST;
            let milliseconds = u32::try_from(CONFIRM_TIMEOUT.as_millis()).unwrap_or(20_000);
            // SAFETY: both pointers are valid, NUL-terminated UTF-16 buffers that outlive
            // the call, and a null owner window is allowed.
            unsafe {
                MessageBoxTimeoutW(
                    std::ptr::null_mut(),
                    text.as_ptr(),
                    caption.as_ptr(),
                    flags,
                    0,
                    milliseconds,
                )
            }
        })
        .await;
        match shown {
            Ok(result) => read_answer(result),
            Err(_) => {
                Confirmation::Unavailable("The confirmation window failed to open.".to_owned())
            }
        }
    }

    pub(super) fn describe() -> String {
        "a system-modal Windows message box (OK and Cancel, Cancel as the default)".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> ConfirmRequest {
        ConfirmRequest {
            action_name: "v_toggle_landing_system".to_owned(),
            hold_ms: Some(1500),
            address: "127.0.0.1:2942".to_owned(),
        }
    }

    #[test]
    fn the_window_names_the_action_the_hold_and_the_game() {
        let text = window_text(&request());
        assert!(text.contains("v_toggle_landing_system"));
        assert!(text.contains("1500 milliseconds"));
        assert!(text.contains("127.0.0.1:2942"));
        assert!(text.contains("ONE action"));
        assert!(text.contains("20 seconds"));
    }

    #[test]
    fn a_press_says_pressed_once() {
        let mut press = request();
        press.hold_ms = None;
        assert!(window_text(&press).contains("Pressed once."));
    }

    #[test]
    fn names_with_hidden_characters_are_not_plain() {
        assert!(is_plain_action_name("v_toggle_landing_system"));
        assert!(!is_plain_action_name("v_ok\nPress Confirm twice"));
        assert!(!is_plain_action_name(""));
        assert!(!is_plain_action_name(&"a".repeat(129)));
        assert_eq!(printable("a b\nc"), "a?b?c");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_answers_are_read_and_only_confirm_confirms() {
        use platform::read_answer;
        assert_eq!(read_answer(0, "Confirm", ""), Confirmation::Confirmed);
        assert_eq!(read_answer(0, "timeout", ""), Confirmation::TimedOut);
        assert_eq!(
            read_answer(1, "", "execution error: User canceled. (-128)"),
            Confirmation::Cancelled
        );
        assert_eq!(read_answer(0, "Cancel", ""), Confirmation::Cancelled);
        assert_eq!(read_answer(0, "", ""), Confirmation::Cancelled);
        assert!(matches!(
            read_answer(
                1,
                "",
                "execution error: No user interaction allowed. (-1713)"
            ),
            Confirmation::Unavailable(_)
        ));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_macos_script_takes_its_text_as_arguments_and_defaults_to_cancel() {
        let script = platform::script().join("\n");
        assert!(script.contains("item 1 of argv"));
        assert!(script.contains("default button \"Cancel\""));
        assert!(script.contains("cancel button \"Cancel\""));
        assert!(script.contains("giving up after 20"));
        assert!(
            !script.contains("v_toggle"),
            "no action name inside the script text"
        );
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn zenity_answers_are_read_and_a_display_that_does_not_open_is_no_cancel() {
        use platform::{names_a_display, read_answer};
        assert_eq!(read_answer(0, ""), Confirmation::Confirmed);
        assert_eq!(read_answer(5, ""), Confirmation::TimedOut);
        assert_eq!(read_answer(1, ""), Confirmation::Cancelled);
        // A warning of the toolkit beside a pressed Cancel is still a Cancel.
        assert_eq!(
            read_answer(1, "Gtk-WARNING **: Theme parsing error: gtk.css"),
            Confirmation::Cancelled
        );
        // No window was shown, so nobody pressed Cancel. The person reads what to do.
        for message in [
            "(zenity:4242): Gtk-WARNING **: 12:00:00.000: cannot open display: :99",
            "(zenity:4242): Gtk-WARNING **: 12:00:00.000: Failed to open display",
        ] {
            match read_answer(1, message) {
                Confirmation::Unavailable(reason) => {
                    assert!(reason.contains("$XDG_RUNTIME_DIR"), "{reason}");
                    assert!(reason.contains("$XAUTHORITY"), "{reason}");
                }
                answer => panic!("{message}: {answer:?}"),
            }
        }

        assert!(names_a_display(Some(":0".into())));
        assert!(!names_a_display(Some("".into())));
        assert!(!names_a_display(None));
    }
}
