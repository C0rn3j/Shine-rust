//! Prepare the v50 SObjects lump independently of geometry compilation.
use crate::{
    brush::{Brush, is_origin},
    map::Entity,
};
use std::borrow::Cow;

pub const TEXT_LIMIT: usize = 0x40000;
type Properties<'a> = Vec<(&'a [u8], Cow<'a, [u8]>)>;

// Source key/value nodes are pushed onto the head of a linked list.
fn get<'a>(properties: &'a Properties<'_>, key: &[u8]) -> &'a [u8] {
    properties
        .iter()
        .rev()
        .find(|p| p.0 == key)
        .map_or(b"", |p| &p.1)
}

fn set(properties: &mut Properties<'_>, key: &'static [u8], value: String) {
    let value = Cow::Owned(value.into_bytes());
    if let Some(pair) = properties.iter_mut().rev().find(|p| p.0 == key) {
        pair.1 = value;
    } else {
        properties.push((key, value));
    }
}

fn assign_style(properties: &mut Properties<'_>, targets: &mut Vec<Vec<u8>>) -> Result<(), String> {
    let class = get(properties, b"classname");
    let target = get(properties, b"targetname");
    if !class
        .get(..5)
        .is_some_and(|s| s.eq_ignore_ascii_case(b"light"))
        || target.is_empty()
    {
        return Ok(());
    }
    let index = match targets.iter().position(|t| t.eq_ignore_ascii_case(target)) {
        Some(index) => index,
        None => {
            if targets.len() == 223 {
                return Err("more than 223 switched light groups".into());
            }
            targets.push(target.to_vec());
            targets.len() - 1
        }
    };
    set(properties, b"style", (index + 32).to_string());
    Ok(())
}

fn write_field(out: &mut Vec<u8>, mut text: &[u8]) -> Result<(), String> {
    while text.last().is_some_and(|b| *b <= b' ') {
        text = &text[..text.len() - 1];
    }
    if text.iter().any(|b| matches!(b, b'"' | b'\n' | b'\r' | 0)) {
        return Err("invalid character in object text".into());
    }
    out.push(b'"');
    out.extend_from_slice(text);
    out.push(b'"');
    Ok(())
}

pub(crate) fn brush_origin(index: usize, entity: &Entity<'_>) -> Result<Option<[i32; 3]>, String> {
    let mut origin = None;
    for (number, faces) in entity.brushes.iter().enumerate() {
        if !is_origin(faces) {
            continue;
        }
        if index == 0 {
            return Err(format!(
                "entity 0, brush {number}: origin brush in worldspawn"
            ));
        }
        let brush = Brush::build(faces)
            .map_err(|e| format!("entity {index}, origin brush {number}: {e}"))?;
        origin = Some(brush.center().map(|n| n as i32));
    }
    Ok(origin)
}

pub fn serialize(entities: &[Entity<'_>]) -> Result<Vec<u8>, String> {
    serialize_for(entities, crate::slv::Format::V50)
}

pub(crate) fn serialize_for(
    entities: &[Entity<'_>],
    format: crate::slv::Format,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut inline = 0;
    let mut portals = 0;
    let mut targets = Vec::new();
    for (index, entity) in entities.iter().enumerate() {
        if index != 0 && format == crate::slv::Format::V51 && entity.editor_group() {
            continue;
        }
        let mut properties: Properties = entity
            .properties
            .iter()
            .map(|&(key, value)| (key, Cow::Borrowed(value)))
            .collect();
        let has_geometry =
            !entity.patches.is_empty() || entity.brushes.iter().any(|b| !is_origin(b));
        if let Some([x, y, z]) = brush_origin(index, entity)? {
            set(&mut properties, b"origin", format!("{x} {y} {z}"));
        }
        if index != 0 {
            if entity.class_is(b"func_areaportal") && !entity.brushes.is_empty() {
                if entity.brushes.len() != 1 {
                    return Err("func_areaportal requires exactly one brush".into());
                }
                portals += 1;
                set(&mut properties, b"style", portals.to_string());
            } else if has_geometry && !entity.world_geometry() {
                inline += 1;
                set(&mut properties, b"model", format!("*{inline}"));
            }
            assign_style(&mut properties, &mut targets)?;
        }
        if properties.is_empty() {
            continue;
        }
        out.extend_from_slice(b"{\n");
        for (key, value) in properties.iter().rev() {
            write_field(&mut out, key)?;
            out.push(b' ');
            write_field(&mut out, value)?;
            out.push(b'\n');
            if out.len() + 3 > TEXT_LIMIT {
                return Err("SObjects exceeds 256 KiB".into());
            }
        }
        out.extend_from_slice(b"}\n");
    }
    out.push(0);
    Ok(out)
}

/// Recover editable property order, retaining explicit *N model references.
/// Compiled object text cannot reconstruct source brushes.
pub fn export_source(text: &[u8]) -> Result<Vec<u8>, String> {
    let entities = crate::map::parse_map(
        text.strip_suffix(&[0])
            .ok_or("missing SObjects terminator")?,
    )?;
    let mut out = Vec::new();
    for entity in entities {
        out.extend_from_slice(b"{\n");
        for (key, value) in entity.properties.iter().rev() {
            write_field(&mut out, key)?;
            out.push(b' ');
            write_field(&mut out, value)?;
            out.push(b'\n');
        }
        out.extend_from_slice(b"}\n");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::parse_map;

    #[test]
    fn model_numbering_and_property_order() {
        let source = b"{ classname worldspawn } { classname info_player_start }
            { classname func_door model old { (0 0 0)(1 0 0)(0 1 0) tex 0 0 0 1 1\n} }
            { classname func_wall {patchDef2 { tex (1 1 0 0 0) (((0 0 0 0 0))) }} }";
        let bytes = serialize(&parse_map(source).unwrap()).unwrap();
        assert_eq!(bytes, b"{\n\"classname\" \"worldspawn\"\n}\n{\n\"classname\" \"info_player_start\"\n}\n\
            {\n\"model\" \"*1\"\n\"classname\" \"func_door\"\n}\n{\n\"model\" \"*2\"\n\"classname\" \"func_wall\"\n}\n\0");
    }

    #[test]
    fn grouped_styles_and_last_key_wins() {
        let source = b"{ classname worldspawn }
            { classname Light_spot targetname A style 3 style 4 }
            { classname light targetname a }
            { classname light targetname B }
            { classname light message \"tail  \" }";
        let bytes = serialize(&parse_map(source).unwrap()).unwrap();
        let text = std::str::from_utf8(&bytes).unwrap();
        assert_eq!(text.matches("\"style\" \"32\"").count(), 2);
        assert!(text.contains("\"style\" \"32\"\n\"style\" \"3\""));
        assert!(text.contains("\"style\" \"33\""));
        assert!(text.contains("\"message\" \"tail\""));
        assert_eq!(text.matches("\"style\"").count(), 4);
    }
}
