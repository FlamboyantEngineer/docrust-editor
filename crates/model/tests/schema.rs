//! The document schema on canvist (specs/SCHEMA.md).

use docrust_model::DocumentSchema;
use docrust_model::contract::Contract;
use docrust_model::schema::{STRUCTURE, Shape, shape_of};

/// DRE-SCHEMA-1.2: every type the format stores has a shape in the port, and every shape names a
/// stored type, so a new type in document-editor cannot be missed when the contract is synced.
#[test]
fn every_stored_type_has_a_shape_and_every_shape_a_stored_type() {
    let contract = Contract::get();
    for node in &contract.nodes {
        let Some(stored) = node.stored.as_deref() else {
            continue;
        };
        if stored == "text" {
            continue;
        }
        let shape = shape_of(stored).unwrap_or_else(|| panic!("{stored} has a shape"));
        assert_eq!(
            shape == Shape::Embed,
            node.inline,
            "{stored} is an embed exactly when the editor holds it in text"
        );
    }
    for (name, ..) in STRUCTURE {
        assert!(contract.node(name).is_some(), "{name} is a stored type");
    }
}

/// DRE-SCHEMA-1.4: the schema holds every stored mark, in the contract's order, which is the
/// order a run's marks are stored in.
#[test]
fn marks_sit_in_the_contract_order() {
    let schema = DocumentSchema::get();
    let names: Vec<&str> = schema
        .schema()
        .marks()
        .iter()
        .map(|mark| mark.name.as_ref())
        .collect();
    let stored: Vec<&str> = Contract::get()
        .marks
        .iter()
        .filter_map(|mark| mark.stored.as_deref())
        .collect();
    assert_eq!(names, stored);
    assert_eq!(
        &names[..3],
        ["link", "italic", "bold"],
        "the editor's order, not the alphabet"
    );
}

/// DRE-SCHEMA-1.1: the document holds sections; a section holds blocks and layouts, then its
/// footnotes; a table, a figure and a code block hold their caption.
#[test]
fn sections_hold_blocks_and_captioned_types_hold_captions() {
    let schema = DocumentSchema::get();
    let canvist = schema.schema();
    let kind = |name: &str| schema.block(name).unwrap_or_else(|| panic!("{name}"));
    assert!(canvist.allows_child(None, kind("section")));
    for child in ["paragraph", "table", "columns", "footnotes"] {
        assert!(
            canvist.allows_child(Some(kind("section")), kind(child)),
            "{child}"
        );
    }
    for holder in ["table", "figure", "codeBlock"] {
        assert!(
            canvist.allows_child(Some(kind(holder)), kind("caption")),
            "{holder}"
        );
    }
    assert!(!canvist.allows_child(Some(kind("section")), kind("tableRow")));
    assert!(!canvist.allows_child(Some(kind("section")), kind("caption")));
}
