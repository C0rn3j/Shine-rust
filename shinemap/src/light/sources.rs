use super::*;
use crate::brush::{Plane, cross};
use std::collections::BTreeMap;

pub(super) struct Sources {
    pub ambient: Point,
    pub styles: BTreeMap<usize, Vec<Light>>,
    pub sky: Vec<(Point, Point)>,
    pub sun: Point,
    pub sun_dir: Point,
    sky_color: Point,
    point_scale: f64,
    area_scale: f64,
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
    },
    Area {
        plane: Plane,
        polygon: Vec<Point>,
        two_sided: bool,
    },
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

impl Sources {
    pub(super) fn sky_value(&self) -> Option<i32> {
        present(self.sky_color).then(|| length(self.sky_color) as i32)
    }

    // 0043818f: kind-4 flares use the same point scale as light entities.
    pub fn flare(
        &mut self,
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
    ) -> Result<Self, String> {
        let point_scale = f64::from(7500. * options.point_scale);
        let area_scale = f64::from(0.75 * options.area_scale);
        if !point_scale.is_finite() || !area_scale.is_finite() {
            return Err("invalid LIGHT scale".into());
        }
        let w = entities.first().ok_or("lighting needs worldspawn")?;
        let mut styles = BTreeMap::<usize, Vec<Light>>::new();
        styles.insert(0, Vec::new());
        let mut groups = Vec::<&[u8]>::new();
        for e in entities {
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
            let color = if get(e, b"_color").is_empty() {
                [1.; 3]
            } else {
                by_peak(vec3(e, b"_color"))
            };
            let intensity = fallback(number(e, b"light"), fallback(number(e, b"_light"), 300.));
            let target = get(e, b"target");
            let cone = entities
                .iter()
                .find(|t| !target.is_empty() && get(t, b"targetname") == target)
                .map(|t| {
                    let axis = sub(vec3(t, b"origin"), origin);
                    (
                        normalized(axis),
                        (fallback(number(e, b"radius"), 64.) + 16.) / fallback(length(axis), 64.),
                    )
                });
            let kind = Kind::Local {
                intensity: (intensity * point_scale) as i32 as f64,
                linear: number(e, b"spawnflags") as i32 & 8 != 0,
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
        let mut fallback_sky = Default::default();
        for (faces, brush) in w.brushes.iter().zip(&world.brushes) {
            if let Some(face) = faces
                .iter()
                .find(|f| f.overrides.unwrap_or_default()[1] & 4 != 0)
            {
                fallback_sky = materials.sky(face.material);
                if !fallback_sky.disabled {
                    sky.push((brush.mins, brush.maxs));
                }
            }
        }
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
            point_scale,
            area_scale,
            ambient: scale(vec3(w, b"_color"), number(w, b"ambient")),
            styles,
            sky,
            sun_dir: normalized(if present(direction) {
                direction
            } else {
                [0.45, 0.30, 0.90]
            }),
            sun: if present(sun) { sun } else { BLACK },
            sky_color: if present(sky_color) {
                sky_color
            } else if format == Format::V50
                && options.legacy_bugs
                && let Some(color) = fallback_sky.legacy_diffuse
            {
                color
            } else {
                fallback_sky.diffuse
            },
        })
    }

    // 00437e20 / 00437860. Default material subdivision and white emission
    // when no effector or texture header color is available.
    pub fn emitter(
        &mut self,
        Emission {
            flags,
            value,
            color,
        }: Emission,
        vertices: impl Iterator<Item = Point>,
        normal: Point,
    ) -> Result<(), String> {
        let color = if flags & 4 != 0 {
            if !present(self.sky_color) {
                return Ok(());
            }
            scale(by_peak(self.sky_color), length(self.sky_color))
        } else if value != 0 || flags & 1 != 0 {
            scale(color, fallback(value as f64, 200.))
        } else {
            return Ok(());
        };
        let mut pending = vec![vertices.collect::<Vec<_>>()];
        while let Some(polygon) = pending.pop() {
            if polygon.len() < 3 {
                continue;
            }
            let mut split = false;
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
                for sign in [-1., 1.] {
                    let mut part = polygon.clone();
                    let mut cut = Plane {
                        normal: BLACK,
                        distance: sign * (lo + hi) * 0.5,
                    };
                    cut.normal[axis] = sign;
                    cut.clip(&mut part, &mut Vec::new(), 0.1)?;
                    pending.push(part);
                }
                split = true;
                break;
            }
            if split {
                continue;
            }
            let center = scale(
                polygon.iter().copied().fold(BLACK, add),
                1. / polygon.len() as f64,
            );
            let plane = Plane {
                normal,
                distance: dot(center, normal),
            };
            self.styles.get_mut(&0).unwrap().push(Light {
                origin: add(center, normal),
                color: scale(color, self.area_scale),
                kind: Kind::Area {
                    plane,
                    polygon,
                    two_sided: flags & 0x400 != 0,
                },
            });
        }
        Ok(())
    }
}

// 004387f0: projected solid angle divided by pi.
fn form_factor(polygon: &[Point], p: Point, n: Point) -> f64 {
    let mut a = normalized(sub(*polygon.last().unwrap(), p));
    let mut sum = 0.;
    for &vertex in polygon {
        let b = normalized(sub(vertex, p));
        let edge = cross(a, b);
        let sine = length(edge);
        if sine > 1e-6 {
            sum += dot(edge, n) / sine * sine.atan2(dot(a, b));
        }
        a = b;
    }
    sum / std::f64::consts::TAU
}

impl Light {
    // 0043aee0 / 0043c700. Grid samples have no receiving plane.
    pub fn evaluate(&self, p: Point, normal: Option<Point>) -> Option<(Point, Point)> {
        let delta = sub(self.origin, p);
        let dir = normalized(delta);
        let strength = match &self.kind {
            Kind::Local {
                intensity,
                linear,
                cone,
            } => {
                let d = if normal.is_none() {
                    length(delta).max(16.)
                } else {
                    length(delta)
                };
                // 0043b0f4 stores normalized components as floats while
                // keeping the distance on the FPU stack for attenuation.
                let c = normal.map_or(1., |n| dot(n, dir.map(|x| f64::from(x as f32))));
                if d == 0. || c <= 0. {
                    return None;
                }
                let strength = if let (Some(_), Some((axis, slope))) = (normal, cone) {
                    let z = -dot(delta, *axis);
                    let margin = z * slope - length(add(delta, scale(*axis, z)));
                    if z < 0. || margin <= 0. {
                        return None;
                    }
                    intensity / (d * d) * c * (margin / 32.).min(1.)
                } else if *linear {
                    intensity * 0.000125 * c - d
                } else {
                    intensity / (d * d) * c
                };
                let strength = f64::from(strength as f32);
                if strength <= 1. {
                    return None;
                }
                strength
            }
            Kind::Area {
                plane,
                polygon,
                two_sided,
            } => {
                let d = plane.signed(p);
                if !two_sided && d < if normal.is_some() { -1. } else { 1. } {
                    return None;
                }
                let sample = if normal.is_some() && d.abs() < 8. {
                    add(p, scale(plane.normal, 8. - d))
                } else {
                    p
                };
                let f = form_factor(polygon, sample, normal.unwrap_or(dir));
                if f <= 0. && !two_sided {
                    return None;
                }
                f.abs()
            }
        };
        Some((dir, scale(self.color, strength)))
    }
}
