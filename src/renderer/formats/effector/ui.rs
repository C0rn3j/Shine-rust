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
                                // RendOGL 0x2003ab10: numeric Sort adds SORT_BANNER (6), valid in 1..=15.
                                _ => val.parse::<i32>().ok()
                                    .and_then(|n| (n >= 0).then_some(n + 6))
                                    .filter(|&n| (1..=15).contains(&n))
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

