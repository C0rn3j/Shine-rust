//! Convex source brushes. Keep clipping intermediates in f64 until disk conversion.
use crate::map::Face;
use std::array::from_fn;

pub type Point = [f64; 3];
const EXTENT: f64 = 32768.;
const NORMAL_EPSILON: f64 = 1e-5;
const DIST_EPSILON: f64 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    pub normal: Point,
    pub distance: f64,
}

#[derive(Debug)]
pub struct Side {
    pub plane: Plane,
    /// Generated collision bevels have no texture or draw polygon.
    pub source: Option<usize>,
    pub winding: Vec<Point>,
}

impl Side {
    pub fn area(&self) -> f64 {
        let Some((&origin, rest)) = self.winding.split_first() else {
            return 0.;
        };
        rest.windows(2)
            .map(|p| {
                let v = cross(sub(p[0], origin), sub(p[1], origin));
                dot(v, v).sqrt() * 0.5
            })
            .sum()
    }
}

#[derive(Debug)]
pub struct Brush {
    pub mins: Point,
    pub maxs: Point,
    /// First six sides: -X, +X, -Y, +Y, -Z, +Z.
    pub sides: Vec<Side>,
}

fn sub(a: Point, b: Point) -> Point {
    from_fn(|i| a[i] - b[i])
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(v: Point) -> Result<Point, String> {
    let length = dot(v, v).sqrt();
    if length == 0. || !length.is_finite() {
        return Err("degenerate plane".into());
    }
    Ok(v.map(|n| n / length))
}

fn snap(distance: f64) -> f64 {
    let rounded = (distance + 0.5).floor();
    if (distance - rounded).abs() < DIST_EPSILON {
        rounded
    } else {
        distance
    }
}

impl Plane {
    pub fn from_points(points: [[f32; 3]; 3]) -> Result<Self, String> {
        let [a, b, c] = points.map(|p| p.map(f64::from));
        let mut normal = unit(cross(sub(a, b), sub(c, b)))?;
        // FindPlaneFromPoints calculates distance before axial snapping.
        let distance = snap(dot(normal, a));
        for axis in 0..3 {
            if 1. - normal[axis].abs() < NORMAL_EPSILON {
                let sign = normal[axis].signum();
                normal = [0.; 3];
                normal[axis] = sign;
                break;
            }
        }
        Ok(Self { normal, distance })
    }

    fn signed(self, point: Point) -> f64 {
        dot(self.normal, point) - self.distance
    }

    fn matches(self, other: Self, sign: f64) -> bool {
        (self.distance - sign * other.distance).abs() < DIST_EPSILON
            && (0..3).all(|i| (self.normal[i] - sign * other.normal[i]).abs() < NORMAL_EPSILON)
    }

    fn base_winding(self) -> Result<Vec<Point>, String> {
        let n = self.normal;
        let mut seed = [0., 0., 1.];
        if n[2].abs() > n[0].abs().max(n[1].abs()) {
            seed = [1., 0., 0.];
        }
        let up = unit(sub(seed, n.map(|v| v * dot(seed, n))))?;
        let right = cross(up, n);
        Ok([(-1., 1.), (1., 1.), (1., -1.), (-1., -1.)]
            .map(|(r, u)| from_fn(|i| n[i] * self.distance + EXTENT * (r * right[i] + u * up[i])))
            .to_vec())
    }

    // Keep the inside half-space. Snap intersections with axial planes exactly.
    fn clip(self, points: &mut Vec<Point>, scratch: &mut Vec<Point>) -> Result<(), String> {
        if !points.iter().any(|&p| self.signed(p) < 0.) {
            points.clear();
            return Ok(());
        }
        if points.iter().all(|&p| self.signed(p) <= 0.) {
            return Ok(());
        }
        scratch.clear();
        for (i, &a) in points.iter().enumerate() {
            let b = points[(i + 1) % points.len()];
            let da = self.signed(a);
            let db = self.signed(b);
            if da <= 0. {
                scratch.push(a);
            }
            if (da < 0. && db > 0.) || (da > 0. && db < 0.) {
                let t = da / (da - db);
                scratch.push(from_fn(|k| {
                    if self.normal[k].abs() == 1. {
                        self.normal[k] * self.distance
                    } else {
                        a[k] + t * (b[k] - a[k])
                    }
                }));
            }
        }
        if scratch.len() > 128 {
            return Err("clipped face exceeds 128 points".into());
        }
        std::mem::swap(points, scratch);
        Ok(())
    }
}

fn validate_planes(faces: &[Face<'_>]) -> Result<Vec<Plane>, String> {
    let mut planes = Vec::new();
    for (i, face) in faces.iter().enumerate() {
        let plane = Plane::from_points(face.points).map_err(|e| format!("face {i}: {e}"))?;
        for (j, &previous) in planes.iter().enumerate() {
            if plane.matches(previous, 1.) {
                return Err(format!("face {i}: duplicate of plane {j}"));
            }
            if plane.matches(previous, -1.) {
                return Err(format!("face {i}: mirrored plane {j}"));
            }
        }
        planes.push(plane);
    }
    if planes.len() < 4 {
        return Err("a closed brush needs at least four planes".into());
    }
    Ok(planes)
}

fn bounds(sides: &[Side]) -> Result<(Point, Point), String> {
    let mut mins = [f64::INFINITY; 3];
    let mut maxs = [f64::NEG_INFINITY; 3];
    for side in sides {
        for p in &side.winding {
            for i in 0..3 {
                if !(-EXTENT..=EXTENT).contains(&p[i]) {
                    return Err("brush exceeds world bounds".into());
                }
                mins[i] = mins[i].min(p[i]);
                maxs[i] = maxs[i].max(p[i]);
            }
        }
    }
    if (0..3).any(|i| mins[i] >= maxs[i]) {
        return Err("brush has empty bounds".into());
    }
    Ok((mins, maxs))
}

impl Brush {
    pub fn volume(&self) -> f64 {
        let Some(&corner) = self.sides.iter().find_map(|s| s.winding.first()) else {
            return 0.;
        };
        self.sides
            .iter()
            .map(|s| -s.plane.signed(corner) * s.area())
            .sum::<f64>()
            / 3.
    }

    pub fn build(faces: &[Face<'_>]) -> Result<Self, String> {
        let planes = validate_planes(faces)?;
        let mut sides = Vec::new();
        let mut scratch = Vec::new();
        for (i, &plane) in planes.iter().enumerate() {
            let mut winding = plane.base_winding()?;
            for (j, &other) in planes.iter().enumerate() {
                if i != j {
                    other.clip(&mut winding, &mut scratch)?;
                }
            }
            if winding.len() < 3 {
                return Err(format!("face {i}: empty after clipping"));
            }
            // A surviving seed edge can falsely close a brush missing a face.
            for (k, &a) in winding.iter().enumerate() {
                let b = winding[(k + 1) % winding.len()];
                if !planes
                    .iter()
                    .enumerate()
                    .any(|(j, &p)| j != i && p.signed(a).abs() < 1e-7 && p.signed(b).abs() < 1e-7)
                {
                    return Err(format!("face {i}: unbounded edge"));
                }
            }
            sides.push(Side {
                plane,
                source: Some(i),
                winding,
            });
        }
        let (mins, maxs) = bounds(&sides)?;
        let mut brush = Self { mins, maxs, sides };
        if brush.volume() <= 0. {
            return Err("brush has no volume".into());
        }
        brush.add_axial_bevels();
        Ok(brush)
    }

    fn add_axial_bevels(&mut self) {
        for axis in 0..3 {
            for (index, sign) in [-1., 1.].into_iter().enumerate() {
                let dest = axis * 2 + index;
                let source = self
                    .sides
                    .iter()
                    .position(|s| s.plane.normal[axis] == sign)
                    .unwrap_or_else(|| {
                        let mut normal = [0.; 3];
                        normal[axis] = sign;
                        let distance = snap(if sign < 0. {
                            -self.mins[axis]
                        } else {
                            self.maxs[axis]
                        });
                        self.sides.push(Side {
                            plane: Plane { normal, distance },
                            source: None,
                            winding: vec![],
                        });
                        self.sides.len() - 1
                    });
                self.sides.swap(dest, source);
            }
        }
    }
}
