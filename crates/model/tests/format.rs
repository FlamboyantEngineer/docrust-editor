//! The stored format: every regression document reads and writes back unchanged, and damaged
//! documents are refused or read leniently (specs/FORMAT.md).

use std::fs;
use std::path::{Path, PathBuf};

use docrust_model::schema::{FOOTNOTE_TEXT, FOOTNOTES, SECTION};
use docrust_model::{DocumentSchema, Unknown, read_document_file, write_document_file};
use serde_json::{Value as Json, json};

fn fixtures() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/documents");
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .expect("the regression documents")
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    files.sort();
    files
}

fn load(path: &Path) -> Json {
    serde_json::from_str(&fs::read_to_string(path).expect("a fixture")).expect("fixture JSON")
}

/// `json` with the keys of every record inside an attribute value or a section region sorted:
/// canvist keeps nested records sorted, the one order the writer gives them
/// (DRE-FORMAT-1.3). Nodes, attributes, marks and settings keep the order they are stored in.
fn nested_sorted(json: &Json) -> Json {
    fn sorted(json: &Json) -> Json {
        match json {
            Json::Object(map) => {
                let mut entries: Vec<_> = map.iter().collect();
                entries.sort_by(|a, b| a.0.cmp(b.0));
                Json::Object(
                    entries
                        .into_iter()
                        .map(|(k, v)| (k.clone(), sorted(v)))
                        .collect(),
                )
            }
            Json::Array(items) => Json::Array(items.iter().map(sorted).collect()),
            other => other.clone(),
        }
    }
    fn walk(json: &Json, parent_key: Option<&str>) -> Json {
        match json {
            Json::Object(map) => Json::Object(
                map.iter()
                    .map(|(key, value)| {
                        let value = match (parent_key, key.as_str()) {
                            (Some("attrs"), _) | (_, "header" | "footer") => sorted(value),
                            _ => walk(value, Some(key)),
                        };
                        (key.clone(), value)
                    })
                    .collect(),
            ),
            Json::Array(items) => Json::Array(items.iter().map(|item| walk(item, None)).collect()),
            other => other.clone(),
        }
    }
    walk(json, None)
}

/// DRE-FORMAT-1.1, DRE-FORMAT-1.3: each regression document of document-editor reads under the
/// strict policy and writes back to the same JSON, with its keys in the same order.
#[test]
fn every_regression_document_reads_and_writes_back_unchanged() {
    let files = fixtures();
    assert!(files.len() >= 60, "the regression set is copied in");
    for path in files {
        let stored = load(&path);
        let read = read_document_file(&stored, Unknown::Throw)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        assert_eq!(read.problems.len(), 0, "{:?}", read.problems);
        let written = write_document_file(&read.document);
        let expected = nested_sorted(&stored);
        assert_eq!(
            serde_json::to_string_pretty(&written).unwrap(),
            serde_json::to_string_pretty(&expected).unwrap(),
            "{} writes back unchanged",
            path.display()
        );
    }
}

/// DRE-SCHEMA-1.3: a section holds its blocks, then one `footnotes` block holding each
/// footnote's text in the order the markers stand, paired by the footnote id.
#[test]
fn footnote_text_is_held_in_the_section_footnotes() {
    let stored = json!({
        "formatVersion": 1,
        "sections": [{ "content": [{
            "type": "paragraph",
            "content": [
                { "type": "text", "text": "Rain" },
                { "type": "footnote", "attrs": { "id": "fn-2" },
                  "content": [{ "type": "text", "text": "Measured at dawn." }] },
                { "type": "text", "text": " and wind" },
                { "type": "footnote", "attrs": { "id": "fn-1" },
                  "content": [{ "type": "text", "text": "Gusts only." }] }
            ]
        }] }]
    });
    let read = read_document_file(&stored, Unknown::Throw).expect("reads");
    let doc = &read.document.doc;
    let schema = DocumentSchema::get();
    let section = doc.children(None)[0];
    assert_eq!(
        schema.block_name(doc.block(section).unwrap().kind()),
        SECTION
    );
    let children = doc.children(Some(section));
    let footnotes = *children.last().unwrap();
    assert_eq!(
        schema.block_name(doc.block(footnotes).unwrap().kind()),
        FOOTNOTES
    );
    let texts: Vec<(String, String)> = doc
        .children(Some(footnotes))
        .iter()
        .map(|&id| {
            let block = doc.block(id).unwrap();
            assert_eq!(schema.block_name(block.kind()), FOOTNOTE_TEXT);
            (
                block
                    .attrs()
                    .get("id")
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_owned(),
                block.inline().unwrap().as_str().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        texts,
        [
            ("fn-2".to_owned(), "Measured at dawn.".to_owned()),
            ("fn-1".to_owned(), "Gusts only.".to_owned())
        ]
    );
    assert_eq!(write_document_file(&read.document), stored);
}

/// DRE-FORMAT-1.2: a footnote without an id, or with one an earlier footnote holds, reads with
/// the first free id of the element id form, and is written back with it.
#[test]
fn footnotes_without_a_free_id_get_the_first_free_one() {
    let footnote = |id: Option<&str>| match id {
        Some(id) => json!({ "type": "footnote", "attrs": { "id": id },
                             "content": [{ "type": "text", "text": "Note" }] }),
        None => json!({ "type": "footnote", "content": [{ "type": "text", "text": "Note" }] }),
    };
    let stored = json!({
        "formatVersion": 1,
        "sections": [{ "content": [{ "type": "paragraph", "content": [
            footnote(Some("00000001")), footnote(None), footnote(Some("00000001"))
        ] }] }]
    });
    let read = read_document_file(&stored, Unknown::Throw).expect("reads");
    let written = write_document_file(&read.document);
    let ids: Vec<&str> = written["sections"][0]["content"][0]["content"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| node["attrs"]["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["00000001", "00000002", "00000003"]);
}

/// DRE-FORMAT-1.2: overlapping marks of one type read in canonical order, whatever order they
/// are stored in, and stack on one run.
#[test]
fn overlapping_marks_read_in_canonical_order() {
    let text = |marks: Json| {
        json!({
            "formatVersion": 1,
            "sections": [{ "content": [{ "type": "paragraph", "content": [
                { "type": "text", "text": "Shared", "marks": marks }
            ] }] }]
        })
    };
    let stored = text(json!([
        { "type": "comment", "attrs": { "thread": "t-2" } },
        { "type": "comment", "attrs": { "thread": "t-1" } },
        { "type": "insertion", "attrs": { "author": "ana", "thread": "s-1" } }
    ]));
    let read = read_document_file(&stored, Unknown::Throw).expect("reads");
    let written = write_document_file(&read.document);
    assert_eq!(
        written["sections"][0]["content"][0]["content"][0]["marks"],
        json!([
            { "type": "comment", "attrs": { "thread": "t-1" } },
            { "type": "comment", "attrs": { "thread": "t-2" } },
            { "type": "insertion", "attrs": { "author": "ana", "thread": "s-1" } }
        ])
    );
}

/// DRE-FORMAT-1.1: a table, a figure and a code block stored without a caption read with an
/// empty one, which is written back.
#[test]
fn a_missing_caption_reads_empty_and_is_written() {
    let stored = json!({
        "formatVersion": 1,
        "sections": [{ "content": [
            { "type": "codeBlock", "attrs": { "language": "rust" },
              "content": [{ "type": "text", "text": "fn main() {}" }] }
        ] }]
    });
    let read = read_document_file(&stored, Unknown::Throw).expect("reads");
    assert_eq!(
        write_document_file(&read.document)["sections"][0]["content"][0]["content"],
        json!([{ "type": "caption" }, { "type": "text", "text": "fn main() {}" }])
    );
}

fn damaged() -> Json {
    json!({
        "formatVersion": 1,
        "sections": [{ "content": [
            { "type": "paragraph", "content": [{ "type": "text", "text": "Kept" }] },
            { "type": "gauge", "attrs": { "reading": 3 } },
            { "type": "paragraph", "attrs": { "tone": "loud" },
              "content": [{ "type": "text", "text": "Also kept" }] },
            { "type": "tableRow", "content": [] }
        ] }]
    })
}

/// DRE-FORMAT-1.4: under the default policy, a node, mark or attribute the schema does not
/// know, or content its parent does not allow, refuses the document, naming the first problem.
#[test]
fn the_strict_policy_names_the_first_problem() {
    let error = read_document_file(&damaged(), Unknown::Throw).expect_err("refused");
    assert_eq!(error.path, "sections[0].content[1]");
    assert_eq!(error.message, "unknown node gauge");
}

/// DRE-FORMAT-1.4: a value that is no stored document is refused under every policy.
#[test]
fn no_policy_reads_a_value_that_is_no_stored_document() {
    for policy in [Unknown::Throw, Unknown::Drop, Unknown::Keep] {
        let refused = [
            (json!([]), "document"),
            (
                json!({ "formatVersion": 2, "sections": [] }),
                "formatVersion",
            ),
            (json!({ "formatVersion": 1 }), "sections"),
            (json!({ "formatVersion": 1, "sections": [7] }), "sections"),
        ];
        let refused = refused.into_iter().map(|(value, path)| {
            // The strict policy names the unreadable section itself.
            let strict = policy == Unknown::Throw && value["sections"] == json!([7]);
            (value, if strict { "sections[0]" } else { path })
        });
        for (value, path) in refused {
            let error = read_document_file(&value, policy).expect_err("refused");
            assert_eq!(error.path, path, "{value}");
        }
    }
}

/// DRE-FORMAT-1.5: under `drop`, what cannot be read is left out and listed.
#[test]
fn the_drop_policy_leaves_out_and_lists() {
    let read = read_document_file(&damaged(), Unknown::Drop).expect("reads");
    let listed: Vec<(&str, &str, bool)> = read
        .problems
        .iter()
        .map(|problem| {
            (
                problem.path.as_str(),
                problem.message.as_str(),
                problem.kept,
            )
        })
        .collect();
    assert_eq!(
        listed,
        [
            ("sections[0].content[1]", "unknown node gauge", false),
            (
                "sections[0].content[2].attrs.tone",
                "unknown attribute tone of paragraph",
                false
            ),
            (
                "sections[0].content[3]",
                "tableRow cannot stand in section",
                false
            ),
        ]
    );
    assert_eq!(read.document.doc.plain_text(), "Kept\nAlso kept");
}

/// DRE-FORMAT-1.5: under `keep`, a node the schema does not know or that cannot stand where it
/// is stays whole as a placeholder, written back exactly as it was stored.
#[test]
fn the_keep_policy_writes_kept_nodes_back_as_stored() {
    let read = read_document_file(&damaged(), Unknown::Keep).expect("reads");
    let kept: Vec<bool> = read.problems.iter().map(|problem| problem.kept).collect();
    assert_eq!(kept, [true, false, true]);
    let written = write_document_file(&read.document);
    let content = &written["sections"][0]["content"];
    assert_eq!(
        content[1],
        json!({ "type": "gauge", "attrs": { "reading": 3 } })
    );
    assert_eq!(
        content[2],
        json!({ "type": "paragraph",
        "content": [{ "type": "text", "text": "Also kept" }] })
    );
    assert_eq!(content[3], json!({ "type": "tableRow", "content": [] }));
}

/// DRE-FORMAT-1.6: an empty section reads with one empty paragraph and is written back empty;
/// its settings are kept.
#[test]
fn an_empty_section_writes_back_empty_with_its_settings() {
    let stored = json!({
        "formatVersion": 1,
        "template": { "id": "report", "revision": "r2" },
        "language": "en-GB",
        "values": { "document.name": "Survey" },
        "sections": [{ "id": "s-1", "name": "annex", "editable": false,
                        "footer": { "inherit": true }, "content": [] }]
    });
    let read = read_document_file(&stored, Unknown::Throw).expect("reads");
    assert_eq!(read.document.doc.plain_text(), "");
    assert_eq!(write_document_file(&read.document), stored);
}
