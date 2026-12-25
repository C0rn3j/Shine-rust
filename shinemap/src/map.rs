//! Source map syntax. Preserve original bytes for legacy text and material names.
mod lexer;
use lexer::Lexer;

#[derive(Debug, Default)]
pub struct Entity<'a> {
    pub properties: Vec<(&'a [u8], &'a [u8])>,
    pub brushes: Vec<Vec<Face<'a>>>,
    pub patches: Vec<Patch<'a>>,
}

#[derive(Debug)]
pub struct Face<'a> {
    pub points: [[f32; 3]; 3],
    pub material: &'a [u8],
    /// X/Y offset, rotation, X/Y scale.
    pub texture: [f32; 5],
    /// Contents, surface flags and value. Omission leaves material defaults intact.
    pub overrides: Option<[i32; 3]>,
}

#[derive(Debug)]
pub struct Patch<'a> {
    pub material: &'a [u8],
    pub width: usize,
    pub height: usize,
    pub parameters: [f32; 3],
    /// XYZ/ST at y * width + x.
    pub points: Vec<[f32; 5]>,
}

/// Parse classic brush syntax and patchDef2. This does not validate geometry.
pub fn parse_map(source: &[u8]) -> Result<Vec<Entity<'_>>, String> {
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
                entity.patches.push(parse_patch(&mut input)?);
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

fn parse_patch<'a>(input: &mut Lexer<'a>) -> Result<Patch<'a>, String> {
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
    let parameters = [input.float()?, input.float()?, input.float()?];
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
        material,
        width,
        height,
        parameters,
        points,
    })
}
