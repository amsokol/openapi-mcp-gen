//! The members that have only one value, which a trait of their structure gives.

use serde_json::{Value, json};

use super::{Carrier, Owner, text};
use crate::constant::Constant;

impl<'a> Carrier<'a> {
    /// Fails when a trait that has to give a value is none of the contract.
    pub(super) fn known_constants(&mut self) {
        for constant in self.constants {
            let is_trait = self
                .shape(&constant.id)
                .is_some_and(|shape| shape.get("trait").is_some());
            if !is_trait {
                self.tell(
                    &constant.id,
                    "The model has no such trait.",
                    "name with --constant a trait of the contract, by its whole ID.",
                );
            }
        }
    }

    /// The traits of a structure that give one of its members its value.
    fn given<'o>(
        &self,
        owner: &'o Owner<'a>,
    ) -> impl Iterator<Item = (&'a Constant, &'a Value)> + use<'a, 'o> {
        let constants = self.constants;
        owner.traits().flat_map(move |(id, value)| {
            let constants = constants.iter().filter(move |constant| constant.id == id);
            constants.map(move |constant| (constant, value))
        })
    }

    /// Fails when a trait of the structure gives a value that no member can have.
    pub(super) fn constants_of(&mut self, owner: &Owner<'a>) {
        for (Constant { id, member }, value) in self.given(owner) {
            let place = format!("{}${member}", owner.id);
            if !self
                .members(&owner.id)
                .iter()
                .any(|other| other.id == place)
            {
                self.tell(
                    &owner.id,
                    &format!("The trait {id} gives the value of the member \"{member}\", which the structure does not have."),
                    "add the member, or name with --constant the member that has the value.",
                );
            } else if !value.is_string() {
                self.tell(
                    &owner.id,
                    &format!("The value of the trait {id} is no text, so it cannot be the value of the member \"{member}\"."),
                    "make the trait a string or an enum, or leave it out of --constant.",
                );
            }
        }
    }

    /// The texts that a trait of its structure gives the member, each with the trait.
    fn texts(&self, member: &Owner<'_>) -> Vec<(&'a str, &'a str)> {
        let Some((id, name)) = member.id.split_once('$') else {
            return Vec::new();
        };
        let Some(owner) = self.shape(id) else {
            return Vec::new();
        };
        let given = self.given(&owner);
        given
            .filter(|(constant, _)| constant.member == name)
            .filter_map(|(constant, value)| Some((constant.id.as_str(), value.as_str()?)))
            .collect()
    }

    /// Writes the only value of a member, when a trait gives it one.
    pub(super) fn constant(&mut self, member: &Owner<'a>, kind: &str, place: &str) {
        let texts = self.texts(member);
        let Some((id, text)) = texts.first() else {
            return;
        };
        if let Some((other, differs)) = texts.iter().find(|(_, other)| other != text) {
            self.tell(
                &member.id,
                &format!("The trait {other} gives the member the value \"{differs}\", and {id} gives it \"{text}\"."),
                "name with --constant only one trait for the member.",
            );
        } else if !matches!(kind, "enum" | "string") {
            self.tell(
                &member.id,
                &format!("The trait {id} gives the member its only value, a text, and the member is of the type {kind}."),
                "make the member a string or an enum, or leave the trait out of --constant.",
            );
        } else if kind == "enum" && !self.values(member.target()).contains(&&json!(text)) {
            self.tell(
                &member.id,
                &format!("The trait {id} gives the member the value \"{text}\", which its enum does not have."),
                "add the value to the enum, or give the trait one of its values.",
            );
        } else if member.get("required").is_none() {
            self.tell(
                &member.id,
                &format!(
                    "The trait {id} gives the member its only value, and the member may be missing."
                ),
                "put @required on it.",
            );
        } else if !self.has_room(member, text) {
            self.tell(
                &member.id,
                &format!("The trait {id} gives the member the value \"{text}\", which @length does not allow."),
                "change the limit, or give the trait another value.",
            );
        } else if member
            .get("default")
            .is_some_and(|other| !other.is_null() && other != text)
        {
            self.tell(
                &member.id,
                &format!("The trait {id} gives the member the value \"{text}\", and its default is another one."),
                "take the default away.",
            );
        } else {
            self.openapi.set(place, "const", json!(text));
        }
    }

    /// Whether the limit of the length, that of the member or else of its shape, lets the
    /// text be its value.
    fn has_room(&self, member: &Owner<'_>, text: &str) -> bool {
        let shape = self.shape(member.target());
        let limit = member.get("length");
        let limit = limit.or_else(|| shape.and_then(|shape| shape.get("length")));
        let at = |key, other| {
            limit
                .and_then(|limit| limit.get(key)?.as_u64())
                .unwrap_or(other)
        };
        let length = u64::try_from(text.chars().count()).unwrap_or(u64::MAX);
        (at("min", 0)..=at("max", u64::MAX)).contains(&length)
    }

    /// Fails when a trait that has to give a member its value stands where there is none.
    pub(super) fn is_on_a_structure(&mut self, owner: &Owner<'_>, id: &str) {
        let is_named = self.constants.iter().any(|constant| constant.id == id);
        if is_named && text(owner.value, "type") != "structure" {
            self.tell(
                &owner.id,
                &format!("The trait {id} has to give a member of a structure its value, and it does not stand on a structure."),
                "put it on the structure that has the member, or leave it out of --constant.",
            );
        }
    }

    /// The values of an enum.
    fn values(&self, id: &str) -> Vec<&'a Value> {
        let members = self.members(id);
        let values = members.iter().filter_map(|member| member.get("enumValue"));
        values.collect()
    }

    /// Whether two members of one name never have the same value.
    pub(super) fn never_equal(&self, one: &Owner<'a>, other: &Owner<'a>) -> bool {
        let values = |member: &Owner<'a>| -> Vec<Value> {
            if let Some((_, text)) = self.texts(member).first() {
                return vec![json!(text)];
            }
            let values = self.values(member.target());
            values.into_iter().cloned().collect()
        };
        let (one, other) = (values(one), values(other));
        !one.is_empty() && !other.is_empty() && !one.iter().any(|value| other.contains(value))
    }
}
