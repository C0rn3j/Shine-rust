//! PRT1 and SPRT1 directed portal flow and SVisibility encoding.
use crate::brush::{Plane, Point, cross, dot, sub, unit};
use std::array::from_fn;
mod merge;

const EPS: f64 = 0.1;
const LIMIT: usize = 4 * 1024 * 1024;
const MAX_CLUSTERS: usize = 32768;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VisOptions {
    pub fast: bool,
    pub no_sort: bool,
    pub merge: bool,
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
    outgoing: Vec<Vec<usize>>,
    portals: Vec<Portal>,
    roots: Vec<usize>,
}

fn sphere(points: &[Point]) -> (Point, f64) {
    let center = from_fn(|k| points.iter().map(|p| p[k]).sum::<f64>() / points.len() as f64);
    let radius = points
        .iter()
        .map(|&p| {
            let v = sub(p, center);
            dot(v, v)
        })
        .fold(0., f64::max)
        .sqrt();
    (center, radius)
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
            let plane = portal_plane(&points)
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

    fn flow(&self, id: usize, rows: &[Bits]) -> Result<Bits, String> {
        #[derive(Default)]
        struct Frame {
            cluster: usize,
            next: usize,
            source: Vec<Point>,
            pass: Vec<Point>,
            possible: Bits,
            separators: Separators,
        }
        let base = &self.portals[id];
        let mut stack = vec![Frame {
            cluster: base.to,
            next: 0,
            source: base.winding.clone(),
            pass: Vec::new(),
            possible: rows[id].clone(),
            separators: Separators::default(),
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
            let Some(&next) = self.outgoing[frame.cluster].get(frame.next) else {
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
            if d < -p.radius || back > p.radius {
                continue;
            }
            // Avoid writing a whole portal bitset until clipping succeeds.
            let possible = frame
                .possible
                .0
                .iter()
                .zip(&rows[next].0)
                .map(|(a, b)| a & b);
            let more = possible
                .clone()
                .zip(&visible.0)
                .any(|(word, done)| word & !done != 0);
            if !more && visible.has(next) {
                continue;
            }
            let pass = &mut candidate.pass;
            pass.clone_from(&p.winding);
            if d <= p.radius {
                clip(pass, base.plane, &mut scratch)?;
            }
            if pass.is_empty() {
                continue;
            }
            let source = &mut candidate.source;
            source.clone_from(&frame.source);
            if back >= -p.radius {
                clip(source, reverse(p.plane), &mut scratch)?;
            }
            if source.is_empty() {
                continue;
            }
            if !frame.pass.is_empty() {
                // Siblings can share separator planes only when the new
                // portal didn't cut the source winding.
                if back < -p.radius || *source == frame.source {
                    frame
                        .separators
                        .clip(source, &frame.pass, pass, &mut scratch)?;
                } else {
                    temporary.reset();
                    temporary.clip(source, &frame.pass, pass, &mut scratch)?;
                }
                if pass.is_empty() {
                    continue;
                }
            }
            visible.set(next);
            if more {
                candidate.cluster = p.to;
                candidate.next = 0;
                candidate.separators.reset();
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
            let mut order: Vec<_> = (0..rows.len()).collect();
            if !no_sort {
                order
                    .sort_by_cached_key(|&i| rows[i].0.iter().map(|w| w.count_ones()).sum::<u32>());
            }
            // Completed rows replace coarse candidates for subsequent flows.
            for id in order {
                rows[id] = self.flow(id, &rows)?;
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

fn portal_plane(points: &[Point]) -> Option<Plane> {
    let triangle = |edge: &[Point]| cross(sub(edge[0], points[0]), sub(edge[1], points[0]));
    let checked = |area| {
        let normal = unit(area).ok()?;
        let plane = Plane {
            normal,
            distance: dot(normal, points[0]),
        };
        points
            .iter()
            .all(|&p| plane.signed(p).abs() <= EPS)
            .then_some(plane)
    };
    // Keep the original three-point convention when it works. Rounded
    // intersections can leave an extremely short first edge (Summoning).
    // Retry with the largest triangle, retaining the same planarity bound.
    checked(triangle(&points[1..3])).or_else(|| {
        let area = points[1..]
            .windows(2)
            .map(triangle)
            .max_by(|&a, &b| dot(a, a).total_cmp(&dot(b, b)))?;
        checked(area)
    })
}

// Keep the front half. The original falls back to the input if splitting
// would overflow its 12-point scratch winding.
fn clip(points: &mut Vec<Point>, plane: Plane, scratch: &mut Vec<Point>) -> Result<(), String> {
    if points.iter().all(|&p| plane.signed(p) >= -EPS) {
        return Ok(());
    }
    // A real split swaps the input winding into scratch. All-front was
    // handled above and an all-back clip simply clears the input.
    reverse(plane).clip(points, scratch, EPS)?;
    if points.len() > 12 {
        std::mem::swap(points, scratch);
    }
    Ok(())
}

// Compute planes lazily: a target rejected early must not force construction
// of the remaining planes. Resume at the next edge for a surviving sibling.
#[derive(Default)]
struct Separators {
    planes: Vec<Plane>,
    edge: usize,
}

impl Separators {
    fn reset(&mut self) {
        self.planes.clear();
        self.edge = 0;
    }

    fn clip(
        &mut self,
        source: &[Point],
        pass: &[Point],
        target: &mut Vec<Point>,
        scratch: &mut Vec<Point>,
    ) -> Result<(), String> {
        for &plane in &self.planes {
            clip(target, plane, scratch)?;
            if target.is_empty() {
                return Ok(());
            }
        }
        while !target.is_empty() && self.edge < source.len() + pass.len() {
            let flip = self.edge >= source.len();
            let (source, pass, i) = if flip {
                (pass, source, self.edge - source.len())
            } else {
                (source, pass, self.edge)
            };
            self.edge += 1;
            let a = source[i];
            let edge = sub(source[(i + 1) % source.len()], a);
            for &b in pass {
                let v = cross(edge, sub(b, a));
                if dot(v, v) < EPS {
                    continue;
                }
                let normal = unit(v)?;
                let mut plane = Plane {
                    normal,
                    distance: dot(normal, b),
                };
                let Some(d) = source
                    .iter()
                    .map(|&p| plane.signed(p))
                    .find(|x| x.abs() > EPS)
                else {
                    continue;
                };
                if d > 0. {
                    plane = reverse(plane);
                }
                if pass.iter().any(|&p| plane.signed(p) < -EPS)
                    || !pass.iter().any(|&p| plane.signed(p) > EPS)
                {
                    continue;
                }
                let plane = if flip { reverse(plane) } else { plane };
                self.planes.push(plane);
                clip(target, plane, scratch)?;
                break;
            }
        }
        Ok(())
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
        clip(&mut points, plane, &mut scratch).unwrap();
        assert_eq!(points, original);
        assert_eq!(scratch.len(), 13);
        plane.distance = 0.;
        clip(&mut points, plane, &mut scratch).unwrap();
        assert_eq!(points.len(), 7);
        plane.distance = 11.;
        clip(&mut points, plane, &mut scratch).unwrap();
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
