// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The passphrase of a real game: where it is kept and how it is read.
//!
//! The passphrase never passes through the assistant. It is no tool argument, and no tool
//! answer, log line, error or panic message holds it. It comes from one of three places,
//! in this order ([`game_passphrase`]):
//!
//! 1. the environment variable [`PASSPHRASE_ENV`], for machines without a key store;
//! 2. the game's own profile on this computer ([`crate::game_profile`]), if the person
//!    chose that in `sc-blackbox-mcp setup`. Nothing is stored then: the game's file is
//!    read each time a connection is made;
//! 3. the system's key store, where `sc-blackbox-mcp setup` puts a passphrase that the
//!    person typed (hidden input): Keychain on macOS, Credential Manager on Windows, the
//!    Secret Service on Linux.
//!
//! The text is held in [`Secret`], whose `Debug` shows nothing, and is wiped from memory
//! when dropped. It is read only at the moment a game connection is made.

use std::fmt;

use sc_telemetry_client::{Passphrase, PassphraseError};
use zeroize::Zeroizing;

use crate::{
    game_profile::{describe_profile, Found, Miss, ProfileLookup},
    redact::Redactor,
    settings::SettingsError,
};

/// The environment variable that can hold the game's passphrase instead of the key store.
pub const PASSPHRASE_ENV: &str = "SC_BLACKBOX_TELEMETRY_PASSPHRASE";

/// The key store entry: service name.
pub const KEYRING_SERVICE: &str = "sc-blackbox-mcp";

/// The key store entry: account name.
pub const KEYRING_ACCOUNT: &str = "telemetry-passphrase";

/// Secret text. `Debug` and `Display` never show it, and the memory is wiped on drop.
#[derive(Clone)]
pub struct Secret(Zeroizing<String>);

impl Secret {
    /// Wraps secret text.
    pub fn new(text: impl Into<String>) -> Self {
        Self(Zeroizing::new(text.into()))
    }

    /// The text, for handing to the SDK's passphrase check or to the key store. Never
    /// format, log or return it.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// Checks the text with the SDK's own rules ([`Passphrase::parse`]). `Ok(None)` means
    /// it is blank.
    pub fn parse(&self) -> Result<Option<Passphrase>, PassphraseError> {
        Passphrase::parse(self.expose())
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(..)")
    }
}

/// Why the key store could not be used. The text never holds a secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretError(pub String);

impl fmt::Display for SecretError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SecretError {}

/// Where the game's passphrase is kept. The real one is [`KeyringStore`]; tests use a
/// stand-in in memory and never touch the system's key store.
pub trait SecretStore: Send + Sync {
    /// The stored passphrase, or `None` when there is none.
    fn get(&self) -> Result<Option<Secret>, SecretError>;

    /// Stores the passphrase, replacing an earlier one.
    fn set(&self, passphrase: &Secret) -> Result<(), SecretError>;

    /// Removes the passphrase. Returns whether there was one.
    fn forget(&self) -> Result<bool, SecretError>;

    /// The store's name for people, such as "the macOS Keychain".
    fn name(&self) -> String;
}

/// The system's key store, through the `keyring` crate.
#[derive(Debug, Default, Clone, Copy)]
pub struct KeyringStore;

impl KeyringStore {
    fn entry() -> Result<keyring::Entry, SecretError> {
        keyring::Entry::new(KEYRING_SERVICE, KEYRING_ACCOUNT).map_err(describe_keyring_error)
    }
}

fn describe_keyring_error(error: keyring::Error) -> SecretError {
    // The keyring crate's messages name the store and the failure, never the secret.
    SecretError(format!("the system's key store could not be used: {error}"))
}

/// Runs key store work on a plain thread of its own and waits for it.
///
/// The key store of some systems is reached through code that must not run on a thread of
/// an async runtime (on Linux the Secret Service is spoken to over D-Bus). A thread of its
/// own keeps that code away from the server's runtime, and turns a crash inside it into an
/// error.
fn off_runtime<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, SecretError> + Send + 'static,
) -> Result<T, SecretError> {
    let thread = std::thread::Builder::new()
        .name("sc-blackbox-keystore".to_owned())
        .spawn(work)
        .map_err(|error| SecretError(format!("the key store could not be asked: {error}")))?;
    let wait = move || {
        thread.join().unwrap_or_else(|_| {
            Err(SecretError(
                "the system's key store stopped unexpectedly".to_owned(),
            ))
        })
    };
    // The key store may wait for the person (macOS asks whether the program may read the
    // entry). On a worker of the server's runtime, the worker's other tasks are handed
    // to another thread for that time, so that the server keeps answering.
    let on_a_worker = tokio::runtime::Handle::try_current().is_ok_and(|runtime| {
        runtime.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread
    });
    if on_a_worker {
        tokio::task::block_in_place(wait)
    } else {
        wait()
    }
}

impl SecretStore for KeyringStore {
    fn get(&self) -> Result<Option<Secret>, SecretError> {
        off_runtime(|| match Self::entry()?.get_password() {
            Ok(text) => Ok(Some(Secret::new(text))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(describe_keyring_error(error)),
        })
    }

    fn set(&self, passphrase: &Secret) -> Result<(), SecretError> {
        let passphrase = Secret::new(passphrase.expose());
        off_runtime(move || {
            Self::entry()?
                .set_password(passphrase.expose())
                .map_err(describe_keyring_error)
        })
    }

    fn forget(&self) -> Result<bool, SecretError> {
        off_runtime(|| match Self::entry()?.delete_credential() {
            Ok(()) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(error) => Err(describe_keyring_error(error)),
        })
    }

    fn name(&self) -> String {
        if cfg!(target_os = "macos") {
            "the macOS Keychain".to_owned()
        } else if cfg!(target_os = "windows") {
            "the Windows Credential Manager".to_owned()
        } else {
            "the system's key store (Secret Service)".to_owned()
        }
    }
}

/// Where a game passphrase came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PassphraseSource {
    /// The environment variable [`PASSPHRASE_ENV`].
    Environment,
    /// The game's own profile on this computer; the text is its channel, such as `LIVE`.
    GameProfile(String),
    /// The system's key store.
    KeyStore,
}

impl PassphraseSource {
    /// The source in words, for answers.
    pub fn describe(&self) -> String {
        match self {
            PassphraseSource::Environment => {
                "the environment variable SC_BLACKBOX_TELEMETRY_PASSPHRASE".to_owned()
            }
            PassphraseSource::GameProfile(channel) => describe_profile(channel),
            PassphraseSource::KeyStore => "the system's key store".to_owned(),
        }
    }
}

/// Why no usable game passphrase was found. No variant holds the passphrase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PassphraseProblem {
    /// No source has one, and the game's profile was not chosen.
    NotStored,
    /// The stored text breaks the SDK's rules.
    Invalid(PassphraseSource, PassphraseError),
    /// The key store failed.
    Store(SecretError),
    /// The game's profile was chosen, it gave nothing, and the key store has none either.
    Profile(Miss),
    /// The settings that hold the person's choice could not be read.
    Settings(SettingsError),
}

/// The game's passphrase and where it came from.
#[derive(Debug, Clone)]
pub struct GamePassphrase {
    /// The passphrase, checked by the SDK.
    pub passphrase: Passphrase,
    /// Where it came from.
    pub source: PassphraseSource,
    /// What was read, when it came from the game's profile.
    pub profile: Option<Found>,
    /// Why the game's profile gave nothing although it was chosen, when the key store's
    /// passphrase was taken in its place.
    pub profile_miss: Option<Miss>,
}

/// Finds the game's passphrase: the environment variable first, then the game's own
/// profile if the person chose that, then the key store.
///
/// A blank environment variable counts as not set. `profile` is called only when the
/// environment variable gave nothing, so the game's file is not read otherwise; the key
/// store is read only when both gave nothing. Whatever is found is registered with
/// `redactor` before anything else happens, so that it can never be written out.
pub fn game_passphrase(
    environment: Option<&Secret>,
    profile: impl FnOnce() -> ProfileLookup,
    store: &dyn SecretStore,
    redactor: &Redactor,
) -> Result<GamePassphrase, PassphraseProblem> {
    if let Some(secret) = environment {
        redactor.add(secret.expose());
        match secret.parse() {
            Ok(Some(passphrase)) => {
                return Ok(GamePassphrase {
                    passphrase,
                    source: PassphraseSource::Environment,
                    profile: None,
                    profile_miss: None,
                })
            }
            Ok(None) => {}
            Err(error) => {
                return Err(PassphraseProblem::Invalid(
                    PassphraseSource::Environment,
                    error,
                ))
            }
        }
    }
    let profile_miss = match profile() {
        ProfileLookup::NotChosen => None,
        ProfileLookup::Found(found) => {
            return Ok(GamePassphrase {
                passphrase: found.passphrase().clone(),
                source: PassphraseSource::GameProfile(found.channel.clone()),
                profile: Some(found),
                profile_miss: None,
            })
        }
        ProfileLookup::Missed(miss) => Some(miss),
        ProfileLookup::Unknown(error) => return Err(PassphraseProblem::Settings(error)),
    };
    // A passphrase typed earlier is the fall-back when the game's profile gives nothing.
    let nothing = |profile_miss: Option<Miss>| match profile_miss {
        Some(miss) => PassphraseProblem::Profile(miss),
        None => PassphraseProblem::NotStored,
    };
    match store.get().map_err(PassphraseProblem::Store)? {
        None => Err(nothing(profile_miss)),
        Some(secret) => {
            redactor.add(secret.expose());
            match secret.parse() {
                Ok(Some(passphrase)) => Ok(GamePassphrase {
                    passphrase,
                    source: PassphraseSource::KeyStore,
                    profile: None,
                    profile_miss,
                }),
                Ok(None) => Err(nothing(profile_miss)),
                Err(error) => Err(PassphraseProblem::Invalid(
                    PassphraseSource::KeyStore,
                    error,
                )),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn waiting_for_the_key_store_does_not_hold_up_the_other_tasks() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::time::Duration;

        // One worker, as the smallest runtime has: a task that ticks, and a task that
        // waits for a slow key store.
        let ticks = std::sync::Arc::new(AtomicUsize::new(0));
        let counting = ticks.clone();
        let ticker = tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(10)).await;
                counting.fetch_add(1, Ordering::Relaxed);
            }
        });
        let (answer, ticked) = tokio::spawn(async move {
            let before = ticks.load(Ordering::Relaxed);
            let answer = off_runtime(|| {
                std::thread::sleep(Duration::from_millis(400));
                Ok(7)
            });
            (answer, ticks.load(Ordering::Relaxed) - before)
        })
        .await
        .expect("the task ends");
        ticker.abort();
        assert_eq!(answer.map_err(|error| error.0), Ok(7));
        assert!(
            ticked >= 5,
            "the other task ran {ticked} times while the key store was waited for"
        );
    }

    #[test]
    fn the_key_store_thread_works_without_a_runtime_and_survives_a_crash() {
        assert_eq!(off_runtime(|| Ok(7)).map_err(|error| error.0), Ok(7));
        let crashed = off_runtime(|| -> Result<u8, SecretError> { panic!("made up") });
        assert_eq!(
            crashed.map_err(|error| error.0),
            Err("the system's key store stopped unexpectedly".to_owned())
        );
    }

    #[test]
    fn debug_of_a_secret_shows_nothing() {
        let secret = Secret::new("pilot-vanguard-missile");
        assert_eq!(format!("{secret:?}"), "Secret(..)");
    }

    #[test]
    fn problems_never_carry_the_text() {
        let secret = Secret::new("pilot-vänguard-secret");
        let error = secret.parse().expect_err("not printable ASCII");
        let problem = PassphraseProblem::Invalid(PassphraseSource::Environment, error);
        assert!(!format!("{problem:?}").contains("guard"));
    }
}
