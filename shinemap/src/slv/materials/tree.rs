//! v51 ClientEffect Tree: only the branch position array participates in
//! BSP filtering (0042c310, 00448cc0). Leaf quads are a separate array.
use std::array::from_fn;

type Vec3 = [f32; 3];

#[derive(Debug)]
pub(crate) struct Tree {
    radius: f32,
    balance: f32,
    spread: f32,
    fullness: f32,
    twist: f32,
    scale: f32,
    cutoff: f32,
    depth: usize,
    character: u32,
}

impl Tree {
    // 00447d10 constructor, 0044d040 range parsing and 00448390..004484e0
    // setters. The export lacks the keyword table and floating constants;
    // SES spellings and the angle convention follow the native renderer.
    pub(super) fn parse(tokens: &[&[u8]]) -> Option<Self> {
        let [b"tree", b"(" | b"{", rest @ ..] = tokens else {
            return None;
        };
        let mut rest = rest;
        let mut tree = Self {
            radius: 0.12,
            balance: 0.,
            spread: 1.,
            fullness: 0.,
            twist: 30.,
            scale: 0.,
            cutoff: 0.07,
            depth: 31,
            character: 0,
        };
        // Deterministic MSVC rand sequence local to this effector. The
        // constructor consumes the first draw before reading directives.
        let mut seed = 1u32;
        let mut random = || {
            seed = seed.wrapping_mul(214013).wrapping_add(2531011);
            ((seed >> 16) & 32767) as f32 / 32767.
        };
        random();
        while let Some((&key, tail)) = rest.split_first() {
            if matches!(key, b")" | b"}") {
                break;
            }
            rest = tail.strip_prefix(&[b"=".as_slice()]).unwrap_or(tail);
            if !matches!(rest.first().copied(), Some(b"(" | b"{")) {
                // EfBark and EfLeaves name render materials. Neither affects
                // branch positions or the emitted effect's texture index.
                rest = rest.get(1..).unwrap_or_default();
                continue;
            }
            let end = rest.iter().position(|&s| matches!(s, b")" | b"}"))?;
            let mut values = rest[1..end]
                .iter()
                .flat_map(|s| s.split(u8::is_ascii_whitespace))
                .filter_map(|s| std::str::from_utf8(s).ok()?.parse::<f32>().ok());
            rest = &rest[end + 1..];
            let Some(lo) = values.next() else { continue };
            let hi = values.next().unwrap_or(lo);
            let value = lo + (hi - lo) * random();
            if !value.is_finite() {
                continue;
            }
            match key {
                b"branchsize" => tree.radius = value,
                b"balance" => tree.balance = value,
                b"spread" => tree.spread = value,
                b"fullness" => tree.fullness = value.clamp(0., 1.),
                b"twist" => tree.twist = value,
                b"scale" => tree.scale = value,
                b"treedepth" => tree.depth = (value as usize).clamp(10, 64),
                b"character" => tree.character = value as u32,
                // 00448410 has a quartic response; its two coefficients
                // are unavailable. Use the renderer's direct cutoff.
                b"depth" => tree.cutoff = value.clamp(0.02, 0.6),
                _ => {}
            }
        }
        Some(tree)
    }

    pub(crate) fn positions(&self, budget: &mut usize) -> Result<Vec<Vec3>, String> {
        let mut points = Vec::new();
        let root = Frame {
            origin: [0.; 3],
            axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
        };
        let mut state = self.character.wrapping_add(1);
        self.branch(&root, 1., 1, &mut state, &mut points, budget)?;
        // 00445da0 extends the trunk half a unit below its origin.
        root.ring(self.radius * 1.5, -0.5, self.scale, &mut points);
        if points.iter().flatten().any(|x| !x.is_finite()) {
            return Err("nonfinite procedural tree position".into());
        }
        Ok(points)
    }

    // 00445f50 builds two tapered rings per branch, then recurses on
    // each child independently until the scale or depth limit is reached.
    fn branch(
        &self,
        frame: &Frame,
        size: f32,
        depth: usize,
        state: &mut u32,
        points: &mut Vec<Vec3>,
        budget: &mut usize,
    ) -> Result<(), String> {
        *budget = budget
            .checked_sub(1)
            .ok_or("procedural tree branch budget exceeded")?;
        // The constants in 00448de0 and the noise table in 00448fc0 are
        // unresolved. Use deterministic variation and a rotating split axis.
        let [a, b] = [1. - self.fullness, self.fullness].map(|weight| {
            *state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = (*state >> 8) as f32 / 16777216.;
            (weight.sqrt() + (noise * 0.3 - 0.1) * self.balance).clamp(0., 1.)
        });
        frame.ring(self.radius, self.radius, self.scale, points);
        frame.ring(self.radius * a.max(b), 1. - self.radius, self.scale, points);
        if depth < self.depth {
            for (factor, bend) in [(a, self.fullness), (b, self.fullness - 1.)] {
                if size * factor >= self.cutoff {
                    let child =
                        frame.child(self.twist * depth as f32, bend * self.spread * 90., factor);
                    self.branch(&child, size * factor, depth + 1, state, points, budget)?;
                }
            }
        }
        Ok(())
    }
}

#[test]
fn v51_tree_ranges_depth_and_branch_rings() {
    use crate::slv::Format;
    let tokens = super::tokens(b"clienteffect 'tree' (efbark = bark efleaves = leaf branchsize (.125) scale (16) treedepth (1) fullness (0) twist (30 40))");
    assert!(super::parse_effect(&tokens, Format::V50).tree.is_none());
    let tree = super::parse_effect(&tokens, Format::V51).tree.unwrap();
    assert_eq!(tree.depth, 10);
    assert!((30.0..40.0).contains(&tree.twist));
    let points = tree.positions(&mut 10).unwrap();
    assert_eq!(points.len(), 126);
    assert_eq!(points[0], [2., 0., 2.]);
    assert_eq!(points[6], [2., 0., 14.]);
    assert_eq!(points[120][2], -8.);
    assert!(tree.positions(&mut 9).is_err());
}

struct Frame {
    origin: Vec3,
    axes: [Vec3; 3],
}

impl Frame {
    fn transform(&self, [x, y, z]: Vec3) -> Vec3 {
        from_fn(|i| self.axes[0][i] * x + self.axes[1][i] * y + self.axes[2][i] * z)
    }

    fn child(&self, twist: f32, bend: f32, scale: f32) -> Self {
        let (y, x) = twist.to_radians().sin_cos();
        let (s, c) = bend.to_radians().sin_cos();
        let t = 1. - c;
        let axes = [
            [c + x * x * t, x * y * t, -y * s],
            [x * y * t, c + y * y * t, x * s],
            [y * s, -x * s, c],
        ]
        .map(|axis| self.transform(axis).map(|v| v * scale));
        Self {
            origin: from_fn(|i| self.origin[i] + self.axes[2][i]),
            axes,
        }
    }

    fn ring(&self, radius: f32, z: f32, scale: f32, out: &mut Vec<Vec3>) {
        // 00447e20, 00446de0: six sides. Omit the coincident UV seam.
        for i in 0..6 {
            let (s, c) = (i as f32 * std::f32::consts::TAU / 6.).sin_cos();
            let delta = self.transform([radius * c, radius * s, z]);
            out.push(from_fn(|k| (self.origin[k] + delta[k]) * scale));
        }
    }
}
