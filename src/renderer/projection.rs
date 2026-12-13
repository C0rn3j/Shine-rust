//! Shared projection for the experimental world and world-model passes.

pub const WORLD_NEAR: f64 = 1.0;
pub const WORLD_FAR: f64 = 16384.0;

/// Arguments for a symmetric OpenGL frustum. Both passes must use the same
/// depth mapping when they share a depth buffer.
pub fn world_frustum(fov_x: f32, fov_y: f32) -> [f64; 6] {
    let angle = |fov: f32| if fov > 1.0 && fov < 179.0 { fov as f64 } else { 60.0 };
    let x = WORLD_NEAR * (angle(fov_x).to_radians() * 0.5).tan();
    let y = WORLD_NEAR * (angle(fov_y).to_radians() * 0.5).tan();
    [-x, x, -y, y, WORLD_NEAR, WORLD_FAR]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_frustum_keeps_distant_models_inside_world_range() {
        let [left, right, bottom, top, near, far] = world_frustum(90.0, 60.0);
        assert!((left + 1.0).abs() < 1e-12 && (right - 1.0).abs() < 1e-12);
        assert_eq!(bottom, -top);
        assert_eq!(near, 1.0);
        assert_eq!(far, 16384.0);
        assert!(4096.0 < far);
        assert_eq!(world_frustum(f32::NAN, 0.0), world_frustum(60.0, 60.0));
    }
}
