// Written by openapi-mcp-rust. Change the contract or the settings, not this file.
//! The routes over HTTP.

use axum::{
    Router,
    http::Method,
    middleware::from_fn_with_state,
    routing::{MethodFilter, on_service},
};

use super::{Defaults, Host, Logic, OPERATIONS, call::enter, defaults::service};

/// Each route knows its operation and hands the request to the routes of
/// openapi-to-rust. An operation that is not for HTTP has none here and none there, so
/// nothing opens it by mistake.
pub(super) fn routes<T: Logic, H: Host>(logic: &Defaults<T>, host: &H) -> Router {
    let service = service(logic);
    let mut routes = Router::new();
    for operation in OPERATIONS.iter().filter(|operation| operation.over_http) {
        let method = Method::from_bytes(operation.method.as_bytes()).ok();
        let Some(method) = method.and_then(|method| MethodFilter::try_from(method).ok()) else {
            continue;
        };
        let before = from_fn_with_state((operation, host.clone()), enter::<H>);
        let route = on_service(method, service.clone()).route_layer(before);
        routes = routes.route(operation.route, route);
    }
    routes
}
