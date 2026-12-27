# Roadmap

The order in which `openapi-mcp-gen` is built. How it works is in [ARCHITECTURE.md](ARCHITECTURE.md).

- **Stages go in order.** One is done when its **Done when** can be shown and its tasks are ticked.
- **A task is ticked in the commit that finishes it.** A task found on the way goes into the stage it blocks.
- **_Decide_ marks a choice of the owner,** made before the code. Then the decision goes into ARCHITECTURE.md.

## 1. The way from Smithy

An extra beside the generator itself. It comes first because the example is written in Smithy.

**Done when** `mise run gen` makes the whole document of the example, and each mark that has no place stops the build with a clear message.

- [x] The tools in mise, the quarantine of dependencies, the gate, and CI that runs the same.
- [x] The example: a library that lends books, with marks for who may call an operation and where, and with secrets.
- [x] `smithy-openapi-marks` writes in what the plugin of Smithy loses, or stops.
- [x] A test for each refusal, and a contract with marks, words and defaults in every place that has them.

## 2. The tools of MCP in Rust

**Done when** the example answers the same over MCP and over HTTP from one process, and only the logic and the check of who comes in are written by hand.

- [x] _Decide:_ how a tool is named after its operation ([The chain](ARCHITECTURE.md#the-chain)).
- [x] _Decide:_ the crates of the example of a host outside the list of licences ([The chain](ARCHITECTURE.md#the-chain)).
- [ ] _Decide:_ two errors of one operation with the same status and the same members. A caller over HTTP cannot tell them apart, and ogen makes no code for them. Proposal: `smithy-openapi-marks` refuses them.
- [ ] _Decide:_ the traits of authentication, such as `@httpBearerAuth`, which stop `smithy-openapi-marks` today. Proposal: let them pass, since the plugin writes them, and leave the check itself to the host.
- [ ] `openapi-mcp-rust generate` writes beside the code of openapi-to-rust, and `openapi-mcp-rust check` compares.
- [ ] It reads only the document and its settings, and knows nothing of Smithy. A test runs it on a document that was written by hand.
- [ ] The tools: name, description, schemas, hints, the errors of the contract, and the call to the interface.
- [ ] The settings name each mark of the contract and what is done with it: passed on to the host, or deciding where an operation can be called. One that is not named stops the program.
- [ ] An operation "only in MCP" is no route, one "only inside" is neither a route nor a tool.
- [ ] The host is asked whether a call may go on, with the operation, its marks and the data of the request, before the arguments are checked, and the same over HTTP and MCP.
- [ ] The logic knows who has called, over both.
- [ ] Defaults are put in before the logic, in nested structures too, until openapi-to-rust does it.
- [ ] A secret never shows: not in `Debug`, not in an error.
- [ ] The limits are checked over both: a call that breaks one does not reach the logic.
- [ ] A test with a client of MCP and with plain HTTP against one process.

## 3. The first releases

**Done when** a tag gives a release, and mise installs the program from it in another repository, ready built, on Linux, macOS and Windows.

How it goes is in [The releases](ARCHITECTURE.md#the-releases).

- [ ] `mise run release`: the version and the changelog of one program from the records of changes.
- [ ] The workflow, the five files with checksums and attestations, and the rehearsal.
- [ ] _Decide:_ whether the crates go to crates.io too.

## 4. Go

**Done when** the example in Go gives the same answers as the one in Rust to the same calls.

- [ ] `openapi-mcp-go` over the code of ogen, with the same calls and the same expected answers.
- [ ] The tools of Go in mise and in the gate.
