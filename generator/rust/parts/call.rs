// Written by openapi-mcp-rust. Change the contract or the settings, not this file.
//! What happens around each call, over HTTP and over MCP.

use std::future::Future;

use axum::{
    Json,
    extract::{Request, State},
    http::{Extensions, HeaderValue, StatusCode, header::CONTENT_TYPE},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde_json::json;

use super::Operation;

tokio::task_local! {
    static REQUEST: Extensions;
}

/// What the program has put into the extensions of the request that is answered now,
/// such as who sent it. There is nothing outside of a request and in a task of its own.
#[must_use]
pub fn from_request<D: Clone + Send + Sync + 'static>() -> Option<D> {
    let found = REQUEST.try_with(|request| request.get::<D>().cloned());
    found.ok().flatten()
}

pub(super) async fn with_request<F: Future>(request: Extensions, call: F) -> F::Output {
    REQUEST.scope(request, call).await
}

/// Says who may call what. It is asked before the arguments of a call are looked at, and
/// for each tool before the tools are listed.
pub trait Guard: Clone + Send + Sync + 'static {
    /// Lets the call through, or says why not. `request` is what the program has put into
    /// the extensions of the request.
    fn allow(
        &self,
        operation: &'static Operation,
        request: &Extensions,
    ) -> impl Future<Output = Result<(), Denied>> + Send;
}

/// Why a call is not let through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Denied {
    status: StatusCode,
    reason: String,
}

impl Denied {
    /// The status is that of an answer over HTTP: 401 for a caller who is not known, 403
    /// for one who may not. One that is no error becomes 403. The caller reads the reason.
    pub fn new(status: StatusCode, reason: impl Into<String>) -> Self {
        let is_error = status.is_client_error() || status.is_server_error();
        Self {
            status: if is_error {
                status
            } else {
                StatusCode::FORBIDDEN
            },
            reason: reason.into(),
        }
    }
}

impl IntoResponse for Denied {
    fn into_response(self) -> Response {
        let problem = json!({
            "type": "about:blank",
            "title": self.status.canonical_reason().unwrap_or("Denied"),
            "status": self.status.as_u16(),
            "detail": self.reason,
        });
        let kind = HeaderValue::from_static("application/problem+json");
        (self.status, [(CONTENT_TYPE, kind)], Json(problem)).into_response()
    }
}

/// Asks the guard, and then lets the logic see the extensions of the request.
pub(super) async fn enter<G: Guard>(
    State((operation, guard)): State<(&'static Operation, G)>,
    request: Request,
    next: Next,
) -> Response {
    if let Err(denied) = guard.allow(operation, request.extensions()).await {
        return denied.into_response();
    }
    with_request(request.extensions().clone(), next.run(request)).await
}
