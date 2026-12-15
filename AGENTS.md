# Agent Instructions

This repository ports document-editor to Rust and egui on canvist and rusty-components. Read
[README.md](README.md), [docs/PORT-PLAN.md](docs/PORT-PLAN.md) and the spec of the area you change
([specs/](specs/README.md)) first. document-editor and its specs (`DOCE-` ids) are the reference:
port its behaviour and API shape, not a new design.

## Gates

Before every commit, all must pass:

```sh
tools/fetch-rusty-components.sh       # once, and after changing tools/rusty-components.rev
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build -p docrust-labs --lib --target wasm32-unknown-unknown   # the web lab still builds
```

Never weaken a lint, allow a warning crate-wide or skip a test to get green.

## Rules

- The stored format is a compatibility contract with document-editor: every regression document
  in `tests/fixtures/documents` must read and write back unchanged.
- Never edit `crates/model/contract/stored-schema.json` by hand; regenerate it with
  `node tools/sync-schema.mjs <document-editor checkout>`.
- canvist is pinned to an exact version; keep its use inside `docrust-model`'s modules and report
  engine faults in the pull request rather than patching the crate.
- UI comes from rusty-components (theme tokens and widgets); a widget it lacks is requested there.
  Text editing uses the rusty-components canvist view once it lands, not a second one here.
- Every behaviour change updates its spec (`specs/`, `DRE-` ids with the `DOCE-` id they port)
  and its tests, which name the `DRE-` ids, and its lab.
- Never name a host application or its domain terms anywhere in the repository, including commit
  messages and pull request text. Use neutral sample data.

## Showing your work

Every change that alters what a lab draws comes with proof in light and dark: build the web lab
(`tools/build-web.sh`, needs the wasm32 target and wasm-bindgen-cli at the Cargo.lock version),
then `node tools/showcase.mjs --docs <name,…> --out <file.html>` writes a self-contained showcase
(images as data URIs). Look at `dist/shots/` yourself before sharing. Publish the three files of
`dist/web/` as the live lab.
