//! Source map syntax. Preserve original bytes for legacy text and material names.
mod lexer;
mod restore;
mod source;
mod trenchbroom;
mod writer;
use lexer::Lexer;
pub use restore::restore_patch_headers;
pub use source::read_source;
pub use trenchbroom::prepare_build;
pub use writer::write_map;

/// Original CRT decimal conversion (0046fcdb), shared by INI and entity fields.
pub fn legacy_decimal(value: &[u8]) -> i32 {
    let value = value.trim_ascii_start();
    let digits = value
        .strip_prefix(b"+")
        .or_else(|| value.strip_prefix(b"-"))
        .unwrap_or(value);
    let n = digits
        .iter()
        .take_while(|b| b.is_ascii_digit())
        .fold(0i32, |n, b| {
            n.wrapping_mul(10).wrapping_add(i32::from(b - b'0'))
        });
    if value.starts_with(b"-") {
        n.wrapping_neg()
    } else {
        n
    }
}

/// Split a decimal float from its unconsumed suffix. A partial exponent
/// leaves the `e` in the suffix. SES ranges stop at a failed conversion.
pub fn real_prefix(value: &[u8]) -> Option<(&str, &[u8])> {
    let value = value.trim_ascii_start();
    let sign = |i| usize::from(matches!(value.get(i), Some(b'+' | b'-')));
    let digits = |i| value[i..].iter().take_while(|b| b.is_ascii_digit()).count();
    let start = sign(0);
    let mut end = start + digits(start);
    if value.get(end) == Some(&b'.') {
        end += 1;
        end += digits(end);
    }
    if !value[start..end].iter().any(u8::is_ascii_digit) {
        return None;
    }
    if matches!(value.get(end), Some(b'e' | b'E')) {
        let exponent = end + 1 + sign(end + 1);
        let count = digits(exponent);
        if count > 0 {
            end = exponent + count;
        }
    }
    Some((std::str::from_utf8(&value[..end]).ok()?, &value[end..]))
}

#[derive(Clone, Debug, Default)]
pub struct Entity<'a> {
    pub properties: Vec<(&'a [u8], &'a [u8])>,
    pub brushes: Vec<Vec<Face<'a>>>,
    pub patches: Vec<Patch<'a>>,
    /// Number of preceding brushes per parsed patch, for source texture order.
    /// Programmatically appended patches default to the end of the entity.
    pub patch_brush_counts: Vec<usize>,
}

impl Entity<'_> {
    // v51 004320b1 uses strcmp for group_info and a case-insensitive
    // comparison for func_group. Only the latter contributes geometry.
    pub(crate) fn group_info(&self) -> bool {
        self.properties
            .iter()
            .rev()
            .find(|p| p.0 == b"classname")
            .is_some_and(|p| p.1 == b"group_info")
    }

    pub(crate) fn editor_group(&self) -> bool {
        self.group_info() || self.class_is(b"func_group")
    }

    pub(crate) fn class_is(&self, class: &[u8]) -> bool {
        self.properties
            .iter()
            .rev()
            .find(|p| p.0 == b"classname")
            .is_some_and(|p| p.1.eq_ignore_ascii_case(class))
    }

    pub(crate) fn world_geometry(&self) -> bool {
        self.class_is(b"func_group")
            || (self.class_is(b"func_areaportal") && !self.brushes.is_empty())
    }
}

// 00430050 moves the group's linked brush list one element at a time,
// reversing its order, but splices the patch list as a whole.
pub fn move_world_geometry(entities: &mut [Entity<'_>]) -> Result<(), String> {
    let (world, others) = entities.split_first_mut().ok_or("missing worldspawn")?;
    for e in others.iter_mut().filter(|e| e.world_geometry()) {
        if e.class_is(b"func_areaportal") {
            if e.brushes.len() != 1 {
                return Err("func_areaportal requires exactly one brush".into());
            }
            for f in &mut e.brushes[0] {
                let fields = f.overrides.get_or_insert([0; 3]);
                fields[0] = 0x8000;
            }
        }
        world
            .patch_brush_counts
            .resize(world.patches.len(), world.brushes.len());
        world.patch_brush_counts.extend(
            e.patch_brush_counts
                .drain(..)
                .map(|n| world.brushes.len() + n.min(e.brushes.len())),
        );
        world.brushes.extend(e.brushes.drain(..).rev());
        world.patches.append(&mut e.patches);
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct Face<'a> {
    pub points: [[f32; 3]; 3],
    pub material: &'a [u8],
    /// X/Y offset, rotation, X/Y scale.
    pub texture: [f32; 5],
    /// Contents, surface flags and value. Omission leaves material defaults intact.
    pub overrides: Option<[i32; 3]>,
}

#[derive(Clone, Debug)]
pub struct Patch<'a> {
    /// Generated curved brushes retain the active side's texture axes.
    pub projection: Option<[[f32; 4]; 2]>,
    pub material: &'a [u8],
    pub width: usize,
    pub height: usize,
    /// Surface mask, value and unused source field. Preserve all 32 mask
    /// bits and the double-precision value before the compiler truncates it.
    pub parameters: [f64; 3],
    /// XYZ/ST at y * width + x.
    pub points: Vec<[f32; 5]>,
}

/// Parse classic brush syntax and patchDef2. This does not validate geometry.
pub fn parse_map(source: &[u8]) -> Result<Vec<Entity<'_>>, String> {
    parse_with_headers(source, |_| {})
}

fn parse_with_headers<'a>(
    source: &'a [u8],
    mut header: impl FnMut([&'a [u8]; 3]),
) -> Result<Vec<Entity<'a>>, String> {
    let mut input = Lexer::new(source);
    let mut entities = Vec::new();
    let mut sides = 0;
    let mut patches = 0;
    while input.peek()?.is_some() {
        if entities.len() == 2048 {
            return Err(input.error("more than 2048 entities"));
        }
        input.expect(b"{")?;
        let mut entity = Entity::default();
        while !input.take(b"}")? {
            if !input.take(b"{")? {
                entity.properties.push(parse_property(&mut input)?);
            } else if input.take(b"patchDef2")? {
                patches += 1;
                if patches > 1024 {
                    return Err(input.error("more than 1024 patches"));
                }
                entity.patch_brush_counts.push(entity.brushes.len());
                entity.patches.push(parse_patch(&mut input, &mut header)?);
                input.expect(b"}")?;
            } else {
                let mut brush = Vec::new();
                while !input.take(b"}")? {
                    sides += 1;
                    if brush.len() == 300 || sides > 65536 {
                        return Err(input.error("brush side limit exceeded"));
                    }
                    brush.push(parse_face(&mut input)?);
                }
                if brush.is_empty() {
                    return Err(input.error("empty brush"));
                }
                entity.brushes.push(brush);
            }
        }
        entities.push(entity);
    }
    if entities.is_empty() {
        return Err(input.error("expected a map entity"));
    }
    Ok(entities)
}

fn parse_property<'a>(input: &mut Lexer<'a>) -> Result<(&'a [u8], &'a [u8]), String> {
    let key = input.word()?;
    input.require_line(input.line())?;
    let value = input.word()?;
    if key.len() > 30 || value.len() > 1022 {
        return Err(input.error("entity key or value exceeds the compiler limit"));
    }
    Ok((key, value))
}

fn vector<const N: usize>(input: &mut Lexer<'_>) -> Result<[f32; N], String> {
    input.expect(b"(")?;
    let mut values = [0.; N];
    for v in &mut values {
        *v = input.float()?;
    }
    input.expect(b")")?;
    Ok(values)
}

fn parse_face<'a>(input: &mut Lexer<'a>) -> Result<Face<'a>, String> {
    let points = [vector(input)?, vector(input)?, vector(input)?];
    let line = input.line();
    input.require_line(line)?;
    let material = input.word()?;
    let mut texture = [0.; 5];
    for value in &mut texture {
        input.require_line(line)?;
        *value = input.float()?;
    }
    let overrides = if input
        .peek()?
        .is_some_and(|t| t.line == line && t.text != b"}")
    {
        let mut values = [0; 3];
        for value in &mut values {
            input.require_line(line)?;
            *value = input.integer()?;
        }
        Some(values)
    } else {
        None
    };
    Ok(Face {
        points,
        material,
        texture,
        overrides,
    })
}

fn parse_patch<'a>(
    input: &mut Lexer<'a>,
    header: &mut impl FnMut([&'a [u8]; 3]),
) -> Result<Patch<'a>, String> {
    input.expect(b"{")?;
    let material = input.word()?;
    input.expect(b"(")?;
    let width = input.integer()?;
    let height = input.integer()?;
    // Rust allocation bound, independent of the original compiler's limits.
    if width <= 0 || height <= 0 || i64::from(width) * i64::from(height) > 1_048_576 {
        return Err(input.error("invalid or oversized patch grid"));
    }
    let (width, height) = (width as usize, height as usize);
    let tokens = [input.word()?, input.word()?, input.word()?];
    let [a, b, c] = tokens.map(|token| input.parse_double(token));
    let parameters = [a?, b?, c?];
    header(tokens);
    input.expect(b")")?;
    input.expect(b"(")?;
    let mut points = vec![[0.; 5]; width * height];
    for x in 0..width {
        input.expect(b"(")?;
        for y in 0..height {
            points[y * width + x] = vector(input)?;
        }
        input.expect(b")")?;
    }
    input.expect(b")")?;
    input.expect(b"}")?;
    Ok(Patch {
        projection: None,
        material,
        width,
        height,
        parameters,
        points,
    })
}
