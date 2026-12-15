# Port plan: document-editor in Rust

docrust-editor ports [document-editor](https://github.com/FlamboyantEngineer/document-editor)
(TypeScript, React, ProseMirror, about 170,000 lines of source and 10,400 lines of specs) to
Rust and egui. It builds on two pieces that already exist:

- **canvist** (`=0.3.0`, Unlicense): the editing engine. Its model (`canvist::model`) holds the
  document as blocks by stable id with run-length marks; steps, transactions, history, keymaps
  and commands come from `canvist::core`; `canvist::layout` lays out text; `canvist::collab` is a
  native CRDT.
- **rusty-components** (`FlamboyantEngineer/rusty-components`): the egui port of ui-components,
  which document-editor's chrome is built from (theme tokens, buttons, menus, fields, dock
  panels, dialogs, comment threads, tables, the chat). The rich text thread there is writing a
  generic egui view over a canvist editor; docrust-editor uses it for text editing rather than
  writing a second one.

document-editor stays the reference. Its specs (`specs/*.md`, `DOCE-` ids) say what each part
does; each port spec here names the `DOCE-` requirement it ports, so the two can be compared row
by row. Stored documents and templates keep the same JSON format (`formatVersion` 1), so a file
written by either library reads in the other.

## How the document maps onto canvist

| document-editor (ProseMirror)                               | docrust-editor (canvist)                                                                 |
| ----------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| `page_section` > `page` > header, content, footnotes, footer | `section` > its blocks, then one `footnotes` block holding each footnote's text         |
| Pages and split parts in the editing document               | Not in the document: pagination is a layout result over the document (phase 2)          |
| Inline `footnote_reference` holding its text                | `footnote` embed (marker) + `footnoteText` block in the section's `footnotes`, by id     |
| `table_figure` / `code_figure` holders                      | `table` / `codeBlock` blocks whose first child is their `caption`                        |
| Self-overlapping marks (comments, suggestions)              | One mark of the type with an `instances` list, in canonical order (DOCE-SCHEMA-5.1)       |
| Inline atoms (mention, variable, math, image, signature...) | canvist embeds                                                                           |
| `attrs.id` element ids                                      | `id` attribute (canvist's own block ids stay internal)                                   |

The schema's names, attributes, their order and defaults are generated from document-editor
(`tools/sync-schema.mjs` writes `crates/model/contract/stored-schema.json`), so the port cannot
drift from the stored format silently.

## Phases

Each phase is a series of reviewable pull requests (spec + tests naming `DRE-` ids + lab).

| Phase | Area                                   | document-editor sources                                   | Result                                                                       |
| ----- | -------------------------------------- | --------------------------------------------------------- | ---------------------------------------------------------------------------- |
| 0     | Foundation                             | `src/model/schema`, `src/model/format`                    | Workspace, CI, schema on canvist, stored document read/write, reader lab     |
| 1     | Templates and numbering                | `src/model/templates`, `src/model/numbering`, values      | Template files and inheritance, heading/list/caption numbers, variables      |
| 2     | Layout engine and pagination           | `src/layout-engine`, `src/pagination`, `src/model/layout` | Text measured with font files, block geometry, pages, splits, footnote room  |
| 3     | Paged view                             | `src/components` (pages, viewer), print                   | Read-only pages in egui: scroll, zoom, regions, footnotes; PDF later         |
| 4     | Editing                                | `src/engine`                                              | canvist editor + the rusty-components view, element ids, lists, tables, keys |
| 5     | Chrome                                 | `src/components` (toolbar, menus, panes, status bar)      | The editor component with rusty-components widgets                           |
| 6     | Comments, suggestions, versions        | `src/engine` (suggest mode, anchors), compare             | Suggest mode, comment margin, version compare and change bars                |
| 7     | Collaboration                          | `src/collab`, collaboration-tools                         | Shared rooms (see the open decision below)                                   |
| 8     | Import and export                      | `src/import`, `src/model/format` (Markdown, Word, HTML)   | Markdown and Word read/write, HTML interchange                               |
| 9     | Session, host adapters, automation     | `src/session`, `src/host`, `src/document`                 | Host adapters as traits, sessions, stored-file readers, automation           |

## Open decisions for later phases

- **Rooms (phase 7):** document-editor shares documents through Yjs rooms
  (collaboration-tools). Staying wire-compatible means `yrs` (the Rust Yjs port) and a binding
  from canvist steps to Yjs; canvist's own CRDT (`canvist::collab`) is simpler but is a new
  protocol the existing room server does not speak.
- **Text measurement (phase 2):** document-editor measures with the host's font files
  (HarfBuzz through Pretext) so every platform breaks lines alike. canvist's `parley` feature
  shapes with real fonts too; the choice is whether line breaks must match the web editor
  exactly.
