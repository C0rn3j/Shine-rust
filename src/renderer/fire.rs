//! Bounded reconstruction of the Desk_modef Sparks::Fire3 texture procedure.
//! The random generator and heat filter are not yet DLL-oracle verified.
use super::formats::effector::tokenize_effector_script;

#[derive(Clone, Copy, Debug)]
struct Spark {
    x: u8,
    y: u8,
    heat: u8,
    phase: u8,
    lifetime: u8,
    direction: u8,
}

pub struct DeskFire {
    palette: [[u8; 4]; 256],
    pixels: Vec<u8>,
    emitters: Vec<Spark>,
    particles: Vec<Spark>,
    random: u32,
    frame: u32,
}

impl DeskFire {
    pub fn from_script(script: &[u8], palette: [[u8; 4]; 256]) -> Result<Self, String> {
        let tokens = tokenize_effector_script(script).map_err(str::to_string)?;
        let start = tokens.windows(2).position(|w| w[0] == "texprocedure" && w[1] == "sparks::fire3")
            .ok_or("missing Sparks::Fire3")?;
        if tokens.get(start + 2).map(String::as_str) != Some("(") {
            return Err("missing Fire3 body".into());
        }
        let mut depth = 1usize;
        let mut i = start + 3;
        let mut emitters = Vec::new();
        while i < tokens.len() && depth > 0 {
            if depth == 1 && tokens[i] == "spark" && tokens.get(i + 1).map(String::as_str) == Some("gametes")
                && tokens.get(i + 2).map(String::as_str) == Some("(") {
                let mut spark = Spark { x: 0, y: 0, heat: 0, phase: 0, lifetime: 0, direction: 0 };
                i += 3;
                while i < tokens.len() && tokens[i] != ")" {
                    if tokens.get(i + 1).map(String::as_str) != Some("=") { return Err("invalid Fire3 spark".into()); }
                    let value = tokens.get(i + 2).ok_or("missing Fire3 spark value")?.parse::<u8>()
                        .map_err(|_| "invalid Fire3 spark value")?;
                    match tokens[i].as_str() {
                        "x" => spark.x = value,
                        "y" => spark.y = value,
                        "heat" => spark.heat = value,
                        "a" => spark.phase = value,
                        "c" => spark.lifetime = value,
                        "d" => spark.direction = value,
                        "b" => {}
                        _ => return Err("unsupported Fire3 spark field".into()),
                    }
                    i += 3;
                }
                if i == tokens.len() { return Err("unterminated Fire3 spark".into()); }
                emitters.push(spark);
                i += 1;
                continue;
            }
            match tokens[i].as_str() { "(" => depth += 1, ")" => depth -= 1, _ => {} }
            i += 1;
        }
        if depth != 0 || emitters.is_empty() || emitters.len() > 1024 {
            return Err("invalid Fire3 emitters".into());
        }
        Ok(Self { palette, pixels: vec![0; 128 * 128], emitters, particles: Vec::new(), random: 0x1234abcd, frame: 0 })
    }

    fn random(&mut self) -> u8 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random as u8
    }

    pub fn advance(&mut self, target: u32) -> Vec<[u8; 4]> {
        // Limit catch-up after an inactive window.
        let count = target.saturating_sub(self.frame).min(100);
        for _ in 0..count {
            for i in 0..self.emitters.len() {
                let mut e = self.emitters[i];
                if self.random() < 20 && self.particles.len() < 1024 {
                    let particle = Spark { x: e.x.wrapping_add(self.random() & 31) & 127,
                        y: e.y.wrapping_add(self.random() & 31) & 127, heat: e.heat,
                        phase: self.random(), lifetime: e.lifetime, direction: self.random() };
                    self.particles.push(particle);
                }
                let dx = if self.random() & 1 != 0 { (self.random() & 15) as i16 - 7 } else { 0 };
                let dy = if self.random() & 1 != 0 { (self.random() & 15) as i16 - 7 } else { 0 };
                e.x = ((e.x as i16 + dx) & 127) as u8;
                e.y = ((e.y as i16 + dy) & 127) as u8;
                self.emitters[i] = e;
            }
            let mut particles = std::mem::take(&mut self.particles);
            for p in &mut particles {
                p.lifetime = p.lifetime.wrapping_sub(1);
                if p.lifetime == 255 { continue; }
                self.pixels[p.y as usize * 128 + p.x as usize] = p.heat;
                p.phase = p.phase.wrapping_add(7);
                let triangle = p.phase & 127;
                let angle = (if triangle > 63 { 127 - triangle } else { triangle }).wrapping_add(p.direction);
                let radians = angle as f32 * std::f32::consts::TAU / 256.0;
                let dx = (radians.sin() * 127.0) as i16;
                let dy = (radians.cos() * 127.0) as i16;
                if (self.random() & 127) < dx.unsigned_abs() as u8 {
                    p.x = ((p.x as i16 + dx.signum()) & 127) as u8;
                }
                if (self.random() & 127) < dy.unsigned_abs() as u8 {
                    p.y = ((p.y as i16 + dy.signum()) & 127) as u8;
                }
            }
            particles.retain(|p| p.lifetime != 255);
            self.particles = particles;
            let old = self.pixels.clone();
            for y in 0..128usize {
                for x in 0..128usize {
                    let sum = old[y * 128 + ((x + 127) & 127)] as u16
                        + old[y * 128 + ((x + 1) & 127)] as u16
                        + old[((y + 127) & 127) * 128 + x] as u16
                        + old[((y + 1) & 127) * 128 + x] as u16;
                    // RendOGL 0x20007d30: sum / 4 + 1 - (255 - Heat) / 16.
                    // Fire3 specifies Heat=140. Conversion is truncated to a byte.
                    self.pixels[y * 128 + x] = ((sum as u32 * 4).saturating_sub(99) / 16).min(255) as u8;
                }
            }
        }
        self.frame = target;
        self.pixels.iter().map(|&v| self.palette[v as usize]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_and_updates_fire3() {
        let script = b"TexProcedure 'Sparks::Fire3' ( Spark 'Gametes' ( X=21 Y=32 Heat=255 A=128 B=129 C=255 D=255 ) )";
        let palette = std::array::from_fn(|i| [i as u8, 0, 0, 255]);
        let mut fire = DeskFire::from_script(script, palette).unwrap();
        assert_eq!(fire.emitters.len(), 1);
        assert!(fire.advance(100).iter().any(|p| p[0] != 0));
    }

    #[test]
    fn parses_shipped_fire3_when_supplied() {
        let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let path = std::path::PathBuf::from(dir).join("Effectors/RudyBear/Procedures4.ses");
        let script = std::fs::read(path).unwrap();
        let mut fire = DeskFire::from_script(&script, [[0, 0, 0, 255]; 256]).unwrap();
        assert_eq!(fire.emitters.len(), 136);
        assert_eq!(fire.advance(100).len(), 128 * 128);
    }
}
