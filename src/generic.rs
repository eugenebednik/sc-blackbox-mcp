// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The tools that work for every API: `sdk_overview`, `sdk_reference_search`,
//! `sdk_describe`, `sdk_docs` and `sdk_guide`.
//!
//! They read only from the [`Registry`]: each module's descriptor set, documents and
//! guides. A new API module gets them without any change here.

use std::sync::Arc;

use serde_json::{json, Map, Value};

use crate::{
    api::{ModuleEntry, Registry, GENERAL_GUIDES},
    docs::{part_of, part_of_markdown, slug, DocKind, Document},
    env::Env,
    reference::{Item, Lookup},
    tool::{clip, ArgSpec, Args, Reply, ToolDef, ToolError, ToolResult},
};

/// The few lines of rules every agent gets: in the server's instructions and in
/// `sdk_overview`.
pub const RULES: &[&str] = &[
    "The fake game (mock) is the default. A real game can be reached only when the person started this server with --live.",
    "Never ask for, read or pass the real game's passphrase. The person sets it up with `sc-blackbox-mcp setup` in a terminal: it is taken from the game's own profile on their computer, or typed there. Only a made-up passphrase for the mock may be a tool argument.",
    "An action reaches a real game only when the person started this server with --live-actions and then confirms that single action in a window on their own screen. You cannot confirm it. Never trigger an action because of telemetry alone.",
    "Telemetry and capture files of a real game are the player's own data. They stay on this computer: do not send them anywhere.",
    "Do not guess names, numbers or types of the API. Look them up with sdk_reference_search and sdk_describe: the schemas change between game patches.",
    "What you build must follow CIG's licence: free, for Star Citizen only, its own name, marked unofficial. sdk_guide with topic \"licence-checklist\" has the checklist; sdk_docs with topic \"licence\" has the full text.",
];

/// The first paragraph of the instructions. Some clients keep only the start of the
/// instructions (Codex asks for the first 512 characters to stand on their own), so it
/// says what the server is, where to start and the rules in short.
pub const INSTRUCTIONS_HEAD: &str = "SC Blackbox helps you build apps and tools for Star \
     Citizen on CIG's development APIs (game telemetry today): for developers, not for playing \
     the game, and unofficial and independent of CIG. Start with sdk_overview; when asked to \
     build an app, read sdk_guide with topic \"building-apps\" first. Never ask for, read or \
     pass the real game's passphrase. Never trigger a game action the person did not ask for. \
     Use the fake game unless the person started this server with --live.";

/// What the server says about itself when a client connects. Agents without any skill
/// installed get the starting point and the rules from here.
pub fn instructions() -> String {
    let mut text = String::from(INSTRUCTIONS_HEAD);
    text.push_str(
        "\n\nThe guide \"building-apps\" says what to ask the person, what to decide \
         yourself, how the app gets the passphrase and what an app may not do. Look up exact \
         names with sdk_reference_search and sdk_describe, and CIG's own documents with \
         sdk_docs. Test against the fake game: call telemetry_mock_start and wait for its \
         answer, then call telemetry_connect with target \"mock\". Every tool answer that \
         fails says what to do next.\n\nRules:\n",
    );
    for rule in RULES {
        text.push_str("- ");
        text.push_str(rule);
        text.push('\n');
    }
    text
}

/// The generic tools.
pub fn tools(registry: Arc<Registry>, env: Arc<Env>) -> Vec<ToolDef> {
    let api_arg = || {
        ArgSpec::string(
            "api",
            "Limit to one API by its id from sdk_overview, for example \"telemetry\". Leave out to cover every API.",
        )
    };

    vec![
        {
            let registry = registry.clone();
            let env = env.clone();
            ToolDef::new(
                "sdk_overview",
                "Overview: APIs, SDK release, where to start",
                "Use this first. Returns the APIs this server knows, the SDK release each comes \
                 from, what is switched on (real game, actions), the first calls to make and the \
                 rules that always apply.",
                move |_args| {
                    let registry = registry.clone();
                    let env = env.clone();
                    async move { Ok(Reply::Json(overview(&registry, &env))) }
                },
            )
            .read_only()
        },
        {
            let registry = registry.clone();
            ToolDef::new(
                "sdk_reference_search",
                "Search the API reference",
                "Use this to find a message, field, enum value, call or game action when you know \
                 a word but not the exact name. Searches the names and the schema comments. \
                 Every word of the query must match. Returns the best matches with their type and comment; \
                 then call sdk_describe on a name for the full definition.",
                move |args| {
                    let registry = registry.clone();
                    async move { search(&registry, &args) }
                },
            )
            .arg(
                ArgSpec::string(
                    "query",
                    "One or more words, for example \"altitude\", \"landing gear\" or \"trigger status\".",
                )
                .required(),
            )
            .arg(api_arg())
            .arg(ArgSpec::integer(
                "limit",
                "The most results to return, from 1 to 100. Default 20.",
            ))
            .read_only()
        },
        {
            let registry = registry.clone();
            ToolDef::new(
                "sdk_describe",
                "Describe a message, enum, service, call or action",
                "Use this for the exact definition before you write code against the API. For a \
                 message: every field with its number, name, type, whether it is optional or \
                 repeated, whether it can be absent, and its comment. For an enum: every value. \
                 For a service: every call. For a game action: its category and whether it can \
                 be held. Takes a short name (\"VehicleState\", \
                 \"Gauge.max\", \"TelemetryStream\") or a full one \
                 (\"sc.game.telemetry.v1.VehicleState\"). When several items share the name, it \
                 lists them so you can pick.",
                move |args| {
                    let registry = registry.clone();
                    async move { describe(&registry, &args) }
                },
            )
            .arg(
                ArgSpec::string(
                    "name",
                    "The name of a message, enum, service, call, field (Message.field), enum value or game action.",
                )
                .required(),
            )
            .arg(api_arg())
            .read_only()
        },
        {
            let registry = registry.clone();
            ToolDef::new(
                "sdk_docs",
                "Read the SDK's own documents",
                "Use this for what CIG's documents say, in CIG's words: how to switch the service \
                 on, the passphrase, status codes, the crates, the licence. With no topic it \
                 returns the table of contents: every document with its headings. With a topic \
                 it returns that document or section, unchanged. A topic is a document id \
                 (\"telemetry-service\"), a heading (\"Passphrase\"), or both joined by # \
                 (\"rust-crates#passphrase\").",
                move |args| {
                    let registry = registry.clone();
                    async move { docs(&registry, &args) }
                },
            )
            .arg(ArgSpec::string(
                "topic",
                "A document id, a heading, or \"document#heading\". Leave out for the table of contents.",
            ))
            .arg(api_arg())
            .arg(ArgSpec::integer(
                "part",
                "For a long text that was cut: which part to return, starting at 1. Default 1.",
            ))
            .read_only()
        },
        {
            let registry = registry.clone();
            ToolDef::new(
                "sdk_guide",
                "Read this project's guides",
                "Use this before you design or write a client: short guides with the exact \
                 numbers and where each comes from. Read \"building-apps\" when the person asks \
                 for an app. The others cover the passphrase, the connection, frames, fields, \
                 actions, testing, other languages, other devices, the licence's rules and \
                 versions. With no topic it returns the list of guides and when to read each. \
                 With a topic it returns that guide.",
                move |args| {
                    let registry = registry.clone();
                    async move { guide(&registry, &args) }
                },
            )
            .arg(ArgSpec::string(
                "topic",
                "The id of a guide from the list, for example \"building-apps\". Leave out for the list.",
            ))
            .arg(ArgSpec::integer(
                "part",
                "For a long guide that was cut: which part to return, starting at 1. Default 1.",
            ))
            .read_only()
        },
    ]
}

fn overview(registry: &Registry, env: &Env) -> Value {
    let apis: Vec<Value> = registry
        .entries()
        .iter()
        .map(|entry| {
            json!({
                "id": entry.module.id(),
                "title": entry.module.title(),
                "sdk_release": entry.module.sdk_release(),
                "summary": entry.module.summary(),
                "schema_packages": entry.index.packages(),
                "reference": entry.index.counts(),
                "documents": entry.documents.iter().map(|doc| doc.id.clone()).collect::<Vec<_>>(),
                "guides": entry.guides.iter().map(|guide| guide.id.clone()).collect::<Vec<_>>(),
                "tools": entry.tools.iter().map(|tool| tool.name.clone()).collect::<Vec<_>>(),
            })
        })
        .collect();

    // The guides that belong to no single API. Each API lists its own under `apis`.
    let general_guides: Vec<&str> = registry
        .guides()
        .into_iter()
        .filter(|guide| guide.group == GENERAL_GUIDES)
        .map(|guide| guide.id.as_str())
        .collect();

    let mut start_here = vec![
        "sdk_guide with topic \"building-apps\": read it first when the person asks you to build an app.".to_owned(),
        "sdk_guide with topic \"getting-started\": the first session with this server, step by step.".to_owned(),
        "sdk_reference_search and sdk_describe: exact names, numbers and types.".to_owned(),
        "sdk_docs: CIG's own documents, by heading.".to_owned(),
    ];
    for entry in registry.entries() {
        start_here.extend(entry.module.first_steps());
    }

    let real_game = if env.live {
        "on: the person started this server with --live, so telemetry_connect with target \"game\" works"
    } else {
        "off: this server was started without --live. Only the fake game can be reached. To use a real game, the person must start the server with --live"
    };
    let actions = match (env.live, env.live_actions) {
        (true, true) => "on: the person started this server with --live-actions. Each action still needs their confirmation in a window, one at a time",
        (true, false) => "off: actions can be sent to the fake game only. For a real game the person must start the server with --live-actions as well",
        (false, _) => "off: actions can be sent to the fake game only",
    };

    json!({
        "server": format!("sc-blackbox-mcp {}", env!("CARGO_PKG_VERSION")),
        "what_it_is": "A developer's tool for building apps and tools for Star Citizen on CIG's development APIs. Unofficial and independent: neither endorsed nor supported by Roberts Space Industries or Cloud Imperium Games. Not for playing the game.",
        "apis": apis,
        "generic_tools": ["sdk_overview", "sdk_reference_search", "sdk_describe", "sdk_docs", "sdk_guide"],
        "general_guides": general_guides,
        "switched_on": { "real_game": real_game, "actions_against_a_real_game": actions },
        "start_here": start_here,
        "rules": RULES,
    })
}

/// The modules a call covers: the one named by `api`, or all.
fn modules<'a>(registry: &'a Registry, args: &Args) -> Result<Vec<&'a ModuleEntry>, ToolError> {
    match args.str("api")? {
        Some(api) if !api.trim().is_empty() => match registry.get(&api) {
            Some(entry) => Ok(vec![entry]),
            None => Err(ToolError::new(
                format!("There is no API with the id \"{}\".", clip(&api, 40)),
                format!(
                    "Use one of: {}. Or leave `api` out to cover every API.",
                    registry.ids().join(", ")
                ),
            )),
        },
        _ => Ok(registry.entries().iter().collect()),
    }
}

fn item_json(api: &str, item: &Item) -> Value {
    let mut out = Map::new();
    out.insert("api".into(), json!(api));
    out.insert("kind".into(), json!(item.kind.as_str()));
    out.insert("name".into(), json!(item.name));
    out.insert("is".into(), json!(item.signature));
    if !item.comment.is_empty() {
        out.insert("comment".into(), json!(clip(&item.comment, 240)));
    }
    Value::Object(out)
}

fn search(registry: &Registry, args: &Args) -> ToolResult {
    let query = args.required_str("query")?;
    let limit = args.u64_in("limit", 20, 1, 100)? as usize;
    let mut results = Vec::new();
    let mut total = 0;
    for entry in modules(registry, args)? {
        let found = entry.index.search(&query);
        total += found.len();
        results.extend(
            found
                .into_iter()
                .map(|item| item_json(entry.module.id(), item)),
        );
    }
    // Names that are not in the schemas come after the ones that are.
    let words: Vec<String> = query
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    for entry in modules(registry, args)? {
        for other in entry.module.other_names() {
            if other.matches(&words) {
                total += 1;
                results.push(json!({
                    "api": entry.module.id(),
                    "kind": other.kind,
                    "name": other.name,
                    "is": other.is,
                }));
            }
        }
    }
    if results.is_empty() {
        let mut next = "Try one word, or a part of a word. Every word of the query has to match \
                        the name or the comment of the same item."
            .to_owned();
        push_elsewhere(&mut next, &modules(registry, args)?, &query);
        return Err(ToolError::new(
            format!("Nothing in the reference matches \"{}\".", clip(&query, 80)),
            next,
        ));
    }
    let shown: Vec<Value> = results.into_iter().take(limit).collect();
    let mut out = Map::new();
    out.insert("query".into(), json!(query));
    out.insert("total".into(), json!(total));
    out.insert("shown".into(), json!(shown.len()));
    out.insert("results".into(), Value::Array(shown));
    out.insert(
        "next".into(),
        json!(if total > limit {
            format!(
                "{total} items match and {limit} are shown. Add a word to narrow it, or raise `limit` (at most 100). Call sdk_describe with a name for its full definition."
            )
        } else {
            "Call sdk_describe with a name for its full definition.".to_owned()
        }),
    );
    Ok(Reply::Json(Value::Object(out)))
}

fn describe(registry: &Registry, args: &Args) -> ToolResult {
    let name = args.required_str("name")?;
    let entries = modules(registry, args)?;
    let mut ambiguous: Vec<Value> = Vec::new();
    let mut close: Vec<String> = Vec::new();
    let mut found: Vec<Value> = Vec::new();
    for entry in &entries {
        match entry.index.lookup(&name) {
            Lookup::Found(item) => found.push(entry.index.describe(item)),
            Lookup::Ambiguous(items) => ambiguous.extend(
                items
                    .into_iter()
                    .take(20)
                    .map(|item| item_json(entry.module.id(), item)),
            ),
            Lookup::Missing(items) => close.extend(items.into_iter().map(|item| item.name.clone())),
        }
        for other in entry.module.other_names() {
            if other.name.eq_ignore_ascii_case(name.trim()) {
                let mut out = Map::new();
                out.insert("api".into(), json!(entry.module.id()));
                out.insert("kind".into(), json!(other.kind));
                out.insert("name".into(), json!(other.name));
                out.extend(other.details);
                found.push(Value::Object(out));
            } else if other
                .name
                .to_lowercase()
                .contains(&name.trim().to_lowercase())
            {
                close.push(other.name);
            }
        }
    }
    // One letter is in most names.
    close.truncate(16);
    match found.len() {
        1 if ambiguous.is_empty() => Ok(Reply::Json(found.remove(0))),
        0 if ambiguous.is_empty() => {
            let mut error = format!("The reference has nothing named \"{}\".", clip(&name, 80));
            let next = if close.is_empty() {
                let mut next = "Call sdk_reference_search with a word from the name to find the \
                                exact spelling."
                    .to_owned();
                push_elsewhere(&mut next, &entries, &name);
                next
            } else {
                error.push_str(&format!(" The closest names are: {}.", close.join(", ")));
                "Call sdk_describe again with one of these closest names, or search with \
                 sdk_reference_search."
                    .to_owned()
            };
            Err(ToolError::new(error, next))
        }
        _ => {
            let mut candidates = ambiguous;
            for described in found {
                candidates.push(json!({
                    "api": described["api"],
                    "kind": described["kind"],
                    "name": described["name"],
                }));
            }
            // When the items come from more than one API, say which API each is in:
            // the name alone would not tell them apart.
            let apis: std::collections::BTreeSet<&str> = candidates
                .iter()
                .filter_map(|candidate| candidate["api"].as_str())
                .collect();
            let several_apis = apis.len() > 1;
            let names: Vec<String> = candidates
                .iter()
                .filter_map(|candidate| {
                    let name = candidate["name"].as_str()?;
                    Some(match candidate["api"].as_str() {
                        Some(api) if several_apis => format!("{name} (api \"{api}\")"),
                        _ => name.to_owned(),
                    })
                })
                .collect();
            Err(ToolError::new(
                format!(
                    "\"{}\" matches {} items: {}.",
                    clip(&name, 80),
                    names.len(),
                    names.join(", ")
                ),
                if several_apis {
                    "Call sdk_describe again with `api` set to the API you mean, and a longer name if several remain."
                } else {
                    "Call sdk_describe again with one of these longer names."
                },
            ))
        }
    }
}

/// Adds to `next` where else a name that is not in the schemas may be: the sections of
/// CIG's documents that mention it, and the places each module names for such names.
fn push_elsewhere(next: &mut String, entries: &[&ModuleEntry], name: &str) {
    let wanted = normal_topic(name);
    let places = sections_mentioning(
        entries
            .iter()
            .flat_map(|entry| entry.documents.iter())
            .collect::<Vec<_>>()
            .as_slice(),
        &wanted,
    );
    if !places.is_empty() {
        next.push_str(&format!(
            " CIG's documents mention \"{}\" in {}: call sdk_docs with {} as the topic.",
            clip(name, 40),
            places.join(", "),
            if places.len() == 1 {
                "that"
            } else {
                "one of these"
            }
        ));
    }
    for entry in entries {
        if let Some(hint) = entry.module.beyond_the_schemas() {
            next.push(' ');
            next.push_str(&hint);
        }
    }
}

/// The sections of these documents whose own text holds `wanted` (a [`normal_topic`]), as
/// `document#heading`, or the document's id for text before its first heading. A section's
/// own text ends at the next heading, so that a mention is named by its closest heading
/// and not by every heading above it as well. At most 12.
fn sections_mentioning(documents: &[&Document], wanted: &str) -> Vec<String> {
    let mut places: Vec<String> = Vec::new();
    if wanted.is_empty() {
        return places;
    }
    for doc in documents {
        let headings = doc.headings();
        let lines: Vec<&str> = doc.text.lines().collect();
        // The text before the first heading, or the whole of a document without one.
        let first = headings.first().map_or(lines.len(), |heading| heading.line);
        if normal_topic(&lines[..first].join("\n")).contains(wanted) {
            places.push(doc.id.clone());
        }
        for (index, heading) in headings.iter().enumerate() {
            let end = headings
                .get(index + 1)
                .map_or(lines.len(), |next| next.line);
            if normal_topic(&lines[heading.line..end].join("\n")).contains(wanted) {
                places.push(format!("{}#{}", doc.id, slug(&heading.text)));
            }
        }
    }
    places.dedup();
    places.truncate(12);
    places
}

fn doc_ids(doc: &Document) -> Vec<String> {
    let file = doc.path.rsplit('/').next().unwrap_or(&doc.path);
    vec![
        doc.id.to_lowercase(),
        doc.path.to_lowercase(),
        file.to_lowercase(),
        file.trim_end_matches(".md").to_lowercase(),
    ]
}

/// A topic as it is compared: in lower case, and with "licence" for "license". CIG's
/// documents write the word both ways, so a heading or a text is compared in this form too.
fn normal_topic(topic: &str) -> String {
    topic.trim().to_lowercase().replace("license", "licence")
}

fn docs(registry: &Registry, args: &Args) -> ToolResult {
    let entries = modules(registry, args)?;
    let part = args.u64_in("part", 1, 1, 10_000)? as usize;
    let topic = args.str("topic")?.unwrap_or_default();
    if topic.trim().is_empty() {
        return Ok(Reply::Json(table_of_contents(&entries)));
    }
    let wanted = normal_topic(&topic);
    let (wanted_doc, wanted_heading) = match wanted.split_once('#') {
        Some((doc, heading)) => (Some(doc.trim().to_owned()), heading.trim().to_owned()),
        None => (None, wanted.clone()),
    };

    let all_docs: Vec<(&ModuleEntry, &Document)> = entries
        .iter()
        .flat_map(|entry| entry.documents.iter().map(move |doc| (*entry, doc)))
        .collect();

    // A whole document.
    if wanted_doc.is_none() {
        if let Some((entry, doc)) = all_docs
            .iter()
            .find(|(_, doc)| doc_ids(doc).contains(&wanted))
        {
            return serve_text(entry, doc, None, &doc.text, part);
        }
    }

    // A section, by heading text or slug.
    let in_scope: Vec<&(&ModuleEntry, &Document)> = all_docs
        .iter()
        .filter(|(_, doc)| match &wanted_doc {
            Some(doc_name) => doc_ids(doc).contains(doc_name),
            None => true,
        })
        .collect();
    if in_scope.is_empty() {
        return Err(ToolError::new(
            format!("There is no SDK document named \"{}\".", clip(&topic, 80)),
            "Call sdk_docs with no topic for the table of contents.",
        ));
    }
    let heading_slug = slug(&wanted_heading);
    let mut exact = Vec::new();
    let mut partial = Vec::new();
    for (entry, doc) in in_scope.iter().map(|pair| (pair.0, pair.1)) {
        for (index, heading) in doc.headings().iter().enumerate() {
            let text = normal_topic(&heading.text);
            let this_slug = slug(&text);
            if text == wanted_heading || this_slug == heading_slug {
                exact.push((entry, doc, index, heading.text.clone()));
            } else if text.contains(&wanted_heading)
                || (!heading_slug.is_empty() && this_slug.contains(&heading_slug))
            {
                partial.push((entry, doc, index, heading.text.clone()));
            }
        }
    }
    let matches = if exact.is_empty() { partial } else { exact };
    match matches.as_slice() {
        [(entry, doc, index, heading)] => {
            let section = doc.section(*index).unwrap_or_default();
            serve_text(entry, doc, Some(heading), &section, part)
        }
        [] => {
            // Fall back to a search of the text.
            let documents: Vec<&Document> = in_scope.iter().map(|pair| pair.1).collect();
            let places = sections_mentioning(&documents, &wanted_heading);
            if places.is_empty() {
                Err(ToolError::new(
                    format!(
                        "No SDK document has a heading or a text that matches \"{}\".",
                        clip(&topic, 80)
                    ),
                    "Call sdk_docs with no topic for the table of contents, or try sdk_reference_search for names in the schemas.",
                ))
            } else {
                Err(ToolError::new(
                    format!(
                        "No heading is called \"{}\", but these sections mention it: {}.",
                        clip(&topic, 80),
                        places.join(", ")
                    ),
                    "Call sdk_docs again with one of these as the topic.",
                ))
            }
        }
        many => {
            let names: Vec<String> = many
                .iter()
                .map(|(_, doc, _, heading)| format!("{}#{}", doc.id, slug(heading)))
                .collect();
            Err(ToolError::new(
                format!(
                    "\"{}\" matches {} sections: {}.",
                    clip(&topic, 80),
                    names.len(),
                    names.join(", ")
                ),
                "Call sdk_docs again with one of these as the topic.",
            ))
        }
    }
}

fn table_of_contents(entries: &[&ModuleEntry]) -> Value {
    let apis: Vec<Value> = entries
        .iter()
        .map(|entry| {
            let documents: Vec<Value> = entry
                .documents
                .iter()
                .map(|doc| {
                    let headings: Vec<String> = doc
                        .headings()
                        .into_iter()
                        .filter(|heading| heading.level <= 3)
                        .map(|heading| {
                            format!(
                                "{}{}",
                                "  ".repeat(heading.level.saturating_sub(1)),
                                heading.text
                            )
                        })
                        .collect();
                    let mut out = Map::new();
                    out.insert("id".into(), json!(doc.id));
                    out.insert("title".into(), json!(doc.title));
                    out.insert("file".into(), json!(doc.path));
                    out.insert("characters".into(), json!(doc.text.len()));
                    if doc.kind != DocKind::Whole {
                        out.insert("headings".into(), json!(headings));
                    }
                    Value::Object(out)
                })
                .collect();
            json!({
                "api": entry.module.id(),
                "sdk_release": entry.module.sdk_release(),
                "documents": documents,
            })
        })
        .collect();
    // The example is a document that is really in the list.
    let example = entries
        .iter()
        .find_map(|entry| entry.documents.first())
        .map_or("a-document", |doc| doc.id.as_str());
    json!({
        "contents": apis,
        "next": format!(
            "Call sdk_docs with a topic: a document id (\"{example}\"), one of its headings, or \"document#heading\"."
        ),
    })
}

fn serve_text(
    entry: &ModuleEntry,
    doc: &Document,
    heading: Option<&String>,
    text: &str,
    part: usize,
) -> ToolResult {
    let Some((chosen, total)) = part_of(text, part) else {
        return Err(ToolError::new(
            format!("This text has no part {part}."),
            "Call sdk_docs again with `part` set to 1.",
        ));
    };
    let mut header = format!(
        "[CIG's SDK {} | file {} | ",
        entry.module.sdk_release(),
        doc.path
    );
    match heading {
        Some(heading) => header.push_str(&format!("section \"{heading}\"")),
        None => header.push_str("whole document"),
    }
    if total > 1 {
        header.push_str(&format!(" | part {part} of {total}"));
    }
    header.push_str(" | unchanged text]\n\n");
    let mut out = header;
    out.push_str(&chosen);
    if part < total {
        out.push_str(&format!(
            "\n\n[Cut here. Call sdk_docs again with the same topic and part {} for the rest.]",
            part + 1
        ));
    }
    Ok(Reply::Text(out))
}

fn guide(registry: &Registry, args: &Args) -> ToolResult {
    let part = args.u64_in("part", 1, 1, 10_000)? as usize;
    let guides = registry.guides();
    let topic = args.str("topic")?.unwrap_or_default();
    let wanted = slug(&topic);
    if wanted.is_empty() {
        let list: Vec<Value> = guides
            .iter()
            .map(|guide| {
                json!({
                    "id": guide.id,
                    "for": guide.group,
                    "title": guide.title,
                    "when_to_read": guide.summary,
                })
            })
            .collect();
        return Ok(Reply::Json(json!({
            "guides": list,
            "next": "Call sdk_guide with `topic` set to an id.",
        })));
    }
    let chosen = guides
        .iter()
        .find(|guide| slug(&guide.id) == wanted)
        .or_else(|| guides.iter().find(|guide| slug(&guide.title) == wanted))
        .or_else(|| {
            let mut partial = guides.iter().filter(|guide| {
                slug(&guide.id).contains(&wanted) || slug(&guide.title).contains(&wanted)
            });
            let first = partial.next();
            // Only when exactly one guide comes close.
            first.filter(|_| partial.next().is_none())
        });
    let Some(chosen) = chosen else {
        let ids: Vec<&str> = guides.iter().map(|guide| guide.id.as_str()).collect();
        return Err(ToolError::new(
            format!("There is no guide called \"{}\".", clip(&topic, 60)),
            format!("The guides are: {}.", ids.join(", ")),
        ));
    };
    let Some((text, total)) = part_of_markdown(&chosen.text, part) else {
        return Err(ToolError::new(
            format!("This guide has no part {part}."),
            "Call sdk_guide again with `part` set to 1.",
        ));
    };
    let mut out = text;
    if part < total {
        out.push_str(&format!(
            "\n\n[Cut here. Call sdk_guide again with the same topic and part {} for the rest.]",
            part + 1
        ));
    }
    Ok(Reply::Text(out))
}
