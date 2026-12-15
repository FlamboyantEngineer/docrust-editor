# Specs

Each file specifies one area of the port. document-editor's specs (`DOCE-` ids) stay the
reference for behaviour; each requirement here says which one it ports (`Ports:`), so the two
can be compared row by row.

| Document                 | Owns                                                                |
| ------------------------ | ------------------------------------------------------------------- |
| [SCHEMA.md](SCHEMA.md)   | The document schema on canvist and the stored schema contract.      |
| [FORMAT.md](FORMAT.md)   | Reading and writing the stored document format.                     |
| [LABS.md](LABS.md)       | The labs and what they show.                                        |

## File format

- Requirements are grouped under `## DRE-<AREA>-<n> - <Group title>` headings; each is a
  `### DRE-<AREA>-<n>.<m> - <Title>` heading, its statement, then three lines:

  ```markdown
  Ports: DOCE-FORMAT-1.1
  Implementation: `crates/model/src/read.rs`
  Verification: `crates/model/tests/format.rs`
  ```

- At least one verification test names the requirement id in its doc comment.
- Ids are never reused; a withdrawn requirement keeps its heading with the statement `Withdrawn.`
- What document-editor specifies and the port does not do yet is listed under `## Not ported yet`
  at the end of the spec, by `DOCE-` id.
