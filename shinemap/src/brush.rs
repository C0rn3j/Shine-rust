//! Convex source brushes. Keep clipping intermediates in f64 until disk conversion.
use crate::map::Face;
use std::array::from_fn;
use std::collections::HashMap;

pub type Point = [f64; 3];
const EXTENT: f64 = 32768.;
const NORMAL_EPSILON: f64 = 1e-5;
const DIST_EPSILON: f64 = 0.01;

/// Read the first side's contents after any material overrides have been applied.
pub fn is_origin(faces: &[Face<'_>]) -> bool {
    faces
        .first()
        .and_then(|face| face.overrides)
        .is_some_and(|[contents, ..]| contents & 0x0100_0000 != 0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    pub normal: Point,
    pub distance: f64,
}

/// Paired map planes. Flipping the low index bit reverses the half-space.
#[derive(Default)]
pub struct PlaneTable {
    edge_bevels: bool,
    planes: Vec<Plane>,
    // Keep compiler float stores separate from the f64 clipping geometry.
    disk_distances: Vec<f32>,
    buckets: HashMap<usize, Vec<u16>>,
}

impl PlaneTable {
    pub(crate) fn for_version(v51: bool) -> Self {
        Self {
            edge_bevels: v51,
            ..Self::default()
        }
    }

    pub(crate) fn intern_source(&mut self, points: [[f32; 3]; 3]) -> Result<(u16, Plane), String> {
        let (plane, distance) = Plane::source_plane(points)?;
        self.intern_stored(plane, distance)
    }

    pub(crate) fn translate(&mut self, index: u16, pivot: Point) -> Result<(u16, Plane), String> {
        let disk = self.stored_plane(index as usize);
        let distance = snap(stored(disk.distance - dot(disk.normal, pivot)));
        let mut plane = self.planes[index as usize];
        plane.distance = snap(plane.distance - dot(plane.normal, pivot));
        self.intern_stored(plane, distance as f32)
    }

    pub(crate) fn stored_plane(&self, index: usize) -> Plane {
        Plane {
            normal: self.planes[index].normal.map(stored),
            distance: f64::from(self.disk_distances[index]),
        }
    }

    pub fn planes(&self) -> &[Plane] {
        &self.planes
    }

    // Called after BSP allocation. ComputePlaneBasisVectors can zero a
    // component in one direction only. Keep the two disk normals distinct
    // when LIGHT clips a receiver against a brush (0045ca60).
    pub(crate) fn set_light_normal(&mut self, index: usize, normal: Point) {
        self.planes[index].normal = normal;
    }

    pub(crate) fn intern(&mut self, plane: Plane) -> Result<(u16, Plane), String> {
        self.intern_stored(plane, plane.distance as f32)
    }

    fn intern_stored(&mut self, plane: Plane, distance: f32) -> Result<(u16, Plane), String> {
        // Compare the values actually held in the compiler's plane table.
        // Rounding can move a bevel across the 0.01 reuse threshold.
        let candidate = Plane {
            normal: plane.normal.map(stored),
            distance: f64::from(distance),
        };
        let bucket = (distance.abs() as usize / 8) & 1023;
        for key in [(bucket + 1023) & 1023, bucket, (bucket + 1) & 1023] {
            if let Some(indices) = self.buckets.get(&key) {
                for &index in indices.iter().rev() {
                    if candidate.matches(self.stored_plane(index as usize)) {
                        return Ok((index, self.planes[index as usize]));
                    }
                }
            }
        }
        let first = u16::try_from(self.planes.len()).map_err(|_| "more than 65536 map planes")?;
        let inverse = Plane {
            // The original subtracts the normal from a zero vector. Unary
            // negation would write -0 for both unused axial components.
            normal: plane.normal.map(|n| 0. - n),
            distance: -plane.distance,
        };
        let negative_axis = plane.normal.contains(&-1.);
        self.planes.extend(if negative_axis {
            [inverse, plane]
        } else {
            [plane, inverse]
        });
        self.disk_distances.extend(if negative_axis {
            [-distance, distance]
        } else {
            [distance, -distance]
        });
        self.buckets
            .entry(bucket)
            .or_default()
            .extend([first, first + 1]);
        Ok((first + u16::from(negative_axis), plane))
    }

    /// Decoded SPlanes payload: three normal components, distance and type.
    pub fn encode_planes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.planes.len() * 20);
        for (&plane, &distance) in self.planes.iter().zip(&self.disk_distances) {
            for value in plane.normal.map(|n| n as f32).into_iter().chain([distance]) {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            // Classify the components actually written to SPlanes, including
            // diagonal ties introduced by rounding the construction normal.
            let disk = Plane {
                normal: plane.normal.map(stored),
                ..plane
            };
            bytes.extend_from_slice(&disk.kind().to_le_bytes());
        }
        bytes
    }
}

#[derive(Clone, Debug)]
pub struct Side {
    pub plane_index: u16,
    pub plane: Plane,
    /// Generated collision bevels have no source polygon.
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

#[derive(Clone, Debug)]
pub struct Brush {
    pub mins: Point,
    pub maxs: Point,
    /// First six sides: -X, +X, -Y, +Y, -Z, +Z.
    pub sides: Vec<Side>,
}

pub(crate) fn sub(a: Point, b: Point) -> Point {
    from_fn(|i| a[i] - b[i])
}

pub(crate) fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn unit(v: Point) -> Result<Point, String> {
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

fn stored(v: f64) -> f64 {
    f64::from(v as f32)
}

fn spill_xy([x, y, z]: Point) -> Point {
    [stored(x), stored(y), z]
}

// FindPlaneFromPoints (0042ef30 / 004302f0) stores X and Y of the
// second edge and cross product. Z remains in the x87 register stack.
pub(crate) fn plane_area(a: Point, b: Point, c: Point) -> Point {
    use crate::extended::Wide;
    let u = sub(a, b);
    let v = spill_xy(sub(c, b));
    // At 00430329..00430343 both products remain extended until
    // subtraction. Nearly parallel terms can cancel down to a tiny
    // component on the opposite (unsnapped) side of a rendered plane.
    let component = |j: usize, k: usize| {
        // A zero product cannot cancel significant digits. Ordinary
        // subtraction also preserves -0 - +0 in the encoded normal.
        let left = u[j] * v[k];
        let right = u[k] * v[j];
        if left == 0. || right == 0. {
            return stored(left - right);
        }
        Wide(u[j], 0.)
            .mul(v[k])
            .add(Wide(-u[k], 0.).mul(v[j]))
            .stored()
    };
    [component(1, 2), component(2, 0), u[0] * v[1] - u[1] * v[0]]
}

#[test]
fn reconstructed_diagonal_keeps_tiny_plane_component() {
    let area = plane_area([1., 1., 0.], [0.; 3], [-1., 0., 0.]);
    assert_eq!(area[1].to_bits(), (-0.0f64).to_bits());
    let plane = Plane::from_points([
        [16.984324, 0., -62.275745],
        [1004.90234, 0., 207.1569],
        [16.984324, -1024., -62.275745],
    ])
    .unwrap();
    assert_eq!(plane.normal[1] as f32, 2.4504756e-9);
}

impl Plane {
    pub fn from_points(points: [[f32; 3]; 3]) -> Result<Self, String> {
        Self::source_plane(points).map(|(plane, _)| plane)
    }

    fn source_plane(points: [[f32; 3]; 3]) -> Result<(Self, f32), String> {
        let [a, b, c] = points.map(|p| p.map(f64::from));
        let mut normal = unit(plane_area(a, b, c))?;
        // 0042effa..0042f020 reloads the normalized float components
        // before dotting with the first point, even for near-axial planes.
        let disk_distance = snap(stored(dot(normal.map(stored), a))) as f32;
        let distance = snap(dot(normal, a));
        for axis in 0..3 {
            // Both executables reload the stored component for the
            // axial test (004303e6). At slope 0.00447 the f64 normal
            // is inside the threshold but its f32 value is outside.
            if 1. - stored(normal[axis]).abs() < NORMAL_EPSILON {
                let sign = normal[axis].signum();
                normal = [0.; 3];
                normal[axis] = sign;
                break;
            }
        }
        Ok((Self { normal, distance }, disk_distance))
    }

    pub(crate) fn signed(self, point: Point) -> f64 {
        dot(self.normal, point) - self.distance
    }

    pub(crate) fn matches(self, other: Self) -> bool {
        (self.distance - other.distance).abs() < DIST_EPSILON
            && (0..3).all(|i| (self.normal[i] - other.normal[i]).abs() < NORMAL_EPSILON)
    }

    pub fn kind(self) -> u32 {
        let [x, y, z] = self.normal.map(f64::abs);
        match [x, y, z].iter().position(|&n| n == 1.) {
            Some(axis) => axis as u32,
            None if x >= y && x >= z => 3,
            None if y >= z => 4,
            None => 5,
        }
    }

    pub(crate) fn base_winding(self) -> Result<Vec<Point>, String> {
        self.seed_winding::<false>()
    }

    pub(crate) fn seed_winding<const FLOAT_STORES: bool>(self) -> Result<Vec<Point>, String> {
        let n = self.normal;
        let mut seed = [0., 0., 1.];
        if n[2].abs() > n[0].abs().max(n[1].abs()) {
            seed = [1., 0., 0.];
        }
        // 004502a0 spills the projected and normalized up vector's X/Y.
        // Keep full precision for the independent brush closure checks.
        let spill = |v| if FLOAT_STORES { spill_xy(v) } else { v };
        let store = |v| if FLOAT_STORES { stored(v) } else { v };
        let up = spill(unit(spill(sub(seed, n.map(|v| v * dot(seed, n)))))?);
        let right = cross(up, n).map(store);
        let center = n.map(|v| store(v * self.distance));
        Ok([(-1., 1.), (1., 1.), (1., -1.), (-1., -1.)]
            .map(|(r, u)| {
                from_fn(|i| {
                    if !FLOAT_STORES {
                        return center[i] + EXTENT * (r * right[i] + u * up[i]);
                    }
                    let side = center[i] + EXTENT * r * right[i];
                    // Only X remains in a register across the two corners.
                    let side = if i == 0 { side } else { store(side) };
                    store(side + EXTENT * u * store(up[i]))
                })
            })
            .to_vec())
    }

    // Keep the inside half-space. Snap intersections with axial planes exactly.
    pub(crate) fn clip(
        self,
        points: &mut Vec<Point>,
        scratch: &mut Vec<Point>,
        epsilon: f64,
    ) -> Result<(), String> {
        self.clip_precision::<false>(points, scratch, epsilon)
    }

    pub(crate) fn clip_precision<const FLOAT_STORES: bool>(
        self,
        points: &mut Vec<Point>,
        scratch: &mut Vec<Point>,
        epsilon: f64,
    ) -> Result<(), String> {
        let store = |v: f64| if FLOAT_STORES { f64::from(v as f32) } else { v };
        if !points.iter().any(|&p| self.signed(p) < -epsilon) {
            points.clear();
            return Ok(());
        }
        if points.iter().all(|&p| self.signed(p) <= epsilon) {
            return Ok(());
        }
        scratch.clear();
        for (i, &a) in points.iter().enumerate() {
            let b = points[(i + 1) % points.len()];
            let da = store(self.signed(a));
            let db = store(self.signed(b));
            if da <= epsilon {
                scratch.push(a);
            }
            if (da < -epsilon && db > epsilon) || (da > epsilon && db < -epsilon) {
                let t = store(da / (da - db));
                scratch.push(from_fn(|k| {
                    if self.normal[k].abs() == 1. {
                        self.normal[k] * self.distance
                    } else if FLOAT_STORES {
                        crate::extended::winding_coordinate(a[k], b[k], t)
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

#[test]
fn stored_clip_preserves_enter_bevel_height() {
    // Reconstructed enter brush 396, plane 3224. The Y=-96 cut
    // determines the normal and distance of edge bevel 3226.
    let mut points = vec![
        [984., -128., -8.000739097595215],
        [984., 32767.998046875, -8.001229286193848],
        [992., 32767.998046875, -12.001228332519531],
        [992., -128., -12.000571250915527],
    ];
    Plane {
        normal: [0., 1., 0.],
        distance: -96.,
    }
    .clip_precision::<true>(&mut points, &mut Vec::new(), 0.)
    .unwrap();
    assert_eq!(points[1], [984., -96., -8.000739097595215]);
}

fn validate_planes(
    faces: &[Face<'_>],
    table: &mut PlaneTable,
) -> Result<Vec<(u16, Plane)>, String> {
    let mut planes = Vec::new();
    for (i, face) in faces.iter().enumerate() {
        let (index, plane) = table
            .intern_source(face.points)
            .map_err(|e| format!("face {i}: {e}"))?;
        for (j, &(previous, _)) in planes.iter().enumerate() {
            if index == previous {
                return Err(format!("face {i}: duplicate of plane {j}"));
            }
            if index == previous ^ 1 {
                return Err(format!("face {i}: mirrored plane {j}"));
            }
        }
        planes.push((index, plane));
    }
    if planes.len() < 4 {
        return Err("a closed brush needs at least four planes".into());
    }
    Ok(planes)
}

pub(crate) fn bounds(sides: &[Side]) -> Result<(Point, Point), String> {
    let mut mins = [f64::INFINITY; 3];
    let mut maxs = [f64::NEG_INFINITY; 3];
    for side in sides {
        for p in &side.winding {
            for i in 0..3 {
                if !(-EXTENT..=EXTENT).contains(&p[i]) {
                    return Err("brush exceeds world bounds".into());
                }
                if p[i] < mins[i] {
                    mins[i] = p[i];
                }
                if p[i] > maxs[i] {
                    maxs[i] = p[i];
                }
            }
        }
    }
    if (0..3).any(|i| mins[i] >= maxs[i]) {
        return Err("brush has empty bounds".into());
    }
    Ok((mins, maxs))
}

impl Brush {
    // BuildBrushWindings runs again after translation, in axial-first
    // order. Bevels receive windings but never clip other sides.
    pub(crate) fn rebuild_windings(&mut self, table: &PlaneTable) -> Result<(), String> {
        let planes: Vec<_> = self
            .sides
            .iter()
            .map(|s| table.stored_plane(s.plane_index as usize))
            .collect();
        let mut scratch = Vec::new();
        for (i, plane) in planes.iter().enumerate() {
            let mut winding = plane.seed_winding::<true>()?;
            for (j, other) in planes.iter().enumerate() {
                if i != j && self.sides[j].source.is_some() {
                    other.clip_precision::<true>(&mut winding, &mut scratch, 0.)?;
                }
            }
            self.sides[i].winding = winding;
        }
        Ok(())
    }

    pub(crate) fn translate(&mut self, table: &mut PlaneTable, pivot: Point) -> Result<(), String> {
        self.mins = sub(self.mins, pivot);
        self.maxs = sub(self.maxs, pivot);
        for side in &mut self.sides {
            (side.plane_index, side.plane) = table.translate(side.plane_index, pivot)?;
            for point in &mut side.winding {
                *point = sub(*point, pivot);
            }
        }
        Ok(())
    }

    // 00401480 computes bounds before adding bevels. Recreate the float
    // winding stores for disk bounds without weakening f64 closure checks.
    pub(crate) fn model_bounds(&self, table: &PlaneTable) -> Result<(Point, Point), String> {
        if self.sides.iter().all(|s| s.plane.kind() < 3) {
            return Ok((self.mins, self.maxs));
        }
        bounds(&self.stored_sides(table)?)
    }

    pub(crate) fn stored_sides(&self, table: &PlaneTable) -> Result<Vec<Side>, String> {
        let mut sides: Vec<_> = self
            .sides
            .iter()
            .filter(|s| s.source.is_some())
            .cloned()
            .collect();
        sides.sort_by_key(|s| s.source);
        let planes: Vec<_> = sides
            .iter()
            .map(|s| table.stored_plane(s.plane_index as usize))
            .collect();
        let mut scratch = Vec::new();
        for (i, s) in sides.iter_mut().enumerate() {
            let mut winding = planes[i].seed_winding::<true>()?;
            for (j, other) in planes.iter().enumerate() {
                if i != j {
                    other.clip_precision::<true>(&mut winding, &mut scratch, 0.)?;
                }
            }
            s.winding = winding;
        }
        Ok(sides)
    }

    // 0042f290 copies the first side's texture when adding each bevel.
    // If -X itself was generated, it inherited the first source face.
    pub(crate) fn bevel_source(&self) -> usize {
        self.sides[0].source.unwrap_or(0)
    }
    pub fn center(&self) -> Point {
        from_fn(|axis| (self.mins[axis] + self.maxs[axis]) * 0.5)
    }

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
        Self::build_indexed(faces, &mut PlaneTable::default())
    }

    pub fn build_indexed(faces: &[Face<'_>], table: &mut PlaneTable) -> Result<Self, String> {
        let planes = validate_planes(faces, table)?;
        let mut sides = Vec::new();
        let mut scratch = Vec::new();
        for (i, &(plane_index, plane)) in planes.iter().enumerate() {
            let mut winding = plane.base_winding()?;
            for (j, &(_, other)) in planes.iter().enumerate() {
                if i != j {
                    other.clip(&mut winding, &mut scratch, 0.)?;
                }
            }
            // A diagonal cut can reduce an axial side to a line. Keep
            // its collision plane and source material in brush order.
            if winding.len() < 3 {
                winding.clear();
            }
            // A surviving seed edge can falsely close a brush missing a face.
            for (k, &a) in winding.iter().enumerate() {
                let b = winding[(k + 1) % winding.len()];
                if !planes.iter().enumerate().any(|(j, &(_, p))| {
                    j != i && p.signed(a).abs() < 1e-7 && p.signed(b).abs() < 1e-7
                }) {
                    return Err(format!("face {i}: unbounded edge"));
                }
            }
            sides.push(Side {
                plane_index,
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
        brush.add_axial_bevels(table)?;
        Ok(brush)
    }

    fn add_axial_bevels(&mut self, table: &mut PlaneTable) -> Result<(), String> {
        // 0042f290 takes missing axial planes from the stored brush windings.
        let stored_sides = if table.edge_bevels && self.sides.iter().any(|s| s.plane.kind() >= 3) {
            Some(self.stored_sides(table)?)
        } else {
            None
        };
        let (mins, maxs) = match &stored_sides {
            Some(sides) => bounds(sides)?,
            None => self.model_bounds(table)?,
        };
        for axis in 0..3 {
            for (index, sign) in [-1., 1.].into_iter().enumerate() {
                let dest = axis * 2 + index;
                let source = if let Some(existing) =
                    self.sides.iter().position(|s| s.plane.normal[axis] == sign)
                {
                    existing
                } else {
                    let mut normal = [0.; 3];
                    normal[axis] = sign;
                    let distance = snap(if sign < 0. { -mins[axis] } else { maxs[axis] });
                    let (plane_index, plane) = table.intern(Plane { normal, distance })?;
                    self.sides.push(Side {
                        plane_index,
                        plane,
                        source: None,
                        winding: vec![],
                    });
                    self.sides.len() - 1
                };
                self.sides.swap(dest, source);
            }
        }
        if let Some(sides) = stored_sides {
            self.add_edge_bevels(table, &sides)?;
        }
        Ok(())
    }

    // v51 004306b0: sweep each non-axial edge against the six box
    // directions. Test the unsnapped plane before interning its axial form.
    fn add_edge_bevels(&mut self, table: &mut PlaneTable, sides: &[Side]) -> Result<(), String> {
        let normalize = |v: Point| {
            // 00430a24 spills each edge component but multiplies live Z
            // by the stored copy. Axis cross products are already floats.
            let [x, y, z] = v.map(stored);
            let length = (v[2] * z + y * y + x * x).sqrt();
            (length >= 0.5).then(|| [x, y, z].map(|c| stored(c * length.recip())))
        };
        for i in 6..self.sides.len() {
            let Some(k) = self.sides[i].source else {
                continue;
            };
            let points = &sides[k].winding;
            for (j, &a) in points.iter().enumerate() {
                let Some(edge) = normalize(sub(a, points[(j + 1) % points.len()])) else {
                    continue;
                };
                if edge.iter().any(|x| 1. - x.abs() < NORMAL_EPSILON) {
                    continue;
                }
                for axis in 0..3 {
                    for sign in [-1., 1.] {
                        let mut dir = [0.; 3];
                        dir[axis] = sign;
                        let Some(normal) = normalize(cross(edge, dir)) else {
                            continue;
                        };
                        let mut candidate = Plane {
                            normal,
                            distance: stored(dot(normal, a)),
                        };
                        if self
                            .sides
                            .iter()
                            .any(|s| candidate.matches(table.stored_plane(s.plane_index as usize)))
                            || sides
                                .iter()
                                .flat_map(|s| &s.winding)
                                .any(|&p| candidate.signed(p) > 0.1)
                        {
                            continue;
                        }
                        if self.sides.len() >= 255 {
                            return Err("brush exceeds 255 sides with edge bevels".into());
                        }
                        if let Some(k) = normal.iter().position(|x| 1. - x.abs() < NORMAL_EPSILON) {
                            candidate.normal = [0.; 3];
                            candidate.normal[k] = normal[k].signum();
                        }
                        candidate.distance = snap(candidate.distance);
                        let (plane_index, plane) = table.intern(candidate)?;
                        self.sides.push(Side {
                            plane_index,
                            plane,
                            source: None,
                            winding: vec![],
                        });
                    }
                }
            }
        }
        Ok(())
    }
}
