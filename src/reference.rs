// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! The API reference, read from a descriptor set.
//!
//! `build.rs` compiles the copied schema files with their comments into a descriptor set.
//! A [`ReferenceIndex`] lists every message, field, enum, enum value, service and call in
//! it, with the comment the schema file carries, and answers searches and "describe this
//! name" from it. Nothing here is written by hand about the API, so it cannot go stale: a
//! new SDK release means new schema files and a rebuild.

use prost_reflect::{
    Cardinality, DescriptorPool, EnumDescriptor, FieldDescriptor, FileDescriptor, Kind,
    MessageDescriptor, MethodDescriptor, ServiceDescriptor,
};
use serde_json::{json, Map, Value};

/// What kind of schema item an entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    /// A message type.
    Message,
    /// A field of a message.
    Field,
    /// An enum type.
    Enum,
    /// One value of an enum.
    EnumValue,
    /// A gRPC service.
    Service,
    /// One call of a service.
    Method,
}

impl ItemKind {
    /// The word used in answers.
    pub fn as_str(self) -> &'static str {
        match self {
            ItemKind::Message => "message",
            ItemKind::Field => "field",
            ItemKind::Enum => "enum",
            ItemKind::EnumValue => "enum_value",
            ItemKind::Service => "service",
            ItemKind::Method => "call",
        }
    }

    /// Types and services come before their members when a name is ambiguous.
    fn is_container(self) -> bool {
        matches!(self, ItemKind::Message | ItemKind::Enum | ItemKind::Service)
    }
}

/// One named item of the schemas.
#[derive(Debug, Clone)]
pub struct Item {
    /// What it is.
    pub kind: ItemKind,
    /// The full name, with the package: `sc.game.telemetry.v1.Gauge.max`. An enum value
    /// has its enum in it here: `package.Enum.VALUE`.
    pub full_name: String,
    /// The full name that protobuf gives it. It is another one only for an enum value,
    /// which protobuf puts beside its enum and not inside: `package.VALUE`.
    pub protobuf_name: String,
    /// The name without the package: `Gauge.max`.
    pub name: String,
    /// The comment in the schema file, or empty.
    pub comment: String,
    /// A short description of the item: a field's type, a value's number, a call's types.
    pub signature: String,
}

/// The schemas of one API, indexed.
pub struct ReferenceIndex {
    api: String,
    pool: DescriptorPool,
    items: Vec<Item>,
}

/// How a name given to `describe` resolved.
pub enum Lookup<'a> {
    /// Exactly one item.
    Found(&'a Item),
    /// Several items share the name.
    Ambiguous(Vec<&'a Item>),
    /// Nothing has the name; these come close.
    Missing(Vec<&'a Item>),
}

impl ReferenceIndex {
    /// Decodes a serialized `FileDescriptorSet` and indexes it.
    pub fn new(api: &str, descriptor_set: &[u8]) -> Result<Self, String> {
        let pool = DescriptorPool::decode(descriptor_set).map_err(|error| error.to_string())?;
        let mut items = Vec::new();

        for message in pool.all_messages() {
            if message.is_map_entry() {
                continue;
            }
            let package = message.package_name().to_owned();
            items.push(Item {
                kind: ItemKind::Message,
                full_name: message.full_name().to_owned(),
                protobuf_name: message.full_name().to_owned(),
                name: relative(message.full_name(), &package),
                comment: comment_at(&message.parent_file(), message.path()),
                signature: format!("{} fields", message.fields().len()),
            });
            for field in message.fields() {
                items.push(Item {
                    kind: ItemKind::Field,
                    full_name: field.full_name().to_owned(),
                    protobuf_name: field.full_name().to_owned(),
                    name: relative(field.full_name(), &package),
                    comment: comment_at(&message.parent_file(), field.path()),
                    signature: field_type(&field, &package),
                });
            }
        }
        for enumeration in pool.all_enums() {
            let package = enumeration.package_name().to_owned();
            items.push(Item {
                kind: ItemKind::Enum,
                full_name: enumeration.full_name().to_owned(),
                protobuf_name: enumeration.full_name().to_owned(),
                name: relative(enumeration.full_name(), &package),
                comment: comment_at(&enumeration.parent_file(), enumeration.path()),
                signature: format!("{} values", enumeration.values().len()),
            });
            for value in enumeration.values() {
                // An enum value's full name sits beside its enum, not inside it. Index it
                // inside, so that "Enum.VALUE" finds it.
                let inside = format!("{}.{}", enumeration.full_name(), value.name());
                items.push(Item {
                    kind: ItemKind::EnumValue,
                    name: relative(&inside, &package),
                    full_name: inside,
                    protobuf_name: value.full_name().to_owned(),
                    comment: comment_at(&enumeration.parent_file(), value.path()),
                    signature: format!("= {}", value.number()),
                });
            }
        }
        for service in pool.services() {
            let package = service.package_name().to_owned();
            items.push(Item {
                kind: ItemKind::Service,
                full_name: service.full_name().to_owned(),
                protobuf_name: service.full_name().to_owned(),
                name: relative(service.full_name(), &package),
                comment: comment_at(&service.parent_file(), service.path()),
                signature: format!("{} calls", service.methods().len()),
            });
            for method in service.methods() {
                items.push(Item {
                    kind: ItemKind::Method,
                    full_name: method.full_name().to_owned(),
                    protobuf_name: method.full_name().to_owned(),
                    name: relative(method.full_name(), &package),
                    comment: comment_at(&service.parent_file(), method.path()),
                    signature: method_signature(&method, &package),
                });
            }
        }

        Ok(Self {
            api: api.to_owned(),
            pool,
            items,
        })
    }

    /// The descriptor pool, for turning messages into JSON.
    pub fn pool(&self) -> &DescriptorPool {
        &self.pool
    }

    /// Every indexed item.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// The protobuf packages in the set.
    pub fn packages(&self) -> Vec<String> {
        let mut packages: Vec<String> = self
            .pool
            .files()
            .map(|file| file.package_name().to_owned())
            .collect();
        packages.sort();
        packages.dedup();
        packages
    }

    /// The schema files in the set.
    pub fn files(&self) -> Vec<String> {
        self.pool
            .files()
            .map(|file| file.name().to_owned())
            .collect()
    }

    /// How many items of each kind there are, for the overview.
    pub fn counts(&self) -> Value {
        let count = |kind: ItemKind| self.items.iter().filter(|item| item.kind == kind).count();
        json!({
            "messages": count(ItemKind::Message),
            "fields": count(ItemKind::Field),
            "enums": count(ItemKind::Enum),
            "enum_values": count(ItemKind::EnumValue),
            "services": count(ItemKind::Service),
            "calls": count(ItemKind::Method),
        })
    }

    /// Finds items whose name or comment holds every word of `query`, best first.
    ///
    /// A word in the name counts for more than a word in the comment, and a whole name
    /// segment for more than a part of one. A full name in the query counts as the name
    /// without its package: words of the package itself would match every item.
    pub fn search(&self, query: &str) -> Vec<&Item> {
        let packages = self.packages();
        let words: Vec<String> = query
            .split(|c: char| c.is_whitespace() || c == ',')
            .map(|word| without_package(&word.to_lowercase(), &packages))
            .filter(|word| !word.is_empty())
            .collect();
        if words.is_empty() {
            return Vec::new();
        }
        let mut scored: Vec<(i32, &Item)> = self
            .items
            .iter()
            .filter_map(|item| score(item, &words).map(|points| (points, item)))
            .collect();
        scored.sort_by(|left, right| {
            right
                .0
                .cmp(&left.0)
                .then_with(|| left.1.name.len().cmp(&right.1.name.len()))
                .then_with(|| left.1.name.cmp(&right.1.name))
        });
        scored.into_iter().map(|(_, item)| item).collect()
    }

    /// Resolves a short or full name to one item.
    pub fn lookup(&self, name: &str) -> Lookup<'_> {
        let wanted = name.trim().trim_start_matches('.').to_lowercase();
        if wanted.is_empty() {
            return Lookup::Missing(Vec::new());
        }
        let exact: Vec<&Item> = self
            .items
            .iter()
            .filter(|item| {
                [&item.full_name, &item.protobuf_name, &item.name]
                    .iter()
                    .any(|name| name.to_lowercase() == wanted)
            })
            .collect();
        if let Some(found) = single(&exact) {
            return found;
        }
        let suffix = format!(".{wanted}");
        let by_suffix: Vec<&Item> = self
            .items
            .iter()
            .filter(|item| {
                [&item.full_name, &item.protobuf_name]
                    .iter()
                    .any(|name| name.to_lowercase().ends_with(&suffix))
            })
            .collect();
        if let Some(found) = single(&by_suffix) {
            return found;
        }
        Lookup::Missing(self.search(name).into_iter().take(8).collect())
    }

    /// Everything about one item, as JSON.
    pub fn describe(&self, item: &Item) -> Value {
        let mut out = Map::new();
        out.insert("api".into(), json!(self.api));
        out.insert("kind".into(), json!(item.kind.as_str()));
        out.insert("name".into(), json!(item.name));
        out.insert("full_name".into(), json!(item.protobuf_name));
        match item.kind {
            ItemKind::Message => {
                if let Some(message) = self.pool.get_message_by_name(&item.full_name) {
                    self.describe_message(&message, &mut out);
                }
            }
            ItemKind::Enum => {
                if let Some(enumeration) = self.pool.get_enum_by_name(&item.full_name) {
                    self.describe_enum(&enumeration, &mut out);
                }
            }
            ItemKind::Service => {
                if let Some(service) = self.pool.get_service_by_name(&item.full_name) {
                    self.describe_service(&service, &mut out);
                }
            }
            ItemKind::Method => {
                if let Some(method) = self.find_method(&item.full_name) {
                    let package = method.parent_service().package_name().to_owned();
                    put_comment(&mut out, &item.comment);
                    if let Value::Object(call) = method_json(&method, &package, &item.comment) {
                        for (key, value) in call {
                            out.entry(key).or_insert(value);
                        }
                    }
                    out.insert(
                        "service".into(),
                        json!(relative(method.parent_service().full_name(), &package)),
                    );
                }
            }
            ItemKind::Field => {
                if let Some(field) = self.find_field(&item.full_name) {
                    let package = field.parent_message().package_name().to_owned();
                    if let Value::Object(described) = field_json(&field, &package, &item.comment) {
                        for (key, value) in described {
                            out.entry(key).or_insert(value);
                        }
                    }
                    out.insert(
                        "message".into(),
                        json!(relative(field.parent_message().full_name(), &package)),
                    );
                    match field.kind() {
                        Kind::Message(message) => {
                            out.insert(
                                "next".into(),
                                json!(format!(
                                    "Call sdk_describe with name \"{}\" for the fields of its type.",
                                    relative(message.full_name(), &package)
                                )),
                            );
                        }
                        Kind::Enum(enumeration) => {
                            out.insert("values".into(), Value::Array(enum_values(&enumeration)));
                        }
                        _ => {}
                    }
                }
            }
            ItemKind::EnumValue => {
                // The number as a number, as the list of an enum's values gives it.
                let value = item
                    .full_name
                    .rsplit_once('.')
                    .and_then(|(enumeration, value)| {
                        self.pool
                            .get_enum_by_name(enumeration)?
                            .get_value_by_name(value)
                    });
                if let Some(value) = value {
                    out.insert("number".into(), json!(value.number()));
                }
                put_comment(&mut out, &item.comment);
                if let Some((parent, _)) = item.name.rsplit_once('.') {
                    out.insert("enum".into(), json!(parent));
                }
            }
        }
        Value::Object(out)
    }

    fn describe_message(&self, message: &MessageDescriptor, out: &mut Map<String, Value>) {
        let package = message.package_name().to_owned();
        let file = message.parent_file();
        out.insert("file".into(), json!(file.name()));
        put_comment(out, &comment_at(&file, message.path()));
        let fields: Vec<Value> = message
            .fields()
            .map(|field| field_json(&field, &package, &comment_at(&file, field.path())))
            .collect();
        out.insert("fields".into(), Value::Array(fields));
        let reserved: Vec<String> = message
            .reserved_ranges()
            .map(|range| {
                if range.end == range.start + 1 {
                    range.start.to_string()
                } else {
                    format!("{}-{}", range.start, range.end - 1)
                }
            })
            .chain(message.reserved_names().map(str::to_owned))
            .collect();
        if !reserved.is_empty() {
            out.insert("reserved".into(), json!(reserved));
        }
        let nested: Vec<String> = message
            .child_messages()
            .filter(|child| !child.is_map_entry())
            .map(|child| format!("{} (message)", relative(child.full_name(), &package)))
            .chain(
                message
                    .child_enums()
                    .map(|child| format!("{} (enum)", relative(child.full_name(), &package))),
            )
            .collect();
        if !nested.is_empty() {
            out.insert("nested".into(), json!(nested));
        }
        let used_in = self.used_in(message.full_name());
        if !used_in.is_empty() {
            out.insert("used_in".into(), json!(used_in));
        }
        out.insert(
            "reading_fields".into(),
            json!("presence true: the field can be absent, which is different from zero. presence false: proto3 sends nothing for zero, so zero and absent cannot be told apart."),
        );
    }

    fn describe_enum(&self, enumeration: &EnumDescriptor, out: &mut Map<String, Value>) {
        let file = enumeration.parent_file();
        out.insert("file".into(), json!(file.name()));
        put_comment(out, &comment_at(&file, enumeration.path()));
        out.insert("values".into(), Value::Array(enum_values(enumeration)));
        let reserved: Vec<String> = enumeration
            .reserved_ranges()
            .map(|range| {
                if range.start() == range.end() {
                    range.start().to_string()
                } else {
                    format!("{}-{}", range.start(), range.end())
                }
            })
            .chain(enumeration.reserved_names().map(str::to_owned))
            .collect();
        if !reserved.is_empty() {
            out.insert("reserved".into(), json!(reserved));
        }
        let used_in = self.used_in(enumeration.full_name());
        if !used_in.is_empty() {
            out.insert("used_in".into(), json!(used_in));
        }
    }

    fn describe_service(&self, service: &ServiceDescriptor, out: &mut Map<String, Value>) {
        let package = service.package_name().to_owned();
        let file = service.parent_file();
        out.insert("file".into(), json!(file.name()));
        put_comment(out, &comment_at(&file, service.path()));
        let calls: Vec<Value> = service
            .methods()
            .map(|method| method_json(&method, &package, &comment_at(&file, method.path())))
            .collect();
        out.insert("calls".into(), Value::Array(calls));
    }

    /// The fields whose type is the message or enum `full_name`, as `Message.field`.
    fn used_in(&self, full_name: &str) -> Vec<String> {
        let mut users = Vec::new();
        for message in self.pool.all_messages() {
            let package = message.package_name().to_owned();
            for field in message.fields() {
                let uses = match field.kind() {
                    Kind::Message(target) => target.full_name() == full_name,
                    Kind::Enum(target) => target.full_name() == full_name,
                    _ => false,
                };
                if uses {
                    users.push(relative(field.full_name(), &package));
                }
            }
        }
        for service in self.pool.services() {
            let package = service.package_name().to_owned();
            for method in service.methods() {
                if method.input().full_name() == full_name {
                    users.push(format!(
                        "{} (request)",
                        relative(method.full_name(), &package)
                    ));
                }
                if method.output().full_name() == full_name {
                    users.push(format!(
                        "{} (response)",
                        relative(method.full_name(), &package)
                    ));
                }
            }
        }
        users.truncate(16);
        users
    }

    fn find_field(&self, full_name: &str) -> Option<FieldDescriptor> {
        let (message, field) = full_name.rsplit_once('.')?;
        self.pool
            .get_message_by_name(message)?
            .get_field_by_name(field)
    }

    fn find_method(&self, full_name: &str) -> Option<MethodDescriptor> {
        let (service, method) = full_name.rsplit_once('.')?;
        self.pool
            .get_service_by_name(service)?
            .methods()
            .find(|candidate| candidate.name() == method)
    }

    /// Walks a dotted path of field names from a message, such as
    /// `vehicle.state.flight.instruments.altitude` from the frame message. Returns the last
    /// field, or `None` when a step does not exist.
    pub fn walk(&self, root: &str, path: &str) -> Option<FieldDescriptor> {
        let mut message = self.pool.get_message_by_name(root)?;
        let mut last = None;
        for step in path.split('.') {
            let field = message.get_field_by_name(step)?;
            if let Kind::Message(next) = field.kind() {
                message = next;
            }
            last = Some(field);
        }
        last
    }
}

fn single<'a>(candidates: &[&'a Item]) -> Option<Lookup<'a>> {
    match candidates {
        [] => None,
        [one] => Some(Lookup::Found(one)),
        many => {
            // A type and one of its members can share a name; the type wins when it is alone.
            let containers: Vec<&Item> = many
                .iter()
                .copied()
                .filter(|item| item.kind.is_container())
                .collect();
            match containers.as_slice() {
                [one] => Some(Lookup::Found(one)),
                _ => Some(Lookup::Ambiguous(many.to_vec())),
            }
        }
    }
}

fn score(item: &Item, words: &[String]) -> Option<i32> {
    let name = item.name.to_lowercase();
    let comment = item.comment.to_lowercase();
    let last = name.rsplit('.').next().unwrap_or(&name);
    let mut points = 0;
    for word in words {
        if last == word {
            points += 100;
        } else if last.split('_').any(|segment| segment == word) {
            points += 60;
        } else if name.contains(word.as_str()) || is_end_of_name(&item.protobuf_name, word) {
            points += 40;
        } else if comment.contains(word.as_str()) {
            points += 10;
        } else {
            return None;
        }
    }
    if item.kind.is_container() {
        points += 5;
    }
    Some(points)
}

/// Whether `word` (lowercase) is all of `full_name` after one of its dots.
fn is_end_of_name(full_name: &str, word: &str) -> bool {
    full_name
        .to_lowercase()
        .strip_suffix(word)
        .is_some_and(|before| before.ends_with('.'))
}

/// A word of a query (lowercase) as it is searched for. A name with one of the packages
/// in front, as in `package.Message` or in the gRPC path `/package.Service/Call`, becomes
/// the name without it. Every other word stays as it is.
fn without_package(word: &str, packages: &[String]) -> String {
    packages
        .iter()
        // The packages are sorted: from the end, `a.b` comes before `a`.
        .rev()
        .find_map(|package| {
            word.trim_start_matches(['.', '/'])
                .strip_prefix(package.to_lowercase().as_str())?
                .strip_prefix('.')
        })
        .map_or_else(|| word.to_owned(), |name| name.replace('/', "."))
}

fn relative(full_name: &str, package: &str) -> String {
    full_name
        .strip_prefix(package)
        .and_then(|rest| rest.strip_prefix('.'))
        .unwrap_or(full_name)
        .to_owned()
}

/// The comment the schema file carries at `path`: the comment above the item, then one on
/// the same line.
fn comment_at(file: &FileDescriptor, path: &[i32]) -> String {
    let Some(info) = file.file_descriptor_proto().source_code_info.as_ref() else {
        return String::new();
    };
    let Some(location) = info.location.iter().find(|location| location.path == path) else {
        return String::new();
    };
    let mut parts = Vec::new();
    for comment in [&location.leading_comments, &location.trailing_comments]
        .into_iter()
        .flatten()
    {
        let cleaned = comment
            .lines()
            .map(str::trim)
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_owned();
        if !cleaned.is_empty() {
            parts.push(cleaned);
        }
    }
    parts.join("\n")
}

fn kind_name(kind: &Kind, package: &str) -> String {
    match kind {
        Kind::Double => "double".into(),
        Kind::Float => "float".into(),
        Kind::Int32 => "int32".into(),
        Kind::Int64 => "int64".into(),
        Kind::Uint32 => "uint32".into(),
        Kind::Uint64 => "uint64".into(),
        Kind::Sint32 => "sint32".into(),
        Kind::Sint64 => "sint64".into(),
        Kind::Fixed32 => "fixed32".into(),
        Kind::Fixed64 => "fixed64".into(),
        Kind::Sfixed32 => "sfixed32".into(),
        Kind::Sfixed64 => "sfixed64".into(),
        Kind::Bool => "bool".into(),
        Kind::String => "string".into(),
        Kind::Bytes => "bytes".into(),
        Kind::Message(message) => relative(message.full_name(), package),
        Kind::Enum(enumeration) => relative(enumeration.full_name(), package),
    }
}

fn field_label(field: &FieldDescriptor) -> &'static str {
    if field.is_map() {
        "map"
    } else if field.cardinality() == Cardinality::Repeated {
        "repeated"
    } else if field.field_descriptor_proto().proto3_optional() {
        "optional"
    } else {
        ""
    }
}

fn field_type(field: &FieldDescriptor, package: &str) -> String {
    let kind = kind_name(&field.kind(), package);
    match field_label(field) {
        "" => kind,
        label => format!("{label} {kind}"),
    }
}

fn field_json(field: &FieldDescriptor, package: &str, comment: &str) -> Value {
    let mut out = Map::new();
    out.insert("number".into(), json!(field.number()));
    out.insert("name".into(), json!(field.name()));
    out.insert("type".into(), json!(kind_name(&field.kind(), package)));
    let label = field_label(field);
    if !label.is_empty() {
        out.insert("label".into(), json!(label));
    }
    match field.kind() {
        Kind::Message(_) => {
            out.insert("is".into(), json!("message"));
        }
        Kind::Enum(_) => {
            out.insert("is".into(), json!("enum"));
        }
        _ => {}
    }
    out.insert(
        "presence".into(),
        json!(field.supports_presence() && !field.is_list()),
    );
    if !comment.is_empty() {
        out.insert("comment".into(), json!(comment));
    }
    Value::Object(out)
}

/// Adds the comment of the schema file, when there is one. An item without a comment
/// gets no empty `comment`.
fn put_comment(out: &mut Map<String, Value>, comment: &str) {
    if !comment.is_empty() {
        out.insert("comment".into(), json!(comment));
    }
}

fn enum_values(enumeration: &EnumDescriptor) -> Vec<Value> {
    let file = enumeration.parent_file();
    enumeration
        .values()
        .map(|value| {
            let mut out = Map::new();
            out.insert("number".into(), json!(value.number()));
            out.insert("name".into(), json!(value.name()));
            let comment = comment_at(&file, value.path());
            if !comment.is_empty() {
                out.insert("comment".into(), json!(comment));
            }
            Value::Object(out)
        })
        .collect()
}

fn method_signature(method: &MethodDescriptor, package: &str) -> String {
    format!(
        "({}{}) returns ({}{})",
        if method.is_client_streaming() {
            "stream "
        } else {
            ""
        },
        relative(method.input().full_name(), package),
        if method.is_server_streaming() {
            "stream "
        } else {
            ""
        },
        relative(method.output().full_name(), package),
    )
}

fn method_json(method: &MethodDescriptor, package: &str, comment: &str) -> Value {
    let mut out = Map::new();
    out.insert("call".into(), json!(method.name()));
    out.insert(
        "request".into(),
        json!(relative(method.input().full_name(), package)),
    );
    out.insert(
        "response".into(),
        json!(relative(method.output().full_name(), package)),
    );
    out.insert(
        "type".into(),
        json!(
            match (method.is_client_streaming(), method.is_server_streaming()) {
                (false, false) => "unary",
                (false, true) => "server streaming",
                (true, false) => "client streaming",
                (true, true) => "bidirectional streaming",
            }
        ),
    );
    out.insert(
        "grpc_path".into(),
        json!(format!(
            "/{}/{}",
            method.parent_service().full_name(),
            method.name()
        )),
    );
    if !comment.is_empty() {
        out.insert("comment".into(), json!(comment));
    }
    Value::Object(out)
}
