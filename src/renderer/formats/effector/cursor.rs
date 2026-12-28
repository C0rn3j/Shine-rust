#[derive(Debug, PartialEq, Eq)]
pub struct CursorMaterial {
    pub texture: &'static [u8],
}

/// GL state required by the supported script, independent of engine state
/// caching. The caller must handle projection, texture binding and restoration.
pub trait CursorGl {
    fn blend(&mut self, enabled: bool);
    fn blend_func(&mut self, source: u32, destination: u32);
    fn depth_test(&mut self, enabled: bool);
    fn cull_face(&mut self, enabled: bool);
}

pub fn apply_cursor_state(gl: &mut impl CursorGl) {
    gl.blend(true);
    gl.blend_func(0x0302, 0x0303); // SRC_ALPHA, ONE_MINUS_SRC_ALPHA
    gl.depth_test(false);
    gl.cull_face(false);
}

/// Backend operations used by the bounded Cursor draw path. Projection,
/// viewport and the active render target must already be configured by the
/// caller. State is deliberately not restored.
pub trait CursorDrawGl: CursorGl + crate::rendogl_abi::quad::QuadGl {
    fn texture_2d(&mut self, enabled: bool);
    fn bind_texture_2d(&mut self, texture: u32);
    fn clamp_tex_coords(&mut self, _clamped: bool) {}
    fn color_rgba(&mut self, rgba: [u8; 4]);
}

/// Submit one Cursor quad with the script's texture, blend and client color.
/// A texture handle must refer to an already uploaded live GL texture in the
/// current context. This portable layer cannot verify context ownership.
pub fn draw_cursor(
    gl: &mut impl CursorDrawGl, texture: u32, rect: [i32; 4], rgba: [f32; 4],
) -> Result<(), &'static str> {
    if texture == 0 {
        return Err("null Cursor texture");
    }
    // Validate before touching backend state.
    let vertices = crate::rendogl_abi::quad::effect_quad_vertices(rect[0], rect[1], rect[2], rect[3], rgba)?;
    apply_cursor_state(gl);
    gl.texture_2d(true);
    gl.bind_texture_2d(texture);
    gl.color_rgba(vertices[0].rgba);
    crate::rendogl_abi::quad::draw_bound_quad_geometry(gl, rect[0], rect[1], rect[2], rect[3]);
    Ok(())
}

/// Accept only the known Cursor definition. Unknown tokens, duplicate
/// definitions and malformed input are rejected rather than ignored.
pub fn parse_cursor_script(input: &[u8]) -> Result<CursorMaterial, &'static str> {
    if input.len() > 1024 * 1024 || !input.is_ascii() {
        return Err("unsupported script");
    }
    let text = std::str::from_utf8(input).map_err(|_| "invalid script")?;
    let mut tokens = Vec::new();
    for line in text.lines() {
        let line = line.split_once("//").map_or(line, |(before, _)| before);
        let mut current = String::new();
        for ch in line.chars() {
            if ch.is_ascii_whitespace() || matches!(ch, '(' | ')' | '=') {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
                if !ch.is_ascii_whitespace() {
                    tokens.push(ch.to_string());
                }
            } else {
                current.push(ch.to_ascii_lowercase());
            }
        }
        if !current.is_empty() {
            tokens.push(current);
        }
    }
    let matches: Vec<_> = tokens.windows(2).enumerate()
        .filter_map(|(i, pair)| (pair[0] == ".effector" && pair[1] == "'cursor'").then_some(i))
        .collect();
    if matches.len() != 1 {
        return Err("missing or duplicate Cursor");
    }
    let expected = [
        ".effector", "'cursor'", "(", "params", "(", "cull", "=", "twosided",
        "nomipmaps", "sort", "=", "opaque", ")", "layer", "'0'", "(", "map",
        "=", "interface/stiface", "blend", "'src_alpha", "one_minus_src_alpha'",
        "alphagen", "=", "fromclient", "rgbgen", "=", "fromclient",
        "nodepthtest", ")", ")",
    ];
    let start = matches[0];
    if tokens.get(start..start + expected.len())
        .is_none_or(|actual| !actual.iter().map(String::as_str).eq(expected)) {
        return Err("unsupported Cursor definition");
    }
    Ok(CursorMaterial { texture: b"Interface/STiface" })
}

/// Read only the supported shipped script from the sibling Effectors tree.
/// The returned source is decoded but not uploaded or published.
pub fn load_cursor_source(
    texture_directory: &std::path::Path,
) -> Result<(CursorMaterial, super::super::resource::ArchivedTexture), String> {
    use std::io::Read;
    const SCRIPT_LIMIT: u64 = 1024 * 1024;
    let data_directory = texture_directory.parent().ok_or("texture directory has no parent")?;
    let script_path = data_directory.join("Effectors").join("RudyBear").join("Menus.ses");
    let file = std::fs::File::open(&script_path)
        .map_err(|error| format!("Cursor script {}: {error}", script_path.display()))?;
    let mut bytes = Vec::new();
    file.take(SCRIPT_LIMIT + 1).read_to_end(&mut bytes)
        .map_err(|error| format!("Cursor script read: {error}"))?;
    let material = parse_cursor_script(&bytes).map_err(str::to_string)?;
    let source = super::super::resource::load_named_texture_source(
        texture_directory, material.texture, 32 * 1024 * 1024, 4 * 1024 * 1024,
    )?;
    Ok((material, source))
}

