//! PRT1 and SPRT1 directed portal flow and SVisibility encoding.
use crate::brush::{Plane, Point, cross, dot, sub, unit};
use std::array::from_fn;
mod merge;
mod order;
mod passage;

const EPS: f64 = 0.1;
const LIMIT: usize = 4 * 1024 * 1024;
const MAX_CLUSTERS: usize = 32768;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VisOptions {
    pub fast: bool,
    pub no_sort: bool,
    pub merge: bool,
    pub no_passage: bool,
    pub workers: crate::Workers,
}

#[derive(Clone, Default)]
struct Bits(Vec<u64>);
impl Bits {
    fn new(n: usize) -> Self {
        Self(vec![0; n.div_ceil(64)])
    }
    fn has(&self, i: usize) -> bool {
        self.0[i / 64] & (1 << (i % 64)) != 0
    }
    fn set(&mut self, i: usize) {
        self.0[i / 64] |= 1 << (i % 64);
    }
    fn union(&mut self, other: &Self) {
        for (x, y) in self.0.iter_mut().zip(&other.0) {
            *x |= y;
        }
    }
    fn members(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().enumerate().flat_map(|(i, &word)| {
            let mut bits = word;
            std::iter::from_fn(move || {
                if bits == 0 {
                    return None;
                }
                let bit = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                Some(i * 64 + bit)
            })
        })
    }
}

fn reverse(p: Plane) -> Plane {
    Plane {
        normal: p.normal.map(|v| -v),
        distance: -p.distance,
    }
}

struct Portal {
    to: usize,
    hint: bool,
    plane: Plane,
    winding: Vec<Point>,
    center: Point,
    radius: f64,
}

struct Graph {
    extended: bool,
    active_slots: Vec<bool>,
    outgoing: Vec<Vec<usize>>,
    portals: Vec<Portal>,
    roots: Vec<usize>,
}

fn stored(x: f64) -> f64 {
    f64::from(x as f32)
}

fn sphere(points: &[Point], extended: bool) -> (Point, f64) {
    // 0043b580 accumulates in registers, then stores the sum and the mean.
    let center = from_fn(|k| {
        let sum = points.iter().map(|p| p[k]).sum::<f64>();
        if extended {
            stored(stored(sum) / points.len() as f64)
        } else {
            sum / points.len() as f64
        }
    });
    let radius = points
        .iter()
        .map(|&p| {
            let v = sub(p, center);
            dot(v, v)
        })
        .fold(0., f64::max)
        .sqrt();
    (center, if extended { stored(radius) } else { radius })
}

struct Tokens<'a>(&'a str);
impl<'a> Tokens<'a> {
    fn take(&mut self) -> Result<&'a str, String> {
        let s = self.0.trim_ascii_start();
        if s.is_empty() {
            return Err("truncated portal file".into());
        }
        let n = if s.starts_with(['(', ')']) {
            1
        } else {
            s.find(|c: char| c.is_ascii_whitespace() || matches!(c, '(' | ')'))
                .unwrap_or(s.len())
        };
        self.0 = &s[n..];
        Ok(&s[..n])
    }
    fn expect(&mut self, s: &str) -> Result<(), String> {
        if self.take()? != s {
            return Err(format!("expected {s} in portal file"));
        }
        Ok(())
    }
    fn number(&mut self) -> Result<usize, String> {
        self.take()?
            .parse()
            .map_err(|_| "invalid portal count or index".into())
    }
    fn winding(&mut self, len: usize) -> Result<Vec<Point>, String> {
        if !(3..=128).contains(&len) {
            return Err("invalid winding size".into());
        }
        let mut points = vec![[0.; 3]; len];
        for point in &mut points {
            self.expect("(")?;
            for v in point {
                let value = self
                    .take()?
                    .parse::<f32>()
                    .map_err(|_| "invalid portal coordinate")?;
                if !value.is_finite() || value.abs() > 1_000_000. {
                    return Err("invalid portal coordinate".into());
                }
                *v = f64::from(value);
            }
            self.expect(")")?;
        }
        Ok(points)
    }
}

impl Graph {
    fn parse(text: &str, merge: bool) -> Result<Self, String> {
        let mut input = Tokens(text);
        let extended = match input.take()? {
            "PRT1" => false,
            "SPRT1" => true,
            _ => return Err("expected PRT1 or SPRT1 in portal file".into()),
        };
        if merge && !extended {
            return Err("-merge requires a v51 SPRT1 portal file".into());
        }
        let count = input.number()?;
        let n = input.number()?;
        let faces = if extended { input.number()? } else { 0 };
        if !(1..=MAX_CLUSTERS).contains(&count) || n > 16384 || faces > 0x20000 {
            return Err("invalid cluster or portal count".into());
        }
        let mut outgoing = vec![Vec::new(); count];
        let mut portals = Vec::with_capacity(n * 2);
        for i in 0..n {
            let len = input.number()?;
            let a = input.number()?;
            let b = input.number()?;
            if a >= count || b >= count || a == b {
                return Err(format!("invalid portal {i}"));
            }
            // 00434210 writes a boolean hint. 0043cf30 only invokes the
            // hint-aware leaf and portal merge passes with -merge.
            let hint = if extended {
                let bit = input.number()?;
                if bit > 1 {
                    return Err(format!("invalid SPRT1 hint on portal {i}"));
                }
                if len > 31 {
                    return Err(format!("SPRT1 portal {i} exceeds 31 vertices"));
                }
                bit != 0
            } else {
                false
            };
            let points = input.winding(len)?;
            // PRT1 windings face the first cluster. Flow points toward the destination.
            let plane = portal_plane(&points, extended)
                .ok_or_else(|| format!("degenerate or nonplanar portal {i}"))?;
            let (center, radius) = sphere(&points, extended);
            let reversed = points.iter().rev().copied().collect();
            for (from, to, plane, winding) in
                [(a, b, plane, points), (b, a, reverse(plane), reversed)]
            {
                if outgoing[from].len() >= 128 {
                    return Err(format!("cluster {from} exceeds 128 portals"));
                }
                outgoing[from].push(portals.len());
                portals.push(Portal {
                    to,
                    hint,
                    plane,
                    winding,
                    center,
                    radius,
                });
            }
        }
        // SPRT1 appends single-cluster boundary faces. They do not form
        // graph edges. Validate the complete tail before accepting the file.
        let mut boundaries = if merge {
            (0..count).map(|_| Vec::new()).collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        for i in 0..faces {
            let len = input.number()?;
            let cluster = input.number()?;
            if cluster >= count {
                return Err(format!("invalid cluster on SPRT1 face {i}"));
            }
            let points = input.winding(len)?;
            if merge {
                if boundaries[cluster].len() >= 128 {
                    return Err(format!("cluster {cluster} exceeds 128 SPRT1 faces"));
                }
                boundaries[cluster].push(merge::Boundary::new(points)?);
            }
        }
        if !input.0.trim_ascii().is_empty() {
            return Err("trailing portal data".into());
        }
        let mut graph = Self {
            extended,
            active_slots: vec![true; portals.len()],
            outgoing,
            portals,
            roots: (0..count).collect(),
        };
        if merge {
            graph.merge(boundaries)?;
        }
        Ok(graph)
    }

    // Test facing lazily as the flood reaches each portal.
    fn reachable(&self, source: &Portal) -> Bits {
        let mut result = Bits::new(self.portals.len());
        let mut seen = Bits::new(self.outgoing.len());
        let mut stack = vec![source.to];
        seen.set(source.to);
        while let Some(cluster) = stack.pop() {
            for &id in &self.outgoing[cluster] {
                let p = &self.portals[id];
                if p.winding.iter().any(|&v| source.plane.signed(v) > EPS)
                    && source.winding.iter().any(|&v| p.plane.signed(v) < -EPS)
                {
                    result.set(id);
                    if !seen.has(p.to) {
                        seen.set(p.to);
                        stack.push(p.to);
                    }
                }
            }
        }
        result
    }

    fn flow(
        &self,
        id: usize,
        rows: &[Bits],
        passages: Option<&[Vec<Bits>]>,
    ) -> Result<Bits, String> {
        #[derive(Default)]
        struct Frame {
            incoming: usize,
            next: usize,
            source: Vec<Point>,
            pass: Vec<Point>,
            possible: Bits,
            separators: [Separators; 2],
        }
        let base = &self.portals[id];
        let mut stack = vec![Frame {
            incoming: id,
            next: 0,
            source: base.winding.clone(),
            pass: Vec::new(),
            possible: rows[id].clone(),
            separators: Default::default(),
        }];
        // Reuse the rejected candidate or the last completed child. The
        // parent stays intact until all its outgoing portals have been tried.
        let mut depth = 1;
        let mut scratch = Vec::new();
        let mut temporary = Separators::default();
        let mut visible = Bits::new(self.portals.len());
        while depth > 0 {
            if stack.len() == depth {
                stack.push(Frame::default());
            }
            let (parents, children) = stack.split_at_mut(depth);
            let frame = &mut parents[depth - 1];
            let candidate = &mut children[0];
            let cluster = self.portals[frame.incoming].to;
            let slot = frame.next;
            let Some(&next) = self.outgoing[cluster].get(slot) else {
                depth -= 1;
                continue;
            };
            frame.next += 1;
            if !frame.possible.has(next) {
                continue;
            }
            let p = &self.portals[next];
            let d = base.plane.signed(p.center);
            let back = p.plane.signed(base.center);
            // 0043a270 uses the source sphere for the reverse test.
            // Direct flow (00439970) uses the destination radius twice.
            let source_radius = if passages.is_some() {
                base.radius
            } else {
                p.radius
            };
            if d < -p.radius || back > source_radius {
                continue;
            }
            // Avoid writing a whole portal bitset until clipping succeeds.
            let mask = passages.map(|table| &table[frame.incoming][slot]);
            let possible = frame
                .possible
                .0
                .iter()
                .zip(&rows[next].0)
                .enumerate()
                .map(|(i, (a, b))| a & b & mask.map_or(u64::MAX, |m| m.0[i]));
            let more = possible
                .clone()
                .zip(&visible.0)
                .any(|(word, done)| word & !done != 0);
            if !more && visible.has(next) {
                continue;
            }
            let pass = &mut candidate.pass;
            pass.clone_from(&p.winding);
            let limit = if self.extended { 32 } else { 12 };
            if d <= p.radius {
                clip_limited(pass, base.plane, &mut scratch, limit)?;
            }
            if pass.is_empty() {
                continue;
            }
            let source = &mut candidate.source;
            source.clone_from(&frame.source);
            if back >= -source_radius {
                clip_limited(source, reverse(p.plane), &mut scratch, limit)?;
            }
            if source.is_empty() {
                continue;
            }
            if !frame.pass.is_empty() {
                // Both v51 flows (00439cff, 0043a624) use the parent
                // window. The newly clipped source is for descendants.
                if self.extended {
                    for (side, cache) in frame.separators.iter_mut().enumerate() {
                        cache.clip_v51(
                            &frame.source,
                            &frame.pass,
                            pass,
                            &mut scratch,
                            side,
                            (p.center, p.radius),
                        )?;
                        if pass.is_empty() {
                            break;
                        }
                    }
                } else if back < -source_radius || *source == frame.source {
                    frame.separators[0].clip(&frame.source, &frame.pass, pass, &mut scratch)?;
                } else {
                    // v50 uses the newly clipped source immediately.
                    temporary.reset();
                    temporary.clip(source, &frame.pass, pass, &mut scratch)?;
                }
                if pass.is_empty() {
                    continue;
                }
            }
            visible.set(next);
            if more {
                candidate.incoming = next;
                candidate.next = 0;
                for cache in &mut candidate.separators {
                    cache.reset();
                }
                candidate.possible.0.clear();
                candidate.possible.0.extend(possible);
                depth += 1;
            }
        }
        Ok(visible)
    }

    fn visibility(
        &self,
        VisOptions {
            fast,
            no_sort,
            workers,
            merge,
            no_passage,
        }: VisOptions,
    ) -> Result<Vec<Bits>, String> {
        let mut rows = Vec::with_capacity(self.portals.len());
        workers.ordered(
            self.portals.len(),
            |i| Ok(self.reachable(&self.portals[i])),
            |_, row| {
                rows.push(row);
                Ok(())
            },
        )?;
        if !fast {
            let passages = if self.extended && !no_passage {
                Some(self.passages(&rows, workers)?)
            } else {
                None
            };
            let mut order: Vec<_> = (0..rows.len()).collect();
            if self.extended && !no_sort {
                order = order::v51(&self.active_slots, &rows);
            } else if !no_sort {
                order
                    .sort_by_cached_key(|&i| rows[i].0.iter().map(|w| w.count_ones()).sum::<u32>());
            }
            // Completed rows replace coarse candidates for subsequent flows.
            for id in order {
                rows[id] = self.flow(id, &rows, passages.as_deref())?;
            }
        }
        let mut pvs = Vec::new();
        workers.ordered(
            self.outgoing.len(),
            |cluster| {
                let cluster = self.roots[cluster];
                let out = &self.outgoing[cluster];
                let mut bits = Bits::new(self.outgoing.len());
                bits.set(cluster);
                let mut portals = Bits::new(self.portals.len());
                for &id in out {
                    portals.union(&rows[id]);
                    portals.set(id);
                }
                for id in portals.members() {
                    bits.set(self.portals[id].to);
                }
                if merge {
                    for (id, &root) in self.roots.iter().enumerate() {
                        if bits.has(root) {
                            bits.set(id);
                        }
                    }
                }
                Ok(bits)
            },
            |_, bits| {
                pvs.push(bits);
                Ok(())
            },
        )?;
        Ok(pvs)
    }
}

fn portal_plane(points: &[Point], extended: bool) -> Option<Plane> {
    let triangle = |edge: &[Point]| cross(sub(edge[0], points[0]), sub(edge[1], points[0]));
    let checked = |area| {
        let mut normal = unit(area).ok()?;
        if extended {
            normal = normal.map(stored);
        }
        let distance = dot(normal, points[0]);
        let plane = Plane {
            normal,
            distance: if extended { stored(distance) } else { distance },
        };
        points
            .iter()
            .all(|&p| plane.signed(p).abs() <= EPS)
            .then_some(plane)
    };
    // Keep the original three-point convention when it works. Rounded
    // intersections can leave an extremely short first edge (Summoning).
    // Retry with the largest triangle, retaining the same planarity bound.
    let first = if extended {
        // 0043b140 measures both edges from vertex 1, spilling x/y
        // of the first edge and the cross product before normalization.
        let [x, y, z] = sub(points[0], points[1]);
        let [x, y, z] = cross(sub(points[2], points[1]), [stored(x), stored(y), z]);
        [stored(x), stored(y), z]
    } else {
        triangle(&points[1..3])
    };
    checked(first).or_else(|| {
        let area = points[1..]
            .windows(2)
            .map(triangle)
            .max_by(|&a, &b| dot(a, a).total_cmp(&dot(b, b)))?;
        checked(area)
    })
}

// Keep the front half. The original falls back to the input if splitting
// would overflow its scratch winding (12 points in v50, 32 in v51).
fn clip_limited(
    points: &mut Vec<Point>,
    plane: Plane,
    scratch: &mut Vec<Point>,
    limit: usize,
) -> Result<(), String> {
    if points.iter().all(|&p| plane.signed(p) >= -EPS) {
        return Ok(());
    }
    // A real split swaps the input winding into scratch. All-front was
    // handled above and an all-back clip simply clears the input.
    if limit == 32 {
        // 004391e0 and 0043a7f0 classify before storing distances.
        // The intersection fraction stays in an x87 register.
        scratch.clear();
        let mut a = points[0];
        let mut da = plane.signed(a);
        let mut front = false;
        for &b in points[1..].iter().chain(&points[..1]) {
            if scratch.len() == limit {
                return Ok(());
            }
            let db = plane.signed(b);
            front |= da > EPS;
            if da >= -EPS {
                scratch.push(a);
            }
            if (da > EPS && db < -EPS) || (da < -EPS && db > EPS) {
                if scratch.len() == limit {
                    return Ok(());
                }
                let t = stored(da) / (stored(da) - stored(db));
                scratch.push(from_fn(|k| {
                    if plane.normal[k].abs() == 1. {
                        plane.normal[k] * plane.distance
                    } else {
                        stored(a[k] + t * (b[k] - a[k]))
                    }
                }));
            }
            a = b;
            da = db;
        }
        if !front {
            scratch.clear();
        }
        std::mem::swap(points, scratch);
    } else {
        reverse(plane).clip(points, scratch, EPS)?;
    }
    if points.len() > limit {
        std::mem::swap(points, scratch);
    }
    Ok(())
}

// Compute planes lazily. v50 resumes at the next edge after early rejection.
#[derive(Default)]
struct Separators {
    planes: Vec<Plane>,
    edge: usize,
    vertex: usize,
}

impl Separators {
    // v51 keeps separate counts for each direction. Once nonzero, even
    // a prefix left by early rejection is reused as the whole list.
    fn clip_v51(
        &mut self,
        source: &[Point],
        pass: &[Point],
        target: &mut Vec<Point>,
        scratch: &mut Vec<Point>,
        side: usize,
        (center, radius): (Point, f64),
    ) -> Result<(), String> {
        if self.edge == 0 && self.vertex == 0 {
            let end = if side == 0 {
                source.len()
            } else {
                self.edge = source.len();
                source.len() + pass.len()
            };
            while let Some(plane) = self.next_until::<true, false>(source, pass, end)? {
                self.planes.push(plane);
                let d = plane.signed(center);
                if d < -radius {
                    target.clear();
                } else if d <= radius {
                    clip_limited(target, plane, scratch, 32)?;
                }
                if target.is_empty() {
                    break;
                }
            }
        } else {
            for &plane in &self.planes {
                clip_limited(target, plane, scratch, 32)?;
                if target.is_empty() {
                    break;
                }
            }
        }
        Ok(())
    }

    fn reset(&mut self) {
        self.planes.clear();
        self.edge = 0;
        self.vertex = 0;
    }

    fn clip(
        &mut self,
        source: &[Point],
        pass: &[Point],
        target: &mut Vec<Point>,
        scratch: &mut Vec<Point>,
    ) -> Result<(), String> {
        for &plane in &self.planes {
            clip_limited(target, plane, scratch, 12)?;
            if target.is_empty() {
                return Ok(());
            }
        }
        while let Some(plane) =
            self.next_until::<false, false>(source, pass, source.len() + pass.len())?
        {
            self.planes.push(plane);
            clip_limited(target, plane, scratch, 12)?;
            if target.is_empty() {
                break;
            }
        }
        Ok(())
    }

    fn next_until<const V51: bool, const PASSAGE: bool>(
        &mut self,
        source: &[Point],
        pass: &[Point],
        end: usize,
    ) -> Result<Option<Plane>, String> {
        while self.edge < end {
            let flip = self.edge >= source.len();
            let (source, pass, i) = if flip {
                (pass, source, self.edge - source.len())
            } else {
                (source, pass, self.edge)
            };
            self.edge += 1;
            let a = source[i];
            let store = |x: f64| if V51 { f64::from(x as f32) } else { x };
            let edge = sub(source[(i + 1) % source.len()], a).map(store);
            for (j, &b) in pass
                .iter()
                .enumerate()
                .skip(std::mem::take(&mut self.vertex))
            {
                let mut v = cross(edge, sub(b, a));
                // 004395a0 spills the first two components before normalization.
                v[0] = store(v[0]);
                v[1] = store(v[1]);
                // Recursive clipping multiplies the live Z by its stored
                // copy (0043965f); passage construction squares live Z.
                let z = if V51 && !PASSAGE { stored(v[2]) } else { v[2] };
                let length2 = if V51 {
                    v[2] * z + v[1] * v[1] + v[0] * v[0]
                } else {
                    dot(v, v)
                };
                if length2 < EPS {
                    continue;
                }
                let normal = if V51 {
                    v[2] = z;
                    let scale = length2.sqrt().recip();
                    v.map(|c| stored(c * scale))
                } else {
                    unit(v)?
                };
                let mut plane = Plane {
                    normal,
                    distance: store(dot(normal, b)),
                };
                let Some(d) = source
                    .iter()
                    .enumerate()
                    .filter(|&(k, _)| !V51 || (k != i && k != (i + 1) % source.len()))
                    .map(|(_, &p)| plane.signed(p))
                    .find(|x| x.abs() > EPS)
                else {
                    continue;
                };
                if d > 0. {
                    plane = reverse(plane);
                }
                let others = pass.iter().enumerate().filter(|&(k, _)| !V51 || k != j);
                if others.clone().any(|(_, &p)| plane.signed(p) < -EPS)
                    || !others.clone().any(|(_, &p)| plane.signed(p) > EPS)
                {
                    continue;
                }
                let plane = if flip { reverse(plane) } else { plane };
                // 00439915 continues with the next pass vertex on this
                // edge. CreatePassages stops at the first valid plane.
                if V51 && !PASSAGE && j + 1 < pass.len() {
                    self.edge -= 1;
                    self.vertex = j + 1;
                }
                return Ok(Some(plane));
            }
        }
        Ok(None)
    }
}

fn compress_row(out: &mut Vec<u8>, bits: &Bits, count: usize) {
    let mut zeros = 0u8;
    for b in bits
        .0
        .iter()
        .flat_map(|w| w.to_le_bytes())
        .take(count.div_ceil(8))
    {
        if b == 0 && zeros < 255 {
            zeros += 1;
            continue;
        }
        if zeros != 0 {
            out.extend([0, zeros]);
            zeros = 0;
        }
        if b == 0 {
            zeros = 1;
        } else {
            out.push(b);
        }
    }
    if zeros != 0 {
        out.extend([0, zeros]);
    }
}

fn encode(pvs: &[Bits], workers: crate::Workers) -> Result<Vec<u8>, String> {
    let n = pvs.len();
    let mut out = (n as u32).to_le_bytes().to_vec();
    out.resize(4 + 8 * n, 0);
    let mut append = |pos: usize, row: &Bits| {
        let offset = out.len() as u32;
        out[pos..pos + 4].copy_from_slice(&offset.to_le_bytes());
        compress_row(&mut out, row, n);
        if out.len() > LIMIT {
            return Err("SVisibility exceeds 4 MiB".to_owned());
        }
        Ok(())
    };
    for (i, row) in pvs.iter().enumerate() {
        append(4 + 8 * i, row)?;
    }
    workers.ordered(
        n,
        |i| {
            let mut phs = Bits::new(n);
            for j in pvs[i].members() {
                phs.union(&pvs[j]);
            }
            Ok(phs)
        },
        |i, phs| append(8 + 8 * i, &phs),
    )?;
    Ok(out)
}

pub fn compile(text: &str, clusters: usize, fast: bool, no_sort: bool) -> Result<Vec<u8>, String> {
    compile_with_options(
        text,
        clusters,
        VisOptions {
            fast,
            no_sort,
            ..Default::default()
        },
    )
}

pub fn compile_with_options(
    text: &str,
    clusters: usize,
    options: VisOptions,
) -> Result<Vec<u8>, String> {
    let graph = Graph::parse(text, options.merge)?;
    if graph.outgoing.len() != clusters {
        return Err("portal and BSP cluster counts differ".into());
    }
    encode(&graph.visibility(options)?, options.workers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spck::{ResourceArchive, word};
    use std::{fs, path::Path};

    #[test]
    fn sibling_separators_resume_after_early_rejection() {
        let square = |x: f64, y: f64| {
            [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]].map(|[a, b]| [x, y + a, b])
        };
        let source = square(0., 0.);
        let pass = square(4., 0.);
        let mut cache = Separators::default();
        let mut scratch = Vec::new();
        let mut rejected = square(8., 0.).map(|[x, y, z]| [x, y, z - 12.]).to_vec();
        cache
            .clip(&source, &pass, &mut rejected, &mut scratch)
            .unwrap();
        assert!(rejected.is_empty());
        assert!(cache.edge > 0 && cache.edge < 8);
        for offset in [0., 3., -3., 12.] {
            let mut actual = square(8., offset).to_vec();
            let mut expected = actual.clone();
            Separators::default()
                .clip(&source, &pass, &mut expected, &mut scratch)
                .unwrap();
            cache
                .clip(&source, &pass, &mut actual, &mut scratch)
                .unwrap();
            assert_eq!(actual, expected);
        }
        assert_eq!(cache.edge, 8);
        cache.reset();
        assert!(cache.planes.is_empty());
        assert_eq!(cache.edge, 0);

        let mut low = square(8., 0.).map(|[x, y, z]| [x, y, z - 12.]).to_vec();
        cache
            .clip_v51(
                &source,
                &pass,
                &mut low,
                &mut scratch,
                0,
                ([8., 0., -12.], 2.),
            )
            .unwrap();
        assert!(low.is_empty());
        let prefix = cache.planes.len();
        // Two parallel edges each supply two valid pass vertices;
        // the first plane from the third edge rejects the low target.
        assert_eq!(prefix, 5);
        let mut middle = square(8., 0.).to_vec();
        cache
            .clip_v51(
                &source,
                &pass,
                &mut middle,
                &mut scratch,
                0,
                ([8., 0., 0.], 2.),
            )
            .unwrap();
        assert!(!middle.is_empty());
        assert_eq!(cache.planes.len(), prefix);
    }

    #[test]
    fn v51_clip_keeps_the_fraction_in_register_precision() {
        let mut points = vec![[-1., -1., 0.], [2., 2., 0.], [2., 2., 1.], [-1., -1., 1.]];
        let plane = Plane {
            normal: [1., 0., 0.],
            distance: 0.,
        };
        clip_limited(&mut points, plane, &mut vec![], 32).unwrap();
        // Storing 1/3 as f32 before interpolation leaves a nonzero Y.
        assert_eq!(points[0], [0., 0., 0.]);
        assert_eq!(points[3], [0., 0., 1.]);
    }

    #[test]
    fn oversized_split_restores_the_original_winding() {
        let mut points = (0..12)
            .map(|i| {
                let angle = std::f64::consts::TAU * i as f64 / 12.;
                [10. * angle.cos(), 10. * angle.sin(), 0.]
            })
            .collect::<Vec<_>>();
        let original = points.clone();
        let mut scratch = vec![[42.; 3]; 5];
        let mut plane = Plane {
            normal: [1., 0., 0.],
            distance: -9.,
        };
        clip_limited(&mut points, plane, &mut scratch, 12).unwrap();
        assert_eq!(points, original);
        assert_eq!(scratch.len(), 13);
        clip_limited(&mut points, plane, &mut scratch, 32).unwrap();
        assert_eq!(points.len(), 13);
        points = original;
        plane.distance = 0.;
        clip_limited(&mut points, plane, &mut scratch, 12).unwrap();
        assert_eq!(points.len(), 7);
        plane.distance = 11.;
        clip_limited(&mut points, plane, &mut scratch, 12).unwrap();
        assert!(points.is_empty());
    }

    #[test]
    fn zero_runs_and_partial_bytes() {
        let mut bits = Bits::new(2050);
        bits.set(2049);
        let mut out = Vec::new();
        compress_row(&mut out, &bits, 2050);
        assert_eq!(out, [0, 255, 0, 1, 2]);
    }

    #[test]
    #[ignore = "requires SHINE_TEST_DATA_DIRECTORY with loose SLVs"]
    fn shipped_visibility_from_decoded_pvs() {
        let root = std::env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap();
        let (mut files, mut rows) = (0, 0);
        for item in fs::read_dir(Path::new(&root).join("Maps")).unwrap() {
            let path = item.unwrap().path();
            if !path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("slv"))
            {
                continue;
            }
            let bytes = fs::read(&path).unwrap();
            let archive = ResourceArchive::parse(&bytes).unwrap();
            let Some(data) = archive.read(b"SVisibility", LIMIT).unwrap() else {
                continue;
            };
            let n = word(&data, 0) as usize;
            assert!((1..=MAX_CLUSTERS).contains(&n));
            let mut pvs = Vec::new();
            for i in 0..n {
                let mut pos = word(&data, 4 + i * 8) as usize;
                let mut bits = Bits::new(n);
                let mut k = 0;
                while k < n.div_ceil(8) {
                    let value = data[pos];
                    pos += 1;
                    if value == 0 {
                        assert_ne!(data[pos], 0);
                        k += data[pos] as usize;
                        pos += 1;
                    } else {
                        bits.0[k / 8] |= u64::from(value) << ((k % 8) * 8);
                        k += 1;
                    }
                }
                assert!(bits.has(i));
                pvs.push(bits);
            }
            for n in [1, 4] {
                assert!(
                    encode(&pvs, crate::Workers::new(n).unwrap()).unwrap() == data,
                    "{}",
                    path.display()
                );
            }
            files += 1;
            rows += n;
        }
        assert!(files > 0);
        println!("reproduced {files} SVisibility entries with {rows} PVS/PHS pairs");
    }
}
