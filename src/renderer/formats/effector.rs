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

/// Tokenize an effector `.ses` script: strips `//` and `;` line comments,
/// preserves `'...'` quoted strings (including multi-line) as single tokens
/// (lowercased, without quotes), and splits `(`, `)`, `=` as standalone tokens.
pub fn tokenize_effector_script(input: &[u8]) -> Result<Vec<String>, &'static str> {
    if input.len() > 2 * 1024 * 1024 {
        return Err("unsupported script");
    }
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < input.len() {
        let b = input[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b';' || (b == b'/' && input.get(i + 1) == Some(&b'/')) {
            while i < input.len() && input[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && input.get(i + 1) == Some(&b'*') {
            i += 2;
            while i + 1 < input.len() && !(input[i] == b'*' && input[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(input.len());
            continue;
        }
        if matches!(b, b'(' | b')' | b'=' | b'{' | b'}') {
            let ch = match b {
                b'{' => '(',
                b'}' => ')',
                _ => b as char,
            };
            tokens.push(ch.to_string());
            i += 1;
            continue;
        }
        if b == b'\'' {
            i += 1;
            let mut quoted = String::new();
            let mut closed = false;
            while i < input.len() {
                let qb = input[i];
                i += 1;
                if qb == b'\'' {
                    closed = true;
                    break;
                }
                if !qb.is_ascii() {
                    return Err("unsupported non-ascii quoted token");
                }
                quoted.push((qb as char).to_ascii_lowercase());
            }
            if !closed {
                return Err("unterminated quoted token");
            }
            tokens.push(quoted);
            continue;
        }
        if !b.is_ascii() {
            return Err("unsupported non-ascii script");
        }
        let mut word = String::new();
        while i < input.len() {
            let wb = input[i];
            if wb.is_ascii_whitespace()
                || matches!(wb, b'(' | b')' | b'=' | b'{' | b'}' | b'\'' | b';')
                || (wb == b'/' && matches!(input.get(i + 1), Some(&b'/') | Some(&b'*')))
            {
                break;
            }
            if !wb.is_ascii() {
                return Err("unsupported non-ascii script");
            }
            word.push((wb as char).to_ascii_lowercase());
            i += 1;
        }
        tokens.push(word);
    }
    Ok(tokens)
}

#[derive(Clone, Debug, Default)]
pub struct EffectorScriptIndex {
    entries: std::sync::Arc<std::collections::HashMap<String, Vec<String>>>,
}

impl EffectorScriptIndex {
    pub fn add_script_bytes(&mut self, input: &[u8]) -> Result<(), &'static str> {
        let tokens = tokenize_effector_script(input)?;
        let mut i = 0;
        while i < tokens.len() {
            if tokens[i] == ".effector" {
                let name = tokens.get(i + 1).ok_or("missing effector name")?;
                if tokens.get(i + 2).map(String::as_str) != Some("(") {
                    return Err("missing effector body");
                }
                let body_start = i + 3;
                let mut depth = 1usize;
                let mut j = body_start;
                while j < tokens.len() && depth > 0 {
                    match tokens[j].as_str() {
                        "(" => depth += 1,
                        ")" => depth -= 1,
                        _ => {}
                    }
                    j += 1;
                }
                if depth != 0 {
                    return Err("unbalanced effector parentheses");
                }
                let body = tokens[body_start..j - 1].to_vec();
                std::sync::Arc::make_mut(&mut self.entries).entry(name.clone()).or_insert(body);
                i = j;
            } else {
                i += 1;
            }
        }
        Ok(())
    }

    pub fn scan_directory(data_directory: &std::path::Path) -> Result<Self, String> {
        Self::scan_directories(&[data_directory.to_path_buf()])
    }

    /// Scan one or more `Data/`-layout directories in priority order (highest
    /// priority first). Earlier definitions win via `or_insert`, so per-pack
    /// overrides (e.g. `Overrides/Data/Effectors/basic/Materials.ses`) shadow
    /// lower-priority packs and the base OG `Data/Effectors/`.
    pub fn scan_directories(data_directories: &[std::path::PathBuf]) -> Result<Self, String> {
        use std::collections::HashMap;
        use std::io::Read;
        use std::path::PathBuf;
        use std::sync::{Mutex, OnceLock};
        use std::time::SystemTime;

        type CacheSig = Vec<(PathBuf, u64, Option<SystemTime>)>;
        type CacheMap = HashMap<Vec<PathBuf>, (CacheSig, EffectorScriptIndex)>;
        static CACHE: OnceLock<Mutex<CacheMap>> = OnceLock::new();

        const MAX_FILES: usize = 2048;
        const FILE_LIMIT: u64 = 2 * 1024 * 1024;
        let mut signature: CacheSig = Vec::new();
        let mut files_read = 0usize;
        for data_directory in data_directories {
            let Some(effectors_dir) = crate::engine::custom_maps::find_relative_dir_ci(
                data_directory,
                &["Effectors"],
            ) else {
                continue;
            };
            let mut stack = vec![effectors_dir];
            while let Some(dir) = stack.pop() {
                let entries = std::fs::read_dir(&dir)
                    .map_err(|error| format!("read_dir {}: {error}", dir.display()))?;
                let mut paths = Vec::new();
                for entry in entries {
                    let entry = entry.map_err(|error| format!("dir entry: {error}"))?;
                    paths.push(entry.path());
                }
                paths.sort_by_key(|p| {
                    p.file_name()
                        .map(|n| n.to_string_lossy().to_ascii_lowercase())
                        .unwrap_or_default()
                });
                let mut subdirs = Vec::new();
                for path in paths {
                    if path.is_dir() {
                        subdirs.push(path);
                    } else if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("ses")) {
                        files_read += 1;
                        if files_read > MAX_FILES {
                            return Err("too many .ses files".into());
                        }
                        let meta = std::fs::metadata(&path)
                            .map_err(|error| format!("open {}: {error}", path.display()))?;
                        signature.push((path, meta.len(), meta.modified().ok()));
                    }
                }
                for sub in subdirs.into_iter().rev() {
                    stack.push(sub);
                }
            }
        }
        let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        if let Ok(guard) = cache.lock()
            && let Some((cached_sig, cached_index)) = guard.get(data_directories)
            && cached_sig == &signature
        {
            return Ok(cached_index.clone());
        }
        let mut index = Self::default();
        for (path, _, _) in &signature {
            let file = std::fs::File::open(path)
                .map_err(|error| format!("open {}: {error}", path.display()))?;
            let mut bytes = Vec::new();
            file.take(FILE_LIMIT + 1).read_to_end(&mut bytes)
                .map_err(|error| format!("read {}: {error}", path.display()))?;
            index.add_script_bytes(&bytes)
                .map_err(|error| format!("parse {}: {error}", path.display()))?;
        }
        if let Ok(mut guard) = cache.lock() {
            guard.insert(data_directories.to_vec(), (signature, index.clone()));
        }
        Ok(index)
    }

    /// Effective definitions after applying pack priority and duplicate resolution.
    pub fn definitions(&self) -> impl Iterator<Item = (&str, &[String])> {
        self.entries.iter().map(|(name, body)| (name.as_str(), body.as_slice()))
    }

    pub fn get(&self, name: &str) -> Option<&[String]> {
        self.entries.get(&name.to_ascii_lowercase()).map(Vec::as_slice)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedUiLayer {
    pub texture_name: Option<Vec<u8>>,
    pub blend_enabled: bool,
    pub blend_src: u32,
    pub blend_dst: u32,
    pub no_depth_test: bool,
    pub clamp_tex_coords: bool,
    pub rgb_from_client: bool,
    pub alpha_from_client: bool,
    pub fixed_rgb: Option<[u8; 3]>,
    pub fixed_alpha: Option<u8>,
    pub scroll_uv: [f32; 2],
    pub sequence: Option<TextureSequence>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextureSequence {
    pub frames: Vec<Vec<u8>>,
    pub frame_seconds: f32,
    pub looping: bool,
}

impl Default for ParsedUiLayer {
    fn default() -> Self {
        Self {
            texture_name: None,
            blend_enabled: false,
            blend_src: 0x0302,
            blend_dst: 0x0303,
            no_depth_test: false,
            clamp_tex_coords: false,
            rgb_from_client: false,
            alpha_from_client: false,
            fixed_rgb: None,
            fixed_alpha: None,
            scroll_uv: [0.0, 0.0],
            sequence: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedUiEffector {
    pub cull_mode: i32,
    pub no_mipmaps: bool,
    pub sort_order: i32,
    /// Named material is retained but its engine behavior is not implemented.
    pub material: Option<String>,
    /// `None` means `$whiteimage` (the renderer's white texture).
    pub texture_name: Option<Vec<u8>>,
    pub blend_enabled: bool,
    pub blend_src: u32,
    pub blend_dst: u32,
    pub no_depth_test: bool,
    pub clamp_tex_coords: bool,
    pub rgb_from_client: bool,
    pub alpha_from_client: bool,
    pub fixed_rgb: Option<[u8; 3]>,
    pub fixed_alpha: Option<u8>,
    pub scroll_uv: [f32; 2],
    pub extra_layers: Vec<ParsedUiLayer>,
    pub sequence: Option<TextureSequence>,
    /// Flare reference is parsed but flare rendering is not implemented.
    pub cur_flare: Option<String>,
    /// Parsed but not executed by the experimental renderer.
    pub client_effects: Vec<ClientEffect>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClientEffect {
    pub name: String,
    pub tokens: Vec<String>,
}

impl Default for ParsedUiEffector {
    fn default() -> Self {
        Self {
            cull_mode: 0,
            no_mipmaps: false,
            sort_order: 3,
            material: None,
            texture_name: None,
            blend_enabled: false,
            blend_src: 0x0302,
            blend_dst: 0x0303,
            no_depth_test: false,
            clamp_tex_coords: false,
            rgb_from_client: false,
            alpha_from_client: false,
            fixed_rgb: None,
            fixed_alpha: None,
            scroll_uv: [0.0, 0.0],
            extra_layers: Vec::new(),
            sequence: None,
            cur_flare: None,
            client_effects: Vec::new(),
        }
    }
}

fn parse_gl_blend_factor(token: &str) -> Option<u32> {
    match token {
        "zero" | "gl_zero" => Some(0),
        "one" | "gl_one" => Some(1),
        "src_color" | "gl_src_color" => Some(0x0300),
        "one_minus_src_color" | "gl_one_minus_src_color" => Some(0x0301),
        "src_alpha" | "gl_src_alpha" => Some(0x0302),
        "one_minus_src_alpha" | "gl_one_minus_src_alpha" => Some(0x0303),
        "dst_alpha" | "gl_dst_alpha" => Some(0x0304),
        "one_minus_dst_alpha" | "gl_one_minus_dst_alpha" => Some(0x0305),
        "dst_color" | "gl_dst_color" => Some(0x0306),
        "one_minus_dst_color" | "gl_one_minus_dst_color" => Some(0x0307),
        _ => None,
    }
}

fn parse_paren_block<'a>(tokens: &'a [String], start: usize) -> Result<(&'a [String], usize), &'static str> {
    if tokens.get(start).map(String::as_str) != Some("(") {
        return Err("expected '('");
    }
    let mut depth = 1usize;
    let mut i = start + 1;
    while i < tokens.len() && depth > 0 {
        match tokens[i].as_str() {
            "(" => depth += 1,
            ")" => depth -= 1,
            _ => {}
        }
        i += 1;
    }
    if depth != 0 {
        return Err("unbalanced parentheses");
    }
    Ok((&tokens[start + 1..i - 1], i))
}

/// Parse a UI-compatible effector body (`Params` + single `Layer`).
/// Unsupported sections or directives return an explicit error.
pub fn parse_ui_effector_body(tokens: &[String]) -> Result<ParsedUiEffector, &'static str> {
    let mut parsed = ParsedUiEffector::default();
    let mut i = 0;
    let mut saw_layer = false;
    while i < tokens.len() {
        match tokens[i].as_str() {
            "params" => {
                let (block, next) = parse_paren_block(tokens, i + 1)?;
                let mut j = 0;
                while j < block.len() {
                    match block[j].as_str() {
                        "cull" => {
                            if block.get(j + 1).map(String::as_str) != Some("=") {
                                return Err("expected '=' after Cull");
                            }
                            let val = block.get(j + 2).map(String::as_str).ok_or("missing Cull value")?;
                            parsed.cull_mode = match val {
                                "front" => 0,
                                "back" => 1,
                                "twosided" | "disable" | "none" => 2,
                                _ => return Err("unsupported Cull value"),
                            };
                            j += 3;
                        }
                        "nomipmaps" => {
                            parsed.no_mipmaps = true;
                            j += 1;
                        }
                        "material" => {
                            if block.get(j + 1).map(String::as_str) != Some("=") {
                                return Err("expected '=' after Material");
                            }
                            let name = block.get(j + 2).ok_or("missing Material value")?;
                            if matches!(name.as_str(), "(" | ")" | "=") {
                                return Err("missing Material value");
                            }
                            parsed.material = Some(name.clone());
                            j += 3;
                        }
                        "nospots" | "nodetail" | "fogonly" | "polygonoffset" | "nodeformedges" => {
                            j += 1;
                        }
                        "normal" => {
                            let mode = block.get(j + 1).map(String::as_str).ok_or("missing Normal mode")?;
                            if mode == "custom" {
                                let (_, next_j) = parse_paren_block(block, j + 2)?;
                                j = next_j;
                            } else {
                                j += 2;
                            }
                        }
                        "sort" => {
                            if block.get(j + 1).map(String::as_str) != Some("=") {
                                return Err("expected '=' after Sort");
                            }
                            let val = block.get(j + 2).map(String::as_str).ok_or("missing Sort value")?;
                            parsed.sort_order = match val {
                                "portal" => 1,
                                "sky" => 2,
                                "opaque" => 3,
                                "decal" => 4,
                                "seethrough" => 5,
                                "banner" => 6,
                                "underwater" => 7,
                                "water" => 8,
                                "additive" => 9,
                                "fogonly" => 12,
                                "nearest" => 15,
                                _ => val.parse::<i32>().ok()
                                    .filter(|&n| (0..=15).contains(&n))
                                    .ok_or("unsupported Sort value")?,
                            };
                            j += 3;
                        }
                        _ => return Err("unsupported Params directive"),
                    }
                }
                i = next;
            }
            "shinemap" => {
                let (_, next) = parse_paren_block(tokens, i + 1)?;
                i = next;
            }
            "curflare" => {
                if tokens.get(i + 1).map(String::as_str) != Some("=") {
                    return Err("expected '=' after CurFlare");
                }
                let name = tokens.get(i + 2).ok_or("missing CurFlare name")?;
                if matches!(name.as_str(), "(" | ")" | "=") {
                    return Err("missing CurFlare name");
                }
                parsed.cur_flare = Some(name.clone());
                i += 3;
            }
            "clienteffect" => {
                let name = tokens.get(i + 1).ok_or("missing ClientEffect name")?;
                if name == "(" || name == ")" { return Err("missing ClientEffect name"); }
                let (block, next) = parse_paren_block(tokens, i + 2)?;
                parsed.client_effects.push(ClientEffect { name: name.clone(), tokens: block.to_vec() });
                i = next;
            }
            "layer" => {
                // Optional layer name token before '('
                let block_start = if tokens.get(i + 1).map(String::as_str) == Some("(") {
                    i + 1
                } else {
                    i + 2
                };
                let (block, next) = parse_paren_block(tokens, block_start)?;
                let layer = parse_ui_layer_block(block)?;
                if !saw_layer {
                    saw_layer = true;
                    parsed.texture_name = layer.texture_name;
                    parsed.blend_enabled = layer.blend_enabled;
                    parsed.blend_src = layer.blend_src;
                    parsed.blend_dst = layer.blend_dst;
                    parsed.no_depth_test = layer.no_depth_test;
                    parsed.clamp_tex_coords = layer.clamp_tex_coords;
                    parsed.rgb_from_client = layer.rgb_from_client;
                    parsed.alpha_from_client = layer.alpha_from_client;
                    parsed.fixed_rgb = layer.fixed_rgb;
                    parsed.fixed_alpha = layer.fixed_alpha;
                    parsed.scroll_uv = layer.scroll_uv;
                    parsed.sequence = layer.sequence;
                } else {
                    parsed.extra_layers.push(layer);
                }
                i = next;
            }
            _ => return Err("unsupported effector section"),
        }
    }
    Ok(parsed)
}

#[derive(Debug, Clone, PartialEq)]
pub struct QueuedUiQuad {
    pub effector_index: usize,
    pub render_sort_key: u32,
    pub dst_rect: [i32; 4],
    pub uv_rect: [f32; 4],
    pub rgba: [u8; 4],
}

#[derive(Debug, Default)]
pub struct UiQuadQueue {
    items: Vec<QueuedUiQuad>,
}

impl UiQuadQueue {
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Models `QueuePartialEffectQuad` (`0x2004b7f0`): mutates negative `src_rect[2]`/`src_rect[3]`
    /// in place to texture dimensions (falling back to 64x64 when dimensions are zero),
    /// computes normalized UVs (or uses `scale_u`/`scale_v` when `scale_u != 0.0`),
    /// and queues a 4-vertex quad.
    pub fn push_effect_quad(
        &mut self,
        effector_index: usize,
        render_sort_key: u32,
        tex_width: i32,
        tex_height: i32,
        dst_rect: [i32; 4],
        src_rect: &mut [i32; 4],
        rgba: [f32; 4],
        scale_u: f32,
        scale_v: f32,
    ) -> Result<(), &'static str> {
        if self.items.len() >= 0x800 {
            return Err("2D quad queue full");
        }
        if rgba.iter().any(|v| !v.is_finite()) {
            return Err("unsupported effect quad color");
        }
        let color = rgba.map(|v| (v.clamp(0.0, 1.0) * 255.0).trunc() as u8);
        let (w, h) = if tex_width > 0 && tex_height > 0 {
            (tex_width, tex_height)
        } else {
            (64, 64)
        };
        if src_rect[2] < 0 {
            src_rect[2] = w;
        }
        if src_rect[3] < 0 {
            src_rect[3] = h;
        }
        let (u0, v0, u1, v1) = if scale_u != 0.0 {
            (
                src_rect[0] as f32 * scale_u,
                src_rect[1] as f32 * scale_v,
                (src_rect[0] + src_rect[2]) as f32 * scale_u,
                (src_rect[1] + src_rect[3]) as f32 * scale_v,
            )
        } else {
            (
                src_rect[0] as f32 / w as f32,
                src_rect[1] as f32 / h as f32,
                (src_rect[0] + src_rect[2]) as f32 / w as f32,
                (src_rect[1] + src_rect[3]) as f32 / h as f32,
            )
        };
        self.items.push(QueuedUiQuad {
            effector_index,
            render_sort_key,
            dst_rect,
            uv_rect: [u0, v0, u1, v1],
            rgba: color,
        });
        Ok(())
    }

    /// Returns items in queue order when `sort_flag == 0`, or sorted by
    /// `render_sort_key` when nonzero, then clears the queue.
    pub fn drain(&mut self, sort_flag: i32) -> Vec<QueuedUiQuad> {
        let mut drained = std::mem::take(&mut self.items);
        if sort_flag != 0 {
            drained.sort_by_key(|q| q.render_sort_key);
        }
        drained
    }
}

pub trait UiQuadGl {
    fn blend(&mut self, enabled: bool);
    fn blend_func(&mut self, source: u32, destination: u32);
    fn depth_test(&mut self, enabled: bool);
    fn cull_face(&mut self, enabled: bool);
    fn texture_2d(&mut self, enabled: bool);
    fn bind_texture_2d(&mut self, texture: u32);
    fn clamp_tex_coords(&mut self, _clamped: bool) {}
    fn color_rgba(&mut self, rgba: [u8; 4]);
    fn begin(&mut self, mode: u32);
    fn tex_coord_f32(&mut self, s: f32, t: f32);
    fn vertex_i32(&mut self, x: i32, y: i32);
    fn end(&mut self);
}

fn parse_ui_layer_block(block: &[String]) -> Result<ParsedUiLayer, &'static str> {
    let mut layer = ParsedUiLayer::default();
    let mut j = 0;
    while j < block.len() {
        match block[j].as_str() {
            "map" => {
                if block.get(j + 1).map(String::as_str) != Some("=") {
                    return Err("expected '=' after Map");
                }
                let val = block.get(j + 2).ok_or("missing Map value")?;
                if val == "$whiteimage" {
                    layer.texture_name = None;
                } else {
                    layer.texture_name = Some(val.as_bytes().to_vec());
                }
                j += 3;
            }
            "sequence" => {
                let (inner, next) = parse_paren_block(block, j + 1)?;
                let mut pattern = None;
                let mut duration = None;
                let mut looping = false;
                let mut k = 0;
                while k < inner.len() {
                    match inner[k].as_str() {
                        "maps" | "time" => {
                            if inner.get(k + 1).map(String::as_str) != Some("=") { return Err("invalid Sequence assignment"); }
                            let value = inner.get(k + 2).ok_or("missing Sequence value")?;
                            if inner[k] == "maps" { pattern = Some(value.as_str()); }
                            else { duration = Some(value.parse::<f32>().map_err(|_| "invalid Sequence time")?); }
                            k += 3;
                        }
                        "loop" => { looping = true; k += 1; }
                        _ => return Err("unsupported Sequence directive"),
                    }
                }
                let pattern = pattern.ok_or("missing Sequence maps")?;
                let (prefix, range) = pattern.split_once('#').ok_or("invalid Sequence maps")?;
                let hashes = 1 + range.bytes().take_while(|&b| b == b'#').count();
                if hashes > 8 { return Err("invalid Sequence padding"); }
                let (first, last) = range[hashes - 1..].split_once('_').ok_or("invalid Sequence range")?;
                let first = first.parse::<u32>().map_err(|_| "invalid Sequence start")?;
                let last = last.parse::<u32>().map_err(|_| "invalid Sequence end")?;
                if last < first || last - first >= 256 { return Err("invalid Sequence range"); }
                let frame_seconds = duration.ok_or("missing Sequence time")?;
                if !frame_seconds.is_finite() || frame_seconds <= 0.0 { return Err("invalid Sequence time"); }
                let frames: Vec<Vec<u8>> = (first..=last)
                    .map(|n| format!("{prefix}{n:0hashes$}").into_bytes()).collect();
                layer.texture_name = frames.first().cloned();
                layer.sequence = Some(TextureSequence { frames, frame_seconds, looping });
                j = next;
            }
            "blend" => {
                let val = block.get(j + 1).ok_or("missing Blend value")?;
                let mut parts = val.split_whitespace();
                let src = parts.next().and_then(parse_gl_blend_factor)
                    .ok_or("unsupported Blend src factor")?;
                let dst = parts.next().and_then(parse_gl_blend_factor)
                    .ok_or("unsupported Blend dst factor")?;
                if parts.next().is_some() {
                    return Err("unexpected extra Blend token");
                }
                layer.blend_enabled = true;
                layer.blend_src = src;
                layer.blend_dst = dst;
                j += 2;
            }
            "alphagen" | "rgbgen" => {
                let is_rgb = block[j].as_str() == "rgbgen";
                let val_idx = if block.get(j + 1).map(String::as_str) == Some("=") { j + 2 } else { j + 1 };
                let val = block.get(val_idx).map(String::as_str).ok_or("missing gen value")?;
                let param_start = val_idx + 1;
                let (params, next_j) = if val == "fixed" {
                    if block.get(param_start).map(String::as_str) == Some("=") {
                        if block.get(param_start + 1).map(String::as_str) == Some("(") {
                            let (inner, end) = parse_paren_block(block, param_start + 1)?;
                            (Some(inner), end)
                        } else {
                            let end = param_start + 2;
                            if end > block.len() {
                                return Err("missing Fixed gen value");
                            }
                            (Some(&block[param_start + 1..end]), end)
                        }
                    } else {
                        let (inner, end) = parse_paren_block(block, param_start)?;
                        (Some(inner), end)
                    }
                } else if val == "wave" {
                    let (inner, end) = parse_paren_block(block, param_start)?;
                    (Some(inner), end)
                } else {
                    (None, param_start)
                };
                if val == "fromclient" || val == "vertex" {
                    if is_rgb {
                        layer.rgb_from_client = true;
                    } else {
                        layer.alpha_from_client = true;
                    }
                } else if val == "fixed" {
                    if let Some(inner) = params {
                        if is_rgb {
                            if inner.len() >= 3 {
                                if let (Ok(r), Ok(g), Ok(b)) = (
                                    inner[0].parse::<f32>(),
                                    inner[1].parse::<f32>(),
                                    inner[2].parse::<f32>(),
                                ) {
                                    layer.fixed_rgb = Some([
                                        (r.clamp(0.0, 1.0) * 255.0).round() as u8,
                                        (g.clamp(0.0, 1.0) * 255.0).round() as u8,
                                        (b.clamp(0.0, 1.0) * 255.0).round() as u8,
                                    ]);
                                }
                            }
                        } else if let Some(Ok(a)) = inner.first().map(|s| s.parse::<f32>()) {
                            layer.fixed_alpha = Some((a.clamp(0.0, 1.0) * 255.0).round() as u8);
                        }
                    }
                }
                j = next_j;
            }
            "nodepthtest" => {
                layer.no_depth_test = true;
                j += 1;
            }
            "clamptexcoords" => {
                layer.clamp_tex_coords = true;
                j += 1;
            }
            "depthwrite" | "nodepthwrite" | "clamp" | "noclamp" | "forceopaque" => {
                j += 1;
            }
            "tcmod" | "texcoordmod" => {
                let (tc_block, next_j) = parse_paren_block(block, j + 1)?;
                let mut k = 0;
                while k < tc_block.len() {
                    if tc_block[k] == "scroll" {
                        if let Ok((scroll_block, next_k)) = parse_paren_block(tc_block, k + 1) {
                            let mut s = 0;
                            while s + 2 < scroll_block.len() {
                                if scroll_block[s + 1] == "=" {
                                    if let Ok(v) = scroll_block[s + 2].parse::<f32>() {
                                        if scroll_block[s] == "uscroll" {
                                            layer.scroll_uv[0] = v;
                                        } else if scroll_block[s] == "vscroll" {
                                            layer.scroll_uv[1] = v;
                                        }
                                    }
                                    s += 3;
                                } else {
                                    s += 1;
                                }
                            }
                            k = next_k;
                            continue;
                        }
                    }
                    k += 1;
                }
                j = next_j;
            }
            "procedure" | "depthfunc" | "alphafunc" | "tcgen" | "texcoordgen" | "texgen" => {
                if block.get(j + 1).map(String::as_str) == Some("=") {
                    j += 3;
                } else {
                    j += 2;
                }
            }
            _ => return Err("unsupported Layer directive"),
        }
    }
    Ok(layer)
}

pub fn draw_ui_quad(
    gl: &mut impl UiQuadGl,
    texture: (u32, i32, i32),
    extra_textures: &[(u32, i32, i32)],
    eff_size: (i32, i32),
    exact_layer_uv: bool,
    state: &ParsedUiEffector,
    quad: &QueuedUiQuad,
    time_secs: f32,
) -> Result<(), &'static str> {
    let base_layer = ParsedUiLayer {
        texture_name: state.texture_name.clone(),
        blend_enabled: state.blend_enabled,
        blend_src: state.blend_src,
        blend_dst: state.blend_dst,
        no_depth_test: state.no_depth_test,
        clamp_tex_coords: state.clamp_tex_coords,
        rgb_from_client: state.rgb_from_client,
        alpha_from_client: state.alpha_from_client,
        fixed_rgb: state.fixed_rgb,
        fixed_alpha: state.fixed_alpha,
        scroll_uv: state.scroll_uv,
        sequence: state.sequence.clone(),
    };
    draw_ui_layer(gl, texture, eff_size, exact_layer_uv, state.cull_mode, &base_layer, quad, time_secs)?;
    for (layer, &layer_tex) in state.extra_layers.iter().zip(extra_textures.iter()) {
        if layer_tex.0 != 0 {
            draw_ui_layer(gl, layer_tex, eff_size, exact_layer_uv, state.cull_mode, layer, quad, time_secs)?;
        }
    }
    Ok(())
}

fn draw_ui_layer(
    gl: &mut impl UiQuadGl,
    texture: (u32, i32, i32),
    eff_size: (i32, i32),
    exact_layer_uv: bool,
    cull_mode: i32,
    layer: &ParsedUiLayer,
    quad: &QueuedUiQuad,
    time_secs: f32,
) -> Result<(), &'static str> {
    let (tex_id, lw, lh) = texture;
    if tex_id == 0 {
        return Err("null UI effector texture");
    }
    gl.blend(layer.blend_enabled);
    if layer.blend_enabled {
        gl.blend_func(layer.blend_src, layer.blend_dst);
    }
    gl.depth_test(!layer.no_depth_test);
    gl.cull_face(cull_mode != 2);
    gl.texture_2d(true);
    gl.bind_texture_2d(tex_id);
    gl.clamp_tex_coords(layer.clamp_tex_coords);
    let rgb = if layer.rgb_from_client {
        [quad.rgba[0], quad.rgba[1], quad.rgba[2]]
    } else {
        layer.fixed_rgb.unwrap_or([255, 255, 255])
    };
    let alpha = if layer.alpha_from_client {
        quad.rgba[3]
    } else {
        layer.fixed_alpha.unwrap_or(255)
    };
    gl.color_rgba([rgb[0], rgb[1], rgb[2], alpha]);
    let [x, y, w, h] = quad.dst_rect;
    let du = layer.scroll_uv[0] * time_secs;
    let dv = layer.scroll_uv[1] * time_secs;
    let (su, sv) = if !exact_layer_uv && lw > 0 && lh > 0 && eff_size.0 > 0 && eff_size.1 > 0 {
        (eff_size.0 as f32 / lw as f32, eff_size.1 as f32 / lh as f32)
    } else {
        (1.0, 1.0)
    };
    let [u0, v0, u1, v1] = [
        quad.uv_rect[0] * su + du,
        quad.uv_rect[1] * sv + dv,
        quad.uv_rect[2] * su + du,
        quad.uv_rect[3] * sv + dv,
    ];
    let right = x.wrapping_add(w);
    let bottom = y.wrapping_add(h);
    gl.begin(7);
    for (s, t, vx, vy) in [
        (u0, v0, x, y),
        (u1, v0, right, y),
        (u1, v1, right, bottom),
        (u0, v1, x, bottom),
    ] {
        gl.tex_coord_f32(s, t);
        gl.vertex_i32(vx, vy);
    }
    gl.end();
    Ok(())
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
        impl crate::rendogl_abi::quad::QuadGl for Mock {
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

    #[test]
    fn parses_general_ui_effectors_and_whiteimage() {
        let script = b"
            .Effector 'White' (
                Params ( Cull = TwoSided NoMipmaps Sort = Opaque )
                Layer '0' ( Map = $whiteimage Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA'
                    RgbGen = FromClient AlphaGen = FromClient NoDepthTest )
            )
            .Effector 'Target' (
                Params ( Cull = TwoSided NoMipmaps Sort = Opaque )
                Layer '0' ( Map = Interface/Target Blend 'ONE ONE' AlphaGen = FromClient NoDepthTest )
            )
        ";
        let mut index = EffectorScriptIndex::default();
        index.add_script_bytes(script).unwrap();
        let white = parse_ui_effector_body(index.get("white").unwrap()).unwrap();
        assert_eq!(white.cull_mode, 2);
        assert!(white.no_mipmaps);
        assert_eq!(white.sort_order, 3);
        assert_eq!(white.texture_name, None);
        assert!(white.blend_enabled);
        assert_eq!((white.blend_src, white.blend_dst), (0x0302, 0x0303));
        assert!(white.no_depth_test);

        let target = parse_ui_effector_body(index.get("TARGET").unwrap()).unwrap();
        assert_eq!(target.texture_name.as_deref(), Some(&b"interface/target"[..]));
        assert_eq!((target.blend_src, target.blend_dst), (1, 1));
    }

    #[test]
    fn parses_fixed_gen_with_equals_and_parens() {
        let script = b".Effector 'CTF_redflag' (
            Params ( Cull = TwoSided NoSpots )
            Layer '0' ( Map = $whiteimage RGBGen 'Fixed' (1 0 0) AlphaGen 'Fixed' = 1 )
            Layer '1' ( Map = env/chrome TexGen = SphereMapEnvironment
                Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' AlphaGen 'Fixed' (0.2) )
        )";
        let mut index = EffectorScriptIndex::default();
        index.add_script_bytes(script).unwrap();
        let effector = parse_ui_effector_body(index.get("ctf_redflag").unwrap()).unwrap();
        assert_eq!(effector.cull_mode, 2);
        assert_eq!(effector.texture_name, None);
        assert_eq!(effector.fixed_rgb, Some([255, 0, 0]));
        assert_eq!(effector.fixed_alpha, Some(255));
        assert_eq!(effector.extra_layers.len(), 1);
        assert_eq!(effector.extra_layers[0].fixed_alpha, Some(51));
    }

    #[test]
    fn parses_sun_effector_with_flare_reference() {
        let script = b".Effector 'SunN02' (
            Params ( Sort = 7 )
            CurFlare = SunFlare02
            ClientEffect 'PolyBlend' ( Scale = -4 Orients (0) )
            Layer '0' ( Map = PLANETS/SUN02 Blend 'ONE ONE'
                RgbGen 'Fixed' (0.8 0.5 0.5 1) )
        )";
        let mut index = EffectorScriptIndex::default();
        index.add_script_bytes(script).unwrap();
        let effector = parse_ui_effector_body(index.get("sunn02").unwrap()).unwrap();
        assert_eq!(effector.cur_flare.as_deref(), Some("sunflare02"));
        assert_eq!(effector.texture_name.as_deref(), Some(&b"planets/sun02"[..]));
        assert_eq!(effector.client_effects.len(), 1);
        assert_eq!((effector.blend_src, effector.blend_dst), (1, 1));
    }

    #[test]
    fn ui_quad_queue_mutates_negative_src_and_respects_sort_flag() {
        let mut queue = UiQuadQueue::default();
        let mut src = [32, 16, -1, -1];
        queue.push_effect_quad(1, 0x200, 128, 64, [10, 20, 32, 16], &mut src, [1.0; 4], 0.0, 0.0).unwrap();
        assert_eq!(src, [32, 16, 128, 64]);
        let mut fallback_src = [0, 0, -1, -1];
        queue.push_effect_quad(2, 0x100, 0, 0, [0, 0, 64, 64], &mut fallback_src, [1.0; 4], 0.0, 0.0).unwrap();
        assert_eq!(fallback_src, [0, 0, 64, 64]);

        let ordered = queue.drain(0);
        assert_eq!(ordered.len(), 2);
        assert_eq!(ordered[0].effector_index, 1);
        assert_eq!(ordered[0].uv_rect, [0.25, 0.25, 1.25, 1.25]);
        assert_eq!(ordered[1].effector_index, 2);
        assert!(queue.is_empty());

        let mut src_a = [0, 0, 10, 10];
        let mut src_b = [0, 0, 10, 10];
        queue.push_effect_quad(1, 0x300, 100, 100, [0; 4], &mut src_a, [1.0; 4], 0.0, 0.0).unwrap();
        queue.push_effect_quad(2, 0x100, 100, 100, [0; 4], &mut src_b, [1.0; 4], 0.0, 0.0).unwrap();
        let sorted = queue.drain(1);
        assert_eq!(sorted[0].effector_index, 2);
        assert_eq!(sorted[1].effector_index, 1);
    }

    #[test]
    fn shipped_effectors_directory_when_supplied() {
        let Ok(path) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return };
        let index = EffectorScriptIndex::scan_directory(std::path::Path::new(&path)).unwrap();
        let cursor = parse_ui_effector_body(index.get("Cursor").unwrap()).unwrap();
        assert_eq!(cursor.texture_name.as_deref(), Some(&b"interface/stiface"[..]));
        let white = parse_ui_effector_body(index.get("White").unwrap()).unwrap();
        assert_eq!(white.texture_name, None);
        let font = parse_ui_effector_body(index.get("Font_medium").unwrap()).unwrap();
        assert_eq!(font.texture_name.as_deref(), Some(&b"interface/font_menu"[..]));
        let console_bg = parse_ui_effector_body(index.get("ConsoleBackground").unwrap()).unwrap();
        assert_eq!(console_bg.texture_name.as_deref(), Some(&b"t99/sky50_dn"[..]));
    }

    #[test]
    fn ui_effector_retains_and_applies_clamp_tex_coords() {
        let script = b".Effector 'WakeMark' ( Params ( ) Layer '0' ( map = S/splash ClampTexCoords blend 'ONE ONE' ) Layer '1' ( map = S/splash ClampTexCoords blend 'ONE ONE' ) )";
        let mut index = EffectorScriptIndex::default();
        index.add_script_bytes(script).unwrap();
        let parsed = parse_ui_effector_body(index.get("WakeMark").unwrap()).unwrap();
        assert!(parsed.clamp_tex_coords);
        assert_eq!(parsed.extra_layers.len(), 1);
        assert!(parsed.extra_layers[0].clamp_tex_coords);

        #[derive(Default)]
        struct ClampRecorder {
            clamped_calls: Vec<bool>,
        }
        impl UiQuadGl for ClampRecorder {
            fn blend(&mut self, _: bool) {}
            fn blend_func(&mut self, _: u32, _: u32) {}
            fn depth_test(&mut self, _: bool) {}
            fn cull_face(&mut self, _: bool) {}
            fn texture_2d(&mut self, _: bool) {}
            fn bind_texture_2d(&mut self, _: u32) {}
            fn clamp_tex_coords(&mut self, clamped: bool) {
                self.clamped_calls.push(clamped);
            }
            fn color_rgba(&mut self, _: [u8; 4]) {}
            fn begin(&mut self, _: u32) {}
            fn tex_coord_f32(&mut self, _: f32, _: f32) {}
            fn vertex_i32(&mut self, _: i32, _: i32) {}
            fn end(&mut self) {}
        }

        let mut gl = ClampRecorder::default();
        let quad = QueuedUiQuad {
            effector_index: 0,
            render_sort_key: 0,
            dst_rect: [0, 0, 16, 16],
            uv_rect: [0.0, 0.0, 1.0, 1.0],
            rgba: [255, 255, 255, 255],
        };
        draw_ui_quad(&mut gl, (1, 16, 16), &[(2, 16, 16)], (16, 16), true, &parsed, &quad, 0.0).unwrap();
        assert_eq!(gl.clamped_calls, vec![true, true]);
    }
}
    #[test]
    fn parses_flashgun_client_effect_without_claiming_execution() {
        let script = b".Effector 'FlashGun' ( Params ( Sort = Additive Nomipmaps Cull = TwoSided ) ClientEffect 'PolyBlend' ( Scale = 5 Orients ( 0 ) ) Layer '0' ( Map = equ/Pistol_shot2 Blend 'ONE ONE' ) )";
        let mut index = EffectorScriptIndex::default();
        index.add_script_bytes(script).unwrap();
        let effect = parse_ui_effector_body(index.get("FlashGun").unwrap()).unwrap();
        assert_eq!(effect.client_effects.len(), 1);
        assert_eq!(effect.client_effects[0].name, "polyblend");
        assert_eq!(effect.texture_name.as_deref(), Some(&b"equ/pistol_shot2"[..]));
        assert_eq!((effect.blend_src, effect.blend_dst), (1, 1));
        assert!(parse_ui_effector_body(&["clienteffect".into(), "polyblend".into(), "(".into()]).is_err());
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../NMG/HTT/Data/Effectors/EQU.ses");
        if path.is_file() {
            let mut shipped = EffectorScriptIndex::default();
            shipped.add_script_bytes(&std::fs::read(path).unwrap()).unwrap();
            let actual = parse_ui_effector_body(shipped.get("FlashGun").unwrap()).unwrap();
            assert_eq!(actual.client_effects[0].name, "polyblend");
            assert_eq!((actual.blend_src, actual.blend_dst), (1, 1));
        }
    }

    #[test]
    fn parses_rocket_material_without_executing_it() {
        let mut index = EffectorScriptIndex::default();
        index.add_script_bytes(b".Effector 'Rocket' ( Params ( Sort = Opaque Cull = Back Nomipmaps Material = RocketFly ) Layer '0' ( Map = equ/rocketlauncher_rocket RgbGen = Identity ) )").unwrap();
        let effect = parse_ui_effector_body(index.get("Rocket").unwrap()).unwrap();
        assert_eq!(effect.material.as_deref(), Some("rocketfly"));
        assert_eq!(effect.texture_name.as_deref(), Some(&b"equ/rocketlauncher_rocket"[..]));
        assert!(parse_ui_effector_body(&["params".into(), "(".into(), "material".into(), "=".into(), ")".into()]).is_err());
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../NMG/HTT/Data/Effectors/EQU.ses");
        if path.is_file() {
            let mut shipped = EffectorScriptIndex::default();
            shipped.add_script_bytes(&std::fs::read(path).unwrap()).unwrap();
            assert_eq!(parse_ui_effector_body(shipped.get("Rocket").unwrap()).unwrap().material.as_deref(), Some("rocketfly"));
        }
    }
