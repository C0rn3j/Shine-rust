//! TrenchBroom #5673: recover the three patchDef2 fields reset on save.
use super::{Entity, Patch, parse_with_headers, source::LIMIT};
use std::collections::HashMap;

// Use the compiler's stored precision, including ST. Normalize signed zero
// because an editor can print either spelling for the same control.
#[derive(Hash, PartialEq, Eq)]
struct Grid<'a> {
    owner: [Option<&'a [u8]>; 3],
    material: &'a [u8],
    width: usize,
    height: usize,
    points: Vec<[u32; 5]>,
}

fn grid<'a>(entity: &Entity<'a>, patch: &Patch<'a>) -> Grid<'a> {
    Grid {
        owner: [b"classname".as_slice(), b"targetname", b"origin"].map(|key| {
            entity
                .properties
                .iter()
                .rev()
                .find(|p| p.0 == key)
                .map(|p| p.1)
        }),
        material: patch.material,
        width: patch.width,
        height: patch.height,
        points: patch
            .points
            .iter()
            .map(|p| p.map(|x| if x == 0. { 0 } else { x.to_bits() }))
            .collect(),
    }
}

/// Copy only the numeric tokens of unambiguously matched, zeroed headers.
/// Both inputs are standalone MAP text. No files are opened or modified.
pub fn restore_patch_headers(original: &[u8], edited: &[u8]) -> Result<(Vec<u8>, usize), String> {
    if original.len() > LIMIT || edited.len() > LIMIT {
        return Err("map exceeds source limit".into());
    }
    let mut old_tokens = Vec::new();
    let old = parse_with_headers(original, |tokens| old_tokens.push(tokens))
        .map_err(|e| format!("backup: {e}"))?;
    let mut tokens = Vec::new();
    let new =
        parse_with_headers(edited, |t| tokens.push(t)).map_err(|e| format!("edited map: {e}"))?;
    let mut candidates = HashMap::new();
    let mut patches = Vec::new();
    for entity in &new {
        for patch in &entity.patches {
            candidates
                .entry(grid(entity, patch))
                .or_insert_with(Vec::new)
                .push(patches.len());
            patches.push(patch);
        }
    }
    let mut replacements = vec![None; patches.len()];
    let mut seen = vec![false; patches.len()];
    let mut old_tokens = old_tokens.into_iter();
    let mut count = 0;
    for (i, entity) in old.iter().enumerate() {
        for (j, patch) in entity.patches.iter().enumerate() {
            let values = old_tokens.next().unwrap();
            let required = patch.parameters != [0.; 3];
            let error = |why: &str| {
                format!(
                    "backup entity {i}, patch {j} ({}): {why}",
                    String::from_utf8_lossy(patch.material)
                )
            };
            let Some(matches) = candidates.get(&grid(entity, patch)) else {
                if required {
                    return Err(error(
                        "no matching edited patch; check owner, material, XYZ and ST",
                    ));
                }
                continue;
            };
            let index = matches[0];
            // A zero-header backup patch is also a possible owner of this
            // grid. Reject duplicates in either order if any need recovery.
            if replacements[index].is_some() || (required && (matches.len() != 1 || seen[index])) {
                return Err(error("ambiguous patch match"));
            }
            seen[index] = true;
            if !required {
                continue;
            }
            let current = patches[index].parameters;
            if current != [0.; 3] && current != patch.parameters {
                return Err(error("edited patch has conflicting nonzero parameters"));
            }
            // Mark unchanged headers too, so another backup patch cannot
            // claim the same edited grid later.
            replacements[index] = Some((current == [0.; 3], values));
        }
    }
    let mut output = Vec::with_capacity(edited.len());
    let mut cursor = 0;
    for (fields, replacement) in tokens.into_iter().zip(replacements) {
        let Some((true, values)) = replacement else {
            continue;
        };
        count += 1;
        for (token, value) in fields.into_iter().zip(values) {
            // Lexer::word borrows the token body directly from edited.
            let range = edited.subslice_range(token).unwrap();
            output.extend_from_slice(&edited[cursor..range.start]);
            output.extend_from_slice(value);
            cursor = range.end;
        }
    }
    output.extend_from_slice(&edited[cursor..]);
    if output.len() > LIMIT {
        return Err("restored map exceeds source limit".into());
    }
    Ok((output, count))
}
