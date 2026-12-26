//! Skybox, cloud-layer, and sky lightning specification/runtime types.

use crate::renderer::formats::resource::normalize_archive_texture_name;

use super::types::lcg_next;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct SkyLightningSpec {
    pub(super) effector_name: String,
    pub(super) distance: [f32; 2],
    pub(super) delay: [f32; 2],
    pub(super) snd_delay: [f32; 2],
    pub(super) snd_volume: [f32; 2],
}

#[derive(Debug)]
pub(super) struct SkyLightningRuntime {
    pub(super) texture: u32,
    pub(super) depth: f32,
    pub(super) size: f32,
    pub(super) spec: SkyLightningSpec,
    pub(super) next_flash_time: f32,
    pub(super) flash_end_time: f32,
    pub(super) dir: [f32; 3],
    pub(super) distance: f32,
    pub(super) rng: u32,
    pub(super) pending_thunder: Vec<(f32, f32)>,
}

impl SkyLightningRuntime {
    pub(super) fn new(texture: u32, depth: f32, size: f32, spec: SkyLightningSpec) -> Self {
        Self {
            texture,
            depth,
            size,
            spec,
            next_flash_time: 0.0,
            flash_end_time: 0.0,
            dir: [0.0, 1.0, 0.35],
            distance: 8192.0,
            rng: 0x1357_9bdf,
            pending_thunder: Vec::new(),
        }
    }

    pub(super) fn next_f32(&mut self) -> f32 {
        ((lcg_next(&mut self.rng) >> 8) & 0xffff) as f32 / 65535.0
    }

    pub(super) fn update(&mut self, time: f32) -> Option<([f32; 3], f32)> {
        if !time.is_finite() || time < 0.0 {
            return None;
        }
        if self.next_flash_time == 0.0 {
            let d0 = self.spec.delay[0];
            let d1 = self.spec.delay[1].max(d0);
            self.next_flash_time = time + d0 + self.next_f32() * (d1 - d0);
        } else if time >= self.next_flash_time && time >= self.flash_end_time {
            let x = self.next_f32() * 2.0 - 1.0;
            let y = self.next_f32() * 2.0 - 1.0;
            let z = 0.2 + self.next_f32() * 0.6;
            let len = (x * x + y * y + z * z).sqrt().max(1e-4);
            self.dir = [x / len, y / len, z / len];
            let dist0 = self.spec.distance[0];
            let dist1 = self.spec.distance[1].max(dist0);
            self.distance = dist0 + self.next_f32() * (dist1 - dist0);
            self.flash_end_time = time + self.next_f32() * 0.5;
            let distance_t = if dist1 > dist0 {
                ((self.distance - dist0) / (dist1 - dist0)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let snd_delay = self.spec.snd_delay[0]
                + (self.spec.snd_delay[1] - self.spec.snd_delay[0]) * distance_t;
            let snd_vol = (self.spec.snd_volume[0]
                + (self.spec.snd_volume[1] - self.spec.snd_volume[0]) * (1.0 - distance_t))
                .clamp(0.0, 1.0);
            if self.pending_thunder.len() < 6 && snd_vol > 0.0 {
                self.pending_thunder.push((time + snd_delay.max(0.0), snd_vol));
            }
            let d0 = self.spec.delay[0];
            let d1 = self.spec.delay[1].max(d0);
            self.next_flash_time = self.flash_end_time + d0 + self.next_f32() * (d1 - d0);
        }
        (time < self.flash_end_time).then_some((self.dir, self.distance))
    }
}

#[derive(Debug)]
pub(super) struct SkyPreview {
    pub(super) faces: [u32; 6],
    pub(super) cloud: u32,
    pub(super) speed: f32,
    pub(super) depth: f32,
    pub(super) size: f32,
    pub(super) cloud_colors: Box<[[f32; 3]]>,
    pub(super) lightning: Option<std::cell::RefCell<SkyLightningRuntime>>,
}

pub(super) fn parse_two_floats_after(tokens: &[String], name: &str) -> Option<[f32; 2]> {
    let at = tokens.iter().position(|v| v == name)?;
    if tokens.get(at + 1)?.as_str() != "(" {
        return None;
    }
    let a = tokens.get(at + 2)?.parse::<f32>().ok()?;
    let b_tok = tokens.get(at + 3)?;
    let (b, close) = if b_tok == ")" {
        (a, ")")
    } else {
        (b_tok.parse::<f32>().ok()?, tokens.get(at + 4)?.as_str())
    };
    (close == ")" && a.is_finite() && b.is_finite()).then_some([a, b])
}

pub(super) fn sky_lightning_script(tokens: &[String]) -> Option<SkyLightningSpec> {
    let start = tokens.windows(2).position(|w| w == ["lightning", "("])?;
    let mut depth = 0usize;
    let mut end = None;
    for (idx, tok) in tokens.iter().enumerate().skip(start + 1) {
        match tok.as_str() {
            "(" => depth += 1,
            ")" => {
                depth -= 1;
                if depth == 0 {
                    end = Some(idx);
                    break;
                }
            }
            _ => {}
        }
    }
    let block = &tokens[start + 2..end?];
    let map = block.windows(3).find(|w| w[0] == "map" && w[1] == "=")?;
    let effector_name = map[2].clone();
    if effector_name.is_empty() {
        return None;
    }
    Some(SkyLightningSpec {
        effector_name,
        distance: parse_two_floats_after(block, "distance").unwrap_or([8192.0, 16384.0]),
        delay: parse_two_floats_after(block, "delay").unwrap_or([2.0, 10.0]),
        snd_delay: parse_two_floats_after(block, "snddelay").unwrap_or([0.2, 4.0]),
        snd_volume: parse_two_floats_after(block, "sndvolume").unwrap_or([0.5, 1.0]),
    })
}

pub(super) fn sky_lightning_bolt_layer(tokens: &[String]) -> Option<(Vec<u8>, f32, f32)> {
    let map = tokens.windows(3).find(|w| w[0] == "map" && w[1] == "=")?;
    let tex = normalize_archive_texture_name(map[2].as_bytes())?;
    let number = |name: &str| tokens.windows(3).find(|w| w[0] == name && w[1] == "=")
        .and_then(|w| w[2].parse::<f32>().ok()).filter(|v| v.is_finite() && *v > 0.0);
    Some((tex, number("cloudsdepth").unwrap_or(2048.0), number("cloudssize").unwrap_or(1.0)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SkyGradient {
    pub(super) point: [f32; 2],
    pub(super) zones: [f32; 2],
    pub(super) colors: [[f32; 3]; 4],
}

pub(super) fn sky_vector(tokens: &[String], name: &str) -> Option<[f32; 3]> {
    let at = tokens.iter().position(|v| v == name)?;
    let v = tokens.get(at + 1..at + 6)?;
    if v[0] != "(" || v[4] != ")" { return None; }
    let values = [v[1].parse::<f32>().ok()?, v[2].parse::<f32>().ok()?, v[3].parse::<f32>().ok()?];
    values.iter().all(|v| v.is_finite()).then_some(values)
}

// Script-driven preview, not the original sky tessellation or lighting model.
pub(super) fn sky_script(tokens: &[String]) -> Option<(Vec<u8>, Vec<u8>, SkyGradient, f32, f32, f32)> {
    let sky = tokens.windows(3).find(|w| w[0] == "skybox" && w[1] == "=")?;
    let sky = normalize_archive_texture_name(sky[2].as_bytes())?;
    let Some(layer) = tokens.windows(3).position(|w| w == ["layer", "0", "("]) else {
        return Some((sky, Vec::new(), SkyGradient { point: [0.0; 2], zones: [4000.0, 8000.0], colors: [[1.0; 3]; 4] }, 0.0, 2048.0, 4.0));
    };
    let rest = &tokens[layer + 3..];
    let map = rest.windows(3).find(|w| w[0] == "map" && w[1] == "=")?;
    let cloud = normalize_archive_texture_name(map[2].as_bytes())?;
    let color = sky_vector(rest, "skypointcolor")?;
    if color.iter().any(|v| !(0.0..=1.0).contains(v)) { return None; }
    let point = sky_vector(tokens, "skytesspoint").unwrap_or([0.0; 3]);
    let zone = |name: &str| tokens.windows(3).find(|w| w[0] == name && w[1] == "=")
        .and_then(|w| w[2].parse::<f32>().ok()).filter(|v| v.is_finite() && *v > 0.0);
    let z0 = zone("skysmoothzone0").unwrap_or(4000.0);
    let z1 = zone("skysmoothzone1").unwrap_or(8000.0).max(z0 + 1.0);
    let gradient = SkyGradient {
        point: [point[0], point[1]],
        zones: [z0, z1],
        colors: [color, sky_vector(rest, "skysmoothcornercolor0").unwrap_or(color),
            sky_vector(rest, "skysmoothcornercolor1").unwrap_or(color),
            sky_vector(rest, "skycornercolor").unwrap_or(color)],
    };
    let speed = rest.windows(3).find(|w| w[0] == "cloudsspeed" && w[1] == "=")
        .and_then(|w| w[2].parse::<f32>().ok()).filter(|v| v.is_finite()).unwrap_or(0.0);
    let number = |name: &str| rest.windows(3).find(|w| w[0] == name && w[1] == "=")
        .and_then(|w| w[2].parse::<f32>().ok()).filter(|v| v.is_finite() && *v > 0.0);
    Some((sky, cloud, gradient, speed, number("cloudsdepth")?, number("cloudssize")?))
}

pub(super) const CLOUD_CELLS: usize = 32;

pub(super) fn cloud_colors(gradient: SkyGradient) -> Box<[[f32; 3]]> {
    let coord = |i| -16384.0 + i as f32 * (32768.0 / CLOUD_CELLS as f32);
    (0..=CLOUD_CELLS).flat_map(|y| {
        (0..=CLOUD_CELLS).map(move |x| sky_gradient_color(gradient, coord(x), coord(y)))
    }).collect()
}

#[test]
fn sky_cloud_grid_matches_direct_gradient_at_every_corner() {
    let gradient = SkyGradient {
        point: [3500.0, 2000.0], zones: [4000.0, 8000.0],
        colors: [[0.1; 3], [0.2; 3], [0.6; 3], [1.0; 3]],
    };
    let colors = cloud_colors(gradient);
    assert_eq!(colors.len(), 33 * 33);
    for y in 0..=32 {
        for x in 0..=32 {
            let coord = |i| (-1024.0 + i as f32 / 32.0 * 2048.0) * 16.0;
            assert_eq!(colors[y * 33 + x], sky_gradient_color(gradient, coord(x), coord(y)));
        }
    }
}

// Approximate the script's tessellated color zones with radial interpolation.
pub(super) fn sky_gradient_color(gradient: SkyGradient, x: f32, y: f32) -> [f32; 3] {
    let distance = (x - gradient.point[0]).hypot(y - gradient.point[1]);
    let [a, b] = gradient.zones;
    let (i, t) = if distance <= a { (0, distance / a) }
        else if distance <= b { (1, (distance - a) / (b - a)) }
        else { (2, ((distance - b) / (16384.0 - b).max(1.0)).clamp(0.0, 1.0)) };
    std::array::from_fn(|c| gradient.colors[i][c] * (1.0 - t) + gradient.colors[i + 1][c] * t)
}

// DrawSkyAndCloudLayers uses +/-16384 local XY and the scripted depth;
// TransformSkyLocalPointToWorld scales these coordinates by 1/16.
pub(super) fn cloud_preview_quad(depth: f32, size: f32, speed: f32, time: f32) -> [([f32; 3], [f32; 2]); 4] {
    let d = 1024.0;
    let z = depth / 16.0;
    let shift = if time.is_finite() { (time * 0.05 * speed).fract() } else { 0.0 };
    [
        ([-d, -d, z], [shift, -shift]),
        ([-d, d, z], [shift, size * 2.0 - shift]),
        ([d, d, z], [size * 2.0 + shift, size * 2.0 - shift]),
        ([d, -d, z], [size * 2.0 + shift, -shift]),
    ]
}

