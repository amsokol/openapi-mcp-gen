//! What the contract says of who may enter. The plugin writes it as `security`, but it
//! loses `@optionalAuth` and the schemes that it does not know: the document would then
//! demand of a caller what the contract does not, or say nothing of it.

use std::collections::BTreeSet;

use openapi_mcp_contract::below;
use serde_json::{Value, json};

use super::{Carrier, ONE_BUILD, Owner};
use crate::model::text;
use crate::traits::AUTHENTICATION;

const SCHEMES: &str = "/components/securitySchemes";

impl<'a> Carrier<'a> {
    /// Holds the schemes of the service against the document, and gives those that an
    /// operation demands when it says nothing itself. `None` when the document has not
    /// all of them, and what it says of the operations is wrong for that reason alone.
    pub(super) fn authentication(&mut self, service: &Owner<'a>) -> Option<BTreeSet<&'a str>> {
        let known: Vec<_> = service
            .traits()
            .filter(|(id, _)| self.is_scheme(id))
            .collect();
        let mut whole = true;
        for (id, value) in &known {
            whole &= self.scheme(service, id, value);
        }
        if !whole {
            return None;
        }
        let demanded = named(service).unwrap_or_else(|| known.iter().map(|(id, _)| *id).collect());
        self.demanded(service, &demanded, "");
        Some(demanded)
    }

    /// Holds what an operation demands against the document, and writes there that it
    /// serves a caller who shows nothing.
    pub(super) fn authentication_of(
        &mut self,
        operation: &Owner<'a>,
        place: &str,
        of_service: &BTreeSet<&'a str>,
    ) {
        let own = named(operation);
        let demanded = own.as_ref().unwrap_or(of_service);
        // Where neither says anything of the operation, what they say of all stands.
        if own.is_some() || self.openapi.find(place, "security").is_some() {
            self.demanded(operation, demanded, place);
        }
        if operation.get("optionalAuth").is_none() || demanded.is_empty() {
            return;
        }
        let mut security = self.security(place);
        if !security.contains(&json!({})) {
            security.push(json!({}));
            self.openapi.set(place, "security", Value::Array(security));
        }
    }

    /// Whether the trait of a service is a scheme of authentication, one of Smithy or one
    /// that the contract defines.
    fn is_scheme(&self, id: &str) -> bool {
        let name = id.strip_prefix("smithy.api#");
        let definition = self.model.shape(id).and_then(|shape| shape.get("traits"));
        name.is_some_and(|name| AUTHENTICATION.contains(&name))
            || definition.is_some_and(|traits| traits.get("smithy.api#authDefinition").is_some())
    }

    /// Whether the document says how a scheme works; if not, it is told.
    fn scheme(&mut self, service: &Owner<'_>, id: &str, value: &Value) -> bool {
        let Some(written) = self.openapi.at(&below(SCHEMES, &key(id))) else {
            self.tell(
                &service.id,
                &format!("OpenAPI does not say how {id} works."),
                "use @httpBearerAuth, @httpBasicAuth or @httpApiKeyAuth, which the plugin openapi knows, or a mark of your own.",
            );
            return false;
        };
        let same = ["name", "in", "scheme"].into_iter().all(|key| {
            let of_contract = text(value, key);
            of_contract.is_empty() || text(written, key) == of_contract
        });
        if !same {
            self.tell(
                &service.id,
                &format!("OpenAPI describes {id} in another way than the contract."),
                ONE_BUILD,
            );
        }
        same
    }

    /// Fails when the document demands another authentication at the place. Any one of
    /// the schemes is enough, so their order says nothing to a server.
    fn demanded(&mut self, owner: &Owner<'_>, demanded: &BTreeSet<&str>, place: &str) {
        let demanded: Vec<_> = demanded.iter().map(|id| json!({ key(id): [] })).collect();
        let is_optional = owner.get("optionalAuth").is_some();
        let there = self.security(place);
        let same = demanded.iter().all(|scheme| there.contains(scheme))
            && there
                .iter()
                .all(|scheme| demanded.contains(scheme) || is_optional && *scheme == json!({}));
        if !same {
            self.tell(
                &owner.id,
                "OpenAPI demands another authentication than the contract.",
                ONE_BUILD,
            );
        }
    }

    /// What the document demands at the place: of an operation that says nothing itself,
    /// what it demands of all.
    fn security(&self, place: &str) -> Vec<Value> {
        let own = self.openapi.find(place, "security");
        let security = own.or_else(|| self.openapi.find("", "security"));
        let security = security.and_then(|security| self.openapi.at(&security)?.as_array());
        security.cloned().unwrap_or_default()
    }
}

/// The schemes that `@auth` of a service or of an operation names.
fn named<'a>(owner: &Owner<'a>) -> Option<BTreeSet<&'a str>> {
    let named = owner.get("auth")?.as_array()?;
    Some(named.iter().filter_map(Value::as_str).collect())
}

/// The name of a scheme in the document of the plugin.
fn key(id: &str) -> String {
    id.replace('#', ".")
}
