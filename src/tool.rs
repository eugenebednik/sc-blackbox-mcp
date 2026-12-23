// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! What a tool is in this server: a name, a description, an argument schema and a handler.
//!
//! The argument schemas are written by hand, in a deliberately small subset of JSON Schema,
//! so that every MCP client and every model accepts them:
//!
//! - an object at the root with `properties` and `required`;
//! - the types `string`, `integer`, `number`, `boolean`, and arrays of strings, integers or
//!   flat objects;
//! - `enum` on strings;
//! - a `description` on every property;
//! - never `oneOf`, `anyOf`, `allOf`, `$ref`, or a schema without a type.
//!
//! Ranges are written in the description and checked by the handler, because some clients
//! refuse `minimum`, `maximum` or `default`.
//!
//! Arguments are read leniently ([`Args`]): a number given as text, a list given as one
//! comma-separated text, or `null` for "not given" all work, and so does blank text for an
//! optional argument with a list of values, because models differ in how they fill a
//! schema.

use std::{future::Future, pin::Pin, sync::Arc};

use serde_json::{json, Map, Value};

/// A boxed future, the return type of a tool handler.
pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send + 'static>>;

/// What a tool handler returns.
pub type ToolResult = Result<Reply, ToolError>;

/// A tool handler: takes the checked arguments and answers.
pub type Handler = Arc<dyn Fn(Args) -> BoxFuture<ToolResult> + Send + Sync>;

/// The answer of a tool. Both forms reach the client as one text block.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    /// Data: sent as compact JSON.
    Json(Value),
    /// Prose, such as a document or a guide: sent as it is.
    Text(String),
}

impl Reply {
    /// The text that goes to the client.
    pub fn into_text(self) -> String {
        match self {
            Reply::Json(value) => value.to_string(),
            Reply::Text(text) => text,
        }
    }
}

impl From<Value> for Reply {
    fn from(value: Value) -> Self {
        Reply::Json(value)
    }
}

/// A failure a tool reports to the caller: what happened, and the one thing to do next.
///
/// It reaches the client as `{"error": ..., "next": ...}` with `isError` set, so that the
/// model reads it (a protocol error would be shown opaquely by most clients).
#[derive(Debug, Clone, PartialEq)]
pub struct ToolError {
    /// What happened, in plain words.
    pub error: String,
    /// What to do next.
    pub next: String,
}

impl ToolError {
    /// A failure with its next step.
    pub fn new(error: impl Into<String>, next: impl Into<String>) -> Self {
        Self {
            error: error.into(),
            next: next.into(),
        }
    }

    /// The JSON form sent to the client.
    pub fn to_json(&self) -> Value {
        json!({ "error": self.error, "next": self.next })
    }
}

/// The type of one argument.
#[derive(Debug, Clone)]
pub enum ArgType {
    /// Text.
    String,
    /// A whole number, zero or above.
    Integer,
    /// A number that may have a fraction.
    Number,
    /// True or false.
    Boolean,
    /// A list of texts.
    StringList,
    /// A list of whole numbers.
    IntegerList,
    /// A list of flat objects with these fields.
    ObjectList(Vec<ArgSpec>),
}

/// One argument of a tool.
#[derive(Debug, Clone)]
pub struct ArgSpec {
    /// The property name.
    pub name: &'static str,
    /// Its type.
    pub ty: ArgType,
    /// What it means, with its range and default in words.
    pub description: String,
    /// Whether a call without it is refused.
    pub required: bool,
    /// For text: the only values accepted (matched without regard to case).
    pub choices: Vec<&'static str>,
    /// Whether the value may be a passphrase ([`ArgSpec::secret`]): no error repeats it.
    pub secret: bool,
}

impl ArgSpec {
    fn new(name: &'static str, ty: ArgType, description: impl Into<String>) -> Self {
        Self {
            name,
            ty,
            description: description.into(),
            required: false,
            choices: Vec::new(),
            secret: false,
        }
    }

    /// A text argument.
    pub fn string(name: &'static str, description: impl Into<String>) -> Self {
        Self::new(name, ArgType::String, description)
    }

    /// A text argument that may hold a passphrase: no error repeats its value.
    pub fn secret(name: &'static str, description: impl Into<String>) -> Self {
        Self {
            secret: true,
            ..Self::string(name, description)
        }
    }

    /// A whole-number argument.
    pub fn integer(name: &'static str, description: impl Into<String>) -> Self {
        Self::new(name, ArgType::Integer, description)
    }

    /// A number argument.
    pub fn number(name: &'static str, description: impl Into<String>) -> Self {
        Self::new(name, ArgType::Number, description)
    }

    /// A true-or-false argument.
    pub fn boolean(name: &'static str, description: impl Into<String>) -> Self {
        Self::new(name, ArgType::Boolean, description)
    }

    /// A list of texts.
    pub fn string_list(name: &'static str, description: impl Into<String>) -> Self {
        Self::new(name, ArgType::StringList, description)
    }

    /// A list of whole numbers.
    pub fn integer_list(name: &'static str, description: impl Into<String>) -> Self {
        Self::new(name, ArgType::IntegerList, description)
    }

    /// A list of flat objects.
    pub fn object_list(
        name: &'static str,
        description: impl Into<String>,
        fields: Vec<ArgSpec>,
    ) -> Self {
        Self::new(name, ArgType::ObjectList(fields), description)
    }

    /// Marks the argument as required.
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    /// Restricts a text argument to these values.
    pub fn choices(mut self, choices: &[&'static str]) -> Self {
        self.choices = choices.to_vec();
        self
    }

    fn schema(&self) -> Value {
        let mut schema = Map::new();
        match &self.ty {
            ArgType::String => {
                schema.insert("type".into(), json!("string"));
                if !self.choices.is_empty() {
                    schema.insert("enum".into(), json!(self.choices));
                }
            }
            ArgType::Integer => {
                schema.insert("type".into(), json!("integer"));
            }
            ArgType::Number => {
                schema.insert("type".into(), json!("number"));
            }
            ArgType::Boolean => {
                schema.insert("type".into(), json!("boolean"));
            }
            ArgType::StringList => {
                schema.insert("type".into(), json!("array"));
                let mut items = Map::new();
                items.insert("type".into(), json!("string"));
                if !self.choices.is_empty() {
                    items.insert("enum".into(), json!(self.choices));
                }
                schema.insert("items".into(), Value::Object(items));
            }
            ArgType::IntegerList => {
                schema.insert("type".into(), json!("array"));
                schema.insert("items".into(), json!({ "type": "integer" }));
            }
            ArgType::ObjectList(fields) => {
                schema.insert("type".into(), json!("array"));
                schema.insert("items".into(), object_schema(fields));
            }
        }
        schema.insert("description".into(), json!(self.description));
        Value::Object(schema)
    }
}

fn object_schema(fields: &[ArgSpec]) -> Value {
    let mut properties = Map::new();
    let mut required = Vec::new();
    for field in fields {
        properties.insert(field.name.to_owned(), field.schema());
        if field.required {
            required.push(field.name);
        }
    }
    let mut schema = Map::new();
    schema.insert("type".into(), json!("object"));
    schema.insert("properties".into(), Value::Object(properties));
    if !required.is_empty() {
        schema.insert("required".into(), json!(required));
    }
    Value::Object(schema)
}

/// One tool of the server.
#[derive(Clone)]
pub struct ToolDef {
    /// The tool's name: lowercase letters, digits and underscores, at most 64 characters.
    pub name: String,
    /// A short title for people.
    pub title: String,
    /// When to use the tool and what it returns. A model reads this to decide.
    pub description: String,
    /// The arguments.
    pub args: Vec<ArgSpec>,
    /// True when the tool changes nothing (a hint for clients, never a guarantee they rely on).
    pub read_only: bool,
    /// True when the tool can undo or replace something that the person may want to keep, or
    /// act in a real game. A hint too: some clients ask the person before each such call.
    pub destructive: bool,
    /// The handler.
    pub handler: Handler,
}

impl ToolDef {
    /// A tool with no arguments yet.
    pub fn new<F, Fut>(
        name: impl Into<String>,
        title: impl Into<String>,
        description: impl Into<String>,
        handler: F,
    ) -> Self
    where
        F: Fn(Args) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ToolResult> + Send + 'static,
    {
        Self {
            name: name.into(),
            title: title.into(),
            description: description.into(),
            args: Vec::new(),
            read_only: false,
            destructive: true,
            handler: Arc::new(move |args| Box::pin(handler(args))),
        }
    }

    /// Adds an argument.
    pub fn arg(mut self, arg: ArgSpec) -> Self {
        self.args.push(arg);
        self
    }

    /// Adds several arguments.
    pub fn args(mut self, args: impl IntoIterator<Item = ArgSpec>) -> Self {
        self.args.extend(args);
        self
    }

    /// Marks the tool as one that changes nothing.
    pub fn read_only(mut self) -> Self {
        self.read_only = true;
        self.destructive = false;
        self
    }

    /// Marks the tool as one that changes only what this server holds itself: its fake game
    /// or its connection. Never for a tool that writes a file or triggers an action.
    pub fn not_destructive(mut self) -> Self {
        self.destructive = false;
        self
    }

    /// The JSON Schema of the arguments.
    pub fn input_schema(&self) -> Map<String, Value> {
        match object_schema(&self.args) {
            Value::Object(map) => map,
            _ => Map::new(),
        }
    }

    /// Checks raw arguments against the schema: every name known, every required one given.
    /// `null` counts as "not given".
    pub fn check(&self, raw: Option<Map<String, Value>>) -> Result<Args, ToolError> {
        let mut values = raw.unwrap_or_default();
        values.retain(|_, value| !value.is_null());

        let known: Vec<&str> = self.args.iter().map(|arg| arg.name).collect();
        let listed = if known.is_empty() {
            "This tool takes no arguments.".to_owned()
        } else {
            format!("Its arguments are: {}.", known.join(", "))
        };
        if let Some(unknown) = values.keys().find(|key| !known.contains(&key.as_str())) {
            return Err(ToolError::new(
                format!(
                    "`{}` has no argument named `{}`.",
                    self.name,
                    clip(unknown, 64)
                ),
                format!("{listed} Call it again with those names only."),
            ));
        }
        if let Some(missing) = self
            .args
            .iter()
            .find(|arg| arg.required && !values.contains_key(arg.name))
        {
            return Err(ToolError::new(
                format!(
                    "`{}` needs the argument `{}`: {}",
                    self.name, missing.name, missing.description
                ),
                format!("Call it again with `{}` set.", missing.name),
            ));
        }
        let args = Args {
            tool: self.name.clone(),
            specs: self.args.clone(),
            values,
        };
        // A wrong type is reported before the tool does anything, whatever else is wrong.
        args.validate()?;
        Ok(args)
    }
}

impl std::fmt::Debug for ToolDef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolDef")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// The arguments of one call, already checked for unknown and missing names.
#[derive(Debug, Clone)]
pub struct Args {
    tool: String,
    specs: Vec<ArgSpec>,
    values: Map<String, Value>,
}

impl Args {
    /// Arguments for a nested object of an object list.
    fn nested(tool: &str, specs: &[ArgSpec], values: Map<String, Value>) -> Self {
        Self {
            tool: tool.to_owned(),
            specs: specs.to_vec(),
            values,
        }
    }

    /// Checks the type of every argument that was given, and the fields of nested objects.
    fn validate(&self) -> Result<(), ToolError> {
        for spec in &self.specs {
            let Some(value) = self.values.get(spec.name) else {
                continue;
            };
            match &spec.ty {
                ArgType::String => {
                    self.str(spec.name)?;
                }
                ArgType::Integer => {
                    self.u64(spec.name)?;
                }
                ArgType::Number => {
                    let is_number = match value {
                        Value::Number(_) => true,
                        Value::String(text) => text.trim().parse::<f64>().is_ok(),
                        _ => false,
                    };
                    if !is_number {
                        return Err(self.bad(spec.name, "a number", value));
                    }
                }
                ArgType::Boolean => {
                    self.bool(spec.name)?;
                }
                ArgType::StringList => {
                    self.str_list(spec.name)?;
                }
                ArgType::IntegerList => {
                    self.u64_list(spec.name)?;
                }
                ArgType::ObjectList(_) => {
                    for entry in self.obj_list(spec.name)?.unwrap_or_default() {
                        entry.validate()?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Whether the argument was given.
    pub fn has(&self, name: &str) -> bool {
        self.values.contains_key(name)
    }

    fn bad(&self, name: &str, expected: &str, got: &Value) -> ToolError {
        let secret = self
            .specs
            .iter()
            .any(|spec| spec.name == name && spec.secret);
        let got = if secret {
            kind(got).to_owned()
        } else {
            short(got)
        };
        ToolError::new(
            format!(
                "The argument `{name}` of `{}` must be {expected}, but it was {}.",
                self.tool, got
            ),
            format!("Call `{}` again with `{name}` as {expected}.", self.tool),
        )
    }

    /// A text argument. Numbers and booleans are taken as their text.
    ///
    /// For an argument with a list of values that is not required, blank text counts as
    /// "not given", as `null` does: some clients fill every argument, with "" for the ones
    /// they leave out.
    pub fn str(&self, name: &str) -> Result<Option<String>, ToolError> {
        let text = match self.values.get(name) {
            None => return Ok(None),
            Some(Value::String(text)) => text.clone(),
            Some(Value::Number(number)) => number.to_string(),
            Some(Value::Bool(flag)) => flag.to_string(),
            Some(other) => return Err(self.bad(name, "text", other)),
        };
        let spec = self.specs.iter().find(|spec| spec.name == name);
        let choices = spec.map(|spec| spec.choices.as_slice()).unwrap_or_default();
        if choices.is_empty() {
            return Ok(Some(text));
        }
        if text.trim().is_empty() && spec.is_some_and(|spec| !spec.required) {
            return Ok(None);
        }
        match choices
            .iter()
            .find(|choice| choice.eq_ignore_ascii_case(text.trim()))
        {
            Some(choice) => Ok(Some((*choice).to_owned())),
            None => Err(ToolError::new(
                format!(
                    "The argument `{name}` of `{}` was \"{}\", which is not one of its values.",
                    self.tool,
                    clip(&text, 60)
                ),
                format!("Use one of: {}.", choices.join(", ")),
            )),
        }
    }

    /// A text argument that must be given and not blank.
    pub fn required_str(&self, name: &str) -> Result<String, ToolError> {
        match self.str(name)? {
            Some(text) if !text.trim().is_empty() => Ok(text),
            _ => Err(ToolError::new(
                format!(
                    "`{}` needs the argument `{name}`, and it was empty.",
                    self.tool
                ),
                format!("Call `{}` again with `{name}` set.", self.tool),
            )),
        }
    }

    /// A whole number, zero or above. Accepts a number given as text.
    pub fn u64(&self, name: &str) -> Result<Option<u64>, ToolError> {
        let Some(value) = self.values.get(name) else {
            return Ok(None);
        };
        whole(value)
            .map(Some)
            .ok_or_else(|| self.bad(name, "a whole number, zero or above", value))
    }

    /// A whole number inside `min..=max`, or `default` when not given.
    pub fn u64_in(&self, name: &str, default: u64, min: u64, max: u64) -> Result<u64, ToolError> {
        match self.u64(name)? {
            None => Ok(default),
            Some(value) if (min..=max).contains(&value) => Ok(value),
            Some(value) => Err(ToolError::new(
                format!(
                    "The argument `{name}` of `{}` was {value}; it must be from {min} to {max}.",
                    self.tool
                ),
                format!(
                    "Call `{}` again with `{name}` from {min} to {max}.",
                    self.tool
                ),
            )),
        }
    }

    /// True or false. Accepts "true", "false", "yes", "no", 1 and 0.
    pub fn bool(&self, name: &str) -> Result<Option<bool>, ToolError> {
        let Some(value) = self.values.get(name) else {
            return Ok(None);
        };
        let flag = match value {
            Value::Bool(flag) => Some(*flag),
            Value::Number(number) => match number.as_u64() {
                Some(0) => Some(false),
                Some(1) => Some(true),
                _ => None,
            },
            Value::String(text) => match text.trim().to_ascii_lowercase().as_str() {
                "true" | "yes" | "1" | "on" => Some(true),
                "false" | "no" | "0" | "off" => Some(false),
                _ => None,
            },
            _ => None,
        };
        flag.map(Some)
            .ok_or_else(|| self.bad(name, "true or false", value))
    }

    /// True or false, `default` when not given.
    pub fn flag(&self, name: &str, default: bool) -> Result<bool, ToolError> {
        Ok(self.bool(name)?.unwrap_or(default))
    }

    fn list(&self, name: &str) -> Result<Option<Vec<Value>>, ToolError> {
        let Some(value) = self.values.get(name) else {
            return Ok(None);
        };
        match value {
            Value::Array(items) => Ok(Some(items.clone())),
            // A model sometimes sends a list as one text: JSON, or separated by commas.
            Value::String(text) => {
                let text = text.trim();
                if text.starts_with('[') {
                    if let Ok(Value::Array(items)) = serde_json::from_str::<Value>(text) {
                        return Ok(Some(items));
                    }
                }
                Ok(Some(
                    text.split(',')
                        .map(str::trim)
                        .filter(|part| !part.is_empty())
                        .map(|part| Value::String(part.to_owned()))
                        .collect(),
                ))
            }
            Value::Number(_) => Ok(Some(vec![value.clone()])),
            other => Err(self.bad(name, "a list", other)),
        }
    }

    /// A list of texts. Accepts one comma-separated text as well.
    pub fn str_list(&self, name: &str) -> Result<Option<Vec<String>>, ToolError> {
        let Some(items) = self.list(name)? else {
            return Ok(None);
        };
        let mut texts = Vec::with_capacity(items.len());
        for item in &items {
            match item {
                Value::String(text) => texts.push(text.trim().to_owned()),
                Value::Number(number) => texts.push(number.to_string()),
                other => return Err(self.bad(name, "a list of texts", other)),
            }
        }
        Ok(Some(texts))
    }

    /// A list of whole numbers.
    pub fn u64_list(&self, name: &str) -> Result<Option<Vec<u64>>, ToolError> {
        let Some(items) = self.list(name)? else {
            return Ok(None);
        };
        items
            .iter()
            .map(|item| whole(item).ok_or_else(|| self.bad(name, "a list of whole numbers", item)))
            .collect::<Result<Vec<_>, _>>()
            .map(Some)
    }

    /// A list of objects, each checked against the fields of the argument.
    pub fn obj_list(&self, name: &str) -> Result<Option<Vec<Args>>, ToolError> {
        let Some(value) = self.values.get(name) else {
            return Ok(None);
        };
        let fields = match self.specs.iter().find(|spec| spec.name == name) {
            Some(ArgSpec {
                ty: ArgType::ObjectList(fields),
                ..
            }) => fields.clone(),
            _ => Vec::new(),
        };
        let items = match value {
            Value::Array(items) => items.clone(),
            Value::Object(_) => vec![value.clone()],
            Value::String(text) => match serde_json::from_str::<Value>(text.trim()) {
                Ok(Value::Array(items)) => items,
                Ok(object @ Value::Object(_)) => vec![object],
                _ => return Err(self.bad(name, "a list of objects", value)),
            },
            other => return Err(self.bad(name, "a list of objects", other)),
        };
        let known: Vec<&str> = fields.iter().map(|field| field.name).collect();
        let mut objects = Vec::with_capacity(items.len());
        for item in items {
            let Value::Object(mut map) = item else {
                return Err(self.bad(name, "a list of objects", &item));
            };
            map.retain(|_, value| !value.is_null());
            if let Some(unknown) = map.keys().find(|key| !known.contains(&key.as_str())) {
                return Err(ToolError::new(
                    format!(
                        "An entry of `{name}` in `{}` has a field `{unknown}`, which does not exist.",
                        self.tool
                    ),
                    format!("Each entry of `{name}` has the fields: {}.", known.join(", ")),
                ));
            }
            if let Some(missing) = fields
                .iter()
                .find(|field| field.required && !map.contains_key(field.name))
            {
                return Err(ToolError::new(
                    format!(
                        "An entry of `{name}` in `{}` has no `{}`.",
                        self.tool, missing.name
                    ),
                    format!("Give every entry of `{name}` a `{}`.", missing.name),
                ));
            }
            objects.push(Args::nested(&self.tool, &fields, map));
        }
        Ok(Some(objects))
    }
}

fn whole(value: &Value) -> Option<u64> {
    match value {
        Value::Number(number) => number.as_u64().or_else(|| {
            number
                .as_f64()
                .filter(|float| float.fract() == 0.0 && *float >= 0.0 && *float < 1e15)
                .map(|float| float as u64)
        }),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

/// What a value is, without the value.
fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "nothing",
        Value::Bool(_) => "true or false",
        Value::Number(_) => "a number",
        Value::String(_) => "a text",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
    }
}

fn short(value: &Value) -> String {
    clip(&value.to_string(), 60)
}

/// Cuts `text` to at most `max` characters, with an ellipsis when it was longer.
pub fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(max).collect();
    cut.push('…');
    cut
}

/// Whether `name` is a tool name every client accepts: lowercase letters, digits and
/// underscores, starting with a letter, at most 64 characters.
pub fn is_portable_tool_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name.starts_with(|first: char| first.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool() -> ToolDef {
        ToolDef::new("demo_tool", "Demo", "A demo.", |_args| async {
            Ok(Reply::Json(json!({})))
        })
        .arg(ArgSpec::string("name", "A name.").required())
        .arg(ArgSpec::integer("count", "A count."))
        .arg(ArgSpec::boolean("flag", "A flag."))
        .arg(ArgSpec::string_list("ids", "Ids."))
        .arg(ArgSpec::integer_list("indices", "Indices."))
        .arg(ArgSpec::string("mode", "A mode.").choices(&["fast", "slow"]))
        .arg(ArgSpec::object_list(
            "items",
            "Items.",
            vec![
                ArgSpec::string("key", "A key.").required(),
                ArgSpec::integer("value", "A value."),
            ],
        ))
    }

    fn args(value: Value) -> Result<Args, ToolError> {
        tool().check(value.as_object().cloned())
    }

    #[test]
    fn an_unknown_argument_is_refused_and_the_real_ones_are_named() {
        let error = args(json!({"name": "a", "cuont": 3})).expect_err("unknown name");
        assert!(error.error.contains("cuont"), "{error:?}");
        assert!(error.next.contains("count"), "{error:?}");
    }

    #[test]
    fn a_missing_required_argument_is_refused() {
        let error = args(json!({"count": 3})).expect_err("name is required");
        assert!(error.error.contains("`name`"), "{error:?}");
    }

    #[test]
    fn null_counts_as_not_given() {
        let checked = args(json!({"name": "a", "count": null})).expect("null is fine");
        assert_eq!(checked.u64("count").expect("no error"), None);
    }

    #[test]
    fn numbers_flags_and_lists_given_as_text_are_understood() {
        let checked = args(json!({
            "name": "a", "count": "42", "flag": "yes", "ids": "speed, alt ,heading",
            "mode": "FAST"
        }))
        .expect("valid");
        assert_eq!(checked.u64("count").expect("number"), Some(42));
        assert_eq!(checked.bool("flag").expect("flag"), Some(true));
        assert_eq!(
            checked.str_list("ids").expect("list"),
            Some(vec!["speed".into(), "alt".into(), "heading".into()])
        );
        assert_eq!(checked.str("mode").expect("choice"), Some("fast".into()));
    }

    #[test]
    fn a_value_outside_the_choices_names_the_choices() {
        let error = args(json!({"name": "a", "mode": "medium"})).expect_err("not a choice");
        assert!(error.next.contains("fast, slow"), "{error:?}");
    }

    #[test]
    fn blank_text_for_an_optional_choice_counts_as_not_given() {
        let checked = args(json!({"name": "a", "mode": ""})).expect("blank is fine");
        assert_eq!(checked.str("mode").expect("no error"), None);
        let checked = args(json!({"name": "a", "mode": "  "})).expect("blank is fine");
        assert_eq!(checked.str("mode").expect("no error"), None);
    }

    #[test]
    fn blank_text_for_a_required_choice_names_the_choices() {
        let tool = ToolDef::new("demo_tool", "Demo", "A demo.", |_args| async {
            Ok(Reply::Json(json!({})))
        })
        .arg(
            ArgSpec::string("target", "A target.")
                .choices(&["mock", "game"])
                .required(),
        );
        let error = tool
            .check(json!({"target": ""}).as_object().cloned())
            .expect_err("a required choice may not be blank");
        assert!(error.next.contains("mock, game"), "{error:?}");
    }

    #[test]
    fn a_wrong_type_says_what_was_expected() {
        // The type is checked before the tool runs, so the tool never sees the call.
        let error = args(json!({"name": "a", "count": "many"})).expect_err("not a number");
        assert!(error.error.contains("whole number"), "{error:?}");
        assert!(error.error.contains("count"), "{error:?}");
    }

    #[test]
    fn the_value_of_a_secret_argument_is_never_repeated() {
        let tool = ToolDef::new("demo_tool", "Demo", "A demo.", |_args| async {
            Ok(Reply::Json(json!({})))
        })
        .arg(ArgSpec::secret("passphrase", "A made-up one."));
        for (given, kind) in [
            (json!(["made-up"]), "a list"),
            (json!({"made-up": 1}), "an object"),
        ] {
            let error = tool
                .check(json!({"passphrase": given}).as_object().cloned())
                .expect_err("the wrong type");
            assert_eq!(
                error.error,
                format!(
                    "The argument `passphrase` of `demo_tool` must be text, but it was {kind}."
                )
            );
            assert_eq!(
                error.next,
                "Call `demo_tool` again with `passphrase` as text."
            );
        }
    }

    #[test]
    fn object_lists_are_checked_field_by_field() {
        let checked =
            args(json!({"name": "a", "items": [{"key": "k", "value": 2}]})).expect("valid");
        let items = checked.obj_list("items").expect("list").expect("given");
        assert_eq!(items[0].str("key").expect("text"), Some("k".into()));
        assert_eq!(items[0].u64("value").expect("number"), Some(2));

        let error = args(json!({"name": "a", "items": [{"value": 2}]})).expect_err("no key");
        assert!(error.error.contains("key"), "{error:?}");
        let error = args(json!({"name": "a", "items": [{"key": "k", "value": "two"}]}))
            .expect_err("a nested field of the wrong type");
        assert!(error.error.contains("value"), "{error:?}");
    }

    #[test]
    fn a_number_or_a_flag_given_for_text_is_taken_as_its_text() {
        let checked = args(json!({"name": 42})).expect("a number for text");
        assert_eq!(checked.str("name").expect("text"), Some("42".into()));
        let checked = args(json!({"name": true})).expect("a flag for text");
        assert_eq!(checked.str("name").expect("text"), Some("true".into()));
        let error = args(json!({"name": ["a"]})).expect_err("a list is no text");
        assert!(error.error.contains("must be text"), "{error:?}");
    }

    #[test]
    fn a_required_text_that_is_blank_is_refused_by_the_tool_that_reads_it() {
        // Blank text counts as given when the call is checked; the tool that needs it says
        // what is missing.
        let checked = args(json!({"name": "  "})).expect("blank text is given");
        let error = checked.required_str("name").expect_err("blank");
        assert_eq!(
            error.error,
            "`demo_tool` needs the argument `name`, and it was empty."
        );
        assert_eq!(error.next, "Call `demo_tool` again with `name` set.");
    }

    #[test]
    fn whole_numbers_may_come_with_a_zero_fraction_and_nothing_else() {
        let checked = args(json!({"name": "a", "count": 3.0})).expect("3.0 is whole");
        assert_eq!(checked.u64("count").expect("number"), Some(3));
        for given in [json!(2.5), json!(-1), json!(true)] {
            let error = args(json!({"name": "a", "count": given})).expect_err("not whole");
            assert!(
                error.error.contains("a whole number, zero or above"),
                "{given}: {error:?}"
            );
        }
    }

    #[test]
    fn flags_given_as_numbers_or_words_are_understood_and_others_refused() {
        for (given, meant) in [
            (json!(1), true),
            (json!(0), false),
            (json!("on"), true),
            (json!("no"), false),
            (json!(" OFF "), false),
            (json!("0"), false),
        ] {
            let checked = args(json!({"name": "a", "flag": given})).expect("a flag");
            assert_eq!(
                checked.bool("flag").expect("a flag"),
                Some(meant),
                "{given}"
            );
        }
        for given in [json!(2), json!("maybe"), json!(["yes"])] {
            let error = args(json!({"name": "a", "flag": given})).expect_err("not a flag");
            assert!(error.error.contains("must be true or false"), "{error:?}");
            assert_eq!(
                error.next,
                "Call `demo_tool` again with `flag` as true or false."
            );
        }
    }

    #[test]
    fn a_list_may_come_as_json_text_or_as_one_value() {
        let checked = args(json!({"name": "a", "ids": "[\"speed\", \"alt\"]"})).expect("JSON");
        assert_eq!(
            checked.str_list("ids").expect("list"),
            Some(vec!["speed".into(), "alt".into()])
        );
        let checked = args(json!({"name": "a", "ids": ["speed", 3]})).expect("mixed");
        assert_eq!(
            checked.str_list("ids").expect("list"),
            Some(vec!["speed".into(), "3".into()])
        );
        let checked = args(json!({"name": "a", "indices": 7})).expect("one number");
        assert_eq!(checked.u64_list("indices").expect("list"), Some(vec![7]));
        let checked = args(json!({"name": "a", "indices": "3, 4"})).expect("text");
        assert_eq!(checked.u64_list("indices").expect("list"), Some(vec![3, 4]));

        for (argument, given, expected) in [
            ("ids", json!({"id": "speed"}), "must be a list,"),
            ("ids", json!(true), "must be a list,"),
            ("ids", json!([["speed"]]), "must be a list of texts"),
            ("indices", json!([1, -2]), "must be a list of whole numbers"),
            (
                "indices",
                json!("1, two"),
                "must be a list of whole numbers",
            ),
        ] {
            let error = args(json!({"name": "a", argument: given})).expect_err("not a list");
            assert!(error.error.contains(expected), "{given}: {error:?}");
        }
    }

    #[test]
    fn an_object_list_may_come_as_one_object_or_as_json_text() {
        for given in [
            json!({"key": "k", "value": 2}),
            json!("[{\"key\": \"k\", \"value\": 2}]"),
            json!(" {\"key\": \"k\", \"value\": 2} "),
        ] {
            let checked = args(json!({"name": "a", "items": given})).expect("one entry");
            let items = checked.obj_list("items").expect("list").expect("given");
            assert_eq!(items.len(), 1, "{given}");
            assert_eq!(items[0].str("key").expect("text"), Some("k".into()));
            assert_eq!(items[0].u64("value").expect("number"), Some(2));
        }

        // A field set to null counts as not given, as an argument does.
        let checked = args(json!({"name": "a", "items": [{"key": "k", "value": null}]}))
            .expect("null is fine");
        let items = checked.obj_list("items").expect("list").expect("given");
        assert!(!items[0].has("value"));

        let error = args(json!({"name": "a", "items": [{"key": "k", "colour": "red"}]}))
            .expect_err("a field that does not exist");
        assert_eq!(
            error.error,
            "An entry of `items` in `demo_tool` has a field `colour`, which does not exist."
        );
        assert_eq!(
            error.next,
            "Each entry of `items` has the fields: key, value."
        );

        for given in [json!("not JSON"), json!("[1, 2]"), json!(["k"]), json!(5)] {
            let error = args(json!({"name": "a", "items": given})).expect_err("no objects");
            assert!(
                error.error.contains("must be a list of objects"),
                "{given}: {error:?}"
            );
        }
    }

    #[test]
    fn the_schema_is_an_object_with_described_properties() {
        let schema = Value::Object(tool().input_schema());
        assert_eq!(schema["type"], "object");
        assert_eq!(schema["required"], json!(["name"]));
        for (name, property) in schema["properties"].as_object().expect("properties") {
            assert!(
                property["description"].is_string(),
                "{name} has no description"
            );
            assert!(property["type"].is_string(), "{name} has no type");
        }
        assert_eq!(
            schema["properties"]["mode"]["enum"],
            json!(["fast", "slow"])
        );
    }

    #[test]
    fn tool_names_are_checked_for_every_client() {
        assert!(is_portable_tool_name("telemetry_frame"));
        assert!(!is_portable_tool_name("Telemetry-Frame"));
        assert!(!is_portable_tool_name(""));
        assert!(!is_portable_tool_name(&"a".repeat(65)));
    }
}
