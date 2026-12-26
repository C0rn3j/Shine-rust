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
    /// Grid coordinates used with `material` to identify a terrain cell.
    pub cell: [usize; 2],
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
        AlphaMaps::default().visit(&group, &brushes, Some(textures), self, |blend| {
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
        options: BspOptions,
        mut emit: impl FnMut(TerrainBlend),
    ) -> Result<(), String> {
        let base = field(group, b"effector");
        if base.is_empty() {
            return Err("terrain group requires an effector".into());
        }
        // 00436de0 converts layers numerically, whereas 00431ea0
        // compares the terrain selector to the literal string "1".
        let value = field(group, b"layers");
        let layers = if options.legacy_bugs {
            Some(crate::map::legacy_decimal(value))
        } else {
            std::str::from_utf8(value)
                .ok()
                .and_then(|v| v.parse::<i32>().ok())
        }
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
        // 00481c0c / 00481c08 are the singular keys "min" and "max".
        if !field(group, b"min").is_empty() {
            min = vector(group, b"min")?;
        }
        if !field(group, b"max").is_empty() {
            max = vector(group, b"max")?;
        }
        // 00436fde uses a double bias; winding positions use 0047d24c (float).
        let min = min.map(|x| (f64::from(x) + 0.1).floor());
        let max = max.map(|x| (f64::from(x) + 0.1).floor());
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
        // 00437d48..7d7e: ceil(span/2048) along each axis.
        let grid = span.map(|n| (n / 2048.).ceil() as usize);
        let sample = |p: Point, cell: &mut [usize; 2]| {
            let p = p.map(|x| f64::from(x as f32));
            let bias = f64::from(0.1f32);
            let delta = [p[0] + bias - min[0], max[1] - p[1] + bias];
            // 00437edd spills U to float; V stays on the x87 stack. Both
            // dimensions are decremented before __ftol (00437f80..7fac).
            let [x, y] = [0, 1].map(|i| {
                let uv = (delta[i].floor() / span[i]).clamp(0., 1.);
                let stored = f64::from(uv as f32);
                cell[i] = cell[i].min((stored * grid[i] as f64) as usize);
                let coord = if i == 0 { stored } else { uv };
                (coord * (size[i] - 1) as f64) as usize
            });
            let layer = bytes[y * size[0] + x].min((layers - 1).min(255) as u8);
            (p.map(|x| (x + bias).floor()), layer)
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
                // ParseBrushSides (00431480) copies at most 63 bytes and calls
                // 0047bed6 before SetTerrainTextures searches the effector name.
                let raw = faces[i].material;
                let material = raw[..raw.len().min(63)].to_ascii_lowercase();
                let marker = material.windows(7).any(|s| s == b"terrain");
                if side.winding.is_empty()
                    || (!marker && faces[i].overrides.unwrap_or_default()[1] & 0x80 != 0)
                {
                    continue;
                }
                let mut cell = grid.map(|count| count - 1);
                let mut corners: Vec<_> =
                    side.winding.iter().map(|&p| sample(p, &mut cell)).collect();
                let lo = corners.iter().map(|c| c.1).min().unwrap();
                let hi = corners.iter().map(|c| c.1).max().unwrap();
                let seam = marker && corners.iter().any(|c| c.1 != lo && c.1 != hi);
                let material = if !marker {
                    material
                } else if seam && options.show_seams {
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
                    cell,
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
fn terrain_side_selection_uses_parsed_brush_names() {
    use crate::map::parse_map;
    let mut group =
        parse_map(b"{ classname func_group terrain 1 alphamap mix layers 3 effector Moss }")
            .unwrap()
            .remove(0);
    let mut wall = parse_map(include_bytes!("../../../tests/fixtures/room.map")).unwrap()[0]
        .brushes
        .remove(0);
    let brush = Brush::build_indexed(&wall, &mut PlaneTable::for_version(true)).unwrap();
    let mut horizontal = brush
        .sides
        .iter()
        .filter(|s| !s.winding.is_empty() && s.winding.iter().all(|p| p[2] == s.winding[0][2]));
    // The last letter of the marker falls outside the brush name buffer.
    let long = format!("{}terrain", "x".repeat(57));
    for face in &mut wall {
        face.material = long.as_bytes();
        face.overrides = Some([1, 0x80, 0]);
    }
    wall[horizontal.next().unwrap().source.unwrap()].material = b"Rock/TeRrAiN_edge";
    let plain = &mut wall[horizontal.next().unwrap().source.unwrap()];
    plain.material = b"Rock/Slate";
    plain.overrides = Some([1, 0, 0]);
    group.brushes.push(wall);
    let mut maps = AlphaMaps::default();
    maps.maps
        .insert(b"mix".to_vec(), ([2, 2], vec![0, 1, 2, 1]));
    let options = BspOptions {
        show_seams: true,
        ..Default::default()
    };
    let mut sides = Vec::new();
    maps.visit(&group, &[brush], None, options, |blend| {
        assert_eq!(blend.corners.iter().filter(|c| c.1 == 255).count(), 1);
        assert_eq!(blend.corners.iter().filter(|c| c.1 == 0).count(), 3);
        sides.push((blend.material, blend.seam));
    })
    .unwrap();
    sides.sort();
    assert_eq!(
        sides,
        [
            (b"common/white".to_vec(), true),
            (b"rock/slate".to_vec(), false)
        ]
    );
}

#[test]
fn shared_alphamap_clamps_layers_per_group() {
    use crate::map::parse_map;
    let mut group = parse_map(b"{ classname func_group terrain 1 alphamap Mix/Map effector Moss }")
        .unwrap()
        .remove(0);
    let mut wall = parse_map(include_bytes!("../../../tests/fixtures/room.map")).unwrap()[0]
        .brushes
        .remove(0);
    for face in &mut wall {
        face.material = b"common/terrain";
    }
    let brushes = [Brush::build_indexed(&wall, &mut PlaneTable::for_version(true)).unwrap()];
    group.brushes.push(wall);
    let mut maps = AlphaMaps::default();
    // 00436de0 clamps a fresh copy. A one-layer group must leave the
    // original bytes available for the next group, including layer 255.
    maps.maps
        .insert(b"mix/map".to_vec(), ([2, 2], vec![0, 1, 2, 255]));
    for (layers, name, opaque) in [
        ("1", "Moss_0", 4),
        ("2", "Moss_0to1", 3),
        ("3", "Moss_0to2", 2),
        ("256", "Moss_0to255", 1),
    ] {
        group.properties.push((b"layers", layers.as_bytes()));
        let mut horizontal = 0;
        maps.visit(&group, &brushes, None, BspOptions::default(), |blend| {
            if blend
                .corners
                .iter()
                .all(|(p, _)| p[2] == blend.corners[0].0[2])
            {
                horizontal += 1;
                assert_eq!(blend.material, name.as_bytes());
                assert_eq!(blend.seam, opaque < 3);
                assert_eq!(blend.corners.iter().filter(|c| c.1 == 255).count(), opaque);
            }
        })
        .unwrap();
        assert_eq!(horizontal, 2);
        group.properties.pop();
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
    // The marker is absent from the source, but supplies the dimensions
    // after ordinary terrain sides have been remapped.
    fs::write(
        dir.join("terrain.ses"),
        b".Effector 'common/terrain' ( ShineMap ( MapTexture = Mix/Map ) )",
    )
    .unwrap();
    for face in &mut wall {
        face.material = b"Mix/Map";
    }
    group.brushes.push(wall);
    let loaded = materials::Materials::load(
        crate::slv::AssetPaths {
            textures: Some(&dir),
            effectors: Some(&dir),
            models: None,
        },
        std::slice::from_ref(&group),
        Format::V51,
        false,
        false,
    )
    .unwrap();
    assert_eq!(loaded.size(b"common/terrain"), [2., 2.]);
    let mut wall = group.brushes.pop().unwrap();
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
    for value in [b" +3layers".as_slice(), b"4294967299"] {
        group.properties.push((b"layers", value));
        assert!(options.terrain_blends(&group, &dir).is_err());
        let legacy = BspOptions {
            legacy_bugs: true,
            ..options
        };
        let parsed = legacy.terrain_blends(&group, &dir).unwrap();
        assert_eq!(parsed.iter().filter(|b| b.seam).count(), 2);
        group.properties.pop();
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
    // The singular bounds keys override the brush. With the 0.1 bias
    // min.x snaps to -2049 and max.x to 16. Both X faces lie in cell 1.
    group.properties.extend([
        (b"min".as_slice(), b"-2048.4 0 0".as_slice()),
        (b"max".as_slice(), b"16 160 160".as_slice()),
    ]);
    let shifted = options.terrain_blends(&group, &dir).unwrap();
    assert!(shifted.iter().all(|b| b.cell == [1, 0]));
    assert!(shifted.iter().any(|b| b.material == b"Moss_1to2"));
    group.properties.push((b"max", b"-2048.5 160 160"));
    assert!(
        options
            .terrain_blends(&group, &dir)
            .unwrap_err()
            .contains("bounds")
    );
    group.properties.truncate(group.properties.len() - 3);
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
