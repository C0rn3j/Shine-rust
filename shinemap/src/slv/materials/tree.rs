//! v51 ClientEffect Tree: only the branch position array participates in
//! BSP filtering (0042c310, 00448cc0). Leaf quads are a separate array.
use std::array::from_fn;

type Vec3 = [f32; 3];

#[derive(Default)]
pub(crate) struct Tree {
    points: Vec<Vec3>,
    branches: usize,
    // First point of each pair of six-sided rings, in strip emission order.
    strips: Vec<[usize; 2]>,
    leaves: Vec<[Vec3; 4]>,
}

impl Tree {
    pub(crate) fn positions(&self, budget: &mut usize) -> Result<&[Vec3], String> {
        charge(budget, self.branches)?;
        Ok(&self.points)
    }

    /// Local branch facets. 00448500 restarts winding at each 14-index
    /// strip and reverses the outer two vertices of every odd triangle.
    pub(crate) fn triangles(&self) -> impl Iterator<Item = [Vec3; 3]> {
        self.strips.iter().flat_map(move |&[upper, lower]| {
            (0..6).flat_map(move |i| {
                let j = (i + 1) % 6;
                let p = &self.points;
                [
                    [p[upper + i], p[lower + i], p[upper + j]],
                    [p[lower + j], p[upper + j], p[lower + i]],
                ]
            })
        })
    }

    /// Local leaf facets follow all the branch triangles in 00448500.
    pub(crate) fn leaves(&self) -> impl Iterator<Item = [Vec3; 4]> {
        self.leaves.iter().copied()
    }
}

fn charge(budget: &mut usize, count: usize) -> Result<(), String> {
    *budget = budget
        .checked_sub(count)
        .ok_or("procedural tree branch budget exceeded")?;
    Ok(())
}

// 0047107b and 004472a0: the two generators have independent state, both
// initialized to one. Keep them local to a single map build.
pub(super) struct Generator {
    seed: u32,
    branches: BranchRandom,
    budget: usize,
}

impl Default for Generator {
    fn default() -> Self {
        Self {
            seed: 1,
            branches: BranchRandom(1),
            budget: 128_000,
        }
    }
}

impl Generator {
    fn random(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(214013).wrapping_add(2531011);
        (self.seed >> 16) & 32767
    }
}

pub(super) struct Definition(Vec<(Parameter, f32, f32)>);

#[derive(Clone, Copy)]
enum Parameter {
    LeafSize,
    BranchSize,
    Fullness,
    Depth,
    Spread,
    Balance,
    Twist,
    Scale,
    TreeDepth,
    Character,
}

struct Shape {
    leaf_size: f32,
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

impl Definition {
    // 00447d10 constructor, 0044d040 range parsing and 00448390..004484e0
    // setters. The keyword table at 00483758 assigns Fullness to +2c
    // (random variation) and Balance to +34 (the split ratio).
    pub(super) fn parse(tokens: &[&[u8]]) -> Option<Self> {
        let [b"tree", b"(" | b"{", rest @ ..] = tokens else {
            return None;
        };
        let mut rest = rest;
        let mut ranges = Vec::new();
        while let Some((&key, tail)) = rest.split_first() {
            if matches!(key, b")" | b"}") {
                break;
            }
            rest = tail.strip_prefix(&[b"=".as_slice()]).unwrap_or(tail);
            // ReadEffectorDirective (0044dbc0) also accepts quoted and
            // equals-delimited scalar values in place of a range block.
            let args = if matches!(rest.first().copied(), Some(b"(" | b"{")) {
                let end = rest.iter().position(|&s| matches!(s, b")" | b"}"))?;
                let args = &rest[1..end];
                rest = &rest[end + 1..];
                args
            } else {
                let (args, tail) = rest.split_at_checked(1)?;
                rest = tail;
                args
            };
            let parameter = match key {
                b"leafsize" => Parameter::LeafSize,
                b"branchsize" => Parameter::BranchSize,
                b"balance" => Parameter::Balance,
                b"spread" => Parameter::Spread,
                b"fullness" => Parameter::Fullness,
                b"twist" => Parameter::Twist,
                b"scale" => Parameter::Scale,
                b"treedepth" => Parameter::TreeDepth,
                b"character" => Parameter::Character,
                b"depth" => Parameter::Depth,
                _ => continue,
            };
            // 0044d040 scans "%f %f" and uses a fixed value if the
            // second conversion fails, including after a unit suffix.
            let mut values = super::effect_floats(args);
            let (lo, hi) = if let Some(lo) = values.next() {
                (lo, values.next().unwrap_or(lo))
            } else {
                (0.5, 0.5)
            };
            ranges.push((parameter, lo, hi));
        }
        Some(Self(ranges))
    }

    fn sample(&self, rng: &mut Generator) -> Shape {
        let mut tree = Shape {
            leaf_size: 1.,
            radius: 0.12,
            balance: 0.,
            spread: 1.,
            fullness: 0.,
            twist: 30.,
            scale: 0.,
            cutoff: 0.07,
            depth: 31,
            character: rng.random() * 10 / 32768,
        };
        for &(parameter, lo, hi) in &self.0 {
            // 0044d41f uses a stored float reciprocal. Integer directives
            // go directly through __ftol before the float spill.
            let sample = f64::from(lo)
                + (f64::from(hi) - f64::from(lo))
                    * f64::from(rng.random())
                    * f64::from(1f32 / 32767.);
            let value = sample as f32;
            if !value.is_finite() {
                continue;
            }
            match parameter {
                // Leaf quads are not linked, but even a fixed LeafSize
                // consumes one draw in 0044d040.
                Parameter::LeafSize => tree.leaf_size = value,
                Parameter::BranchSize => tree.radius = value,
                Parameter::Balance => tree.balance = value.clamp(0., 1.),
                Parameter::Spread => tree.spread = value,
                Parameter::Fullness => tree.fullness = value,
                Parameter::Twist => tree.twist = value,
                Parameter::Scale => tree.scale = value,
                Parameter::TreeDepth => tree.depth = (sample as usize).clamp(10, 64),
                Parameter::Character => tree.character = (sample as i32).max(0) as u32,
                // 00448410, constants 0047d484 and 0047d488.
                Parameter::Depth => {
                    tree.cutoff = ((1. - f64::from(value)).powi(4) * f64::from(0.49f32)
                        + f64::from(0.01f32)) as f32
                }
            }
        }
        tree
    }

    pub(super) fn generate(&self, rng: &mut Generator) -> Result<Tree, String> {
        let shape = self.sample(rng);
        rng.branches.advance_root(shape.character);
        shape.generate(&mut rng.branches, &mut rng.budget)
    }
}

impl Shape {
    fn generate(&self, state: &mut BranchRandom, budget: &mut usize) -> Result<Tree, String> {
        let before = *budget;
        let mut tree = Tree::default();
        let root = Frame {
            twist: 0.,
            origin: [0.; 3],
            axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
        };
        self.branch(&root, 1., 1, state, &mut tree, budget)?;
        // 00445da0 extends the trunk half a unit below its origin.
        tree.strips.push([0, tree.points.len()]);
        root.ring(self.radius * 1.5, -0.5, self.scale, &mut tree.points);
        if tree
            .points
            .iter()
            .chain(tree.leaves.iter().flatten())
            .flatten()
            .any(|x| !x.is_finite())
        {
            return Err("nonfinite procedural tree position".into());
        }
        tree.branches = before - *budget;
        // Each branch contributes one body and two child slots. A slot
        // becomes either a connector or a leaf; the root adds one strip.
        debug_assert_eq!(tree.strips.len(), 2 * tree.branches);
        debug_assert_eq!(tree.leaves.len(), tree.branches + 1);
        Ok(tree)
    }

    // 00445f50 builds two tapered rings per branch, then recurses on
    // each child independently until the scale or depth limit is reached.
    fn branch(
        &self,
        frame: &Frame,
        size: f32,
        depth: usize,
        state: &mut BranchRandom,
        tree: &mut Tree,
        budget: &mut usize,
    ) -> Result<(), String> {
        charge(budget, 1)?;
        let [a, b] = [1. - f64::from(self.balance), f64::from(self.balance)].map(|weight| {
            let jitter = ((f64::from(state.next()) * 0.3 - 0.1) * f64::from(self.fullness)) as f32;
            (weight.sqrt() + f64::from(jitter)).clamp(0., 1.) as f32
        });
        let lower = tree.points.len();
        frame.ring(self.radius, self.radius, self.scale, &mut tree.points);
        let upper = tree.points.len();
        frame.ring(
            self.radius * a.max(b),
            1. - self.radius,
            self.scale,
            &mut tree.points,
        );
        let twist = frame.twist + self.twist;
        let mut children = [None; 2];
        for (slot, (factor, bend)) in children
            .iter_mut()
            .zip([(a, self.balance), (b, self.balance - 1.)])
        {
            let child = frame.child(twist, bend * self.spread * 90., factor);
            if depth < self.depth && size * factor >= self.cutoff {
                *slot = Some(tree.points.len());
                self.branch(&child, size * factor, depth + 1, state, tree, budget)?;
            } else {
                tree.leaves.push(child.leaf(self.leaf_size, self.scale));
            }
        }
        // 00445f50 appends the body, then B and A connectors after both
        // subtrees. Infer upper/lower ordering from the root in 00445da0.
        tree.strips.push([upper, lower]);
        for child in children.into_iter().rev().flatten() {
            tree.strips.push([child, upper]);
        }
        Ok(())
    }
}

#[test]
fn v51_tree_ranges_depth_and_branch_rings() {
    use crate::slv::Format;
    let tokens = super::tokens(b"clienteffect 'tree' (efbark = bark efleaves = leaf branchsize (.125) scale (16) treedepth (1) fullness (0) twist (30 40))");
    assert!(super::parse_effect(&tokens, Format::V50).tree.is_none());
    let definition = super::parse_effect(&tokens, Format::V51).tree.unwrap();
    let tree = definition.sample(&mut Generator::default());
    assert_eq!(tree.depth, 10);
    assert!((30.0..40.0).contains(&tree.twist));
    let tree = definition.generate(&mut Generator::default()).unwrap();
    let points = tree.positions(&mut 10).unwrap();
    assert_eq!(points.len(), 126);
    assert_eq!(points[0], [2., 0., 2.]);
    assert_eq!(points[6], [2., 0., 14.]);
    assert_eq!(points[120][2], -8.);
    assert!(tree.positions(&mut 9).is_err());
}

#[test]
fn lighting_strips_follow_subtrees_and_close_each_ring() {
    // Both children grow once: sqrt(.45) > cutoff > .55.
    let tokens = super::tokens(b"tree (scale (16) balance (.45) depth (-.05) spread (0))");
    let tree = Definition::parse(&tokens)
        .unwrap()
        .generate(&mut Generator::default())
        .unwrap();
    let p = tree.positions(&mut 3).unwrap();
    let triangles: Vec<_> = tree.triangles().collect();
    assert_eq!(triangles.len(), 72);
    // A, B, parent, B joint, A joint, trunk extension.
    for (strip, [u, l]) in triangles.as_chunks::<12>().0.iter().zip([
        [18, 12],
        [30, 24],
        [6, 0],
        [24, 6],
        [12, 6],
        [0, 36],
    ]) {
        assert_eq!(strip[0], [p[u], p[l], p[u + 1]]);
        assert_eq!(strip[1], [p[l + 1], p[u + 1], p[l]]);
        assert_eq!(strip[10], [p[u + 5], p[l + 5], p[u]]);
        assert_eq!(strip[11], [p[l], p[u], p[l + 5]]);
    }
}

#[test]
fn lighting_leaves_use_terminal_frames_in_child_order() {
    for (settings, half_width) in [("", 16.), ("leafsize (2)", 32.)] {
        let script = format!("tree (scale (16) treedepth (10) spread (0) {settings})");
        let tree = Definition::parse(&super::tokens(script.as_bytes()))
            .unwrap()
            .generate(&mut Generator::default())
            .unwrap();
        let mut leaves = tree.leaves();
        // A reaches the depth limit; each B has zero scale and is
        // emitted as recursion unwinds. None contributes BSP positions.
        let top = 160. + 2. * half_width;
        assert_eq!(
            leaves.next().unwrap(),
            [
                [0., -half_width, 160.],
                [0., half_width, 160.],
                [0., half_width, top],
                [0., -half_width, top],
            ]
        );
        for i in (1..=10).rev() {
            assert_eq!(leaves.next().unwrap(), [[0., 0., i as f32 * 16.]; 4]);
        }
        assert!(leaves.next().is_none());
        assert_eq!(tree.positions(&mut 10).unwrap().len(), 126);
    }
}

#[test]
fn tree_keeps_child_at_exact_cutoff() {
    // 00445f50 stops each child independently on a strict less-than.
    // At depth setting zero the cutoff is 0.5. The second child hits
    // it exactly; the first continues for four levels at sqrt(0.75).
    let tokens = super::tokens(b"tree (balance (.25) depth (0) fullness (0))");
    let tree = Definition::parse(&tokens)
        .unwrap()
        .generate(&mut Generator::default())
        .unwrap();
    assert_eq!(tree.branches, 1 + 4 + 1);
}

#[test]
fn tree_ranges_stop_at_the_first_unconverted_character() {
    let tokens = super::tokens(b"'tree' ( scale (2e1units 25) balance (bad .9) twist '30 40deg' )");
    let parsed = Definition::parse(&tokens).unwrap();
    assert_eq!(
        parsed.0.iter().map(|&(_, a, b)| (a, b)).collect::<Vec<_>>(),
        [(20., 20.), (0.5, 0.5), (30., 40.)]
    );
}

#[test]
fn v51_tree_keyword_table_and_generator() {
    let tokens = super::tokens(b"'tree' { balance = .25 fullness '.75' depth (.5) character (3) }");
    let tree = Definition::parse(&tokens)
        .unwrap()
        .sample(&mut Generator::default());
    assert_eq!((tree.balance, tree.fullness), (0.25, 0.75));
    assert_eq!(tree.cutoff, 0.040625);
    let mut random = BranchRandom(1);
    random.advance_root(tree.character);
    assert_eq!(random.0, 984943658);
    random.next();
    assert_eq!(random.0, 1144108930);
    assert_eq!(split_axis(0.), [0., 1.]);
    assert_eq!(split_axis(-90.), [-1., 0.]);
    assert_eq!(split_axis(32.25), split_axis(392.25));
}

// 004472a0 initializes the double seed to 1. Products in 00448de0 are
// exact integers below 2^53, so modular arithmetic gives the same states.
struct BranchRandom(u64);

impl BranchRandom {
    const MOD: u64 = 2147483647;
    fn advance_root(&mut self, character: u32) {
        // 00447db8 consumes one value, then 00447f30 replaces the root
        // Character times. Skip ahead without an input-sized loop.
        let mut count = character + 1;
        let mut multiplier = 16807;
        while count != 0 {
            if count & 1 != 0 {
                self.0 = self.0 * multiplier % Self::MOD;
            }
            multiplier = multiplier * multiplier % Self::MOD;
            count >>= 1;
        }
    }

    fn next(&mut self) -> f32 {
        self.0 = self.0 * 16807 % Self::MOD;
        (self.0 as f64 / Self::MOD as f64) as f32
    }
}

// 00448e20 tabulates a quarter sine wave at 0.1 degree intervals;
// 00448f30 interpolates neighboring (sin, cos) pairs before normalization.
fn split_axis(twist: f32) -> [f32; 2] {
    let angle = (f64::from(twist) * 10.).rem_euclid(3600.);
    let sample = |i: usize| {
        let j = i % 900;
        let sine = |k: usize| (k as f64 * std::f64::consts::PI / 1800.).sin();
        let (s, c) = (sine(j), sine(900 - j));
        match (i / 900) % 4 {
            0 => [s, c],
            1 => [c, -s],
            2 => [-s, -c],
            _ => [-c, s],
        }
    };
    let a = sample(angle as usize);
    let b = sample(angle as usize + 1);
    let t = angle.fract();
    from_fn(|i| (a[i] * (1. - t) + b[i] * t) as f32)
}

struct Frame {
    twist: f32,
    origin: Vec3,
    axes: [Vec3; 3],
}

impl Frame {
    // 004474f0, 004479c0: the terminal child's Y/Z plane, with its
    // base centered at the origin. Keep even collapsed quads in order.
    fn leaf(&self, size: f32, scale: f32) -> [Vec3; 4] {
        let height = size + size;
        [(-size, 0.), (size, 0.), (size, height), (-size, height)].map(|(y, z)| {
            let delta = self.transform([0., y, z]);
            from_fn(|k| (self.origin[k] + delta[k]) * scale)
        })
    }

    fn transform(&self, [x, y, z]: Vec3) -> Vec3 {
        from_fn(|i| self.axes[0][i] * x + self.axes[1][i] * y + self.axes[2][i] * z)
    }

    fn child(&self, twist: f32, bend: f32, scale: f32) -> Self {
        let [x, y] = split_axis(twist);
        let (s, c) =
            (f64::from(bend) * std::f64::consts::PI * f64::from(1f32 / 180.) * 0.5).sin_cos();
        let k = (s / f64::from(x).hypot(f64::from(y))) as f32;
        let (x, y, w) = (x * k, y * k, c as f32);
        let axes = [
            [1. - 2. * y * y, 2. * x * y, -2. * y * w],
            [2. * x * y, 1. - 2. * x * x, 2. * x * w],
            [2. * y * w, -2. * x * w, 1. - 2. * (x * x + y * y)],
        ]
        .map(|axis| self.transform(axis.map(|v| v * scale)));
        Self {
            twist,
            origin: from_fn(|i| self.origin[i] + self.axes[2][i]),
            axes,
        }
    }

    fn ring(&self, radius: f32, z: f32, scale: f32, out: &mut Vec<Vec3>) {
        // 00447e20, 00446de0: six sides. Omit the coincident UV seam.
        for i in 0..6 {
            let (s, c) = (i as f64 * std::f64::consts::TAU / 6.).sin_cos();
            let (s, c) = (s as f32, c as f32);
            let delta = self.transform([radius * c, radius * s, z]);
            out.push(from_fn(|k| (self.origin[k] + delta[k]) * scale));
        }
    }
}
