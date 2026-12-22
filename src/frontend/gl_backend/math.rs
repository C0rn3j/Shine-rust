//! Pure-Rust column-major 4×4 matrix math and OpenGL 1.1 matrix stack.

pub type Mat4 = [f32; 16];

pub const IDENTITY: Mat4 = [
    1.0, 0.0, 0.0, 0.0,
    0.0, 1.0, 0.0, 0.0,
    0.0, 0.0, 1.0, 0.0,
    0.0, 0.0, 0.0, 1.0,
];

/// Multiplies two column-major 4×4 matrices (`a * b`).
pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [0.0f32; 16];
    for col in 0..4 {
        for row in 0..4 {
            out[col * 4 + row] = a[row] * b[col * 4]
                + a[4 + row] * b[col * 4 + 1]
                + a[8 + row] * b[col * 4 + 2]
                + a[12 + row] * b[col * 4 + 3];
        }
    }
    out
}

#[cfg(test)]
/// Multiplies a column-major 4×4 matrix by a 4-component column vector.
pub fn mul_vec4(m: &Mat4, v: [f32; 4]) -> [f32; 4] {
    [
        m[0] * v[0] + m[4] * v[1] + m[8] * v[2] + m[12] * v[3],
        m[1] * v[0] + m[5] * v[1] + m[9] * v[2] + m[13] * v[3],
        m[2] * v[0] + m[6] * v[1] + m[10] * v[2] + m[14] * v[3],
        m[3] * v[0] + m[7] * v[1] + m[11] * v[2] + m[15] * v[3],
    ]
}

pub fn translate(x: f32, y: f32, z: f32) -> Mat4 {
    [
        1.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        x,   y,   z,   1.0,
    ]
}

pub fn rotate(angle_deg: f32, x: f32, y: f32, z: f32) -> Mat4 {
    let len = (x * x + y * y + z * z).sqrt();
    if len <= 1e-8 {
        return IDENTITY;
    }
    let (ux, uy, uz) = (x / len, y / len, z / len);
    let (s, c) = angle_deg.to_radians().sin_cos();
    let t = 1.0 - c;
    [
        ux * ux * t + c,      uy * ux * t + uz * s, uz * ux * t - uy * s, 0.0,
        ux * uy * t - uz * s, uy * uy * t + c,      uz * uy * t + ux * s, 0.0,
        ux * uz * t + uy * s, uy * uz * t - ux * s, uz * uz * t + c,      0.0,
        0.0,                  0.0,                  0.0,                  1.0,
    ]
}

pub fn ortho(l: f64, r: f64, b: f64, t: f64, n: f64, f: f64) -> Mat4 {
    let rl = r - l;
    let tb = t - b;
    let fn_ = f - n;
    if rl.abs() <= 1e-12 || tb.abs() <= 1e-12 || fn_.abs() <= 1e-12 {
        return IDENTITY;
    }
    [
        (2.0 / rl) as f32,      0.0,                    0.0,                     0.0,
        0.0,                    (2.0 / tb) as f32,      0.0,                     0.0,
        0.0,                    0.0,                    (-2.0 / fn_) as f32,     0.0,
        (-(r + l) / rl) as f32, (-(t + b) / tb) as f32, (-(f + n) / fn_) as f32, 1.0,
    ]
}

pub fn frustum(l: f64, r: f64, b: f64, t: f64, n: f64, f: f64) -> Mat4 {
    let rl = r - l;
    let tb = t - b;
    let fn_ = f - n;
    if rl.abs() <= 1e-12 || tb.abs() <= 1e-12 || fn_.abs() <= 1e-12 {
        return IDENTITY;
    }
    [
        (2.0 * n / rl) as f32, 0.0,                   0.0,                         0.0,
        0.0,                   (2.0 * n / tb) as f32, 0.0,                         0.0,
        ((r + l) / rl) as f32, ((t + b) / tb) as f32, (-(f + n) / fn_) as f32,    -1.0,
        0.0,                   0.0,                   (-2.0 * f * n / fn_) as f32, 0.0,
    ]
}

/// Computes the inverse of a column-major 4×4 matrix in `f64` using Gauss-Jordan elimination
/// with partial pivoting (handles reflections with `det = -1` and large translations accurately).
pub fn inverse_4x4_f64(m: &Mat4) -> Option<[f64; 16]> {
    // Build row-major augmented matrix [A | I].
    let mut aug = [[0.0f64; 8]; 4];
    for row in 0..4 {
        for col in 0..4 {
            aug[row][col] = f64::from(m[col * 4 + row]);
        }
        aug[row][4 + row] = 1.0;
    }
    for col in 0..4 {
        let mut pivot_row = col;
        let mut pivot_abs = aug[col][col].abs();
        for r in (col + 1)..4 {
            let v = aug[r][col].abs();
            if v > pivot_abs {
                pivot_abs = v;
                pivot_row = r;
            }
        }
        if pivot_abs <= 1e-12 {
            return None;
        }
        if pivot_row != col {
            aug.swap(col, pivot_row);
        }
        let inv_pivot = 1.0 / aug[col][col];
        for c in col..8 {
            aug[col][c] *= inv_pivot;
        }
        for r in 0..4 {
            if r == col {
                continue;
            }
            let factor = aug[r][col];
            if factor != 0.0 {
                for c in col..8 {
                    aug[r][c] -= factor * aug[col][c];
                }
            }
        }
    }
    // Convert right half back to column-major.
    let mut inv = [0.0f64; 16];
    for col in 0..4 {
        for row in 0..4 {
            inv[col * 4 + row] = aug[row][4 + col];
        }
    }
    Some(inv)
}

#[cfg(test)]
pub fn inverse_4x4(m: &Mat4) -> Option<Mat4> {
    inverse_4x4_f64(m).map(|inv| std::array::from_fn(|i| inv[i] as f32))
}

#[cfg(test)]
#[allow(dead_code)]
pub fn transpose_4x4(m: &Mat4) -> Mat4 {
    let mut out = [0.0f32; 16];
    for col in 0..4 {
        for row in 0..4 {
            out[col * 4 + row] = m[row * 4 + col];
        }
    }
    out
}

/// Transforms an object-space clip plane `eq = [A, B, C, D]` into eye space using `(MV^-1)^T * eq`,
/// matching OpenGL 1.1 `glClipPlane` semantics.
pub fn transform_plane_to_eye(mv: &Mat4, eq: [f64; 4]) -> [f32; 4] {
    let Some(inv) = inverse_4x4_f64(mv) else {
        return [eq[0] as f32, eq[1] as f32, eq[2] as f32, eq[3] as f32];
    };
    // Multiply (inv^T) * eq: element (row, col) of inv^T is inv[row * 4 + col] (since inv is col-major).
    let mut out = [0.0f32; 4];
    for row in 0..4 {
        out[row] = (inv[row * 4] * eq[0]
            + inv[row * 4 + 1] * eq[1]
            + inv[row * 4 + 2] * eq[2]
            + inv[row * 4 + 3] * eq[3]) as f32;
    }
    out
}

/// Returns the column-major 3×3 normal matrix: upper-left 3×3 of `(MV^-1)^T`.
pub fn normal_matrix_3x3(mv: &Mat4) -> [f32; 9] {
    let Some(inv) = inverse_4x4_f64(mv) else {
        return [
            1.0, 0.0, 0.0,
            0.0, 1.0, 0.0,
            0.0, 0.0, 1.0,
        ];
    };
    // Column-major 3x3 of transpose(inv): entry (row, col) = inv[row * 4 + col].
    let mut out = [0.0f32; 9];
    for col in 0..3 {
        for row in 0..3 {
            out[col * 3 + row] = inv[row * 4 + col] as f32;
        }
    }
    out
}

pub struct MatrixStack {
    stack: Vec<Mat4>,
}

impl MatrixStack {
    pub fn new(initial_capacity: usize) -> Self {
        let mut stack = Vec::with_capacity(initial_capacity.max(1));
        stack.push(IDENTITY);
        Self { stack }
    }

    pub fn top(&self) -> &Mat4 {
        self.stack.last().unwrap_or(&IDENTITY)
    }

    pub fn load_identity(&mut self) {
        if let Some(top) = self.stack.last_mut() {
            *top = IDENTITY;
        }
    }

    pub fn push(&mut self) {
        let top = *self.top();
        self.stack.push(top);
    }

    pub fn pop(&mut self) {
        if self.stack.len() > 1 {
            self.stack.pop();
        }
    }

    pub fn mult(&mut self, rhs: &Mat4) {
        if let Some(top) = self.stack.last_mut() {
            *top = mul(top, rhs);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_mat4_close(a: &Mat4, b: &Mat4, eps: f32) {
        for i in 0..16 {
            assert!(
                (a[i] - b[i]).abs() <= eps,
                "mat4 mismatch at index {i}: {} vs {} (eps={eps})",
                a[i],
                b[i]
            );
        }
    }

    #[test]
    fn mul_identity_and_associativity() {
        let t = translate(12.0, -5.0, 33.5);
        let r = rotate(47.0, 0.3, 0.7, -0.2);
        let p = frustum(-1.0, 1.0, -0.75, 0.75, 1.0, 1000.0);
        assert_mat4_close(&mul(&IDENTITY, &t), &t, 1e-6);
        assert_mat4_close(&mul(&t, &IDENTITY), &t, 1e-6);
        assert_mat4_close(&mul(&mul(&p, &t), &r), &mul(&p, &mul(&t, &r)), 1e-4);
    }

    #[test]
    fn z_up_to_y_up_rotation() {
        let m = mul(&rotate(-90.0, 1.0, 0.0, 0.0), &translate(0.0, 10.0, 5.0));
        let p = mul_vec4(&m, [1.0, 0.0, 0.0, 1.0]);
        // (1, 10, 5) rotated -90 deg around X -> (1, 5, -10)
        assert!((p[0] - 1.0).abs() < 1e-5);
        assert!((p[1] - 5.0).abs() < 1e-5);
        assert!((p[2] + 10.0).abs() < 1e-5);
        assert!((p[3] - 1.0).abs() < 1e-5);
    }

    #[test]
    fn ortho_maps_corners_to_ndc() {
        let m = ortho(0.0, 640.0, 480.0, 0.0, -1.0, 1.0);
        let top_left = mul_vec4(&m, [0.0, 0.0, 1.0, 1.0]);
        let bot_right = mul_vec4(&m, [640.0, 480.0, -1.0, 1.0]);
        assert!((top_left[0] + 1.0).abs() < 1e-5);
        assert!((top_left[1] - 1.0).abs() < 1e-5);
        assert!((top_left[2] + 1.0).abs() < 1e-5);
        assert!((bot_right[0] - 1.0).abs() < 1e-5);
        assert!((bot_right[1] + 1.0).abs() < 1e-5);
        assert!((bot_right[2] - 1.0).abs() < 1e-5);
    }

    #[test]
    fn frustum_maps_near_and_far_planes() {
        let m = frustum(-2.0, 2.0, -1.5, 1.5, 4.0, 400.0);
        let near_corner = mul_vec4(&m, [2.0, 1.5, -4.0, 1.0]);
        assert!((near_corner[0] / near_corner[3] - 1.0).abs() < 1e-5);
        assert!((near_corner[1] / near_corner[3] - 1.0).abs() < 1e-5);
        assert!((near_corner[2] / near_corner[3] + 1.0).abs() < 1e-5);

        let far_center = mul_vec4(&m, [0.0, 0.0, -400.0, 1.0]);
        assert!((far_center[2] / far_center[3] - 1.0).abs() < 1e-5);
    }

    #[test]
    fn inverse_and_clip_plane_handle_mirror_reflection() {
        // Mirror reflection across plane X = 100 (det = -1), combined with camera rotation & translation.
        let refl: Mat4 = [
            -1.0, 0.0, 0.0, 0.0,
             0.0, 1.0, 0.0, 0.0,
             0.0, 0.0, 1.0, 0.0,
           200.0, 0.0, 0.0, 1.0,
        ];
        let mv = mul(&mul(&rotate(-90.0, 1.0, 0.0, 0.0), &translate(-30.0, 45.0, -12.0)), &refl);
        let inv = inverse_4x4(&mv).expect("reflection MV must be invertible");
        assert_mat4_close(&mul(&mv, &inv), &IDENTITY, 1e-4);

        let plane_obj = [0.6f64, -0.8, 0.0, -42.5];
        let plane_eye = transform_plane_to_eye(&mv, plane_obj);

        let p_obj = [123.0f32, -55.0, 77.0, 1.0];
        let p_eye = mul_vec4(&mv, p_obj);
        let dot_obj = (plane_obj[0] * f64::from(p_obj[0])
            + plane_obj[1] * f64::from(p_obj[1])
            + plane_obj[2] * f64::from(p_obj[2])
            + plane_obj[3]) as f32;
        let dot_eye = plane_eye[0] * p_eye[0]
            + plane_eye[1] * p_eye[1]
            + plane_eye[2] * p_eye[2]
            + plane_eye[3] * p_eye[3];
        assert!((dot_obj - dot_eye).abs() < 1e-3, "dot_obj={dot_obj} vs dot_eye={dot_eye}");
    }

    #[test]
    fn matrix_stack_push_pop_and_underflow_guard() {
        let mut s = MatrixStack::new(8);
        s.mult(&translate(1.0, 2.0, 3.0));
        s.push();
        s.mult(&translate(4.0, 5.0, 6.0));
        assert_mat4_close(s.top(), &translate(5.0, 7.0, 9.0), 1e-6);
        s.pop();
        assert_mat4_close(s.top(), &translate(1.0, 2.0, 3.0), 1e-6);
        s.pop(); // underflow must be a safe no-op
        assert_mat4_close(s.top(), &translate(1.0, 2.0, 3.0), 1e-6);
        s.load_identity();
        assert_mat4_close(s.top(), &IDENTITY, 1e-6);
    }
}
