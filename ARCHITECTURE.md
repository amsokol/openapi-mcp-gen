# Architecture

How `openapi-mcp-gen` works and why. What is built already, and in which order the rest comes, is in [ROADMAP.md](ROADMAP.md); a part that is not built yet is described here as it is meant to be, and marked so.

## Three conditions

Everything else may change, these may not.

1. **The tools of MCP call the interface of the service directly,** in the same process, and not over the HTTP routes.
2. **An operation without `@http` stops the build.** An operation that has an address can be marked "only in MCP" or "only inside the program". Without a mark it can be called everywhere.
3. **Every mark of the contract reaches the code,** and so do `@readonly`, `@idempotent` and `@sensitive`. A mark that is lost or not known stops the build.

They are said in the words of Smithy. In an OpenAPI document an operation always has an address, and a mark is an extension, a key that begins with `x-`.

For a contract in Smithy `smithy-openapi-marks` holds the second and the third as far as the document. From there on all three are the work of `openapi-mcp-rust`, which is not built yet.

## The chain

```text
OpenAPI document
   ├→ a ready generator: types, the interface of the service, HTTP routes
   └→ openapi-mcp-rust, not built yet: the tools of MCP, and what the ready one lacks
```

**The generator of the tools knows nothing of Smithy.** It reads the document and its own settings, whatever the document was made of: the names of the marks stand in the settings, not in the code. So the [way from Smithy](#from-smithy-to-openapi), which is a part of this repository too, can be replaced or taken out, and the generator stays as it is.

One command runs all of it, and its results are committed. By hand are written only the logic behind the interface, and in the host, the program that uses the code, the check of who comes in.

- **The ready generators** are [openapi-to-rust](https://crates.io/crates/openapi-to-rust) for Rust and [ogen](https://github.com/ogen-go/ogen) for Go. One document in OpenAPI 3.1 serves both.
- **No fork.** What a ready generator lacks is written beside its code until its authors have it.
- **Why not a proxy.** Generators that make tools of MCP from OpenAPI exist, but those we found send each call over HTTP to the service. That is a second program or a second way in, with rights and errors of its own.

Decided for the tools of MCP, which are not built yet:

- **A tool is named after its operation:** `list_books` for `ListBooks`. Two operations that get one name are refused.
- **The host of the example needs three crates outside the list of licences:** `matchit` (BSD-3-Clause), `foldhash` (Zlib) and `borrow-or-share` (MIT-0), and some crates in two versions. Each is allowed by its name, and none gets into the programs.

## From Smithy to OpenAPI

An extra for those whose contract is in Smithy.

```text
contract in Smithy
   ↓  smithy build, with its plugin openapi
model.json and an OpenAPI document
   ↓  smithy-openapi-marks: writes in what the plugin has lost, or stops
the whole OpenAPI document
```

### What the plugin loses

Found with version 1.75.1 of the plugin, by [a contract](generator/marks/tests/carried/contract.smithy) with marks, words and defaults in every place that has them.

| In the contract                                                                  | What the plugin does                       | What `smithy-openapi-marks` writes                                    |
| -------------------------------------------------------------------------------- | ------------------------------------------ | --------------------------------------------------------------------- |
| A trait of the contract itself, such as `@allowedTo("staff")`                    | drops it                                   | `x-allowed-to: staff`; `true` for a trait without members             |
| The same with `@specificationExtension`                                          | writes it, but not beside a reference      | the same name and value in the other places                           |
| `@readonly`, `@idempotent`, `@sensitive`, `@internal`, `@retryable`, `@tags`, …  | drops them, or keeps a hint for some types | `x-readonly: true` and so on                                          |
| The description, title or default of a member whose type is a reference          | drops it, or puts the default into `allOf` | `description`, `title`, `default` beside `$ref`                       |
| The description of an input without a body                                       | drops it                                   | `x-input` of the operation                                            |
| The description and the marks of a value of an enum                              | drops them                                 | `x-enum-values` of the enum                                           |
| The message of `@deprecated`, and the trait on a service or an answer             | drops it, or adds it to the description    | `x-deprecated`                                                        |
| The title of an operation                                                        | drops it                                   | `summary`                                                             |
| A limit of a member that takes the place of that of its shape                    | mixes the two                              | the limit of the member alone                                         |
| `= null`, by which a member says that it has no default                           | writes `default: null`                     | nothing: it takes the default out                                     |
| `Byte`, `Short`, `BigInteger`                                                    | writes any number                          | `minimum` and `maximum`, or `type: integer`                           |
| `Blob`                                                                           | names an encoding that does not exist      | `contentEncoding: base64` and `format: byte`, which generators expect |

How a mark is written:

- **Its name** is that of the trait, in small letters with dashes. Two traits that would get one name are refused.
- **Its place** is the operation, the schema of the member or of the shape. A mark of a member goes before the same mark of its shape, as in Smithy.

What stops the program:

- **A trait of Smithy that it does not know,** since what it says could be lost. Those of authentication, such as `@httpBearerAuth`, are among them.
- **A limit, a member, an error or an operation that is not in the document** as the contract has it. The plugin leaves out a limit that stands on a member whose type is a reference: put it on the shape.
- **What OpenAPI has no room for:** an operation without `@http`, a query written into the address, a label of several segments, a header with a name that OpenAPI passes over, and a header of an error that shares its status with another.
- **What the ready generators or MCP cannot carry:** a time in another format than `date-time`, and bytes as a whole payload. Resources are not known yet and are refused too.
- **A number with more digits than can be kept,** about 17 of them beside a decimal point.

What is not looked at: an operation that the service does not name, as it is no part of the service. And `@required` on the whole payload of an answer leaves no trace, since OpenAPI takes a body of an answer to be always there.

The keys of the document stand by the alphabet: no generator goes by their order.

After the walk through both files a second one goes through the contract alone and looks whether a shape or a member was passed by.

### The settings of Smithy

`smithy-build.json` of [the example](examples/library/smithy-build.json) has them all.

| Setting                               | Why                                                                   |
| ------------------------------------- | --------------------------------------------------------------------- |
| transform `flattenAndRemoveMixins`    | without it `model.json` has mixins, which are refused                 |
| `"version": "3.1.0"`                  | before 3.1 nothing may stand beside a reference                       |
| `"useIntegerType": true`              | without it a whole number becomes any number, which is refused        |
| `"onErrorStatusConflict": "oneOf"`    | without it one of two errors with one status is lost, which is refused |

`smithy lock` writes `smithy-lock.json`, which holds the plugins and their checksums. Commit it.

## What is told to the user

- **Everything at once:** a refusal names every problem that was found, in an order that depends on nothing but them. Each says where it is, what it is and what to do.
- **The place is the ID of a shape or a member,** since `model.json` does not say from which line it came.
- **The exit status** is 1 when the contract is refused, and then nothing is written, and 2 when the program could not do its work.
- **The checks of Smithy are not made again.**

## The folders

```text
.cargo/      settings of Cargo: the quarantine of crates
.changes/    a record of each change; the changelogs are built from them
.claude/     rules for whoever writes the code, person or agent
.github/     the workflow that runs the gate
examples/    contracts made up to show and to test the programs, each with its OpenAPI document
generator/   the programs, and the library they stand on
scripts/     the tasks of mise that are longer than one command
```

```text
generator/contract/   the crate openapi-mcp-contract: reading a file and refusing one
generator/marks/      the crate smithy-openapi-marks
generator/rust/       the crate openapi-mcp-rust, made with its first code
generator/go/         the crate openapi-mcp-go, made with its first code
```

Every program is written in Rust, whatever it writes. The library holds what has to be the same in all of them, and `--version` names it beside the program.

## The releases

Not built yet. Each program is released by itself, by one workflow of GitHub.

- **A tag starts it** and names the program and the version: `smithy-openapi-marks-v0.1.0`. Started by hand, the workflow is a rehearsal that does all but publish.
- **First the checks:** the tag stands on `main` and agrees with the version and the changelog of the program, and the gate passes.
- **Five files and their checksums:** Linux on x64 and arm64, macOS on arm64, Windows on x64 and arm64.
- **Another repository takes the ready program with mise,** by an exact version and with a checksum.
