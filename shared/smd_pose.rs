//! Rigid SMD transforms shared by ShineMap and ShineNative.
#[derive(Debug, Clone)]
pub struct PoseBone {
    pub parent: Option<usize>,
    pub flags: u32,
    pub base_translation: [f32; 3],
    pub base_rotation: [f32; 3],
}
type Matrix = [f32; 16];
type Components = ([f32; 3], [f32; 3]);
const IDENTITY: Matrix = [
    1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
];

pub(crate) fn mul<const COMPILER: bool>(a: &Matrix, b: &Matrix) -> Matrix {
    let mut out = [0.; 16];
    for c in 0..4 {
        for r in 0..4 {
            out[c * 4 + r] = if COMPILER {
                // 0044fda0 stores once after each x87 dot product.
                let p = |k: usize| f64::from(a[k * 4 + r]) * f64::from(b[c * 4 + k]);
                (match c {
                    0 => p(2) + p(3) + p(0) + p(1),
                    3 => p(0) + p(2) + p(3) + p(1),
                    _ => p(2) + p(3) + p(1) + p(0),
                }) as f32
            } else {
                (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum()
            };
        }
    }
    out
}

/// Components are [Y,Z,X] angles in degrees (200186e0 and 0044a9f0).
pub fn pose_matrices<const COMPILER: bool>(
    bones: &[PoseBone],
    animated: &[Components],
) -> Result<Vec<Matrix>, &'static str> {
    if bones.len() != animated.len() || bones.len() > 64 {
        return Err("invalid pose size");
    }
    fn visit<const COMPILER: bool>(
        i: usize,
        bones: &[PoseBone],
        animated: &[Components],
        result: &mut [Matrix],
        state: &mut [u8],
    ) -> Result<(), &'static str> {
        if state[i] == 2 {
            return Ok(());
        }
        if state[i] == 1 {
            return Err("cyclic pose hierarchy");
        }
        state[i] = 1;
        let bone = &bones[i];
        let mut m = if let Some(parent) = bone.parent {
            if parent >= bones.len() {
                return Err("pose parent out of bounds");
            }
            visit::<COMPILER>(parent, bones, animated, result, state)?;
            result[parent]
        } else {
            IDENTITY
        };
        let (rotation, translation) = animated[i];
        if bone
            .base_translation
            .iter()
            .chain(&bone.base_rotation)
            .chain(&rotation)
            .chain(&translation)
            .any(|x| !x.is_finite())
        {
            return Err("nonfinite pose component");
        }
        if bone.flags & 8 != 0 {
            let mut t = IDENTITY;
            for axis in 0..3 {
                t[12 + axis] = bone.base_translation[axis] + translation[axis];
            }
            m = mul::<COMPILER>(&m, &t);
        }
        let order: &[usize] = match bone.flags & 7 {
            1 => &[0, 1, 2],
            2 => &[2, 0, 1],
            3 => &[1, 2, 0],
            4 => &[2, 1, 0],
            5 => &[0, 2, 1],
            6 => &[1, 0, 2],
            _ => &[],
        };
        for &component in order {
            let degrees = bone.base_rotation[component] + rotation[component];
            let (s, c) = if COMPILER {
                if degrees == 0. {
                    continue;
                }
                // 0044a580: two f32 constants, one rounding before FSIN/FCOS.
                let radians = (f64::from(degrees)
                    * f64::from(std::f32::consts::PI)
                    * f64::from(f32::from_bits(0x3bb60b61))) as f32;
                let (s, c) = f64::from(radians).sin_cos();
                (s as f32, c as f32)
            } else {
                degrees.to_radians().sin_cos()
            };
            let mut r = IDENTITY;
            match component {
                0 => {
                    r[0] = c;
                    r[2] = -s;
                    r[8] = s;
                    r[10] = c;
                }
                1 => {
                    r[0] = c;
                    r[1] = s;
                    r[4] = -s;
                    r[5] = c;
                }
                2 => {
                    r[5] = c;
                    r[6] = s;
                    r[9] = -s;
                    r[10] = c;
                }
                _ => unreachable!(),
            }
            m = mul::<COMPILER>(&m, &r);
        }
        if m.iter().any(|v| !v.is_finite()) {
            return Err("nonfinite pose matrix");
        }
        result[i] = m;
        state[i] = 2;
        Ok(())
    }
    let mut result = vec![IDENTITY; bones.len()];
    let mut state = vec![0; bones.len()];
    for i in 0..bones.len() {
        visit::<COMPILER>(i, bones, animated, &mut result, &mut state)?;
    }
    Ok(result)
}

/// Supported rigid subset of XYZ decomposition. Reject nonrigid matrices.
pub(crate) fn rigid_bind_components(
    m: &Matrix,
    offset: [f32; 3],
    scale: f32,
) -> Option<Components> {
    if m.iter().chain(&offset).any(|x| !x.is_finite()) || !scale.is_finite() {
        return None;
    }
    let columns = [[m[0], m[1], m[2]], [m[4], m[5], m[6]], [m[8], m[9], m[10]]];
    let dot = |a: [f32; 3], b: [f32; 3]| -> f32 { (0..3).map(|i| a[i] * b[i]).sum() };
    for i in 0..3 {
        if (dot(columns[i], columns[i]) - 1.).abs() > 0.002 {
            return None;
        }
        for j in 0..i {
            if dot(columns[i], columns[j]).abs() > 0.002 {
                return None;
            }
        }
    }
    let [a, b, c] = columns;
    let det = a[0] * (b[1] * c[2] - b[2] * c[1]) - b[0] * (a[1] * c[2] - a[2] * c[1])
        + c[0] * (a[1] * b[2] - a[2] * b[1]);
    if (det - 1.).abs() > 0.004 {
        return None;
    }
    let sy = (-m[2]).clamp(-1., 1.);
    let cy = (1. - sy * sy).sqrt();
    let (x, y, z) = if cy < 0.001 {
        (
            (-m[9]).atan2(m[5]).to_degrees(),
            if sy > 0. { 90. } else { -90. },
            0.,
        )
    } else {
        (
            m[6].atan2(m[10]).to_degrees(),
            sy.atan2(cy).to_degrees(),
            m[1].atan2(m[0]).to_degrees(),
        )
    };
    let t = [m[12] + offset[0], m[13] + offset[1], m[14] + offset[2]];
    let pos = [-t[2] * scale, -t[0] * scale, t[1] * scale];
    let rot = [-x, y, -z];
    pos.iter()
        .chain(&rot)
        .all(|v| v.is_finite())
        .then_some((pos, rot))
}
