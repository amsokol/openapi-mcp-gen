# Architecture

How `openapi-mcp-gen` works and why. What is built already, and in which order the rest comes, is in [ROADMAP.md](ROADMAP.md); a part that is not built yet is described here as it is meant to be, and marked so.

## Three conditions

Everything else may change, these may not.

1. **The tools of MCP call the interface of the service directly,** in the same process, and not over the HTTP routes.
2. **An operation without `@http` stops the build.** An operation that has an address can be marked "only in MCP" or "only inside the program". Without a mark it can be called everywhere.
3. **Every mark of the contract reaches the code,** and so do `@readonly`, `@idempotent` and `@sensitive`. A mark that is lost or not known stops the build.

They are said in the words of Smithy. In an OpenAPI document an operation always has an address, and a mark is an extension, a key that begins with `x-`.

For a contract in Smithy `smithy-openapi-marks` holds the second and the third as far as the document. From there on all three are the work of `openapi-mcp-rust`.

## The chain

```text
OpenAPI document
   ├→ a ready generator: types, the interface of the service, HTTP routes
   └→ openapi-mcp-rust: the tools of MCP, and what the ready one lacks
```

**The generator of the tools knows nothing of Smithy.** It reads the document and its own settings, whatever the document was made of: the names of the marks stand in the settings, not in the code. So the [way from Smithy](#from-smithy-to-openapi), which is a part of this repository too, can be replaced or taken out, and the generator stays as it is.

One command runs all of it, and its results are committed. By hand are written only the logic behind the interface, and in the host, the program that uses the code, the check of who comes in.

- **The ready generators** are [openapi-to-rust](https://crates.io/crates/openapi-to-rust) for Rust and [ogen](https://github.com/ogen-go/ogen) for Go. One document in OpenAPI 3.1 serves both.
- **No fork.** What a ready generator lacks is written beside its code until its authors have it.
- **Why not a proxy.** Generators that make tools of MCP from OpenAPI exist, but those we found send each call over HTTP to the service. That is a second program or a second way in, with rights and errors of its own.

## The code in Rust

`openapi-mcp-rust generate` runs openapi-to-rust, reads what it wrote, and writes one module:

```text
src/api/
├── service/             by openapi-to-rust: the types, the interface of the logic, the routes
├── mod.rs               Service, which joins the logic and the guard; with four files beside
│                        it the same for every document
├── contract.rs          each operation with its marks and with who may call it
├── calls.rs             from the arguments of a tool to the logic
├── defaults.rs          the defaults of the document
├── secrets.rs           what is printed of a type that holds a secret
├── tools.json           what a client is told of the tools
└── REQUIRED_DEPS.toml   the crates that the module needs
```

**Its code is read, not guessed.** Each name of a type, a field or a method comes from the code of openapi-to-rust and is held against the document. If something does not fit, the program stops. So it knows one line of versions, 0.26.

For this openapi-to-rust gets a copy of the document with a number as each description. By the number a comment leads back to its schema, and then the words are put in its place. So other words in a description never give a type another name.

**The folder is the program's own.** It takes files out of it that it no longer writes, and stops when it finds one that it did not write, or a link.

`openapi-mcp-rust check` makes the same files, writes nothing, and names those that are not up to date.

### The way of a call

It is the same over HTTP and over MCP:

1. **The host** finds out who calls and puts it into the extensions of the request, in a layer of its own around both.
2. **`Guard`** gets the operation, its marks, its `security` and those extensions, and lets the call through or not. It is asked before the arguments are looked at. `tools/list` shows only the tools that it lets through, so the list is marked as private to the caller.
3. **The arguments** are held against the limits of the document. An argument that a tool does not have is refused.
4. **The defaults** are put in.
5. **The logic** is called. It gets what the host has put into the request by `from_request`.
6. **The answer** of a tool is made of the answer over HTTP, so the two cannot differ: a good one is a structure, with its headers beside the body; an error is a text with the status, the headers and the body.

A refusal of arguments looks the same over both, with the same status and code for a limit of the document. Over MCP its words say more, since a model corrects its call by them. They never repeat the value.

It differs where openapi-to-rust answers in a way of its own:

| What is wrong                                                                        | Over HTTP                | Over MCP                 |
| ------------------------------------------------------------------------------------ | ------------------------ | ------------------------ |
| a word in the address where a number belongs                                         | 400, `malformed`         | 422, `type`              |
| a number in the body that its type cannot hold: `5.0` for an integer, or a too large one | 500                      | 422, `format`            |
| a rare limit, such as `contains` or `propertyNames`                                  | 422, `invalid_value`     | 422, a code of its own   |

Over stdio there is no request, so the extensions are empty.

### The settings

`openapi-mcp-rust.toml` has the path of the document, the folder for the code, and `[marks]`: what is done with each key of the document that begins with `x-`. One that is not named there stops the program.

| Action                                             | What it does                                                                        |
| -------------------------------------------------- | ----------------------------------------------------------------------------------- |
| `"pass"`                                           | hands the mark to the program: of an operation to the guard, all others as a list   |
| `{ web = "http", tool = "mcp", none = "inside" }`  | says for each value of the mark from where alone the operation can be called        |
| `"secret"`                                         | prints `***` for the value in `Debug`                                               |
| `"read-only"`, `"idempotent"`                      | becomes a hint of the tool                                                          |
| `"values"`                                         | adds the words about the values of an enum to its description                       |
| `"input"`                                          | describes an input that has no body                                                 |
| `"ignore"`                                         | leaves the mark out                                                                 |

An operation without such a mark can be called everywhere. One that cannot be called over HTTP is no route at all, so nothing opens it by mistake. Two marks that say different things of one operation are refused.

A secret keeps its type, so logic that prints the one field itself still shows it.

### How a tool is made

- **Its name** is that of the operation: `list_books` for `ListBooks`. Two operations that get one name are refused.
- **Its arguments** are the parameters and the members of the body, side by side. The body becomes one argument, `body`, when a name would stand twice, when it is no plain object, or when it can be left out while a member of it is required.
- **Its hints:** `GET` only reads, `PUT` and `DELETE` can be repeated. A mark goes before the method.
- **Its result** has a schema when every good answer has a body.

### What is not taken

The program stops and says what to do:

- **OpenAPI 3.0, and YAML:** they are in [ROADMAP.md](ROADMAP.md).
- **A body that is not JSON,** such as an uploaded file: MCP cannot carry it. Such an operation can be marked "only over HTTP".
- **A body or an answer of several types,** since openapi-to-rust would take one of them and say nothing.
- **Webhooks and callbacks,** the requests that a service itself sends.
- **A reference out of the document,** one into the middle of another schema, and one that leads back to itself.
- **What the code would lose:** a pattern that Rust does not take, such as one that looks ahead; a default in a place where it cannot be put in; a parameter whose type openapi-to-rust does not understand.
- **What the code could not tell apart:** a schema or an operation with a name that the code has already, and two addresses that differ only in the name of a parameter.

### What is mended of openapi-to-rust

| What openapi-to-rust 0.26 does                                              | What is done                                                                    |
| --------------------------------------------------------------------------- | ------------------------------------------------------------------------------- |
| leaves the defaults out, and gives the logic an `Option`                    | the logic gets the default, though the type stays an `Option`                   |
| derives `Debug` for types with secrets                                      | `Debug` of our own takes its place                                              |
| takes a parameter whose schema is a reference to a number for a text        | it gets a copy of the document with the schema itself in that place             |
| gives some marks a meaning of its own, such as that of `pattern` to `x-pattern` | its copy has no marks but `x-enum-varnames` and `x-enum-descriptions`       |
| makes a route of every operation                                            | the routes of those that are not open over HTTP are taken out                   |
| asks for `jsonschema` 0.49, for which it writes its code                    | the list of crates has 0.67, with many bugs mended: the code works with it too  |
| writes times with `chrono`, which [is no longer maintained][chrono]         | `jiff` takes its place, the crate that the author of `chrono` recommends        |

Both write times as RFC 3339 has them, but `jiff` leaves out the zeros at the end of a fraction: `.5Z`, not `.500Z`.

[chrono]: https://rustsec.org/advisories/RUSTSEC-2026-0543

### The crates of a host

The code needs three crates outside the list of licences: `matchit` (BSD-3-Clause), `foldhash` (Zlib) and `borrow-or-share` (MIT-0), and some crates in two versions. `deny.toml` allows each by its name for the examples, and keeps them out of the programs.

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
| `= null`, by which a member says that it has no default                           | writes `default: null`                     | nothing: it takes the default out, and that of the shape too          |
| `@optionalAuth`                                                                  | drops it, so that everyone has to show who they are | `{}` in `security` of the operation: nothing has to be shown |
| `Byte`, `Short`, `BigInteger`                                                    | writes any number                          | `minimum` and `maximum`, or `type: integer`                           |
| `Blob`                                                                           | names an encoding that does not exist      | `contentEncoding: base64` and `format: byte`, which generators expect |

How a mark is written:

- **Its name** is that of the trait, in small letters with dashes. Two traits that would get one name are refused.
- **Its place** is the operation, the schema of the member or of the shape. A mark of a member goes before the same mark of its shape, as in Smithy.

What stops the program:

- **A trait of Smithy that it does not know,** since what it says could be lost.
- **A way in that the plugin does not know,** such as `@httpDigestAuth`. It writes `@httpBearerAuth`, `@httpBasicAuth` and `@httpApiKeyAuth` as `security`, and that is held against the contract.
- **Two errors of one operation with the same status and the same members:** over HTTP nobody could tell them apart.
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
- **The place** in a document is its pointer, such as `#/components/schemas/Book`. In a contract it is the ID of a shape or a member, since `model.json` does not say from which line it came.
- **The exit status** is 1 when the contract is refused, and then nothing is written, and 2 when the program could not do its work.
- **The checks of Smithy are not made again.**

## The folders

```text
.cargo/      settings of Cargo: the quarantine of crates
.changes/    a record of each change; the changelogs are built from them
.claude/     rules for whoever writes the code, person or agent
.github/     the workflows: the gate, and the releases
examples/    contracts made up to show and to test the programs, each with its OpenAPI document and
             a program made from it
generator/   the programs, and the library they stand on
scripts/     the tasks of mise that are longer than one command
```

```text
generator/contract/   the crate openapi-mcp-contract: reading a file and refusing one
generator/marks/      the crate smithy-openapi-marks
generator/rust/       the crate openapi-mcp-rust; parts/ holds the files that are the same for all
generator/go/         the crate openapi-mcp-go, made with its first code
```

Every program is written in Rust, whatever it writes. The library holds what has to be the same in all of them. It has no version of its own that anybody sees: a change in it stands in the changelog of every program.

## The releases

Each program is released by itself, by [one workflow](.github/workflows/release.yml) of GitHub.

1. **`mise run release -- rust 0.1.0`** sets the version and makes its part of the changelog from the records of changes. That is a commit of its own on `main`.
2. **A rehearsal:** the workflow, started by hand for a program, does all of the below but publish and install.
3. **A tag starts the release** and names the program and the version: `openapi-mcp-rust-v0.1.0`.

What the workflow does:

- **It checks first:** the tag stands on `main` and agrees with the version and the changelog of the program, and the gate passes.
- **It builds five files,** each on a machine of that system: Linux on x64 and arm64, macOS on arm64, Windows on x64 and arm64. There the tests run, and the ready program is tried. `openapi-mcp-rust` checks the code of the examples, so every system writes the same bytes.
- **It publishes** the files with their checksums and with attestations of GitHub, which say from which commit they were built. What is published cannot be changed any more: the repository has immutable releases.
- **It installs the program** from the release on each system with mise, as a user does.

A program needs no library that has to be installed. For Linux it is built with musl and needs none at all, so it runs on every distribution. For Windows and macOS it needs only what is a part of the system.
