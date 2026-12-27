# Generated files

- **They are committed,** and written only by `mise run gen`. Never edit one by hand: change the contract or the generator.
- **A build never generates:** no `build.rs`, no macro that reads a contract, no `go generate` as a step of a build, neither here nor in what the generator writes.
- **After a change of a contract or of the generator** run `mise run gen` and commit the result with it. `mise run gen:check`, a part of the gate, fails when a file is not what the current tools write.
- **Read the difference.** The generated code is the product: a changed file is a change for every user, and may be a breaking one.
- **The same input gives the same bytes** on every machine. Nothing written depends on the time, on a path of the machine, on the order of a hash map or on the system.
