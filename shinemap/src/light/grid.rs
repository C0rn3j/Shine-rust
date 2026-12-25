use super::*;

impl Tracer<'_> {
    // 0043ca32: move solid samples to the first open corner of an
    // expanding cube. A completely buried sample stays all zero.
    fn grid_position(&mut self, p: Point) -> Option<Point> {
        if self.open(p) {
            return Some(p);
        }
        for r in 9..=18 {
            for mask in 0..8 {
                let q = from_fn(|i| p[i] + if mask & (1 << i) == 0 { -r } else { r } as f64);
                if self.open(q) {
                    return Some(q);
                }
            }
        }
        None
    }
}

impl Scene<'_> {
    pub(super) fn grid(&self, model: &[u8], workers: crate::Workers) -> Result<Vec<u8>, String> {
        // 0043d0e0 uses disk bounds directly. Match the runtime's one-unit
        // expansion (200123b0, 2000fca0) so boundary maps pass its size check.
        let min = vector(model, 0);
        let max = vector(model, 12);
        let step = [64., 64., 128.];
        let mut origin = BLACK;
        let mut dims = [0; 3];
        let mut count = 1usize;
        for i in 0..3 {
            let lo = ((min[i] - 1.) / step[i]).ceil();
            let hi = ((max[i] + 1.) / step[i]).floor();
            if !lo.is_finite() || !hi.is_finite() {
                return Err("invalid world bounds".into());
            }
            if hi < lo {
                return Ok(Vec::new());
            }
            origin[i] = lo * step[i];
            dims[i] = (hi - lo + 1.) as usize;
            count = count
                .checked_mul(dims[i])
                .filter(|&n| n <= 0x200000)
                .ok_or("light grid exceeds 16 MiB")?;
        }
        let mut bytes = Vec::with_capacity(count * 8);
        const BATCH: usize = 128;
        workers.ordered(
            count.div_ceil(BATCH),
            |batch| {
                let mut tracer = self.tracer(None);
                let mut bytes = Vec::with_capacity(BATCH * 8);
                let mut lights = Vec::new();
                for index in batch * BATCH..((batch + 1) * BATCH).min(count) {
                    let xyz = [
                        index % dims[0],
                        index / dims[0] % dims[1],
                        index / dims[0] / dims[1],
                    ];
                    let p = from_fn(|i| origin[i] + xyz[i] as f64 * step[i]);
                    let Some(p) = tracer.grid_position(p) else {
                        bytes.extend([0; 8]);
                        continue;
                    };
                    lights.clear();
                    let mut sum = BLACK;
                    tracer.contributions(p, None, 0, |dir, color| {
                        sum = add(sum, scale(dir, length(color)));
                        lights.push((dir, color));
                    });
                    let direction = normalized(sum);
                    let mut ambient = self.sources.ambient;
                    let mut direct = BLACK;
                    for &(dir, color) in &lights {
                        let weight = dot(direction, dir).max(0.);
                        direct = add(direct, scale(color, weight));
                        ambient = add(ambient, scale(color, 0.25 * (1. - weight)));
                    }
                    bytes.extend(rgb(add(ambient, scale(direct, 0.25))));
                    bytes.extend(rgb(direct));
                    bytes.extend(angles(normalized(direction)));
                }
                Ok(bytes)
            },
            |_, chunk| {
                bytes.extend(chunk);
                Ok(())
            },
        )?;
        Ok(bytes)
    }
}

fn angles([x, y, z]: Point) -> [u8; 2] {
    // 0043d09f / 0043d0ba use signed truncation before keeping the low byte.
    const K: f64 = 40.58451048824233;
    if x == 0. && y == 0. {
        [if z > 0. { 0 } else { 128 }, 0]
    } else {
        [
            (z.clamp(-1., 1.).acos() * K) as u8,
            (y.atan2(x) * K) as i32 as u8,
        ]
    }
}
