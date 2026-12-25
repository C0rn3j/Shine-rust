//! PRT1 and SPRT1 directed portal flow and SVisibility encoding.
use crate::brush::{Plane, Point, cross, dot, sub, unit};
use std::array::from_fn;

const EPS: f64 = 0.1;
const LIMIT: usize = 4 * 1024 * 1024;
const MAX_CLUSTERS: usize = 32768;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VisOptions {
    pub fast: bool,
    pub no_sort: bool,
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
    plane: Plane,
    winding: Vec<Point>,
    center: Point,
    radius: f64,
}

struct Graph {
    outgoing: Vec<Vec<usize>>,
    portals: Vec<Portal>,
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
    fn parse(text: &str) -> Result<Self, String> {
        let mut input = Tokens(text);
        let extended = match input.take()? {
            "PRT1" => false,
            "SPRT1" => true,
            _ => return Err("expected PRT1 or SPRT1 in portal file".into()),
        };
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
            if extended {
                if input.number()? > 1 {
                    return Err(format!("invalid SPRT1 hint on portal {i}"));
                }
                if len > 31 {
                    return Err(format!("SPRT1 portal {i} exceeds 31 vertices"));
                }
            }
            let points = input.winding(len)?;
            // PRT1 windings face the first cluster. Flow points toward the destination.
            let normal = unit(cross(sub(points[1], points[0]), sub(points[2], points[0])))?;
            let plane = Plane {
                normal,
                distance: dot(normal, points[0]),
            };
            if points.iter().any(|&p| plane.signed(p).abs() > EPS) {
                return Err(format!("nonplanar portal {i}"));
            }
            let center = from_fn(|k| points.iter().map(|p| p[k]).sum::<f64>() / len as f64);
            let radius = points
                .iter()
                .map(|&p| {
                    let v = sub(p, center);
                    dot(v, v)
                })
                .fold(0., f64::max)
                .sqrt();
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
                    plane,
                    winding,
                    center,
                    radius,
                });
            }
        }
        // SPRT1 appends single-cluster boundary faces. They do not form
        // graph edges. Validate the complete tail before accepting the file.
        for i in 0..faces {
            let len = input.number()?;
            if input.number()? >= count {
                return Err(format!("invalid cluster on SPRT1 face {i}"));
            }
            input.winding(len)?;
        }
        if !input.0.trim_ascii().is_empty() {
            return Err("trailing portal data".into());
        }
        Ok(Self { outgoing, portals })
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
        struct Frame {
            cluster: usize,
            next: usize,
            source: Vec<Point>,
            pass: Vec<Point>,
            possible: Bits,
        }
        let base = &self.portals[id];
        let mut stack = vec![Frame {
            cluster: base.to,
            next: 0,
            source: base.winding.clone(),
            pass: Vec::new(),
            possible: rows[id].clone(),
        }];
        let mut visible = Bits::new(self.portals.len());
        while let Some(frame) = stack.last_mut() {
            let Some(&next) = self.outgoing[frame.cluster].get(frame.next) else {
                stack.pop();
                continue;
            };
            frame.next += 1;
            if !frame.possible.has(next) {
                continue;
            }
            let mut possible = frame.possible.clone();
            let mut more = false;
            for ((word, &other), &done) in possible.0.iter_mut().zip(&rows[next].0).zip(&visible.0)
            {
                *word &= other;
                more |= *word & !done != 0;
            }
            if !more && visible.has(next) {
                continue;
            }
            let p = &self.portals[next];
            let d = base.plane.signed(p.center);
            let back = p.plane.signed(base.center);
            if d < -p.radius || back > p.radius {
                continue;
            }
            let mut pass = p.winding.clone();
            if d <= p.radius {
                clip(&mut pass, base.plane)?;
            }
            if pass.is_empty() {
                continue;
            }
            let mut source = frame.source.clone();
            if back >= -p.radius {
                clip(&mut source, reverse(p.plane))?;
            }
            if source.is_empty() {
                continue;
            }
            if !frame.pass.is_empty() {
                separators(&source, &frame.pass, &mut pass, false)?;
                separators(&frame.pass, &source, &mut pass, true)?;
                if pass.is_empty() {
                    continue;
                }
            }
            visible.set(next);
            if more {
                stack.push(Frame {
                    cluster: p.to,
                    next: 0,
                    source,
                    pass,
                    possible,
                });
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

// Keep the front half. The original falls back to the input if splitting
// would overflow its 12-point scratch winding.
fn clip(points: &mut Vec<Point>, plane: Plane) -> Result<(), String> {
    if points.iter().all(|&p| plane.signed(p) >= -EPS) {
        return Ok(());
    }
    let mut result = points.clone();
    reverse(plane).clip(&mut result, &mut Vec::new(), EPS)?;
    if result.len() <= 12 {
        *points = result;
    }
    Ok(())
}

fn separators(
    source: &[Point],
    pass: &[Point],
    target: &mut Vec<Point>,
    flip: bool,
) -> Result<(), String> {
    for (i, &a) in source.iter().enumerate() {
        if target.is_empty() {
            break;
        }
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
            clip(target, if flip { reverse(plane) } else { plane })?;
            break;
        }
    }
    Ok(())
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
    let graph = Graph::parse(text)?;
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
