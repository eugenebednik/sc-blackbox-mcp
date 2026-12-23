// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The MCP server: tools only, over standard input and output.
//!
//! The server offers tools and nothing else a client must support: no elicitation, no
//! sampling, no roots. Every capability is reachable through a tool call, so any MCP client
//! and any model can use all of it. The server's `instructions` hold the starting point and
//! the rules in a few lines, for agents that have no skill installed.
//!
//! A tool never fails at the protocol level for something the caller can fix. It answers
//! with `isError` set and a JSON text `{"error": what happened, "next": what to do}`, so
//! that the model reads the reason.
//!
//! When the daily version check knows of a newer version ([`crate::version`]), the first
//! tool answer after that carries one more text block with the line for the person. It
//! comes once in a session, and the answer's own block stays as it is.

use std::{collections::HashMap, panic::AssertUnwindSafe, sync::Arc};

use futures_util::FutureExt;
use rmcp::{
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
        ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
        ToolAnnotations,
    },
    service::{RequestContext, RoleServer},
    ErrorData, ServerHandler, ServiceExt,
};
use serde_json::{Map, Value};
use tokio::io::{AsyncRead, AsyncWrite};

use crate::{
    api::Registry,
    env::Env,
    generic,
    redact::Redactor,
    tool::{clip, Reply, ToolDef, ToolError},
    version::Notice,
    SERVER_NAME, VERSION,
};

/// The MCP server.
#[derive(Clone)]
pub struct BlackboxServer {
    tools: Arc<Vec<ToolDef>>,
    by_name: Arc<HashMap<String, usize>>,
    instructions: Arc<str>,
    redactor: Redactor,
    notice: Arc<Notice>,
}

/// The answer of one tool call: the text and whether it reports a failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolAnswer {
    /// The text sent to the client.
    pub text: String,
    /// True when the call failed.
    pub is_error: bool,
}

impl BlackboxServer {
    /// A server with the generic tools and the tools of every module in `registry`.
    pub fn new(registry: Arc<Registry>, env: Arc<Env>) -> Self {
        let redactor = env.redactor.clone();
        let mut tools = generic::tools(registry.clone(), env);
        for entry in registry.entries() {
            tools.extend(entry.tools.iter().cloned());
        }
        let by_name = tools
            .iter()
            .enumerate()
            .map(|(index, tool)| (tool.name.clone(), index))
            .collect();
        Self {
            tools: Arc::new(tools),
            by_name: Arc::new(by_name),
            instructions: generic::instructions().into(),
            redactor,
            notice: Arc::new(Notice::default()),
        }
    }

    /// The notice of a newer version, said with the next tool answer, once a session.
    pub fn notice(&self) -> Arc<Notice> {
        self.notice.clone()
    }

    /// Every tool, in the order clients see them.
    pub fn tools(&self) -> &[ToolDef] {
        &self.tools
    }

    /// The instructions sent to a client when it connects.
    pub fn instructions(&self) -> &str {
        &self.instructions
    }

    /// Calls a tool by name. Never panics and never fails at the protocol level: an unknown
    /// tool, a bad argument, a failure and even a bug in a handler all come back as an
    /// answer that says what to do next.
    ///
    /// Every answer passes through the redactor, so that the game's passphrase cannot
    /// leave the process in one, whatever a handler did. The values of a JSON answer are
    /// scrubbed before they are written as JSON, where a secret is still in one piece,
    /// and the text that leaves is scrubbed once more as a whole.
    pub async fn call(&self, name: &str, arguments: Option<Map<String, Value>>) -> ToolAnswer {
        let (reply, is_error) = self.call_unscrubbed(name, arguments).await;
        let text = match reply {
            Reply::Json(mut value) => {
                self.redactor.scrub_value(&mut value);
                value.to_string()
            }
            Reply::Text(text) => text,
        };
        ToolAnswer {
            text: self.redactor.scrub(&text),
            is_error,
        }
    }

    async fn call_unscrubbed(
        &self,
        name: &str,
        arguments: Option<Map<String, Value>>,
    ) -> (Reply, bool) {
        let Some(tool) = self.by_name.get(name).map(|index| &self.tools[*index]) else {
            let mut close: Vec<(u8, &str)> = self
                .tools
                .iter()
                .map(|tool| (closeness(&tool.name, name), tool.name.as_str()))
                .filter(|(score, _)| *score > 0)
                .collect();
            // The closest first; tools that share only their first word are listed only
            // when nothing better exists.
            close.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
            let best = close.first().map_or(0, |(score, _)| *score);
            let close: Vec<&str> = close
                .into_iter()
                .filter(|(score, _)| best == 1 || *score > 1)
                .map(|(_, known)| known)
                .take(6)
                .collect();
            let next = if close.is_empty() {
                "Call sdk_overview for the list of tools.".to_owned()
            } else {
                format!("Did you mean one of: {}?", close.join(", "))
            };
            return failure(ToolError::new(
                format!("There is no tool named `{}`.", clip(name, 64)),
                next,
            ));
        };
        let args = match tool.check(arguments) {
            Ok(args) => args,
            Err(error) => return failure(error),
        };
        match AssertUnwindSafe((tool.handler)(args)).catch_unwind().await {
            Ok(Ok(reply)) => (reply, false),
            Ok(Err(error)) => failure(error),
            Err(_) => {
                tracing::error!(tool = name, "a tool handler panicked");
                failure(ToolError::new(
                    format!("`{name}` hit a bug inside sc-blackbox-mcp and stopped."),
                    "The server is still running. Try the call once more; if it fails again, \
                     tell the person so that they can report it with the server's log.",
                ))
            }
        }
    }

    /// Serves MCP on a pair of streams until the client goes away.
    pub async fn serve_on<R, W>(self, reader: R, writer: W) -> Result<(), String>
    where
        R: AsyncRead + Send + Unpin + 'static,
        W: AsyncWrite + Send + Unpin + 'static,
    {
        let running = self
            .serve((reader, writer))
            .await
            .map_err(|error| format!("the MCP session could not start: {error}"))?;
        running
            .waiting()
            .await
            .map_err(|error| format!("the MCP session ended with an error: {error}"))?;
        Ok(())
    }

    fn describe(tool: &ToolDef) -> Tool {
        Tool::new(
            tool.name.clone(),
            tool.description.clone(),
            Arc::new(tool.input_schema()),
        )
        .with_title(tool.title.clone())
        .with_annotations(
            ToolAnnotations::new()
                .read_only(tool.read_only)
                .destructive(tool.destructive)
                .open_world(false),
        )
    }
}

/// How close a wrong tool name is to a known one: 3 when one contains the other, 2 when
/// they share a word after the first (also as a stem, as in `frames` and `frame`), 1 when
/// they share only the first word, 0 otherwise.
fn closeness(known: &str, name: &str) -> u8 {
    if known.contains(name) || name.contains(known) {
        return 3;
    }
    let split = |text: &str| -> Vec<String> {
        text.split(['_', '-', '.', ' '])
            .filter(|word| !word.is_empty())
            .map(str::to_ascii_lowercase)
            .collect()
    };
    let (known_words, name_words) = (split(known), split(name));
    let alike = |left: &str, right: &str| {
        left == right
            || (left.len() > 3
                && right.len() > 3
                && (left.starts_with(right) || right.starts_with(left)))
    };
    let shares_later_word = known_words.iter().skip(1).any(|known_word| {
        name_words
            .iter()
            .skip(1)
            .any(|name_word| alike(known_word, name_word))
    });
    if shares_later_word {
        2
    } else if known_words.first() == name_words.first() {
        1
    } else {
        0
    }
}

fn failure(error: ToolError) -> (Reply, bool) {
    (Reply::Json(error.to_json()), true)
}

impl ServerHandler for BlackboxServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(
                // The display name is the server's own name and nothing else.
                Implementation::new(SERVER_NAME, VERSION).with_title(SERVER_NAME),
            )
            .with_instructions(self.instructions.to_string())
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(
            self.tools.iter().map(Self::describe).collect(),
        ))
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        self.by_name
            .get(name)
            .map(|index| Self::describe(&self.tools[*index]))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let answer = self.call(&request.name, request.arguments).await;
        let mut content = vec![ContentBlock::text(answer.text)];
        if let Some(line) = self.notice.take() {
            content.push(ContentBlock::text(line));
        }
        let result = if answer.is_error {
            CallToolResult::error(content)
        } else {
            CallToolResult::success(content)
        };
        Ok(result.into())
    }
}
