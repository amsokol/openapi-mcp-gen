# openapi-mcp-gen

A generator that writes the tools of MCP from an OpenAPI document. They call the service in the same process, beside the HTTP routes that a ready generator makes, and nothing is written by hand between the contract and the code. That is the point of the project; `smithy-openapi-marks`, which mends the OpenAPI that Smithy makes, is an extra. The [three conditions](ARCHITECTURE.md#three-conditions) hold for every change. All programs are written in Rust. What it is: [README.md](README.md). How it works and why: [ARCHITECTURE.md](ARCHITECTURE.md). What comes next: [ROADMAP.md](ROADMAP.md). How to work here: this file and [.claude/rules](.claude/rules).

## This repository is public

- **Never write here the name, the contracts or the code of a private program that uses the tool,** nor anything that points to one: in code, tests, documents, records of changes or commit messages.
- **A need of one user becomes a general capability,** described without them. If the need and a clean general design disagree, say so and let the owner decide.
- **Examples and tests use the library that lends books,** or another domain made up for them.

## With the owner

- Talk in Russian, in plain text, without dialogs of options. Everything written into the repository is in English.
- Commit and push only when the owner says so.
- A choice marked _Decide_ in ROADMAP.md is the owner's. Bring it with a recommendation before the code that needs it.

## What is outside

Look up the current [specification of MCP](https://modelcontextprotocol.io/specification/latest), of [Smithy](https://smithy.io/2.0/) and the documents of the crates before you write against them. They are newer than what you remember.

## Documents

- Short, in plain words, and each fact in one place; elsewhere a link.
- A document changes in the same commit as what it describes. What is not built yet is said to be so.

## Commands

- `mise run gate`: every check, before each commit.
- `cargo test`, `cargo clippy --all-targets`: the quick loop.
- `mise run gen`: writes the generated files. `mise run fmt`: formats the code.
- `mise run change -- -j <changelog> -k <kind> -b "<text>"`: records a change.
