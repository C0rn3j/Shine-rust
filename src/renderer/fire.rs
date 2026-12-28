//! Bounded reconstruction of the Desk_modef Sparks::Fire3 texture procedure.
//! The random generator and heat filter are not yet DLL-oracle verified.
use super::formats::effector::tokenize_effector_script;

/// HellFire05 preview using the shipped emitters and palette. Blaze particle
/// motion and the directional heat filter follow RendOGL's scalar paths; the
/// shared DLL random stream and its initial seed are not reproduced exactly.
pub struct PurpleFloorFire {
    emitters: Vec<[u8; 3]>,
    particles: Vec<BlazeParticle>,
    heat: Vec<u8>,
    rgba: Vec<u8>,
    palette: [[u8; 4]; 256],
    random: ProcedureRandom,
    last_time: Option<f32>,
    accumulated: f32,
}

struct BlazeParticle {
    x: u8,
    y: u8,
    heat: u8,
    dx: i8,
    dy: i8,
}

// Variant A reads the current pixel, its horizontal neighbors, and the next
// row's current pixel. Rows are overwritten top-to-bottom, so the first row
// must be saved for the last row. The horizontal wrap at 20590ad8 retains
// width - 1 when 2008e98c redirects the vertical reads to the saved row.
fn filter_purple_heat_sized(heat: &mut [u8], width: usize, height: usize, base_heat: u8, rising: bool) {
    let saved_len = width * if rising { 2 } else { 1 };
    // Both fixed fire and parsed spark procedures cap the row width at 256.
    let mut rows = [0u8; 512];
    let saved = &mut rows[..saved_len];
    saved.copy_from_slice(&heat[..saved_len]);
    let decay = 90u32.saturating_add(149u32.saturating_sub(u32::from(base_heat)));
    fn row_slice<'a>(heat: &'a [u8], saved: &'a [u8], width: usize, height: usize, y: usize) -> &'a [u8] {
        if y < height {
            &heat[y * width..(y + 1) * width]
        } else {
            let sy = y - height;
            &saved[sy * width..(sy + 1) * width]
        }
    }
    if rising {
        for y in 0..height {
            for x in 0..width {
                let r1 = row_slice(heat, saved, width, height, y + 1);
                let r2 = row_slice(heat, saved, width, height, y + 2);
                let left = r1[(x + width - 1) & (width - 1)];
                let center = r1[x];
                let right = r1[(x + 1) & (width - 1)];
                let below = r2[x];
                let sum = u32::from(left) + u32::from(center) + u32::from(right) + u32::from(below);
                heat[y * width + x] = ((sum * 4).saturating_sub(decay) / 16).min(255) as u8;
            }
        }
        return;
    }
    for y in 0..height {
        let row_first = heat[y * width];
        let row_last = heat[y * width + width - 1];
        let mut left = row_last;
        for x in 0..width {
            let next = if y == height - 1 {
                &saved[..width]
            } else {
                &heat[(y + 1) * width..(y + 2) * width]
            };
            let current = heat[y * width + x];
            let sum = u32::from(current)
                + u32::from(if x == width - 1 { row_first } else { heat[y * width + x + 1] })
                + u32::from(next[x])
                + u32::from(left);
            heat[y * width + x] = ((sum * 4).saturating_sub(decay) / 16).min(255) as u8;
            left = current;
        }
    }
}

fn filter_purple_heat(heat: &mut [u8]) {
    filter_purple_heat_sized(heat, 128, 128, 149, false);
}

// RendOGL seeds a 64-word lagged XOR table from MSVCRT rand() bytes. Other
// procedures share its state, so a private seed cannot match an unknown session.
pub(crate) struct ProcedureRandom {
    words: [u32; 64],
    index: usize,
}

impl ProcedureRandom {
    pub(crate) fn live() -> Self {
        // Deterministic RendOGL startup: the lookup table follows 512 CRT
        // draws, then the desktop logo (Fire3) consumes 584 lagged words.
        let mut rng = Self::after_rand_calls(512);
        for _ in 0..584 { rng.next_byte(); }
        rng
    }

    pub(crate) fn new() -> Self {
        Self::after_rand_calls(0)
    }

    fn after_rand_calls(skip: usize) -> Self {
        let mut seed = 1u32;
        for _ in 0..skip {
            seed = seed.wrapping_mul(214013).wrapping_add(2531011);
        }
        let mut bytes = [0u8; 256];
        for byte in &mut bytes {
            seed = seed.wrapping_mul(214013).wrapping_add(2531011);
            *byte = ((seed >> 16) & 0x7fff) as u8;
        }
        let words = std::array::from_fn(|i| u32::from_le_bytes(
            bytes[i * 4..i * 4 + 4].try_into().unwrap()));
        Self { words, index: 0 }
    }

    fn next_byte(&mut self) -> u8 {
        self.next_word() as u8
    }

    pub(crate) fn next_word(&mut self) -> u32 {
        let value = self.words[(self.index + 32) & 63];
        self.index = (self.index + 1) & 63;
        self.words[self.index] ^= value;
        value
    }
}

impl PurpleFloorFire {
    pub fn from_script(script: &[u8], palette: [[u8; 4]; 256]) -> Option<Self> {
        let tokens = tokenize_effector_script(script).ok()?;
        let start = tokens.windows(2).position(|w| w[0] == "texprocedure" && w[1] == "sparks::hellfire05")?;
        let mut i = start + 2;
        let header = ["(", "usize", "=", "128", "vsize", "=", "128", "framerate", "=", "25",
            "heat", "=", "149", "limitsparks", "=", "1024"];
        if !tokens.get(i..i + header.len())?.iter().map(String::as_str).eq(header) { return None; }
        i += header.len();
        let mut emitters = Vec::new();
        while tokens.get(i)?.as_str() == "spark" {
            if tokens.get(i + 1)?.as_str() != "blaze" || tokens.get(i + 2)?.as_str() != "(" { return None; }
            i += 3;
            let mut fields = [None; 7];
            while tokens.get(i)?.as_str() != ")" {
                let field = match tokens.get(i)?.as_str() {
                    "x" => 0, "y" => 1, "heat" => 2, "a" => 3, "b" => 4, "c" => 5, "d" => 6,
                    _ => return None,
                };
                if fields[field].is_some() || tokens.get(i + 1)?.as_str() != "=" { return None; }
                fields[field] = Some(tokens.get(i + 2)?.parse::<u8>().ok()?);
                i += 3;
            }
            let [Some(x), Some(y), Some(heat), Some(_), Some(_), Some(_), Some(_)] = fields else { return None };
            if x >= 128 || y >= 128 || emitters.len() >= 1024 { return None; }
            emitters.push([x, y, heat]);
            i += 1;
        }
        if tokens.get(i)?.as_str() != ")" || emitters.is_empty() { return None; }
        Some(Self { emitters, particles: Vec::with_capacity(1024), heat: vec![0; 128 * 128],
            rgba: vec![0; 128 * 128 * 4], palette,
            random: ProcedureRandom::new(), last_time: None, accumulated: 0.0 })
    }

    fn random(&mut self) -> u8 {
        self.random.next_byte()
    }

    fn step(&mut self) {
        // Blaze is type 4, spawning type 0x20 with two random signed
        // velocities. Its script A/B/C/D are not used by this emitter.
        for i in 0..self.emitters.len() {
            if self.emitters.len() + self.particles.len() >= 1024 { break; }
            if self.random() < 128 {
                let [x, y, heat] = self.emitters[i];
                let dx = self.random() as i8;
                let dy = self.random() as i8;
                self.particles.push(BlazeParticle { x, y, heat, dx, dy });
            }
        }
        let mut particles = std::mem::take(&mut self.particles);
        let mut i = 0;
        while i < particles.len() {
            let p = &mut particles[i];
            p.heat = p.heat.wrapping_sub(5);
            if p.heat > 250 {
                particles.swap_remove(i);
                // The DLL advances past the record moved into this slot.
                i += 1;
                continue;
            }
            self.heat[p.y as usize * 128 + p.x as usize] = p.heat;
            if (self.random() & 127) < p.dx.unsigned_abs() {
                p.x = p.x.wrapping_add_signed(p.dx.signum()) & 127;
            }
            if (self.random() & 127) < p.dy.unsigned_abs() {
                p.y = p.y.wrapping_add_signed(p.dy.signum()) & 127;
            }
            i += 1;
        }
        self.particles = particles;
        filter_purple_heat(&mut self.heat);
    }

    pub fn advance(&mut self, time: f32) -> Option<&[u8]> {
        if !time.is_finite() || time < 0.0 { return None; }
        match self.last_time.replace(time) {
            None => {} // Supply the initial blank texture.
            Some(last) => {
                self.accumulated += (time - last).max(0.0);
                if self.accumulated < 0.04 { return None; }
                // The original executes at most one scheduled frame per call
                // and retains at most one interval of accumulated delay.
                self.accumulated = (self.accumulated - 0.04).min(0.04);
                self.step();
            }
        }
        for (dst, &heat) in self.rgba.chunks_exact_mut(4).zip(&self.heat) {
            dst.copy_from_slice(&self.palette[heat as usize]);
        }
        Some(&self.rgba)
    }
}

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
    rgba: Vec<[u8; 4]>,
    pixels: Vec<u8>,
    emitters: Vec<Spark>,
    particles: Vec<Spark>,
    random: u32,
    frame: u32,
    ctf: bool,
}

impl DeskFire {
    pub fn from_script(script: &[u8], palette: [[u8; 4]; 256]) -> Result<Self, String> {
        Self::from_named_script(script, palette, false)
    }

    pub fn from_ctf_script(script: &[u8], palette: [[u8; 4]; 256]) -> Result<Self, String> {
        Self::from_named_script(script, palette, true)
    }

    fn from_named_script(script: &[u8], palette: [[u8; 4]; 256], ctf: bool) -> Result<Self, String> {
        let tokens = tokenize_effector_script(script).map_err(str::to_string)?;
        let name = if ctf { "sparks::ctf_base" } else { "sparks::fire3" };
        let start = tokens.windows(2).position(|w| w[0] == "texprocedure" && w[1] == name)
            .ok_or("missing Sparks::Fire3")?;
        if ctf {
            let header = ["(", "usize", "=", "128", "vsize", "=", "128",
                "framerate", "=", "25", "heat", "=", "149", "limitsparks", "=", "512"];
            if !tokens.get(start + 2..start + 2 + header.len())
                .is_some_and(|s| s.iter().map(String::as_str).eq(header)) {
                return Err("unsupported ctf_base header".into());
            }
        }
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
            if ctf && depth == 1 && i >= start + 2 + 16 && tokens[i] != ")" {
                return Err("unsupported ctf_base modifier".into());
            }
            match tokens[i].as_str() { "(" => depth += 1, ")" => depth -= 1, _ => {} }
            i += 1;
        }
        if depth != 0 || emitters.is_empty() || emitters.len() > 1024 {
            return Err("invalid Fire3 emitters".into());
        }
        Ok(Self { palette, rgba: vec![[0; 4]; 128 * 128], pixels: vec![0; 128 * 128], emitters, particles: Vec::new(), random: 0x1234abcd, frame: 0, ctf })
    }

    fn random(&mut self) -> u8 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random as u8
    }

    pub fn step_ctf(&mut self) -> &[[u8; 4]] {
        debug_assert!(self.ctf);
        self.advance(self.frame.saturating_add(1))
    }

    pub fn advance(&mut self, target: u32) -> &[[u8; 4]] {
        // Limit catch-up after an inactive window.
        let count = target.saturating_sub(self.frame).min(100);
        for _ in 0..count {
            for i in 0..self.emitters.len() {
                let mut e = self.emitters[i];
                if self.random() < 20 && self.particles.len() + self.emitters.len() < if self.ctf { 512 } else { 1024 } {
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
            if self.ctf {
                filter_purple_heat(&mut self.pixels);
                continue;
            }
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
        for (dst, &index) in self.rgba.iter_mut().zip(&self.pixels) {
            *dst = self.palette[index as usize];
        }
        &self.rgba
    }
}

#[derive(Clone, Copy)]
enum GenericSparkKind {
    Sparkle,
    Blaze,
    OzHasSpoken,
    Cone,
    Cylinder,
    RandomCloud,
    CustomCloud,
    LineLightning,
    RampLightning,
    SphereLightning,
    Wheel,
    Gametes,
    Sprinkler,
    BlazeParticle,
    OzEmitParticle,
    ConeParticle,
    RandomCloudParticle,
    CustomCloudParticle,
    WheelParticle,
    SprinklerParticle,
    GametesParticle,
}

fn spark_sin_table() -> [u8; 256] {
    std::array::from_fn(|i| {
        let angle = (i as f64 / 256.0) * std::f64::consts::TAU;
        (angle.sin() * 127.5 + 127.45).clamp(0.0, 255.0) as u8
    })
}

fn step_prob_axis(pos: &mut u8, vel: i8, mask: u8, rng: &mut ProcedureRandom) {
    if (rng.next_byte() & 127) < vel.unsigned_abs() {
        *pos = pos.wrapping_add_signed(vel.signum()) & mask;
    }
}

#[derive(Clone, Copy)]
struct GenericSpark {
    kind: GenericSparkKind,
    x: u8,
    y: u8,
    heat: u8,
    a: u8,
    b: u8,
    c: u8,
    d: u8,
}

/// Procedural power-of-two spark texture supporting `Sparks::MonitorNoise`
/// (`Sparkle`), `Sparks::HellFire01..13` (`Gametes`, `Wheel`, `OzHasSpoken`,
/// `Sparkle`, `Blaze`, `Cone`, `Cylinder`, `RandomCloud`, `LineLightning`,
/// `SphereLightning`, `Sprinkler`), `Sparks::HellRising01` (`CustomCloud`),
/// `Sparks::HellSlime01` (`Cone`), `Sparks::HellLightning01` /
/// `Sparks::LightningBlue256_01..02` (`SphereLightning`), and `RampLightning`.
pub struct GenericSparkFire {
    pub(crate) source_name: Vec<u8>,
    pub(crate) alternate_palette: bool,
    pub(crate) script_order: usize,
    width: usize,
    height: usize,
    frame_dt: f32,
    base_heat: u8,
    rising: bool,
    limit_sparks: usize,
    emitters: Vec<GenericSpark>,
    particles: Vec<GenericSpark>,
    heat: Vec<u8>,
    rgba: Vec<u8>,
    palette: [[u8; 4]; 256],
    sin_table: [u8; 256],
    random: ProcedureRandom,
    last_time: Option<f32>,
    accumulated: f32,
}

impl GenericSparkFire {
    pub(crate) fn apply_shared_indices(&mut self, source: &Self) -> Option<&[u8]> {
        if self.width != source.width || self.height != source.height { return None; }
        self.last_time = source.last_time;
        for (dst, &index) in self.rgba.chunks_exact_mut(4).zip(&source.heat) {
            dst.copy_from_slice(&self.palette[index as usize]);
        }
        Some(&self.rgba)
    }

    // 2000ae30 updates the source texture's indexed pixels in place.
    pub(crate) fn initialize_pixels(&mut self, indices: &[u8]) {
        if self.heat.len() == indices.len() {
            self.heat.copy_from_slice(indices);
        }
    }

    pub(crate) fn advance_live(&mut self, time: f32, rng: &mut ProcedureRandom) -> Option<&[u8]> {
        if self.last_time.is_some_and(|last| time <= last) { return None; }
        std::mem::swap(&mut self.random, rng);
        let updated = self.advance(time).is_some();
        std::mem::swap(&mut self.random, rng);
        updated.then_some(&self.rgba)
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn from_named_script(script: &[u8], proc_name: &str, palette: [[u8; 4]; 256]) -> Option<Self> {
        let tokens = tokenize_effector_script(script).ok()?;
        let target = proc_name.to_ascii_lowercase();
        let start = tokens.windows(2).position(|w| w[0] == "texprocedure" && w[1] == target)?;
        let mut i = start + 2;
        if tokens.get(i)?.as_str() != "(" { return None; }
        i += 1;
        let mut width = 128usize;
        let mut height = 128usize;
        let mut frame_rate = 25.0f32;
        let mut base_heat = 149u8;
        let mut rising = false;
        let mut limit_sparks = 1024usize;
        while let Some(tok) = tokens.get(i).map(String::as_str) {
            if tok == "spark" || tok == ")" {
                break;
            }
            if tok == "rising" {
                rising = true;
                i += 1;
                continue;
            }
            if tokens.get(i + 1).map(String::as_str) != Some("=") {
                return None;
            }
            let val = tokens.get(i + 2)?;
            match tok {
                "usize" => width = val.parse::<usize>().ok()?,
                "vsize" => height = val.parse::<usize>().ok()?,
                "framerate" => frame_rate = val.parse::<f32>().ok()?,
                "heat" => base_heat = val.parse::<u8>().ok()?,
                "limitsparks" => limit_sparks = val.parse::<usize>().ok()?,
                _ => return None,
            }
            i += 3;
        }
        if !width.is_power_of_two() || !height.is_power_of_two() || width < 8 || height < 8 || width > 256 || height > 256 {
            return None;
        }
        if !frame_rate.is_finite() || frame_rate <= 0.0 || limit_sparks == 0 {
            return None;
        }
        let mut emitters = Vec::new();
        while tokens.get(i)?.as_str() == "spark" {
            let kind = match tokens.get(i + 1)?.as_str() {
                "sparkle" => GenericSparkKind::Sparkle,
                "blaze" => GenericSparkKind::Blaze,
                "ozhasspoken" => GenericSparkKind::OzHasSpoken,
                "cone" => GenericSparkKind::Cone,
                "cylinder" => GenericSparkKind::Cylinder,
                "randomcloud" => GenericSparkKind::RandomCloud,
                "customcloud" => GenericSparkKind::CustomCloud,
                "linelightning" => GenericSparkKind::LineLightning,
                "ramplightning" => GenericSparkKind::RampLightning,
                "spherelightning" => GenericSparkKind::SphereLightning,
                "wheel" => GenericSparkKind::Wheel,
                "gametes" => GenericSparkKind::Gametes,
                "sprinkler" => GenericSparkKind::Sprinkler,
                _ => return None,
            };
            if tokens.get(i + 2)?.as_str() != "(" { return None; }
            i += 3;
            let mut fields = [None; 7];
            while tokens.get(i)?.as_str() != ")" {
                let field = match tokens.get(i)?.as_str() {
                    "x" => 0, "y" => 1, "heat" => 2, "a" => 3, "b" => 4, "c" => 5, "d" => 6,
                    _ => return None,
                };
                if fields[field].is_some() || tokens.get(i + 1)?.as_str() != "=" { return None; }
                fields[field] = Some(tokens.get(i + 2)?.parse::<u8>().ok()?);
                i += 3;
            }
            let [Some(x), Some(y), Some(heat), Some(a), Some(b), Some(c), Some(d)] = fields else { return None };
            if emitters.len() >= limit_sparks {
                return None;
            }
            emitters.push(GenericSpark {
                kind,
                x: x & ((width - 1) as u8),
                y: y & ((height - 1) as u8),
                heat,
                a,
                b,
                c,
                d,
            });
            i += 1;
        }
        if tokens.get(i)?.as_str() != ")" || emitters.is_empty() { return None; }
        Some(Self {
            script_order: start,
            source_name: Vec::new(),
            alternate_palette: false,
            width,
            height,
            frame_dt: 1.0 / frame_rate,
            base_heat,
            rising,
            limit_sparks,
            emitters,
            particles: Vec::with_capacity(limit_sparks),
            heat: vec![0; width * height],
            rgba: vec![0; width * height * 4],
            palette,
            sin_table: spark_sin_table(),
            random: ProcedureRandom::new(),
            last_time: None,
            accumulated: 0.0,
        })
    }

    // RendOGL 20007fb0: bit zero selects direction and also counts toward length.
    fn draw_lightning_line(&mut self, mut bolt: GenericSpark, mut end_heat: u8) {
        let signed = |n: u8| if n & 1 == 0 { i32::from(n) } else { -i32::from(n) };
        let direction = if u16::from(bolt.a) > 2 * u16::from(bolt.b) { bolt.a } else { bolt.b };
        if direction & 1 != 0 {
            bolt.x = bolt.x.wrapping_add(signed(bolt.a) as u8);
            bolt.y = bolt.y.wrapping_add(signed(bolt.b) as u8);
            bolt.a ^= 1;
            bolt.b ^= 1;
            std::mem::swap(&mut bolt.heat, &mut end_heat);
        }
        let vertical = bolt.a < bolt.b;
        let (major, minor, mut along, across) = if vertical {
            (bolt.b, bolt.a, bolt.y, bolt.x)
        } else {
            (bolt.a, bolt.b, bolt.x, bolt.y)
        };
        // Center the random walk on the requested displacement in 1/64 texels.
        // Even lengths consume one extra sample when computing the mean.
        let count = i32::from(major | 1);
        let mut noise = [0u8; 255];
        let mut sum = 0;
        for sample in &mut noise[..count as usize] {
            *sample = self.random.next_byte();
            sum += i32::from(*sample);
        }
        let drift = (signed(minor) * 64 - sum) / count;
        let mut offset = i32::from(across) * 64;
        let mut heat = i32::from(bolt.heat) << 23;
        let heat_step = ((i32::from(end_heat) << 23) - heat) / count;
        for &sample in &noise[..major as usize] {
            offset += i32::from(sample) + drift;
            heat += heat_step;
            let across = (offset >> 6) as u8;
            let (x, y) = if vertical { (across, along) } else { (along, across) };
            let index = (y as usize & (self.height - 1)) * self.width + (x as usize & (self.width - 1));
            self.heat[index] = (heat >> 23) as u8;
            along = along.wrapping_add_signed(signed(major).signum() as i8);
        }
    }

    fn step(&mut self) {
        let w_mask = self.width - 1;
        let h_mask = self.height - 1;
        for idx in 0..self.emitters.len() {
            let e = self.emitters[idx];
            match e.kind {
                GenericSparkKind::Sparkle => {
                    // 2000837b/200083bb multiply the entire lagged word before
                    // shifting; its second byte contributes to the masked offset.
                    let dx = self.random.next_word().wrapping_mul(u32::from(e.a)) >> 8;
                    let dy = self.random.next_word().wrapping_mul(u32::from(e.b)) >> 8;
                    let px = (e.x as usize + dx as usize) & w_mask;
                    let py = (e.y as usize + dy as usize) & h_mask;
                    self.heat[py * self.width + px] = e.heat;
                }
                GenericSparkKind::LineLightning | GenericSparkKind::RampLightning => {
                    if e.heat != 0 {
                        if e.c == 0 {
                            let r = self.random.next_byte();
                            if r >= e.d {
                                self.emitters[idx].c = self.random.next_byte().wrapping_add(1) & 5;
                            }
                        } else {
                            self.emitters[idx].c = e.c - 1;
                            let end_heat = if matches!(e.kind, GenericSparkKind::RampLightning) {
                                e.heat >> 3
                            } else {
                                e.heat
                            };
                            self.draw_lightning_line(e, end_heat);
                        }
                    }
                }
                GenericSparkKind::SphereLightning => {
                    let r = self.random.next_byte();
                    if r >= e.d {
                        let angle = self.random.next_byte();
                        let axis = |phase: u8| {
                            let scaled = u16::from(self.sin_table[phase as usize]) * u16::from(e.c);
                            let delta = (scaled >> 8) as i16 - i16::from(e.c >> 1);
                            if delta < 0 { (-delta as u8) | 1 } else { delta as u8 & !1 }
                        };
                        let bolt = GenericSpark { a: axis(angle), b: axis(angle.wrapping_add(64)), ..e };
                        self.draw_lightning_line(bolt, e.heat >> 2);
                    }
                }
                GenericSparkKind::Blaze => {
                    if self.emitters.len() + self.particles.len() < self.limit_sparks
                        && self.random.next_byte() < 0x80
                    {
                        self.particles.push(GenericSpark {
                            kind: GenericSparkKind::BlazeParticle,
                            x: e.x, y: e.y, heat: e.heat,
                            a: self.random.next_byte(),
                            b: self.random.next_byte(),
                            c: e.c, d: e.d,
                        });
                    }
                }
                GenericSparkKind::OzHasSpoken => {
                    if self.emitters.len() + self.particles.len() < self.limit_sparks
                        && self.random.next_byte() < 0x80
                    {
                        self.particles.push(GenericSpark {
                            kind: GenericSparkKind::OzEmitParticle,
                            x: e.x, y: e.y, heat: e.heat,
                            a: (self.random.next_byte() & 0x7f).wrapping_sub(0x3f),
                            b: 0x81, c: 0, d: 2,
                        });
                    }
                }
                GenericSparkKind::Cone => {
                    if self.emitters.len() + self.particles.len() < self.limit_sparks
                        && self.random.next_byte() < 0x40
                    {
                        self.particles.push(GenericSpark {
                            kind: GenericSparkKind::ConeParticle,
                            x: e.x, y: e.y, heat: e.heat,
                            a: (self.random.next_byte() & 0x7f).wrapping_sub(0x3f),
                            b: 0, c: 0x32, d: 2,
                        });
                    }
                }
                GenericSparkKind::Cylinder => {
                    let bright = (u16::from(self.sin_table[e.a.wrapping_add(0x40) as usize])
                        + u16::from(e.heat))
                    .min(255) as u8;
                    let dx = (usize::from(self.sin_table[e.a as usize]) * usize::from(e.b)) >> 8;
                    let px = (usize::from(e.x) + dx) & w_mask;
                    let py = usize::from(e.y) & h_mask;
                    self.heat[py * self.width + px] = bright;
                    self.emitters[idx].a = e.a.wrapping_add(e.d);
                }
                GenericSparkKind::RandomCloud => {
                    if self.emitters.len() + self.particles.len() < self.limit_sparks {
                        self.particles.push(GenericSpark {
                            kind: GenericSparkKind::RandomCloudParticle,
                            x: e.x.wrapping_add(self.random.next_byte() & 0x1f) & (w_mask as u8),
                            y: e.y.wrapping_add(self.random.next_byte() & 0x1f) & (h_mask as u8),
                            heat: e.heat,
                            a: (self.random.next_byte() & 0x1f).wrapping_sub(0x0f),
                            b: 0x81, c: 0, d: e.d,
                        });
                    }
                    if (self.random.next_byte() & 1) != 0 {
                        let step = (self.random.next_byte() & 0xf).wrapping_sub(7);
                        self.emitters[idx].x = self.emitters[idx].x.wrapping_add(step) & (w_mask as u8);
                    }
                    if (self.random.next_byte() & 1) != 0 {
                        let step = (self.random.next_byte() & 0xf).wrapping_sub(7);
                        self.emitters[idx].y = self.emitters[idx].y.wrapping_add(step) & (h_mask as u8);
                    }
                }
                GenericSparkKind::CustomCloud => {
                    if self.emitters.len() + self.particles.len() < self.limit_sparks {
                        self.particles.push(GenericSpark {
                            kind: GenericSparkKind::CustomCloudParticle,
                            x: e.x.wrapping_add(self.random.next_byte() & 0x1f) & (w_mask as u8),
                            y: e.y.wrapping_add(self.random.next_byte() & 0x1f) & (h_mask as u8),
                            heat: e.heat,
                            a: e.a, b: e.b, c: e.d, d: 0,
                        });
                    }
                    let dx = (self.random.next_byte() & 7).wrapping_sub(self.random.next_byte() & 7);
                    let dy = (self.random.next_byte() & 7).wrapping_sub(self.random.next_byte() & 7);
                    self.emitters[idx].x = self.emitters[idx].x.wrapping_add(dx) & (w_mask as u8);
                    self.emitters[idx].y = self.emitters[idx].y.wrapping_add(dy) & (h_mask as u8);
                }
                GenericSparkKind::Wheel => {
                    if self.emitters.len() + self.particles.len() < self.limit_sparks {
                        self.particles.push(GenericSpark {
                            kind: GenericSparkKind::WheelParticle,
                            x: e.x, y: e.y, heat: e.heat,
                            a: 0, b: e.a, c: e.b, d: e.d,
                        });
                    }
                    self.emitters[idx].a = e.a.wrapping_add(e.c);
                }
                GenericSparkKind::Gametes => {
                    if self.random.next_byte() < 0x14
                        && self.emitters.len() + self.particles.len() < self.limit_sparks
                    {
                        self.particles.push(GenericSpark {
                            kind: GenericSparkKind::GametesParticle,
                            x: e.x.wrapping_add(self.random.next_byte() & 0x1f) & (w_mask as u8),
                            y: e.y.wrapping_add(self.random.next_byte() & 0x1f) & (h_mask as u8),
                            heat: e.heat,
                            a: self.random.next_byte(),
                            b: 0,
                            c: e.c,
                            d: self.random.next_byte(),
                        });
                    }
                    if (self.random.next_byte() & 1) != 0 {
                        let step = (self.random.next_byte() & 0xf).wrapping_sub(7);
                        self.emitters[idx].x = self.emitters[idx].x.wrapping_add(step) & (w_mask as u8);
                    }
                    if (self.random.next_byte() & 1) != 0 {
                        let step = (self.random.next_byte() & 0xf).wrapping_sub(7);
                        self.emitters[idx].y = self.emitters[idx].y.wrapping_add(step) & (h_mask as u8);
                    }
                }
                GenericSparkKind::Sprinkler => {
                    if self.emitters.len() + self.particles.len() < self.limit_sparks {
                        self.particles.push(GenericSpark {
                            kind: GenericSparkKind::SprinklerParticle,
                            x: e.x, y: e.y, heat: e.heat,
                            a: e.a, b: e.b, c: e.c, d: 2,
                        });
                    }
                    self.emitters[idx].a = e.a.wrapping_add(e.d);
                }
                GenericSparkKind::BlazeParticle
                | GenericSparkKind::OzEmitParticle
                | GenericSparkKind::ConeParticle
                | GenericSparkKind::RandomCloudParticle
                | GenericSparkKind::CustomCloudParticle
                | GenericSparkKind::WheelParticle
                | GenericSparkKind::SprinklerParticle
                | GenericSparkKind::GametesParticle => {}
            }
        }
        let mut particles = std::mem::take(&mut self.particles);
        // 2000acc4 swaps the final record into an expired slot, then
        // 2000aceb advances even on removal. Process its replacement next tick.
        let mut cursor = 0;
        while cursor < particles.len() {
            let i = cursor;
            cursor += 1;
            let p = &mut particles[i];
            match p.kind {
                GenericSparkKind::BlazeParticle => {
                    p.heat = p.heat.wrapping_sub(5);
                    if p.heat > 0xfa {
                        particles.swap_remove(i);
                        continue;
                    }
                    self.heat[(p.y as usize & h_mask) * self.width + (p.x as usize & w_mask)] = p.heat;
                    step_prob_axis(&mut p.x, p.a as i8, w_mask as u8, &mut self.random);
                    step_prob_axis(&mut p.y, p.b as i8, h_mask as u8, &mut self.random);
                }
                GenericSparkKind::OzEmitParticle => {
                    p.heat = p.heat.wrapping_sub(p.d);
                    if p.heat <= p.d {
                        particles.swap_remove(i);
                        continue;
                    }
                    self.heat[(p.y as usize & h_mask) * self.width + (p.x as usize & w_mask)] = p.heat;
                    step_prob_axis(&mut p.x, p.a as i8, w_mask as u8, &mut self.random);
                    step_prob_axis(&mut p.y, p.b as i8, h_mask as u8, &mut self.random);
                }
                GenericSparkKind::ConeParticle => {
                    p.c = p.c.wrapping_sub(1);
                    if p.c == 0 {
                        particles.swap_remove(i);
                        continue;
                    }
                    self.heat[(p.y as usize & h_mask) * self.width + (p.x as usize & w_mask)] = p.heat;
                    step_prob_axis(&mut p.x, p.a as i8, w_mask as u8, &mut self.random);
                    step_prob_axis(&mut p.y, p.b as i8, h_mask as u8, &mut self.random);
                    if p.b < 0x7a {
                        p.b = p.b.wrapping_add(3);
                    }
                }
                GenericSparkKind::RandomCloudParticle => {
                    p.c = p.c.wrapping_add(4);
                    if p.c >= 0xfa {
                        particles.swap_remove(i);
                        continue;
                    }
                    self.heat[(p.y as usize & h_mask) * self.width + (p.x as usize & w_mask)] = p.c;
                    step_prob_axis(&mut p.x, p.a as i8, w_mask as u8, &mut self.random);
                    p.y = p.y.wrapping_sub(2) & (h_mask as u8);
                }
                GenericSparkKind::CustomCloudParticle => {
                    p.c = p.c.wrapping_add(4);
                    if p.c >= 0xfa {
                        particles.swap_remove(i);
                        continue;
                    }
                    self.heat[(p.y as usize & h_mask) * self.width + (p.x as usize & w_mask)] = p.c;
                    step_prob_axis(&mut p.x, p.a as i8, w_mask as u8, &mut self.random);
                    step_prob_axis(&mut p.y, p.b as i8, h_mask as u8, &mut self.random);
                }
                GenericSparkKind::WheelParticle => {
                    p.c = p.c.wrapping_sub(1);
                    if p.c == 255 {
                        particles.swap_remove(i);
                        continue;
                    }
                    self.heat[(p.y as usize & h_mask) * self.width + (p.x as usize & w_mask)] = p.heat;
                    let ang_byte = p.b;
                    let fixed = u16::from_le_bytes([p.a, p.b]).wrapping_add(u16::from(p.d) * 0x10);
                    let [na, nb] = fixed.to_le_bytes();
                    p.a = na;
                    p.b = nb;
                    let vx = self.sin_table[ang_byte as usize].wrapping_sub(0x7f) as i8;
                    let vy = self.sin_table[ang_byte.wrapping_add(0x40) as usize].wrapping_sub(0x7f) as i8;
                    step_prob_axis(&mut p.x, vx, w_mask as u8, &mut self.random);
                    step_prob_axis(&mut p.y, vy, h_mask as u8, &mut self.random);
                }
                GenericSparkKind::SprinklerParticle => {
                    p.c = p.c.wrapping_sub(1);
                    if p.c == 255 {
                        particles.swap_remove(i);
                        continue;
                    }
                    self.heat[(p.y as usize & h_mask) * self.width + (p.x as usize & w_mask)] = p.heat;
                    // Type 0x28 uses a quarter-turn offset and a bias of 128.
                    let vx = self.sin_table[p.a.wrapping_add(64) as usize].wrapping_sub(128) as i8;
                    p.a = p.a.wrapping_add(p.d);
                    let vy = p.b as i8;
                    step_prob_axis(&mut p.x, vx, w_mask as u8, &mut self.random);
                    step_prob_axis(&mut p.y, vy, h_mask as u8, &mut self.random);
                }
                GenericSparkKind::GametesParticle => {
                    p.c = p.c.wrapping_sub(1);
                    if p.c == 255 {
                        particles.swap_remove(i);
                        continue;
                    }
                    self.heat[(p.y as usize & h_mask) * self.width + (p.x as usize & w_mask)] = p.heat;
                    p.a = p.a.wrapping_add(7);
                    let mut u = p.a & 0x7f;
                    if u > 0x3f {
                        u = 0x7f - u;
                    }
                    let idx = u.wrapping_add(p.d);
                    let vx = self.sin_table[idx as usize].wrapping_sub(0x7f) as i8;
                    let vy = self.sin_table[idx.wrapping_add(0x40) as usize].wrapping_sub(0x7f) as i8;
                    step_prob_axis(&mut p.x, vx, w_mask as u8, &mut self.random);
                    step_prob_axis(&mut p.y, vy, h_mask as u8, &mut self.random);
                }
                _ => {}
            }
        }
        self.particles = particles;
        filter_purple_heat_sized(&mut self.heat, self.width, self.height, self.base_heat, self.rising);
    }

    pub fn advance(&mut self, time: f32) -> Option<&[u8]> {
        if !time.is_finite() || time < 0.0 { return None; }
        match self.last_time.replace(time) {
            None => {}
            Some(last) => {
                if time <= last { return None; }
                self.accumulated += time - last;
                if self.accumulated < self.frame_dt { return None; }
                // StepTextureProcedureOnSchedule retains one pending frame after a stall.
                self.accumulated = (self.accumulated - self.frame_dt).min(self.frame_dt);
                self.step();
            }
        }
        for (dst, &index) in self.rgba.chunks_exact_mut(4).zip(&self.heat) {
            dst.copy_from_slice(&self.palette[index as usize]);
        }
        Some(&self.rgba)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_sparks_use_one_heat_field_and_distinct_palettes() {
        let script = b"TexProcedure 'Sparks::Test' ( USize=128 VSize=128 Spark 'Sparkle' ( X=0 Y=0 Heat=255 A=1 B=1 C=0 D=0 ) )";
        let mut a = GenericSparkFire::from_named_script(script, "sparks::test", [[0;4];256]).unwrap();
        let mut b = GenericSparkFire::from_named_script(script, "sparks::test",
            std::array::from_fn(|i| [i as u8, 0, 0, 255])).unwrap();
        a.initialize_pixels(&vec![128; 128 * 128]);
        a.advance(1.0);
        assert_eq!(&b.apply_shared_indices(&a).unwrap()[..4], &[128, 0, 0, 255]);
        let mut rng = ProcedureRandom::live();
        assert!(b.advance_live(1.0, &mut rng).is_none());
        assert_eq!(rng.index, 8);
    }

    #[test]
    fn expired_spark_defers_the_replacement_until_next_tick() {
        let script = b"TexProcedure 'Sparks::Test' ( USize=128 VSize=128 Spark 'Blaze' ( X=0 Y=0 Heat=255 A=1 B=1 C=0 D=0 ) )";
        let mut fire = GenericSparkFire::from_named_script(script, "sparks::test", [[0;4];256]).unwrap();
        let mut p = fire.emitters.pop().unwrap();
        p.kind = GenericSparkKind::BlazeParticle;
        fire.particles = vec![GenericSpark { heat: 0, ..p }, p];
        fire.step();
        assert_eq!(fire.particles.len(), 1);
        assert_eq!(fire.particles[0].heat, 255);
        fire.step();
        assert_eq!(fire.particles[0].heat, 250);
    }

    #[test]
    fn live_spark_sequence() {
        let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let script = std::fs::read(std::path::Path::new(&dir).join("Effectors/basic/spark_procedures.ses")).unwrap();
        let mut rng = ProcedureRandom::live();
        assert_eq!(rng.words[0], 551969131);
        let mut fires = [4,3,2,1].map(|i| GenericSparkFire::from_named_script(
            &script, &format!("sparks::hellfire0{i}"), [[0;4];256]).unwrap());
        // RendOGL random word indices after each bind, including two startup draws.
        for fire in &mut fires { fire.advance(0.0); }
        for (frame, expected) in [[54, 2, 60, 63], [45, 49, 37, 31],
            [13, 39, 21, 43], [25, 26, 2, 62]].into_iter().enumerate() {
            for (fire, index) in fires.iter_mut().zip(expected) {
                let time = 1.0 + frame as f32 * 0.05;
                assert!(fire.advance_live(time, &mut rng).is_some());
                assert!(fire.advance_live(time, &mut rng).is_none());
                assert_eq!(rng.index, index);
            }
        }
    }
    #[test]
    fn shipped_ctf_base_preview_when_available() {
        let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let script = std::fs::read(std::path::Path::new(&dir).join("Effectors/basic/spark_procedures.ses")).unwrap();
        let palette = std::array::from_fn(|i| [0, 0, i as u8, 255]);
        let mut fire = DeskFire::from_ctf_script(&script, palette).unwrap();
        assert!(!fire.emitters.is_empty());
        let storage = fire.advance(0).as_ptr();
        let mut reference = DeskFire::from_ctf_script(&script, palette).unwrap();
        for frame in 1..=24 {
            let actual = fire.step_ctf();
            assert_eq!(actual.as_ptr(), storage);
            assert_eq!(actual, reference.advance(frame));
        }
        assert!(fire.advance(100).iter().any(|pixel| pixel[2] > 0));
    }

    #[test]
    fn shipped_enter_spark_procedures_advance_when_available() {
        let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let script = std::fs::read(std::path::Path::new(&dir).join("Effectors/basic/spark_procedures.ses")).unwrap();
        let palette = std::array::from_fn(|i| [i as u8, i as u8, i as u8, 255]);
        for name in [
            "sparks::monitornoise",
            "sparks::hellfire01",
            "sparks::hellfire02",
            "sparks::hellfire03",
            "sparks::hellfire04",
            "sparks::hellfire05",
            "sparks::hellfire06",
            "sparks::hellfire07",
            "sparks::hellfire08",
            "sparks::hellfire09",
            "sparks::hellfire10",
            "sparks::hellfire11",
            "sparks::hellfire12",
            "sparks::hellfire13",
            "sparks::hellrising01",
            "sparks::hellslime01",
            "sparks::helllightning01",
            "sparks::lightningblue256_01",
            "sparks::lightningblue256_02",
        ] {
            let mut proc = GenericSparkFire::from_named_script(&script, name, palette).unwrap();
            assert!(!proc.emitters.is_empty(), "{name}");
            let expected_len = proc.width() * proc.height() * 4;
            let mut nonzero = false;
            for step in 0..10 {
                if let Some(rgba) = proc.advance(step as f32 * 0.05) {
                    assert_eq!(rgba.len(), expected_len, "{name}");
                    if rgba.chunks_exact(4).any(|px| px[0] > 0) {
                        nonzero = true;
                    }
                }
            }
            assert!(nonzero, "{name} should emit pixels");
        }
    }

    #[test]
    fn spark_schedule_keeps_one_pending_frame_for_the_next_clock_tick() {
        let script = b"TexProcedure 'Sparks::Test' ( FrameRate=25 Spark 'Sparkle' ( X=0 Y=0 Heat=255 A=1 B=1 C=0 D=0 ) )";
        let mut fire = GenericSparkFire::from_named_script(script, "sparks::test", [[0; 4]; 256]).unwrap();
        fire.advance(0.0).unwrap();
        fire.advance(1.0).unwrap();
        assert!(fire.advance(1.0).is_none());
        assert!(fire.advance(1.001).is_some());
        assert!(fire.advance(1.002).is_none());
    }

    #[test]
    fn ramp_lightning_spark_decays_along_line() {
        let script = b"TexProcedure 'Sparks::TestRamp' ( USize=128 VSize=128 FrameRate=25 Heat=149 LimitSparks=1024 Spark 'RampLightning' ( X=64 Y=64 Heat=240 A=32 B=0 C=3 D=0 ) )";
        let palette = std::array::from_fn(|i| [i as u8, i as u8, i as u8, 255]);
        let mut proc = GenericSparkFire::from_named_script(script, "sparks::testramp", palette).unwrap();
        proc.draw_lightning_line(proc.emitters[0], 30);
        assert_eq!(proc.random.index, 33);
        let column_max = |x: usize| proc.heat.chunks_exact(128).map(|row| row[x]).max().unwrap();
        assert_eq!(column_max(64), 233);
        assert_eq!(column_max(95), 36);
        assert_eq!(column_max(96), 0);
        assert!(proc.heat.chunks_exact(128).filter(|row| row.iter().any(|&v| v != 0)).count() > 2);
    }

    #[test]
    fn purple_filter_uses_next_row_and_saved_first_row() {
        let mut heat = vec![0; 128 * 128];
        heat[128 + 10] = 200;
        heat[20] = 200;
        filter_purple_heat(&mut heat);
        // Next-row pixels contribute to the current row, not the next one.
        assert_eq!(heat[10], 44);
        assert_eq!(heat[11], 0);
        assert_eq!(heat[2 * 128 + 10], 0);
        // The last row uses the first row as it was before filtering.
        assert_eq!(heat[127 * 128 + 20], 44);
        assert_eq!(heat[127 * 128 + 21], 0);
    }

    #[test]
    fn purple_filter_last_row_wraps_horizontally_within_that_row() {
        let mut heat = vec![0; 128 * 128];
        heat[127] = 100;
        heat[128 * 128 - 1] = 200;
        filter_purple_heat(&mut heat);
        assert_eq!(heat[127 * 128], 44);
    }

    #[test]
    fn procedure_random_uses_lagged_word_and_updates_next_slot() {
        let mut random = ProcedureRandom { words: std::array::from_fn(|i| i as u32), index: 0 };
        assert_eq!(random.next_byte(), 32);
        assert_eq!(random.words[1], 33);
        assert_eq!(random.index, 1);
        assert_eq!(random.next_byte(), 33);
        assert_eq!(random.words[2], 35);
    }

    #[test]
    fn blaze_spawns_type_20_with_two_random_velocities_and_decay_five() {
        let script = b"TexProcedure 'Sparks::HellFire05' ( USize=128 VSize=128 FrameRate=25 Heat=149 LimitSparks=1024 Spark 'Blaze' ( X=10 Y=10 Heat=255 A=0 B=0 C=0 D=0 ) )";
        let mut fire = PurpleFloorFire::from_script(script, [[0, 0, 0, 255]; 256]).unwrap();
        fire.random.words = [0; 64];
        fire.random.words[33] = 20;
        fire.random.words[34] = 240;
        fire.step();
        assert_eq!(fire.particles.len(), 1);
        let particle = &fire.particles[0];
        assert_eq!((particle.x, particle.y, particle.heat, particle.dx, particle.dy),
            (11, 9, 250, 20, -16));
    }

    #[test]
    fn purple_schedule_runs_at_most_one_step_after_a_delay() {
        let script = b"TexProcedure 'Sparks::HellFire05' ( USize=128 VSize=128 FrameRate=25 Heat=149 LimitSparks=1024 Spark 'Blaze' ( X=1 Y=1 Heat=255 A=0 B=0 C=0 D=0 ) )";
        let mut fire = PurpleFloorFire::from_script(script, [[0, 0, 0, 255]; 256]).unwrap();
        fire.advance(0.0).unwrap();
        fire.advance(1.0).unwrap();
        assert_eq!(fire.accumulated, 0.04);
        assert!(fire.advance(1.001).is_some());
        assert!(fire.advance(1.002).is_none());
    }

    #[test]
    fn shipped_hellfire05_blaze_preview_when_available() {
        let Some(dir) = std::env::var_os("SHINE_TEST_DATA_DIRECTORY") else { return };
        let script = std::fs::read(std::path::Path::new(&dir).join("Effectors/basic/spark_procedures.ses")).unwrap();
        let palette = std::array::from_fn(|i| [i as u8, 0, i as u8, 255]);
        let mut fire = PurpleFloorFire::from_script(&script, palette).unwrap();
        assert_eq!(fire.emitters.len(), 65);
        let first = fire.advance(0.0).unwrap().to_vec();
        assert!(fire.advance(0.01).is_none());
        let next = fire.advance(0.041).unwrap();
        assert_ne!(first, next);
        assert!(next.chunks_exact(4).any(|p| p[0] > 0));
        assert!(fire.particles.len() <= 1024 - fire.emitters.len());
        assert!(fire.advance(f32::NAN).is_none());
    }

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
