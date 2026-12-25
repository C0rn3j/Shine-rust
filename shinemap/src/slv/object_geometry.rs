//! A full map supplied to -onlyobjs must still describe the stored solids.
use super::{Entity, Format, MODEL_SIZE, ResourceArchive, inline, records, span, word};
use crate::brush::{Brush, Plane, is_origin};

pub(super) fn check(
    file: &ResourceArchive<'_>,
    models: &[u8],
    entities: &[Entity<'_>],
    format: Format,
) -> Result<(), String> {
    // --export-objects carries explicit *N bindings and no source geometry.
    if entities
        .iter()
        .all(|e| e.brushes.is_empty() && e.patches.is_empty())
    {
        return Ok(());
    }
    let mut source = entities.to_vec();
    crate::map::move_world_geometry(&mut source)?;
    let brushes = records::<12>(file, "SBrushes", 8192)?;
    let sides = records::<8>(file, "SBrushSides", 65536)?;
    let planes = records::<20>(file, "SPlanes", 65536)?;
    let mut models = models.as_chunks::<MODEL_SIZE>().0.iter().enumerate();
    for (index, entity) in source.iter().enumerate() {
        if index != 0 && format == Format::V51 && entity.editor_group() {
            continue;
        }
        // A curved brush still consumes a model number through its render
        // patches, even though its collision brush span is empty.
        let geometry = entity.brushes.iter().rev().filter(|b| !is_origin(b));
        if index != 0 && entity.patches.is_empty() && geometry.clone().next().is_none() {
            continue;
        }
        let solids = geometry.filter(|b| crate::bsp::contents(b) & 0x100 == 0);
        let (id, model) = models
            .next()
            .ok_or("missing collision model; rebuild geometry")?;
        let range = span(model, 48, brushes.len() / 12, "model brush")?;
        if range.len() != solids.clone().count() {
            return Err(format!(
                "model *{id}: brush count changed; rebuild geometry"
            ));
        }
        let pivot = if id == 0 {
            [0.; 3]
        } else {
            inline::origin(index, entity)?
        };
        for (number, faces) in range.zip(solids) {
            let disk = &brushes[number * 12..];
            let range = span(disk, 0, sides.len() / 8, "brush side")?;
            if !(6..=255).contains(&range.len()) {
                return Err(format!("invalid brush {number} side count"));
            }
            let mut stored = Vec::with_capacity(range.len());
            for side in range {
                let plane = planes
                    .as_chunks::<20>()
                    .0
                    .get(word(&sides, side * 8) as usize)
                    .ok_or("invalid brush plane")?;
                let value = |i| f64::from(f32::from_bits(word(plane, i)));
                stored.push(Plane {
                    normal: [0, 4, 8].map(value),
                    distance: value(12),
                });
            }
            let local = faces
                .iter()
                .map(|f| inline::local_face(f, pivot))
                .collect::<Result<Vec<_>, _>>()?;
            let brush =
                Brush::build(&local).map_err(|e| format!("model *{id}, brush {number}: {e}"))?;
            // Face order and the three points chosen to define each plane
            // may change without changing the solid. Include generated bevels.
            if stored.len() != brush.sides.len()
                || !brush.sides.iter().all(|s| {
                    let Some(i) = stored.iter().position(|p| p.matches(s.plane)) else {
                        return false;
                    };
                    stored.swap_remove(i);
                    true
                })
            {
                return Err(format!(
                    "model *{id}, brush {number}: shape or brush order changed; rebuild geometry"
                ));
            }
        }
    }
    if models.next().is_some() {
        return Err("missing source model; rebuild geometry".into());
    }
    Ok(())
}
