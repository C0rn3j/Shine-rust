//! Script-gated visual approximation, not the DLL's water simulation.
use super::formats::effector::tokenize_effector_script;

const SIZE: usize = 128;
const SPOTS: [(f32, f32, f32); 6] = [
    (24.0, 112.0, 0.0), (56.0, 64.0, 64.0), (16.0, 24.0, 212.0),
    (64.0, 24.0, 90.0), (88.0, 96.0, 120.0), (112.0, 40.0, 170.0),
];

pub struct LavaPreview {
    source: Vec<[u8; 4]>,
    output: Vec<[u8; 4]>,
    last_frame: Option<u64>,
}

impl LavaPreview {
    /// Accept only the shipped procedure until more drop types are supported.
    pub fn from_script(script: &[u8], width: u32, height: u32, pixels: &[[u8; 4]]) -> Option<Self> {
        let tokens = tokenize_effector_script(script).ok()?;
        let start = tokens.windows(2).position(|w| w[0] == "texprocedure" && w[1] == "water::lava01")?;
        let expected = "( usize = 128 vsize = 128 waveamplitude = 30 framerate = 30 \
            drop phasespot ( x = 24 y = 112 speed = 6 phase = 0 ) \
            drop shallowspot ( x = 56 y = 64 speed = 6 phase = 64 ) \
            drop shallowspot ( x = 16 y = 24 speed = 6 phase = 212 ) \
            drop shallowspot ( x = 64 y = 24 speed = 6 phase = 90 ) \
            drop phasespot ( x = 88 y = 96 speed = 6 phase = 120 ) \
            drop phasespot ( x = 112 y = 40 speed = 6 phase = 170 ) )";
        let expected: Vec<_> = expected.split_whitespace().collect();
        if !tokens.get(start + 2..start + 2 + expected.len())?.iter().map(String::as_str).eq(expected) {
            return None;
        }
        let (w, h) = (usize::try_from(width).ok()?, usize::try_from(height).ok()?);
        if w == 0 || h == 0 || w.checked_mul(h)? != pixels.len() { return None; }
        let mut source = Vec::with_capacity(SIZE * SIZE);
        for y in 0..SIZE {
            for x in 0..SIZE {
                source.push(pixels[(y * h / SIZE) * w + x * w / SIZE]);
            }
        }
        Some(Self { source, output: vec![[0; 4]; SIZE * SIZE], last_frame: None })
    }

    /// Advance at 30 Hz without accumulating unbounded catch-up work.
    pub fn advance(&mut self, time: f32) -> Option<&[[u8; 4]]> {
        if !time.is_finite() || time < 0.0 { return None; }
        let frame = (time as f64 * 30.0).floor() as u64;
        if self.last_frame == Some(frame) { return None; }
        self.last_frame = Some(frame);
        let tick = (frame % 256) as f32 * 6.0;
        for y in 0..SIZE {
            for x in 0..SIZE {
                let mut dx = 0.0;
                let mut dy = 0.0;
                for &(sx, sy, phase) in &SPOTS {
                    let vx = (x as f32 - sx + 64.0).rem_euclid(128.0) - 64.0;
                    let vy = (y as f32 - sy + 64.0).rem_euclid(128.0) - 64.0;
                    let distance = (vx * vx + vy * vy).sqrt().max(1.0);
                    let wave = (distance * 0.18 - (tick + phase) * std::f32::consts::TAU / 256.0).sin()
                        * (1.0 - distance / 90.0).max(0.0) * 2.0;
                    dx += wave * vx / distance;
                    dy += wave * vy / distance;
                }
                let sx = (x as i32 + dx.round() as i32).rem_euclid(128) as usize;
                let sy = (y as i32 + dy.round() as i32).rem_euclid(128) as usize;
                self.output[y * SIZE + x] = self.source[sy * SIZE + sx];
            }
        }
        Some(&self.output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script() -> Vec<u8> {
        let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return Vec::new() };
        std::fs::read(std::path::Path::new(&dir).join("Effectors/basic/liquid_procedures.ses")).unwrap()
    }

    #[test]
    fn shipped_procedure_animates_and_preserves_rgba() {
        let script = script();
        if script.is_empty() { return; }
        let pixels: Vec<_> = (0..SIZE * SIZE).map(|i| [i as u8, (i >> 7) as u8, 3, 99]).collect();
        let mut lava = LavaPreview::from_script(&script, 128, 128, &pixels).unwrap();
        let first = lava.advance(0.0).unwrap().to_vec();
        assert!(first.iter().all(|p| p[2..] == [3, 99]));
        assert!(lava.advance(0.01).is_none());
        assert_ne!(first, lava.advance(1.0).unwrap());
        assert!(lava.advance(f32::NAN).is_none());
        assert!(LavaPreview::from_script(&script, 127, 128, &pixels).is_none());
        let modified = String::from_utf8(script).unwrap().replace("WaveAmplitude        = 30", "WaveAmplitude        = 31");
        assert!(LavaPreview::from_script(modified.as_bytes(), 128, 128, &pixels).is_none());
    }

    #[test]
    fn shipped_texture_and_procedure_load_together() {
        let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let root = std::path::Path::new(&dir);
        let source = crate::renderer::formats::resource::load_named_texture_source(
            &root.join("Textures"), b"liquids/lava01", 64 * 1024 * 1024, 4 * 1024 * 1024).unwrap();
        let mut lava = LavaPreview::from_script(&script(), source.width, source.height, &source.pixels).unwrap();
        assert_eq!(lava.advance(0.0).unwrap().len(), SIZE * SIZE);
    }
}
