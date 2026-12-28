//! The tools of MCP: what a client is told of each operation.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};

use crate::marks::Marks;
use crate::operations::{ONLY_HTTP, Operation, json_schema};
use crate::report::Report;
use crate::walk::{Inside, inside, is_mark};
use crate::{Document, below, key};

/// A tool.
#[derive(Clone, Debug)]
pub struct Tool {
    /// What a client is told of it, as MCP writes it.
    pub told: Value,
    /// Whether the body of a request is an argument of its own, `body`, or its members
    /// are arguments beside the parameters.
    pub body_apart: bool,
    /// The headers of the good answer that are a part of the result.
    pub headers: Vec<Header>,
    /// Whether the body of the good answer stands in a result under `body`, or its
    /// members stand beside the headers.
    pub answer_apart: bool,
}

/// A header of an answer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Header {
    /// Its name.
    pub name: String,
    /// Whether its text is the JSON of a number or a boolean, or a text as it is.
    pub is_json: bool,
}

/// The keys that a schema may have so that its members can stand beside others.
const PLAIN: [&str; 11] = [
    "$comment",
    "additionalProperties",
    "deprecated",
    "description",
    "example",
    "examples",
    "externalDocs",
    "properties",
    "required",
    "title",
    "type",
];

/// The members of an object that is nothing but its members, by the place of its schema. One
/// of which no member is known may have any.
fn members(document: &Document, schema: &str) -> Option<Vec<String>> {
    let mut chain = document.chain(schema);
    let end = chain.pop()?;
    let beside = |key: &String| {
        is_mark(key) || ["$ref", "deprecated", "description", "title"].contains(&key.as_str())
    };
    let references = chain.iter().flat_map(|place| document.keys(place));
    let plain = |key: &String| is_mark(key) || PLAIN.contains(&key.as_str());
    let open = document.at(&below(&end, "additionalProperties"));
    let members = document.keys(&below(&end, "properties"));
    let is_known = !members.is_empty() || open.is_some();
    let is_plain = references.collect::<Vec<_>>().iter().all(beside)
        && document.keys(&end).iter().all(plain)
        && document.text(&end, "type") == "object"
        && open.is_none_or(|open| *open == Value::Bool(false));
    (is_plain && is_known).then_some(members)
}

/// Whether the body of a request is an argument of its own.
pub fn is_body_apart(document: &Document, operation: &Operation) -> bool {
    let Some(body) = &operation.body else {
        return false;
    };
    let Some(schema) = &body.schema else {
        return true;
    };
    let Some(members) = members(document, schema) else {
        return true;
    };
    let required = below(&document.end(schema), "required");
    let taken = |member| {
        operation
            .parameters
            .iter()
            .any(|other| other.name == member)
    };
    // Without the body its required members are not required, and no schema of the
    // arguments could say so.
    let conditional = !body.required && !document.items(&required).is_empty();
    conditional || members.iter().any(|member| taken(member.clone()))
}

/// Makes the tool of an operation, or tells why it cannot be one.
pub fn tool(
    document: &Document,
    marks: &Marks,
    report: &mut Report,
    operation: &Operation,
) -> Option<Tool> {
    let before = report.problems.len();
    let body_apart = is_body_apart(document, operation);
    let input = input(document, marks, report, operation, body_apart);
    let (output, headers, answer_apart) = output(document, marks, report, operation);
    let mut told = Map::new();
    told.insert("name".to_owned(), json!(operation.name));
    let place = operation.place.as_str();
    let (summary, words) = (
        document.text(place, "summary"),
        document.text(place, "description"),
    );
    if !summary.is_empty() {
        told.insert("title".to_owned(), json!(summary));
    }
    let deprecated = if document.says(place, "deprecated") {
        "Deprecated."
    } else {
        ""
    };
    let words = if words.is_empty() { summary } else { words };
    let mut words = vec![words, deprecated];
    words.retain(|words| !words.is_empty());
    if !words.is_empty() {
        told.insert("description".to_owned(), json!(words.join("\n\n")));
    }
    told.insert("annotations".to_owned(), hints(marks, report, operation));
    told.insert("inputSchema".to_owned(), input);
    // A client holds each result against the schema, and an answer of the host does not fit it.
    if let Some(output) = output.filter(|_| !marks.host_answers(place)) {
        told.insert("outputSchema".to_owned(), output);
    }
    (report.problems.len() == before).then_some(Tool {
        told: Value::Object(told),
        body_apart,
        headers,
        answer_apart,
    })
}

/// What a client is told of the effect of a tool: a mark says it, or else the method,
/// by what HTTP promises of it.
fn hints(marks: &Marks, report: &mut Report, operation: &Operation) -> Value {
    let (place, method) = (operation.place.as_str(), operation.method.as_str());
    let safe = ["GET", "HEAD", "OPTIONS", "TRACE"].contains(&method);
    let mut hints = Map::new();
    if let Some(reaches_out) = marks.open_world(place) {
        hints.insert("openWorldHint".to_owned(), json!(reaches_out));
    }
    let reads = marks.read_only(place);
    let only_reads = reads.unwrap_or(safe);
    let destroys = marks.destructive(place, method == "DELETE" && !only_reads);
    if only_reads {
        if destroys == Some(true) {
            let by = if reads.is_some() {
                "another mark"
            } else {
                "its method"
            };
            report.add(
                place,
                format!("A mark says that the operation destroys something, and it only reads by {by}."),
                "take the mark away, or say with a mark for \"read-only\" that the operation does more than read.",
            );
        }
        // The other hints speak only of a tool that changes something.
        hints.insert("readOnlyHint".to_owned(), json!(true));
        return Value::Object(hints);
    }
    let repeated = marks.idempotent(place);
    let repeated = repeated.unwrap_or(safe || ["PUT", "DELETE"].contains(&method));
    hints.insert("readOnlyHint".to_owned(), json!(false));
    hints.insert("idempotentHint".to_owned(), json!(repeated));
    if let Some(destroys) = destroys {
        hints.insert("destructiveHint".to_owned(), json!(destroys));
    }
    Value::Object(hints)
}

fn input(
    document: &Document,
    marks: &Marks,
    report: &mut Report,
    operation: &Operation,
    body_apart: bool,
) -> Value {
    let mut schemas = Schemas::new(document, marks);
    let mut members = Map::new();
    let mut required = Vec::new();
    for parameter in &operation.parameters {
        let mut schema = schemas.copy(&parameter.schema);
        describe(&mut schema, document.text(&parameter.place, "description"));
        if document.says(&parameter.place, "deprecated") {
            add(&mut schema, "deprecated", json!(true));
        }
        members.insert(parameter.name.clone(), schema);
        if parameter.required {
            required.push(json!(parameter.name));
        }
    }
    let mut words = marks.input(&operation.place).cloned().unwrap_or_default();
    if let Some(body) = &operation.body {
        let Some(schema) = &body.schema else {
            let content = document.keys(&below(&body.place, "content"));
            let what = format!(
                "A tool takes only JSON, and the body is {}.",
                kinds(&content)
            );
            report.add(&body.place, what, ONLY_HTTP);
            return Value::Null;
        };
        let said = document.text(&body.place, "description");
        if body_apart {
            let mut schema = schemas.copy(schema);
            describe(&mut schema, said);
            members.insert("body".to_owned(), schema);
            if body.required {
                required.push(json!("body"));
            }
        } else {
            let end = document.end(schema);
            for place in document.keys(&below(&end, "properties")) {
                let member = below(&below(&end, "properties"), &place);
                members.insert(place, schemas.copy(&member));
            }
            let own = document.at(&below(&end, "required"));
            required.extend(own.and_then(Value::as_array).into_iter().flatten().cloned());
            // What stands beside a reference goes before what it leads to.
            for place in document.chain(schema) {
                words.or(
                    document.text(&place, "title"),
                    document.text(&place, "description"),
                );
                words.is_deprecated |= document.says(&place, "deprecated");
            }
            words.or("", said);
        }
    }
    let mut whole = json!({ "type": "object", "additionalProperties": false });
    describe(&mut whole, &words.description);
    if !words.title.is_empty() {
        add(&mut whole, "title", json!(words.title));
    }
    if words.is_deprecated {
        add(&mut whole, "deprecated", json!(true));
    }
    if !members.is_empty() {
        add(&mut whole, "properties", Value::Object(members));
    }
    if !required.is_empty() {
        add(&mut whole, "required", Value::Array(required));
    }
    schemas.finish(whole)
}

/// What a good answer looks like, its headers, and whether its body stands apart.
fn output(
    document: &Document,
    marks: &Marks,
    report: &mut Report,
    operation: &Operation,
) -> (Option<Value>, Vec<Header>, bool) {
    let nothing = (None, Vec::new(), false);
    let answers = below(&operation.place, "responses");
    let mut good = document.keys(&answers);
    good.retain(|status| status.starts_with('2'));
    // The answer for all others is a good one when nothing else is.
    let other = document
        .find(&answers, "default")
        .filter(|_| good.is_empty());
    let good = good.iter().map(|status| below(&answers, status));
    let good = good.chain(other).map(|place| document.end(&place));
    let good: Vec<String> = good.collect();

    let mut bodies = Vec::new();
    for place in &good {
        let content = document.keys(&below(place, "content"));
        let schema = json_schema(document, place);
        if schema.is_none() && !content.is_empty() {
            let what = format!(
                "A tool gives only JSON, and the answer is {}.",
                kinds(&content)
            );
            report.add(place, what, ONLY_HTTP);
        }
        bodies.extend(schema);
    }
    let headers = headers(document, report, &good);
    if headers.is_empty() {
        // A client holds each result against the schema, so there is none when an
        // answer may come without a body.
        if bodies.is_empty() || bodies.len() < good.len() {
            return nothing;
        }
        let mut schemas = Schemas::new(document, marks);
        let mut each: Vec<Value> = bodies.iter().map(|body| schemas.unfolded(body)).collect();
        let whole = if each.len() == 1 {
            each.remove(0)
        } else {
            json!({ "anyOf": each })
        };
        return (Some(schemas.finish(whole)), headers, false);
    }
    if good.len() > 1 {
        let what = "Of several good answers one has headers, and a result of a tool would not say which answer it is.";
        let remedy = format!("take the headers out, or {ONLY_HTTP}");
        report.add(&answers, what, remedy);
        return nothing;
    }

    let mut schemas = Schemas::new(document, marks);
    let taken = |member: &String| headers.iter().any(|header| header.name == *member);
    let body = bodies.first();
    let beside = body.is_none_or(|body| {
        members(document, body).is_some_and(|members| !members.iter().any(taken))
    });
    let mut whole = match body {
        Some(body) if beside => schemas.unfolded(body),
        Some(body) => {
            let body = schemas.copy(body);
            json!({ "type": "object", "properties": { "body": body }, "required": ["body"] })
        }
        None => json!({ "type": "object" }),
    };
    for place in good.iter().flat_map(|place| header_places(document, place)) {
        let end = document.end(&place);
        let mut schema = schemas.copy(&below(&end, "schema"));
        describe(&mut schema, document.text(&end, "description"));
        let name = key(&place);
        if document.says(&end, "required")
            && let Some(whole) = whole.as_object_mut()
            && let Some(required) = whole.entry("required").or_insert(json!([])).as_array_mut()
        {
            required.push(json!(name));
        }
        if let Some(whole) = whole.as_object_mut()
            && let Some(members) = whole
                .entry("properties")
                .or_insert(json!({}))
                .as_object_mut()
        {
            members.insert(name, schema);
        }
    }
    (Some(schemas.finish(whole)), headers, !beside)
}

/// The places of the headers of an answer. `OpenAPI` passes over `Content-Type`.
fn header_places(document: &Document, answer: &str) -> Vec<String> {
    let headers = below(answer, "headers");
    let names = document.keys(&headers).into_iter();
    names
        .filter(|name| !name.eq_ignore_ascii_case("content-type"))
        .map(|name| below(&headers, &name))
        .collect()
}

fn headers(document: &Document, report: &mut Report, answers: &[String]) -> Vec<Header> {
    let mut headers = Vec::new();
    for place in answers
        .iter()
        .flat_map(|answer| header_places(document, answer))
    {
        let schema = document.end(&below(&document.end(&place), "schema"));
        let is_json = match document.text(&schema, "type") {
            "string" => false,
            "boolean" | "integer" | "number" => true,
            _ => {
                let what =
                    "A result of a tool can hold only a header with one text, number or boolean.";
                let remedy = format!("take the header out, or {ONLY_HTTP}");
                report.add(&place, what, remedy);
                continue;
            }
        };
        let name = key(&place);
        headers.push(Header { name, is_json });
    }
    headers
}

/// The media types of a body, as a message names them.
pub fn kinds(content: &[String]) -> String {
    let kinds: Vec<_> = content.iter().map(|kind| format!("`{kind}`")).collect();
    kinds.join(" or ")
}

fn add(schema: &mut Value, key: &str, value: Value) {
    if let Some(schema) = schema.as_object_mut() {
        schema.insert(key.to_owned(), value);
    }
}

/// Gives a schema these words, when there are any, in place of its own.
fn describe(schema: &mut Value, words: &str) {
    if !words.is_empty() {
        add(schema, "description", json!(words));
    }
}

/// Copies schemas of the document into one that stands alone, as MCP needs it.
struct Schemas<'a> {
    document: &'a Document,
    marks: &'a Marks,
    /// The names of the schemas that the copies refer to.
    named: BTreeSet<String>,
}

impl<'a> Schemas<'a> {
    const fn new(document: &'a Document, marks: &'a Marks) -> Self {
        Self {
            document,
            marks,
            named: BTreeSet::new(),
        }
    }

    /// The schema at a place, without the keys that only `OpenAPI` knows.
    fn copy(&mut self, place: &str) -> Value {
        let Some(Value::Object(object)) = self.document.at(place) else {
            return self.document.at(place).cloned().unwrap_or(json!({}));
        };
        let mut copy = Map::new();
        for (name, value) in object {
            let below = below(place, name);
            let value = match (name.as_str(), inside(name)) {
                ("discriminator" | "externalDocs" | "xml", _) => continue,
                ("example", _) => {
                    copy.entry("examples").or_insert_with(|| json!([value]));
                    continue;
                }
                ("$ref", _) => {
                    let name = key(value.as_str().unwrap_or_default());
                    let reference = json!(format!("#/$defs/{name}"));
                    self.named.insert(name);
                    reference
                }
                (_, Inside::Schema) => self.copy(&below),
                (_, Inside::Schemas) => {
                    let names = self.document.keys(&below).into_iter();
                    let each = names.map(|name| {
                        let schema = self.copy(&crate::below(&below, &name));
                        (name, schema)
                    });
                    Value::Object(each.collect())
                }
                (_, Inside::List) => {
                    let places = self.document.items(&below).into_iter();
                    Value::Array(places.map(|place| self.copy(&place)).collect())
                }
                _ if is_mark(name) => continue,
                _ => value.clone(),
            };
            copy.insert(name.clone(), value);
        }
        if let Some(lines) = self.marks.values(place) {
            let own = copy.get("description").and_then(Value::as_str);
            let words = own.map_or(lines.to_owned(), |own| format!("{own}\n\n{lines}"));
            copy.insert("description".to_owned(), json!(words));
        }
        Value::Object(copy)
    }

    /// The schema at a place, with what a reference leads to in its place. A client of
    /// an older MCP takes only a result whose schema says that it is an object.
    fn unfolded(&mut self, place: &str) -> Value {
        let mut chain = self.document.chain(place);
        let end = chain.pop().unwrap_or_default();
        let mut whole = self.copy(&end);
        for place in chain.iter().rev() {
            // What stands beside a reference goes before what it leads to.
            let beside = self.document.at(place).and_then(Value::as_object);
            for (name, value) in beside.into_iter().flatten() {
                if name != "$ref" && inside(name) == Inside::Nothing && !is_mark(name) {
                    add(&mut whole, name, value.clone());
                }
            }
        }
        whole
    }

    /// The schema with those that it refers to beside it.
    fn finish(mut self, mut whole: Value) -> Value {
        let mut beside = Map::new();
        loop {
            let left = self.named.iter().find(|name| !beside.contains_key(*name));
            let Some(name) = left.cloned() else {
                break;
            };
            let schema = self.copy(&below("/components/schemas", &name));
            beside.insert(name, schema);
        }
        if !beside.is_empty() {
            add(&mut whole, "$defs", Value::Object(beside));
        }
        whole
    }
}
