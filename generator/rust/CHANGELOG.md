# Changelog

Every change of one part of `openapi-mcp-gen`, newest first: of the program in whose folder this file lies, or, at the root of the repository, of its examples, tools, documents and rules, which have no versions. The file is built from the records in `.changes/`, so it is never edited by hand.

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

## 0.1.0 - 2026-12-27

### Added

- `openapi-mcp-rust generate` writes a module in Rust from an OpenAPI 3.1 document in JSON: the types, the interface and the HTTP routes of openapi-to-rust, and beside them the tools of MCP, which call the same logic in the same process.
- `openapi-mcp-rust check` tells which files are not what would be written now.
- A `Guard` of the program is asked before each call, the same over HTTP and MCP, and a client sees only the tools that it may call.
- The settings say what is done with each key of the document that begins with `x-`: it can decide where an operation can be called, hide a secret, give a hint, or be handed to the program. One that is not named stops the program.
- The logic gets the defaults of the document and can ask who has called.
- Times have the types of `jiff`, since `chrono` is no longer maintained.
- Nothing of the document is lost in silence: a limit, a default, a type of a body or a name that the code cannot carry stops the program, which tells the place in the document and what to do.
- Ready programs in the releases on GitHub, for Linux and Windows on x64 and arm64 and for macOS on arm64. They need no library that has to be installed, and mise can install them.
- The code works with `jsonschema` 0.67, though openapi-to-rust asks for the older 0.49. The list of crates that it needs names the new one.

### Fixed

- The program can be built on Windows.

### Internal

- `--version` tells the version of the program alone, without that of the library inside it.
