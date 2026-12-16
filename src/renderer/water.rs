//! Bounded reconstruction of RendOGL's `CWaterProcedure` (`TexProcedure 'Water::*'`).
//! Simulates a 2D half-resolution heightfield with `RandomMover` / spot drops
//! and warps the source texture horizontally like `WarpWaterSourceTexture` (`0x20005730`).
use super::formats::effector::tokenize_effector_script;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaterDropKind {
    FixedDepth,
    PhaseSpot,
    ShallowSpot,
    HalfAmpl,
    RandomMover,
    HorizontalLine,
    RainDrops,
    Whirly,
}

#[derive(Clone, Debug)]
struct WaterDrop {
    kind: WaterDropKind,
    x: i32,
    y: i32,
    depth: i8,
    phase: u16,
    phase_step: u16,
    speed: i32,
    size_x: i32,
    size_y: i32,
}

struct WaterRandom {
    words: [u32; 64],
    index: usize,
}

impl WaterRandom {
    fn new() -> Self {
        let mut seed = 1u32;
        let mut next_byte = || {
            seed = seed.wrapping_mul(214_013).wrapping_add(2_531_011);
            ((seed >> 16) & 0xff) as u32
        };
        let mut words = [0u32; 64];
        for word in &mut words {
            *word = next_byte()
                | (next_byte() << 8)
                | (next_byte() << 16)
                | (next_byte() << 24);
        }
        Self { words, index: 0 }
    }

    fn next_u32(&mut self) -> u32 {
        let src = (self.index.wrapping_sub(32)) & 63;
        self.index = (self.index + 1) & 63;
        let val = self.words[src];
        self.words[self.index] ^= val;
        val
    }
}

pub struct WaterProcedure {
    width: usize,
    height: usize,
    sim_w: usize,
    sim_h: usize,
    wave_amplitude: i32,
    frame_rate: f32,
    drops: Vec<WaterDrop>,
    plane_a: Vec<i32>,
    plane_b: Vec<i32>,
    parity: bool,
    source: Vec<[u8; 4]>,
    output: Vec<[u8; 4]>,
    rng: WaterRandom,
    last_step: Option<u64>,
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
        let mut wave_amplitude = 200i32;
        let mut frame_rate = 30.0f32;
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
                        wave_amplitude = v;
                    }
                    i += 3;
                }
                "framerate" if body.get(i + 1).map(String::as_str) == Some("=") => {
                    if let Some(v) = body.get(i + 2).and_then(|s| s.parse::<f32>().ok()) {
                        if v.is_finite() && v > 0.0 {
                            frame_rate = v;
                        }
                    }
                    i += 3;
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
                        "horizontalline" => Some(WaterDropKind::HorizontalLine),
                        "raindrops" => Some(WaterDropKind::RainDrops),
                        "whirly" => Some(WaterDropKind::Whirly),
                        _ => None,
                    };
                    if let Some(kind) = kind {
                        let mut x = 0i32;
                        let mut y = 0i32;
                        let mut depth = 3i8;
                        let mut phase = 0u16;
                        let mut phase_step = 256u16;
                        let mut speed = 1i32;
                        let mut size_x = 128i32;
                        let mut size_y = 128i32;
                        let mut j = 0;
                        while j < d_body.len() {
                            if d_body.get(j + 1).map(String::as_str) == Some("=") {
                                let val = d_body.get(j + 2).map(String::as_str).unwrap_or("");
                                match d_body[j].as_str() {
                                    "x" => {
                                        if let Ok(v) = val.parse::<i32>() {
                                            x = v / 2;
                                        }
                                    }
                                    "y" => {
                                        if let Ok(v) = val.parse::<i32>() {
                                            y = v / 2;
                                        }
                                    }
                                    "depth" => {
                                        if let Ok(v) = val.parse::<i32>() {
                                            depth = v as i8;
                                        }
                                    }
                                    "phase" => {
                                        if let Ok(v) = val.parse::<f32>() {
                                            phase = ((v * 256.0) as i32) as u16;
                                        }
                                    }
                                    "speed" => {
                                        if let Ok(v) = val.parse::<f32>() {
                                            speed = v.round() as i32;
                                            phase_step = ((v * 256.0) as i32) as u16;
                                        }
                                    }
                                    "size" => {
                                        if let Ok(v) = val.parse::<i32>() {
                                            size_x = v;
                                            size_y = v;
                                        }
                                    }
                                    "sizex" => {
                                        if let Ok(v) = val.parse::<i32>() {
                                            size_x = v;
                                        }
                                    }
                                    "sizey" => {
                                        if let Ok(v) = val.parse::<i32>() {
                                            size_y = v;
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
                            x,
                            y,
                            depth,
                            phase,
                            phase_step,
                            speed,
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
        let mut source = Vec::with_capacity(usize_tex * vsize_tex);
        for y in 0..vsize_tex {
            for x in 0..usize_tex {
                source.push(pixels[(y * h / vsize_tex) * w + x * w / usize_tex]);
            }
        }
        let sim_w = (usize_tex / 2).max(4);
        let sim_h = (vsize_tex / 2).max(4);
        let mut proc_inst = Self {
            width: usize_tex,
            height: vsize_tex,
            sim_w,
            sim_h,
            wave_amplitude,
            frame_rate,
            drops,
            plane_a: vec![0; sim_w * sim_h],
            plane_b: vec![0; sim_w * sim_h],
            parity: false,
            source,
            output: vec![[0; 4]; usize_tex * vsize_tex],
            rng: WaterRandom::new(),
            last_step: None,
        };
        // Warm up a few frames so frame 0 already shows ripples.
        for _ in 0..16 {
            proc_inst.step_simulation();
        }
        proc_inst.warp_output();
        Some(proc_inst)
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

        let (curr, prev) = if self.parity {
            (&mut self.plane_b, &mut self.plane_a)
        } else {
            (&mut self.plane_a, &mut self.plane_b)
        };

        for drop in &mut self.drops {
            match drop.kind {
                WaterDropKind::RandomMover => {
                    let rx0 = (self.rng.next_u32() & 3) as i32;
                    let rx1 = (self.rng.next_u32() & 3) as i32;
                    let ry0 = (self.rng.next_u32() & 3) as i32;
                    let ry1 = (self.rng.next_u32() & 3) as i32;
                    drop.x = (drop.x + (rx1 - rx0) * drop.speed) & (mask_x as i32);
                    drop.y = (drop.y + (ry1 - ry0) * drop.speed) & (mask_y as i32);
                    // RendOGL stores u8 `depth` vs `0x80` neutral (so depth=3 is -125).
                    let val = i32::from(drop.depth as u8) - 128;
                    let idx = (drop.y as usize) * sw + (drop.x as usize);
                    curr[idx] = val;
                    prev[idx] = -val;
                }
                WaterDropKind::FixedDepth => {
                    let val = i32::from(drop.depth as u8) - 128;
                    let idx = (drop.y as usize & mask_y) * sw + (drop.x as usize & mask_x);
                    curr[idx] = val;
                    prev[idx] = val;
                }
                WaterDropKind::HorizontalLine => {
                    let val = i32::from(drop.depth as u8) - 128;
                    let count = ((drop.size_x.max(0) >> 1) + 1) as usize;
                    let py = (drop.y as usize & mask_y) * sw;
                    for step in 0..count {
                        let px = (drop.x as usize + step) & mask_x;
                        curr[py + px] = val;
                        prev[py + px] = val;
                    }
                }
                WaterDropKind::RainDrops => {
                    if (self.rng.next_u32() & 0xf) == 0 {
                        let val = i32::from(drop.depth as u8) - 128;
                        let ry = ((drop.size_y.max(0) * (self.rng.next_u32() & 0xff) as i32) >> 9)
                            + drop.y;
                        let rx = ((drop.size_x.max(0) * (self.rng.next_u32() & 0xff) as i32) >> 9)
                            + drop.x;
                        let idx = (ry as usize & mask_y) * sw + (rx as usize & mask_x);
                        curr[idx] = val;
                        prev[idx] = -val;
                    }
                }
                WaterDropKind::Whirly => {
                    drop.phase = drop.phase.wrapping_add(drop.phase_step);
                    let angle = f32::from(drop.phase >> 8) * (std::f32::consts::TAU / 256.0);
                    let ox = (angle.cos() * (drop.size_x as f32 * 0.25)).round() as i32;
                    let oy = (angle.sin() * (drop.size_y as f32 * 0.25)).round() as i32;
                    let val = i32::from(drop.depth as u8) - 128;
                    let idx = ((drop.y - oy) as usize & mask_y) * sw
                        + ((drop.x - ox) as usize & mask_x);
                    curr[idx] = val;
                    prev[idx] = val;
                }
                WaterDropKind::PhaseSpot
                | WaterDropKind::ShallowSpot
                | WaterDropKind::HalfAmpl => {
                    drop.phase = drop.phase.wrapping_add(drop.phase_step);
                    let angle = f32::from(drop.phase >> 8) * (std::f32::consts::TAU / 256.0);
                    let mut val = (angle.sin() * 127.0) as i32;
                    if drop.kind == WaterDropKind::ShallowSpot {
                        val /= 2;
                    } else if drop.kind == WaterDropKind::HalfAmpl {
                        val = val.max(0);
                    }
                    let idx = (drop.y as usize & mask_y) * sw + (drop.x as usize & mask_x);
                    curr[idx] = val;
                    prev[idx] = val;
                }
            }
        }

        for sy in 0..sh {
            let up = ((sy.wrapping_sub(1)) & mask_y) * sw;
            let mid = sy * sw;
            let dn = ((sy + 1) & mask_y) * sw;
            for sx in 0..sw {
                let lf = (sx.wrapping_sub(1)) & mask_x;
                let rt = (sx + 1) & mask_x;
                let sum = prev[mid + lf] + prev[mid + rt] + prev[up + sx] + prev[dn + sx];
                let mut next = (sum >> 1) - curr[mid + sx];
                next -= next >> 5;
                curr[mid + sx] = next.clamp(-128, 127);
            }
        }
        self.parity = !self.parity;
    }

    fn warp_output(&mut self) {
        let w = self.width;
        let h = self.height;
        let sw = self.sim_w;
        let sh = self.sim_h;
        let mask_x = sw - 1;
        let mask_y = sh - 1;
        let w_mask = w - 1;
        let curr = if self.parity { &self.plane_b } else { &self.plane_a };

        for y in 0..h {
            let sy = (y >> 1) & mask_y;
            let sy1 = (sy + 1) & mask_y;
            let fy = (y & 1) as i32;
            let row_off = y * w;
            for x in 0..w {
                let sx = (x >> 1) & mask_x;
                let sx_prev = sx.wrapping_sub(1) & mask_x;
                let sx_next = (sx + 1) & mask_x;
                let sx_next2 = (sx + 2) & mask_x;
                let d00 = curr[sy * sw + sx_next] - curr[sy * sw + sx_prev];
                let d10 = curr[sy * sw + sx_next2] - curr[sy * sw + sx];
                let d01 = curr[sy1 * sw + sx_next] - curr[sy1 * sw + sx_prev];
                let d11 = curr[sy1 * sw + sx_next2] - curr[sy1 * sw + sx];
                let fx = (x & 1) as i32;
                let top = d00 + (((d10 - d00) * fx) >> 1);
                let bot = d01 + (((d11 - d01) * fx) >> 1);
                let slope = top + (((bot - top) * fy) >> 1);
                let disp = (slope * self.wave_amplitude) >> 10;
                let src_x = ((x as i32 + disp) as usize) & w_mask;
                self.output[row_off + x] = self.source[row_off + src_x];
            }
        }
    }

    /// Advance at `frame_rate` Hz without accumulating unbounded catch-up work.
    pub fn advance(&mut self, time: f32) -> Option<&[[u8; 4]]> {
        if !time.is_finite() || time < 0.0 {
            return None;
        }
        let step = (time as f64 * f64::from(self.frame_rate)).floor() as u64;
        if let Some(prev) = self.last_step {
            if step <= prev {
                return None;
            }
            let delta = (step - prev).min(4);
            for _ in 0..delta {
                self.step_simulation();
            }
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
            for &name in names {
                let mut p = WaterProcedure::from_named_script(script, name, 128, 128, &pixels)
                    .unwrap_or_else(|| panic!("failed to parse {name}"));
                assert!(p.advance(0.0).is_some(), "{name} frame 0");
                assert!(p.advance(0.2).is_some(), "{name} frame 0.2");
            }
        }
    }
}
