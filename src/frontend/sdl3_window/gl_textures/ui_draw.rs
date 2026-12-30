//! Bitmap font loading, text measurement/rendering, and OG UI widget drawing.

use std::ffi::c_int;
use std::path::Path;
use crate::renderer::fire::DeskFire;
use crate::renderer::formats::font::{FontGlyph32, FontMetrics};
use crate::renderer::formats::resource::load_named_texture_source;
use super::super::ffi::*;
use super::super::settings::*;
use super::upload_rgba_texture;

pub(in crate::frontend::sdl3_window) fn load_bitmap_font_named(
    textures_dir: &Path,
    system_dir: &Path,
    tex_name: &[u8],
    ofs_name: &str,
) -> Option<BitmapFont> {
    let texture = upload_rgba_texture(textures_dir, tex_name, false)?;
    unsafe {
        glBindTexture(GL_TEXTURE_2D, texture.id);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
    }
    let ofs_bytes = std::fs::read(system_dir.join(ofs_name)).ok()?;
    let metrics = FontMetrics::parse(&ofs_bytes).ok()?;
    let glyphs = metrics
        .glyphs
        .iter()
        .map(|g| FontGlyph32 {
            x: i16::from_le_bytes([g[0], g[1]]),
            y: i16::from_le_bytes([g[2], g[3]]),
            width: i16::from_le_bytes([g[4], g[5]]),
            height: i16::from_le_bytes([g[6], g[7]]),
        })
        .collect();
    Some(BitmapFont { texture, glyphs })
}

pub(in crate::frontend::sdl3_window) fn resolve_font_effector_texture(
    data_dir: Option<&Path>,
    effector_name: &str,
    fallback_tex: &'static [u8],
) -> Vec<u8> {
    if let Some(dir) = data_dir {
        if let Ok(index) = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(dir) {
            if let Some(body) = index.get(effector_name) {
                if let Ok(parsed) = crate::renderer::formats::effector::parse_ui_effector_body(body) {
                    if let Some(tex) = parsed.texture_name {
                        return tex;
                    }
                }
            }
        }
    }
    fallback_tex.to_vec()
}

pub(in crate::frontend::sdl3_window) fn load_all_renderer_fonts(
    textures_dir: &Path,
    system_dir: &Path,
    effectors_dir: Option<&Path>,
) -> [Option<BitmapFont>; 4] {
    let slots = [
        ("Font_medium", b"interface/font_menu".as_slice(), "font_medium.ofs"),
        ("Font_large", b"interface/font_large".as_slice(), "font_large.ofs"),
        ("Font_menu", b"interface/stfont1".as_slice(), "font_menu.ofs"),
        ("Font_boldmenu", b"interface/stfont2".as_slice(), "font_boldmenu.ofs"),
    ];
    slots.map(|(eff_name, fallback_tex, ofs_name)| {
        let tex_name = resolve_font_effector_texture(effectors_dir, eff_name, fallback_tex);
        load_bitmap_font_named(textures_dir, system_dir, &tex_name, ofs_name)
    })
}

#[allow(dead_code)]
pub(in crate::frontend::sdl3_window) fn load_bitmap_font(textures_dir: &Path, system_dir: &Path) -> Option<BitmapFont> {
    load_bitmap_font_named(textures_dir, system_dir, b"interface/stfont1", "font_menu.ofs")
}

pub(in crate::frontend::sdl3_window) unsafe fn draw_tinted_textured_rect(
    tex: GlTexture,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
    color: [f32; 4],
) { unsafe {
    glEnable(GL_TEXTURE_2D);
    glBindTexture(GL_TEXTURE_2D, tex.id);
    glColor4f(color[0], color[1], color[2], color[3]);
    glBegin(GL_QUADS);
    glTexCoord2f(u0, v0);
    glVertex2f(x, y);
    glTexCoord2f(u1, v0);
    glVertex2f(x + w, y);
    glTexCoord2f(u1, v1);
    glVertex2f(x + w, y + h);
    glTexCoord2f(u0, v1);
    glVertex2f(x, y + h);
    glEnd();
    glDisable(GL_TEXTURE_2D);
}}

pub(in crate::frontend::sdl3_window) unsafe fn draw_textured_rect(tex: GlTexture, x: f32, y: f32, w: f32, h: f32, u0: f32, v0: f32, u1: f32, v1: f32, alpha: f32) { unsafe {
    draw_tinted_textured_rect(tex, x, y, w, h, u0, v0, u1, v1, [1.0, 1.0, 1.0, alpha]);
}}

pub(in crate::frontend::sdl3_window) unsafe fn draw_iface_hud_number(
    iface: GlTexture,
    x: f32,
    y: f32,
    text: &str,
    large: bool,
    right_align: bool,
    color: [f32; 4],
) { unsafe {
    // Subrects from Interface/iface (`ClientDrawFormattedLargeHudNumber` 0x10023580
    // and `ClientDrawFormattedSmallHudNumber` 0x100237c0).
    let glyph_rect = |b: u8| -> Option<(f32, f32, f32, f32)> {
        if large {
            match b {
                b'0' => Some((172.0, 30.0, 19.0, 16.0)),
                b'1'..=b'9' => Some((1.0 + f32::from(b - b'1') * 19.0, 30.0, 19.0, 16.0)),
                b'-' => Some((194.0, 30.0, 19.0, 16.0)),
                _ => None,
            }
        } else {
            match b {
                b'0' => Some((127.0, 46.0, 14.0, 12.0)),
                b'1'..=b'9' => Some((1.0 + f32::from(b - b'1') * 14.0, 46.0, 14.0, 12.0)),
                b'-' => Some((141.0, 46.0, 14.0, 12.0)),
                _ => None,
            }
        }
    };
    let default_w = if large { 19.0 } else { 14.0 };
    let total_w: f32 = text
        .bytes()
        .map(|b| glyph_rect(b).map(|(_, _, w, _)| w).unwrap_or(default_w) + 2.0)
        .sum();
    let mut cx = (if right_align { x - total_w } else { x }).trunc();
    let y = y.trunc();
    let tw = iface.width.max(1) as f32;
    let th = iface.height.max(1) as f32;
    for b in text.bytes() {
        if let Some((sx, sy, sw, sh)) = glyph_rect(b) {
            draw_tinted_textured_rect(
                iface,
                cx,
                y,
                sw,
                sh,
                sx / tw,
                sy / th,
                (sx + sw) / tw,
                (sy + sh) / th,
                color,
            );
            cx += sw + 2.0;
        } else {
            cx += default_w + 2.0;
        }
    }
}}

pub(in crate::frontend::sdl3_window) unsafe fn draw_ctf_hud_flag_icon(iface: GlTexture, x: f32, y: f32, size_scale: f32, color: [f32; 4]) { unsafe {
    // Source rect (7, 94, 29, 28) in Interface/iface (`ClientDrawTimedHudAndTeamIndicators` 0x10023e20).
    let tw = iface.width.max(1) as f32;
    let th = iface.height.max(1) as f32;
    draw_tinted_textured_rect(
        iface,
        x,
        y,
        29.0 * size_scale,
        28.0 * size_scale,
        7.0 / tw,
        94.0 / th,
        36.0 / tw,
        122.0 / th,
        color,
    );
}}

/// Tactical body-region HUD diagram and medipack active icon (`ClientDrawHudAtlasIcon` `0x10022ff0`).
pub(in crate::frontend::sdl3_window) unsafe fn draw_tactical_body_diagram_hud(
    iface: GlTexture,
    win_w: f32,
    win_h: f32,
    organ_bits: u32,
    tactical_mode: bool,
    blink_on: bool,
) { unsafe {
    let tw = iface.width.max(1) as f32;
    let th = iface.height.max(1) as f32;
    let draw_part = |dx: f32, dy: f32, sx: f32, sy: f32, pw: f32, ph: f32, color: [f32; 4]| {
        draw_tinted_textured_rect(
            iface,
            dx,
            dy,
            pw,
            ph,
            sx / tw,
            sy / th,
            (sx + pw) / tw,
            (sy + ph) / th,
            color,
        );
    };
    if tactical_mode {
        let x_base = win_w - 60.0;
        let y_base = 100.0;
        let region_style = |bits: u32| -> Option<[f32; 4]> {
            let v = bits & 7;
            if !blink_on && v >= 4 {
                return None;
            }
            let color = if (v & 1) != 0 {
                [0.3, 0.3, 0.0, 0.4]
            } else if (v & 2) != 0 {
                [0.3, 0.0, 0.0, 0.4]
            } else {
                [0.3, 0.3, 0.3, 0.4]
            };
            Some(color)
        };
        if let Some(col) = region_style(organ_bits >> 9) {
            draw_part(win_w - 41.0, y_base, 194.0, 63.0, 19.0, 22.0, col);
        }
        if let Some(col) = region_style(organ_bits) {
            draw_part(x_base + 5.0, y_base + 20.0, 180.0, 85.0, 47.0, 39.0, col);
            draw_part(x_base + 14.0, y_base + 59.0, 189.0, 125.0, 29.0, 19.0, col);
        }
        if let Some(col) = region_style(organ_bits >> 3) {
            draw_part(x_base, y_base + 34.0, 158.0, 102.0, 12.0, 57.0, col);
            draw_part(x_base + 43.0, y_base + 34.0, 243.0, 102.0, 12.0, 57.0, col);
        }
        if let Some(col) = region_style(organ_bits >> 6) {
            draw_part(x_base + 8.0, y_base + 66.0, 170.0, 134.0, 19.0, 87.0, col);
            draw_part(x_base + 29.0, y_base + 66.0, 220.0, 134.0, 23.0, 87.0, col);
        }
    }
    if (organ_bits & 0x4000) != 0 {
        draw_part(21.0, win_h - 130.0, 21.0, 125.0, 18.0, 18.0, [0.8039, 0.1961, 0.0, 0.85]);
    }
}}

/// Domination control-point HUD indicator (`ClientDrawTimedHudAndTeamIndicators` `0x10023e20`).
pub(in crate::frontend::sdl3_window) unsafe fn draw_domination_hud_point_icon(iface: GlTexture, x: f32, y: f32, color: [f32; 4]) { unsafe {
    let tw = iface.width.max(1) as f32;
    let th = iface.height.max(1) as f32;
    draw_tinted_textured_rect(
        iface,
        x,
        y,
        29.0,
        28.0,
        37.0 / tw,
        94.0 / th,
        66.0 / tw,
        122.0 / th,
        color,
    );
}}

pub(in crate::frontend::sdl3_window) unsafe fn draw_solid_rect(x: f32, y: f32, w: f32, h: f32, r: f32, g: f32, b: f32, a: f32) { unsafe {
    glColor4f(r, g, b, a);
    glBegin(GL_QUADS);
    glVertex2f(x, y);
    glVertex2f(x + w, y);
    glVertex2f(x + w, y + h);
    glVertex2f(x, y + h);
    glEnd();
}}

pub(in crate::frontend::sdl3_window) unsafe fn draw_bevel_box(x: f32, y: f32, w: f32, h: f32, fill: [f32; 4], sunken: bool) { unsafe {
    draw_solid_rect(x, y, w, h, fill[0], fill[1], fill[2], fill[3]);
    // Outer 1px black border
    draw_solid_rect(x, y, w, 1.0, 0.04, 0.05, 0.07, 0.95);
    draw_solid_rect(x, y + h - 1.0, w, 1.0, 0.04, 0.05, 0.07, 0.95);
    draw_solid_rect(x, y, 1.0, h, 0.04, 0.05, 0.07, 0.95);
    draw_solid_rect(x + w - 1.0, y, 1.0, h, 0.04, 0.05, 0.07, 0.95);
    let (tl, br) = if sunken {
        ([0.32, 0.34, 0.38, 0.92], [0.94, 0.95, 0.97, 0.92])
    } else {
        ([0.94, 0.95, 0.97, 0.92], [0.32, 0.34, 0.38, 0.92])
    };
    draw_solid_rect(x + 1.0, y + 1.0, (w - 2.0).max(0.0), 1.0, tl[0], tl[1], tl[2], tl[3]);
    draw_solid_rect(x + 1.0, y + 1.0, 1.0, (h - 2.0).max(0.0), tl[0], tl[1], tl[2], tl[3]);
    draw_solid_rect(x + 1.0, y + h - 2.0, (w - 2.0).max(0.0), 1.0, br[0], br[1], br[2], br[3]);
    draw_solid_rect(x + w - 2.0, y + 1.0, 1.0, (h - 2.0).max(0.0), br[0], br[1], br[2], br[3]);
}}

// 1003e510 binds WindowBackground separately from the desktop logo. Both
// use Sparks::Fire3, but the menu uses its own pale indexed palette.
pub(in crate::frontend::sdl3_window) struct WindowBackground {
    fire: DeskFire,
    frame: Option<u32>,
    pub(in crate::frontend::sdl3_window) texture: GlTexture,
}

impl WindowBackground {
    pub(in crate::frontend::sdl3_window) fn load(textures: &Path, effectors: &Path) -> Option<Self> {
        let source = load_named_texture_source(textures, b"test/skygradient2_2", 32 << 20, 8 << 20).ok()?;
        let palette = source.indexed?.palette;
        let script = std::fs::read(effectors.join("RudyBear/Procedures4.ses")).ok()?;
        let fire = DeskFire::from_script(&script, palette).ok()?;
        let mut id = 0;
        unsafe {
            glGenTextures(1, &mut id);
            if id == 0 { return None; }
            glBindTexture(GL_TEXTURE_2D, id);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
        }
        Some(Self { fire, frame: None, texture: GlTexture { id, width: 128, height: 128 } })
    }

    pub(in crate::frontend::sdl3_window) unsafe fn update(&mut self, time: f64) { unsafe {
        let frame = (time * 25.) as u32;
        if self.frame == Some(frame) { return; }
        let pixels = self.fire.advance(frame);
        glBindTexture(GL_TEXTURE_2D, self.texture.id);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA as c_int, 128, 128, 0, GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
        self.frame = Some(frame);
    }}
}

pub(in crate::frontend::sdl3_window) unsafe fn draw_og_window(x: f32, y: f32, w: f32, h: f32, title: &[u8], font: Option<&BitmapFont>, background: Option<&WindowBackground>) { unsafe {
    draw_bevel_box(x, y, w, h, [0.76, 0.78, 0.81, 0.88], false);
    if let Some(bg) = background {
        // 1003e810 / 1003b980 use identical source and destination sizes.
        let (bw, bh) = (w - 4., h - 23.);
        draw_textured_rect(bg.texture, x + 2., y + 21., bw, bh, 0., 0.,
            bw / bg.texture.width as f32, bh / bg.texture.height as f32, 1.);
    }
    draw_solid_rect(x + 2.0, y + 2.0, (w - 4.0).max(0.0), 18.0, 0.24, 0.28, 0.34, 0.92);
    if let Some(font) = font {
        draw_bitmap_text_colored(font, title, x + 6.0, y + 4.0, 1.0, 1.0, [0.95, 0.97, 1.0, 1.0]);
    }
}}

// 1003fc20 and 1003f780: focused text and a 1px strip share the sine
// alpha. Draw the strip over the native bevel fill so it remains visible.
unsafe fn draw_button_focus(x: f32, y: f32, w: f32, h: f32, pulse: Option<f32>) { unsafe {
    if let Some(alpha) = pulse {
        draw_solid_rect(x + 6., y + h - 5., (w - 12.).max(0.), 1., 1., 1., 1., alpha);
    }
}}

pub(in crate::frontend::sdl3_window) unsafe fn draw_og_button(x: f32, y: f32, w: f32, h: f32, label: &[u8], pulse: Option<f32>, font: Option<&BitmapFont>) { unsafe {
    let fill = if pulse.is_some() { [0.88, 0.90, 0.94, 0.96] } else { [0.80, 0.82, 0.85, 0.92] };
    draw_bevel_box(x, y, w, h, fill, false);
    draw_button_focus(x, y, w, h, pulse);
    if let Some(font) = font {
        let tw = measure_bitmap_text_width(font, label, 1.0);
        let tx = x + ((w - tw) * 0.5).max(4.0);
        let ty = y + ((h - 14.0) * 0.5).max(2.0);
        draw_bitmap_text_colored(font, label, tx, ty, 1.0, 1.0, [0.05, 0.05, 0.06, pulse.unwrap_or(1.)]);
    }
}}

pub(in crate::frontend::sdl3_window) unsafe fn draw_desk_button(x: f32, y: f32, w: f32, h: f32, label: &[u8], active: bool, pulse: Option<f32>, font: Option<&BitmapFont>) { unsafe {
    let fill = if active || pulse.is_some() {
        [0.14, 0.20, 0.28, 0.84]
    } else {
        [0.05, 0.07, 0.11, 0.68]
    };
    draw_solid_rect(x, y, w, h, fill[0], fill[1], fill[2], fill[3]);
    draw_solid_rect(x, y, w, 1.0, 0.72, 0.76, 0.82, 0.85);
    draw_solid_rect(x, y + h - 1.0, w, 1.0, 0.72, 0.76, 0.82, 0.85);
    draw_solid_rect(x, y, 1.0, h, 0.72, 0.76, 0.82, 0.85);
    draw_solid_rect(x + w - 1.0, y, 1.0, h, 0.72, 0.76, 0.82, 0.85);
    if let Some(font) = font {
        let tw = measure_bitmap_text_width(font, label, 1.0);
        let tx = x + ((w - tw) * 0.5).max(4.0);
        let ty = y + ((h - 14.0) * 0.5).max(2.0);
        draw_bitmap_text_colored(font, label, tx, ty, 1.0, 1.0, [0.92, 0.96, 1.0, pulse.unwrap_or(1.)]);
    }
}}

pub(in crate::frontend::sdl3_window) unsafe fn draw_og_checkbox_state(x: f32, y: f32, checked: bool, enabled: bool, label: &[u8], pulse: Option<f32>, font: Option<&BitmapFont>) { unsafe {
    let box_fill = if enabled { [0.92, 0.93, 0.95, 0.95] } else { [0.76, 0.77, 0.79, 0.85] };
    let check_col = if enabled { [0.06, 0.07, 0.09, 1.0] } else { [0.46, 0.47, 0.49, 0.90] };
    let text_col = if enabled { [0.05, 0.05, 0.06, pulse.unwrap_or(1.)] } else { [0.45, 0.46, 0.48, 1.0] };
    draw_bevel_box(x, y + 2.0, 12.0, 12.0, box_fill, true);
    if checked {
        draw_solid_rect(x + 3.0, y + 5.0, 6.0, 6.0, check_col[0], check_col[1], check_col[2], check_col[3]);
    }
    if let Some(font) = font {
        draw_bitmap_text_colored(font, label, x + 18.0, y + 1.0, 1.0, 1.0, text_col);
    }
}}

pub(in crate::frontend::sdl3_window) unsafe fn draw_og_checkbox(x: f32, y: f32, checked: bool, label: &[u8], font: Option<&BitmapFont>) { unsafe {
    draw_og_checkbox_state(x, y, checked, true, label, None, font);
}}

pub(in crate::frontend::sdl3_window) unsafe fn draw_og_dropdown_button(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &[u8],
    open: bool,
    pulse: Option<f32>,
    font: Option<&BitmapFont>,
) { unsafe {
    let fill = if pulse.is_some() || open {
        [0.88, 0.90, 0.94, 0.96]
    } else {
        [0.80, 0.82, 0.85, 0.92]
    };
    draw_bevel_box(x, y, w, h, fill, open);
    // Small down/up arrow indicator on the right side
    let arrow_w = 18.0;
    draw_button_focus(x, y, w - arrow_w, h, pulse);
    let ax = x + w - arrow_w;
    draw_solid_rect(ax, y + 2.0, 1.0, (h - 4.0).max(0.0), 0.40, 0.42, 0.46, 0.80);
    let cx = ax + arrow_w * 0.5;
    let cy = y + h * 0.5;
    glColor4f(0.08, 0.09, 0.12, 0.95);
    glBegin(GL_TRIANGLES);
    if open {
        glVertex2f(cx, cy - 3.0);
        glVertex2f(cx + 4.0, cy + 3.0);
        glVertex2f(cx - 4.0, cy + 3.0);
    } else {
        glVertex2f(cx - 4.0, cy - 2.5);
        glVertex2f(cx + 4.0, cy - 2.5);
        glVertex2f(cx, cy + 3.5);
    }
    glEnd();
    if let Some(font) = font {
        let content_w = (w - arrow_w).max(0.0);
        let tw = measure_bitmap_text_width(font, label, 1.0);
        let tx = x + ((content_w - tw) * 0.5).max(6.0);
        let ty = y + ((h - 14.0) * 0.5).max(2.0);
        draw_bitmap_text_colored(font, label, tx, ty, 1.0, 1.0, [0.05, 0.05, 0.06, pulse.unwrap_or(1.)]);
    }
}}

pub(in crate::frontend::sdl3_window) unsafe fn draw_og_slider(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &[u8],
    value_label: &[u8],
    fraction: f32,
    track_offset_x: f32,
    track_w: f32,
    pulse: Option<f32>,
    font: Option<&BitmapFont>,
) { unsafe {
    let frac = fraction.clamp(0.0, 1.0);
    let bg = if pulse.is_some() {
        [0.84, 0.86, 0.90, 0.94]
    } else {
        [0.78, 0.80, 0.84, 0.90]
    };
    draw_bevel_box(x, y, w, h, bg, false);
    let track_x = x + track_offset_x;
    let track_y = y + (h - 8.0) * 0.5;
    draw_bevel_box(track_x, track_y, track_w, 8.0, [0.22, 0.24, 0.28, 0.95], true);
    let fill_w = ((track_w - 2.0) * frac).max(0.0);
    if fill_w > 0.0 {
        draw_solid_rect(track_x + 1.0, track_y + 1.0, fill_w, 6.0, 0.32, 0.48, 0.72, 0.95);
    }
    let thumb_w = DISPLAY_SLIDER_THUMB_W;
    let thumb_h = 16.0;
    let thumb_x = track_x + frac * track_w - thumb_w * 0.5;
    let thumb_y = y + (h - thumb_h) * 0.5;
    let thumb_fill = if let Some(alpha) = pulse {
        [0.92, 0.94, 0.98, alpha]
    } else {
        [0.82, 0.84, 0.88, 0.98]
    };
    draw_bevel_box(thumb_x, thumb_y, thumb_w, thumb_h, thumb_fill, false);
    if let Some(font) = font {
        let text_col = [0.05, 0.05, 0.06, 1.0];
        let ty = y + ((h - 14.0) * 0.5).max(2.0);
        draw_bitmap_text_colored(font, label, x + 6.0, ty, 1.0, 1.0, text_col);
        let vw = measure_bitmap_text_width(font, value_label, 1.0);
        let vx = (x + w - 6.0 - vw).max(track_x + track_w + 4.0);
        draw_bitmap_text_colored(font, value_label, vx, ty, 1.0, 1.0, text_col);
    }
}}

pub(in crate::frontend::sdl3_window) fn format_local_hhmmss() -> String {
    #[repr(C)]
    struct CTm {
        pub(in crate::frontend::sdl3_window) tm_sec: c_int,
        pub(in crate::frontend::sdl3_window) tm_min: c_int,
        pub(in crate::frontend::sdl3_window) tm_hour: c_int,
        pub(in crate::frontend::sdl3_window) _rest: [c_int; 6],
    }
    unsafe extern "C" {
        fn time(t: *mut i64) -> i64;
        fn localtime(t: *const i64) -> *const CTm;
    }
    unsafe {
        let mut now: i64 = 0;
        time(&mut now);
        let tm = localtime(&now);
        if tm.is_null() {
            return "00:00:00".to_string();
        }
        format!("{:02}:{:02}:{:02}", (*tm).tm_hour, (*tm).tm_min, (*tm).tm_sec)
    }
}

const FONT_GLYPH_SPACING: f32 = 2.0;
const FONT_SPACE_ADVANCE: f32 = 4.0;

fn parse_font_color_escape(bytes: &[u8], scale: f32) -> Option<([f32; 4], usize)> {
    let end = bytes.iter().position(|&b| b == b'|')?;
    let s = std::str::from_utf8(&bytes[..end]).ok()?;
    let mut parts = s.split('/');
    let r: f32 = parts.next()?.trim().parse().ok()?;
    let g: f32 = parts.next()?.trim().parse().ok()?;
    let b: f32 = parts.next()?.trim().parse().ok()?;
    let a: f32 = parts.next()?.trim().parse().ok()?;
    Some((
        [
            (r * scale).clamp(0.0, 1.0),
            (g * scale).clamp(0.0, 1.0),
            (b * scale).clamp(0.0, 1.0),
            (a * scale).clamp(0.0, 1.0),
        ],
        end + 1,
    ))
}

fn skip_font_color_escape(bytes: &[u8]) -> usize {
    for (idx, &b) in bytes.iter().enumerate() {
        if b == b'|' {
            return idx + 1;
        }
        if b < 0x0b {
            return idx;
        }
    }
    bytes.len()
}

fn font_glyph_for_byte(font: &BitmapFont, ch: u8) -> Option<&FontGlyph32> {
    let idx = usize::from(ch.wrapping_sub(0x21));
    font.glyphs.get(idx).or_else(|| font.glyphs.first())
}

/// Pixel-accurate line wrapping matching `RendOGL.dll` `MeasureAndWrapFontText` (`0x20045550`).
pub(in crate::frontend::sdl3_window) fn measure_and_wrap_font_text(font: &BitmapFont, text: &[u8], max_width: f32) -> Vec<Vec<u8>> {
    let mut lines = Vec::new();
    if text.is_empty() {
        return lines;
    }
    let mut line_start = 0usize;
    let mut i = 0usize;
    let mut cur_x = 0.0f32;
    let mut last_space_idx: Option<usize> = None;

    while i < text.len() {
        let ch = text[i];
        if ch == b'\n' {
            lines.push(text[line_start..i].to_vec());
            i += 1;
            line_start = i;
            cur_x = 0.0;
            last_space_idx = None;
            continue;
        }
        if ch == b'\r' {
            i += 1;
            continue;
        }
        if ch == b'\\' && i + 1 < text.len() {
            let kind = text[i + 1];
            if kind == b't' {
                let mut j = i + 2;
                let mut tab_x = 0i32;
                while j < text.len() && text[j].is_ascii_digit() {
                    tab_x = tab_x.saturating_mul(10).saturating_add(i32::from(text[j] - b'0'));
                    j += 1;
                }
                if j < text.len() && text[j] == b'|' {
                    j += 1;
                }
                if tab_x > 0 {
                    cur_x = tab_x as f32;
                }
                i = j;
                continue;
            }
            if kind == b'b' || kind == b'c' {
                let consumed = skip_font_color_escape(&text[i + 2..]);
                i += 2 + consumed;
                continue;
            }
        }
        if ch == b' ' {
            last_space_idx = Some(i);
            cur_x += FONT_SPACE_ADVANCE;
            i += 1;
            continue;
        }
        let adv = font_glyph_for_byte(font, ch)
            .map(|g| g.width.max(0) as f32 + FONT_GLYPH_SPACING)
            .unwrap_or(FONT_SPACE_ADVANCE);
        let next_x = cur_x + adv;
        if next_x > max_width && i > line_start {
            if let Some(sp) = last_space_idx {
                lines.push(text[line_start..sp].to_vec());
                line_start = sp + 1;
                i = line_start;
            } else {
                lines.push(text[line_start..i].to_vec());
                line_start = i;
            }
            cur_x = 0.0;
            last_space_idx = None;
            continue;
        }
        cur_x = next_x;
        i += 1;
    }
    if line_start < text.len() {
        lines.push(text[line_start..].to_vec());
    }
    lines
}

pub(in crate::frontend::sdl3_window) fn measure_bitmap_text_width(font: &BitmapFont, text: &[u8], scale_x: f32) -> f32 {
    let mut w = 0.0f32;
    let mut max_w = 0.0f32;
    let mut i = 0usize;
    while i < text.len() {
        let ch = text[i];
        if ch == b'\n' {
            max_w = max_w.max(w);
            w = 0.0;
            i += 1;
            continue;
        }
        if ch == b'\r' {
            i += 1;
            continue;
        }
        if ch == b'\\' && i + 1 < text.len() {
            let kind = text[i + 1];
            if kind == b't' {
                let mut j = i + 2;
                let mut tab_x = 0i32;
                while j < text.len() && text[j].is_ascii_digit() {
                    tab_x = tab_x.saturating_mul(10).saturating_add(i32::from(text[j] - b'0'));
                    j += 1;
                }
                if j < text.len() && text[j] == b'|' {
                    j += 1;
                }
                if tab_x > 0 {
                    w = tab_x as f32 * scale_x;
                }
                i = j;
                continue;
            }
            if kind == b'b' || kind == b'c' {
                i += 2 + skip_font_color_escape(&text[i + 2..]);
                continue;
            }
        }
        if ch == b' ' {
            w += FONT_SPACE_ADVANCE * scale_x;
            i += 1;
            continue;
        }
        if let Some(g) = font_glyph_for_byte(font, ch) {
            w += (g.width.max(0) as f32 + FONT_GLYPH_SPACING) * scale_x;
        } else {
            w += FONT_SPACE_ADVANCE * scale_x;
        }
        i += 1;
    }
    max_w.max(w)
}

pub(in crate::frontend::sdl3_window) unsafe fn draw_bitmap_text(font: &BitmapFont, text: &[u8], x: f32, y: f32, scale_x: f32, scale_y: f32) { unsafe {
    draw_bitmap_text_colored(font, text, x, y, scale_x, scale_y, [0.92, 0.96, 1.0, 1.0]);
}}

pub(in crate::frontend::sdl3_window) unsafe fn draw_bitmap_text_colored(
    font: &BitmapFont,
    text: &[u8],
    x: f32,
    y: f32,
    scale_x: f32,
    scale_y: f32,
    color: [f32; 4],
) { unsafe {
    let origin_x = x.round();
    let mut x = origin_x;
    let y = y.round();
    let mut cur_color = color;
    let max_gx = font.glyphs.iter().map(|g| g.x + g.width).max().unwrap_or(0) as u32;
    let max_gy = font.glyphs.iter().map(|g| g.y + g.height).max().unwrap_or(0) as u32;
    let inv_w = 1.0 / if max_gx > font.texture.width { 256.0 } else { font.texture.width.max(1) as f32 };
    let inv_h = 1.0 / if max_gy > font.texture.height { 256.0 } else { font.texture.height.max(1) as f32 };
    glEnable(GL_TEXTURE_2D);
    glBindTexture(GL_TEXTURE_2D, font.texture.id);
    glColor4f(cur_color[0], cur_color[1], cur_color[2], cur_color[3]);
    glBegin(GL_QUADS);
    let mut i = 0usize;
    while i < text.len() {
        let ch = text[i];
        if ch == b'\r' {
            i += 1;
            continue;
        }
        if ch == b'\\' && i + 1 < text.len() {
            let kind = text[i + 1];
            if kind == b'b' || kind == b'c' {
                let scale = if kind == b'b' { 1.0 / 255.0 } else { 1.0 / 7.0 };
                if let Some((new_col, consumed)) = parse_font_color_escape(&text[i + 2..], scale) {
                    cur_color = new_col;
                    glColor4f(cur_color[0], cur_color[1], cur_color[2], cur_color[3]);
                    i += 2 + consumed;
                    continue;
                }
                i += 2 + skip_font_color_escape(&text[i + 2..]);
                continue;
            }
            if kind == b't' {
                let mut j = i + 2;
                let mut tab_x = 0i32;
                while j < text.len() && text[j].is_ascii_digit() {
                    tab_x = tab_x.saturating_mul(10).saturating_add(i32::from(text[j] - b'0'));
                    j += 1;
                }
                if j < text.len() && text[j] == b'|' {
                    j += 1;
                }
                if tab_x > 0 {
                    x = origin_x + tab_x as f32 * scale_x;
                }
                i = j;
                continue;
            }
        }
        if ch == b' ' {
            x += FONT_SPACE_ADVANCE * scale_x;
            i += 1;
            continue;
        }
        let Some(g) = font_glyph_for_byte(font, ch) else {
            x += FONT_SPACE_ADVANCE * scale_x;
            i += 1;
            continue;
        };
        if g.width <= 0 || g.height <= 0 {
            x += (g.width.max(0) as f32 + FONT_GLYPH_SPACING) * scale_x;
            i += 1;
            continue;
        }
        let u0 = g.x as f32 * inv_w;
        let v0 = g.y as f32 * inv_h;
        let u1 = (g.x + g.width) as f32 * inv_w;
        let v1 = (g.y + g.height) as f32 * inv_h;
        let dw = g.width as f32 * scale_x;
        let dh = g.height as f32 * scale_y;
        glTexCoord2f(u0, v0);
        glVertex2f(x, y);
        glTexCoord2f(u1, v0);
        glVertex2f(x + dw, y);
        glTexCoord2f(u1, v1);
        glVertex2f(x + dw, y + dh);
        glTexCoord2f(u0, v1);
        glVertex2f(x, y + dh);
        x += dw + FONT_GLYPH_SPACING * scale_x;
        i += 1;
    }
    glEnd();
    glDisable(GL_TEXTURE_2D);
}}
