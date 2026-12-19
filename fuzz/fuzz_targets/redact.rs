// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! Fuzz target for the redactor, `src/redact.rs`.
//!
//! Once a secret is registered, no text that passes through the redactor holds it: not as
//! it is, not escaped up to two times, and not the part of it that a cut left. The text
//! around the secret is made up by the fuzzer too.
//!
//! The secrets are what the game accepts as a passphrase (CIG's
//! `docs/telemetry-service.md`): 1 to 128 printable ASCII characters, with no space at
//! either end. Blanks are added around a secret at times, because the redactor is to trim
//! what it is given. A secret that the marker `[passphrase removed]` itself contains is
//! left out: there the marker cannot be told apart from the secret.

#![no_main]

use std::{collections::BTreeSet, io::Write};

use libfuzzer_sys::{arbitrary, fuzz_target};
use sc_blackbox_mcp::{
    redact::{Redactor, ScrubbedWriter, REMOVED},
    tool::clip,
};
use serde_json::{Map, Value};

/// The longest passphrase the game accepts.
const LONGEST: usize = 128;

/// The shortest beginning of a secret that the redactor removes in front of an ellipsis
/// (`SHORTEST_BEGINNING` in `src/redact.rs`). A shorter one stays, on purpose.
const SHORTEST_BEGINNING: usize = 4;

/// Blanks that may stand around the secret when it is registered.
const BLANKS: [&str; 5] = ["", " ", "\n", " \t", "\r\n "];

/// The ways of escaping that `src/redact.rs` covers, and none.
const WAYS: u8 = 5;

#[derive(Debug, arbitrary::Arbitrary)]
struct Input {
    /// Becomes the secret: each byte one printable ASCII character.
    secret: Vec<u8>,
    /// Which blanks stand before and after the secret when it is registered.
    blanks: u8,
    /// How the secret stands in the text: escaped up to two times.
    escapes: [u8; 2],
    /// Whether the secret stands in the text with its blanks.
    padded_in_text: bool,
    /// The text before and after the secret.
    before: String,
    after: String,
    /// Where a text is cut, in characters.
    room: u16,
    /// Whether bytes that are not UTF-8 stand beside the secret in what is written to the
    /// log.
    broken_bytes: bool,
}

/// `text` escaped in one of the ways that `src/redact.rs` covers, or not at all.
fn escape(text: &str, way: u8) -> String {
    match way % WAYS {
        0 => text.to_owned(),
        1 => unquote(&serde_json::to_string(text).expect("a string is JSON")),
        2 => unquote(&format!("{text:?}")),
        3 => text.escape_debug().to_string(),
        _ => text.escape_default().to_string(),
    }
}

/// The text between the quotes.
fn unquote(quoted: &str) -> String {
    quoted[1..quoted.len() - 1].to_owned()
}

/// Every form that up to two rounds of escaping give `text`.
fn forms(text: &str) -> Vec<String> {
    let mut all = Vec::new();
    for first in 0..WAYS {
        for second in 0..WAYS {
            all.push(escape(&escape(text, first), second));
        }
    }
    all
}

/// Fails when one of `needles` stands in `out` outside the markers that replaced a secret.
/// Each needle comes with its name. The message shows the name only, never a secret: the
/// input that the fuzzer saves holds everything needed to see it again.
fn assert_removed(out: &str, needles: &[(&str, &str)], what: &str) {
    for piece in out.split(REMOVED) {
        for (name, needle) in needles {
            assert!(
                !piece.contains(needle),
                "{what}: {name} is still in the output"
            );
        }
    }
}

/// Every key and every string in `value`.
fn texts(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::String(text) => found.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| texts(item, found)),
        Value::Object(map) => {
            for (key, item) in map {
                found.push(key.clone());
                texts(item, found);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

fuzz_target!(|input: Input| {
    let printable: String = input
        .secret
        .iter()
        .take(LONGEST)
        .map(|byte| char::from(b' ' + byte % 95))
        .collect();
    let secret = printable.trim();
    if secret.is_empty() || REMOVED.contains(secret) {
        return;
    }
    let blank_before = BLANKS[usize::from(input.blanks % 5)];
    let blank_after = BLANKS[usize::from(input.blanks / 5 % 5)];
    let registered = format!("{blank_before}{secret}{blank_after}");
    let redactor = Redactor::new();
    redactor.add(&registered);

    let base = if input.padded_in_text {
        registered.as_str()
    } else {
        secret
    };
    let form = escape(&escape(base, input.escapes[0]), input.escapes[1]);
    let needles = [
        ("the secret as it stands in the text", form.as_str()),
        ("the secret", secret),
        ("the secret with its blanks", registered.as_str()),
    ];

    // 1. Any text around the secret: nothing of what was registered is left.
    let text = format!("{}{form}{}", input.before, input.after);
    let room = usize::from(input.room) % (text.chars().count() + 2);
    assert_removed(&redactor.scrub(&text), &needles, "scrub");
    assert_eq!(
        redactor.scrub_then_clip(&text, room),
        clip(&redactor.scrub(&text), room),
        "scrub_then_clip scrubs first and cuts afterwards"
    );

    let mut value = Value::Object(Map::from_iter([
        (
            text.clone(),
            Value::Array(vec![
                Value::String(text.clone()),
                Value::from(1),
                Value::Null,
                Value::Object(Map::from_iter([(
                    "deep".to_owned(),
                    Value::String(text.clone()),
                )])),
            ]),
        ),
        ("message".to_owned(), Value::String(text.clone())),
    ]));
    redactor.scrub_value(&mut value);
    let mut found = Vec::new();
    texts(&value, &mut found);
    for text in &found {
        assert_removed(text, &needles, "scrub_value");
    }

    let mut bytes = input.before.clone().into_bytes();
    if input.broken_bytes {
        bytes.push(0xC3);
    }
    bytes.extend_from_slice(form.as_bytes());
    if input.broken_bytes {
        bytes.push(0xFF);
    }
    bytes.extend_from_slice(input.after.as_bytes());
    let mut log = Vec::new();
    ScrubbedWriter::new(&mut log, redactor.clone())
        .write_all(&bytes)
        .expect("writes to memory");
    let log = String::from_utf8(log).expect("the writer writes UTF-8");
    assert_removed(&log, &needles, "ScrubbedWriter");

    // 2. Text around the secret that has none of the characters of any of its forms, and
    // no ellipsis: then exactly the marker stands where the secret stood.
    let mut theirs: BTreeSet<char> = BTreeSet::from(['…']);
    let mut all_forms = forms(&registered);
    all_forms.extend(forms(secret));
    for one in &all_forms {
        theirs.extend(one.chars());
    }
    let without_theirs = |text: &str| -> String {
        text.chars()
            .filter(|character| !theirs.contains(character))
            .collect()
    };
    let (before, after) = (without_theirs(&input.before), without_theirs(&input.after));
    let text = format!("{before}{form}{after}");
    let expected = format!("{before}{REMOVED}{after}");
    assert_eq!(redactor.scrub(&text), expected, "scrub");
    let room = usize::from(input.room) % (text.chars().count() + 2);
    assert_eq!(
        redactor.scrub_then_clip(&text, room),
        clip(&expected, room),
        "scrub_then_clip"
    );

    // 3. The same text, cut before it was scrubbed. What the cut left of the secret is
    // removed when it is at least SHORTEST_BEGINNING characters.
    let cut = clip(&text, room);
    let scrubbed = redactor.scrub(&cut);
    let before_chars = before.chars().count();
    let form_chars = form.chars().count();
    // A form that starts with the end of the marker would be taken for a cut secret where
    // the marker stands right before the ellipsis. That only spoils the marker.
    let starts_like_the_marker_ends = all_forms
        .iter()
        .any(|one| (SHORTEST_BEGINNING..one.len()).any(|length| REMOVED.ends_with(&one[..length])));
    // A shorter form inside this one, such as the secret inside the secret with its
    // blanks, is removed first from a beginning that holds it. What stays beside the
    // marker then is a blank or an escape, not the secret.
    let holds_a_shorter_form = all_forms
        .iter()
        .any(|one| one.len() < form.len() && form.contains(one.as_str()));
    if text.chars().count() <= room {
        assert_eq!(scrubbed, expected, "not cut");
    } else if room <= before_chars {
        assert_eq!(scrubbed, cut, "cut before the secret");
    } else if room - before_chars >= form_chars {
        let kept_after: String = after
            .chars()
            .take(room - before_chars - form_chars)
            .collect();
        if !kept_after.is_empty() || !starts_like_the_marker_ends {
            assert_eq!(
                scrubbed,
                format!("{before}{REMOVED}{kept_after}…"),
                "cut after the secret"
            );
        }
    } else if room - before_chars >= SHORTEST_BEGINNING && !holds_a_shorter_form {
        assert_eq!(scrubbed, format!("{before}{REMOVED}…"), "cut in the secret");
    }
});
