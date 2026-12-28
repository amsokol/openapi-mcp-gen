//! The errors of an operation. Over HTTP a caller has the status and the body, so one
//! that cannot be told from another by them is lost, and the plugin loses some by itself.

use std::collections::BTreeMap;

use openapi_mcp_contract::below;
use serde_json::Value;

use super::{Carrier, Owner, name_of};
use crate::model::targets;

/// Where a response has an error.
pub(super) enum Found {
    /// It has a body with this schema.
    Body(String),
    /// It has no body.
    Bare,
    /// The response does not have it.
    Nowhere,
}

impl<'a> Carrier<'a> {
    /// The errors of an operation, its own and those of the service, with their statuses.
    /// Both may name the same one.
    pub(super) fn errors(&self, operation: &str, service: &'a Value) -> BTreeMap<&'a str, u64> {
        let operation = self.shape(operation);
        let own = operation.map(|operation| targets(operation.value, "errors"));
        own.into_iter()
            .flatten()
            .chain(targets(service, "errors"))
            .filter_map(|id| {
                let error = self.shape(id)?;
                let status = error.get("httpError").and_then(Value::as_u64);
                let of_client = error.get("error").and_then(Value::as_str) == Some("client");
                Some((id, status.unwrap_or(if of_client { 400 } else { 500 })))
            })
            .collect()
    }

    /// Goes through the errors that share a status in one operation. They are kept for
    /// [`Carrier::sharing`], and two of them that can look the same are told.
    pub(super) fn sharing_of(&mut self, errors: &BTreeMap<&'a str, u64>) {
        let mut statuses: BTreeMap<u64, Vec<&str>> = BTreeMap::new();
        for (id, status) in errors {
            statuses.entry(*status).or_default().push(id);
        }
        for (status, errors) in statuses {
            for (index, id) in errors.iter().enumerate() {
                if errors.len() > 1 {
                    self.sharing.insert((*id).to_owned());
                }
                let mut before = errors.iter().take(index);
                if let Some(other) = before.find(|other| !self.are_apart(id, other)) {
                    self.tell(
                        id,
                        &format!("It has the status {status}, as {other} has, and nobody who calls over HTTP can surely tell the two apart."),
                        "give one of them a status of its own, or a required member that the other does not have, or give both a required member that never has the same value: an enum, or a text whose value a trait gives, named with --constant.",
                    );
                }
            }
        }
    }

    /// Whether the bodies of two errors never look the same: one always has a member that the
    /// other never has, or both always have one whose values are never equal.
    fn are_apart(&self, one: &str, other: &str) -> bool {
        let (one, other) = (self.members(one), self.members(other));
        let is_required = |member: &Owner<'_>| member.get("required").is_some();
        let same = |member: &Owner<'a>, among: &[Owner<'a>]| {
            let mut among = among.iter();
            among
                .find(|other| other.wire_name() == member.wire_name())
                .cloned()
        };
        let has_its_own = |one: &[Owner<'a>], other: &[Owner<'a>]| {
            let mut required = one.iter().filter(|member| is_required(member));
            required.any(|member| same(member, other).is_none())
        };
        has_its_own(&one, &other)
            || has_its_own(&other, &one)
            || one
                .iter()
                .filter(|member| is_required(member))
                .any(|member| {
                    same(member, &other).is_some_and(|other| {
                        is_required(&other) && self.never_equal(member, &other)
                    })
                })
    }

    /// Finds an error in the response of its status. The plugin keeps only one of those
    /// that share a status, unless it is told otherwise.
    pub(super) fn error_body(&self, id: &str, response: &str, body: Option<String>) -> Found {
        let name = name_of(id);
        let is_it = |place: &str| {
            place
                .strip_prefix("/components/schemas/")
                .is_some_and(|other| {
                    other == name || other.strip_suffix("ResponseContent") == Some(name)
                })
        };
        let Some(body) = body else {
            let description = self.openapi.text(response, "description");
            return if description.starts_with(&format!("{name} ")) {
                Found::Bare
            } else {
                Found::Nowhere
            };
        };
        if is_it(&body) {
            return Found::Body(body);
        }
        self.openapi
            .items(&below(&body, "oneOf"))
            .into_iter()
            .map(|choice| self.openapi.resolve(&choice))
            .find(|place| is_it(place))
            .map_or(Found::Nowhere, Found::Body)
    }

    pub(super) fn no_error(&mut self, id: &str, status: u64) {
        self.tell(
            id,
            &format!("OpenAPI does not have the error under its status {status}."),
            "set \"onErrorStatusConflict\" to \"oneOf\" for the plugin openapi in smithy-build.json, or give the error a body or a status of its own.",
        );
    }
}
