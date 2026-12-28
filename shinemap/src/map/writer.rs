//! Classic source syntax, before material resolution or BSP transformations.
use super::{Entity, Face, Patch, source::LIMIT};
use std::io::Write;

// ReadScriptToken (00433e40 / 00436670) strips quotes without unescaping
// and tests for $include even after stripping them.
fn token(out: &mut Vec<u8>, bytes: &[u8], quote: bool) -> Result<(), String> {
    if bytes.len() >= 1024 || bytes.contains(&0) || bytes.contains(&b'"') || bytes == b"$include" {
        return Err("unrepresentable map token".into());
    }
    let quote = quote
        || bytes.is_empty()
        || bytes.starts_with(b"//")
        || bytes.starts_with(b"/*")
        || bytes
            .iter()
            .any(|&b| b <= b' ' || b >= 128 || b"{}();#".contains(&b));
    if quote {
        out.push(b'"');
    }
    out.extend_from_slice(bytes);
    if quote {
        out.push(b'"');
    }
    Ok(())
}

fn vector(out: &mut Vec<u8>, values: &[f32]) -> Result<(), String> {
    out.extend_from_slice(b"( ");
    for v in values {
        if !v.is_finite() {
            return Err("nonfinite map vector".into());
        }
        write!(out, "{v} ").unwrap();
    }
    out.extend_from_slice(b") ");
    Ok(())
}

fn brush(out: &mut Vec<u8>, faces: &[Face<'_>]) -> Result<(), String> {
    if !(1..=300).contains(&faces.len()) {
        return Err("invalid brush side count".into());
    }
    out.extend_from_slice(b"{\n");
    for face in faces {
        for p in &face.points {
            vector(out, p)?;
        }
        token(out, face.material, false)?;
        for v in face.texture {
            if !v.is_finite() {
                return Err("nonfinite texture parameter".into());
            }
            write!(out, " {v}").unwrap();
        }
        if let Some([contents, flags, value]) = face.overrides {
            write!(out, " {contents} {flags} {value}").unwrap();
        }
        out.push(b'\n');
    }
    out.extend_from_slice(b"}\n");
    Ok(())
}

fn patch(out: &mut Vec<u8>, p: &Patch<'_>) -> Result<(), String> {
    if p.projection.is_some() {
        return Err("generated brush projection cannot be written as patchDef2".into());
    }
    if !(1..=1_048_576).contains(&p.points.len())
        || p.width.checked_mul(p.height) != Some(p.points.len())
        || !p.parameters.iter().all(|v| v.is_finite())
    {
        return Err("invalid patch header or point count".into());
    }
    out.extend_from_slice(b"{\npatchDef2\n{\n");
    token(out, p.material, false)?;
    let [mask, value, unused] = p.parameters;
    writeln!(
        out,
        "\n( {} {} {mask} {value} {unused} )\n(",
        p.width, p.height
    )
    .unwrap();
    for x in 0..p.width {
        out.extend_from_slice(b"( ");
        for y in 0..p.height {
            vector(out, &p.points[y * p.width + x])?;
            if out.len() > LIMIT {
                return Err("map output exceeds 64 MiB".into());
            }
        }
        out.extend_from_slice(b")\n");
    }
    out.extend_from_slice(b")\n}\n}\n");
    Ok(())
}

/// Write a self-contained source map. Properties precede geometry; preserve
/// duplicate keys and the brush/patch interleaving used for texture lookup.
pub fn write_map(entities: &[Entity<'_>]) -> Result<Vec<u8>, String> {
    if !(1..=2048).contains(&entities.len()) {
        return Err("invalid map entity count".into());
    }
    // Let TrenchBroom select classic face projections and patchDef2 without
    // prompting on every recovered or rewritten file. Shine ignores comments.
    let mut out = b"// Game: Hired Team: Trial Gold\n// Format: Quake3 (legacy)\n".to_vec();
    let mut sides = 0;
    let mut patches = 0;
    for entity in entities {
        out.extend_from_slice(b"{\n");
        for &(key, value) in &entity.properties {
            if key.len() > 30 || value.len() > 1022 {
                return Err("entity key or value exceeds the compiler limit".into());
            }
            token(&mut out, key, true)?;
            out.push(b' ');
            token(&mut out, value, true)?;
            out.push(b'\n');
            if out.len() > LIMIT {
                return Err("map output exceeds 64 MiB".into());
            }
        }
        patches += entity.patches.len();
        if patches > 1024 {
            return Err("more than 1024 patches".into());
        }
        let order = &entity.patch_brush_counts;
        if order.len() > entity.patches.len()
            || !order.is_sorted()
            || order.last().is_some_and(|&n| n > entity.brushes.len())
        {
            return Err("invalid patch order".into());
        }
        let mut next = 0;
        for i in 0..=entity.brushes.len() {
            while next < entity.patches.len()
                && order.get(next).copied().unwrap_or(entity.brushes.len()) == i
            {
                patch(&mut out, &entity.patches[next])?;
                next += 1;
            }
            if let Some(faces) = entity.brushes.get(i) {
                sides += faces.len();
                if sides > 65536 {
                    return Err("brush side limit exceeded".into());
                }
                brush(&mut out, faces)?;
            }
            if out.len() > LIMIT {
                return Err("map output exceeds 64 MiB".into());
            }
        }
        out.extend_from_slice(b"}\n");
    }
    if out.len() > LIMIT {
        return Err("map output exceeds 64 MiB".into());
    }
    Ok(out)
}
