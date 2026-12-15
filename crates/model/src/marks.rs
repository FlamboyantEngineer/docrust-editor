//! Marks between the stored format and canvist (DRE-SCHEMA-1.4).
//!
//! canvist keeps one mark of each type on a run. The format's self-overlapping marks (comment
//! anchors, suggested insertions, deletions and format changes) can stack, so a run holds one
//! canvist mark of such a type whose `instances` list each stored mark, in canonical order:
//! by `id`, then `thread`, then the rest of their attributes (DOCE-SCHEMA-5.1).

use std::cmp::Ordering;

use canvist::model::{Attrs, Mark, MarkSet, Value};
use serde_json::{Map, Value as Json};

use crate::attrs::{read_attrs, write_attrs};
use crate::contract::{Contract, MarkContract};
use crate::problems::{FormatError, Path, Report};
use crate::schema::{DocumentSchema, INSTANCES};
use crate::value::to_json;

/// Reads a node's stored `marks` into one canvist mark set.
pub(crate) fn read_marks(
    marks: Option<&Json>,
    path: &Path,
    report: &mut Report,
) -> Result<MarkSet, FormatError> {
    let Some(marks) = marks else {
        return Ok(MarkSet::empty());
    };
    let path = path.key("marks");
    let Json::Array(marks) = marks else {
        report.drop(&path, "marks is no list")?;
        return Ok(MarkSet::empty());
    };
    let contract = Contract::get();
    let schema = DocumentSchema::get();
    // Each type's stored marks, in the order of the contract.
    let mut by_type: Vec<(&MarkContract, Vec<Attrs>)> = Vec::new();
    for (index, mark) in marks.iter().enumerate() {
        let path = path.index(index);
        let Some((name, map)) = mark_type(mark) else {
            report.drop(&path, "a mark is no record naming its type")?;
            continue;
        };
        let Some(spec) = contract.mark(name) else {
            report.drop(&path, format!("unknown mark {name}"))?;
            continue;
        };
        let attrs = read_attrs(&spec.attrs, map.get("attrs"), name, &path, report)?;
        match by_type.iter_mut().find(|(seen, _)| seen.name == spec.name) {
            Some((_, list)) => list.push(attrs),
            None => by_type.push((spec, vec![attrs])),
        }
    }
    let mut set = Vec::with_capacity(by_type.len());
    for (spec, mut list) in by_type {
        let stored = spec.stored.as_deref().unwrap_or(&spec.name);
        let kind = schema
            .mark(stored)
            .expect("every contract mark is in the schema");
        list.sort_by(canonical);
        if spec.overlapping {
            list.dedup();
            let instances = list.into_iter().map(Value::from).collect::<Vec<_>>();
            set.push(Mark::with_attrs(
                kind,
                Attrs::new().with(INSTANCES, instances),
            ));
        } else {
            if list.len() > 1 {
                report.drop(
                    &path,
                    format!("a second {stored} mark, which {stored} excludes"),
                )?;
            }
            let first = list.into_iter().next().unwrap_or_default();
            set.push(Mark::with_attrs(kind, first));
        }
    }
    Ok(MarkSet::from_marks(set))
}

/// Writes a run's marks as stored marks, in the contract's order.
pub(crate) fn write_marks(marks: &MarkSet) -> Vec<Json> {
    let contract = Contract::get();
    let schema = DocumentSchema::get();
    let mut stored = Vec::new();
    for mark in marks.as_slice() {
        let name = schema.mark_name(mark.kind);
        let Some(spec) = contract.mark(name) else {
            continue;
        };
        let instances: Vec<&Attrs> = if spec.overlapping {
            mark.attrs
                .get(INSTANCES)
                .and_then(Value::as_array)
                .unwrap_or_default()
                .iter()
                .filter_map(Value::as_map)
                .collect()
        } else {
            vec![&mark.attrs]
        };
        for attrs in instances {
            let mut node = Map::new();
            node.insert("type".to_owned(), Json::String(name.to_owned()));
            if let Some(attrs) = write_attrs(&spec.attrs, attrs) {
                node.insert("attrs".to_owned(), Json::Object(attrs));
            }
            stored.push(Json::Object(node));
        }
    }
    stored
}

fn mark_type(mark: &Json) -> Option<(&str, &Map<String, Json>)> {
    let map = mark.as_object()?;
    Some((map.get("type")?.as_str()?, map))
}

/// The canonical order of two marks of one type: by `id`, then `thread`, then their other
/// attributes as JSON.
fn canonical(a: &Attrs, b: &Attrs) -> Ordering {
    for key in ["id", "thread"] {
        let left = a.get(key).and_then(Value::as_str).unwrap_or_default();
        let right = b.get(key).and_then(Value::as_str).unwrap_or_default();
        match left.cmp(right) {
            Ordering::Equal => {}
            other => return other,
        }
    }
    let as_json = |attrs: &Attrs| to_json(&Value::from(attrs.clone())).to_string();
    as_json(a).cmp(&as_json(b))
}
