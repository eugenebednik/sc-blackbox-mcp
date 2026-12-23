// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The program's only way to a web address: the daily version check
//! ([`crate::version`]) and `sc-blackbox-mcp update` ([`crate::update`]) use it, and
//! nothing else does.
//!
//! It is the system's own `curl`, run at a fixed place and never looked for on `PATH`:
//!
//! | System  | Program                                  |
//! |---------|------------------------------------------|
//! | Windows | `%SystemRoot%\System32\curl.exe`, part of Windows 10 and 11 |
//! | macOS   | `/usr/bin/curl`, part of macOS           |
//! | Linux   | `/usr/bin/curl` or `/bin/curl`, owned by root and writable by nobody else |
//!
//! So the program carries no code for encryption of its own: the system's, which the
//! system keeps up to date, checks the site's certificate against the system's list of
//! certificate authorities. Without curl the version check stays silent, and `update`
//! says how to update by hand.
//!
//! Every request is the same: `GET` over https only, also after a redirect, TLS 1.2 or
//! newer, the header `User-Agent: sc-blackbox-mcp/<version>` and an `Accept` header,
//! nothing else about the sender, a time limit and a size limit. curl is stopped when it
//! does not keep to them. curl's own settings file
//! (`.curlrc`) is not read, so nothing there can add a header, a cookie or switch the
//! certificate check off. A proxy that the environment names for curl
//! (`HTTPS_PROXY`, `ALL_PROXY`, `NO_PROXY`) is used.

use std::{
    fmt,
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use crate::VERSION;

/// How long a request may take and how much it may read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// From the start of the request to the last byte.
    pub timeout: Duration,
    /// The most bytes of the answer.
    pub max_bytes: u64,
}

/// Why a request gave no answer. The text says it in plain words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchError {
    /// There is no curl at the places it is looked for.
    NoCurl,
    /// The address was refused before anything was sent: not https.
    NotHttps,
    /// The site was not reached, or its certificate did not pass the check: curl's words.
    Unreachable(String),
    /// The site answered with this HTTP status.
    Status(u16),
    /// The answer was larger than allowed.
    TooLarge,
    /// The answer did not come in time.
    TimedOut,
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FetchError::NoCurl => f.write_str(NO_CURL),
            FetchError::NotHttps => f.write_str("the address is not an https address"),
            FetchError::Unreachable(why) => write!(f, "the site was not reached: {why}"),
            FetchError::Status(status) => write!(f, "the site answered with status {status}"),
            FetchError::TooLarge => f.write_str("the answer was larger than expected"),
            FetchError::TimedOut => f.write_str("the answer did not come in time"),
        }
    }
}

impl std::error::Error for FetchError {}

/// Why curl is missing, in words.
#[cfg(windows)]
const NO_CURL: &str =
    "the program curl.exe, part of Windows 10 and 11, is not in the System32 folder of Windows";
#[cfg(target_os = "macos")]
const NO_CURL: &str = "the program /usr/bin/curl, part of macOS, is not there";
#[cfg(all(unix, not(target_os = "macos")))]
const NO_CURL: &str = "the program curl is not in /usr/bin or /bin, owned by root. Install curl with your package manager";
#[cfg(not(any(windows, unix)))]
const NO_CURL: &str = "this system has no curl that the program knows of";

/// A way to read a web address. The program uses [`SystemCurl`]; tests use stand-ins and
/// never reach the network.
pub trait Fetch: Send + Sync {
    /// Reads `url` with `GET`, and returns the body of a 2xx answer. `accept` is the value
    /// of the `Accept` header.
    fn get(&self, url: &str, accept: &str, limits: Limits) -> Result<Vec<u8>, FetchError>;
}

/// The system's own curl.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemCurl;

impl Fetch for SystemCurl {
    fn get(&self, url: &str, accept: &str, limits: Limits) -> Result<Vec<u8>, FetchError> {
        if !url.starts_with("https://") {
            return Err(FetchError::NotHttps);
        }
        let curl = curl().ok_or(FetchError::NoCurl)?;
        run(curl_command(&curl, url, accept, limits), limits)
    }
}

/// How much longer than its own time limit curl may take before it is stopped.
const GRACE: Duration = Duration::from_secs(2);

/// The most that is kept of what curl says when it fails. One line of it is used.
const SAID_LIMIT: u64 = 16 * 1024;

/// Runs curl with [`curl_command`], reads its answer and waits for its end.
///
/// curl keeps to both limits itself, with two gaps: before version 8.4 it does not stop at
/// a size that the site did not name beforehand, and a curl that hangs keeps to nothing. So
/// it is stopped here as soon as more than `max_bytes` have come, or [`GRACE`] after its
/// time.
fn run(mut command: Command, limits: Limits) -> Result<Vec<u8>, FetchError> {
    let failed =
        |what: &str, error: io::Error| FetchError::Unreachable(format!("curl {what} ({error})"));
    let mut curl = command
        .spawn()
        .map_err(|error| failed("did not start", error))?;
    let end = Instant::now() + limits.timeout + GRACE;
    let answer = read_beside(curl.stdout.take(), limits.max_bytes.saturating_add(1));
    let said = read_beside(curl.stderr.take(), SAID_LIMIT);
    let result = (|| {
        let time_left = || end.saturating_duration_since(Instant::now());
        let answer = answer
            .recv_timeout(time_left())
            .map_err(|_| FetchError::TimedOut)?
            .map_err(|error| failed("gave an answer that could not be read", error))?;
        if answer.len() as u64 > limits.max_bytes {
            return Err(FetchError::TooLarge);
        }
        // The answer is over, so curl ends now. Rust has no wait with a time limit.
        let status = loop {
            match curl.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if time_left().is_zero() => return Err(FetchError::TimedOut),
                Ok(None) => thread::sleep(Duration::from_millis(5)),
                Err(error) => return Err(failed("did not end as it should", error)),
            }
        };
        if status.success() {
            return Ok(answer);
        }
        let said = said.recv_timeout(time_left());
        let said = said.ok().and_then(Result::ok).unwrap_or_default();
        Err(failure(status.code(), &String::from_utf8_lossy(&said)))
    })();
    // Where curl has ended already, neither does anything.
    let _ = curl.kill();
    let _ = curl.wait();
    result
}

/// Reads `pipe` in a thread of its own and hands over its first `limit` bytes as soon as
/// they are there. What comes after them is read too and dropped, so that curl never waits
/// for room in the pipe.
fn read_beside(
    pipe: Option<impl Read + Send + 'static>,
    limit: u64,
) -> mpsc::Receiver<io::Result<Vec<u8>>> {
    let (sender, receiver) = mpsc::channel();
    if let Some(mut pipe) = pipe {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let read = pipe.by_ref().take(limit).read_to_end(&mut bytes);
            let _ = sender.send(read.map(|_| bytes));
            let _ = io::copy(&mut pipe, &mut io::sink());
        });
    }
    receiver
}

/// The command that starts `curl` for one request: its input closed, what it prints kept,
/// no window on Windows, and without the passphrase's environment variable.
fn curl_command(curl: &Path, url: &str, accept: &str, limits: Limits) -> Command {
    let mut command = Command::new(curl);
    command
        .args(curl_arguments(url, accept, limits))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // curl has no use for the game's passphrase.
        .env_remove(crate::secrets::PASSPHRASE_ENV);
    no_window(&mut command);
    command
}

/// The arguments for one request. `--disable` must come first: it keeps curl from
/// reading a settings file of its own.
pub fn curl_arguments(url: &str, accept: &str, limits: Limits) -> Vec<String> {
    let seconds = limits.timeout.as_secs().max(1);
    [
        "--disable",
        "--silent",
        "--show-error",
        "--fail",
        "--globoff",
        "--location",
        "--max-redirs",
        "5",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--tlsv1.2",
    ]
    .iter()
    .map(|argument| (*argument).to_owned())
    .chain([
        "--connect-timeout".to_owned(),
        seconds.min(10).to_string(),
        "--max-time".to_owned(),
        seconds.to_string(),
        "--max-filesize".to_owned(),
        limits.max_bytes.to_string(),
        "--user-agent".to_owned(),
        format!("sc-blackbox-mcp/{VERSION}"),
        "--header".to_owned(),
        format!("Accept: {accept}"),
        "--url".to_owned(),
        url.to_owned(),
    ])
    .collect()
}

/// What curl's exit code and its message mean. curl's own codes: `man curl`, "EXIT CODES".
fn failure(code: Option<i32>, said: &str) -> FetchError {
    let line = said
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("no message")
        .trim_start_matches("curl: ");
    let line = crate::tool::clip(line, 200);
    // "(22) The requested URL returned error: 404". With HTTP/2 some versions of curl end
    // with code 56 instead, and the same words.
    let status = line
        .split_once("returned error: ")
        .and_then(|(_, rest)| rest.split_whitespace().next())
        .and_then(|word| word.parse::<u16>().ok());
    if let Some(status) = status {
        return FetchError::Status(status);
    }
    match code {
        Some(28) => FetchError::TimedOut,
        Some(63) => FetchError::TooLarge,
        Some(1) => FetchError::NotHttps,
        Some(35 | 51 | 53 | 54 | 58 | 59 | 60 | 77 | 80 | 83 | 90 | 91) => FetchError::Unreachable(
            format!("the encrypted connection could not be made or its certificate did not pass the check ({line})"),
        ),
        _ => FetchError::Unreachable(line),
    }
}

/// curl at its fixed place, if it is there.
fn curl() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let windows = std::env::var_os("SystemRoot")
            .filter(|folder| !folder.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let curl = windows.join("System32").join("curl.exe");
        curl.is_file().then_some(curl)
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        const CURL_PATHS: [&str; 2] = ["/usr/bin/curl", "/bin/curl"];
        CURL_PATHS.iter().map(PathBuf::from).find(|candidate| {
            std::fs::metadata(candidate).is_ok_and(|metadata| {
                metadata.is_file() && metadata.uid() == 0 && metadata.mode() & 0o022 == 0
            })
        })
    }
    #[cfg(not(any(windows, unix)))]
    {
        None
    }
}

/// On Windows, a program started from one without a console window would open a window of
/// its own for a moment. This keeps it from doing so.
pub fn no_window(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = command;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curl_is_started_without_the_passphrase() {
        let limits = Limits {
            timeout: Duration::from_secs(5),
            max_bytes: 4096,
        };
        let command = curl_command(
            Path::new("curl"),
            "https://blackbox.development.sc/latest.json",
            "application/json",
            limits,
        );
        let removed = command
            .get_envs()
            .any(|(name, value)| name == crate::secrets::PASSPHRASE_ENV && value.is_none());
        assert!(removed, "curl would get {}", crate::secrets::PASSPHRASE_ENV);
    }

    #[test]
    fn every_request_is_https_only_without_curls_own_settings_and_with_limits() {
        let limits = Limits {
            timeout: Duration::from_secs(5),
            max_bytes: 4096,
        };
        let arguments = curl_arguments(
            "https://blackbox.development.sc/latest.json",
            "application/json",
            limits,
        );
        assert_eq!(
            arguments[0], "--disable",
            "curl reads no settings file of its own"
        );
        let pairs: Vec<(&str, &str)> = arguments
            .windows(2)
            .map(|pair| (pair[0].as_str(), pair[1].as_str()))
            .collect();
        for wanted in [
            ("--proto", "=https"),
            ("--proto-redir", "=https"),
            ("--max-time", "5"),
            ("--connect-timeout", "5"),
            ("--max-filesize", "4096"),
            ("--max-redirs", "5"),
            ("--header", "Accept: application/json"),
            ("--url", "https://blackbox.development.sc/latest.json"),
        ] {
            assert!(pairs.contains(&wanted), "{wanted:?} in {arguments:?}");
        }
        assert!(pairs.contains(&(
            "--user-agent",
            format!("sc-blackbox-mcp/{VERSION}").as_str()
        )));
        for never in ["--insecure", "-k", "--cookie", "-b", "--netrc", "--data"] {
            assert!(
                !arguments.iter().any(|argument| argument == never),
                "{never}"
            );
        }
        // Only the user agent and the accept header are set: nothing about the person.
        assert_eq!(arguments.iter().filter(|a| *a == "--header").count(), 1);
    }

    #[test]
    fn curls_exit_codes_become_plain_reasons() {
        assert_eq!(
            failure(
                Some(22),
                "curl: (22) The requested URL returned error: 404\n"
            ),
            FetchError::Status(404)
        );
        // macOS's curl 8.7.1 over HTTP/2, as tried against blackbox.development.sc.
        assert_eq!(
            failure(Some(56), "curl: (56) The requested URL returned error: 404"),
            FetchError::Status(404)
        );
        assert_eq!(
            failure(Some(28), "curl: (28) Operation timed out"),
            FetchError::TimedOut
        );
        assert_eq!(failure(Some(63), ""), FetchError::TooLarge);
        assert_eq!(
            failure(Some(1), "curl: (1) Protocol \"http\" disabled"),
            FetchError::NotHttps
        );
        let FetchError::Unreachable(why) = failure(Some(60), "curl: (60) SSL certificate problem")
        else {
            panic!("a certificate that fails is no answer")
        };
        assert!(why.contains("certificate did not pass the check"), "{why}");
        let FetchError::Unreachable(why) = failure(Some(6), "curl: (6) Could not resolve host: x")
        else {
            panic!("a name that does not resolve is no answer")
        };
        assert_eq!(why, "(6) Could not resolve host: x");
        assert!(FetchError::NoCurl.to_string().contains("curl"));
    }

    /// Runs a script in curl's place, with these limits, and says how long it took.
    #[cfg(unix)]
    fn run_in_curls_place(
        script: &str,
        seconds: u64,
        max_bytes: u64,
    ) -> (Result<Vec<u8>, FetchError>, Duration) {
        let mut command = Command::new("/bin/sh");
        command
            .args(["-c", script])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let timeout = Duration::from_secs(seconds);
        let start = Instant::now();
        let answer = run(command, Limits { timeout, max_bytes });
        (answer, start.elapsed())
    }

    #[cfg(unix)]
    #[test]
    fn curl_is_stopped_as_soon_as_its_answer_is_too_large() {
        // As a curl before 8.4 does when the site does not say the size: it goes on.
        let (answer, took) = run_in_curls_place("printf 12345; exec sleep 30", 60, 4);
        assert_eq!(answer, Err(FetchError::TooLarge));
        assert!(
            took < Duration::from_secs(20),
            "it was not stopped: {took:?}"
        );
        let (answer, _) = run_in_curls_place("printf 1234", 60, 4);
        assert_eq!(answer, Ok(b"1234".to_vec()), "the limit itself is allowed");
    }

    #[cfg(unix)]
    #[test]
    fn curl_is_stopped_when_it_goes_on_after_its_time() {
        for script in ["exec sleep 30", "exec sleep 30 >&- 2>&-"] {
            let (answer, took) = run_in_curls_place(script, 0, 4);
            assert_eq!(answer, Err(FetchError::TimedOut), "{script}");
            assert!(took < Duration::from_secs(20), "{script}: {took:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn however_much_curl_says_its_answer_and_its_reason_are_read() {
        // More on standard error than a pipe holds, before and after the answer.
        let much = "head -c 200000 /dev/zero >&2";
        let (answer, _) = run_in_curls_place(&format!("{much}; printf 1234; {much}"), 60, 4);
        assert_eq!(answer, Ok(b"1234".to_vec()));
        let refused = "echo 'curl: (22) The requested URL returned error: 404' >&2";
        let (answer, _) = run_in_curls_place(&format!("{refused}; {much}; exit 22"), 60, 4);
        assert_eq!(answer, Err(FetchError::Status(404)));
    }

    #[test]
    fn an_address_that_is_not_https_is_refused_before_anything_runs() {
        let limits = Limits {
            timeout: Duration::from_secs(1),
            max_bytes: 1,
        };
        assert_eq!(
            SystemCurl.get("http://blackbox.development.sc/latest.json", "*/*", limits),
            Err(FetchError::NotHttps)
        );
    }
}
