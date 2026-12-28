# Changelog

Every change of one part of `openapi-mcp-gen`, newest first: of the program in whose folder this file lies, or, in `.changes/repo/`, of the examples, tools, documents and rules of the repository, which have no versions. The file is built from the records in `.changes/`, so it is never edited by hand.

## How to read it

| Kind       | What it means for a user                                                             |
| ---------- | ------------------------------------------------------------------------------------ |
| Breaking   | Something that worked stops working. The entry ends with "What to do: …".            |
| Added      | A new capability.                                                                    |
| Changed    | A capability works differently and stays compatible.                                 |
| Deprecated | It still works and will be removed.                                                  |
| Fixed      | A bug is gone.                                                                       |
| Security   | A weakness is closed.                                                                |
| Internal   | Nothing a user notices: tests, documents, tools.                                     |

## What counts as breaking

- **The command line and the settings file:** a command, a flag, an exit status or a key works differently or is gone.
- **What is written:** the same contract gives a key, a name or a value in another form or place, the code of a host no longer compiles against it, or a caller gets another tool, schema, route, status or error.
- **A contract that was accepted** is now refused.

## Versions

[Semantic Versioning](https://semver.org/), and before 1.0.0 the way Cargo reads it: a breaking change raises the minor version, `0.4.2` to `0.5.0`, everything else the patch.

## Unreleased

### Added

- An example: the contract of a library that lends books, with marks for who may call an operation and where, and the whole OpenAPI document of it.
- The library that lends books is a program in Rust, which answers over HTTP and over MCP from one process. A second example is made from a document that was written by hand.

### Changed

- The example of the library has a `Host` with rights and a journal, errors with constant codes, and refusals in the form of its contract.
- The `CHANGELOG.md` at the root leads to the changelog of each program. That of the repository itself lies in `.changes/repo/`.

### Internal

- The gate, the rules, the tools and the documents of the repository.
- A tag makes the release of a program, and the same workflow started by hand is a rehearsal.
- The workflows keep openapi-to-rust, which they build from its source, for the next run. A release builds it anew.
- The README says how mise installs `smithy-openapi-marks`, and `mise run release` tells a command for the tag that works for those who sign their tags.
- Stage 3 of the roadmap is done: both programs have their first release, and mise installs them.
- The roadmap has a stage for what the use of `openapi-mcp-rust` shows; Go comes after it.
- The build of a release tries smithy-openapi-marks with the constant that its contract for the tests needs.
- The example that is written by hand has cards, by which a body with defaults, an answer of the host and schemas that are the same are shown. The gate checks that settings of rustfmt change nothing in the written code.
- A test of the command line no longer fails now and then with "Text file busy".
- A test that sends a body that is too long no longer fails now and then on Windows.
