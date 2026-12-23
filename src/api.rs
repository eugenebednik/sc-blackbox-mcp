// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! API modules and their registry.
//!
//! CIG's SDK has one API today, game telemetry. More may follow. Every API is one
//! [`ApiModule`]: its schemas (as a descriptor set), the SDK's documents about it, this
//! project's guides for it, and its tools. The generic tools (`sdk_overview`,
//! `sdk_reference_search`, `sdk_describe`, `sdk_docs`, `sdk_guide`) work over every module in
//! the [`Registry`], so a new API gets them for free.
//!
//! # Adding an API
//!
//! 1. Copy its schema files and documents, unchanged, under `sdk/<release>/`, with CIG's
//!    licence and notice beside them, and add the schema files to `SCHEMA_SETS` in `build.rs`.
//! 2. Write a module that implements [`ApiModule`].
//! 3. Register it beside the telemetry module, in `build_server` in `src/cli.rs`.
//!
//! The test `tests/second_api.rs` does steps 2 and 3 with a tiny module. The guide
//! `guides/general/adding-an-api.md` has every step.

use std::{collections::HashSet, sync::Arc};

use serde_json::{Map, Value};

use crate::{
    docs::Document,
    reference::ReferenceIndex,
    tool::{is_portable_tool_name, ToolDef},
};

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/guides.rs"));
}

/// The group of guides that belong to no single API.
pub const GENERAL_GUIDES: &str = "general";

/// One of this project's guides.
#[derive(Debug, Clone, PartialEq)]
pub struct Guide {
    /// The name an agent asks for.
    pub id: String,
    /// `general`, or the id of the API module it belongs to.
    pub group: String,
    /// The title shown in the list.
    pub title: String,
    /// One sentence: when to read it.
    pub summary: String,
    /// Sorts the list, lower first.
    pub order: i64,
    /// The guide, without its header.
    pub text: String,
}

impl Guide {
    /// Parses a guide file: an optional header between two `---` lines with `title`,
    /// `summary` and `order`, then the text. Without a header the first `# ` heading is the
    /// title.
    pub fn parse(group: &str, id: &str, source: &str) -> Self {
        let mut title = String::new();
        let mut summary = String::new();
        let mut order = i64::MAX;
        let mut text = source;

        if let Some(rest) = source.strip_prefix("---") {
            if let Some(end) = rest.find("\n---") {
                for line in rest[..end].lines() {
                    let Some((key, value)) = line.split_once(':') else {
                        continue;
                    };
                    let value = value.trim();
                    match key.trim() {
                        "title" => title = value.to_owned(),
                        "summary" => summary = value.to_owned(),
                        "order" => order = value.parse().unwrap_or(i64::MAX),
                        _ => {}
                    }
                }
                text = rest[end + 4..].trim_start_matches(['\r', '\n']);
            }
        }
        if title.is_empty() {
            title = text
                .lines()
                .find_map(|line| line.strip_prefix("# "))
                .map_or_else(|| id.replace('-', " "), |heading| heading.trim().to_owned());
        }
        Self {
            id: id.to_owned(),
            group: group.to_owned(),
            title,
            summary,
            order,
            text: text.to_owned(),
        }
    }
}

/// The guides embedded from `guides/<group>/`, in list order.
pub fn embedded_guides(group: &str) -> Vec<Guide> {
    let mut guides: Vec<Guide> = embedded::EMBEDDED_GUIDES
        .iter()
        .filter(|(guide_group, _, _)| *guide_group == group)
        .map(|(guide_group, id, text)| Guide::parse(guide_group, id, text))
        .collect();
    guides.sort_by(|left, right| (left.order, &left.id).cmp(&(right.order, &right.id)));
    guides
}

/// A name of an API that is not in its schemas, such as an action of the game.
/// `sdk_reference_search` and `sdk_describe` find it beside the names of the schemas.
#[derive(Debug, Clone)]
pub struct OtherName {
    /// What it is, in one word, such as `action`.
    pub kind: &'static str,
    /// The name, exactly as the API takes it.
    pub name: String,
    /// A short description, for a list of results.
    pub is: String,
    /// What else there is to know, for the full answer.
    pub details: Map<String, Value>,
}

impl OtherName {
    /// Whether every one of these lowercase words is in the name or in what it is.
    pub fn matches(&self, words: &[String]) -> bool {
        let text = format!("{} {}", self.name, self.is).to_lowercase();
        !words.is_empty() && words.iter().all(|word| text.contains(word.as_str()))
    }
}

/// One API of the SDK, as this server offers it.
pub trait ApiModule: Send + Sync {
    /// A short lowercase id, such as `telemetry`. Tools of the module start with it.
    fn id(&self) -> &str;

    /// The API's name for people.
    fn title(&self) -> &str;

    /// One or two sentences: what the API is and what the module's tools do with it.
    fn summary(&self) -> &str;

    /// The SDK release the schemas and documents were copied from, such as `sc-5.0.4`.
    fn sdk_release(&self) -> &str;

    /// The compiled schemas: a serialized `FileDescriptorSet` with source info (comments).
    fn descriptor_set(&self) -> &[u8];

    /// The SDK's own documents about this API, copied unchanged.
    fn documents(&self) -> Vec<Document>;

    /// This project's guides for this API.
    fn guides(&self) -> Vec<Guide>;

    /// The module's tools.
    fn tools(&self) -> Vec<ToolDef>;

    /// The first calls to make with this API, for `sdk_overview`.
    fn first_steps(&self) -> Vec<String> {
        Vec::new()
    }

    /// Where an agent finds the names of this API that are not in its schemas, such as the
    /// names of the SDK's crates. `sdk_describe` and `sdk_reference_search` add it to an
    /// answer that found nothing. `None` when there is no such place.
    fn beyond_the_schemas(&self) -> Option<String> {
        None
    }

    /// The names of this API that are not in its schemas and that can be listed.
    fn other_names(&self) -> Vec<OtherName> {
        Vec::new()
    }
}

/// A registered module with what was read from it once.
pub struct ModuleEntry {
    /// The module.
    pub module: Arc<dyn ApiModule>,
    /// Its schemas, indexed for the reference tools.
    pub index: ReferenceIndex,
    /// Its documents.
    pub documents: Vec<Document>,
    /// Its guides.
    pub guides: Vec<Guide>,
    /// Its tools.
    pub tools: Vec<ToolDef>,
}

/// Every API module of the server.
#[derive(Default)]
pub struct Registry {
    entries: Vec<ModuleEntry>,
    general_guides: Vec<Guide>,
}

impl Registry {
    /// An empty registry with the general guides.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            general_guides: embedded_guides(GENERAL_GUIDES),
        }
    }

    /// Adds a module. Fails when its id or a tool name is taken or not portable, or when its
    /// descriptor set does not decode.
    pub fn register(&mut self, module: Arc<dyn ApiModule>) -> Result<(), String> {
        let id = module.id().to_owned();
        if !is_portable_tool_name(&id) {
            return Err(format!(
                "the module id `{id}` must be lowercase letters, digits and underscores"
            ));
        }
        if id == GENERAL_GUIDES || id == "sdk" {
            return Err(format!("the module id `{id}` is reserved"));
        }
        if self.entries.iter().any(|entry| entry.module.id() == id) {
            return Err(format!("a module with the id `{id}` is already registered"));
        }
        let index = ReferenceIndex::new(&id, module.descriptor_set()).map_err(|error| {
            format!("the descriptor set of module `{id}` is not valid: {error}")
        })?;
        let tools = module.tools();
        let mut taken: HashSet<String> = self
            .entries
            .iter()
            .flat_map(|entry| entry.tools.iter().map(|tool| tool.name.clone()))
            .collect();
        for tool in &tools {
            if !is_portable_tool_name(&tool.name) {
                return Err(format!(
                    "the tool name `{}` of module `{id}` is not portable",
                    tool.name
                ));
            }
            if tool.name.starts_with("sdk_") {
                return Err(format!(
                    "the tool name `{}` of module `{id}` uses the prefix of the generic tools",
                    tool.name
                ));
            }
            if !taken.insert(tool.name.clone()) {
                return Err(format!("the tool name `{}` is registered twice", tool.name));
            }
        }
        self.entries.push(ModuleEntry {
            documents: module.documents(),
            guides: module.guides(),
            index,
            tools,
            module,
        });
        Ok(())
    }

    /// The registered modules, in the order they were added.
    pub fn entries(&self) -> &[ModuleEntry] {
        &self.entries
    }

    /// The module with this id.
    pub fn get(&self, id: &str) -> Option<&ModuleEntry> {
        self.entries
            .iter()
            .find(|entry| entry.module.id().eq_ignore_ascii_case(id.trim()))
    }

    /// The ids of the registered modules.
    pub fn ids(&self) -> Vec<String> {
        self.entries
            .iter()
            .map(|entry| entry.module.id().to_owned())
            .collect()
    }

    /// The general guides, then every module's guides.
    pub fn guides(&self) -> Vec<&Guide> {
        self.general_guides
            .iter()
            .chain(self.entries.iter().flat_map(|entry| entry.guides.iter()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guide_header_gives_title_summary_and_order() {
        let guide = Guide::parse(
            "general",
            "first",
            "---\ntitle: First\nsummary: Read me.\norder: 3\n---\n# First\n\nBody.\n",
        );
        assert_eq!(guide.title, "First");
        assert_eq!(guide.summary, "Read me.");
        assert_eq!(guide.order, 3);
        assert_eq!(guide.text, "# First\n\nBody.\n");
    }

    #[test]
    fn a_guide_without_a_header_takes_its_first_heading() {
        let guide = Guide::parse("general", "plain-one", "# Plain\n\nBody.\n");
        assert_eq!(guide.title, "Plain");
        assert_eq!(guide.summary, "");
        assert_eq!(guide.text, "# Plain\n\nBody.\n");
    }

    #[test]
    fn the_getting_started_guide_is_embedded() {
        let guides = embedded_guides(GENERAL_GUIDES);
        let first = guides.first().expect("at least one general guide");
        assert_eq!(first.id, "getting-started");
        assert!(!first.summary.is_empty());
    }
}
