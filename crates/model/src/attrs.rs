//! A node's or mark's stored attributes, read by the contract and written in its order
//! (DRE-FORMAT-1.2).

use canvist::model::Attrs;
use serde_json::{Map, Value as Json};

use crate::contract::AttrContract;
use crate::problems::{FormatError, Path, Report};
use crate::value::{from_json, to_json};

/// Reads stored `attrs` of a type whose attributes are `spec`: an attribute the type does not
/// store is a problem, and the rest are kept as stored.
pub(crate) fn read_attrs(
    spec: &[AttrContract],
    attrs: Option<&Json>,
    type_name: &str,
    path: &Path,
    report: &mut Report,
) -> Result<Attrs, FormatError> {
    let mut read = Attrs::new();
    let Some(attrs) = attrs else {
        return Ok(read);
    };
    let path = path.key("attrs");
    let Json::Object(map) = attrs else {
        report.drop(&path, "attrs is no record")?;
        return Ok(read);
    };
    for (key, value) in map {
        if spec.iter().any(|attr| attr.stored.as_deref() == Some(key)) {
            read.set(key, from_json(value));
        } else {
            report.drop(
                &path.key(key),
                format!("unknown attribute {key} of {type_name}"),
            )?;
        }
    }
    Ok(read)
}

/// The attribute of `spec` that has no default and is missing from `attrs`, if any.
pub(crate) fn missing_required<'a>(spec: &'a [AttrContract], attrs: &Attrs) -> Option<&'a str> {
    spec.iter()
        .filter(|attr| !attr.has_default)
        .filter_map(|attr| attr.stored.as_deref())
        .find(|stored| attrs.get(stored).is_none())
}

/// Writes `attrs` in the order of `spec`, leaving out each one at its default; `None` when none
/// is left.
pub(crate) fn write_attrs(spec: &[AttrContract], attrs: &Attrs) -> Option<Map<String, Json>> {
    let mut written = Map::new();
    for attr in spec {
        let Some(stored) = attr.stored.as_deref() else {
            continue;
        };
        let Some(value) = attrs.get(stored) else {
            continue;
        };
        let value = to_json(value);
        if attr.has_default && value == attr.default {
            continue;
        }
        written.insert(stored.to_owned(), value);
    }
    (!written.is_empty()).then_some(written)
}
