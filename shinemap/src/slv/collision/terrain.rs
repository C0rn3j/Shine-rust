//! Temporary v51 terrain windings (00436de0, 00436ed0, 00437cc0, 00437310).
use super::{BspOptions, Entity, Path, terrain_group};
use crate::{
    brush::{Brush, PlaneTable, Point},
    slv::{
        Format, materials,
        mesh::{field, vector},
    },
};
use std::collections::BTreeMap;

#[derive(Debug)]
pub struct TerrainBlend {
    pub material: Vec<u8>,
    pub seam: bool,
    /// Brush winding order; alpha is 255 on the maximum layer.
    pub corners: Vec<(Point, u8)>,
}

impl BspOptions {
    /// Inspect the temporary terrain surfaces before the world draw span
    /// starts. Pass a single map group, with material defaults resolved.
    pub fn terrain_blends(
        self,
        group: &Entity<'_>,
        textures: &Path,
    ) -> Result<Vec<TerrainBlend>, String> {
        if self.format != Format::V51 || !terrain_group(group) {
            return Err("expected a v51 terrain group".into());
        }
        let mut group = group.clone();
        group
            .brushes
            .retain(|faces| !self.skips_brush(faces) && crate::bsp::contents(faces) & 0x100 == 0);
        let mut planes = PlaneTable::for_version(true);
        let brushes = group
            .brushes
            .iter()
            .filter(|faces| !crate::brush::is_origin(faces))
            .map(|faces| Brush::build_indexed(faces, &mut planes))
            .collect::<Result<Vec<_>, _>>()?;
        let mut blends = Vec::new();
        AlphaMaps::default().visit(&group, &brushes, Some(textures), self.show_seams, |blend| {
            blends.push(blend)
        })?;
        Ok(blends)
    }
}

pub(super) struct AlphaMaps {
    maps: BTreeMap<Vec<u8>, ([usize; 2], Vec<u8>)>,
    budget: usize,
}

impl Default for AlphaMaps {
    fn default() -> Self {
        Self {
            maps: BTreeMap::new(),
            budget: 256 * 1024 * 1024,
        }
    }
}

impl AlphaMaps {
    pub(super) fn visit(
        &mut self,
        group: &Entity<'_>,
        brushes: &[Brush],
        textures: Option<&Path>,
        show_seams: bool,
        mut emit: impl FnMut(TerrainBlend),
    ) -> Result<(), String> {
        let base = field(group, b"effector");
        if base.is_empty() {
            return Err("terrain group requires an effector".into());
        }
        let layers = std::str::from_utf8(field(group, b"layers"))
            .ok()
            .and_then(|v| v.parse::<i32>().ok())
            .filter(|&n| n > 0)
            .ok_or("terrain group requires a positive layers count")?;
        let name = field(group, b"alphamap").to_ascii_lowercase();
        if name.is_empty() {
            return Err("terrain group requires an alphamap".into());
        }
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for b in brushes {
            for k in 0..3 {
                min[k] = min[k].min(b.mins[k] as f32);
                max[k] = max[k].max(b.maxs[k] as f32);
            }
        }
        if !field(group, b"mins").is_empty() {
            min = vector(group, b"mins")?;
        }
        if !field(group, b"maxs").is_empty() {
            max = vector(group, b"maxs")?;
        }
        let min = min.map(|x| (x + 0.5).floor());
        let max = max.map(|x| (x + 0.5).floor());
        let span = [max[0] - min[0], max[1] - min[1]];
        if span.iter().any(|&v| !v.is_finite() || v <= 0.) {
            return Err("invalid terrain XY bounds".into());
        }
        let (size, bytes) = match self.maps.entry(name) {
            std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::btree_map::Entry::Vacant(e) => {
                let map = materials::alpha_map(
                    textures.ok_or("terrain alphamap requires --textures")?,
                    e.key(),
                    &mut self.budget,
                )?;
                e.insert(map)
            }
        };
        let sample = |p: Point| {
            let delta = [p[0] as f32 - min[0], max[1] - p[1] as f32];
            // __ftol operands are absent in the export. Interpolate between
            // the two edge texels and truncate the interior coordinates.
            let [x, y] = [0, 1].map(|i| {
                let uv = ((delta[i] + 0.5).floor() / span[i]).clamp(0., 1.);
                (uv * (size[i] - 1) as f32) as usize
            });
            bytes[y * size[0] + x].min((layers - 1).min(255) as u8)
        };
        let mut brushes = brushes.iter().rev();
        for faces in group
            .brushes
            .iter()
            .rev()
            .filter(|f| !crate::brush::is_origin(f))
        {
            let brush = brushes.next().ok_or("missing terrain brush")?;
            for side in &brush.sides {
                let Some(i) = side.source else { continue };
                let material = faces[i].material;
                let marker = material
                    .windows(7)
                    .any(|s| s.eq_ignore_ascii_case(b"terrain"));
                if side.winding.is_empty()
                    || (!marker && faces[i].overrides.unwrap_or_default()[1] & 0x80 != 0)
                {
                    continue;
                }
                let mut corners: Vec<_> = side.winding.iter().map(|&p| (p, sample(p))).collect();
                let lo = corners.iter().map(|c| c.1).min().unwrap();
                let hi = corners.iter().map(|c| c.1).max().unwrap();
                let seam = marker && corners.iter().any(|c| c.1 != lo && c.1 != hi);
                let material = if !marker {
                    material.to_vec()
                } else if seam && show_seams {
                    b"common/white".to_vec()
                } else {
                    let mut name = base.to_vec();
                    name.extend(format!("_{lo}").bytes());
                    if lo != hi {
                        name.extend(format!("to{hi}").bytes());
                    }
                    name
                };
                for (_, alpha) in &mut corners {
                    *alpha = if *alpha == hi { 255 } else { 0 };
                }
                emit(TerrainBlend {
                    material,
                    seam,
                    corners,
                });
            }
        }
        Ok(())
    }
}

#[test]
fn terrain_stx_layers_and_seam_override() {
    use crate::{map::parse_map, slv::pack};
    use std::fs;
    let dir = std::env::temp_dir().join(format!("shinemap-alpha-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut image = vec![0; 108];
    for (offset, value) in [(32, 2u32), (36, 2), (40, 108), (76, 3)] {
        image[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    // The first BGRA pixel supplies all four layer samples.
    image.extend([1, 0, 2, 255]);
    image.extend([0; 12]);
    let path = dir.join("Mix.STX");
    let write = |image: &[u8]| {
        fs::write(
            &path,
            pack(&[("Map", image.to_vec())], Default::default()).unwrap(),
        )
        .unwrap()
    };
    write(&image);
    let mut group =
        parse_map(b"{ classname func_group terrain 1 alphamap mix/map layers 3 effector Moss }")
            .unwrap()
            .remove(0);
    let mut wall = parse_map(include_bytes!("../../../tests/fixtures/room.map")).unwrap()[0]
        .brushes
        .remove(0);
    for face in &mut wall {
        face.material = b"common/terrain";
    }
    group.brushes.push(wall);
    let mut options = BspOptions {
        format: Format::V51,
        ..Default::default()
    };
    let blends = options.terrain_blends(&group, &dir).unwrap();
    assert_eq!(blends.len(), 6);
    assert_eq!(blends.iter().filter(|b| b.seam).count(), 2);
    for b in blends.iter().filter(|b| b.seam) {
        assert_eq!(b.material, b"Moss_0to2");
        for &(p, alpha) in &b.corners {
            assert_eq!(
                alpha,
                if (p[0] == 0.) == (p[1] == 160.) {
                    255
                } else {
                    0
                }
            );
        }
    }
    options.show_seams = true;
    let blends = options.terrain_blends(&group, &dir).unwrap();
    assert_eq!(
        blends
            .iter()
            .filter(|b| b.material == b"common/white")
            .count(),
        2
    );
    image[108..112].fill(1);
    write(&image);
    assert!(
        options
            .terrain_blends(&group, &dir)
            .unwrap()
            .iter()
            .all(|b| b.material == b"Moss_1")
    );
    image[32] = 1;
    write(&image);
    assert!(
        options
            .terrain_blends(&group, &dir)
            .unwrap_err()
            .contains("dimensions")
    );
    fs::remove_dir_all(dir).unwrap();
}
