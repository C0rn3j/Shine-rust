//! Strict, portable recognition of the shipped Cursor material.
//! This does not construct an engine object or submit drawing commands.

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
pub trait CursorDrawGl: CursorGl + super::quad::QuadGl {
    fn texture_2d(&mut self, enabled: bool);
    fn bind_texture_2d(&mut self, texture: u32);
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
    let vertices = super::quad::effect_quad_vertices(rect[0], rect[1], rect[2], rect[3], rgba)?;
    apply_cursor_state(gl);
    gl.texture_2d(true);
    gl.bind_texture_2d(texture);
    gl.color_rgba(vertices[0].rgba);
    super::quad::draw_bound_quad_geometry(gl, rect[0], rect[1], rect[2], rect[3]);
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
) -> Result<(CursorMaterial, super::resource::ArchivedTexture), String> {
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
    let source = super::resource::load_named_texture_source(
        texture_directory, material.texture, 32 * 1024 * 1024, 4 * 1024 * 1024,
    )?;
    Ok((material, source))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CURSOR: &str = ".Effector 'Cursor' ( Params ( Cull = TwoSided NoMipmaps Sort = Opaque ) \
        Layer '0' ( Map = Interface/STiface // comment\n Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' \
        AlphaGen = FromClient RGBGen = FromClient NoDepthTest ) )";

    #[test]
    fn accepts_only_known_cursor() {
        assert_eq!(parse_cursor_script(CURSOR.as_bytes()).unwrap().texture, b"Interface/STiface");
        assert!(parse_cursor_script(CURSOR.replace("NoDepthTest", "DepthTest").as_bytes()).is_err());
        assert!(parse_cursor_script(format!("{CURSOR}\n{CURSOR}").as_bytes()).is_err());
        assert!(parse_cursor_script(CURSOR.replace("NoMipmaps", "NoMipmaps Unknown").as_bytes()).is_err());
    }

    #[test]
    fn missing_cursor_script_is_rejected() {
        let absent = std::path::Path::new("/nonexistent-shine-cursor-test/Textures");
        assert!(load_cursor_source(absent).is_err());
    }

    #[test]
    fn shipped_cursor_when_supplied() {
        let Ok(path) = std::env::var("SHINE_TEST_EFFECTOR_SCRIPT") else { return };
        let data = std::fs::read(path).unwrap();
        let material = parse_cursor_script(&data).unwrap();
        assert_eq!(material.texture, b"Interface/STiface");
        if let Ok(directory) = std::env::var("SHINE_TEST_TEXTURE_DIRECTORY") {
            // The supplied Linux installation uses lowercase archive filenames;
            // Windows resolves the mixed-case script name case-insensitively.
            let host_name = material.texture.to_ascii_lowercase();
            let texture = super::super::resource::load_named_texture_source(
                std::path::Path::new(&directory), &host_name, 32 * 1024 * 1024, 4 * 1024 * 1024,
            ).unwrap();
            assert!(texture.width > 0 && texture.height > 0);
        }
    }

    #[test]
    fn cursor_state_matches_script() {
        #[derive(Default)]
        struct Mock(Vec<(u32, u32, u32)>);
        impl CursorGl for Mock {
            fn blend(&mut self, value: bool) { self.0.push((0, value as u32, 0)); }
            fn blend_func(&mut self, src: u32, dst: u32) { self.0.push((1, src, dst)); }
            fn depth_test(&mut self, value: bool) { self.0.push((2, value as u32, 0)); }
            fn cull_face(&mut self, value: bool) { self.0.push((3, value as u32, 0)); }
        }
        let mut gl = Mock::default();
        apply_cursor_state(&mut gl);
        assert_eq!(gl.0, [(0, 1, 0), (1, 0x302, 0x303), (2, 0, 0), (3, 0, 0)]);
    }

    #[test]
    fn draws_cursor_and_rejects_bad_inputs_before_state_changes() {
        #[derive(Default)]
        struct Mock(Vec<String>);
        impl CursorGl for Mock {
            fn blend(&mut self, value: bool) { self.0.push(format!("blend {value}")); }
            fn blend_func(&mut self, s: u32, d: u32) { self.0.push(format!("blendfunc {s} {d}")); }
            fn depth_test(&mut self, value: bool) { self.0.push(format!("depth {value}")); }
            fn cull_face(&mut self, value: bool) { self.0.push(format!("cull {value}")); }
        }
        impl super::super::quad::QuadGl for Mock {
            fn begin(&mut self, mode: u32) { self.0.push(format!("begin {mode}")); }
            fn tex_coord(&mut self, s: i32, t: i32) { self.0.push(format!("uv {s} {t}")); }
            fn vertex(&mut self, x: i32, y: i32) { self.0.push(format!("vertex {x} {y}")); }
            fn end(&mut self) { self.0.push("end".into()); }
        }
        impl CursorDrawGl for Mock {
            fn texture_2d(&mut self, value: bool) { self.0.push(format!("texture {value}")); }
            fn bind_texture_2d(&mut self, texture: u32) { self.0.push(format!("bind {texture}")); }
            fn color_rgba(&mut self, rgba: [u8; 4]) { self.0.push(format!("color {rgba:?}")); }
        }
        let mut gl = Mock::default();
        assert!(draw_cursor(&mut gl, 0, [0; 4], [1.0; 4]).is_err());
        assert!(draw_cursor(&mut gl, 5, [0; 4], [f32::NAN; 4]).is_err());
        assert!(gl.0.is_empty());
        draw_cursor(&mut gl, 5, [10, 20, 30, 40], [1.0, 0.5, 0.0, 1.0]).unwrap();
        assert_eq!(gl.0, [
            "blend true", "blendfunc 770 771", "depth false", "cull false",
            "texture true", "bind 5", "color [255, 127, 0, 255]", "begin 7",
            "uv 0 0", "vertex 10 20", "uv 1 0", "vertex 40 20",
            "uv 1 1", "vertex 40 60", "uv 0 1", "vertex 10 60", "end",
        ]);
    }
}
