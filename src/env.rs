// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! What the person switched on when starting the server, and the services tools share.
//!
//! An [`Env`] is built once, by `main` for the real program and by each test for itself.
//! It holds the two switches of the command line (`--live`, `--live-actions`), the key
//! store, the confirmation window, the passphrase from the environment variable, and the
//! way to the game's own profile (the person's choice and the places to look).
//!
//! The switches are fixed for the life of the process. No tool can change them: only the
//! person can, by starting the server again with other arguments.

use std::{
    fmt,
    net::{Ipv4Addr, Ipv6Addr},
    sync::Arc,
};

use crate::{
    confirm::Confirm,
    game_profile::{self, PlacesFn, ProfileLookup},
    redact::Redactor,
    secrets::{Secret, SecretStore},
    settings::SettingsFile,
};

/// Where the game's telemetry service listens by default.
pub const DEFAULT_GAME_ADDRESS: &str = "127.0.0.1:2942";

/// The settings and services of one server process.
pub struct Env {
    /// `--live`: the person allows connections to a real game.
    pub live: bool,
    /// `--live-actions`: the person allows actions to be sent to a real game, each one
    /// after a confirmation window.
    pub live_actions: bool,
    /// `--game-address`: where the person says the game listens, when that is not the
    /// default. Without it, the game is reached only at the default address.
    pub game_address: Option<String>,
    /// The confirmation window.
    pub confirm: Arc<dyn Confirm>,
    /// The key store that holds the game's passphrase.
    pub secrets: Arc<dyn SecretStore>,
    /// The passphrase from the environment variable, if it was set at start.
    pub env_passphrase: Option<Secret>,
    /// What `setup` remembers: whether the person chose the game's own profile as the
    /// source of the passphrase. Read at every connection to a game.
    pub settings: SettingsFile,
    /// The places to look for the game's profile.
    pub game_places: PlacesFn,
    /// Removes the game's passphrase from everything that leaves the process.
    pub redactor: Redactor,
}

impl Env {
    /// The settings of a fresh install: no real game, no actions against one.
    pub fn new(confirm: Arc<dyn Confirm>, secrets: Arc<dyn SecretStore>) -> Self {
        Self {
            live: false,
            live_actions: false,
            game_address: None,
            confirm,
            secrets,
            env_passphrase: None,
            settings: SettingsFile::unavailable("this server was built without a settings file"),
            game_places: game_profile::no_places(),
            redactor: Redactor::new(),
        }
    }

    /// Sets where the person's choice is kept and where the game's profile is looked for.
    pub fn with_game_profile(mut self, settings: SettingsFile, places: PlacesFn) -> Self {
        self.settings = settings;
        self.game_places = places;
        self
    }

    /// The passphrase of the game's own profile for the game at `address`, if the person
    /// chose that source. Reads the choice and the game's file now; without the choice
    /// nothing of the game is read. For a game on another device only a named folder is
    /// looked into: a game on this computer is another game.
    pub fn game_profile(&self, address: &str) -> ProfileLookup {
        game_profile::look_up(
            &self.settings,
            &self.game_places,
            &self.redactor,
            is_loopback(address),
        )
    }

    /// Sets the passphrase that came from the environment variable and registers it with
    /// the redactor. Blank text counts as not set.
    pub fn with_env_passphrase(mut self, passphrase: Option<Secret>) -> Self {
        self.env_passphrase = passphrase.filter(|secret| !secret.expose().trim().is_empty());
        if let Some(secret) = &self.env_passphrase {
            self.redactor.add(secret.expose());
        }
        self
    }

    /// The address a game is reached at when a caller names none: the one the person named
    /// with `--game-address`, or the game's default.
    pub fn default_game_address(&self) -> String {
        self.named_game_address()
            .map(|address| address.to_string())
            .unwrap_or_else(|| DEFAULT_GAME_ADDRESS.to_owned())
    }

    /// Whether the game's passphrase may be sent to `address`: exactly
    /// [`DEFAULT_GAME_ADDRESS`], `127.0.0.1:2942`, or exactly the address the person named
    /// with `--game-address`.
    ///
    /// Any other address is refused, also on this computer: a caller that could pick the
    /// port could point the passphrase at a listener of its own. Another address of this
    /// computer, such as `[::1]` or `127.0.0.2`, is not the game's address either, and
    /// where `localhost` leads depends on how the system resolves the name. Those count
    /// only when the person named them.
    pub fn allows_game_address(&self, address: &GameAddress) -> bool {
        self.is_named_game_address(address) || address.is_default_game_address()
    }

    /// The address the person named with `--game-address`, when it is not the game's
    /// default: the passphrase may go there too.
    pub fn other_named_game_address(&self) -> Option<String> {
        self.named_game_address()
            .filter(|address| !address.is_default_game_address())
            .map(|address| address.to_string())
    }

    /// Whether `address` may be probed. A probe sends no passphrase, so every address on
    /// this computer is allowed, and the one the person named with `--game-address`.
    pub fn allows_probe_address(&self, address: &GameAddress) -> bool {
        self.is_named_game_address(address) || address.is_loopback()
    }

    fn named_game_address(&self) -> Option<GameAddress> {
        parse_address(self.game_address.as_deref()?).ok()
    }

    fn is_named_game_address(&self, address: &GameAddress) -> bool {
        self.named_game_address().as_ref() == Some(address)
    }
}

/// The port of [`DEFAULT_GAME_ADDRESS`].
const DEFAULT_GAME_PORT: u16 = 2942;

/// The longest host name the Domain Name System allows.
const HOST_NAME_MAX: usize = 253;

/// The host of a telemetry address.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Host {
    V4(Ipv4Addr),
    V6(Ipv6Addr),
    /// A name, in lower case.
    Name(String),
}

/// A telemetry address that was read in full: a host and a port, and nothing else.
///
/// Everything this server decides about an address (is it this computer, is it the one
/// the person named) is decided from these two parts, and the SDK's client is handed
/// the text built from them, never the text a caller wrote. So what is checked is what
/// is dialled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameAddress {
    host: Host,
    port: u16,
}

impl GameAddress {
    /// The port.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Whether this is [`DEFAULT_GAME_ADDRESS`], `127.0.0.1:2942`, and no other way of
    /// writing an address of this computer.
    pub fn is_default_game_address(&self) -> bool {
        self.host == Host::V4(Ipv4Addr::LOCALHOST) && self.port == DEFAULT_GAME_PORT
    }

    /// Whether the address names this computer: a loopback IP address, or `localhost`.
    pub fn is_loopback(&self) -> bool {
        match &self.host {
            Host::V4(ip) => ip.is_loopback(),
            Host::V6(ip) => ip.is_loopback(),
            Host::Name(name) => name == "localhost",
        }
    }
}

impl fmt::Display for GameAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.host {
            Host::V4(ip) => write!(f, "{ip}:{}", self.port),
            Host::V6(ip) => write!(f, "[{ip}]:{}", self.port),
            Host::Name(name) => write!(f, "{name}:{}", self.port),
        }
    }
}

/// Reads an address of the telemetry service: `host:port`, with or without `http://` in
/// front. The error is the text to show.
///
/// The host is an IP address (IPv6 in square brackets) or a host name; the port is a
/// number from 1 to 65535. Anything more is refused: a path, a query, a user name, a
/// space. An `https://` address is refused because the game's telemetry service does
/// not use encryption (CIG's docs/telemetry-service.md says so).
pub fn parse_address(text: &str) -> Result<GameAddress, String> {
    let trimmed = text.trim();
    let rest = match trimmed.split_once("://") {
        None => trimmed,
        Some(("http", rest)) => rest,
        Some((scheme, _)) if scheme.eq_ignore_ascii_case("https") => {
            return Err(
                "An https:// address cannot be used: the game's telemetry service does not \
                 use encryption. Write the address as host:port, for example 127.0.0.1:2942."
                    .to_owned(),
            )
        }
        Some(_) => {
            return Err(
                "The address must be host:port, for example 127.0.0.1:2942. Only an http:// \
                 prefix is allowed before it."
                    .to_owned(),
            )
        }
    };
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    let not_an_address = || {
        let shown: String = trimmed.chars().take(80).collect();
        format!(
            "\"{shown}\" is not an address of the form host:port, for example 127.0.0.1:2942. \
             The host is a name or an IP address (IPv6 in square brackets) and the port is a \
             number from 1 to 65535; nothing may come before or after them."
        )
    };
    let (host, port) = rest.rsplit_once(':').ok_or_else(not_an_address)?;
    let digits_only =
        !port.is_empty() && port.len() <= 5 && port.bytes().all(|b| b.is_ascii_digit());
    let port = match port.parse::<u16>() {
        Ok(port) if digits_only && port != 0 => port,
        _ => return Err(not_an_address()),
    };
    let host = if let Some(inside) = host.strip_prefix('[') {
        let inside = inside.strip_suffix(']').ok_or_else(not_an_address)?;
        Host::V6(inside.parse().map_err(|_| not_an_address())?)
    } else if let Ok(ip) = host.parse::<Ipv4Addr>() {
        Host::V4(ip)
    } else if is_host_name(host) {
        Host::Name(host.to_ascii_lowercase())
    } else {
        return Err(not_an_address());
    };
    Ok(GameAddress { host, port })
}

/// Whether `host` is a host name: labels of letters, digits and hyphens with dots
/// between them. A name whose last label is a number is refused: resolvers read such a
/// name as an IP address written in another way, and the four-number form is the one
/// this server reads.
fn is_host_name(host: &str) -> bool {
    let label = |label: &str| {
        !label.is_empty()
            && label.len() <= 63
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !label.starts_with('-')
            && !label.ends_with('-')
    };
    let numeric = |label: &str| {
        label.bytes().all(|b| b.is_ascii_digit())
            || label.starts_with("0x")
            || label.starts_with("0X")
    };
    host.len() <= HOST_NAME_MAX
        && host.split('.').all(label)
        && !host.rsplit('.').next().is_some_and(numeric)
}

/// Whether `address` names this computer. Text that is not an address names nothing.
pub fn is_loopback(address: &str) -> bool {
    parse_address(address).is_ok_and(|address| address.is_loopback())
}

/// What to say about a game address on another computer: nothing encrypts the way there.
/// `None` for an address on this computer.
pub fn plain_text_warning(address: &GameAddress) -> Option<String> {
    (!address.is_loopback()).then(|| {
        format!(
            "{address} is not this computer. The connection is not encrypted: the passphrase \
             and the telemetry cross the network as plain text. Use it only on a network you \
             trust."
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(text: &str) -> GameAddress {
        parse_address(text).unwrap_or_else(|refused| panic!("{text}: {refused}"))
    }

    #[test]
    fn loopback_addresses_are_recognised() {
        for text in [
            "127.0.0.1:2942",
            "127.0.0.9:1",
            "localhost:2942",
            "LOCALHOST:2942",
            "[::1]:2942",
            "http://127.0.0.1:2942",
            " 127.0.0.1:2942/ ",
        ] {
            assert!(address(text).is_loopback(), "{text}");
        }
        for text in [
            "192.168.1.20:2942",
            "example.com:2942",
            "127.0.0.1.example.com:2942",
            "localhost.example.com:2942",
            "[::ffff:127.0.0.1]:2942",
        ] {
            assert!(!address(text).is_loopback(), "{text}");
        }
    }

    #[test]
    fn an_address_is_a_host_and_a_port_and_nothing_else() {
        // What is dialled is built from the two parts that were read.
        for (text, rebuilt) in [
            ("127.0.0.1:2942", "127.0.0.1:2942"),
            ("http://127.0.0.1:2942/", "127.0.0.1:2942"),
            ("LocalHost:02942", "localhost:2942"),
            ("[::1]:2942", "[::1]:2942"),
            ("game-pc.home.arpa:65535", "game-pc.home.arpa:65535"),
        ] {
            assert_eq!(address(text).to_string(), rebuilt, "{text}");
        }
        // Text that only begins like an address on this computer is no address at all.
        for text in [
            "127.0.0.1:x@example.invalid",
            "127.0.0.1:2942@example.invalid",
            "127.0.0.1:2942@example.invalid:2942",
            "user@127.0.0.1:2942",
            "127.0.0.1:2942/path",
            "127.0.0.1:2942?x=1",
            "127.0.0.1:2942#x",
            "127.0.0.1 :2942",
            "127.0.0.1:29 42",
            "127.0.0.1:+2942",
            "127.0.0.1:0",
            "127.0.0.1:65536",
            "127.0.0.1:",
            "127.0.0.1",
            ":2942",
            "::1:2942",
            "[::1]",
            "[::1:2942",
            "127.1:2942",
            "2130706433:2942",
            "0x7f.0.0.1:2942",
            "local_host:2942",
            "-host:2942",
            "host.:2942",
            "http://http://127.0.0.1:2942",
            "",
        ] {
            let refused = parse_address(text).expect_err(text);
            assert!(refused.contains("host:port"), "{text}: {refused}");
            assert!(refused.contains("127.0.0.1:2942"), "an example: {refused}");
        }
        let long = format!("{}:2942", "a".repeat(500));
        let refused = parse_address(&long).expect_err("a host name of 500 letters");
        assert!(refused.len() < 400, "the text is cut: {refused}");
    }

    fn env() -> Env {
        struct NoStore;
        impl SecretStore for NoStore {
            fn get(&self) -> Result<Option<Secret>, crate::secrets::SecretError> {
                Ok(None)
            }
            fn set(&self, _passphrase: &Secret) -> Result<(), crate::secrets::SecretError> {
                Ok(())
            }
            fn forget(&self) -> Result<bool, crate::secrets::SecretError> {
                Ok(false)
            }
            fn name(&self) -> String {
                "no store".to_owned()
            }
        }
        struct NoWindow;
        impl Confirm for NoWindow {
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
        Env::new(Arc::new(NoWindow), Arc::new(NoStore))
    }

    #[test]
    fn the_passphrase_goes_only_to_the_default_address_or_the_named_one() {
        let mut env = env();
        for text in [
            "127.0.0.1:2942",
            "http://127.0.0.1:2942/",
            " 127.0.0.1:02942 ",
        ] {
            assert!(env.allows_game_address(&address(text)), "{text}");
        }
        // Another port on this computer could be a listener that is not the game, and so
        // could another address of this computer at the game's port: only the person may
        // name one.
        for text in [
            "127.0.0.1:50000",
            "localhost:2942",
            "LOCALHOST:2942",
            "[::1]:2942",
            "127.0.0.2:2942",
            "127.255.255.254:2942",
            "localhost:2943",
            "192.168.1.20:2942",
        ] {
            assert!(!env.allows_game_address(&address(text)), "{text}");
        }
        assert_eq!(env.default_game_address(), DEFAULT_GAME_ADDRESS);
        assert_eq!(address(DEFAULT_GAME_ADDRESS).port(), DEFAULT_GAME_PORT);
        assert!(address(DEFAULT_GAME_ADDRESS).is_default_game_address());
        assert_eq!(env.other_named_game_address(), None);

        env.game_address = Some("192.168.1.20:4000".to_owned());
        assert!(env.allows_game_address(&address("192.168.1.20:4000")));
        assert!(env.allows_game_address(&address("http://192.168.1.20:4000/")));
        assert!(env.allows_game_address(&address("127.0.0.1:2942")));
        assert!(!env.allows_game_address(&address("192.168.1.20:4001")));
        assert!(!env.allows_game_address(&address("192.168.1.21:4000")));
        assert!(!env.allows_game_address(&address("localhost:2942")));
        assert_eq!(env.default_game_address(), "192.168.1.20:4000");
        assert_eq!(
            env.other_named_game_address().as_deref(),
            Some("192.168.1.20:4000")
        );

        // An address of this computer counts when the person named it, exactly as named.
        env.game_address = Some("localhost:2942".to_owned());
        assert!(env.allows_game_address(&address("localhost:2942")));
        assert!(!env.allows_game_address(&address("[::1]:2942")));
        env.game_address = Some("[::1]:2942".to_owned());
        assert!(env.allows_game_address(&address("[::1]:2942")));
        assert!(!env.allows_game_address(&address("localhost:2942")));
        env.game_address = Some("127.0.0.1:2942".to_owned());
        assert_eq!(env.other_named_game_address(), None);
    }

    #[test]
    fn an_https_address_is_refused() {
        for text in ["127.0.0.1:2942", "http://127.0.0.1:2942", "localhost:2942"] {
            assert!(parse_address(text).is_ok(), "{text}");
        }
        for text in [
            "https://127.0.0.1:2942",
            "HTTPS://game.example:2942",
            " https://x:1",
        ] {
            let refused = parse_address(text).expect_err(text);
            assert!(refused.contains("does not use encryption"), "{refused}");
        }
        for text in [
            "ftp://127.0.0.1:2942",
            "HTTP://127.0.0.1:2942",
            "grpc://x:1",
        ] {
            let refused = parse_address(text).expect_err(text);
            assert!(refused.contains("host:port"), "{refused}");
        }
    }

    #[test]
    fn an_address_on_another_computer_gets_a_warning_about_plain_text() {
        assert_eq!(plain_text_warning(&address("127.0.0.1:2942")), None);
        assert_eq!(plain_text_warning(&address("localhost:4000")), None);
        let warning = plain_text_warning(&address("192.168.1.20:2942")).expect("a warning");
        assert!(warning.starts_with("192.168.1.20:2942 is not this computer."));
        assert!(warning.contains("plain text"));
    }

    #[test]
    fn a_probe_may_go_to_any_address_on_this_computer() {
        let mut env = env();
        assert!(env.allows_probe_address(&address("127.0.0.1:50000")));
        assert!(!env.allows_probe_address(&address("192.168.1.20:2942")));
        env.game_address = Some("192.168.1.20:2942".to_owned());
        assert!(env.allows_probe_address(&address("192.168.1.20:2942")));
    }
}
