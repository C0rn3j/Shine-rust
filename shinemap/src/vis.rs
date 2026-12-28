//! PRT1 and SPRT1 directed portal flow and SVisibility encoding.
use crate::brush::{Plane, Point, cross, dot, sub, unit};
use std::{array::from_fn, sync::OnceLock};
mod checkpoint;
mod merge;
mod order;
mod passage;
mod schedule;
mod windows;
use passage::Mask;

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
    // Direct flow often scans a long run of empty intersections before
    // rejecting a previously seen opening. Reduce eight words per branch
    // so the compiler can vectorize the intersection and exclusion.
    fn adds_visibility(&self, possible: &[u64], visible: &Bits, start: usize) -> bool {
        let (a, ar) = possible[start..].as_chunks::<8>();
        let (b, br) = self.0[start..].as_chunks::<8>();
        let (c, cr) = visible.0[start..].as_chunks::<8>();
        a.iter().zip(b).zip(c).any(|((a, b), c)| {
            let mut more = 0;
            for i in 0..8 {
                more |= a[i] & b[i] & !c[i];
            }
            more != 0
        }) || ar.iter().zip(br).zip(cr).any(|((a, b), c)| a & b & !c != 0)
    }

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

// Coarse floods repeatedly visit the same outgoing edges. For axial
// planes both facing tests reduce to extrema of the original f32 vertices.
// Keep these in cluster order, without chasing the polygon allocations.
struct Opening {
    extent: [f32; 6],
    distance: f32,
    axis: u8,
    id: u16,
    to: u16,
}

impl Opening {
    fn new(id: usize, p: &Portal) -> Self {
        // The parser caps both directed portal and cluster counts at 32768.
        // Merges retain existing indices and select existing f32 vertices.
        let mut extent = [f32::NEG_INFINITY; 6];
        for &point in &p.winding {
            for k in 0..3 {
                extent[2 * k] = extent[2 * k].max(point[k] as f32);
                extent[2 * k + 1] = extent[2 * k + 1].max(-point[k] as f32);
            }
        }
        let n = p.plane.normal;
        let axis = (0..3)
            .find(|&k| n[k].abs() == 1. && n[(k + 1) % 3] == 0. && n[(k + 2) % 3] == 0.)
            .map_or(6, |k| 2 * k + usize::from(n[k] < 0.));
        Self {
            extent,
            distance: p.plane.distance as f32,
            axis: axis as u8,
            id: id as u16,
            to: p.to as u16,
        }
    }
}

// Each flow sees precisely the rows that would have been complete at
// this point in the original sequential order. Earlier flows cannot
// depend on later ones, even when a worker finishes out of order.
struct FlowRows<'a> {
    coarse: &'a [Bits],
    rank: Vec<usize>,
    exact: Vec<OnceLock<Result<Bits, String>>>,
}

impl FlowRows<'_> {
    fn get(&self, id: usize, next: usize) -> Result<Option<&Bits>, String> {
        if self.rank[next] < self.rank[id] {
            self.exact[next]
                .get()
                .map(|r| r.as_ref().map_err(Clone::clone))
                .transpose()
        } else {
            Ok(Some(&self.coarse[next]))
        }
    }
}

#[derive(Default)]
struct Frame {
    window: usize,
    generation: usize,
    incoming: usize,
    next: usize,
    first_unseen: usize,
    source: Vec<Point>,
    pass: Vec<Point>,
    possible: Bits,
    separators: [Separators; 2],
}

struct Flow {
    generation: usize,
    stack: Vec<Frame>,
    depth: usize,
    visible: Bits,
    clipped: bool,
}

fn stored(x: f64) -> f64 {
    f64::from(x as f32)
}

fn sphere(points: &[Point]) -> (Point, f64) {
    // 00436890 / 0043b580 accumulate in registers, then store the sum and mean.
    let center = from_fn(|k| {
        let sum = points.iter().map(|p| p[k]).sum::<f64>();
        stored(stored(sum) / points.len() as f64)
    });
    let radius = points
        .iter()
        .map(|&p| {
            let v = sub(p, center);
            dot(v, v)
        })
        .fold(0., f64::max)
        .sqrt();
    (center, stored(radius))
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
            let plane = portal_plane(&points, true)
                .ok_or_else(|| format!("degenerate or nonplanar portal {i}"))?;
            let (center, radius) = sphere(&points);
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

    // Independent polygon scan for differential tests.
    #[cfg(test)]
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

    fn openings(&self) -> Vec<Vec<Opening>> {
        self.outgoing
            .iter()
            .map(|list| {
                list.iter()
                    .map(|&i| Opening::new(i, &self.portals[i]))
                    .collect()
            })
            .collect()
    }

    fn flood_openings(&self, id: usize, edges: &[Vec<Opening>]) -> Bits {
        let source = &self.portals[id];
        let base = Opening::new(id, source);
        let mut result = Bits::new(self.portals.len());
        let mut seen = Bits::new(self.outgoing.len());
        let mut stack = vec![source.to];
        seen.set(source.to);
        while let Some(cluster) = stack.pop() {
            for edge in &edges[cluster] {
                let i = usize::from(edge.id);
                let visible = if base.axis < 6 && edge.axis < 6 {
                    // Opposite directions share an axis pair. Compare in
                    // f64 to preserve strict tests at the 0.1 threshold.
                    f64::from(edge.extent[usize::from(base.axis)]) - source.plane.distance > EPS
                        && f64::from(base.extent[usize::from(edge.axis ^ 1)])
                            + f64::from(edge.distance)
                            > EPS
                } else {
                    let p = &self.portals[i];
                    p.winding.iter().any(|&v| source.plane.signed(v) > EPS)
                        && source.winding.iter().any(|&v| p.plane.signed(v) < -EPS)
                };
                if visible {
                    result.set(i);
                    let to = usize::from(edge.to);
                    if !seen.has(to) {
                        seen.set(to);
                        stack.push(to);
                    }
                }
            }
        }
        result
    }

    fn start_flow(&self, id: usize, rows: &FlowRows<'_>) -> Flow {
        Flow {
            generation: usize::from(self.extended),
            stack: vec![Frame {
                incoming: id,
                source: self.portals[id].winding.clone(),
                possible: rows.coarse[id].clone(),
                ..Frame::default()
            }],
            depth: 1,
            visible: Bits::new(self.portals.len()),
            clipped: false,
        }
    }

    fn flow(
        &self,
        id: usize,
        rows: &FlowRows<'_>,
        passages: Option<&[Vec<Mask>]>,
        flow: &mut Flow,
    ) -> Result<Option<usize>, String> {
        let base = &self.portals[id];
        let stack = &mut flow.stack;
        // Reuse the rejected candidate or the last completed child. The
        // parent stays intact until all its outgoing portals have been tried.
        let mut depth = flow.depth;
        let mut scratch = Vec::new();
        let mut temporary = Separators::default();
        // Scope the cache to this execution slice so paused jobs don't
        // retain it. v51's directional separator prefixes depend on which
        // siblings were tried, so only v50 can use the subset rule.
        let merged_direct = passages.is_none() && self.active_slots.len() > self.portals.len();
        let mut windows = windows::Windows::new(merged_direct);
        let visible = &mut flow.visible;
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
                if depth > 1 && frame.generation == flow.generation {
                    windows.finish(frame);
                }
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
            // Visibility only grows. Once a whole word of this frame's
            // candidates is visible, no descendant can add bits there.
            // Keep the actual bits: paths can cross already seen openings.
            let words = &frame.possible.0;
            while frame.first_unseen < words.len()
                && words[frame.first_unseen] & !visible.0[frame.first_unseen] == 0
            {
                frame.first_unseen += 1;
            }
            if frame.first_unseen == words.len() {
                depth -= 1;
                continue;
            }
            let mask = passages.map(|table| &table[frame.incoming][slot]);
            let more = |row: &Bits| {
                let unseen = |i: usize| words[i] & row.0[i] & !visible.0[i];
                let range = frame.first_unseen..words.len();
                match mask {
                    None => row.adds_visibility(words, visible, frame.first_unseen),
                    Some(Mask::Dense(bits)) => {
                        range.into_iter().any(|i| unseen(i) & bits.0[i] != 0)
                    }
                    Some(Mask::Sparse(entries)) => entries
                        .iter()
                        .any(|&(i, bits)| unseen(usize::from(i)) & bits != 0),
                }
            };
            // A new opening needs clipping regardless of its descendants.
            // Defer waiting for its exact row until the window survives.
            let seen = visible.has(next);
            if seen {
                let Some(row) = rows.get(id, next)? else {
                    frame.next = slot;
                    flow.depth = depth;
                    return Ok(Some(next));
                };
                if !more(row) {
                    continue;
                }
            }
            if !std::mem::take(&mut flow.clipped) {
                let pass = &mut candidate.pass;
                pass.clone_from(&p.winding);
                let limit = if self.extended { 32 } else { 12 };
                if d <= p.radius {
                    clip_limited(pass, base.plane, &mut scratch, limit);
                }
                if pass.is_empty() {
                    continue;
                }
                let source = &mut candidate.source;
                source.clone_from(&frame.source);
                if back >= -source_radius {
                    clip_limited(source, reverse(p.plane), &mut scratch, limit);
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
                        frame.separators[0].clip(&frame.source, &frame.pass, pass, &mut scratch);
                    } else {
                        // v50 uses the newly clipped source immediately.
                        temporary.reset();
                        temporary.clip(source, &frame.pass, pass, &mut scratch);
                    }
                    if pass.is_empty() {
                        continue;
                    }
                }
            }
            let Some(row) = rows.get(id, next)? else {
                // Resume with the surviving candidate intact. In particular,
                // v51 applies different tests when reusing separator planes.
                flow.clipped = true;
                frame.next = slot;
                flow.depth = depth;
                return Ok(Some(next));
            };
            let descend = seen || more(row);
            visible.set(next);
            if self.extended && !seen {
                flow.generation += 1;
            }
            if descend {
                if !self.extended && windows.covered(next, candidate, words, row) {
                    continue;
                }
                candidate.incoming = next;
                candidate.generation = flow.generation;
                candidate.next = 0;
                candidate.first_unseen = frame.first_unseen;
                for cache in &mut candidate.separators {
                    cache.reset();
                }
                let out = &mut candidate.possible.0;
                out.resize(words.len(), 0);
                if let Some(Mask::Sparse(entries)) = mask {
                    out.fill(0);
                    for &(i, bits) in entries {
                        let i = usize::from(i);
                        out[i] = words[i] & row.0[i] & bits;
                    }
                } else if let Some(Mask::Dense(mask)) = mask {
                    for (((dst, a), b), c) in out.iter_mut().zip(words).zip(&row.0).zip(&mask.0) {
                        *dst = a & b & c;
                    }
                } else {
                    for ((dst, a), b) in out.iter_mut().zip(words).zip(&row.0) {
                        *dst = a & b;
                    }
                }
                if self.extended && windows.repeated(candidate) {
                    continue;
                }
                depth += 1;
            }
        }
        Ok(None)
    }

    fn visibility(
        &self,
        options @ VisOptions {
            fast,
            no_sort,
            workers,
            merge,
            no_passage,
        }: VisOptions,
        text: &str,
        path: Option<&std::path::Path>,
    ) -> Result<Vec<Bits>, String> {
        let exact_count = if fast { 0 } else { self.portals.len() };
        let exact: Vec<_> = (0..exact_count).map(|_| OnceLock::new()).collect();
        let checkpoint = path
            .map(|path| {
                let zero_plane = self.portals.iter().any(|p| p.plane.normal == [0.; 3]);
                checkpoint::Checkpoint::open(path, text, options, &exact, zero_plane)
                    .map_err(|e| format!("{}: {e}", path.display()))
            })
            .transpose()?;
        if checkpoint.is_some() && exact.iter().all(|slot| slot.get().is_some()) {
            let mut rows = Vec::with_capacity(self.portals.len());
            for slot in exact {
                rows.push(slot.into_inner().unwrap()?);
            }
            return self.cluster_visibility(&rows, workers, merge);
        }
        let edges = self.openings();
        let mut rows = workers.table(self.portals.len(), |i| self.flood_openings(i, &edges))?;
        drop(edges);
        if !fast {
            let passages = if self.extended && !no_passage {
                // Every descendant's possible set is an intersection with
                // its parent's. A resumed flow can only enter its own portal
                // or one in its original flood, even across a suspension.
                let needed = (checkpoint.is_some() && exact.iter().any(|r| r.get().is_some()))
                    .then(|| {
                        let mut needed = Bits::new(rows.len());
                        for (id, slot) in exact.iter().enumerate() {
                            if slot.get().is_none() {
                                needed.set(id);
                                needed.union(&rows[id]);
                            }
                        }
                        needed
                    });
                Some(self.passages(&rows, workers, needed.as_ref())?)
            } else {
                None
            };
            let order = if no_sort {
                (0..rows.len()).collect()
            } else {
                order::by_flood_size(&self.active_slots, &rows)
            };
            let mut rank = vec![0; order.len()];
            for (i, &id) in order.iter().enumerate() {
                rank[id] = i;
            }
            let flow_rows = FlowRows {
                coarse: &rows,
                rank,
                exact,
            };
            self.schedule(
                &order,
                &flow_rows,
                passages.as_deref(),
                checkpoint.as_ref(),
                workers,
            )?;
            let exact = flow_rows.exact;
            for (row, result) in rows.iter_mut().zip(exact) {
                *row = result.into_inner().unwrap()?;
            }
        }
        self.cluster_visibility(&rows, workers, merge)
    }

    fn cluster_visibility(
        &self,
        rows: &[Bits],
        workers: crate::Workers,
        merge: bool,
    ) -> Result<Vec<Bits>, String> {
        workers.table(self.outgoing.len(), |cluster| {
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
            bits
        })
    }
}

fn portal_plane(points: &[Point], opening: bool) -> Option<Plane> {
    let triangle = |edge: &[Point]| cross(sub(edge[0], points[0]), sub(edge[1], points[0]));
    let plane = |area| {
        let normal = unit(area).ok()?.map(stored);
        Some(Plane {
            normal,
            distance: stored(dot(normal, points[0])),
        })
    };
    let planar = |plane: &Plane| points.iter().all(|&p| plane.signed(p).abs() <= EPS);
    // 00436520 / 0043b140 use the opposite winding to brush planes.
    let first = plane(crate::brush::plane_area(points[2], points[1], points[0]));
    if first.is_some_and(|p| planar(&p)) {
        return first;
    }
    // Rounding a short leading edge can tilt the first triangle. Validate
    // against the largest fan triangle, but retain the first usable normal
    // (00436520 / 0043b140): replacing it changes exact flow order.
    let area = points[1..]
        .windows(2)
        .map(triangle)
        .max_by(|&a, &b| dot(a, a).total_cmp(&dot(b, b)))?;
    let fallback = plane(area).filter(planar)?;
    // Both originals leave a zero plane for a collinear first triangle.
    // The opening still connects adjacent clusters, but the strict facing
    // tests prevent a flood through it (Summoning, clusters 172 and 188).
    // Keep validating the full polygon and retain geometric boundary planes.
    Some(first.unwrap_or(if opening {
        Plane {
            normal: [0.; 3],
            distance: 0.,
        }
    } else {
        fallback
    }))
}

// Keep the front half. The original falls back to the input if splitting
// would overflow its scratch winding (12 points in v50, 32 in v51).
fn clip_limited(points: &mut Vec<Point>, plane: Plane, scratch: &mut Vec<Point>, limit: usize) {
    if let &[a, b, c, d] = points.as_slice() {
        // Most openings are quads. Classify all four corners together and
        // reuse the live distances for split edges, including the wraparound.
        let distances = [a, b, c, d].map(|p| plane.signed(p));
        if distances.iter().all(|&d| d >= -EPS) {
            return;
        }
        if distances.iter().all(|&d| d <= EPS) {
            points.clear();
            return;
        }
        // At most eight outputs, even for alternating sides. Both versions
        // have room for the entire result (12 and 32 points respectively).
        debug_assert!(limit >= 8);
        scratch.clear();
        for i in 0..4 {
            let j = (i + 1) & 3;
            let (da, db) = (distances[i], distances[j]);
            if da >= -EPS {
                scratch.push(points[i]);
            }
            if (da > EPS && db < -EPS) || (da < -EPS && db > EPS) {
                scratch.push(crossing(points[i], points[j], da, db, plane));
            }
        }
        std::mem::swap(points, scratch);
        return;
    }
    clip_general(points, plane, scratch, limit);
}

fn crossing(a: Point, b: Point, da: f64, db: f64, plane: Plane) -> Point {
    let t = stored(da) / (stored(da) - stored(db));
    from_fn(|k| {
        if plane.normal[k].abs() == 1. {
            plane.normal[k] * plane.distance
        } else {
            stored(a[k] + t * (b[k] - a[k]))
        }
    })
}

fn clip_general(points: &mut Vec<Point>, plane: Plane, scratch: &mut Vec<Point>, limit: usize) {
    if points.iter().all(|&p| plane.signed(p) >= -EPS) {
        return;
    }
    // A real split swaps the input winding into scratch. All-front was
    // handled above and an all-back clip simply clears the input.
    // 00435660, 004391e0 and 0043a7f0 classify before storing distances.
    // The intersection fraction stays in an x87 register.
    scratch.clear();
    let mut a = points[0];
    let mut da = plane.signed(a);
    let mut front = false;
    for &b in points[1..].iter().chain(&points[..1]) {
        if scratch.len() == limit {
            return;
        }
        let db = plane.signed(b);
        front |= da > EPS;
        if da >= -EPS {
            scratch.push(a);
        }
        if (da > EPS && db < -EPS) || (da < -EPS && db > EPS) {
            if scratch.len() == limit {
                return;
            }
            scratch.push(crossing(a, b, da, db, plane));
        }
        a = b;
        da = db;
    }
    if !front {
        scratch.clear();
    }
    std::mem::swap(points, scratch);
}

// Compute planes lazily. v50 resumes at the next vertex after early rejection.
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
            while let Some(plane) = self.next_until::<false>(source, pass, end) {
                // 004398a2 aborts when the directional count reaches 128.
                if self.planes.len() >= 127 {
                    return Err("v51 VIS exceeds 127 separators in one direction".into());
                }
                self.planes.push(plane);
                let d = plane.signed(center);
                if d < -radius {
                    target.clear();
                } else if d <= radius {
                    clip_limited(target, plane, scratch, 32);
                }
                if target.is_empty() {
                    break;
                }
            }
        } else {
            for &plane in &self.planes {
                clip_limited(target, plane, scratch, 32);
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
    ) {
        for &plane in &self.planes {
            clip_limited(target, plane, scratch, 12);
            if target.is_empty() {
                return;
            }
        }
        while let Some(plane) = self.next_until::<false>(source, pass, source.len() + pass.len()) {
            self.planes.push(plane);
            clip_limited(target, plane, scratch, 12);
            if target.is_empty() {
                break;
            }
        }
    }

    fn next_until<const PASSAGE: bool>(
        &mut self,
        source: &[Point],
        pass: &[Point],
        end: usize,
    ) -> Option<Plane> {
        // Most BSP openings are quads. Give the optimizer fixed loop
        // bounds for this case without changing the order of the tests.
        if source.len() == 4 && pass.len() == 4 {
            self.next_plane::<PASSAGE, true>(source, pass, end)
        } else {
            self.next_plane::<PASSAGE, false>(source, pass, end)
        }
    }

    fn next_plane<const PASSAGE: bool, const QUADS: bool>(
        &mut self,
        source: &[Point],
        pass: &[Point],
        end: usize,
    ) -> Option<Plane> {
        let (source, pass) = if QUADS {
            (&source[..4], &pass[..4])
        } else {
            (source, pass)
        };
        while self.edge < end {
            let flip = self.edge >= source.len();
            let (source, pass, i) = if flip {
                (pass, source, self.edge - source.len())
            } else {
                (source, pass, self.edge)
            };
            self.edge += 1;
            let a = source[i];
            let next = (i + 1) % source.len();
            let edge = sub(source[next], a).map(stored);
            for (j, &b) in pass
                .iter()
                .enumerate()
                .skip(std::mem::take(&mut self.vertex))
            {
                let mut v = cross(edge, sub(b, a));
                // 00435a30 / 004395a0 spill x and y before normalization.
                v[0] = stored(v[0]);
                v[1] = stored(v[1]);
                // Recursive clipping multiplies the live Z by its stored
                // copy (0043965f); passage construction squares live Z.
                let z = if PASSAGE { v[2] } else { stored(v[2]) };
                let length2 = v[2] * z + v[1] * v[1] + v[0] * v[0];
                if length2 < EPS {
                    continue;
                }
                v[2] = z;
                let scale = length2.sqrt().recip();
                let normal = v.map(|c| stored(c * scale));
                let mut plane = Plane {
                    normal,
                    distance: stored(dot(normal, b)),
                };
                let d = if QUADS {
                    let (first, last) = [(2, 3), (0, 3), (0, 1), (1, 2)][i];
                    let d = plane.signed(source[first]);
                    if d.abs() > EPS {
                        d
                    } else {
                        let d = plane.signed(source[last]);
                        if d.abs() <= EPS {
                            continue;
                        }
                        d
                    }
                } else {
                    let Some(d) = source
                        .iter()
                        .enumerate()
                        .filter(|&(k, _)| k != i && k != next)
                        .map(|(_, &p)| plane.signed(p))
                        .find(|x| x.abs() > EPS)
                    else {
                        continue;
                    };
                    d
                };
                if d > 0. {
                    plane = reverse(plane);
                }
                let mut front = false;
                for (k, &p) in pass.iter().enumerate() {
                    if k == j {
                        continue;
                    }
                    let d = plane.signed(p);
                    if d < -EPS {
                        front = false;
                        break;
                    }
                    front |= d > EPS;
                }
                if !front {
                    continue;
                }
                let plane = if flip { reverse(plane) } else { plane };
                // 00439915 continues with the next pass vertex on this
                // edge. CreatePassages stops at the first valid plane.
                if !PASSAGE && j + 1 < pass.len() {
                    self.edge -= 1;
                    self.vertex = j + 1;
                }
                return Some(plane);
            }
        }
        None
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
    // PHS rows stream into the compressed lump. Limit each worker to
    // 64 KiB of uncompressed words even at the 32768-cluster limit.
    const BATCH: usize = 16;
    workers.ordered(
        n.div_ceil(BATCH),
        0,
        |batch| {
            let mut rows = Vec::with_capacity(BATCH);
            for row in &pvs[batch * BATCH..n.min((batch + 1) * BATCH)] {
                let mut phs = Bits::new(n);
                for j in row.members() {
                    phs.union(&pvs[j]);
                }
                rows.push(phs);
            }
            Ok(rows)
        },
        |batch, rows| {
            for (i, row) in rows.iter().enumerate() {
                append(8 + 8 * (batch * BATCH + i), row)?;
            }
            Ok(())
        },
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
    compile_with_checkpoint(text, clusters, options, None)
}

pub(crate) fn compile_with_checkpoint(
    text: &str,
    clusters: usize,
    options: VisOptions,
    path: Option<&std::path::Path>,
) -> Result<Vec<u8>, String> {
    if path.is_some() && options.fast {
        return Err("VIS checkpoints require exact visibility".into());
    }
    let graph = Graph::parse(text, options.merge)?;
    if graph.outgoing.len() != clusters {
        return Err("portal and BSP cluster counts differ".into());
    }
    encode(&graph.visibility(options, text, path)?, options.workers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spck::{ResourceArchive, word};
    use std::{fs, path::Path};

    #[test]
    fn collinear_opening_only_connects_direct_neighbors() {
        for (header, hint) in [("PRT1 3 2", ""), ("SPRT1 3 2 0", "0")] {
            let text = format!(
                "{header}
                4 0 1 {hint} (0 0 0)(0 4 0)(0 4 4)(0 0 4)
                5 1 2 {hint} (1 0 0)(1 2 0)(1 4 0)(1 4 4)(1 0 4)"
            );
            let g = Graph::parse(&text, false).unwrap();
            assert_eq!(g.portals[2].plane.normal, [0.; 3]);
            for fast in [true, false] {
                let rows = g
                    .visibility(
                        VisOptions {
                            fast,
                            ..Default::default()
                        },
                        &text,
                        None,
                    )
                    .unwrap();
                assert!(rows[1].has(2) && rows[2].has(1));
                assert!(!rows[0].has(2) && !rows[2].has(0));
            }
            assert!(
                Graph::parse(
                    &format!(
                        "{header}
                4 0 1 {hint} (0 0 0)(0 4 0)(0 4 4)(0 0 4)
                3 1 2 {hint} (1 0 0)(1 2 0)(1 4 0)"
                    ),
                    false
                )
                .is_err()
            );
        }
    }

    #[test]
    fn axial_flood_matches_vertex_scan() {
        // Include opposite orientations, an oblique plane and f32
        // coordinates on either side of the strict 0.1-unit test.
        let mut text = String::from("PRT1 2 31\n");
        for axis in 0..3 {
            for d in [
                -12.,
                -1.,
                -0.1,
                -0.09999999,
                0.,
                0.09999999,
                0.1,
                1.,
                2.,
                12.,
            ] {
                text.push_str("4 0 1 ");
                for (u, v) in [(-8., -8.), (8., -8.), (8., 8.), (-8., 8.)] {
                    let mut point = [d, u, v];
                    point.rotate_right(axis);
                    let [x, y, z] = point;
                    text.push_str(&format!("({x} {y} {z})"));
                }
                text.push('\n');
            }
        }
        text.push_str("3 0 1 (0 0 0)(1 1 0)(0 0 8)\n");
        let graph = Graph::parse(&text, false).unwrap();
        let edges = graph.openings();
        for (i, p) in graph.portals.iter().enumerate() {
            assert_eq!(
                graph.flood_openings(i, &edges).0,
                graph.reachable(p).0,
                "portal {i}"
            );
        }
    }

    #[test]
    fn direct_flow_scans_partial_blocks_after_the_visible_prefix() {
        let visible = Bits(vec![0x55; 25]);
        let mut row = Bits(vec![0x5f; 25]);
        let possible = vec![0xf5; 25];
        for i in 0..25 {
            row.0[i] |= 0x80;
            for start in 0..=25 {
                assert_eq!(row.adds_visibility(&possible, &visible, start), start <= i);
            }
            row.0[i] &= !0x80;
        }
        assert!(!row.adds_visibility(&possible, &visible, 0));
    }

    #[test]
    fn finished_rows_are_selected_by_sort_rank() {
        let rows = FlowRows {
            coarse: &[Bits(vec![7]), Bits(vec![7]), Bits(vec![7])],
            rank: vec![1, 2, 0],
            exact: vec![
                OnceLock::from(Err("failed flow".into())),
                OnceLock::from(Ok(Bits(vec![2]))),
                OnceLock::from(Ok(Bits(vec![4]))),
            ],
        };
        assert_eq!(rows.get(0, 1).unwrap().unwrap().0, [7]);
        assert_eq!(rows.get(0, 2).unwrap().unwrap().0, [4]);
        assert_eq!(rows.get(0, 0).unwrap().unwrap().0, [7]);
        assert_eq!(rows.get(1, 0).err().as_deref(), Some("failed flow"));
    }

    #[test]
    fn unfinished_rows_only_suspend_later_jobs() {
        let rows = FlowRows {
            coarse: &[Bits(vec![1]), Bits(vec![2])],
            rank: vec![1, 0],
            exact: vec![OnceLock::new(), OnceLock::new()],
        };
        assert!(rows.get(0, 1).unwrap().is_none());
        assert_eq!(rows.get(1, 0).unwrap().unwrap().0, [1]);
        assert!(rows.exact[1].set(Ok(Bits(vec![0]))).is_ok());
        assert_eq!(rows.get(0, 1).unwrap().unwrap().0, [0]);
    }

    #[test]
    fn quad_separator_order_matches_general_windings() {
        fn compare<const PASSAGE: bool>(a: &[Point], b: &[Point]) {
            let mut quads = Separators::default();
            let mut general = Separators::default();
            for end in [4, 8] {
                loop {
                    let plane = quads.next_until::<PASSAGE>(a, b, end);
                    assert_eq!(plane, general.next_plane::<PASSAGE, false>(a, b, end));
                    assert_eq!((quads.edge, quads.vertex), (general.edge, general.vertex));
                    if plane.is_none() {
                        break;
                    }
                }
            }
        }
        let mut a = [[0., 0., 0.], [0., 1., 0.], [0., 1., 1.], [0., 0., 1.]];
        for width in [0., 0.099, 0.101, 2.] {
            let mut b = [[4., 0., 0.], [4., width, 0.], [4., 2., 1.], [4., 0., 1.]];
            for _ in 0..4 {
                for _ in 0..4 {
                    compare::<false>(&a, &b);
                    compare::<true>(&a, &b);
                    b.rotate_left(1);
                }
                a.rotate_left(1);
            }
        }
    }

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
        cache.clip(&source, &pass, &mut rejected, &mut scratch);
        assert!(rejected.is_empty());
        // The first valid vertex on the third edge rejected this target.
        // A sibling still needs the second plane from that same edge.
        assert_eq!(cache.planes.len(), 5);
        assert_eq!(cache.edge, 2);
        assert_ne!(cache.vertex, 0);
        for offset in [0., 3., -3., 12.] {
            let mut actual = square(8., offset).to_vec();
            let mut expected = actual.clone();
            Separators::default().clip(&source, &pass, &mut expected, &mut scratch);
            cache.clip(&source, &pass, &mut actual, &mut scratch);
            assert_eq!(actual, expected);
        }
        assert_eq!(cache.edge, 8);
        assert_eq!(cache.planes.len(), 16);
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
    fn quad_clip_matches_general_at_both_tolerances() {
        let sides = [-2., -EPS, 0., EPS, 3.];
        for mut pattern in 0..sides.len().pow(4) {
            let points: Vec<_> = (0..4)
                .map(|i| {
                    let x = sides[pattern % sides.len()];
                    pattern /= sides.len();
                    [x, i as f64, (i * i) as f64]
                })
                .collect();
            for normal in [[1., 0., 0.], [0.6, 0.8, 0.]] {
                let plane = Plane {
                    normal,
                    distance: 0.,
                };
                let mut expected = points.clone();
                clip_general(&mut expected, plane, &mut Vec::new(), 12);
                let mut actual = points.clone();
                clip_limited(&mut actual, plane, &mut Vec::new(), 12);
                assert_eq!(actual, expected, "{points:?} {normal:?}");
            }
        }
    }

    #[test]
    fn clip_keeps_the_fraction_in_register_precision() {
        let mut points = vec![[-1., -1., 0.], [2., 2., 0.], [2., 2., 1.], [-1., -1., 1.]];
        let plane = Plane {
            normal: [1., 0., 0.],
            distance: 0.,
        };
        clip_limited(&mut points, plane, &mut vec![], 32);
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
        clip_limited(&mut points, plane, &mut scratch, 12);
        assert_eq!(points, original);
        clip_limited(&mut points, plane, &mut scratch, 32);
        assert_eq!(points.len(), 13);
        points = original;
        plane.distance = 0.;
        clip_limited(&mut points, plane, &mut scratch, 12);
        assert_eq!(points.len(), 7);
        plane.distance = 11.;
        clip_limited(&mut points, plane, &mut scratch, 12);
        assert!(points.is_empty());
    }

    #[test]
    fn phs_offsets_across_partial_batches() {
        let n = 67;
        // A chain sees its successor and hears the next two clusters.
        let pvs: Vec<_> = (0..n)
            .map(|i| {
                let mut row = Bits::new(n);
                row.set(i);
                row.set((i + 1) % n);
                row
            })
            .collect();
        let encoded = encode(&pvs, crate::Workers::new(4).unwrap()).unwrap();
        let mut expected = Vec::new();
        for (i, mut row) in pvs.iter().cloned().enumerate() {
            row.set((i + 2) % n);
            expected.clear();
            compress_row(&mut expected, &row, n);
            let start = word(&encoded, 8 + 8 * i) as usize;
            assert_eq!(encoded[start..start + expected.len()], expected);
        }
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
