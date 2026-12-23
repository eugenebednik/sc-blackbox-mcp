// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! What the integration tests share.
//!
//! - [`MemoryStore`] stands in for the system's key store. No test touches the real one.
//! - [`ScriptedConfirm`] stands in for the confirmation window. No test shows the real one.
//!   It exists only here, in test code: the program has no way to use anything but the
//!   real window.
//! - [`Harness`] runs the server in this process and talks to it as an MCP client does:
//!   JSON-RPC messages, one per line, over a pipe.
//! - [`ChildServer`] runs the built program and talks to it over its standard input and
//!   output, and keeps everything it wrote to standard error.
//! - [`ScriptedTerminal`] stands in for the person at the terminal: it answers from lists
//!   and keeps everything that was printed.
//! - [`NoNetwork`] stands in for the way to web addresses: it answers every request with
//!   a failure and counts them. No test reaches the network, and the built program that
//!   [`ChildServer`] starts has its version check switched off.
//! - [`MadeUpGame`] is a game folder in a temporary directory with a profile the test
//!   writes. No test reads a real game folder, the real list of running programs or the
//!   real settings file: the places to look and the settings file are handed in.

#![allow(dead_code)]

use std::{
    collections::{BTreeMap, VecDeque},
    io,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::{Duration, SystemTime},
};

use sc_blackbox_mcp::{
    cli::{build_server, ServeArgs, Services, Terminal},
    confirm::{Confirm, ConfirmRequest, Confirmation},
    env::Env,
    game_profile::{no_places, Places, PlacesFn},
    secrets::{Secret, SecretError, SecretStore},
    settings::{Settings, SettingsFile},
    telemetry::TelemetryModule,
    tool::BoxFuture,
    web::{Fetch, FetchError, Limits},
};
use sc_telemetry_client::Passphrase;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};

/// A way to web addresses that reaches none: every request fails, and is counted.
#[derive(Default)]
pub struct NoNetwork {
    /// The addresses that were asked for.
    pub asked: Mutex<Vec<String>>,
}

impl Fetch for NoNetwork {
    fn get(&self, url: &str, _accept: &str, _limits: Limits) -> Result<Vec<u8>, FetchError> {
        self.asked.lock().expect("lock").push(url.to_owned());
        Err(FetchError::Unreachable(
            "the tests never reach the network".to_owned(),
        ))
    }
}

/// [`NoNetwork`], as the services take it.
pub fn no_network() -> Arc<dyn Fetch> {
    Arc::new(NoNetwork::default())
}

/// A way to web addresses that answers from a list written by the test, and counts what
/// was asked. An address that is not on the list gets status 404.
#[derive(Default)]
pub struct ScriptedWeb {
    answers: Mutex<BTreeMap<String, Result<Vec<u8>, FetchError>>>,
    /// The addresses that were asked for, in order.
    pub asked: Mutex<Vec<String>>,
}

impl ScriptedWeb {
    /// Answers `url` with `body`.
    pub fn answer(&self, url: &str, body: impl Into<Vec<u8>>) {
        self.answers
            .lock()
            .expect("lock")
            .insert(url.to_owned(), Ok(body.into()));
    }

    /// Answers `url` with this failure.
    pub fn fail(&self, url: &str, error: FetchError) {
        self.answers
            .lock()
            .expect("lock")
            .insert(url.to_owned(), Err(error));
    }

    /// What was asked for.
    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().expect("lock").clone()
    }
}

impl Fetch for ScriptedWeb {
    fn get(&self, url: &str, _accept: &str, limits: Limits) -> Result<Vec<u8>, FetchError> {
        self.asked.lock().expect("lock").push(url.to_owned());
        let answer = self
            .answers
            .lock()
            .expect("lock")
            .get(url)
            .cloned()
            .unwrap_or(Err(FetchError::Status(404)));
        match answer {
            Ok(body) if body.len() as u64 > limits.max_bytes => Err(FetchError::TooLarge),
            other => other,
        }
    }
}

/// A key store that lives in memory.
#[derive(Default)]
pub struct MemoryStore {
    value: Mutex<Option<String>>,
    /// How often the stored passphrase was read.
    pub reads: AtomicUsize,
    /// When set, every access fails with this text.
    pub broken: Mutex<Option<String>>,
}

impl MemoryStore {
    /// A store that holds `passphrase`.
    pub fn holding(passphrase: &str) -> Self {
        Self {
            value: Mutex::new(Some(passphrase.to_owned())),
            ..Self::default()
        }
    }

    /// What is stored now.
    pub fn stored(&self) -> Option<String> {
        self.value.lock().expect("store lock").clone()
    }

    /// Replaces what is stored, as `sc-blackbox-mcp setup` does.
    pub fn replace(&self, passphrase: &str) {
        *self.value.lock().expect("store lock") = Some(passphrase.to_owned());
    }

    fn check(&self) -> Result<(), SecretError> {
        match self.broken.lock().expect("store lock").clone() {
            Some(reason) => Err(SecretError(reason)),
            None => Ok(()),
        }
    }
}

impl SecretStore for MemoryStore {
    fn get(&self) -> Result<Option<Secret>, SecretError> {
        self.check()?;
        self.reads.fetch_add(1, Ordering::SeqCst);
        Ok(self.stored().map(Secret::new))
    }

    fn set(&self, passphrase: &Secret) -> Result<(), SecretError> {
        self.check()?;
        self.replace(passphrase.expose());
        Ok(())
    }

    fn forget(&self) -> Result<bool, SecretError> {
        self.check()?;
        Ok(self.value.lock().expect("store lock").take().is_some())
    }

    fn name(&self) -> String {
        "the test's key store in memory".to_owned()
    }
}

/// A made-up game folder in a temporary directory: `<temporary>/StarCitizen/<channel>`
/// with the game's program in `Bin64` and, once a test writes it, a profile.
pub struct MadeUpGame {
    scratch: tempfile::TempDir,
    /// The game's folder.
    pub folder: PathBuf,
}

/// A made-up passphrase as the SDK's client holds it.
pub fn parsed(passphrase: &str) -> Passphrase {
    Passphrase::parse(passphrase)
        .expect("the made-up passphrase follows the SDK's rules")
        .expect("the made-up passphrase is not blank")
}

/// The text of a profile file with these rows.
pub fn profile_xml(rows: &str) -> String {
    format!("<Attributes Version=\"35\">\n {rows}\n</Attributes>\n")
}

/// The passphrase row of a profile file, with the value escaped as XML asks.
pub fn passphrase_row(passphrase: &str) -> String {
    let escaped = passphrase
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;");
    format!("<Attr name=\"GameTelemetryPassphrase\" value=\"{escaped}\"/>")
}

/// Writes a profile that holds `passphrase` into the game folder `folder`, for client
/// `client`, as the game does when it saves its profile.
pub fn write_passphrase_into(folder: &Path, client: &str, passphrase: &str) {
    write_profile_into(
        folder,
        client,
        &profile_xml(&format!(
            "<Attr name=\"AutoZoomOnSelectedTarget\" value=\"1\"/>\n {}",
            passphrase_row(passphrase)
        )),
    );
}

/// Writes the text of a profile file into the game folder `folder`, for client `client`.
pub fn write_profile_into(folder: &Path, client: &str, xml: &str) {
    let profile = folder
        .join("USER")
        .join("Client")
        .join(client)
        .join("Profiles")
        .join("default");
    std::fs::create_dir_all(&profile).expect("the made-up profile folder");
    std::fs::write(profile.join("attributes.xml"), xml).expect("the made-up profile");
}

impl MadeUpGame {
    /// A game folder for this channel, without a profile yet.
    pub fn new(channel: &str) -> Self {
        let scratch = tempfile::tempdir().expect("a temporary folder");
        let folder = scratch.path().join("StarCitizen").join(channel);
        std::fs::create_dir_all(folder.join("Bin64")).expect("the made-up game folder");
        std::fs::write(folder.join("Bin64").join("StarCitizen.exe"), b"made up")
            .expect("the made-up program file");
        Self { scratch, folder }
    }

    /// A game folder whose profile holds `passphrase`.
    pub fn with_passphrase(channel: &str, passphrase: &str) -> Self {
        let game = Self::new(channel);
        game.write_passphrase(passphrase);
        game
    }

    /// The temporary directory everything is in.
    pub fn root(&self) -> &Path {
        self.scratch.path()
    }

    /// The game's program file.
    pub fn program(&self) -> PathBuf {
        self.folder.join("Bin64").join("StarCitizen.exe")
    }

    /// The profile file of client 0.
    pub fn profile(&self) -> PathBuf {
        self.folder
            .join("USER")
            .join("Client")
            .join("0")
            .join("Profiles")
            .join("default")
            .join("attributes.xml")
    }

    /// Writes a profile that holds `passphrase`.
    pub fn write_passphrase(&self, passphrase: &str) {
        write_passphrase_into(&self.folder, "0", passphrase);
    }

    /// Writes this text as the profile file.
    pub fn write_profile(&self, xml: &str) {
        write_profile_into(&self.folder, "0", xml);
    }

    /// The places as they are while this game runs.
    pub fn running(&self) -> Places {
        Places {
            searched: true,
            running_game: Some(self.program()),
            usual_folders: Vec::new(),
            named_folder: None,
        }
    }

    /// The places as they are when this game is closed and installed in the usual folder.
    pub fn installed(&self) -> Places {
        Places {
            searched: true,
            running_game: None,
            usual_folders: vec![self.folder.clone()],
            named_folder: None,
        }
    }

    /// Gives [`MadeUpGame::running`] whatever folder is named.
    pub fn running_places(&self) -> PlacesFn {
        fixed_places(self.running())
    }

    /// This game runs, and the folder that is named is handed on as well: the places of
    /// a computer with a running game.
    pub fn running_places_with_named(&self) -> PlacesFn {
        let running = self.running();
        Arc::new(move |named| Places {
            named_folder: named.map(Path::to_path_buf),
            ..running.clone()
        })
    }

    /// Writes a profile that holds `passphrase` in one step: the file is written beside
    /// its place and then moved there, so that a reader never sees half of it.
    pub fn replace_passphrase(&self, passphrase: &str) {
        let profile = self.profile();
        let beside = profile.with_extension("xml.new");
        std::fs::write(
            &beside,
            profile_xml(&format!(
                "<Attr name=\"AutoZoomOnSelectedTarget\" value=\"1\"/>\n {}",
                passphrase_row(passphrase)
            )),
        )
        .expect("the new profile is written");
        std::fs::rename(&beside, &profile).expect("the new profile is moved into place");
    }

    /// Every file and folder below the temporary directory, with its bytes and the time
    /// it was last changed: to show that nothing of the game was written to.
    pub fn snapshot(&self) -> BTreeMap<PathBuf, (Option<Vec<u8>>, Option<SystemTime>)> {
        fn walk(
            folder: &Path,
            into: &mut BTreeMap<PathBuf, (Option<Vec<u8>>, Option<SystemTime>)>,
        ) {
            for entry in std::fs::read_dir(folder).expect("a folder") {
                let path = entry.expect("an entry").path();
                let changed = std::fs::metadata(&path)
                    .and_then(|about| about.modified())
                    .ok();
                if path.is_dir() {
                    into.insert(path.clone(), (None, changed));
                    walk(&path, into);
                } else {
                    let bytes = std::fs::read(&path).expect("a file");
                    into.insert(path, (Some(bytes), changed));
                }
            }
        }
        let mut found = BTreeMap::new();
        walk(self.root(), &mut found);
        found
    }
}

/// Places as they are on a system where nothing is searched: only the folder that was
/// named, or that the last setup found.
pub fn only_named() -> PlacesFn {
    Arc::new(|named| Places {
        searched: false,
        running_game: None,
        usual_folders: Vec::new(),
        named_folder: named.map(Path::to_path_buf),
    })
}

/// Always these places, whatever folder is named.
pub fn fixed_places(places: Places) -> PlacesFn {
    Arc::new(move |_| places.clone())
}

/// The same places, and a count of how often they were asked for: each time is one look
/// for the game's profile.
pub fn counted(places: PlacesFn) -> (PlacesFn, Arc<AtomicUsize>) {
    let looks = Arc::new(AtomicUsize::new(0));
    let count = looks.clone();
    let counting: PlacesFn = Arc::new(move |named| {
        count.fetch_add(1, Ordering::SeqCst);
        places(named)
    });
    (counting, looks)
}

/// A settings file in a temporary directory of its own.
pub fn scratch_settings() -> (tempfile::TempDir, SettingsFile) {
    let scratch = tempfile::tempdir().expect("a temporary folder");
    let settings = SettingsFile::at(scratch.path().join("sc-blackbox-mcp").join("settings.json"));
    (scratch, settings)
}

/// A confirmation window that answers from a list. With an empty list it cancels, as the
/// real window does when nobody answers.
#[derive(Default)]
pub struct ScriptedConfirm {
    answers: Mutex<VecDeque<Confirmation>>,
    asked: Mutex<Vec<ConfirmRequest>>,
    /// How long the window stays open before it answers.
    pub open_for: Mutex<Duration>,
}

impl ScriptedConfirm {
    /// Adds an answer for the next window.
    pub fn answer(&self, confirmation: Confirmation) {
        self.answers
            .lock()
            .expect("confirm lock")
            .push_back(confirmation);
    }

    /// Every request a window was shown for, in order.
    pub fn asked(&self) -> Vec<ConfirmRequest> {
        self.asked.lock().expect("confirm lock").clone()
    }
}

impl Confirm for ScriptedConfirm {
    fn ask(&self, request: ConfirmRequest) -> BoxFuture<Confirmation> {
        self.asked.lock().expect("confirm lock").push(request);
        let answer = self
            .answers
            .lock()
            .expect("confirm lock")
            .pop_front()
            .unwrap_or(Confirmation::Cancelled);
        let open_for = *self.open_for.lock().expect("confirm lock");
        Box::pin(async move {
            tokio::time::sleep(open_for).await;
            answer
        })
    }

    fn describe(&self) -> String {
        "the test's stand-in, which shows nothing".to_owned()
    }
}

/// A terminal that answers from lists and keeps everything that was printed.
#[derive(Clone)]
pub struct ScriptedTerminal {
    printed: Arc<Mutex<Vec<String>>>,
    hidden: Arc<Mutex<VecDeque<String>>>,
    answers: Arc<Mutex<VecDeque<String>>>,
    /// Whether a person is at the terminal.
    pub interactive: bool,
}

impl ScriptedTerminal {
    /// A terminal whose person types `hidden` at the hidden prompts and `answers` at the
    /// other questions, in order.
    pub fn new(hidden: &[&str], answers: &[&str]) -> Self {
        Self {
            printed: Arc::default(),
            hidden: Arc::new(Mutex::new(
                hidden.iter().map(|text| (*text).to_owned()).collect(),
            )),
            answers: Arc::new(Mutex::new(
                answers.iter().map(|text| (*text).to_owned()).collect(),
            )),
            interactive: true,
        }
    }

    /// Everything that was printed, prompts included.
    pub fn printed(&self) -> String {
        self.printed.lock().expect("lock").join("\n")
    }

    /// How many hidden inputs were not asked for.
    pub fn unanswered_hidden_prompts(&self) -> usize {
        self.hidden.lock().expect("lock").len()
    }
}

impl Terminal for ScriptedTerminal {
    fn say(&mut self, line: &str) {
        self.printed.lock().expect("lock").push(line.to_owned());
    }

    fn ask_hidden(&mut self, prompt: &str) -> io::Result<Secret> {
        // The prompt is printed; what is typed is not.
        self.printed.lock().expect("lock").push(prompt.to_owned());
        self.hidden
            .lock()
            .expect("lock")
            .pop_front()
            .map(Secret::new)
            .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "no more input"))
    }

    fn ask(&mut self, prompt: &str) -> io::Result<String> {
        self.printed.lock().expect("lock").push(prompt.to_owned());
        // With no answer left the input has ended, as when a person presses Ctrl-D.
        self.answers
            .lock()
            .expect("lock")
            .pop_front()
            .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "no more input"))
    }

    fn is_interactive(&self) -> bool {
        self.interactive
    }
}

/// The answer of one tool call.
#[derive(Debug, Clone)]
pub struct Answer {
    /// The text block of the answer.
    pub text: String,
    /// Whether the answer is marked as an error.
    pub is_error: bool,
}

impl Answer {
    /// The answer as JSON.
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.text)
            .unwrap_or_else(|error| panic!("the answer is not JSON ({error}): {}", self.text))
    }
}

/// An MCP client that speaks JSON-RPC, one message per line.
pub struct Client<R, W> {
    reader: BufReader<R>,
    writer: W,
    next_id: u64,
    early: Vec<Value>,
    /// Every line the server wrote, in order.
    pub received: Vec<String>,
}

impl<R: AsyncRead + Unpin, W: AsyncWrite + Unpin> Client<R, W> {
    /// A client on these pipes.
    pub fn new(reader: R, writer: W) -> Self {
        Self {
            reader: BufReader::new(reader),
            writer,
            next_id: 1,
            early: Vec::new(),
            received: Vec::new(),
        }
    }

    async fn send(&mut self, message: &Value) {
        let mut line = message.to_string();
        line.push('\n');
        self.writer
            .write_all(line.as_bytes())
            .await
            .expect("the server reads");
        self.writer.flush().await.expect("the server reads");
    }

    /// Sends a request without waiting for its response. Returns its id.
    pub async fn start_request(&mut self, method: &str, params: Value) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let mut message = json!({"jsonrpc": "2.0", "id": id, "method": method});
        if !params.is_null() {
            message["params"] = params;
        }
        self.send(&message).await;
        id
    }

    /// Waits for the response to the request with this id. Responses to other requests
    /// that arrive first are kept for their own waiters.
    pub async fn response_to(&mut self, id: u64) -> Value {
        loop {
            if let Some(found) = self
                .early
                .iter()
                .position(|message| message["id"] == json!(id))
            {
                return self.early.remove(found);
            }
            let mut line = String::new();
            let read =
                tokio::time::timeout(Duration::from_secs(60), self.reader.read_line(&mut line))
                    .await
                    .unwrap_or_else(|_| panic!("no answer to request {id} within 60 seconds"))
                    .expect("the server writes");
            assert!(
                read > 0,
                "the server closed the pipe before answering request {id}"
            );
            self.received.push(line.trim_end().to_owned());
            let message: Value = serde_json::from_str(&line)
                .unwrap_or_else(|error| panic!("not a JSON line ({error}): {line}"));
            assert_eq!(message["jsonrpc"], "2.0", "every message is JSON-RPC 2.0");
            if message["id"] == json!(id) {
                return message;
            }
            self.early.push(message);
        }
    }

    /// Sends a request and returns the whole response message.
    pub async fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.start_request(method, params).await;
        self.response_to(id).await
    }

    /// Starts a tool call without waiting for its answer. Returns the request's id.
    pub async fn start_call(&mut self, tool: &str, arguments: Value) -> u64 {
        self.start_request("tools/call", json!({"name": tool, "arguments": arguments}))
            .await
    }

    /// The answer of a tool call that was started with [`Client::start_call`].
    pub async fn finish_call(&mut self, id: u64) -> Answer {
        let response = self.response_to(id).await;
        Self::answer_of("a started call", &response)
    }

    fn answer_of(tool: &str, response: &Value) -> Answer {
        let result = &response["result"];
        assert!(
            result.is_object(),
            "{tool} did not return a tool result: {response}"
        );
        let content = result["content"].as_array().expect("content");
        assert_eq!(content.len(), 1, "{tool} answers with one text block");
        assert_eq!(content[0]["type"], "text");
        Answer {
            text: content[0]["text"].as_str().expect("text").to_owned(),
            is_error: result["isError"].as_bool().unwrap_or(false),
        }
    }

    /// Sends a notification.
    pub async fn notify(&mut self, method: &str) {
        self.send(&json!({"jsonrpc": "2.0", "method": method}))
            .await;
    }

    /// The MCP handshake. Returns the result of `initialize`.
    pub async fn initialize(&mut self) -> Value {
        let response = self
            .request(
                "initialize",
                json!({
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": {"name": "test-client", "version": "0"}
                }),
            )
            .await;
        self.notify("notifications/initialized").await;
        response["result"].clone()
    }

    /// The tools the server lists.
    pub async fn tools(&mut self) -> Vec<Value> {
        let response = self.request("tools/list", Value::Null).await;
        response["result"]["tools"]
            .as_array()
            .expect("tools/list returns tools")
            .clone()
    }

    /// Calls a tool and returns its answer, error or not.
    pub async fn call(&mut self, tool: &str, arguments: Value) -> Answer {
        let response = self
            .request("tools/call", json!({"name": tool, "arguments": arguments}))
            .await;
        Self::answer_of(tool, &response)
    }

    /// Calls a tool that must succeed and returns its JSON.
    pub async fn ok(&mut self, tool: &str, arguments: Value) -> Value {
        let answer = self.call(tool, arguments).await;
        assert!(!answer.is_error, "{tool} failed: {}", answer.text);
        answer.json()
    }

    /// Calls a tool that must succeed with prose and returns the text.
    pub async fn text(&mut self, tool: &str, arguments: Value) -> String {
        let answer = self.call(tool, arguments).await;
        assert!(!answer.is_error, "{tool} failed: {}", answer.text);
        answer.text
    }

    /// Calls a tool that must fail. The failure must say what happened and what to do next.
    pub async fn err(&mut self, tool: &str, arguments: Value) -> Value {
        let answer = self.call(tool, arguments).await;
        assert!(
            answer.is_error,
            "{tool} should have failed: {}",
            answer.text
        );
        let failure = answer.json();
        for key in ["error", "next"] {
            assert!(
                failure[key].as_str().is_some_and(|text| text.len() > 10),
                "a failure of {tool} lacks `{key}`: {failure}"
            );
        }
        failure
    }
}

/// Serves `server` in this process and returns a client that has done the handshake.
pub async fn connect_to(
    server: sc_blackbox_mcp::server::BlackboxServer,
) -> Client<tokio::io::ReadHalf<Pipe>, tokio::io::WriteHalf<Pipe>> {
    let (ours, theirs) = tokio::io::duplex(1 << 20);
    let (server_reader, server_writer) = tokio::io::split(theirs);
    tokio::spawn(async move {
        let _ = server.serve_on(server_reader, server_writer).await;
    });
    let (reader, writer) = tokio::io::split(ours);
    let mut client = Client::new(reader, writer);
    client.initialize().await;
    client
}

/// What a test switches on.
#[derive(Default)]
pub struct Options {
    /// `--live`.
    pub live: bool,
    /// `--live-actions`.
    pub live_actions: bool,
    /// `--game-address`.
    pub game_address: Option<String>,
    /// The passphrase in the environment variable.
    pub env_passphrase: Option<String>,
    /// The passphrase in the key store.
    pub stored_passphrase: Option<String>,
    /// The places to look for the game's profile. Without them there are none.
    pub game_places: Option<PlacesFn>,
    /// The person chose the game's own profile as the source of the passphrase.
    pub passphrase_from_game: bool,
}

type Pipe = tokio::io::DuplexStream;

/// The server in this process, with a client connected to it and stand-ins for the key
/// store and the confirmation window.
pub struct Harness {
    /// The MCP client.
    pub client: Client<tokio::io::ReadHalf<Pipe>, tokio::io::WriteHalf<Pipe>>,
    /// The key store stand-in.
    pub store: Arc<MemoryStore>,
    /// The confirmation window stand-in.
    pub confirm: Arc<ScriptedConfirm>,
    /// The server's settings.
    pub env: Arc<Env>,
    /// The telemetry module, to shut it down.
    pub telemetry: Arc<TelemetryModule>,
    /// The result of `initialize`.
    pub hello: Value,
    /// What `setup` would have written: in a temporary directory, never the real file.
    pub settings: SettingsFile,
    _scratch: tempfile::TempDir,
}

impl Harness {
    /// Starts the server with a fresh install's settings: no real game.
    pub async fn start() -> Self {
        Self::start_with(Options::default()).await
    }

    /// Starts the server with these settings.
    pub async fn start_with(options: Options) -> Self {
        let store = Arc::new(match &options.stored_passphrase {
            Some(passphrase) => MemoryStore::holding(passphrase),
            None => MemoryStore::default(),
        });
        let confirm = Arc::new(ScriptedConfirm::default());
        let (scratch, settings) = scratch_settings();
        if options.passphrase_from_game {
            settings
                .save(&Settings {
                    passphrase_from_game: true,
                    game_folder: None,
                    ..Settings::default()
                })
                .expect("the choice is saved");
        }
        let services = Services {
            secrets: store.clone(),
            confirm: confirm.clone(),
            env_passphrase: options.env_passphrase.as_deref().map(Secret::new),
            game_address: sc_blackbox_mcp::cli::default_game_address(),
            game_address_named: false,
            settings: settings.clone(),
            game_places: options.game_places.clone().unwrap_or_else(no_places),
            game_folder: None,
            web: no_network(),
            version_check_env: Some("off".to_owned()),
            program: Err("the tests replace no program".to_owned()),
            home: None,
        };
        let args = ServeArgs {
            live: options.live,
            live_actions: options.live_actions,
            game_address: options.game_address.clone(),
        };
        let (server, telemetry, env) = build_server(&args, services).expect("the server builds");
        let (ours, theirs) = tokio::io::duplex(1 << 20);
        let (server_reader, server_writer) = tokio::io::split(theirs);
        tokio::spawn(async move {
            let _ = server.serve_on(server_reader, server_writer).await;
        });
        let (reader, writer) = tokio::io::split(ours);
        let mut client = Client::new(reader, writer);
        let hello = client.initialize().await;
        Self {
            client,
            store,
            confirm,
            env,
            telemetry,
            hello,
            settings,
            _scratch: scratch,
        }
    }

    /// Closes the connection and stops the fake game.
    pub async fn shut_down(self) {
        self.telemetry.state().shut_down().await;
    }
}

/// The built program as a child process, spoken to over its standard input and output.
pub struct ChildServer {
    child: tokio::process::Child,
    /// The MCP client on the child's pipes.
    pub client: Client<tokio::process::ChildStdout, tokio::process::ChildStdin>,
    stderr: Arc<Mutex<Vec<u8>>>,
    stderr_task: tokio::task::JoinHandle<()>,
}

impl ChildServer {
    /// Starts `sc-blackbox-mcp` with these arguments and environment variables.
    pub async fn start(arguments: &[&str], environment: &[(&str, &str)]) -> Self {
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_sc-blackbox-mcp"));
        command
            .args(arguments)
            .env_remove("SC_BLACKBOX_TELEMETRY_PASSPHRASE")
            .env_remove("SC_BLACKBOX_LOG")
            // The tests never reach the network: the built program asks no site.
            .env("SC_BLACKBOX_VERSION_CHECK", "off")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        for (name, value) in environment {
            command.env(name, value);
        }
        let mut child = command.spawn().expect("the program starts");
        let stdin = child.stdin.take().expect("stdin");
        let stdout = child.stdout.take().expect("stdout");
        let mut stderr_pipe = child.stderr.take().expect("stderr");
        let stderr = Arc::new(Mutex::new(Vec::new()));
        let sink = stderr.clone();
        let stderr_task = tokio::spawn(async move {
            use tokio::io::AsyncReadExt;
            let mut buffer = [0u8; 4096];
            while let Ok(read) = stderr_pipe.read(&mut buffer).await {
                if read == 0 {
                    break;
                }
                sink.lock()
                    .expect("stderr lock")
                    .extend_from_slice(&buffer[..read]);
            }
        });
        Self {
            child,
            client: Client::new(stdout, stdin),
            stderr,
            stderr_task,
        }
    }

    /// Closes the child's standard input, waits for it to end, and returns every line it
    /// wrote to standard output and everything it wrote to standard error.
    pub async fn finish(mut self) -> (Vec<String>, String) {
        let Client {
            writer, received, ..
        } = self.client;
        drop(writer);
        let ended = tokio::time::timeout(Duration::from_secs(20), self.child.wait()).await;
        assert!(
            ended.is_ok(),
            "the program did not end within 20 seconds after its input closed"
        );
        let _ = tokio::time::timeout(Duration::from_secs(5), self.stderr_task).await;
        let stderr =
            String::from_utf8_lossy(&self.stderr.lock().expect("stderr lock")).into_owned();
        (received, stderr)
    }
}

/// Waits until `check` holds, for at most `seconds`. Returns whether it held.
pub async fn eventually<F, Fut>(seconds: u64, mut check: F) -> bool
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = bool>,
{
    let deadline = tokio::time::Instant::now() + Duration::from_secs(seconds);
    loop {
        if check().await {
            return true;
        }
        if tokio::time::Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
}
