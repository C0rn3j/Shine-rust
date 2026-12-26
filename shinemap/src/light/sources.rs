use super::*;
use crate::brush::{Plane, cross};
use std::collections::BTreeMap;

pub(super) struct Sources {
    pub ambient: Point,
    pub styles: BTreeMap<usize, Vec<Light>>,
    pub sky: Vec<(Point, Point)>,
    pub sky_portals: Vec<(usize, usize)>,
    pub sun: Point,
    pub sun_dir: Point,
    sky_color: Point,
    point_scale: f64,
    area_scale: f64,
    format: Format,
}

pub(super) struct Light {
    pub origin: Point,
    color: Point,
    kind: Kind,
}

enum Kind {
    Local {
        intensity: f64,
        linear: bool,
        cone: Option<(Point, f64)>,
        attenuation: Attenuation,
    },
    Area {
        plane: Plane,
        polygon: Vec<Point>,
        two_sided: bool,
    },
}

// 00463ea0 records these additional object properties only for VL.
#[derive(Clone, Copy, Default)]
pub(super) struct Attenuation {
    pub(super) area_normal: Option<Point>,
    // 00463ea0 stores a float for beams. Grid and classic tracing use
    // 00442060's truncated integer even during a volume bake.
    beam_power: Option<f32>,
    beam_color: Option<[f32; 3]>,
    source_index: usize,
    secondary: bool,
    flags: i32,
    distance: f64,
    angle: f64,
    pub(super) cone: Option<(Point, f64)>,
}

impl Attenuation {
    pub(super) fn beam_order(self) -> (bool, usize) {
        (self.beam_power.is_none(), self.source_index)
    }

    pub(super) fn area(normal: Point) -> Self {
        Self {
            area_normal: Some(normal),
            ..Self::default()
        }
    }
    // 0045f3d0 tests the sample center before clipping the texel area.
    // Linear lights apply the cone factor before subtracting distance.
    pub(super) fn cone_factor(self, origin: Point, p: Point, delta: Point) -> f64 {
        let Some((axis, slope)) = self.cone else {
            return 1.;
        };
        let depth = f64::from((-dot(delta, axis)) as f32);
        if depth <= 0. {
            return 0.;
        }
        let center = stored(add(origin, scale(axis, depth)));
        let radial = length(stored(sub(p, center))) as f32;
        f64::from((((depth * slope) as f32 - radial) / 32.).clamp(0., 1.))
    }

    pub(super) fn volume_strength(self, power: f64, cosine: f64, distance: f64) -> f64 {
        self.strength(power, cosine, distance, self.flags & 1 != 0)
    }

    pub(super) fn radius(self, power: f64) -> f64 {
        if self.flags & 1 != 0 && self.flags & 2 == 0 {
            power * f64::from(0.000125_f32)
        } else {
            power.sqrt()
        }
    }

    // 0045f3d0: flag 8 overrides 4, and 2 overrides linear falloff.
    fn strength(self, intensity: f64, mut cosine: f64, d: f64, linear: bool) -> f64 {
        cosine = cosine.min(1.);
        // 004608f3 stores the complement, its power, and the final
        // cosine separately before applying atten_anglescale.
        if self.flags & 12 != 0 {
            let complement = f64::from((1. - cosine) as f32);
            let exponent = if self.flags & 8 != 0 { 3 } else { 2 };
            cosine = 1. - f64::from(complement.powi(exponent) as f32);
        }
        cosine = f64::from(cosine as f32);
        if self.angle > 0. {
            cosine = f64::from((cosine / self.angle) as f32).min(1.);
        }
        let distance = if self.distance > 0. {
            self.distance
        } else {
            1.
        };
        if self.flags & 2 != 0 {
            cosine
        } else if linear {
            intensity * f64::from(0.000125_f32) * cosine - distance * d
        } else {
            intensity / (distance * d * d) * cosine
        }
    }
}

fn get<'a>(e: &Entity<'a>, key: &[u8]) -> &'a [u8] {
    e.properties
        .iter()
        .rev()
        .find(|p| p.0 == key)
        .map_or(b"", |p| p.1)
}
pub(super) fn vec3(e: &Entity<'_>, key: &[u8]) -> Point {
    let mut values = get(e, key)
        .split(|b| b.is_ascii_whitespace())
        .filter(|v| !v.is_empty());
    from_fn(|_| {
        values
            .next()
            .and_then(|v| std::str::from_utf8(v).ok()?.parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or_default() as f64
    })
}
fn number(e: &Entity<'_>, key: &[u8]) -> f64 {
    vec3(e, key)[0]
}
fn fallback(value: f64, default: f64) -> f64 {
    if value == 0. { default } else { value }
}
fn by_peak(v: Point) -> Point {
    if peak(v) == 0. {
        BLACK
    } else {
        scale(v, 1. / peak(v))
    }
}
fn present(v: Point) -> bool {
    v.iter().any(|x| x.abs() > 0.001)
}

// 004423e0 and 004642f0 split on the first oversized axis.
// Only unsplit windings add point lights.
pub(super) fn split_emitter(
    polygon: &[Point],
    pending: &mut Vec<Vec<Point>>,
    front_first: bool,
) -> Result<bool, String> {
    for axis in 0..3 {
        let lo = polygon
            .iter()
            .map(|p| p[axis])
            .fold(f64::INFINITY, f64::min);
        let hi = polygon
            .iter()
            .map(|p| p[axis])
            .fold(f64::NEG_INFINITY, f64::max);
        if hi - lo <= 999. {
            continue;
        }
        // The stack pops the last half first. A positive clip normal
        // retains the lower half. 004642f0 visits the upper half first.
        for sign in if front_first { [1., -1.] } else { [-1., 1.] } {
            let mut part = polygon.to_vec();
            let mut cut = Plane {
                normal: BLACK,
                distance: sign * f64::from(((lo + hi) * 0.5) as f32),
            };
            cut.normal[axis] = sign;
            cut.clip_precision::<true>(&mut part, &mut Vec::new(), f64::from(0.1f32))?;
            pending.push(part);
        }
        return Ok(true);
    }
    Ok(false)
}

impl Sources {
    pub(super) fn sky_value(&self) -> Option<i32> {
        present(self.sky_color).then(|| length(self.sky_color) as i32)
    }

    pub(super) fn volume_sky(&self) -> Option<(Point, f64)> {
        present(self.sky_color).then(|| {
            (
                stored(by_peak(self.sky_color)),
                f64::from(length(self.sky_color) as f32),
            )
        })
    }

    // 0043818f: kind-4 flares use the same point scale as light entities.
    pub fn flare(
        &mut self,
        surface: usize,
        style: usize,
        origin: Point,
        color: Point,
        value: i32,
    ) -> Result<(), String> {
        if style > 255 || !origin.iter().chain(&color).all(|x| x.is_finite()) {
            return Err("invalid flare light".into());
        }
        self.styles.entry(style).or_default().push(Light {
            origin,
            color,
            kind: Kind::Local {
                intensity: (fallback(value as f64, 200.) * self.point_scale) as i32 as f64,
                attenuation: Attenuation {
                    source_index: surface,
                    ..Default::default()
                },
                linear: false,
                cone: None,
            },
        });
        Ok(())
    }

    // 00438470 and 0043a640. Mirror objects::serialize's switched groups,
    // since the input entities still carry their original style properties.
    pub fn new(
        entities: &[Entity<'_>],
        world: &World,
        options: LightOptions,
        materials: &Materials,
        format: Format,
        disk_order: bool,
    ) -> Result<Self, String> {
        let point_scale = f64::from(options.point_power_scale());
        let area_scale = f64::from(0.75 * options.area_scale);
        if !point_scale.is_finite() || !area_scale.is_finite() {
            return Err("invalid LIGHT scale".into());
        }
        let w = entities.first().ok_or("lighting needs worldspawn")?;
        let mut styles = BTreeMap::<usize, Vec<Light>>::new();
        styles.insert(0, Vec::new());
        let mut groups = Vec::<&[u8]>::new();
        let mut targets = BTreeMap::new();
        for e in entities {
            let name = get(e, b"targetname");
            if !name.is_empty() {
                targets.entry(format.light_target(name)).or_insert(e);
            }
        }
        for (object_order, e) in entities.iter().enumerate() {
            if !get(e, b"classname")
                .get(..5)
                .is_some_and(|c| c.eq_ignore_ascii_case(b"light"))
            {
                continue;
            }
            let name = get(e, b"targetname");
            let mut style = number(e, b"style") as i32;
            if !name.is_empty() {
                let id = groups
                    .iter()
                    .position(|g| g.eq_ignore_ascii_case(name))
                    .unwrap_or_else(|| {
                        groups.push(name);
                        groups.len() - 1
                    });
                style = 32 + id as i32;
            }
            let override_style = number(e, b"_style") as i32;
            if override_style != 0 {
                style = override_style;
            }
            if style > 255 {
                return Err("light style exceeds 255".into());
            }
            let origin = vec3(e, b"origin");
            let raw_color = if get(e, b"_color").is_empty() {
                [1.; 3]
            } else {
                vec3(e, b"_color")
            };
            let color = stored(by_peak(raw_color));
            let intensity = fallback(number(e, b"light"), fallback(number(e, b"_light"), 300.));
            let target = get(e, b"target");
            let cone = targets.get(&format.light_target(target)).map(|t| {
                // 00438768 / 00442335 spill the length after normalizing.
                let axis = stored(sub(vec3(t, b"origin"), origin));
                let distance = fallback(f64::from(length(axis) as f32), 64.);
                let slope = (fallback(number(e, b"radius"), 64.) + 16.) / distance;
                (stored(normalized(axis)), f64::from(slope as f32))
            });
            let linear_flag = match format {
                Format::V50 => 8,
                Format::V51 => 1,
            };
            let flags = number(e, b"spawnflags") as i32;
            let beam_power = (intensity * point_scale) as f32;
            if options.volume.is_some() && !beam_power.is_finite() {
                return Err("nonfinite volume light power".into());
            }
            let kind = Kind::Local {
                intensity: (intensity * point_scale) as i32 as f64,
                linear: flags & linear_flag != 0,
                attenuation: if options.volume.is_some() {
                    Attenuation {
                        beam_power: Some(beam_power),
                        // 004640a7 stores the reciprocal before multiplying
                        // each channel. Classic and grid lights divide directly.
                        beam_color: Some({
                            let max = peak(raw_color) as f32;
                            let scale = if max == 0. { 1. } else { max.recip() };
                            raw_color.map(|c| c as f32 * scale)
                        }),
                        source_index: object_order,
                        flags,
                        distance: number(e, b"atten_distscale"),
                        angle: number(e, b"atten_anglescale"),
                        cone,
                        ..Default::default()
                    }
                } else {
                    Attenuation::default()
                },
                cone,
            };
            styles
                .entry(style.max(0) as usize)
                .or_default()
                .push(Light {
                    origin,
                    color,
                    kind,
                });
        }
        let mut sky = Vec::new();
        let mut sky_portals = Vec::new();
        let mut fallback_sky = Default::default();
        let mut last = None;
        let mut found = false;
        // 0043a640 / 00440940 visit SBrushes and SBrushSides in disk
        // order. The BSP writer prepends brushes and sorts axial sides;
        // standalone LIGHT receives these records already reordered.
        let count = w.brushes.len().min(world.brushes.len());
        for i in 0..count {
            let index = if disk_order { i } else { count - 1 - i };
            let brush = &world.brushes[index];
            let faces = &w.brushes[index];
            for (side_index, side) in brush.sides.iter().enumerate() {
                let Some(face) = side.source.and_then(|k| faces.get(k)) else {
                    continue;
                };
                if face.material.is_empty() {
                    continue;
                }
                last = Some(face.material);
                if face.overrides.unwrap_or_default()[1] & 4 != 0 {
                    found = true;
                    fallback_sky = materials.sky(face.material);
                    if !fallback_sky.disabled {
                        sky.push((brush.mins, brush.maxs));
                        if options.volume.is_some() {
                            sky_portals.push((index, side_index));
                            continue;
                        }
                    }
                    break;
                }
            }
        }
        let suppress =
            options.legacy_bugs && found && last.is_some_and(|name| materials.sky(name).disabled);
        let (direction, sun) = if let Some(planet) = entities.iter().find(|e| {
            get(e, b"classname").eq_ignore_ascii_case(b"planet")
                && number(e, b"spawnflags") as i32 != 0
        }) {
            (
                add(vec3(planet, b"origin"), [0., 0., 2000.]),
                vec3(planet, b"suncolor"),
            )
        } else {
            let dir = vec3(w, b"sunorg");
            let color = vec3(w, b"suncolor");
            (
                if present(dir) {
                    dir
                } else {
                    fallback_sky.direction
                },
                if present(color) {
                    color
                } else {
                    fallback_sky.sun
                },
            )
        };
        let sky_color = vec3(w, b"skycolor");
        Ok(Self {
            format,
            point_scale,
            area_scale,
            ambient: scale(vec3(w, b"_color"), number(w, b"ambient")),
            styles,
            sky,
            sky_portals,
            sun_dir: normalized(if present(direction) {
                direction
            } else {
                [0.45, 0.30, 0.90]
            }),
            sun: if !suppress && present(sun) {
                sun
            } else {
                BLACK
            },
            sky_color: if suppress {
                BLACK
            } else if present(sky_color) {
                sky_color
            } else {
                fallback_sky.diffuse
            },
        })
    }

    // 00437e20 / 00437860. Default material subdivision and white emission
    // when no effector or texture header color is available.
    pub fn emitter(
        &mut self,
        emission: Emission,
        vertices: impl Iterator<Item = Point>,
        normal: Point,
    ) -> Result<(), String> {
        let polygon: Vec<_> = vertices.collect();
        // 00437e20 / 004429f0 build a second winding with reversed
        // vertices and normal. Its origin lies on the other side.
        if emission.emit_back {
            self.winding_light(emission, polygon.clone(), normal)?;
            let mut back = polygon;
            back.reverse();
            self.winding_light(emission, back, sub(BLACK, normal))
        } else {
            self.winding_light(emission, polygon, normal)
        }
    }

    fn winding_light(
        &mut self,
        Emission {
            style,
            flags,
            value,
            color,
            ..
        }: Emission,
        vertices: Vec<Point>,
        normal: Point,
    ) -> Result<(), String> {
        let (hue, power) = if flags & 4 != 0 {
            if !present(self.sky_color) {
                return Ok(());
            }
            (stored(by_peak(self.sky_color)), length(self.sky_color))
        } else if value != 0. {
            (color, value)
        } else {
            return Ok(());
        };
        if !(0..=255).contains(&style) {
            return Err("surface light style outside 0..255".into());
        }
        let mut pending = vec![vertices];
        let mut subdivided = false;
        while let Some(polygon) = pending.pop() {
            if polygon.len() < 3 {
                continue;
            }
            if split_emitter(&polygon, &mut pending, false)? {
                subdivided = true;
                continue;
            }
            // 0046bfb0 accumulates into the float output vector.
            let center = stored(scale(
                polygon
                    .iter()
                    .copied()
                    .fold(BLACK, |sum, p| stored(add(sum, p))),
                1. / polygon.len() as f64,
            ));
            let plane = Plane {
                normal,
                distance: f64::from(dot(center, normal) as f32),
            };
            let origin = stored(add(center, normal));
            // v51 004423e0 adds a point light only for an unsplit winding.
            // 00449931 defaults to 5% of the integer area power and a
            // further 24 units along the normal. It uses the material hue
            // even when the area emission comes from skycolor.
            let extra = if self.format == Format::V51 && !subdivided {
                let area = polygon[1..].windows(2).fold(0f32, |sum, pair| {
                    let a = stored(sub(pair[0], polygon[0]));
                    let b = stored(sub(pair[1], polygon[0]));
                    (f64::from(sum) + length(stored(cross(a, b))) * 0.5) as f32
                });
                if area <= 0. || area > 20_000_000. {
                    continue;
                }
                let flux = (power * (self.area_scale / 3.) * f64::from(area)) as f32 as i32;
                (f64::from(flux) * f64::from(0.05f32)) as i32
            } else {
                0
            };
            let lights = self.styles.entry(style as usize).or_default();
            lights.push(Light {
                origin,
                color: stored(scale(scale(hue, power), self.area_scale)),
                kind: Kind::Area {
                    plane,
                    polygon,
                    two_sided: flags & 0x400 != 0,
                },
            });
            if extra != 0 {
                lights.push(Light {
                    origin: stored(add(origin, scale(normal, 24.))),
                    color,
                    kind: Kind::Local {
                        intensity: f64::from(extra),
                        attenuation: Attenuation {
                            secondary: true,
                            ..Default::default()
                        },
                        linear: false,
                        cone: None,
                    },
                });
            }
        }
        Ok(())
    }
}

// 0043b0a5 / 0043f200 and 0043ee64 store all components, but use
// the live Z times its stored copy for the squared length.
fn stored_vector(v: Point) -> (Point, f64) {
    let [x, y, z] = stored(v);
    ([x, y, z], v[2] * z + y * y + x * x)
}

// 0043cb45 / 0043e877 recompute the direction after evaluation.
// Only Y is spilled before normalization.
fn grid_direction([x, y, z]: Point) -> Point {
    normalized([x, f64::from(y as f32), z])
}

// 004387f0 / 0043ed00: store the normalized directions, cosine and
// running angle sum as floats. Close the polygon with its first ray.
pub(super) fn form_factor(polygon: &[Point], p: Point, n: Point) -> f64 {
    let ray = |vertex| stored(normalized(stored(sub(vertex, p))));
    let first = ray(polygon[0]);
    let mut a = first;
    let mut sum = 0f32;
    for b in polygon[1..].iter().copied().map(ray).chain([first]) {
        let (edge, squared) = stored_vector(cross(a, b));
        let sine = squared.sqrt();
        if sine >= 0.0001 {
            let cosine = f64::from(dot(a, b) as f32).clamp(-1., 1.);
            let axis = stored(scale(edge, 1. / sine));
            let next = f64::from(sum) + dot(axis, n) * cosine.acos();
            sum = next as f32;
            if next > 6.3 || f64::from(sum) < -6.3 {
                return 0.;
            }
        }
        a = b;
    }
    f64::from(sum) / std::f64::consts::TAU
}

#[test]
fn planar_grid_keeps_emitters_at_the_visibility_boundary() {
    let lo = [-4., 1., 0.];
    let hi = [4., 8., 2.];
    let mut light = Light {
        origin: [0., 0., 0.],
        color: [1.; 3],
        kind: Kind::Local {
            intensity: 7500.,
            attenuation: Attenuation::default(),
            linear: false,
            cone: None,
        },
    };
    for format in [Format::V50, Format::V51] {
        assert!(light.reaches(lo, hi, [0., -1., 0.], format));
        assert!(!light.reaches(lo, hi, [0., 1., 0.], format));
        assert!(light.reaches(lo, hi, [1., 0., 0.], format));
        // sqrt(7500) lies between 86 and 87. Only the near edge of
        // this grid is close enough to receive the light.
        let n = [0., -1., 0.];
        let far = [4., 128., 2.];
        assert!(light.reaches([-4., 86., 0.], far, n, format));
        assert!(!light.reaches([-4., 87., 0.], far, n, format));
        assert!(light.reaches([-4., 87., 0.], far, scale(n, 2.), format));
    }
    // At the furthest corner, the emitter plane distance is exactly -1.
    // The v51 receiver test also admits equality at the bottom of the grid.
    light.kind = Kind::Area {
        plane: Plane {
            normal: [0., -1., 0.],
            distance: 0.,
        },
        polygon: vec![],
        two_sided: false,
    };
    assert!(light.reaches(lo, hi, [0., 0., 1.], Format::V51));
    assert!(!light.reaches([-4., 1.001, 0.], hi, [0., 0., 1.], Format::V51));
}

impl Light {
    // VL casts ordinary point lights as six pyramids.
    pub(super) fn volume_point(&self) -> Option<(f64, Point, Attenuation)> {
        match self.kind {
            Kind::Local {
                intensity,
                attenuation,
                ..
            } if !attenuation.secondary => Some((
                attenuation.beam_power.map_or(intensity, f64::from),
                attenuation
                    .beam_color
                    .map_or(self.color, |c| c.map(f64::from)),
                attenuation,
            )),
            _ => None,
        }
    }

    // Conservative bounds for a whole planar sample grid. Use the actual
    // nudged samples: the surface polygon can be smaller than its atlas rect.
    pub fn reaches(&self, lo: Point, hi: Point, n: Point, format: Format) -> bool {
        let support = |axis: Point| from_fn(|k| if axis[k] < 0. { lo[k] } else { hi[k] });
        if format == Format::V51 && dot(n, self.origin) < dot(n, support(n.map(|x| -x))) {
            return false;
        }
        match self.kind {
            Kind::Area {
                plane, two_sided, ..
            } => two_sided || plane.signed(support(plane.normal)) as f32 >= -1.,
            Kind::Local {
                intensity,
                linear,
                cone,
                ..
            } => {
                // Inverse-square emitters are discarded at strength <= 1.
                // The cone multiplier cannot exceed one. Allow extra room
                // for the f32 direction components in the cosine.
                if !linear || cone.is_some() {
                    let delta =
                        from_fn(|k| (lo[k] - self.origin[k]).max(self.origin[k] - hi[k]).max(0.));
                    if dot(delta, delta) > intensity.abs() * length(n) * 1.00001 {
                        return false;
                    }
                }
                // With an axial normal the cosine sign is determined by
                // one coordinate even after rounding the light direction.
                for k in 0..3 {
                    if n[(k + 1) % 3] == 0. && n[(k + 2) % 3] == 0. {
                        return (n[k] > 0. && self.origin[k] > lo[k])
                            || (n[k] < 0. && self.origin[k] < hi[k]);
                    }
                }
                true
            }
        }
    }

    // 0043aee0 / 0043c700. Grid samples have no receiving plane.
    pub fn evaluate(
        &self,
        p: Point,
        normal: Option<Point>,
        format: Format,
        volume: bool,
        blocked: impl FnOnce() -> bool,
    ) -> Option<(Point, Point)> {
        // 0043efe0 rejects emitters behind the receiver before dispatch,
        // including two-sided area emitters. v50 skips this test.
        if format == Format::V51 && normal.is_some_and(|n| dot(n, self.origin) < dot(n, p)) {
            return None;
        }
        let delta = sub(self.origin, p);
        let dir;
        let strength = match &self.kind {
            Kind::Local {
                intensity,
                linear,
                cone,
                attenuation,
            } => {
                let (offset, squared) = stored_vector(delta);
                let linear_scale = f64::from(0.000125_f32);
                // Grid illumination has no cosine or cone. 0043e430 tests
                // strength and blockage before 0043e877 computes a direction.
                // Distant inverse-square lights cannot pass the >1 cutoff.
                let Some(n) = normal else {
                    if !linear && squared >= *intensity {
                        return None;
                    }
                    let distance = squared.sqrt();
                    let d = distance.max(16.);
                    let power = if *linear {
                        intensity * linear_scale - d
                    } else {
                        intensity / (d * d)
                    };
                    let power = f64::from(power as f32);
                    if power <= 1. || blocked() {
                        return None;
                    }
                    return Some((grid_direction(delta), scale(self.color, power)));
                };
                let distance = squared.sqrt();
                if distance == 0. {
                    return None;
                }
                dir = scale(offset, distance.recip());
                // v51 clamps point and spot attenuation after normalizing.
                let d = if format == Format::V51 {
                    distance.max(16.)
                } else {
                    distance
                };
                // 0043b0f4 stores normalized components as floats while
                // keeping the distance on the FPU stack for attenuation.
                let c = dot(n, stored(dir));
                if c <= 0. {
                    return None;
                }
                let volume_power = attenuation.beam_power.map_or(*intensity, f64::from);
                let strength = if let Some((axis, slope)) = cone {
                    let z = -(delta[2] * axis[2] + offset[1] * axis[1] + offset[0] * axis[0]);
                    if z < 0. {
                        return None;
                    }
                    // The projected point has one live component, Z at
                    // 0043b1f3 and X at 0043f331. v50 also spills the X/Y
                    // differences before computing the radial distance.
                    let projected = add(self.origin, scale(*axis, z));
                    let mut radial = sub(p, stored(projected));
                    match format {
                        Format::V50 => {
                            radial = stored(radial);
                            radial[2] = p[2] - projected[2];
                        }
                        Format::V51 => radial[0] = p[0] - projected[0],
                    }
                    let margin = f64::from((z * slope) as f32) - f64::from(length(radial) as f32);
                    if margin <= 0. {
                        return None;
                    }
                    let strength = if volume {
                        attenuation.strength(volume_power, c, d, *linear)
                    } else {
                        intensity / (d * d) * c
                    };
                    strength * (margin / 32.).min(1.)
                } else if volume {
                    attenuation.strength(volume_power, c, d, *linear)
                } else if *linear {
                    intensity * linear_scale * c - d
                } else {
                    intensity / (d * d) * c
                };
                let strength = f64::from(strength as f32);
                if strength <= 1. || blocked() {
                    return None;
                }
                strength
            }
            Kind::Area {
                plane,
                polygon,
                two_sided,
            } => {
                // 0043f0b8 spills the distance before tracing. Nearby
                // surface samples are stored again before form-factor evaluation.
                let d = plane.signed(p);
                let d = if normal.is_some() {
                    f64::from(d as f32)
                } else {
                    d
                };
                if (!two_sided && d < if normal.is_some() { -1. } else { 1. }) || blocked() {
                    return None;
                }
                // Trace before computing the projected solid angle. Only
                // grid samples consume the direction of an area light.
                let receiver = if let Some(n) = normal {
                    dir = BLACK;
                    n
                } else {
                    // 0043e4dd uses the stored offset for the polygon
                    // projection, independently of the grid direction.
                    let (offset, squared) = stored_vector(delta);
                    if squared == 0. {
                        return None;
                    }
                    dir = grid_direction(delta);
                    stored(scale(offset, squared.sqrt().recip()))
                };
                let sample = if normal.is_some() && d.abs() < 8. {
                    stored(add(p, scale(plane.normal, 8. - d)))
                } else {
                    p
                };
                let f = form_factor(polygon, sample, receiver);
                if f <= 0. && !two_sided {
                    return None;
                }
                f.abs()
            }
        };
        Some((dir, scale(self.color, strength)))
    }
}
