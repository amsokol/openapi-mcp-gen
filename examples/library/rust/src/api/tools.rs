// Written by openapi-mcp-rust. Change the contract or the settings, not this file.
//! The tools of MCP.

use std::{fmt::Write as _, sync::LazyLock};

use axum::{
    body::to_bytes,
    http::{
        Extensions, HeaderMap, StatusCode,
        header::{CONTENT_LENGTH, CONTENT_TYPE},
        request::Parts,
    },
    response::{IntoResponse, Response},
};
use jsonschema::error::ValidationErrorKind;
use rmcp::{
    ErrorData, RoleServer, ServerHandler,
    model::{
        CacheScope, CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock,
        Implementation, JsonObject, ListToolsResult, PaginatedRequestParams, ServerCapabilities,
        ServerConfig, Tool,
    },
    service::RequestContext,
};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use super::{
    Defaults, Guard, Logic, OPERATIONS, Operation,
    call::with_request,
    calls::{Calls, INSTRUCTIONS, NAME, VERSION},
    service::{InvalidParameter, ProblemDetails, RequestValidationRejection},
};

/// The answer to a call, or why its arguments are not taken.
pub(super) type Answer = Result<Response, RequestValidationRejection>;

/// The operations that can be called over MCP. A server of `rmcp` takes it as its handler.
#[derive(Clone, Debug)]
pub struct Tools<T, G> {
    logic: Defaults<T>,
    guard: G,
}

impl<T: Logic, G: Guard> Tools<T, G> {
    pub(super) const fn new(logic: Defaults<T>, guard: G) -> Self {
        Self { logic, guard }
    }
}

struct Entry {
    operation: &'static Operation,
    tool: Tool,
    check: Option<jsonschema::Validator>,
}

static TOOLS: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    let tools: Vec<Tool> = serde_json::from_str(include_str!("tools.json")).unwrap_or_default();
    let entries = tools.into_iter().filter_map(|tool| {
        let mut operations = OPERATIONS.iter();
        let operation = operations.find(|operation| operation.tool == Some(&*tool.name))?;
        let check = jsonschema::options()
            .with_draft(jsonschema::Draft::Draft202012)
            .should_validate_formats(true)
            .with_pattern_options(jsonschema::PatternOptions::regex())
            .build(&Value::Object((*tool.input_schema).clone()));
        Some(Entry {
            operation,
            tool,
            check: check.ok(),
        })
    });
    entries.collect()
});

impl<T: Logic, G: Guard> ServerHandler for Tools<T, G> {
    fn get_info(&self) -> ServerConfig {
        let capabilities = ServerCapabilities::builder().enable_tools().build();
        let info =
            ServerConfig::new(capabilities).with_server_info(Implementation::new(NAME, VERSION));
        if INSTRUCTIONS.is_empty() {
            info
        } else {
            info.with_instructions(INSTRUCTIONS)
        }
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let request = request(&context);
        let mut tools = Vec::new();
        for entry in TOOLS.iter() {
            if self.guard.allow(entry.operation, &request).await.is_ok() {
                tools.push(entry.tool.clone());
            }
        }
        let mut list = ListToolsResult::with_all_items(tools);
        // Another caller may see other tools.
        list.cache_scope = Some(CacheScope::Private);
        Ok(list)
    }

    async fn call_tool(
        &self,
        call: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let Some(entry) = TOOLS.iter().find(|entry| entry.tool.name == call.name) else {
            let unknown = format!("Unknown tool: {}", call.name);
            return Err(ErrorData::invalid_params(unknown, None));
        };
        let request = request(&context);
        let operation = entry.operation;
        if let Err(denied) = self.guard.allow(operation, &request).await {
            return Ok(result(operation, denied.into_response()).await.into());
        }
        let arguments = checked(entry, call.arguments.unwrap_or_default());
        let answer = match arguments {
            Ok(arguments) => {
                with_request(request, Calls::run(&self.logic, operation, arguments)).await
            }
            Err(refusal) => Err(refusal),
        };
        let response = answer.unwrap_or_else(IntoResponse::into_response);
        Ok(result(operation, response).await.into())
    }
}

/// What the program has put into the extensions of the request.
fn request(context: &RequestContext<RoleServer>) -> Extensions {
    match context.extensions.get::<Parts>() {
        Some(parts) => parts.extensions.clone(),
        None => Extensions::new(),
    }
}

/// The arguments of a call.
pub(super) struct Arguments(JsonObject);

impl Arguments {
    /// The argument with the name.
    pub(super) fn take<V: DeserializeOwned>(
        &mut self,
        name: &str,
    ) -> Result<V, RequestValidationRejection> {
        read(name, self.0.remove(name).unwrap_or(Value::Null))
    }

    /// The members of the body: all that is left.
    pub(super) fn rest<V: DeserializeOwned>(self) -> Result<V, RequestValidationRejection> {
        read("", Value::Object(self.0))
    }

    /// The members of a body that may be left out.
    pub(super) fn rest_if_any<V: DeserializeOwned>(
        self,
    ) -> Result<Option<V>, RequestValidationRejection> {
        if self.0.is_empty() {
            Ok(None)
        } else {
            self.rest().map(Some)
        }
    }
}

fn read<V: DeserializeOwned>(name: &str, value: Value) -> Result<V, RequestValidationRejection> {
    // The reason itself would hold the value, which may be a secret.
    serde_json::from_value(value).map_err(|_| {
        let location = if name.is_empty() {
            String::new()
        } else {
            format!("/{}", pointer(name))
        };
        let error = InvalidParameter {
            code: "format".to_owned(),
            location,
            message: "a value does not fit its format, such as a number that is too large"
                .to_owned(),
        };
        refusal(StatusCode::UNPROCESSABLE_ENTITY, vec![error])
    })
}

/// A name as it stands in a location.
fn pointer(name: &str) -> String {
    name.replace('~', "~0").replace('/', "~1")
}

/// Holds the arguments against the schema of the tool, before the logic sees them.
fn checked(entry: &Entry, arguments: JsonObject) -> Result<Arguments, RequestValidationRejection> {
    let Some(check) = &entry.check else {
        return Err(refusal(StatusCode::INTERNAL_SERVER_ERROR, Vec::new()));
    };
    let whole = Value::Object(arguments);
    // As many problems at once as over HTTP, with codes of the same kind. The text says more,
    // since a model corrects its call by it, but holds no value, which may be a secret.
    let errors = check.iter_errors(&whole).take(16);
    let errors = errors.map(|error| {
        let mut location = error.instance_path().to_string();
        if let ValidationErrorKind::Required { property } = error.kind() {
            let property = property.as_str().unwrap_or_default();
            location = format!("{location}/{}", pointer(property));
        }
        InvalidParameter {
            code: snake(error.kind().keyword()),
            location,
            message: error.masked().to_string(),
        }
    });
    let mut errors: Vec<_> = errors.collect();
    errors.sort_by(|left, right| left.location.cmp(&right.location));
    match whole {
        Value::Object(arguments) if errors.is_empty() => Ok(Arguments(arguments)),
        _ => Err(refusal(StatusCode::UNPROCESSABLE_ENTITY, errors)),
    }
}

/// `min_length` for `minLength`, as over HTTP.
fn snake(keyword: &str) -> String {
    let mut text = String::new();
    for letter in keyword.chars() {
        if letter.is_ascii_uppercase() {
            text.push('_');
        }
        text.push(letter.to_ascii_lowercase());
    }
    text
}

/// The same refusal as over HTTP.
fn refusal(status: StatusCode, errors: Vec<InvalidParameter>) -> RequestValidationRejection {
    RequestValidationRejection(ProblemDetails {
        r#type: "https://openapi-to-rust.dev/problems/validation".to_owned(),
        title: "Request validation failed".to_owned(),
        status: status.as_u16(),
        code: "request_validation_failed".to_owned(),
        errors,
    })
}

/// The answer over HTTP as the result of a tool: a good one by its members, an error by
/// its text.
async fn result(operation: &Operation, response: Response) -> CallToolResult {
    let (parts, body) = response.into_parts();
    let body = to_bytes(body, usize::MAX).await.unwrap_or_default();
    if parts.status.is_success() {
        return good(operation, parts.status, &parts.headers, &body);
    }
    let mut text = parts.status.to_string();
    for (name, value) in &parts.headers {
        if name != CONTENT_TYPE && name != CONTENT_LENGTH {
            let value = String::from_utf8_lossy(value.as_bytes());
            let _ = write!(text, "\n{name}: {value}");
        }
    }
    if !body.is_empty() {
        let _ = write!(text, "\n{}", String::from_utf8_lossy(&body));
    }
    CallToolResult::error(vec![ContentBlock::text(text)])
}

fn good(
    operation: &Operation,
    status: StatusCode,
    headers: &HeaderMap,
    body: &[u8],
) -> CallToolResult {
    let body = serde_json::from_slice::<Value>(body).ok();
    if operation.headers.is_empty() {
        return body.map_or_else(
            || CallToolResult::success(vec![ContentBlock::text(status.to_string())]),
            CallToolResult::structured,
        );
    }
    let mut members = match body {
        Some(Value::Object(members)) if !operation.answer_apart => members,
        Some(body) => Map::from_iter([("body".to_owned(), body)]),
        None => Map::new(),
    };
    for (name, is_json) in operation.headers {
        let Some(value) = headers.get(*name) else {
            continue;
        };
        let text = String::from_utf8_lossy(value.as_bytes());
        let value = serde_json::from_str(&text).ok().filter(|_| *is_json);
        members.insert((*name).to_owned(), value.unwrap_or_else(|| json!(text)));
    }
    CallToolResult::structured(Value::Object(members))
}

#[cfg(test)]
mod tests {
    use super::{OPERATIONS, TOOLS};

    #[test]
    fn every_tool_is_there_and_can_be_checked() {
        let named = OPERATIONS
            .iter()
            .filter(|operation| operation.tool.is_some());
        assert_eq!(TOOLS.len(), named.count());
        assert!(TOOLS.iter().all(|entry| entry.check.is_some()));
    }
}
