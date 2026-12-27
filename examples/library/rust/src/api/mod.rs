// Written by openapi-mcp-rust. Change the contract or the settings, not this file.
//! The API of the contract, over HTTP and as tools of MCP.
//!
//! Write the logic, a type with the interfaces of [`service`], and a [`Guard`], which
//! says who may call what. [`Service`] makes of them the routes and the tools.

// A program need not use all of a contract.
#![allow(dead_code, unused_imports)]

#[rustfmt::skip]
mod call;
#[rustfmt::skip]
mod calls;
#[rustfmt::skip]
mod contract;
#[rustfmt::skip]
mod defaults;
#[rustfmt::skip]
mod operation;
#[rustfmt::skip]
mod routes;
#[rustfmt::skip]
mod secrets;
#[allow(
    clippy::all,
    clippy::nursery,
    clippy::pedantic,
    clippy::restriction,
    missing_docs,
    reason = "openapi-to-rust wrote it"
)]
#[rustfmt::skip]
pub mod service;
#[rustfmt::skip]
mod tools;

pub use call::{Denied, Guard, from_request};
pub use contract::{MARKED, Marks, OPERATIONS};
pub use defaults::{Defaults, Logic};
pub use operation::{Marked, Operation, Requirement};
pub use tools::Tools;

/// The logic and the guard, joined into what a program serves.
#[derive(Clone, Debug)]
pub struct Service<T, G> {
    logic: Defaults<T>,
    guard: G,
}

impl<T: Logic, G: Guard> Service<T, G> {
    /// Joins the two.
    pub const fn new(logic: T, guard: G) -> Self {
        Self {
            logic: Defaults(logic),
            guard,
        }
    }

    /// The operations that can be called over HTTP.
    pub fn routes(&self) -> axum::Router {
        routes::routes(&self.logic, &self.guard)
    }

    /// The operations that can be called over MCP.
    pub fn tools(&self) -> Tools<T, G> {
        Tools::new(self.logic.clone(), self.guard.clone())
    }

    /// The logic for the program itself, with the defaults of the contract. The guard is
    /// not asked and the values are not checked.
    pub const fn inside(&self) -> &Defaults<T> {
        &self.logic
    }
}
