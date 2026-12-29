//! Effector orient tables, poly-blend/sprite specs, sun flares, and tree specs.

use super::shader_effects::find_matching_paren;
use super::*;


/// Orientation basis from `Orients.ses`, matching `RendOGL.dll` `OGLSpriteOrientBasis` (`0x34` bytes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrientBasis {
    pub offset: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub billboard: bool,
}

impl Default for OrientBasis {
    fn default() -> Self {
        Self { offset: [0.0; 3], right: [0.0; 3], up: [0.0; 3], billboard: true }
    }
}

/// Parse the `Orients` system effector (`ORIENTS.ses`) into an indexable table.
pub fn parse_orient_table(tokens: &[String]) -> Vec<OrientBasis> {
    let mut table = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == "orient" {
            let open = if tokens.get(i + 1).map(String::as_str) == Some("(") { i + 1 } else { i + 2 };
            let Some(end) = find_matching_paren(tokens, open) else { break; };
            let idx = if open == i + 2 {
                tokens[i + 1].parse::<usize>().unwrap_or(table.len())
            } else {
                table.len()
            };
            let body = &tokens[open + 1..end];
            let mut basis = OrientBasis::default();
            let mut j = 0;
            while j < body.len() {
                if matches!(body[j].as_str(), "x" | "y" | "origin")
                    && body.get(j + 1).map(String::as_str) == Some("(")
                    && let Some(v_end) = find_matching_paren(body, j + 1)
                {
                    let vals: Vec<f32> = body[j + 2..v_end].iter().filter_map(|s| s.parse().ok()).collect();
                    if vals.len() >= 3 {
                        match body[j].as_str() {
                            "x" => {
                                let len = (vals[0] * vals[0] + vals[1] * vals[1] + vals[2] * vals[2]).sqrt();
                                if len > 1e-6 {
                                    basis.right = [vals[0] / len, vals[1] / len, vals[2] / len];
                                    basis.billboard = false;
                                }
                            }
                            "y" => {
                                let len = (vals[0] * vals[0] + vals[1] * vals[1] + vals[2] * vals[2]).sqrt();
                                if len > 1e-6 {
                                    basis.up = [vals[0] / len, vals[1] / len, vals[2] / len];
                                }
                            }
                            "origin" => basis.offset = [vals[0], vals[1], vals[2]],
                            _ => {}
                        }
                    }
                    j = v_end + 1;
                } else {
                    j += 1;
                }
            }
            if table.len() <= idx {
                table.resize(idx + 1, OrientBasis::default());
            }
            table[idx] = basis;
            i = end + 1;
        } else {
            i += 1;
        }
    }
    if table.is_empty() {
        table.push(OrientBasis::default());
    }
    table
}

/// Parsed `ClientEffect 'PolyBlend'` or `ClientEffect 'AnimPolyBlend'` specification.
#[derive(Clone, Debug, PartialEq)]
pub struct PolyBlendSpec {
    pub is_anim: bool,
    pub sort_order: i32,
    pub width: f32,
    pub height: f32,
    pub is_beam: bool,
    pub orients: Vec<OrientBasis>,
    pub frames: Vec<Vec<u8>>,
    pub frame_seconds: f32,
    pub loop_anim: bool,
    pub blend_src: u32,
    pub blend_dst: u32,
    pub tint: [f32; 4],
    pub no_depth_test: bool,
    pub rgb_decay: Option<(f32, f32, f32)>,
    pub alpha_decay: Option<(f32, f32, f32)>,
    pub cur_flare: Option<String>,
}

/// Parse `ClientEffect 'PolyBlend'` / `'AnimPolyBlend'` effectors (`BurnSpriteN01`,
/// `Planet.ses`, `BlendPolys.ses`, `BlendAnims.ses`, etc.).
pub fn parse_poly_blend_spec(tokens: &[String], orient_table: &[OrientBasis]) -> Option<PolyBlendSpec> {
    parse_poly_blend_spec_inner(tokens, orient_table, true)
}

/// Like `parse_poly_blend_spec`, but accepts effectors without a `ClientEffect` block
/// (e.g. `Blood.ses`: `polyBloodExplode1..5`, `polyOilExplode1..5`, `BloodMark0..3`,
/// `OilMark0..3`, `markBloodFlow0`, `ScreenBlood0`, `BloodTrail0..1`).
pub fn parse_effector_sprite_spec(tokens: &[String], orient_table: &[OrientBasis]) -> Option<PolyBlendSpec> {
    parse_poly_blend_spec_inner(tokens, orient_table, false)
}

fn parse_poly_blend_spec_inner(
    tokens: &[String],
    orient_table: &[OrientBasis],
    require_client_effect: bool,
) -> Option<PolyBlendSpec> {
    let mut i = 0;
    let mut is_anim = false;
    let mut explicit_sort: Option<i32> = None;
    let mut saw_ce = false;
    let mut width = 10.0f32;
    let mut height = 10.0f32;
    let mut is_beam = false;
    let mut orients = Vec::new();
    let mut rgb_decay = None;
    let mut alpha_decay = None;
    let mut cur_flare = None;

    let mut frames = Vec::new();
    let mut frame_seconds = 0.1f32;
    let mut loop_anim = true;
    let mut has_blend = false;
    let mut depth_write = false;
    let mut blend_src = 0x0302u32; // GL_SRC_ALPHA
    let mut blend_dst = 0x0303u32; // GL_ONE_MINUS_SRC_ALPHA
    let mut tint = [1.0f32; 4];
    let mut no_depth_test = false;
    let mut saw_layer = false;

    while i < tokens.len() {
        match tokens[i].as_str() {
            "shinemap" => {
                let end = find_matching_paren(tokens, i + 1)?;
                i = end + 1;
            }
            "params" => {
                let end = find_matching_paren(tokens, i + 1)?;
                let body = &tokens[i + 2..end];
                let mut j = 0;
                while j < body.len() {
                    if body[j] == "sort" && body.get(j + 1).map(String::as_str) == Some("=") {
                        if let Some(val) = body.get(j + 2).map(String::as_str) {
                            explicit_sort = match val {
                                "portal" => Some(1),
                                "sky" => Some(2),
                                "opaque" => Some(3),
                                "decal" => Some(4),
                                "seethrough" => Some(5),
                                "banner" => Some(6),
                                "underwater" => Some(7),
                                "water" => Some(8),
                                "additive" => Some(9),
                                "fogonly" => Some(12),
                                "nearest" => Some(15),
                                // RendOGL 0x2003ab10: numeric Sort adds SORT_BANNER (6), valid in 1..=15.
                                _ => val
                                    .parse::<i32>()
                                    .ok()
                                    .and_then(|n| (n >= 0).then_some(n + 6))
                                    .filter(|&n| (1..=15).contains(&n)),
                            };
                        }
                        j += 3;
                    } else if body.get(j + 1).map(String::as_str) == Some("(")
                        && let Some(sub_end) = find_matching_paren(body, j + 1)
                    {
                        j = sub_end + 1;
                    } else {
                        j += 1;
                    }
                }
                i = end + 1;
            }
            "curflare" => {
                if tokens.get(i + 1).map(String::as_str) == Some("=") {
                    cur_flare = tokens.get(i + 2).cloned();
                    i += 3;
                } else {
                    i += 1;
                }
            }
            "clienteffect" => {
                let kind = tokens.get(i + 1)?.as_str();
                if kind == "polyblend" {
                    is_anim = false;
                } else if kind == "animpolyblend" {
                    is_anim = true;
                } else {
                    return None;
                }
                saw_ce = true;
                let end = find_matching_paren(tokens, i + 2)?;
                let body = &tokens[i + 3..end];
                let mut j = 0;
                while j < body.len() {
                    match body[j].as_str() {
                        "scale" if body.get(j + 1).map(String::as_str) == Some("=") => {
                            let v: f32 = body.get(j + 2)?.parse().ok()?;
                            width = v;
                            height = v;
                            j += 3;
                        }
                        "scalx" if body.get(j + 1).map(String::as_str) == Some("=") => {
                            width = body.get(j + 2)?.parse().ok()?;
                            j += 3;
                        }
                        "scaly" if body.get(j + 1).map(String::as_str) == Some("=") => {
                            height = body.get(j + 2)?.parse().ok()?;
                            j += 3;
                        }
                        "type" if body.get(j + 1).map(String::as_str) == Some("=") => {
                            if body.get(j + 2)?.as_str() == "beam" {
                                is_beam = true;
                            }
                            j += 3;
                        }
                        "orients" => {
                            let o_end = find_matching_paren(body, j + 1)?;
                            for tok in &body[j + 2..o_end] {
                                if let Ok(idx) = tok.parse::<usize>() {
                                    orients.push(orient_table.get(idx).copied().unwrap_or_default());
                                }
                            }
                            j = o_end + 1;
                        }
                        "rgbstyle" | "alphastyle" if body.get(j + 1).map(String::as_str) == Some("decay") => {
                            let d_end = find_matching_paren(body, j + 2)?;
                            let vals: Vec<f32> = body[j + 3..d_end].iter().filter_map(|s| s.parse().ok()).collect();
                            if vals.len() >= 3 {
                                if body[j] == "rgbstyle" {
                                    rgb_decay = Some((vals[0], vals[1], vals[2]));
                                } else {
                                    alpha_decay = Some((vals[0], vals[1], vals[2]));
                                }
                            }
                            j = d_end + 1;
                        }
                        "trace" => j += 1,
                        _ => j += 1,
                    }
                }
                i = end + 1;
            }
            "layer" if !saw_layer => {
                saw_layer = true;
                let open = if tokens.get(i + 1).map(String::as_str) == Some("(") { i + 1 } else { i + 2 };
                let end = find_matching_paren(tokens, open)?;
                let body = &tokens[open + 1..end];
                let mut j = 0;
                while j < body.len() {
                    match body[j].as_str() {
                        "map" if body.get(j + 1).map(String::as_str) == Some("=") => {
                            if let Some(name) = normalize_archive_texture_name(body.get(j + 2)?.as_bytes()) {
                                frames = vec![name];
                            }
                            j += 3;
                        }
                        "sequence" => {
                            let seq_end = find_matching_paren(body, j + 1)?;
                            let seq_body = &body[j + 2..seq_end];
                            let mut has_loop = false;
                            let mut k = 0;
                            while k < seq_body.len() {
                                if seq_body[k] == "maps" && seq_body.get(k + 1).map(String::as_str) == Some("=") {
                                    frames = expand_sequence_pattern(seq_body.get(k + 2)?)?;
                                    k += 3;
                                } else if seq_body[k] == "time" && seq_body.get(k + 1).map(String::as_str) == Some("=") {
                                    frame_seconds = seq_body.get(k + 2)?.parse().ok()?;
                                    k += 3;
                                } else if seq_body[k] == "loop" {
                                    has_loop = true;
                                    k += 1;
                                } else {
                                    k += 1;
                                }
                            }
                            loop_anim = has_loop;
                            j = seq_end + 1;
                        }
                        "blend" => {
                            let b = body.get(j + 1)?;
                            let parts: Vec<&str> = b.split_whitespace().collect();
                            match parts.as_slice() {
                                ["one", "one"] => { blend_src = 1; blend_dst = 1; has_blend = true; }
                                ["src_alpha", "one"] => { blend_src = 0x0302; blend_dst = 1; has_blend = true; }
                                ["src_alpha", "one_minus_src_alpha"] => { blend_src = 0x0302; blend_dst = 0x0303; has_blend = true; }
                                ["one", "zero"] => { blend_src = 1; blend_dst = 0; has_blend = false; }
                                _ => { has_blend = true; }
                            }
                            j += 2;
                        }
                        "rgbgen" if body.get(j + 1).map(String::as_str) == Some("fixed") => {
                            let c_end = find_matching_paren(body, j + 2)?;
                            let vals: Vec<f32> = body[j + 3..c_end].iter().filter_map(|s| s.parse().ok()).collect();
                            if vals.len() >= 3 {
                                tint = [vals[0], vals[1], vals[2], vals.get(3).copied().unwrap_or(1.0)];
                            }
                            j = c_end + 1;
                        }
                        "alphagen" if body.get(j + 1).map(String::as_str) == Some("fixed") => {
                            if body.get(j + 2).map(String::as_str) == Some("(") {
                                let a_end = find_matching_paren(body, j + 2)?;
                                if let Some(a) = body[j + 3..a_end].first().and_then(|s| s.parse::<f32>().ok()) {
                                    tint[3] = a;
                                }
                                j = a_end + 1;
                            } else {
                                j += 1;
                            }
                        }
                        "nodepthtest" => {
                            no_depth_test = true;
                            j += 1;
                        }
                        "depthmask" => {
                            if let Some(v) = body.get(j + 1) {
                                if v == "=" {
                                    if let Some(val) = body.get(j + 2) {
                                        depth_write = matches!(val.as_str(), "1" | "on" | "true");
                                    }
                                    j += 3;
                                } else if matches!(v.as_str(), "0" | "1" | "off" | "on" | "false" | "true") {
                                    depth_write = matches!(v.as_str(), "1" | "on" | "true");
                                    j += 2;
                                } else {
                                    depth_write = true;
                                    j += 1;
                                }
                            } else {
                                depth_write = true;
                                j += 1;
                            }
                        }
                        _ => {
                            if body.get(j + 1).map(String::as_str) == Some("(")
                                && let Some(sub_end) = find_matching_paren(body, j + 1)
                            {
                                j = sub_end + 1;
                            } else if body.get(j + 1).map(String::as_str) == Some("=") {
                                j += 3;
                            } else {
                                j += 1;
                            }
                        }
                    }
                }
                i = end + 1;
            }
            _ => {
                if tokens.get(i + 1).map(String::as_str) == Some("(")
                    && let Some(end) = find_matching_paren(tokens, i + 1)
                {
                    i = end + 1;
                } else {
                    i += 1;
                }
            }
        }
    }

    if (require_client_effect && !saw_ce) || frames.is_empty() {
        return None;
    }
    if orients.is_empty() {
        orients.push(OrientBasis::default());
    }
    // RendOGL FinalizeEffectorRenderLayers (0x200371c0): opaque=3, blended+depth_write=5, blended=6.
    let sort_order = explicit_sort.unwrap_or_else(|| {
        if !has_blend || (blend_src == 1 && blend_dst == 0) {
            3
        } else if depth_write {
            5
        } else {
            6
        }
    });
    Some(PolyBlendSpec {
        is_anim,
        sort_order,
        width,
        height,
        is_beam,
        orients,
        frames,
        frame_seconds,
        loop_anim,
        blend_src,
        blend_dst,
        tint,
        no_depth_test,
        rgb_decay,
        alpha_decay,
        cur_flare,
    })
}

/// One element of a `SunFlares` lens-flare chain (`RendOGL.dll` `OGLSystemFlareEntry`).
#[derive(Clone, Debug, PartialEq)]
pub struct SunFlareEntry {
    pub texture: Vec<u8>,
    pub location: f32,
    pub scale: f32,
    pub color: [f32; 4],
}

/// Named `SunFlares` configuration (`RendOGL.dll` `OGLSystemFlare`, e.g. `SunFlare01`).
#[derive(Clone, Debug, PartialEq)]
pub struct SunFlareSpec {
    pub name: String,
    pub entries: Vec<SunFlareEntry>,
}

/// Parse named color expressions like `Yellow*0.1`, `Red*0.25`, or space-separated floats.
pub fn parse_named_or_numeric_color(expr: &str) -> Option<[f32; 4]> {
    let trimmed = expr.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (base_part, scale) = if let Some((lhs, rhs)) = trimmed.split_once('*') {
        let s = rhs.trim().parse::<f32>().ok()?;
        (lhs.trim(), s)
    } else {
        (trimmed, 1.0)
    };
    let named = match base_part.to_ascii_lowercase().as_str() {
        "white" => Some([1.0, 1.0, 1.0, 1.0]),
        "black" => Some([0.0, 0.0, 0.0, 1.0]),
        "red" => Some([1.0, 0.0, 0.0, 1.0]),
        "green" => Some([0.0, 1.0, 0.0, 1.0]),
        "blue" => Some([0.0, 0.0, 1.0, 1.0]),
        "yellow" => Some([1.0, 1.0, 0.0, 1.0]),
        "cyan" => Some([0.0, 1.0, 1.0, 1.0]),
        "magenta" | "purple" => Some([1.0, 0.0, 1.0, 1.0]),
        "orange" => Some([1.0, 0.5, 0.0, 1.0]),
        _ => None,
    };
    if let Some([r, g, b, a]) = named {
        return Some([r * scale, g * scale, b * scale, a]);
    }
    let nums: Vec<f32> = trimmed
        .split_whitespace()
        .filter_map(|t| t.parse::<f32>().ok())
        .collect();
    if nums.len() >= 3 {
        Some([nums[0], nums[1], nums[2], nums.get(3).copied().unwrap_or(1.0)])
    } else {
        None
    }
}

/// Parse `SunFlares '<name>' ( Flare ( ... ) ... )` definitions from `Vicont/Planet.ses`.
pub fn parse_sun_flares(tokens: &[String]) -> Vec<SunFlareSpec> {
    let mut specs = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == "sunflares" {
            let Some(name) = tokens.get(i + 1).cloned() else { break; };
            let Some(open) = (if tokens.get(i + 2).map(String::as_str) == Some("(") { Some(i + 2) } else { None }) else {
                i += 1;
                continue;
            };
            let Some(end) = find_matching_paren(tokens, open) else { break; };
            let body = &tokens[open + 1..end];
            let mut entries = Vec::new();
            let mut j = 0;
            while j < body.len() {
                if body[j] == "flare" && body.get(j + 1).map(String::as_str) == Some("(")
                    && let Some(f_end) = find_matching_paren(body, j + 1)
                {
                    let f_body = &body[j + 2..f_end];
                    let mut texture: Option<Vec<u8>> = None;
                    let mut location = 0.0f32;
                    let mut scale = 0.1f32;
                    let mut color = [1.0f32; 4];
                    let mut k = 0;
                    while k < f_body.len() {
                        match f_body[k].as_str() {
                            "name" if f_body.get(k + 1).map(String::as_str) == Some("=") => {
                                texture = f_body.get(k + 2).and_then(|s| normalize_archive_texture_name(s.as_bytes()));
                                k += 3;
                            }
                            "location" if f_body.get(k + 1).map(String::as_str) == Some("=") => {
                                if let Some(v) = f_body.get(k + 2).and_then(|s| s.parse::<f32>().ok()) {
                                    location = v;
                                }
                                k += 3;
                            }
                            "scale" if f_body.get(k + 1).map(String::as_str) == Some("=") => {
                                if let Some(v) = f_body.get(k + 2).and_then(|s| s.parse::<f32>().ok()) {
                                    scale = v;
                                }
                                k += 3;
                            }
                            "color" if f_body.get(k + 1).map(String::as_str) == Some("=") => {
                                if let Some(expr) = f_body.get(k + 2)
                                    && let Some(c) = parse_named_or_numeric_color(expr)
                                {
                                    color = c;
                                }
                                k += 3;
                            }
                            _ => k += 1,
                        }
                    }
                    if let Some(tex) = texture {
                        entries.push(SunFlareEntry { texture: tex, location, scale, color });
                    }
                    j = f_end + 1;
                } else {
                    j += 1;
                }
            }
            if !entries.is_empty() {
                specs.push(SunFlareSpec { name, entries });
            }
            i = end + 1;
        } else {
            i += 1;
        }
    }
    specs
}

/// Parsed `ClientEffect 'Tree'` specification (`Landa/Tree.ses`, `Vicont/Nature.ses`).
#[derive(Clone, Debug, PartialEq)]
pub struct TreeSpec {
    pub bark_texture: Option<Vec<u8>>,
    pub leaf_texture: Option<Vec<u8>>,
    pub leaf_size: [f32; 2],
    pub spread: [f32; 2],
    pub twist: [f32; 2],
    pub balance: [f32; 2],
    pub depth: [f32; 2],
    pub tree_depth: [f32; 2],
    pub scale: [f32; 2],
    pub branch_size: [f32; 2],
    pub fullness: [f32; 2],
    pub character: [f32; 2],
}

fn read_range_pair(body: &[String], j: &mut usize) -> Option<[f32; 2]> {
    let end = find_matching_paren(body, *j + 1)?;
    let vals: Vec<f32> = body[*j + 2..end].iter().filter_map(|s| s.parse().ok()).collect();
    *j = end + 1;
    let a = *vals.first()?;
    let b = vals.get(1).copied().unwrap_or(a);
    Some([a, b])
}

/// Parse `ClientEffect 'Tree'` effectors and resolve `EfBark` / `EfLeaves` textures.
pub fn parse_tree_spec(
    tokens: &[String],
    scripts: &crate::renderer::formats::effector::EffectorScriptIndex,
) -> Option<TreeSpec> {
    let ce_idx = tokens.iter().position(|t| t == "clienteffect")?;
    if tokens.get(ce_idx + 1).map(String::as_str) != Some("tree") {
        return None;
    }
    let end = find_matching_paren(tokens, ce_idx + 2)?;
    let body = &tokens[ce_idx + 3..end];
    let mut bark_ef: Option<String> = None;
    let mut leaf_ef: Option<String> = None;
    let mut spec = TreeSpec {
        bark_texture: None,
        leaf_texture: None,
        leaf_size: [2.0, 2.0],
        spread: [0.5, 0.5],
        twist: [45.0, 90.0],
        balance: [0.5, 0.5],
        depth: [0.2, 0.2],
        tree_depth: [10.0, 20.0],
        scale: [40.0, 40.0],
        branch_size: [0.1, 0.1],
        fullness: [0.5, 0.5],
        character: [4.0, 10.0],
    };
    let mut j = 0;
    while j < body.len() {
        match body[j].as_str() {
            "efbark" if body.get(j + 1).map(String::as_str) == Some("=") => {
                bark_ef = body.get(j + 2).cloned();
                j += 3;
            }
            "efleaves" if body.get(j + 1).map(String::as_str) == Some("=") => {
                leaf_ef = body.get(j + 2).cloned();
                j += 3;
            }
            "leafsize" => { if let Some(v) = read_range_pair(body, &mut j) { spec.leaf_size = v; } else { j += 1; } }
            "spread" => { if let Some(v) = read_range_pair(body, &mut j) { spec.spread = v; } else { j += 1; } }
            "twist" => { if let Some(v) = read_range_pair(body, &mut j) { spec.twist = v; } else { j += 1; } }
            "balance" => { if let Some(v) = read_range_pair(body, &mut j) { spec.balance = v; } else { j += 1; } }
            "depth" => { if let Some(v) = read_range_pair(body, &mut j) { spec.depth = v; } else { j += 1; } }
            "treedepth" => { if let Some(v) = read_range_pair(body, &mut j) { spec.tree_depth = v; } else { j += 1; } }
            "scale" => { if let Some(v) = read_range_pair(body, &mut j) { spec.scale = v; } else { j += 1; } }
            "branchsize" => { if let Some(v) = read_range_pair(body, &mut j) { spec.branch_size = v; } else { j += 1; } }
            "fullness" => { if let Some(v) = read_range_pair(body, &mut j) { spec.fullness = v; } else { j += 1; } }
            "character" => { if let Some(v) = read_range_pair(body, &mut j) { spec.character = v; } else { j += 1; } }
            _ => j += 1,
        }
    }
    let resolve_layer_map = |ef_name: Option<String>| -> Option<Vec<u8>> {
        let name = ef_name?;
        let ef_tokens = scripts.get(&name)?;
        ef_tokens
            .windows(3)
            .find(|w| w[0] == "map" && w[1] == "=")
            .and_then(|w| normalize_archive_texture_name(w[2].as_bytes()))
    };
    spec.bark_texture = resolve_layer_map(bark_ef);
    spec.leaf_texture = resolve_layer_map(leaf_ef);
    Some(spec)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::formats::effector::EffectorScriptIndex;

    fn parse_body(src: &str) -> PolyBlendSpec {
        let mut index = EffectorScriptIndex::default();
        index.add_script_bytes(src.as_bytes()).expect("parse effector script");
        let tokens = index.get("Test").expect("Test effector");
        parse_poly_blend_spec(tokens, &[OrientBasis::default()]).expect("poly blend spec")
    }

    #[test]
    fn poly_blend_sort_order_matches_rendogl_defaults_and_params() {
        let sonic = parse_body(
            r#".Effector 'Test' (
                Params ( Cull = None )
                ClientEffect 'AnimPolyBlend' ( Orients (0) Scale = 64 )
                Layer '0' ( Blend 'ONE ONE' Sequence ( Maps = gfx/scloud#1_8 Time = 0.05 Loop ) )
            )"#,
        );
        assert!(sonic.is_anim);
        assert_eq!(sonic.sort_order, 6);

        let additive = parse_body(
            r#".Effector 'Test' (
                Params ( Sort = Additive )
                ClientEffect 'PolyBlend' ( Scale = 10 )
                Layer '0' ( Map = gfx/foo Blend 'ONE ONE' )
            )"#,
        );
        assert_eq!(additive.sort_order, 9);

        let numeric = parse_body(
            r#".Effector 'Test' (
                Params ( Sort = 1 )
                ClientEffect 'PolyBlend' ( Scale = 10 )
                Layer '0' ( Map = gfx/foo Blend 'ONE ONE' )
            )"#,
        );
        assert_eq!(numeric.sort_order, 7);

        let opaque = parse_body(
            r#".Effector 'Test' (
                Params ( Cull = None )
                ClientEffect 'PolyBlend' ( Scale = 10 )
                Layer '0' ( Map = gfx/foo )
            )"#,
        );
        assert_eq!(opaque.sort_order, 3);

        let seethrough = parse_body(
            r#".Effector 'Test' (
                Params ( Cull = None )
                ClientEffect 'PolyBlend' ( Scale = 10 )
                Layer '0' ( Map = gfx/foo Blend 'SRC_ALPHA ONE_MINUS_SRC_ALPHA' DepthMask 1 )
            )"#,
        );
        assert_eq!(seethrough.sort_order, 5);
    }
}
