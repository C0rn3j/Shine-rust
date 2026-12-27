//! Point effects and face-linked flares (0042c990, 0042a940, 00429de0).
use super::{
    collision::words,
    draw::{self, Draw},
    materials::Materials,
    mesh::{field, vector},
    patch,
};
use crate::{
    bsp::visible::RebuiltWorld,
    map::{Entity, Face},
    spck::word,
};
use std::{array::from_fn, collections::HashMap};

struct Effect {
    texture: i32,
    fog: i32,
    position: [f32; 3],
    color: [f64; 3],
    normal: [f32; 3],
}

impl Effect {
    fn write(
        self,
        draw: &mut Draw,
        level: Option<&RebuiltWorld>,
        total: &mut usize,
    ) -> Result<i32, String> {
        let index = (draw.surfaces.len() / 136) as i32;
        if index >= 0x20000 {
            return Err("too many effect surfaces".into());
        }
        let mut r = [0; 34];
        r[..3].copy_from_slice(&[self.texture, self.fog, 4]);
        r[11] = -1;
        for (start, v) in [
            (16, self.position),
            (19, self.color.map(|x| x as f32)),
            (25, self.normal),
        ] {
            if !v.iter().all(|x| x.is_finite()) {
                return Err("nonfinite effect component".into());
            }
            r[start..start + 3].copy_from_slice(&v.map(|x| x.to_bits() as i32));
        }
        if let Some(level) = level {
            patch::link(
                level,
                &mut draw.links,
                index,
                std::iter::once(self.position.map(f64::from)),
                total,
            )?;
        }
        words(&mut draw.surfaces, r);
        Ok(index)
    }
}

pub(super) fn append(
    draw: &mut Draw,
    unique: &mut HashMap<Vec<u8>, i32>,
    level: &RebuiltWorld,
    entities: &[Entity<'_>],
    materials: &Materials,
) -> Result<(), String> {
    let mut total = draw.links.iter().map(Vec::len).sum();
    for e in entities.iter().filter(|e| e.class_is(b"map_effect")) {
        let material = field(e, b"clefname");
        let position = vector(e, b"origin")?;
        let Some(bounds) = materials.point_bounds(material, position, draw.legacy_bugs) else {
            eprintln!(
                "ShineMap: skipping map_effect '{}' without ClientEffect or Flare",
                String::from_utf8_lossy(material)
            );
            continue;
        };
        let face = Face {
            material,
            points: [[0.; 3]; 3],
            texture: [0., 0., 0., 1., 1.],
            overrides: Some(materials.point_effect(material)?),
        };
        let mut record = draw.texture(&face, draw::projection([1., 0., 0.], face.texture))?;
        let color = materials.emission(&record);
        let texture = *unique.entry(draw::texture_key(&record)).or_insert_with(|| {
            let i = (draw.textures.len() / super::TEX_SIZE) as i32;
            if draw.format == super::Format::V51 {
                record[40..40 + material.len()].copy_from_slice(material);
            }
            draw.textures.extend(record);
            i
        });
        if texture >= 32768 {
            return Err("too many texture records".into());
        }
        let [yaw] = vector(e, b"angle")?;
        let normal = if yaw != 0. {
            [0., yaw, 0.]
        } else {
            vector(e, b"angles")?
        };
        Effect {
            texture,
            fog: super::fog::object_fog(level, &draw.fog, bounds),
            position,
            color,
            normal,
        }
        .write(draw, Some(level), &mut total)?;
    }
    Ok(())
}

// 0042acd0 appends linked effects after the current model's original
// surfaces. Inline models link the entire resulting span in inline::finish.
pub(super) fn append_flares(
    draw: &mut Draw,
    materials: &Materials,
    first_surface: usize,
    level: Option<&RebuiltWorld>,
) -> Result<(), String> {
    let mut total = draw.links.iter().map(Vec::len).sum();
    for base in (first_surface * 136..draw.surfaces.len()).step_by(136) {
        let s = &draw.surfaces[base..base + 136];
        if word(s, 8) != 1 {
            continue;
        }
        let texture = word(s, 0) as usize;
        let Some((color, offset, _, _)) =
            materials.flare(&draw.textures[texture * super::TEX_SIZE..])
        else {
            continue;
        };
        let normal = from_fn(|k| f32::from_bits(word(s, 100 + k * 4)));
        let first = word(s, 12) as usize;
        let count = word(s, 16) as usize;
        // 0042a9aa / 0042bfca keep all three sums live. X uses the
        // unrounded reciprocal; Y and Z reload its float store.
        let reciprocal = 1. / count as f64;
        let position = from_fn(|k| {
            let sum = (first..first + count)
                .map(|i| f64::from(f32::from_bits(word(&draw.vertices, i * 44 + 4 * k))))
                .sum::<f64>();
            let scale = if k == 0 {
                reciprocal
            } else {
                f64::from(reciprocal as f32)
            };
            let center = (sum * scale) as f32;
            // Only the center and the final displaced point spill to float.
            normal[k].mul_add(offset, center)
        });
        let index = Effect {
            texture: texture as i32,
            fog: word(s, 4) as i32,
            position,
            color,
            normal,
        }
        .write(draw, level, &mut total)?;
        draw.surfaces[base + 128..base + 132].copy_from_slice(&index.to_le_bytes());
    }
    Ok(())
}

// Only new builds allocate styles. Relighting retains the stored assignments.
pub(super) fn assign_styles(
    surfaces: &mut [u8],
    textures: &[u8],
    materials: &Materials,
    format: super::Format,
) {
    let mut next = 128u32..256;
    for s in surfaces.as_chunks_mut::<136>().0 {
        if word(s, 8) != 4 {
            continue;
        }
        let texture = &textures[word(s, 0) as usize * super::TEX_SIZE..];
        // 004429f0 skips unpowered flares before consuming a style.
        if format == super::Format::V51 && word(texture, 36) == 0 {
            continue;
        }
        if let Some((_, _, style, no_break)) = materials.flare(texture) {
            s[128..132].copy_from_slice(&style.to_le_bytes());
            if !no_break {
                s[132..].copy_from_slice(&next.next().unwrap_or_default().to_le_bytes());
            }
        }
    }
}
