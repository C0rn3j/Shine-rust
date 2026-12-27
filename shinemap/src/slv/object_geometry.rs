//! Check full-map -onlyobjs inputs against archived collision and draw records.
use super::materials::Materials;
use super::{
    Entity, Format, MODEL_SIZE, ResourceArchive, TEX_SIZE, collision, inline, lump, records, span,
    word,
};
use crate::brush::{Brush, Plane, is_origin};

struct DrawRecords<'a> {
    format: Format,
    materials: Option<&'a Materials>,
    baked_sky: bool,
    textures: Vec<u8>,
    surfaces: Vec<u8>,
    vertices: Vec<u8>,
}

impl<'a> DrawRecords<'a> {
    fn read(
        file: &ResourceArchive<'_>,
        format: Format,
        materials: Option<&'a Materials>,
    ) -> Result<Self, String> {
        let textures = format.expand(&lump(file, "STexInfo", 32768 * TEX_SIZE)?, false)?;
        let surfaces = lump(file, "SSurfaces", 0x20000 * 136)?;
        let vertices = if surfaces
            .as_chunks::<136>()
            .0
            .iter()
            .any(|s| word(s, 8) == 2)
        {
            records::<44>(file, "SVertexes", 0x80000)?
        } else {
            Vec::new()
        };
        if !surfaces.len().is_multiple_of(136) {
            return Err("invalid SSurfaces size".into());
        }
        Ok(Self {
            format,
            materials,
            baked_sky: file.find(b"SLighting").is_some(),
            textures,
            surfaces,
            vertices,
        })
    }

    fn material_matches(
        &self,
        id: u32,
        name: &[u8],
        axes: Option<[[f32; 4]; 2]>,
        fields: Option<[i32; 2]>,
    ) -> bool {
        let Some(record) = self.textures.as_chunks::<TEX_SIZE>().0.get(id as usize) else {
            return false;
        };
        if let Some([flags, value]) = fields {
            let stored = word(record, 32) as i32;
            // SES can add SurfLight, SkyBox, FogOnly, NoLightmap or TransHole.
            // Keep explicit flags mandatory even if scripts are unavailable.
            const SES_FLAGS: i32 = 1 | 4 | 0x200410 | 0x200000 | 0x800000;
            if flags != stored
                && (self.materials.is_some()
                    || flags & !stored != 0
                    || (stored ^ flags) & !SES_FLAGS != 0)
            {
                return false;
            }
            // Both versions of LIGHT can replace sky power with diffuse RGB length.
            if !(self.baked_sky && stored & 4 != 0)
                && (self.materials.is_some() || flags & 1 != 0 || stored & 1 == 0)
                && word(record, 36) as i32 != value
            {
                return false;
            }
        }
        if let Some(axes) = axes
            && axes
                .into_iter()
                .flatten()
                .enumerate()
                .any(|(i, value)| f32::from_bits(word(record, i * 4)) != value)
        {
            return false;
        }
        let stored = record[40..].split(|&b| b == 0).next().unwrap();
        match self.format {
            Format::V50 => stored == name,
            Format::V51 => stored.eq_ignore_ascii_case(name),
        }
    }
}

// Edge bevels depend on the previously interned float planes. Replay in
// parse order before the world groups are reversed and spliced together.
fn source_hulls(entities: &[Entity<'_>], v51: bool) -> Result<Vec<Vec<Option<Brush>>>, String> {
    let mut table = crate::brush::PlaneTable::for_version(v51);
    let mut hulls = Vec::<Vec<Option<Brush>>>::new();
    for (index, entity) in entities.iter().enumerate() {
        let mut brushes = Vec::new();
        for faces in &entity.brushes {
            if is_origin(faces) {
                for face in faces {
                    table.intern_source(face.points)?;
                }
                brushes.push(None);
            } else {
                brushes.push(Some(Brush::build_indexed(faces, &mut table)?));
            }
        }
        if index != 0 && entity.world_geometry() {
            hulls[0].extend(brushes.drain(..).rev());
        } else if index != 0 && !brushes.is_empty() {
            let pivot = inline::origin(index, entity)?;
            if pivot != [0.; 3] {
                for brush in brushes.iter_mut().rev().flatten() {
                    brush.translate(&mut table, pivot.map(f64::from))?;
                }
            }
        }
        hulls.push(brushes);
    }
    // Compare the values emitted to SPlanes. The high-precision plane
    // used to close a brush can snap to a different distance than the
    // stored float dot product near an integer (dl, rng and run_ctf).
    for brush in hulls.iter_mut().flatten().flatten() {
        for side in &mut brush.sides {
            side.plane = table.stored_plane(side.plane_index as usize);
        }
    }
    Ok(hulls)
}

pub(super) fn check(
    file: &ResourceArchive<'_>,
    models: &[u8],
    entities: &[Entity<'_>],
    original: &[Entity<'_>],
    options: super::BspOptions,
    materials: Option<&Materials>,
    changes: collision::TextureChanges,
) -> Result<(), String> {
    let mut fog_textures = changes.filtered_fog;
    let format = options.format;
    let mut source = entities.to_vec();
    let mut hulls = source_hulls(entities, format == Format::V51)?;
    if format == Format::V51 {
        for group in source
            .iter_mut()
            .skip(1)
            .filter(|e| collision::terrain_group(e))
        {
            for f in group.brushes.iter_mut().flatten() {
                collision::remap_terrain(f);
            }
        }
    }
    crate::map::move_world_geometry(&mut source)?;
    // Keep references to the raw faces in the same order as the resolved
    // world. Each group contributes its brushes in reverse source order.
    let world_faces: Vec<_> = original[0]
        .brushes
        .iter()
        .chain(
            original
                .iter()
                .skip(1)
                .filter(|e| e.world_geometry())
                .flat_map(|e| e.brushes.iter().rev()),
        )
        .collect();
    let draw = DrawRecords::read(file, format, materials)?;
    // Collision order can put the solid user of a texture before its
    // fog user. Check the shared record after seeing all source sides.
    let mut pending = std::collections::BTreeMap::new();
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
        let geometry = entity
            .brushes
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, b)| !is_origin(b));
        if index != 0 && entity.patches.is_empty() && geometry.clone().next().is_none() {
            continue;
        }
        let solids = geometry.filter(|(_, b)| crate::bsp::contents(b) & 0x100 == 0);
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
        let mut fog = Vec::new();
        for (number, (source_index, faces)) in range.zip(solids) {
            let disk = &brushes[number * 12..];
            let contents = word(disk, 8) as i32;
            // Omitted fields may come from STX or SES. The archive also
            // lacks the -fulldetail setting used during compilation.
            let alternate = super::BspOptions {
                full_detail: !options.full_detail,
                ..options
            };
            if faces.iter().all(|f| f.overrides.is_some())
                && options.contents(faces) != contents
                && (options.keep_v50_contents || alternate.contents(faces) != contents)
            {
                return Err(format!(
                    "model *{id}, brush {number}: contents changed; rebuild geometry"
                ));
            }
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
                stored.push((
                    Plane {
                        normal: [0, 4, 8].map(value),
                        distance: value(12),
                    },
                    word(&sides, side * 8 + 4),
                ));
            }
            let local = faces
                .iter()
                .map(|f| inline::local_face(f, pivot))
                .collect::<Result<Vec<_>, _>>()?;
            // Converting an archive preserves its original collision hull.
            let mut brush = hulls
                .get_mut(index)
                .and_then(|b| b.get_mut(source_index))
                .and_then(Option::take)
                .ok_or("missing source brush for geometry check")?;
            if stored.len() != brush.sides.len() {
                brush = Brush::build_indexed(
                    &local,
                    &mut crate::brush::PlaneTable::for_version(format == Format::V50),
                )?;
            }
            // Face order and the three points chosen to define each plane
            // may change without changing the solid. Include generated bevels.
            let changed = || {
                format!(
                    "model *{id}, brush {number}: shape or brush order changed; rebuild geometry"
                )
            };
            if stored.len() != brush.sides.len() {
                return Err(changed());
            }
            for side in &brush.sides {
                let i = stored
                    .iter()
                    .position(|(p, _)| p.matches(side.plane))
                    .ok_or_else(changed)?;
                // A v51 edge bevel can snap onto an earlier source plane.
                // Preserve disk order so its inherited texture cannot mask
                // the source face's actual projection.
                let (_, texture) = stored.remove(i);
                let Some(k) = side.source else { continue };
                if (texture as i32) < 0 {
                    continue;
                }
                // Translated inline sides are re-interned using the source
                // defaults, without the SES overlay (see inline::append).
                let defaults = materials.map(|m| {
                    let raw = if index == 0 {
                        world_faces[source_index]
                    } else {
                        &original[index].brushes[source_index]
                    };
                    m.defaults_for(&raw[k])
                });
                let fields = if defaults.is_some() && pivot != [0.; 3] {
                    defaults
                } else {
                    local[k].overrides
                };
                let fields = fields.map(|resolved| {
                    let [contents, source_flags, _] = defaults.unwrap_or(resolved);
                    let [_, mut flags, value] = resolved;
                    if contents & 0x80 != 0 {
                        if source_flags & 0x200000 == 0 {
                            fog_textures.insert(texture);
                        }
                        flags |= 0x200000;
                    }
                    let [flags, mut power] = super::draw::brush_fields(source_flags, flags, value);
                    if flags & 1 != 0 && power == 0 && changes.patch_power.contains(&texture) {
                        power = 200;
                    }
                    [flags, power]
                });
                let axes = super::draw::projection(side.plane.normal, local[k].texture);
                let matches =
                    |fields| draw.material_matches(texture, local[k].material, Some(axes), fields);
                if !matches(fields) {
                    let error = || {
                        format!(
                            "model *{id}, brush {number}, face {k}: material, projection, flags or value changed; rebuild geometry"
                        )
                    };
                    // source_texture can add NoLightmap to a record already
                    // referenced by a plain side. Require the exact same ID
                    // and keep checking all other flags, power and axes.
                    if let Some([flags, value]) = fields
                        && flags & 0x200000 == 0
                        && matches(Some([flags | 0x200000, value]))
                    {
                        pending.entry(texture).or_insert_with(error);
                    } else {
                        return Err(error());
                    }
                }
            }
            if id == 0 && contents & 0x80 != 0 && file.find(b"SFog").is_some() {
                if fog.len() >= 256 {
                    return Err("too many fog volumes".into());
                }
                fog.push(brush);
            }
        }
        let surfaces = &draw.surfaces.as_chunks::<136>().0
            [span(model, 40, draw.surfaces.len() / 136, "model surface")?];
        let grids: Vec<_> = surfaces.iter().filter(|s| word(&s[..], 8) == 2).collect();
        let sources: Vec<_> = if id == 0 {
            entities
                .iter()
                .enumerate()
                .filter(|(i, e)| *i == 0 || e.world_geometry())
                .map(|(_, e)| e)
                .collect()
        } else {
            vec![&entities[index]]
        };
        if !draw
            .patches_match(&sources, &grids, pivot, &fog, false)
            .unwrap_or(false)
            && !draw.patches_match(&sources, &grids, pivot, &fog, true)?
        {
            return Err(format!(
                "model *{id}: patch controls, UVs or material settings changed; rebuild geometry"
            ));
        }
    }
    if models.next().is_some() {
        return Err("missing source model; rebuild geometry".into());
    }
    for (texture, error) in pending {
        if !fog_textures.contains(&texture) {
            return Err(error);
        }
    }
    Ok(())
}

impl DrawRecords<'_> {
    // Neither legacy fog interpolation nor untranslated inline controls
    // have a header bit. Require one consistent interpretation per model.
    fn patches_match(
        &self,
        sources: &[&Entity<'_>],
        grids: &[&[u8; 136]],
        pivot: [f32; 3],
        fog: &[Brush],
        legacy: bool,
    ) -> Result<bool, String> {
        let mut patches = Vec::new();
        let fallback = Materials::default();
        for e in sources {
            let mut curves = Vec::new();
            for (i, faces) in e.brushes.iter().enumerate() {
                if crate::bsp::contents(faces) & 0x100 != 0 {
                    let generated = super::curve::convert(
                        &Brush::build(faces)?,
                        faces,
                        self.materials.unwrap_or(&fallback),
                        self.format,
                        legacy,
                    )?;
                    curves.push((i, generated.into_iter().map(|(_, patch)| patch).collect()));
                }
            }
            patches.extend(super::curve::merge(
                e.patches.clone(),
                &e.patch_brush_counts,
                curves,
            ));
        }
        if patches.is_empty() {
            return Ok(grids.is_empty());
        }
        if inline::localize_patches(self.format, legacy) {
            for point in patches.iter_mut().flat_map(|p| &mut p.points) {
                for k in 0..3 {
                    point[k] -= pivot[k];
                }
            }
        }
        let mut parts = super::patch::prepare(&patches)?;
        let mut count = parts.iter().map(|p| p.patch.points.len()).sum::<usize>();
        for (i, volume) in fog.iter().enumerate() {
            let initial = parts.len();
            let mut next = 0;
            while next < initial || (legacy && self.format == Format::V50 && next < parts.len()) {
                let extra = super::fog::split_patch(
                    &mut parts[next],
                    volume,
                    i as i32,
                    self.format,
                    legacy,
                    &mut count,
                )?;
                parts.extend(extra);
                next += 1;
            }
        }
        if parts.len() != grids.len() {
            return Ok(false);
        }
        for (piece, &s) in parts.iter().zip(grids) {
            let p = &piece.patch;
            let [flags, value, _] = p.parameters.map(|v| v as i32);
            let fields =
                (self.materials.is_some() || flags != 0 || p.projection.is_some()).then(|| {
                    if self.materials.is_some() && p.projection.is_none() {
                        [flags, value]
                    } else {
                        super::draw::texture_fields(flags, value)
                    }
                });
            let range = span(s, 12, self.vertices.len() / 44, "patch vertex")?;
            if word(s, 128) as usize != p.width
                || word(s, 132) as usize != p.height
                || !self.material_matches(word(s, 0), p.material, p.projection, fields)
                || range.len() != p.points.len()
            {
                return Ok(false);
            }
            // Curved brush UVs depend on external image dimensions.
            let components = if p.projection.is_some() && self.materials.is_none() {
                3
            } else {
                5
            };
            for (v, point) in range.zip(&p.points) {
                if (0..components).any(|k| {
                    let delta = f32::from_bits(word(&self.vertices, 44 * v + 4 * k)) - point[k];
                    !delta.is_finite() || delta.abs() > 0.0001
                }) {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
}
