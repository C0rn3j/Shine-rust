//! Exact reconstruction of RendOGL's `OGLWaterProcedure` (`TexProcedure 'Water::*'`)
//! and `OGLWaterPhongProcedure` (`TexProcedure 'WaterPhong::*'`).
//!
//! Matches `RendOGL.dll`:
//! - `InitProcedureSharedLookupTables` (`0x200037b0`)
//! - `ConstructWaterBaseProcedure` (`0x20003880`)
//! - `InitWaterProcedureBuffers` (`0x20004960`)
//! - `ParseWaterDropDefinition` (`0x20004b30`)
//! - `ApplyWaterDropsToSimulationBuffers` (`0x20003f70`)
//! - `DispatchWaterSimulationKernel` (`0x20005990`) / `WaterPatchedEvenKernelPart1` (`0x20580030`)
//! - `WarpWaterSourceTexture` (`0x20005730`)
//! - `BuildWaterPhongLookupTable` (`0x20005b60`) & `UploadWaterPhongTexture` (`0x20006580`)
use std::sync::OnceLock;

use super::formats::effector::tokenize_effector_script;

mod queue;
pub use queue::sort_render_key_pairs;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaterDropKind {
    FixedDepth,
    PhaseSpot,
    ShallowSpot,
    HalfAmpl,
    RandomMover,
    FixedRandomSpot,
    Whirly,
    HorizontalLine,
    VerticalLine,
    DiagonalLine1,
    DiagonalLine2,
    HorizontalOsc,
    VerticalOsc,
    DiagonalOsc1,
    DiagonalOsc2,
    RainDrops,
    AreaClamp,
    LeakyTap,
    DrippyTap,
}

#[derive(Clone, Debug)]
struct WaterDrop {
    kind: WaterDropKind,
    x_half: u8,
    y_half: u8,
    depth: u8,
    phase: u16,
    phase_step: u16,
    size_x: u8,
    size_y: u8,
}

struct SharedTrigTables {
    sin: [u8; 256],
    cos: [u8; 256],
}

fn shared_trig_tables() -> &'static SharedTrigTables {
    static TABLES: OnceLock<SharedTrigTables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut sin = [0u8; 256];
        let mut cos = [0u8; 256];
        for i in 0..256 {
            let angle = (i as f64) * (1.0 / 256.0) * std::f64::consts::TAU;
            sin[i] = (angle.sin() * 127.5 + 127.45) as u8;
            cos[i] = (angle.cos() * 127.5 + 127.45) as u8;
        }
        SharedTrigTables { sin, cos }
    })
}

use super::fire::ProcedureRandom;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaterMode {
    Warp,
    Phong {
        bump_map_light: u8,
        bump_map_angle: u8,
        phong_range: u8,
        phong_size: u8,
        warp_enabled: bool,
    },
}

pub struct WaterProcedure {
    pub(crate) name: String,
    pub(crate) source_name: Vec<u8>,
    live_time: Option<f32>,
    last_tex_id: Option<u32>,
    pending: f32,
    indexed: Vec<u8>,
    warped_indices: Vec<u8>,
    rewarp: bool,
    width: usize,
    height: usize,
    sim_w: usize,
    sim_h: usize,
    wave_amplitude: u8,
    frame_rate: f32,
    mode: WaterMode,
    drops: Vec<WaterDrop>,
    plane_a: Vec<u8>,
    plane_b: Vec<u8>,
    parity: bool,
    wave_lookup: [u8; 1024],
    source: Vec<[u8; 4]>,
    source_mean: [u8; 3],
    output: Vec<[u8; 4]>,
    rng: ProcedureRandom,
    last_step: Option<u64>,
}

fn parse_fixed_8_8(val: &str) -> Option<u16> {
    let v = val.parse::<f32>().ok()?;
    if !v.is_finite() {
        return None;
    }
    let int_part = v.trunc() as i32;
    let frac_part = ((v - (int_part as f32)) * -256.0).trunc() as i32;
    let hi = (int_part & 0xff) << 8;
    Some(hi.wrapping_sub(frac_part) as u16)
}

fn build_wave_lookup(wave_amplitude: u8) -> [u8; 1024] {
    let mut table = [0u8; 1024];
    let amp = f32::from(wave_amplitude) * (1.0 / 512.0);
    for (idx, slot) in table.iter_mut().enumerate() {
        let v = (((idx as i32 - 511) as f32) * amp).trunc() as i32;
        *slot = v.clamp(-128, 127) as i8 as u8;
    }
    table
}

/// Exact reconstruction of `BuildWaterPhongLookupTable` (`0x20005b60`).
fn build_phong_lookup(
    wave_amplitude: u8,
    bump_map_light: u8,
    bump_map_angle: u8,
    phong_range: u8,
    phong_size: u8,
) -> [u8; 1024] {
    let mut table = [0u8; 1024];
    let pi_over_255 = std::f64::consts::PI / 255.0;
    let l_ang = f64::from(bump_map_light) * pi_over_255;
    let v_ang = f64::from(bump_map_angle) * pi_over_255;
    let amp_scale = f64::from(wave_amplitude) * (1.0 / 255.0) * (1.0 / 196.0);
    let diff_scale = (256 - (i32::from(phong_range) >> 1)) as f64;
    let r = f64::from(phong_size) * (1.0 / 512.0);
    let spec_scale = f64::from(phong_size) * 2.0;

    for (idx, slot) in table.iter_mut().enumerate() {
        let slope_scaled = (512.0 - idx as f64) * amp_scale;
        let abs_slope = slope_scaled.abs();
        let alpha = (slope_scaled * std::f64::consts::FRAC_PI_2) / (abs_slope + 1.0);
        let normal_ang = alpha + std::f64::consts::FRAC_PI_2;
        let diffuse = ((normal_ang - l_ang).cos() * diff_scale).trunc() as i32;

        let delta = 2.0 * normal_ang - l_ang - v_ang;
        let val = if delta * delta < r * r {
            let abs_delta = delta.abs();
            ((r - abs_delta) * spec_scale / r + f64::from(diffuse)).trunc() as i32
        } else {
            diffuse
        };
        *slot = val.clamp(0, 255) as u8;
    }
    table
}

impl WaterProcedure {
    pub fn from_named_script(
        script: &[u8],
        proc_name: &str,
        width: u32,
        height: u32,
        pixels: &[[u8; 4]],
    ) -> Option<Self> {
        let tokens = tokenize_effector_script(script).ok()?;
        let target = proc_name.to_ascii_lowercase();
        let start = tokens
            .windows(2)
            .position(|w| w[0] == "texprocedure" && w[1] == target)?;
        let is_phong = target.starts_with("waterphong::");
        let open = start + 2;
        if tokens.get(open)?.as_str() != "(" {
            return None;
        }
        let mut depth_parens = 0usize;
        let mut end = open;
        for (idx, tok) in tokens.iter().enumerate().skip(open) {
            match tok.as_str() {
                "(" => depth_parens += 1,
                ")" => {
                    depth_parens = depth_parens.saturating_sub(1);
                    if depth_parens == 0 {
                        end = idx;
                        break;
                    }
                }
                _ => {}
            }
        }
        if end <= open {
            return None;
        }
        let body = &tokens[open + 1..end];

        let mut usize_tex = 128usize;
        let mut vsize_tex = 128usize;
        let mut wave_amplitude = 0u8;
        let mut frame_rate = 30.0f32;
        let mut bump_map_light = 0u8;
        let mut bump_map_angle = 0u8;
        let mut phong_range = 0u8;
        let mut phong_size = 0u8;
        let mut warp_enabled = false;
        let mut drops = Vec::new();

        let mut i = 0;
        while i < body.len() {
            match body[i].as_str() {
                "usize" if body.get(i + 1).map(String::as_str) == Some("=") => {
                    if let Some(v) = body.get(i + 2).and_then(|s| s.parse::<usize>().ok()) {
                        usize_tex = v.clamp(8, 256).next_power_of_two();
                    }
                    i += 3;
                }
                "vsize" if body.get(i + 1).map(String::as_str) == Some("=") => {
                    if let Some(v) = body.get(i + 2).and_then(|s| s.parse::<usize>().ok()) {
                        vsize_tex = v.clamp(8, 256).next_power_of_two();
                    }
                    i += 3;
                }
                "waveamplitude" if body.get(i + 1).map(String::as_str) == Some("=") => {
                    if let Some(v) = body.get(i + 2).and_then(|s| s.parse::<i32>().ok()) {
                        wave_amplitude = v as u8;
                    }
                    i += 3;
                }
                "framerate" if body.get(i + 1).map(String::as_str) == Some("=") => {
                    if let Some(v) = body.get(i + 2).and_then(|s| s.parse::<f32>().ok()) {
                        if v.is_finite() && v >= 0.0 {
                            frame_rate = v;
                        }
                    }
                    i += 3;
                }
                "bumpmaplight" if body.get(i + 1).map(String::as_str) == Some("=") => {
                    if let Some(v) = body.get(i + 2).and_then(|s| s.parse::<i32>().ok()) {
                        bump_map_light = v as u8;
                    }
                    i += 3;
                }
                "bumpmapangle" if body.get(i + 1).map(String::as_str) == Some("=") => {
                    if let Some(v) = body.get(i + 2).and_then(|s| s.parse::<i32>().ok()) {
                        bump_map_angle = v as u8;
                    }
                    i += 3;
                }
                "phongrange" if body.get(i + 1).map(String::as_str) == Some("=") => {
                    if let Some(v) = body.get(i + 2).and_then(|s| s.parse::<i32>().ok()) {
                        phong_range = v as u8;
                    }
                    i += 3;
                }
                "phongsize" if body.get(i + 1).map(String::as_str) == Some("=") => {
                    if let Some(v) = body.get(i + 2).and_then(|s| s.parse::<i32>().ok()) {
                        phong_size = v as u8;
                    }
                    i += 3;
                }
                "refraction" => {
                    if body.get(i + 1).map(String::as_str) == Some("=") {
                        if let Some(v) = body.get(i + 2).and_then(|s| s.parse::<i32>().ok()) {
                            warp_enabled = v != 0;
                        }
                        i += 3;
                    } else {
                        warp_enabled = true;
                        i += 1;
                    }
                }
                "bumponly" => {
                    i += 1;
                }
                "drop" => {
                    let kind_str = body.get(i + 1).map(String::as_str)?;
                    let drop_open = i + 2;
                    if body.get(drop_open).map(String::as_str) != Some("(") {
                        i += 1;
                        continue;
                    }
                    let mut d_end = drop_open + 1;
                    while d_end < body.len() && body[d_end] != ")" {
                        d_end += 1;
                    }
                    let d_body = &body[drop_open + 1..d_end];
                    let kind = match kind_str {
                        "fixeddepth" => Some(WaterDropKind::FixedDepth),
                        "phasespot" => Some(WaterDropKind::PhaseSpot),
                        "shallowspot" => Some(WaterDropKind::ShallowSpot),
                        "halfampl" => Some(WaterDropKind::HalfAmpl),
                        "randommover" => Some(WaterDropKind::RandomMover),
                        "fixedrandomspot" => Some(WaterDropKind::FixedRandomSpot),
                        "whirly" => Some(WaterDropKind::Whirly),
                        "horizontalline" => Some(WaterDropKind::HorizontalLine),
                        "verticalline" => Some(WaterDropKind::VerticalLine),
                        "diagonalline1" => Some(WaterDropKind::DiagonalLine1),
                        "diagonalline2" => Some(WaterDropKind::DiagonalLine2),
                        "horizontalosc" => Some(WaterDropKind::HorizontalOsc),
                        "verticalosc" => Some(WaterDropKind::VerticalOsc),
                        "diagonalosc1" => Some(WaterDropKind::DiagonalOsc1),
                        "diagonalosc2" => Some(WaterDropKind::DiagonalOsc2),
                        "raindrops" => Some(WaterDropKind::RainDrops),
                        "areaclamp" => Some(WaterDropKind::AreaClamp),
                        "leakytap" => Some(WaterDropKind::LeakyTap),
                        "drippytap" => Some(WaterDropKind::DrippyTap),
                        _ => None,
                    };
                    if let Some(kind) = kind {
                        let mut x_half = 0u8;
                        let mut y_half = 0u8;
                        let mut depth = 0u8;
                        let mut phase = 0u16;
                        let mut phase_step = 0u16;
                        let mut size_x = 0u8;
                        let mut size_y = 0u8;
                        let mut j = 0;
                        while j < d_body.len() {
                            if d_body.get(j + 1).map(String::as_str) == Some("=") {
                                let val = d_body.get(j + 2).map(String::as_str).unwrap_or("");
                                match d_body[j].as_str() {
                                    "x" => {
                                        if let Ok(v) = val.parse::<i32>() {
                                            x_half = (v / 2) as u8;
                                        }
                                    }
                                    "y" => {
                                        if let Ok(v) = val.parse::<i32>() {
                                            y_half = (v / 2) as u8;
                                        }
                                    }
                                    "depth" => {
                                        if let Ok(v) = val.parse::<i32>() {
                                            depth = v as u8;
                                        }
                                    }
                                    "phase" => {
                                        if let Some(p) = parse_fixed_8_8(val) {
                                            phase = p;
                                        }
                                    }
                                    "speed" => {
                                        if let Some(s) = parse_fixed_8_8(val) {
                                            phase_step = s;
                                        }
                                    }
                                    "size" => {
                                        if let Ok(v) = val.parse::<i32>() {
                                            size_x = v as u8;
                                            size_y = v as u8;
                                        }
                                    }
                                    "sizex" => {
                                        if let Ok(v) = val.parse::<i32>() {
                                            size_x = v as u8;
                                        }
                                    }
                                    "sizey" => {
                                        if let Ok(v) = val.parse::<i32>() {
                                            size_y = v as u8;
                                        }
                                    }
                                    _ => {}
                                }
                                j += 3;
                            } else {
                                j += 1;
                            }
                        }
                        drops.push(WaterDrop {
                            kind,
                            x_half,
                            y_half,
                            depth,
                            phase,
                            phase_step,
                            size_x,
                            size_y,
                        });
                    }
                    i = d_end + 1;
                }
                _ => i += 1,
            }
        }

        let (w, h) = (usize::try_from(width).ok()?, usize::try_from(height).ok()?);
        if w == 0 || h == 0 || w.checked_mul(h)? != pixels.len() {
            return None;
        }
        // RendOGL 2007e450/2007ee90 read integer RGB means at archive
        // offsets 0x60..0x6c. Compute them before procedure resampling.
        let mut sum = [0u64; 3];
        for pixel in pixels {
            for i in 0..3 { sum[i] += u64::from(pixel[i]); }
        }
        let source_mean = sum.map(|v| (v / pixels.len() as u64) as u8);
        let mut source = Vec::with_capacity(usize_tex * vsize_tex);
        for y in 0..vsize_tex {
            for x in 0..usize_tex {
                source.push(pixels[(y * h / vsize_tex) * w + x * w / usize_tex]);
            }
        }
        let sim_w = (usize_tex / 2).max(4);
        let sim_h = (vsize_tex / 2).max(4);
        let mode = if is_phong {
            WaterMode::Phong {
                bump_map_light,
                bump_map_angle,
                phong_range,
                phong_size,
                warp_enabled,
            }
        } else {
            WaterMode::Warp
        };
        let wave_lookup = match mode {
            WaterMode::Warp => build_wave_lookup(wave_amplitude),
            WaterMode::Phong {
                bump_map_light,
                bump_map_angle,
                phong_range,
                phong_size,
                warp_enabled,
            } => {
                if warp_enabled {
                    build_wave_lookup(wave_amplitude)
                } else {
                    build_phong_lookup(
                        wave_amplitude,
                        bump_map_light,
                        bump_map_angle,
                        phong_range,
                        phong_size,
                    )
                }
            }
        };
        let mut proc_inst = Self {
            name: proc_name.to_ascii_lowercase(),
            source_name: Vec::new(),
            live_time: None,
            last_tex_id: None,
            pending: 0.0,
            indexed: Vec::new(),
            warped_indices: vec![0; usize_tex * vsize_tex],
            rewarp: false,
            width: usize_tex,
            height: vsize_tex,
            sim_w,
            sim_h,
            wave_amplitude,
            frame_rate,
            mode,
            drops,
            plane_a: vec![0x80; sim_w * sim_h],
            plane_b: vec![0x80; sim_w * sim_h],
            parity: false,
            wave_lookup,
            source,
            source_mean,
            output: vec![[0; 4]; usize_tex * vsize_tex],
            rng: ProcedureRandom::new(),
            last_step: None,
        };
        let _ = proc_inst.wave_amplitude;
        proc_inst.warp_output();
        Some(proc_inst)
    }

    pub(crate) fn source_rgb(&self) -> [f32; 3] {
        self.source_mean.map(|v| f32::from(v) * (1.0 / 255.0))
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    fn step_simulation(&mut self) {
        let sw = self.sim_w;
        let sh = self.sim_h;
        let mask_x = sw - 1;
        let mask_y = sh - 1;
        let trig = shared_trig_tables();

        // Drops always address the first and second halves of each packed row.
        let (curr, prev) = (&mut self.plane_a, &mut self.plane_b);

        for drop in &mut self.drops {
            let x = usize::from(drop.x_half) & mask_x;
            let y = usize::from(drop.y_half) & mask_y;
            match drop.kind {
                WaterDropKind::FixedDepth => {
                    let idx = y * sw + x;
                    curr[idx] = drop.depth;
                    prev[idx] = drop.depth;
                }
                WaterDropKind::PhaseSpot => {
                    drop.phase = drop.phase.wrapping_add(drop.phase_step);
                    let val = trig.sin[(drop.phase >> 8) as usize];
                    let idx = y * sw + x;
                    curr[idx] = val;
                    prev[idx] = val;
                }
                WaterDropKind::ShallowSpot => {
                    drop.phase = drop.phase.wrapping_add(drop.phase_step);
                    let val = (trig.sin[(drop.phase >> 8) as usize] >> 1) + 0x40;
                    let idx = y * sw + x;
                    curr[idx] = val;
                    prev[idx] = val;
                }
                WaterDropKind::HalfAmpl => {
                    drop.phase = drop.phase.wrapping_add(drop.phase_step);
                    let val = trig.sin[(drop.phase >> 8) as usize].max(0x80);
                    let idx = y * sw + x;
                    curr[idx] = val;
                    prev[idx] = val;
                }
                WaterDropKind::RandomMover => {
                    let rx0 = (self.rng.next_word() & 3) as i32;
                    let rx1 = (self.rng.next_word() & 3) as i32;
                    let ry0 = (self.rng.next_word() & 3) as i32;
                    let ry1 = (self.rng.next_word() & 3) as i32;
                    let speed = ((drop.phase_step >> 8) as u8 as i8) as i32;
                    let idx = y * sw + x;
                    drop.x_half = ((i32::from(drop.x_half) + (rx1 - rx0) * speed) & (mask_x as i32)) as u8;
                    drop.y_half = ((i32::from(drop.y_half) + (ry1 - ry0) * speed) & (mask_y as i32)) as u8;
                    curr[idx] = drop.depth;
                    prev[idx] = drop.depth.wrapping_neg();
                }
                WaterDropKind::FixedRandomSpot => {
                    let c = self.rng.next_word() as u8;
                    let p = self.rng.next_word() as u8;
                    let idx = y * sw + x;
                    curr[idx] = c;
                    prev[idx] = p;
                }
                WaterDropKind::Whirly => {
                    drop.phase = drop.phase.wrapping_add(drop.phase_step);
                    let phase_hi = (drop.phase >> 8) as usize;
                    let ox = (f32::from(trig.cos[phase_hi]) * f32::from(drop.size_x) * (-1.0 / 255.0)).trunc() as i32;
                    let oy = (f32::from(trig.sin[phase_hi]) * f32::from(drop.size_y) * (-1.0 / 255.0)).trunc() as i32;
                    let px = (i32::from(drop.x_half) - ox) as usize & mask_x;
                    let py = (i32::from(drop.y_half) - oy) as usize & mask_y;
                    let idx = py * sw + px;
                    curr[idx] = drop.depth;
                    prev[idx] = drop.depth;
                }
                WaterDropKind::HorizontalLine => {
                    let count = (usize::from(drop.size_x) >> 1) + 1;
                    let row = y * sw;
                    for step in 0..count {
                        let px = (x + step) & mask_x;
                        curr[row + px] = drop.depth;
                        prev[row + px] = drop.depth;
                    }
                }
                WaterDropKind::VerticalLine => {
                    let count = (usize::from(drop.size_y) >> 1) + 1;
                    for step in 0..count {
                        let py = (y + step) & mask_y;
                        curr[py * sw + x] = drop.depth;
                        prev[py * sw + x] = drop.depth;
                    }
                }
                WaterDropKind::DiagonalLine1 => {
                    let count = (usize::from(drop.size_x) >> 1) + 1;
                    for step in 0..count {
                        let px = x.wrapping_sub(step) & mask_x;
                        let py = (y + step) & mask_y;
                        curr[py * sw + px] = drop.depth;
                        prev[py * sw + px] = drop.depth;
                    }
                }
                WaterDropKind::DiagonalLine2 => {
                    let count = (usize::from(drop.size_x) >> 1) + 1;
                    for step in 0..count {
                        let px = (x + step) & mask_x;
                        let py = (y + step) & mask_y;
                        curr[py * sw + px] = drop.depth;
                        prev[py * sw + px] = drop.depth;
                    }
                }
                WaterDropKind::HorizontalOsc => {
                    drop.phase = drop.phase.wrapping_add(drop.phase_step);
                    let val = trig.sin[(drop.phase >> 8) as usize];
                    let count = (usize::from(drop.size_x) >> 1) + 1;
                    let row = y * sw;
                    for step in 0..count {
                        let px = (x + step) & mask_x;
                        curr[row + px] = val;
                        prev[row + px] = val;
                    }
                }
                WaterDropKind::VerticalOsc => {
                    drop.phase = drop.phase.wrapping_add(drop.phase_step);
                    let val = trig.sin[(drop.phase >> 8) as usize];
                    let count = (usize::from(drop.size_y) >> 1) + 1;
                    for step in 0..count {
                        let py = (y + step) & mask_y;
                        curr[py * sw + x] = val;
                        prev[py * sw + x] = val;
                    }
                }
                WaterDropKind::DiagonalOsc1 => {
                    drop.phase = drop.phase.wrapping_add(drop.phase_step);
                    let val = trig.sin[(drop.phase >> 8) as usize];
                    let count = (usize::from(drop.size_x) >> 1) + 2;
                    for step in 0..count {
                        let px = x.wrapping_sub(step) & mask_x;
                        let py = (y + step) & mask_y;
                        curr[py * sw + px] = val;
                        prev[py * sw + px] = val;
                    }
                }
                WaterDropKind::DiagonalOsc2 => {
                    drop.phase = drop.phase.wrapping_add(drop.phase_step);
                    let val = trig.sin[(drop.phase >> 8) as usize];
                    let count = (usize::from(drop.size_x) >> 1) + 1;
                    for step in 0..count {
                        let px = (x + step) & mask_x;
                        let py = (y + step) & mask_y;
                        curr[py * sw + px] = val;
                        prev[py * sw + px] = val;
                    }
                }
                WaterDropKind::RainDrops => {
                    if (self.rng.next_word() & 0xf) == 0 {
                        let ry_r = (self.rng.next_word() & 0xff) as i32;
                        let rx_r = (self.rng.next_word() & 0xff) as i32;
                        let py = (((i32::from(drop.size_y) * ry_r) >> 8) + i32::from(drop.y_half)) as usize & mask_y;
                        let px = (((i32::from(drop.size_x) * rx_r) >> 8) + i32::from(drop.x_half)) as usize & mask_x;
                        let idx = py * sw + px;
                        curr[idx] = drop.depth;
                        prev[idx] = drop.depth.wrapping_neg();
                    }
                }
                WaterDropKind::AreaClamp => {
                    let cw = usize::from(drop.size_x) >> 1;
                    let ch = usize::from(drop.size_y) >> 1;
                    for dy in 0..ch {
                        let py = (y + dy) & mask_y;
                        for dx in 0..cw {
                            let px = (x + dx) & mask_x;
                            curr[py * sw + px] = drop.depth;
                            prev[py * sw + px] = drop.depth;
                        }
                    }
                }
                WaterDropKind::LeakyTap => {
                    drop.phase = drop.phase.wrapping_add(drop.phase_step);
                    if drop.phase <= drop.phase_step {
                        let idx = y * sw + x;
                        curr[idx] = drop.depth;
                        prev[idx] = drop.depth.wrapping_neg();
                    }
                }
                WaterDropKind::DrippyTap => {
                    drop.phase = drop.phase.wrapping_add(drop.phase_step);
                    if drop.phase <= drop.phase_step {
                        drop.phase = self.rng.next_word() as u16;
                        let idx = y * sw + x;
                        curr[idx] = drop.depth;
                        prev[idx] = drop.depth.wrapping_neg();
                    }
                }
            }
        }

        // The odd kernel writes B from the four corners of A starting at
        // (x,y); the even kernel reverses the half-cell shift (2008e3b4/2008e000).
        self.parity = !self.parity;
        let (src, dst, delta) = if self.parity {
            (curr, prev, 1)
        } else {
            (prev, curr, -1)
        };
        for sy in 0..sh {
            let mid = sy * sw;
            let other = (sy.wrapping_add_signed(delta) & mask_y) * sw;
            for sx in 0..sw {
                let nx = sx.wrapping_add_signed(delta) & mask_x;
                let sum4 = i32::from(src[mid + sx]) + i32::from(src[mid + nx])
                    + i32::from(src[other + sx]) + i32::from(src[other + nx]);
                let raw = sum4 - 2 * i32::from(dst[mid + sx]);
                dst[mid + sx] = (raw >> 1).clamp(0, 255) as u8;
            }
        }
    }

    fn warp_output(&mut self) {
        let w = self.width;
        let sw = self.sim_w;
        let (curr, x_offset, y_offset) = if self.parity {
            (&self.plane_a, 1, self.height - 1)
        } else {
            (&self.plane_b, 2, 0)
        };
        let phong = matches!(self.mode, WaterMode::Phong { warp_enabled: false, .. });
        // Average vertically first. Horizontal sums index the table directly.
        for sy in 0..self.sim_h {
            let top = sy * sw;
            let bottom = ((sy + 1) & (self.sim_h - 1)) * sw;
            let gradients = |x: usize| {
                let l = x.wrapping_sub(1) & (sw - 1);
                let r = (x + 1) & (sw - 1);
                [top, bottom].map(|row| i32::from(curr[row + r]) - i32::from(curr[row + l]))
            };
            let mut left = gradients(0);
            for sx in 0..sw {
                let right = gradients(sx + 1);
                let [a, b] = left;
                let c = (a + b) >> 1;
                let d = (right[0] + right[1]) >> 1;
                left = right;
                for (dy, slopes) in [[2 * a, a + right[0]], [2 * c, c + d]].into_iter().enumerate() {
                    let row = ((sy * 2 + dy + y_offset) & (self.height - 1)) * w;
                    for (dx, slope) in slopes.into_iter().enumerate() {
                        let x = (sx * 2 + dx + x_offset) & (w - 1);
                        let value = self.wave_lookup[(512 + slope) as usize];
                        self.output[row + x] = if phong {
                            let [r, g, b, alpha] = self.source[row + x];
                            [r.saturating_add(value), g.saturating_add(value), b.saturating_add(value), alpha]
                        } else {
                            let src = x.wrapping_add_signed(value as i8 as isize) & (w - 1);
                            if !self.indexed.is_empty() {
                                self.warped_indices[row + x] = self.indexed[row + src];
                            }
                            self.source[row + src]
                        };
                    }
                }
            }
        }
    }

    #[cfg(test)]
    fn warp_scalar(&mut self) {
        let w = self.width;
        let h = self.height;
        let sw = self.sim_w;
        let sh = self.sim_h;
        let mask_x = sw - 1;
        let mask_y = sh - 1;
        let w_mask = w - 1;
        let curr = if self.parity { &self.plane_a } else { &self.plane_b };
        let is_phong_add = matches!(
            self.mode,
            WaterMode::Phong {
                warp_enabled: false,
                ..
            }
        );

        for y in 0..h {
            let v = y + usize::from(self.parity);
            let sy = (v >> 1) & mask_y;
            let sy1 = (sy + 1) & mask_y;
            let fy = (v & 1) as i32;
            let row_off = y * w;
            for x in 0..w {
                let u = x + w - 2 + usize::from(self.parity);
                let sx = (u >> 1) & mask_x;
                let sx_prev = sx.wrapping_sub(1) & mask_x;
                let sx_next = (sx + 1) & mask_x;
                let sx_next2 = (sx + 2) & mask_x;
                let d00 = i32::from(curr[sy * sw + sx_next]) - i32::from(curr[sy * sw + sx_prev]);
                let d10 = i32::from(curr[sy * sw + sx_next2]) - i32::from(curr[sy * sw + sx]);
                let d01 = i32::from(curr[sy1 * sw + sx_next]) - i32::from(curr[sy1 * sw + sx_prev]);
                let d11 = i32::from(curr[sy1 * sw + sx_next2]) - i32::from(curr[sy1 * sw + sx]);
                let left = d00 + (((d01 - d00) * fy) >> 1);
                let right = d10 + (((d11 - d10) * fy) >> 1);
                let lookup_idx = (512 + left + if u & 1 == 0 { left } else { right }) as usize;
                let val = self.wave_lookup[lookup_idx];
                if is_phong_add {
                    let src = self.source[row_off + x];
                    self.output[row_off + x] = [
                        src[0].saturating_add(val),
                        src[1].saturating_add(val),
                        src[2].saturating_add(val),
                        src[3],
                    ];
                } else {
                    let disp = i32::from(val as i8);
                    let src_x = ((x as i32 + disp) as usize) & w_mask;
                    self.output[row_off + x] = self.source[row_off + src_x];
                }
            }
        }
    }

    pub(crate) fn set_indices(&mut self, indices: Vec<u8>) {
        if indices.len() == self.output.len() { self.indexed = indices; }
    }

    /// RendOGL 20003580: a changed source can consume one pending update
    /// at the same material time, otherwise it only rewarps the new source.
    pub(crate) fn bind_live(&mut self, time: f32, rng: &mut ProcedureRandom) {
        let interval = 1.0 / self.frame_rate.clamp(0.01, 100.0);
        let elapsed = match self.live_time.replace(time) {
            Some(last) => (time - last).max(0.0),
            None => 2.0 * interval,
        };
        self.rewarp = elapsed == 0.0;
        self.pending += elapsed;
        if self.pending >= interval {
            self.rewarp = false;
            std::mem::swap(&mut self.rng, rng);
            self.step_simulation();
            std::mem::swap(&mut self.rng, rng);
            self.pending = (self.pending - interval).min(interval);
        }
    }

    /// RendOGL 200032f0 + 200034a0: binding the same texture handle at the same
    /// material timestamp is a no-op (neither steps the simulation nor rewarps).
    pub(crate) fn bind_live_for_texture(
        &mut self,
        time: f32,
        tex_id: u32,
        rng: &mut ProcedureRandom,
    ) -> bool {
        if self.live_time == Some(time) && self.last_tex_id == Some(tex_id) {
            return false;
        }
        self.last_tex_id = Some(tex_id);
        self.bind_live(time, rng);
        true
    }

    pub(crate) fn rebind_source(&mut self, other: Option<&mut Self>) -> &[[u8; 4]] {
        self.rewarp = true;
        self.warp_live(other)
    }

    pub(crate) fn rebind_source_for_texture(
        &mut self,
        tex_id: u32,
        other: Option<&mut Self>,
    ) -> &[[u8; 4]] {
        self.last_tex_id = Some(tex_id);
        self.rebind_source(other)
    }

    pub(crate) fn warp_live(&mut self, other: Option<&mut Self>) -> &[[u8; 4]] {
        // 200058b0 calls 20005730 even when the kernel is skipped. The
        // in-place buffer now contains indices from the previous source.
        if self.rewarp && self.mode == WaterMode::Warp && !self.indexed.is_empty() {
            let (src, indices) = other.as_ref().map_or((&self.source, &self.indexed),
                |p| (&p.source, &p.indexed));
            if !indices.is_empty() {
                for (i, offset) in self.warped_indices.iter_mut().enumerate() {
                    let j = (i & !(self.width - 1)) | ((i + usize::from(*offset)) & (self.width - 1));
                    *offset = indices[j];
                    self.output[i] = src[j];
                }
                return &self.output;
            }
        }
        if let Some(other) = other {
            std::mem::swap(&mut self.source, &mut other.source);
            std::mem::swap(&mut self.indexed, &mut other.indexed);
            self.warp_output();
            std::mem::swap(&mut self.source, &mut other.source);
            std::mem::swap(&mut self.indexed, &mut other.indexed);
        } else {
            self.warp_output();
        }
        &self.output
    }

    /// Advance at `frame_rate` Hz matching `StepTextureProcedureOnSchedule` (`0x20003580`).
    pub fn advance(&mut self, time: f32) -> Option<&[[u8; 4]]> {
        if !time.is_finite() || time < 0.0 {
            return None;
        }
        let rate = self.frame_rate.clamp(0.01, 100.0);
        let step = (f64::from(time) * f64::from(rate)).floor() as u64;
        if let Some(prev) = self.last_step {
            if step <= prev {
                return None;
            }
            // A late bind advances once. Discard elapsed slots so a culled
            // surface does not run several wave updates when it reappears.
            self.step_simulation();
        }
        self.last_step = Some(step);
        self.warp_output();
        Some(&self.output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liquid_tint_matches_archive_before_resampling() {
        let script = b"TexProcedure 'Water::Test' ( USize = 8 VSize = 8 FrameRate = 25 )";
        let p = WaterProcedure::from_named_script(script, "water::test", 3, 1,
            &[[0; 4], [0; 4], [254, 5, 1, 255]]).unwrap();
        assert_eq!(p.source_mean, [84, 1, 0]);
        let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let path = std::fs::read_dir(std::path::Path::new(&dir).join("Textures")).unwrap()
            .flatten().find(|f| f.file_name().eq_ignore_ascii_case("liquids.stx")).unwrap().path();
        let bytes = std::fs::read(path).unwrap();
        let pack = crate::renderer::formats::resource::ResourceArchive::parse(&bytes).unwrap();
        for name in ["w01blue01", "w02green01", "w03yell01"] {
            let raw = pack.read(name.as_bytes(), 4194304).unwrap().unwrap();
            let tex = pack.load_texture_source(name.as_bytes(), 4194304).unwrap().unwrap();
            let p = WaterProcedure::from_named_script(script, "water::test", tex.width, tex.height, &tex.pixels).unwrap();
            let stored = [96, 100, 104].map(|i| u32::from_le_bytes(raw[i..i+4].try_into().unwrap()));
            assert_eq!(p.source_mean.map(u32::from), stored, "{name}");
        }
    }

    #[test]
    fn water_impulse_wraps_across_staggered_planes() {
        let script = b"TexProcedure 'Water::Test' ( USize = 8 VSize = 8 )";
        let mut p = WaterProcedure::from_named_script(script, "water::test", 8, 8,
            &[[0; 4]; 64]).unwrap();
        p.plane_a[0] = 192;
        p.step_simulation();
        assert_eq!(p.plane_b, [
            160, 128, 128, 160,
            128, 128, 128, 128,
            128, 128, 128, 128,
            160, 128, 128, 160,
        ]);
        p.step_simulation();
        assert_eq!(p.plane_a, [
            128, 160, 128, 160,
            160, 144, 128, 144,
            128, 128, 128, 128,
            160, 144, 128, 144,
        ]);
    }

    #[test]
    fn water_blocks_match_scalar() {
        for kind in ["water", "waterphong"] {
            for (w, h) in [(8, 8), (32, 16), (128, 128), (256, 64)] {
                let name = format!("{kind}::test");
                let script = format!("TexProcedure '{name}' ( USize = {w} VSize = {h} WaveAmplitude = 200 FrameRate = 25 Refraction = 0 Drop 'FixedDepth' ( X = 1 Y = 1 Depth = 10 ) )");
                let pixels: Vec<_> = (0..w*h).map(|i| [i as u8, (i*37) as u8, 231, (i*7) as u8]).collect();
                let mut p = WaterProcedure::from_named_script(script.as_bytes(), &name, w, h, &pixels).unwrap();
                for parity in [false, true] {
                    p.parity = parity;
                    for (i, v) in p.plane_a.iter_mut().chain(&mut p.plane_b).enumerate() {
                        *v = (i.wrapping_mul(2654435761) >> 16) as u8;
                    }
                    p.warp_scalar();
                    let expected = p.output.clone();
                    p.output.fill([0; 4]);
                    p.warp_output();
                    assert_eq!(p.output, expected);
                }
            }
        }
    }

    #[test]
    #[ignore = "release microbenchmark; run with --ignored --nocapture"]
    fn benchmark_water_warp() {
        let script = b"TexProcedure 'Water::Test' ( USize = 128 VSize = 128 WaveAmplitude = 200 FrameRate = 25 )";
        let mut p = WaterProcedure::from_named_script(script, "water::test", 128, 128,
            &vec![[123; 4]; 128 * 128]).unwrap();
        for (i, v) in p.plane_a.iter_mut().chain(&mut p.plane_b).enumerate() {
            *v = (i.wrapping_mul(2654435761) >> 16) as u8;
        }
        for warp in [WaterProcedure::warp_scalar, WaterProcedure::warp_output] {
            let start = std::time::Instant::now();
            for _ in 0..2000 {
                warp(std::hint::black_box(&mut p));
                std::hint::black_box(&p.output);
            }
            eprintln!("128x128 warp: {:?}/frame", start.elapsed() / 2000);
        }
    }

    #[test]
    fn shared_water_reuses_indexed_output_when_second_bind_skips_step() {
        let script = b"TexProcedure 'Water::Test' ( USize = 8 VSize = 8 FrameRate = 30 )";
        let make = || WaterProcedure::from_named_script(script, "water::test", 8, 8,
            &std::array::from_fn::<_, 64, _>(|i| [i as u8; 4])).unwrap();
        let mut a = make();
        let mut b = make();
        a.set_indices(vec![3; 64]);
        b.set_indices(vec![0; 64]);
        let mut rng = ProcedureRandom::live();
        for _ in 0..2 {
            a.bind_live(1.0, &mut rng);
            a.warp_live(None);
        }
        assert!(!a.parity);
        a.bind_live(1.05, &mut rng);
        assert!(a.parity);
        a.warp_live(None);
        a.bind_live(1.05, &mut rng);
        assert!(a.parity);
        let pixels = a.warp_live(Some(&mut b));
        assert_eq!(pixels[0], [3; 4]);
        assert_eq!(pixels[7], [2; 4]);
        // A second view switches back to the first source at the same time.
        // Its offsets now come from the second source's zero indices.
        assert_eq!(a.rebind_source(None)[7], [7; 4]);
        assert_eq!(a.rebind_source(Some(&mut b))[7], [2; 4]);
        assert!(a.parity);
    }

    #[test]
    fn bind_live_for_texture_skips_same_texture_at_same_timestamp() {
        let script = b"TexProcedure 'Water::Test' ( USize = 8 VSize = 8 FrameRate = 30 Drop 'RandomMover' ( X = 4 Y = 4 Speed = 1 Depth = 3 ) )";
        let make = || WaterProcedure::from_named_script(script, "water::test", 8, 8, &[[0; 4]; 64]).unwrap();
        let mut p = make();
        let mut control = make();
        let mut rng = ProcedureRandom::live();
        let mut control_rng = ProcedureRandom::live();

        assert!(p.bind_live_for_texture(1.0, 10, &mut rng));
        assert!(p.bind_live_for_texture(1.05, 10, &mut rng));
        assert!(control.bind_live_for_texture(1.0, 10, &mut control_rng));
        assert!(control.bind_live_for_texture(1.05, 10, &mut control_rng));

        let parity_before = p.parity;
        assert!(!p.bind_live_for_texture(1.05, 10, &mut rng));
        assert_eq!(p.parity, parity_before);
        assert!(!p.rewarp);
        assert_eq!(rng.next_word(), control_rng.next_word());

        assert!(p.bind_live_for_texture(1.05, 20, &mut rng));
        assert_ne!(p.parity, parity_before);
        assert!(!p.rewarp);
    }

    #[test]
    fn water_late_bind_steps_once() {
        let script = b"TexProcedure 'Water::Test' ( USize = 8 VSize = 8 FrameRate = 25 )";
        let mut p = WaterProcedure::from_named_script(script, "water::test", 8, 8,
            &[[0; 4]; 64]).unwrap();
        p.advance(0.0).unwrap();
        let initial = p.parity;
        p.advance(2.0).unwrap();
        assert_ne!(p.parity, initial);
        assert!(p.advance(2.001).is_none());
        p.advance(2.05).unwrap();
        assert_eq!(p.parity, initial);
    }

    #[test]
    fn water_pattern01_parses_and_warps_shipped_texture() {
        let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else {
            return;
        };
        let dir = std::path::Path::new(&dir);
        let script = std::fs::read(dir.join("Effectors/basic/special_procedures.ses")).unwrap();
        let textures = dir.join("Textures");
        let tex = crate::renderer::formats::resource::load_named_texture_source(
            &textures,
            b"t50/wyell01",
            64 * 1024 * 1024,
            4 * 1024 * 1024,
        )
        .unwrap();
        let mut proc_inst = WaterProcedure::from_named_script(
            &script,
            "water::pattern01",
            tex.width,
            tex.height,
            &tex.pixels,
        )
        .expect("Water::Pattern01 must parse");
        let f0 = proc_inst.advance(0.0).unwrap().to_vec();
        assert_eq!(f0.len(), 128 * 128);
        assert!(proc_inst.advance(0.001).is_none());
        let f1 = proc_inst.advance(0.1).unwrap().to_vec();
        assert_ne!(f0, f1);
    }

    #[test]
    fn shipped_liquid_and_bump_procedures_parse_and_advance() {
        let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else {
            return;
        };
        let dir = std::path::Path::new(&dir);
        let pixels = vec![[128u8, 128, 128, 255]; 128 * 128];
        let special = std::fs::read(dir.join("Effectors/basic/special_procedures.ses")).unwrap();
        let liquid = std::fs::read(dir.join("Effectors/basic/liquid_procedures.ses")).unwrap();
        let bump = std::fs::read(dir.join("Effectors/basic/liquid_procedures_bump.ses")).unwrap();

        for (script, names) in [
            (&special, &["water::proforpool01"][..]),
            (
                &liquid,
                &[
                    "water::pacific01",
                    "water::pacific02",
                    "water::lightrain01",
                    "water::heavyrain01",
                    "water::swamp01",
                    "water::noisy01",
                    "water::noisy02",
                    "water::lava01",
                ][..],
            ),
            (
                &bump,
                &[
                    "waterphong::pacific01_bump",
                    "waterphong::pacific02_bump",
                    "waterphong::lightrain01_bump",
                    "waterphong::heavyrain01_bump",
                    "waterphong::swamp01_bump",
                    "waterphong::noisy01_bump",
                    "waterphong::noisy02_bump",
                ][..],
            ),
        ] {
            for name in names {
                let mut p = WaterProcedure::from_named_script(script, name, 128, 128, &pixels)
                    .unwrap_or_else(|| panic!("{name} must parse"));
                assert!(p.advance(0.0).is_some());
                assert!(p.advance(0.1).is_some());
            }
        }
    }

    #[test]
    fn water_phong_adds_highlights_without_warping_when_refraction_zero() {
        let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else {
            return;
        };
        let dir = std::path::Path::new(&dir);
        let bump = std::fs::read(dir.join("Effectors/basic/liquid_procedures_bump.ses")).unwrap();
        // Distinct left/right colors so warping would shift colors, while Phong only adds brightness.
        let mut pixels = vec![[10u8, 20, 30, 200]; 128 * 128];
        for y in 0..128 {
            for x in 64..128 {
                pixels[y * 128 + x] = [40, 50, 60, 200];
            }
        }
        let mut p = WaterProcedure::from_named_script(
            &bump,
            "waterphong::pacific02_bump",
            128,
            128,
            &pixels,
        )
        .unwrap();
        let mut out = p.advance(0.0).unwrap().to_vec();
        for t in 1..20 {
            if let Some(next) = p.advance(t as f32 * 0.05) {
                out = next.to_vec();
            }
        }
        // Alpha is preserved, and brightness is >= source (saturating add).
        assert!(out.iter().all(|px| px[3] == 200));
        assert!(out.iter().zip(pixels.iter()).any(|(o, s)| o[0] > s[0]));
    }
}
