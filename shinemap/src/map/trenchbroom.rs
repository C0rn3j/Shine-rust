//! Match TrenchBroom's Export Map task with stripTbProperties enabled.
//! Keep raw parsing and rewriting independent of build-time exclusions.
use super::Entity;
use std::collections::HashMap;

fn field<'a>(e: &Entity<'a>, key: &[u8]) -> Option<&'a [u8]> {
    e.properties.iter().rev().find(|p| p.0 == key).map(|p| p.1)
}

fn id(e: &Entity<'_>, index: usize, key: &[u8]) -> Result<u64, String> {
    field(e, key)
        .and_then(|v| std::str::from_utf8(v).ok())
        .and_then(|v| v.parse().ok())
        .filter(|&v| v != 0)
        .ok_or_else(|| {
            format!(
                "entity {index}: missing or invalid {}",
                String::from_utf8_lossy(key)
            )
        })
}

/// Apply saved layer exclusions before material lookup, model numbering and
/// flood seeding. Hidden and locked layers still participate in the build.
/// The remaining func_group containers follow the usual v50/v51 rules.
pub fn prepare_build(entities: &mut Vec<Entity<'_>>) -> Result<(), String> {
    if !entities
        .iter()
        .any(|e| e.properties.iter().any(|p| p.0.starts_with(b"_tb_")))
    {
        return Ok(());
    }
    let mut layers = HashMap::new();
    let mut groups = HashMap::new();
    let mut included = vec![false; entities.len()];
    let mut roots = Vec::new();
    let mut children = vec![Vec::new(); entities.len()];
    for (i, e) in entities.iter().enumerate() {
        let kind = field(e, b"_tb_type");
        let layer = kind == Some(b"_tb_layer");
        if let Some(kind) = kind {
            if i == 0 || !e.class_is(b"func_group") || !matches!(kind, b"_tb_layer" | b"_tb_group")
            {
                return Err(format!("entity {i}: invalid TrenchBroom container"));
            }
            let key = id(e, i, b"_tb_id")?;
            let table = if layer { &mut layers } else { &mut groups };
            if table.insert(key, i).is_some() {
                return Err(format!(
                    "entity {i}: duplicate TrenchBroom container ID {key}"
                ));
            }
        }
        if i == 0 || layer {
            if field(e, b"_tb_layer").is_some() || field(e, b"_tb_group").is_some() {
                return Err(format!("entity {i}: a layer cannot have a parent"));
            }
            included[i] = field(e, b"_tb_layer_omit_from_export") != Some(b"1");
            roots.push(i);
        }
    }

    // IDs can be forward references. A group can itself be in a group.
    for (i, e) in entities.iter().enumerate().skip(1) {
        if field(e, b"_tb_type") == Some(b"_tb_layer") {
            continue;
        }
        let parent = match (field(e, b"_tb_layer"), field(e, b"_tb_group")) {
            (None, None) => 0,
            (Some(_), Some(_)) => return Err(format!("entity {i}: multiple TrenchBroom parents")),
            (layer, _) => {
                let (table, key) = if layer.is_some() {
                    (&layers, b"_tb_layer")
                } else {
                    (&groups, b"_tb_group")
                };
                let parent = id(e, i, key)?;
                *table.get(&parent).ok_or_else(|| {
                    format!(
                        "entity {i}: missing {} {parent}",
                        String::from_utf8_lossy(key)
                    )
                })?
            }
        };
        children[parent].push(i);
    }
    let mut visited = 0;
    while let Some(parent) = roots.pop() {
        visited += 1;
        for &child in &children[parent] {
            included[child] = included[parent];
            roots.push(child);
        }
    }
    if visited != entities.len() {
        return Err("cyclic TrenchBroom group membership".into());
    }

    // An omitted default layer still exports worldspawn's properties.
    if !included[0] {
        entities[0].brushes.clear();
        entities[0].patches.clear();
        entities[0].patch_brush_counts.clear();
        included[0] = true;
    }
    let mut keep = included.into_iter();
    entities.retain_mut(|e| {
        e.properties.retain(|p| !p.0.starts_with(b"_tb_"));
        keep.next().unwrap()
    });
    Ok(())
}
