//! Display/advanced graphics panel layout constants, dropdowns, and slider geometry.

use super::*;

// Unified Display + Advanced Graphics panel layout constants.
pub(in crate::frontend::sdl3_window) const DISPLAY_PANEL_W: f32 = 816.0;
pub(in crate::frontend::sdl3_window) const DISPLAY_PANEL_H: f32 = 384.0;
pub(in crate::frontend::sdl3_window) const DISPLAY_DIVIDER_X: f32 = 260.0;
pub(in crate::frontend::sdl3_window) const DISPLAY_ADV_X: f32 = 274.0;
pub(in crate::frontend::sdl3_window) const DISPLAY_SLIDER_ROW_X: f32 = 12.0;
pub(in crate::frontend::sdl3_window) const DISPLAY_SLIDER_ROW_W: f32 = 236.0;
// Leave 5 px between the fallback font's 70 px "Brightness" label and the thumb.
pub(in crate::frontend::sdl3_window) const DISPLAY_SLIDER_TRACK_OFFSET_X: f32 = 86.0;
pub(in crate::frontend::sdl3_window) const DISPLAY_SLIDER_TRACK_W: f32 = 96.0;
pub(in crate::frontend::sdl3_window) const DISPLAY_SLIDER_THUMB_W: f32 = 10.0;
pub(in crate::frontend::sdl3_window) const ADV_CHECKBOX_TEXT_OFFSET: f32 = 18.0; // 12px box + 6px gap
pub(in crate::frontend::sdl3_window) const ADV_LEFT_LABELS: [&[u8]; 9] = [
    b"Sky Texture",
    b"Coronas",
    b"Portals",
    b"Texture Procedures",
    b"Detail Textures",
    b"Model Lighting",
    b"Compressed Textures",
    b"Anisotropic Filter",
    b"Trees",
];
pub(in crate::frontend::sdl3_window) const ADV_RIGHT_LABELS: [&[u8]; 9] = [
    b"Lens Flares",
    b"Bump-mapping",
    b"Light Styles",
    b"Show Fog",
    b"Dynamic Lights",
    b"Mip-mapping",
    b"Enhanced Shadows",
    b"Particles",
    b"Hardware Lights",
];
pub(in crate::frontend::sdl3_window) const ADV_BOTTOM_LABELS: [&[u8]; 6] = [
    b"Mip-Map Quality",
    b"Texture Quality",
    b"Texture Filtering",
    b"World Detail",
    b"Fog Quality",
    b"Sky Quality",
];

/// Computed column offsets (relative to `adv_x`) for the Advanced Graphics pane,
/// sized dynamically from bitmap font metrics so localized labels never overlap checkboxes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::frontend::sdl3_window) struct AdvancedGraphicsLayout {
    pub(in crate::frontend::sdl3_window) left_yes_x: f32,
    pub(in crate::frontend::sdl3_window) left_no_x: f32,
    pub(in crate::frontend::sdl3_window) right_label_x: f32,
    pub(in crate::frontend::sdl3_window) right_yes_x: f32,
    pub(in crate::frontend::sdl3_window) right_no_x: f32,
    pub(in crate::frontend::sdl3_window) yes_hit_w: f32,
    pub(in crate::frontend::sdl3_window) no_hit_w: f32,
    pub(in crate::frontend::sdl3_window) quality_opt_x: f32,
    pub(in crate::frontend::sdl3_window) quality_opt_step: f32,
    pub(in crate::frontend::sdl3_window) panel_w: f32,
}

impl AdvancedGraphicsLayout {
    pub(in crate::frontend::sdl3_window) fn compute(
        measure: impl Fn(&[u8]) -> f32,
        yes_lbl: &[u8],
        no_lbl: &[u8],
        low_lbl: &[u8],
        med_lbl: &[u8],
        high_lbl: &[u8],
    ) -> Self {
        let label_pad = 14.0;
        let opt_gap = 10.0;
        let col_gap = 18.0;

        let max_left_lbl = ADV_LEFT_LABELS.iter().map(|l| measure(l)).fold(0.0f32, f32::max);
        let max_right_lbl = ADV_RIGHT_LABELS.iter().map(|l| measure(l)).fold(0.0f32, f32::max);
        let max_bottom_lbl = ADV_BOTTOM_LABELS.iter().map(|l| measure(l)).fold(0.0f32, f32::max);

        let left_yes_x = (max_left_lbl + label_pad).max(158.0);
        let yes_total_w = ADV_CHECKBOX_TEXT_OFFSET + measure(yes_lbl).max(24.0);
        let no_total_w = ADV_CHECKBOX_TEXT_OFFSET + measure(no_lbl).max(20.0);
        let left_no_x = left_yes_x + yes_total_w + opt_gap;
        let right_label_x = (left_no_x + no_total_w + col_gap).max(268.0);
        let right_yes_x = (right_label_x + max_right_lbl + label_pad).max(right_label_x + 150.0);
        let right_no_x = right_yes_x + yes_total_w + opt_gap;

        let quality_opt_x = left_yes_x.max(max_bottom_lbl + label_pad);
        let max_opt_text = [b"Trilinear".as_slice(), b"Bilinear".as_slice(), b"Ultra".as_slice(), low_lbl, med_lbl, high_lbl]
            .iter()
            .map(|l| measure(l))
            .fold(0.0f32, f32::max);
        let quality_opt_step = (ADV_CHECKBOX_TEXT_OFFSET + max_opt_text + opt_gap).max(88.0);

        let right_end = right_no_x + no_total_w;
        let quality_end = quality_opt_x + 3.0 * quality_opt_step + ADV_CHECKBOX_TEXT_OFFSET + max_opt_text;
        let content_w = right_end.max(quality_end);
        let panel_w = (DISPLAY_ADV_X + content_w + 16.0).max(DISPLAY_PANEL_W);

        Self {
            left_yes_x,
            left_no_x,
            right_label_x,
            right_yes_x,
            right_no_x,
            yes_hit_w: yes_total_w.max(46.0),
            no_hit_w: no_total_w.max(46.0),
            quality_opt_x,
            quality_opt_step,
            panel_w,
        }
    }

    pub(in crate::frontend::sdl3_window) fn from_font_and_loc(
        font: Option<&BitmapFont>,
        loc: &LocalizationTable,
    ) -> Self {
        let yes_lbl = loc.get_or("Yes", b"Yes");
        let no_lbl = loc.get_or("No", b"No");
        let low_lbl = loc.get_or("VSmall", b"Low");
        let med_lbl = loc.get_or("VMed", b"Medium");
        let high_lbl = loc.get_or("VHigh", b"High");
        Self::compute(
            |text| {
                font.map_or(text.len() as f32 * 6.5, |f| {
                    super::super::gl_textures::measure_bitmap_text_width(f, text, 1.0)
                })
            },
            yes_lbl,
            no_lbl,
            low_lbl,
            med_lbl,
            high_lbl,
        )
    }
}

/// Computes slider track `(offset_x, track_w)` so the label, thumb, and value readout
/// never overlap even with longer localized labels.
#[cfg(test)]
pub(in crate::frontend::sdl3_window) fn slider_track_layout(row_w: f32, label_w: f32, value_w: f32) -> (f32, f32) {
    let half_thumb = DISPLAY_SLIDER_THUMB_W * 0.5;
    let min_offset = (6.0 + label_w + 8.0 + half_thumb).max(DISPLAY_SLIDER_TRACK_OFFSET_X);
    let max_track_end = (row_w - 6.0 - value_w - 8.0 - half_thumb).min(DISPLAY_SLIDER_TRACK_OFFSET_X + DISPLAY_SLIDER_TRACK_W);
    let track_w = (max_track_end - min_offset).max(32.0);
    (min_offset, track_w)
}
pub(in crate::frontend::sdl3_window) const FOV_MIN: i32 = 50;
pub(in crate::frontend::sdl3_window) const FOV_MAX: i32 = 120;
pub(in crate::frontend::sdl3_window) const BRIGHTNESS_MIN: i32 = 50;
pub(in crate::frontend::sdl3_window) const BRIGHTNESS_MAX: i32 = 150;

pub(in crate::frontend::sdl3_window) const RES_DROPDOWN_X: f32 = 12.0;
pub(in crate::frontend::sdl3_window) const RES_DROPDOWN_Y: f32 = 60.0 + 24.0; // directly beneath display row 1
pub(in crate::frontend::sdl3_window) const RES_DROPDOWN_W: f32 = 236.0;
pub(in crate::frontend::sdl3_window) const RES_DROPDOWN_ITEM_H: f32 = 20.0;
pub(in crate::frontend::sdl3_window) const RES_DROPDOWN_MAX_VISIBLE: usize = 10;
pub(in crate::frontend::sdl3_window) const RES_DROPDOWN_SCROLLBAR_W: f32 = 12.0;

pub(in crate::frontend::sdl3_window) fn resolution_dropdown_rect(px: f32, py: f32, total_items: usize) -> (f32, f32, f32, f32, usize) {
    let visible = total_items.min(RES_DROPDOWN_MAX_VISIBLE).max(1);
    (
        px + RES_DROPDOWN_X,
        py + RES_DROPDOWN_Y,
        RES_DROPDOWN_W,
        visible as f32 * RES_DROPDOWN_ITEM_H,
        visible,
    )
}

/// Returns `(sb_x, sb_y, sb_w, sb_h, thumb_y, thumb_h)` when the dropdown is scrollable.
pub(in crate::frontend::sdl3_window) fn resolution_dropdown_scrollbar_rect(
    px: f32,
    py: f32,
    total_items: usize,
    scroll: usize,
) -> Option<(f32, f32, f32, f32, f32, f32)> {
    let (dx, dy, dw, dh, visible) = resolution_dropdown_rect(px, py, total_items);
    if total_items <= visible {
        return None;
    }
    let sb_x = dx + dw - RES_DROPDOWN_SCROLLBAR_W;
    let sb_y = dy + 1.0;
    let sb_w = RES_DROPDOWN_SCROLLBAR_W - 1.0;
    let sb_h = (dh - 2.0).max(1.0);
    let track_h = (sb_h - 2.0).max(1.0);
    let thumb_h = ((visible as f32 / total_items as f32) * track_h).max(16.0).min(track_h);
    let travel = (track_h - thumb_h).max(0.0);
    let max_scroll = total_items - visible;
    let frac = if max_scroll > 0 {
        scroll.min(max_scroll) as f32 / max_scroll as f32
    } else {
        0.0
    };
    let thumb_y = sb_y + 1.0 + travel * frac;
    Some((sb_x, sb_y, sb_w, sb_h, thumb_y, thumb_h))
}

pub(in crate::frontend::sdl3_window) fn resolution_dropdown_scroll_from_y(
    thumb_top_y: f32,
    sb_y: f32,
    sb_h: f32,
    thumb_h: f32,
    total_items: usize,
    visible: usize,
) -> usize {
    if total_items <= visible {
        return 0;
    }
    let track_h = (sb_h - 2.0).max(1.0);
    let travel = (track_h - thumb_h).max(0.0);
    if travel <= 0.0 {
        return 0;
    }
    let max_scroll = total_items - visible;
    let frac = ((thumb_top_y - (sb_y + 1.0)) / travel).clamp(0.0, 1.0);
    (frac * max_scroll as f32).round() as usize
}

pub(in crate::frontend::sdl3_window) fn resolution_dropdown_hit(
    vx: f32,
    vy: f32,
    px: f32,
    py: f32,
    total_items: usize,
    scroll: usize,
) -> Option<usize> {
    if total_items == 0 {
        return None;
    }
    let (dx, dy, dw, dh, visible) = resolution_dropdown_rect(px, py, total_items);
    let item_right = if total_items > visible {
        dx + dw - RES_DROPDOWN_SCROLLBAR_W
    } else {
        dx + dw
    };
    if vx < dx || vx >= item_right || vy < dy || vy >= dy + dh {
        return None;
    }
    let max_scroll = total_items.saturating_sub(visible);
    let clamped_scroll = scroll.min(max_scroll);
    let row = ((vy - dy) / RES_DROPDOWN_ITEM_H) as usize;
    let idx = clamped_scroll + row;
    (idx < total_items).then_some(idx)
}

// Player Setup panel layout constants (matching & extending OG `UI_PlayerSettings_OG.jpg`).
pub(in crate::frontend::sdl3_window) const PLAYER_PANEL_W: f32 = 460.0;
pub(in crate::frontend::sdl3_window) const PLAYER_PANEL_H: f32 = 336.0;
pub(in crate::frontend::sdl3_window) const PLAYER_LEFT_X: f32 = 12.0;
pub(in crate::frontend::sdl3_window) const PLAYER_LEFT_W: f32 = 184.0;
pub(in crate::frontend::sdl3_window) const PLAYER_PROFILE_Y: f32 = 28.0;
pub(in crate::frontend::sdl3_window) const PLAYER_LANG_RECT: (f32, f32, f32, f32) = (PLAYER_LEFT_X, 46.0, PLAYER_LEFT_W, 22.0);
pub(in crate::frontend::sdl3_window) const PLAYER_NAME_LABEL_Y: f32 = 76.0;
pub(in crate::frontend::sdl3_window) const PLAYER_NAME_RECT: (f32, f32, f32, f32) = (PLAYER_LEFT_X, 92.0, PLAYER_LEFT_W, 22.0);
pub(in crate::frontend::sdl3_window) const PLAYER_MODEL_LABEL_Y: f32 = 122.0;
pub(in crate::frontend::sdl3_window) const PLAYER_MODEL_RECT: (f32, f32, f32, f32) = (PLAYER_LEFT_X, 138.0, PLAYER_LEFT_W, 24.0);
pub(in crate::frontend::sdl3_window) const PLAYER_COLOR_LABEL_Y: f32 = 170.0;
pub(in crate::frontend::sdl3_window) const PLAYER_COLOR_RECT: (f32, f32, f32, f32) = (PLAYER_LEFT_X, 186.0, PLAYER_LEFT_W, 24.0);
pub(in crate::frontend::sdl3_window) const PLAYER_CROSSHAIR_LABEL_Y: f32 = 220.0;
pub(in crate::frontend::sdl3_window) const PLAYER_CROSSHAIR_PREVIEW_RECT: (f32, f32, f32, f32) = (PLAYER_LEFT_X, 238.0, 44.0, 44.0);
pub(in crate::frontend::sdl3_window) const PLAYER_CROSSHAIR_SLIDER_RECT: (f32, f32, f32, f32) = (64.0, 248.0, 132.0, 24.0);
pub(in crate::frontend::sdl3_window) const PLAYER_CROSSHAIR_TRACK_OFFSET_X: f32 = 8.0;
pub(in crate::frontend::sdl3_window) const PLAYER_CROSSHAIR_TRACK_W: f32 = 84.0;
pub(in crate::frontend::sdl3_window) const PLAYER_PREVIEW_RECT: (f32, f32, f32, f32) = (212.0, 30.0, 236.0, 228.0);
pub(in crate::frontend::sdl3_window) const PLAYER_PREVIEW_CAPTION_Y: f32 = 264.0;
pub(in crate::frontend::sdl3_window) const PLAYER_OK_BTN_RECT: (f32, f32, f32, f32) = (PLAYER_PANEL_W - 112.0, PLAYER_PANEL_H - SETTINGS_BACK_BTN_OFFSET_FROM_BOTTOM, 100.0, SETTINGS_BACK_BTN_H);
pub(in crate::frontend::sdl3_window) const PLAYER_STATUS_POS: (f32, f32) = (122.0, PLAYER_PANEL_H - 28.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::frontend::sdl3_window) enum ActiveSlider {
    Fov,
    Brightness,
    Music,
    Effects,
    Crosshair,
}

impl ActiveSlider {
    pub(in crate::frontend::sdl3_window) fn range(self) -> (i32, i32) {
        match self {
            Self::Fov => (FOV_MIN, FOV_MAX),
            Self::Brightness => (BRIGHTNESS_MIN, BRIGHTNESS_MAX),
            Self::Music | Self::Effects => (0, 100),
            Self::Crosshair => (0, 12),
        }
    }

    pub(in crate::frontend::sdl3_window) fn is_display(self) -> bool {
        matches!(self, Self::Fov | Self::Brightness)
    }

    pub(in crate::frontend::sdl3_window) fn is_audio(self) -> bool {
        matches!(self, Self::Music | Self::Effects)
    }
}

pub(in crate::frontend::sdl3_window) fn slider_fraction(value: i32, min: i32, max: i32) -> f32 {
    if max <= min {
        return 0.0;
    }
    ((value.clamp(min, max) - min) as f32 / (max - min) as f32).clamp(0.0, 1.0)
}

pub(in crate::frontend::sdl3_window) fn slider_value_from_x(mouse_x: f32, track_x: f32, track_w: f32, min: i32, max: i32) -> i32 {
    if track_w <= 0.0 || max <= min {
        return min;
    }
    let t = ((mouse_x - track_x) / track_w).clamp(0.0, 1.0);
    (min as f32 + t * (max - min) as f32).round() as i32
}

// The display panel has eight 24-pixel rows, each with a small gap.
pub(in crate::frontend::sdl3_window) fn display_row(x: f32, y: f32) -> Option<(usize, bool)> {
    if !(12.0..=248.0).contains(&x) || y < 32.0 { return None; }
    let row = ((y - 32.0) / 28.0) as usize;
    if row >= 8 || (y - 32.0) % 28.0 > 24.0 { return None; }
    Some((row, x >= 130.0))
}

