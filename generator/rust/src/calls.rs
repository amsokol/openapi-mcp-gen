//! Each operation of the document beside the method that openapi-to-rust wrote for it.

use openapi_mcp_contract::{Body, Operation, Parameter};
use proc_macro2::TokenStream;
use quote::quote;
use syn::{Ident, ReturnType, Type};

use crate::code::{Code, Interface, Method, Unknown, bare, is_option, within};
use crate::routes::{Route, handler};

/// An operation and its method.
pub struct Call<'a> {
    /// The operation.
    pub operation: &'a Operation,
    /// The interface that the method is of.
    pub interface: &'a Interface,
    /// The method.
    pub method: &'a Method,
    /// The route to it.
    pub route: &'a Route,
    /// Its arguments, in their order.
    pub arguments: Vec<Argument<'a>>,
}

impl Call<'_> {
    /// The type of what the method gives back.
    pub fn answer(&self) -> TokenStream {
        match &self.method.signature.output {
            ReturnType::Type(_, kind) => quote!(service::#kind),
            ReturnType::Default => quote!(()),
        }
    }
}

/// An argument of a method.
pub struct Argument<'a> {
    /// Its name in the code.
    pub name: &'a Ident,
    /// Its type.
    pub kind: &'a Type,
    /// What of the document it holds.
    pub part: Part<'a>,
}

/// What an argument holds.
#[derive(Clone, Copy)]
pub enum Part<'a> {
    /// A parameter.
    Parameter(&'a Parameter),
    /// The body of the request.
    Body(&'a Body),
}

impl Part<'_> {
    /// The place of its schema.
    pub fn schema(&self) -> Option<&str> {
        match self {
            Self::Parameter(parameter) => Some(&parameter.schema),
            Self::Body(body) => body.schema.as_deref(),
        }
    }
}

/// A name without all that the rules of a language change in it.
pub fn plain(name: &str) -> String {
    let letters = name.chars().filter(|letter| letter.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}

/// Finds the method of each operation.
///
/// # Errors
///
/// The first operation whose method is not there or takes something else.
pub fn calls<'a>(operations: &'a [Operation], code: &'a Code) -> Result<Vec<Call<'a>>, Unknown> {
    let calls = operations.iter().map(|operation| call(operation, code));
    calls.collect()
}

/// Gives the types that stand beside the interfaces the places of their schemas, which no
/// comment names: each is written for one parameter.
///
/// # Errors
///
/// As those of [`calls`].
pub fn placed(operations: &[Operation], mut code: Code) -> Result<Code, Unknown> {
    let mut places = Vec::new();
    for argument in calls(operations, &code)?
        .iter()
        .flat_map(|call| &call.arguments)
    {
        let own = code.own(inner(argument.kind));
        places.extend(own.zip(argument.part.schema().map(ToOwned::to_owned)));
    }
    for (own, place) in places {
        if let Some(shape) = code.types.get_mut(&own) {
            shape.place.get_or_insert(place);
        }
    }
    Ok(code)
}

/// The type of what an argument holds when it is there.
pub fn inner(kind: &Type) -> &Type {
    within(kind).filter(|_| is_option(kind)).unwrap_or(kind)
}

fn call<'a>(operation: &'a Operation, code: &'a Code) -> Result<Call<'a>, Unknown> {
    let id = &operation.id;
    let address = format!("{} {}", operation.method, operation.path);
    let Some((interface, method)) = code.method(&address) else {
        return Err(format!("it wrote no method for {id}, `{address}`"));
    };
    let handler = handler(&method.signature.ident);
    let mut routes = code.routes.iter();
    let route = routes.find(|route| route.handler == handler && route.method == operation.method);
    let route = route.ok_or_else(|| format!("it wrote no route for {id}, `{address}`"))?;
    // openapi-to-rust puts them in this order, and counts those of one name: `isbn_2`.
    let mut parameters: Vec<_> = operation.parameters.iter().collect();
    let order = ["path", "query", "header", "cookie"];
    parameters.sort_by_key(|parameter| order.iter().position(|place| *place == parameter.within));
    let mut body = operation.body.as_ref();
    let mut arguments = Vec::new();
    for (name, kind) in method.arguments() {
        let wanted = plain(&bare(name));
        let bare = wanted.trim_end_matches(|letter: char| letter.is_ascii_digit());
        let named = |name: &str| {
            parameters
                .iter()
                .position(|other| plain(&other.name) == name)
        };
        let index = named(&wanted).or_else(|| named(bare));
        let part = match index {
            Some(index) => Part::Parameter(parameters.remove(index)),
            None => match body.take_if(|_| wanted == "body") {
                Some(body) => Part::Body(body),
                None => return Err(format!("the argument `{name}` of {id} is not known")),
            },
        };
        arguments.push(Argument { name, kind, part });
    }
    if let Some(parameter) = parameters.first() {
        let name = &parameter.name;
        return Err(format!("the method for {id} takes no `{name}`"));
    }
    if body.is_some() {
        return Err(format!("the method for {id} takes no body"));
    }
    Ok(Call {
        operation,
        interface,
        method,
        route,
        arguments,
    })
}
