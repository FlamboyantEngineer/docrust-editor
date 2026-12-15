# docrust-editor

A Rust and egui port of [document-editor](https://github.com/FlamboyantEngineer/document-editor),
built on [canvist](https://github.com/canvist/canvist) (the editing engine) and
[rusty-components](https://github.com/FlamboyantEngineer/rusty-components) (the egui port of
ui-components). The port follows [docs/PORT-PLAN.md](docs/PORT-PLAN.md), phase by phase.

| Crate                        | What it is                                                                     |
| ---------------------------- | ------------------------------------------------------------------------------ |
| `crates/model` (`docrust-model`) | The document schema on canvist and the stored document format (read/write). |
| `labs` (`docrust-labs`)      | The reader lab, native and web.                                                |

Stored documents keep document-editor's JSON format (`formatVersion` 1): a file written by either
library reads in the other.

## Getting started

rusty-components lives in a repository with SHA-256 objects, which Cargo cannot fetch as a git
dependency, so the workspace reaches it by path beside this checkout:

```sh
tools/fetch-rusty-components.sh      # ../rusty-components at tools/rusty-components.rev
cargo test --workspace
cargo run -p docrust-labs -- --doc long-mixed --theme dark
```

canvist 0.3 needs Rust 1.95 or later.
