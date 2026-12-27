//! Who comes in, and what each may do.

use std::{collections::HashMap, future::ready, sync::Arc};

use axum::{
    extract::{Request, State},
    http::{Extensions, StatusCode, header::AUTHORIZATION},
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::api::{Denied, Guard, Operation};

/// Someone who showed a token that the library knows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Caller {
    /// The name.
    pub name: String,
    /// Whether they work in the library.
    pub is_staff: bool,
}

/// The callers by their tokens. A real program would ask the service that gives them out.
pub type Callers = Arc<HashMap<String, Caller>>;

/// Finds out who calls and puts them into the request, for the guard and for the logic.
/// A token that nobody has is refused; a call without one goes on as that of a stranger.
pub(crate) async fn who_calls(
    State(callers): State<Callers>,
    mut request: Request,
    next: Next,
) -> Response {
    if let Some(shown) = request.headers().get(AUTHORIZATION) {
        let token = shown
            .to_str()
            .ok()
            .and_then(|shown| shown.strip_prefix("Bearer "));
        let Some(caller) = token.and_then(|token| callers.get(token)).cloned() else {
            return StatusCode::UNAUTHORIZED.into_response();
        };
        request.extensions_mut().insert(caller);
    }
    next.run(request).await
}

/// Lets a call through by the mark `x-allowed-to` of its operation.
#[derive(Clone, Copy, Debug)]
pub struct Rights;

impl Guard for Rights {
    fn allow(
        &self,
        operation: &'static Operation,
        request: &Extensions,
    ) -> impl Future<Output = Result<(), Denied>> + Send {
        let allowed = match (operation.marks.allowed_to, request.get::<Caller>()) {
            (Some("anyone"), _) | (Some("reader"), Some(_)) => Ok(()),
            (Some("staff"), Some(caller)) if caller.is_staff => Ok(()),
            (Some("reader" | "staff"), None) => {
                let reason = "Show who you are.";
                Err(Denied::new(StatusCode::UNAUTHORIZED, reason))
            }
            _ => Err(Denied::new(StatusCode::FORBIDDEN, "This is not for you.")),
        };
        ready(allowed)
    }
}
