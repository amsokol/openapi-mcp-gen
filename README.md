# openapi-mcp-gen

Writes the tools of [MCP](https://modelcontextprotocol.io/) for a service that is described in [OpenAPI](https://www.openapis.org/).

It is not a proxy. A tool calls your code directly, in the same process: there is no second program to run, and no HTTP request between the tool and the service.

```text
                    OpenAPI document
                     │            │
      ready generator│            │openapi-mcp-gen
                     ↓            ↓
          HTTP routes, types,   tools of MCP
           and an interface       │
                     │            │
                     └─────┬──────┘
                           ↓
             your logic, written once
```

**Status: early.** The generator of the tools is not built yet: this page says what it will do. What is here already is [the help for contracts in Smithy](#if-your-contract-is-in-smithy). There is no release. What comes when is in [ROADMAP.md](ROADMAP.md), how it works and why in [ARCHITECTURE.md](ARCHITECTURE.md).

## What it will write

A ready generator makes the types, the HTTP routes and the interface of the service: [openapi-to-rust](https://crates.io/crates/openapi-to-rust) for Rust, [ogen](https://github.com/ogen-go/ogen) for Go. `openapi-mcp-rust`, and after it `openapi-mcp-go`, will write beside that code, from the same document:

- **The tools:** name, description, JSON Schemas, hints, the errors, and the call to the interface.
- **Where an operation can be called:** over both HTTP and MCP, only as a tool, or only from inside the program.
- **A question to your program before each call,** whether it may go on. It is the same over HTTP and MCP, and it comes before the arguments are checked.
- **What the ready generator lacks so far:** defaults that reach the logic, who has called, secrets that never show in a log.

Between the document and the code nothing is written by hand. By hand you write the logic, and the check of who may come in.

## If your contract is in Smithy

This part is an extra. You do not need it when you write OpenAPI yourself.

[Smithy](https://smithy.io/) makes an OpenAPI document of a contract with its plugin `openapi`. But the plugin drops a part of the contract and says nothing: your own marks, such as who may call an operation, `@readonly`, many descriptions, some defaults. `smithy-openapi-marks` writes them in, or stops and says what has no place. [What the plugin loses](ARCHITECTURE.md#what-the-plugin-loses) has the whole list.

1. In `smithy-build.json` name the plugin `openapi` with the [settings that it needs](ARCHITECTURE.md#the-settings-of-smithy).
2. Run `smithy build`.
3. Complete the document:

```bash
smithy-openapi-marks \
  --model build/smithy/server/model/model.json \
  --openapi build/smithy/server/openapi/Library.openapi.json \
  --service 'example.library#Library' \
  --output openapi.json
```

To see it work here, install [mise](https://mise.jdx.dev/getting-started.html), activate it in your shell, and run:

```bash
mise install
mise run gen
```

This makes [openapi.json](examples/library/openapi.json) of the [contract of a library](examples/library/model/library.smithy).

## Work on it

`mise run gate` runs every check, `mise tasks` lists the rest. The rules are in [CLAUDE.md](CLAUDE.md) and [.claude/rules](.claude/rules), for people as well as for agents. Changes are in the changelog [of `smithy-openapi-marks`](generator/marks/CHANGELOG.md) and in that [of the repository](CHANGELOG.md).

## Licence

[Apache 2.0](LICENSE).
