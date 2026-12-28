use super::*;

// 0043ceca / 0043cf79 keep the first product on the FPU stack, then
// reload the scale and store the remaining products as floats.
fn grid_rgb(v: Point, extended: bool) -> [u8; 3] {
    let [r, g, b] = stored(v);
    let max = peak([r, g, b]);
    if max <= 255. {
        return [v[0], g, b].map(|c| c as u8);
    }
    let factor = 255. / max;
    let red = scaled_red(r, max, extended);
    [
        red,
        (factor as f32 * g as f32) as u8,
        (factor as f32 * b as f32) as u8,
    ]
}

#[test]
fn v50_grid_truncates_live_ambient_red_before_saturation() {
    // konst grid point 108203. All 418 input contributions match Wine.
    let rgb = [103.99999653832312, 128.4708366394043, 152.96717071533203];
    assert_eq!(grid_rgb(rgb, true), [103, 128, 152]);
    assert_eq!(grid_rgb(stored(rgb), true), [104, 128, 152]);
}

impl Tracer<'_> {
    // A solid leaf covering the whole search cube rules out all 80
    // corner probes. Stop at the first split that touches the cube.
    fn buried(&self, p: Point) -> bool {
        let mut id = 0;
        loop {
            match self.scene.trace_nodes[id] {
                TraceNode::Leaf { solid } => return solid,
                TraceNode::Split {
                    normal,
                    distance,
                    axis,
                    children,
                } => {
                    let (d, radius) = if axis < 3 {
                        (p[axis as usize] - distance, 18.)
                    } else {
                        let normal = normal.map(f64::from);
                        (
                            dot(normal, p) - distance,
                            18. * normal.map(f64::abs).iter().sum::<f64>() + 0.001,
                        )
                    };
                    if d.abs() <= radius {
                        return false;
                    }
                    id = children[usize::from(d < 0.)] as usize;
                }
            }
        }
    }

    // 0043ca32: move solid samples to the first open corner of an
    // expanding cube. A completely buried sample stays all zero.
    fn grid_position(&mut self, p: Point) -> Option<Point> {
        if self.open(p) {
            return Some(p);
        }
        if self.buried(p) {
            return None;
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
    pub(super) fn grid(
        &self,
        model: &[u8],
        options: LightOptions,
        previous: Option<&[u8]>,
    ) -> Result<Vec<u8>, String> {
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
        // 004432a0 computes the grid bounds even when tracing is disabled.
        if options.no_grid {
            return match previous {
                Some(data) if data.len() == count * 8 => Ok(data.to_vec()),
                Some(_) => Err("SGridPoints size does not match world bounds".into()),
                None => Ok(vec![0; count * 8]),
            };
        }
        let mut bytes = Vec::with_capacity(count * 8);
        const BATCH: usize = 128;
        options.workers.ordered(
            count.div_ceil(BATCH),
            3,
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
                    tracer.contributions(
                        p,
                        None,
                        0,
                        self.sources.styles[&0].iter(),
                        |dir, color| {
                            let color = stored(color);
                            sum = stored(add(sum, scale(stored_xy(dir), length(color))));
                            lights.push((stored(dir), color));
                        },
                    );
                    // v51 0043ea7f stores all three normalized components.
                    let v51 = self.format == Format::V51;
                    let direction = if v51 {
                        stored(normalized(sum))
                    } else {
                        stored_xy(normalized(sum))
                    };
                    let mut ambient = self.sources.ambient;
                    let mut direct = BLACK;
                    for &(dir, color) in &lights {
                        let weight = dot(direction, dir).max(0.);
                        direct = add(direct, scale(color, weight));
                        ambient = add(ambient, scale(color, 0.25 * (1. - weight)));
                        if !v51 {
                            direct[2] = f64::from(direct[2] as f32);
                            ambient[1] = f64::from(ambient[1] as f32);
                            ambient[2] = f64::from(ambient[2] as f32);
                        }
                    }
                    // 0043ce47 / 0043eb50 reload green and blue for the
                    // ambient mix. Red stays live in both versions.
                    for k in 1..3 {
                        direct[k] = f64::from(direct[k] as f32);
                        if v51 {
                            ambient[k] = f64::from(ambient[k] as f32);
                        }
                    }
                    let pack = if v51 { atlas::lightmap_rgb } else { grid_rgb };
                    let mut mixed = add(ambient, scale(direct, 0.25));
                    if self.x87 && extended::near_midpoint(mixed[0], lights.len()) {
                        mixed[0] =
                            extended::ambient_red(self.sources.ambient[0], sum, &lights, v51);
                    }
                    // 0043ce43 stores ambient red for the peak test, but
                    // 0043ceea truncates the live sum unless scaling ran.
                    // Direct red is always reloaded at 0043cf0f.
                    bytes.extend(pack(mixed, self.x87));
                    if !v51 {
                        direct[0] = f64::from(direct[0] as f32);
                    }
                    bytes.extend(pack(direct, self.x87));
                    // v50 keeps Z live through the second normalization.
                    // Both versions reload all components for acos/atan2
                    // (0043d028 / 0043ec2a).
                    bytes.extend(angles(stored(normalized(direction)), v51));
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

fn angles([x, y, z]: Point, v51: bool) -> [u8; 2] {
    // 0043d09f / 0043d0ba use signed truncation before keeping the low byte.
    // 0043eca2 / 0043ecca convert to degrees before scaling by 255/360.
    let encode = |angle: f64| {
        if v51 {
            angle * 180. * std::f64::consts::FRAC_1_PI * (255. / 360.)
        } else {
            angle * 40.58451048824233
        }
    };
    if x == 0. && y == 0. {
        [if z > 0. { 0 } else { 128 }, 0]
    } else {
        [
            encode(z.clamp(-1., 1.).acos()) as u8,
            encode(y.atan2(x)) as i32 as u8,
        ]
    }
}
