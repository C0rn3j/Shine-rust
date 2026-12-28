//! Restore collision that cannot be represented by a closed MAP solid.
use super::{
    Format, MODEL_SIZE, TEXT_LIMIT, decompile_map, lump, open, records, replace_lump, span, word,
};
use std::collections::HashMap;

fn float(r: &[u8], i: usize) -> f32 {
    f32::from_bits(word(r, i))
}

// Keep both directions of each plane together. Do not merge near matches:
// even one ULP on a diagonal can move an endpoint outside a collapsed brush.
fn intern<const N: usize>(
    bytes: &mut Vec<u8>,
    indices: &mut HashMap<[u8; N], u32>,
    record: &[u8; N],
) -> Result<u32, String> {
    if let Some(&i) = indices.get(record) {
        return Ok(i);
    }
    let i = (bytes.len() / N) as u32;
    if i >= 32768 {
        return Err("restored collision exceeds plane or texture limit".into());
    }
    bytes.extend(record);
    indices.insert(*record, i);
    Ok(i)
}

fn index<const N: usize>(bytes: &[u8]) -> HashMap<[u8; N], u32> {
    bytes
        .as_chunks::<N>()
        .0
        .iter()
        .enumerate()
        .map(|(i, r)| (*r, i as u32))
        .collect()
}

/// Finalize a matching v50 rebuild from a trusted source. The original
/// archive supplies only missing inline collision, never world BSP links.
/// Run after LIGHT: exact restored planes may be closer than its merge epsilon.
pub fn restore_inline_collision(
    original: &[u8],
    rebuilt: &[u8],
) -> Result<(Vec<u8>, usize), String> {
    let src = open(original)?;
    let dst = open(rebuilt)?;
    for file in [&src, &dst] {
        if Format::read(file)? != Format::V50 {
            return Err("inline collision restoration requires two v50 archives".into());
        }
        let mut names = std::collections::HashSet::new();
        if file
            .entries()
            .iter()
            .any(|e| !names.insert(e.name.to_ascii_lowercase()))
        {
            return Err("duplicate SLV entry".into());
        }
    }
    if lump(&src, "SObjects", TEXT_LIMIT)? != lump(&dst, "SObjects", TEXT_LIMIT)? {
        return Err("inline collision requires matching objects and pivots".into());
    }
    // Both exports validate consecutive model/brush/side spans and the
    // axial side order. Only restore records omitted by the exporter.
    let missing = decompile_map(original)?.collapsed;
    if missing.is_empty() || !decompile_map(rebuilt)?.collapsed.is_empty() {
        return Err("expected omitted brushes and an unrestored rebuild".into());
    }
    let old_models = records::<MODEL_SIZE>(&src, "SModels", 2048)?;
    let mut models = records::<MODEL_SIZE>(&dst, "SModels", 2048)?;
    let old = records::<12>(&src, "SBrushes", 8192)?;
    let new = records::<12>(&dst, "SBrushes", 8192)?;
    let old_sides = records::<8>(&src, "SBrushSides", 65536)?;
    let new_sides = records::<8>(&dst, "SBrushSides", 65536)?;
    let old_planes = records::<40>(&src, "SPlanes", 32768)?;
    let mut planes = records::<40>(&dst, "SPlanes", 32768)?;
    let old_tex = records::<76>(&src, "STexInfo", 32768)?;
    let mut tex = records::<76>(&dst, "STexInfo", 32768)?;
    let mut leaves = records::<48>(&dst, "SLeafs", 256000)?;
    let refs = records::<4>(&dst, "SLeafBrushes", 65536)?;
    if old_models.len() != models.len()
        || old.len() != new.len() + 12 * missing.len()
        || missing[0] < word(&old_models, 52) as usize
    {
        return Err("incompatible rebuild or missing world collision".into());
    }
    let mut pairs = index::<40>(&planes);
    let mut textures = index::<76>(&tex);
    let mut sides = Vec::with_capacity(old_sides.len());
    let mut pending = missing.iter().copied().peekable();
    let mut next = 0;
    // Inline leaves form the final contiguous run of leaves and references.
    let inline = models.len() / MODEL_SIZE - 1;
    let first_leaf = (leaves.len() / 48)
        .checked_sub(inline)
        .ok_or("missing inline leaves")?;
    let world_count = word(&models, 52) as usize;
    let mut cursor = (refs.len() / 4)
        .checked_sub(new.len() / 12 - world_count)
        .ok_or("missing inline references")?;
    if refs[..cursor * 4]
        .as_chunks::<4>()
        .0
        .iter()
        .any(|r| word(r, 0) as usize >= world_count)
    {
        return Err("unexpected inline brush in world".into());
    }
    let mut restored_refs = refs[..cursor * 4].to_vec();
    for (id, (a, b)) in old_models
        .as_chunks::<MODEL_SIZE>()
        .0
        .iter()
        .zip(models.as_chunks_mut::<MODEL_SIZE>().0)
        .enumerate()
    {
        let before = span(a, 48, old.len() / 12, "original model")?;
        let after = span(b, 48, new.len() / 12, "rebuilt model")?;
        if id > 0 {
            let leaf_id = first_leaf + id - 1;
            let leaf = &mut leaves[48 * leaf_id..][..48];
            if word(b, 36) != !(leaf_id as u32)
                || word(leaf, 40) != (cursor as u32 | ((after.len() as u32) << 16))
                || cursor > i16::MAX as usize
                || restored_refs.len() / 4 > i16::MAX as usize
                || after
                    .clone()
                    .rev()
                    .enumerate()
                    .any(|(j, i)| word(&refs, (cursor + j) * 4) != i as u32)
            {
                return Err("unsupported inline leaf layout".into());
            }
            cursor += after.len();
            leaf[40..42].copy_from_slice(&((restored_refs.len() / 4) as i16).to_le_bytes());
            leaf[42..44].copy_from_slice(&(before.len() as i16).to_le_bytes());
            restored_refs.extend(before.clone().rev().flat_map(|i| (i as u32).to_le_bytes()));
            b[48..56].copy_from_slice(&a[48..56]);
        }
        for i in before {
            let brush = &old[i * 12..][..12];
            let range = span(brush, 0, old_sides.len() / 8, "original side")?;
            if pending.next_if_eq(&i).is_some() {
                if id == 0
                    || word(brush, 8) != 1
                    || word(&leaves, 48 * (first_leaf + id - 1) + 44) & 1 == 0
                    || (0..6)
                        .any(|j| !(0.0..=0.01).contains(&(float(a, j * 4) - float(b, j * 4)).abs()))
                {
                    return Err("unsupported missing brush or changed model bounds".into());
                }
                for j in range {
                    let side = &old_sides[j * 8..];
                    let p = word(side, 0);
                    let pair = old_planes
                        .as_chunks::<40>()
                        .0
                        .get((p / 2) as usize)
                        .ok_or("missing plane pair")?;
                    if (0..4).any(|k| {
                        !(0.0..=1e-6)
                            .contains(&(float(pair, 4 * k) + float(pair, 20 + 4 * k)).abs())
                    }) || word(pair, 16) > 5
                        || word(pair, 36) > 5
                    {
                        return Err("invalid restored plane pair".into());
                    }
                    let t = old_tex
                        .as_chunks::<76>()
                        .0
                        .get(word(side, 4) as usize)
                        .ok_or("missing collision texture")?;
                    if word(t, 72) != u32::MAX {
                        return Err("unsupported linked collision texture".into());
                    }
                    let plane = 2 * intern(&mut planes, &mut pairs, pair)? + (p & 1);
                    sides.extend(plane.to_le_bytes());
                    sides.extend(intern(&mut tex, &mut textures, t)?.to_le_bytes());
                }
            } else {
                if !after.contains(&next) {
                    return Err("incompatible inline brush order".into());
                }
                let other = &new[next * 12..][..12];
                let r = span(other, 0, new_sides.len() / 8, "rebuilt side")?;
                if brush[4..] != other[4..] {
                    return Err(format!("changed contents or side count on brush {i}"));
                }
                if id > 0 {
                    // Compare the entire hull, including diagonal cuts. Source
                    // face order can change during MAP reconstruction.
                    let mut remaining = r.clone().collect::<Vec<_>>();
                    for j in range {
                        let u = word(&old_sides, j * 8) as usize;
                        let pos = remaining
                            .iter()
                            .position(|&k| {
                                let v = word(&new_sides, k * 8) as usize;
                                (0..4).all(|axis| {
                                    let delta = float(&old_planes, 20 * u + 4 * axis)
                                        - float(&planes, 20 * v + 4 * axis);
                                    delta.abs() <= if axis == 3 { 0.01 } else { 0.00001 }
                                })
                            })
                            .ok_or_else(|| format!("changed inline hull on brush {i}"))?;
                        remaining.swap_remove(pos);
                    }
                }
                sides.extend(&new_sides[r.start * 8..r.end * 8]);
                next += 1;
            }
        }
        if next != after.end {
            return Err("changed model brush count".into());
        }
    }
    if restored_refs.len() / 4 > 65536 || sides.len() != old_sides.len() {
        return Err("invalid restored collision size".into());
    }
    let mut output = rebuilt.to_vec();
    for (name, data) in [
        ("SModels", models),
        ("SLeafs", leaves),
        ("SLeafBrushes", restored_refs),
        ("SBrushes", old),
        ("SBrushSides", sides),
        ("SPlanes", planes),
        ("STexInfo", tex),
    ] {
        output = replace_lump(&output, &open(&output)?, name.as_bytes(), &data)?;
    }
    if decompile_map(&output)?.collapsed != missing {
        return Err("restored collision readback failed".into());
    }
    Ok((output, missing.len()))
}
