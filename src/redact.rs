// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The last line of defence for the game's passphrase: nothing that leaves the process
//! may hold it.
//!
//! The server never puts the passphrase into an answer or a log line on purpose. A
//! [`Redactor`] makes sure it cannot happen by accident either, for example when something
//! that is not the game echoes the `authorization` header back in an error message. Every
//! secret the process loads is registered here, and every tool answer and every log line
//! passes through [`Redactor::scrub`] before it is written.
//!
//! Two things could let a secret slip past a plain search, and each is covered:
//!
//! - **Escaping.** Text that is formatted with `{:?}` or put into JSON has its quotes and
//!   backslashes escaped, and text can be escaped more than once on its way out. Every
//!   escaped form of a secret, up to [`ESCAPE_ROUNDS`] rounds, is removed like the secret
//!   itself, and the values of a JSON answer are scrubbed before they are written as
//!   JSON ([`Redactor::scrub_value`]).
//! - **Cutting.** Text that is cut to a length can end in the first half of a secret,
//!   which no search for the whole secret finds. Text from outside is therefore scrubbed
//!   first and cut afterwards ([`Redactor::scrub_then_clip`]).
//!
//! Only a whole secret is ever removed, never a part of one. What is removed can be seen in
//! the answer, and an agent may write any text that an answer repeats: a rule that removed
//! parts would tell it which parts are right.

use std::sync::{Arc, Mutex};

use serde_json::Value;
use zeroize::Zeroizing;

use crate::tool::clip;

/// What replaces a secret that was found in a text.
pub const REMOVED: &str = "[passphrase removed]";

/// How many times in a row a secret may have been escaped and is still found.
pub const ESCAPE_ROUNDS: usize = 2;

/// Knows the secrets of this process and removes them from texts.
#[derive(Clone, Default)]
pub struct Redactor {
    /// Every form to remove: each secret as it is and as escaping leaves it. Longest first.
    forms: Arc<Mutex<Vec<Zeroizing<String>>>>,
}

/// The text between the quotes of a JSON string that holds `text`.
fn json_escaped(text: &str) -> String {
    let quoted = serde_json::to_string(text).unwrap_or_default();
    quoted
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(&quoted)
        .to_owned()
}

/// The text between the quotes of `{:?}` for `text`.
fn debug_escaped(text: &str) -> String {
    let quoted = format!("{text:?}");
    quoted
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(&quoted)
        .to_owned()
}

/// `secret` and every form that up to [`ESCAPE_ROUNDS`] rounds of escaping give it: as a
/// JSON string, as `{:?}` shows it, and as Rust's two escaping functions write it.
fn forms_of(secret: &str) -> Vec<Zeroizing<String>> {
    let mut all = vec![Zeroizing::new(secret.to_owned())];
    let mut last_round = 0..all.len();
    for _ in 0..ESCAPE_ROUNDS {
        let before = all.len();
        for index in last_round.clone() {
            let escaped = [
                json_escaped(&all[index]),
                debug_escaped(&all[index]),
                all[index].escape_debug().to_string(),
                all[index].escape_default().to_string(),
            ];
            for form in escaped {
                let form = Zeroizing::new(form);
                if !all.contains(&form) {
                    all.push(form);
                }
            }
        }
        last_round = before..all.len();
    }
    all
}

impl Redactor {
    /// A redactor that knows no secret yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a secret. Both the text as given and its trimmed form are removed from
    /// then on, also where they stand escaped. Blank text is ignored.
    pub fn add(&self, secret: &str) {
        let Ok(mut forms) = self.forms.lock() else {
            return;
        };
        for text in [secret, secret.trim()] {
            // Text of blanks only is no secret, and removing it would remove every blank.
            if text.trim().is_empty() {
                continue;
            }
            for form in forms_of(text) {
                if !forms.contains(&form) {
                    forms.push(form);
                }
            }
        }
        // Longest first, so that a secret is removed whole.
        forms.sort_by_key(|known| std::cmp::Reverse(known.len()));
    }

    /// Returns `text` with every registered secret replaced by [`REMOVED`], also where it
    /// stands escaped. A part of a secret stays, on purpose: see the top of this file.
    pub fn scrub(&self, text: &str) -> String {
        let Ok(forms) = self.forms.lock() else {
            // A poisoned lock must not let a secret through.
            return REMOVED.to_owned();
        };
        let mut scrubbed = text.to_owned();
        for form in forms.iter() {
            if scrubbed.contains(form.as_str()) {
                scrubbed = scrubbed.replace(form.as_str(), REMOVED);
            }
        }
        scrubbed
    }

    /// Scrubs `text`, then cuts it to at most `max` characters. This is the order for
    /// every text that comes from outside the server: a text that is cut first can end
    /// in the middle of a secret.
    pub fn scrub_then_clip(&self, text: &str, max: usize) -> String {
        clip(&self.scrub(text), max)
    }

    /// Scrubs every text inside a JSON value, keys included, before the value is written
    /// as JSON: there a secret is still in one piece and not yet escaped.
    pub fn scrub_value(&self, value: &mut Value) {
        match value {
            Value::String(text) => {
                let scrubbed = self.scrub(text);
                if scrubbed != *text {
                    *text = scrubbed;
                }
            }
            Value::Array(items) => items.iter_mut().for_each(|item| self.scrub_value(item)),
            Value::Object(map) => {
                let dirty: Vec<String> = map
                    .keys()
                    .filter(|key| self.scrub(key) != **key)
                    .cloned()
                    .collect();
                for key in dirty {
                    if let Some(item) = map.remove(&key) {
                        map.insert(self.scrub(&key), item);
                    }
                }
                map.values_mut().for_each(|item| self.scrub_value(item));
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }
}

impl std::fmt::Debug for Redactor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Redactor(..)")
    }
}

/// A writer that scrubs everything written to it before passing it on. Used for the log.
pub struct ScrubbedWriter<W> {
    inner: W,
    redactor: Redactor,
}

impl<W> ScrubbedWriter<W> {
    /// Wraps `inner`.
    pub fn new(inner: W, redactor: Redactor) -> Self {
        Self { inner, redactor }
    }
}

impl<W: std::io::Write> std::io::Write for ScrubbedWriter<W> {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        let text = String::from_utf8_lossy(buffer);
        self.inner
            .write_all(self.redactor.scrub(&text).as_bytes())?;
        Ok(buffer.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn blank_text_is_no_secret() {
        let redactor = Redactor::new();
        for blank in ["", " ", "   ", "\t\n"] {
            redactor.add(blank);
        }
        let text = "a b   c\td\n";
        assert_eq!(redactor.scrub(text), text);
    }

    #[test]
    fn a_registered_secret_is_removed_everywhere() {
        let redactor = Redactor::new();
        redactor.add("  pilot-vanguard-missile \n");
        let scrubbed = redactor.scrub("error: Bearer pilot-vanguard-missile was refused");
        assert_eq!(scrubbed, format!("error: Bearer {REMOVED} was refused"));
    }

    #[test]
    fn the_json_escaped_form_is_removed_too() {
        let redactor = Redactor::new();
        redactor.add(r#"say "hi"\now"#);
        let json = serde_json::json!({ "message": r#"got say "hi"\now back"# }).to_string();
        assert!(!redactor.scrub(&json).contains("hi"), "{json}");
    }

    #[test]
    fn a_secret_that_was_escaped_twice_or_shown_with_debug_is_removed() {
        let secret = r#"k"zz\w0rd 'q'"#;
        let redactor = Redactor::new();
        redactor.add(secret);
        // As `{:?}` shows it, and then put into JSON: escaped twice.
        let shown = format!("status: {:?}", format!("Bearer {secret}"));
        let twice = serde_json::json!({ "last_error": shown }).to_string();
        // As a JSON text inside a JSON text.
        let nested = serde_json::json!({ "outer": serde_json::json!({ "m": secret }).to_string() })
            .to_string();
        for text in [
            secret.to_owned(),
            format!("{secret:?}"),
            secret.escape_debug().to_string(),
            secret.escape_default().to_string(),
            shown,
            twice,
            nested,
        ] {
            let scrubbed = redactor.scrub(&text);
            assert!(scrubbed.contains(REMOVED), "{text} -> {scrubbed}");
            for part in ["zz", "w0rd", "q"] {
                assert!(!scrubbed.contains(part), "{text} -> {scrubbed}");
            }
        }
    }

    #[test]
    fn text_is_scrubbed_before_it_is_cut() {
        let secret = "quasar-lantern-0427-meridian";
        let redactor = Redactor::new();
        redactor.add(secret);
        // The secret starts before the cut and ends after it, wherever the cut is.
        for lead in 0..40 {
            let text = format!("{}Bearer {secret} was refused", "x".repeat(lead));
            let cut = redactor.scrub_then_clip(&text, 30);
            for length in 4..=secret.len() {
                // The message says where, and never shows the text: a part of a secret would
                // be in it, also of a made-up one.
                assert!(
                    !cut.contains(&secret[..length]),
                    "with {lead} letters before it, {length} letters of the secret are left"
                );
            }
        }
    }

    #[test]
    fn a_part_of_a_secret_is_never_told_apart_from_other_text() {
        // Whoever writes a text that an answer repeats must not learn from the answer that
        // a part of it is right: they could find the whole secret letter by letter.
        let secret = "quasar-lantern-0427-meridian";
        let redactor = Redactor::new();
        redactor.add(secret);
        for length in 1..secret.len() {
            for part in [&secret[..length], &secret[length..]] {
                for text in [
                    part.to_owned(),
                    format!("{part}…"),
                    format!("…{part}"),
                    format!("Bearer {part}… and more"),
                    format!("{part}..."),
                    format!("\"{part}\""),
                ] {
                    assert_eq!(redactor.scrub(&text), text);
                    let mut value = serde_json::json!({ text.clone(): [text.clone()] });
                    let before = value.clone();
                    redactor.scrub_value(&mut value);
                    assert_eq!(value, before);
                }
            }
        }
    }

    #[test]
    fn a_json_value_is_scrubbed_before_it_is_written() {
        let secret = r#"say "hi"\now"#;
        let redactor = Redactor::new();
        redactor.add(secret);
        let mut value = serde_json::json!({
            "message": format!("got {secret} back"),
            "list": [secret, 1, null, {"deep": format!("{secret:?}")}],
            secret: true,
        });
        redactor.scrub_value(&mut value);
        let written = value.to_string();
        assert!(!written.contains("hi"), "{written}");
        assert_eq!(value["message"], format!("got {REMOVED} back"));
        assert_eq!(value[REMOVED], true);
        assert_eq!(value["list"][1], 1);
    }

    #[test]
    fn nothing_is_changed_without_secrets_and_blank_is_ignored() {
        let redactor = Redactor::new();
        redactor.add("   ");
        assert_eq!(redactor.scrub("plain text"), "plain text");
    }

    #[test]
    fn the_writer_scrubs_what_passes_through() {
        let redactor = Redactor::new();
        redactor.add("hunter2-hunter2");
        let mut writer = ScrubbedWriter::new(Vec::new(), redactor);
        writer
            .write_all(b"WARN refused hunter2-hunter2\n")
            .expect("writes to memory");
        let written = String::from_utf8(writer.inner).expect("utf-8");
        assert_eq!(written, format!("WARN refused {REMOVED}\n"));
    }
}
