//! Shared projection and FOV calculations matching `ShineEng.dll` (`ClientCalculateViewFieldOfView`
//! `0x10015940`) and `RendOGL.dll` (`SetPerspectiveProjectionAndViewport`, `BuildViewFrustumSidePlanes`).

use std::f64::consts::PI;

pub const WORLD_NEAR: f64 = 1.0;
pub const WORLD_FAR: f64 = 16384.0;

pub const DEFAULT_HORIZONTAL_FOV: f32 = 90.0;
pub const DEFAULT_ZOOM_FOV: f32 = 22.0;
pub const ENGINE_FOV_MIN: f32 = 1.0;
pub const ENGINE_FOV_MAX: f32 = 160.0;

/// Horizontal and vertical field-of-view angles in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewFov {
    pub x: f32,
    pub y: f32,
}

impl Default for ViewFov {
    fn default() -> Self {
        Self::from_horizontal(DEFAULT_HORIZONTAL_FOV, 4, 3)
    }
}

/// Converts a horizontal FOV angle (degrees) to vertical FOV (degrees) for a viewport,
/// matching `ShineEng::ClientCalculateViewFieldOfView` (`0x10015940`).
pub fn vertical_fov_from_horizontal(fov_x: f32, width: i32, height: i32) -> f32 {
    let w = f64::from(width.max(1));
    let h = f64::from(height.max(1));
    let x = f64::from(if fov_x.is_finite() {
        fov_x.clamp(0.01, 179.0)
    } else {
        DEFAULT_HORIZONTAL_FOV
    });
    let distance = w / (x * (PI / 360.0)).tan();
    (h.atan2(distance) * (360.0 / PI)) as f32
}

/// Converts a vertical FOV angle (degrees) to horizontal FOV (degrees) for an aspect ratio.
pub fn horizontal_fov_from_vertical(fov_y: f32, aspect: f64) -> f32 {
    let y = f64::from(if fov_y.is_finite() {
        fov_y.clamp(0.01, 179.0)
    } else {
        73.739795
    });
    let a = if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        4.0 / 3.0
    };
    (2.0 * ((y * (PI / 360.0)).tan() * a).atan().to_degrees()) as f32
}

impl ViewFov {
    pub fn from_horizontal(fov_x: f32, width: i32, height: i32) -> Self {
        let x = if fov_x.is_finite() {
            fov_x.clamp(0.01, 179.0)
        } else {
            DEFAULT_HORIZONTAL_FOV
        };
        Self {
            x,
            y: vertical_fov_from_horizontal(x, width, height),
        }
    }

    pub fn from_vertical(fov_y: f32, aspect: f64) -> Self {
        let y = if fov_y.is_finite() {
            fov_y.clamp(0.01, 179.0)
        } else {
            73.739795
        };
        Self {
            x: horizontal_fov_from_vertical(y, aspect),
            y,
        }
    }

    pub fn from_vertical_dimensions(fov_y: f32, width: i32, height: i32) -> Self {
        let aspect = f64::from(width.max(1)) / f64::from(height.max(1));
        Self::from_vertical(fov_y, aspect)
    }

    /// Returns `(right, top)` half-extents at `near`, matching
    /// `RendOGL::SetPerspectiveProjectionAndViewport`.
    pub fn frustum_half_extents(self, near: f64) -> (f64, f64) {
        let half_rad = PI / 360.0;
        let x = f64::from(self.x.clamp(0.01, 179.0));
        let y = f64::from(self.y.clamp(0.01, 179.0));
        (near * (x * half_rad).tan(), near * (y * half_rad).tan())
    }

    /// Truncates `(180 - fov) / 2` to whole degrees on each axis, matching
    /// `RendOGL::BuildViewFrustumSidePlanes` (`0x20048dd0`).
    pub fn og_cull_fov(self) -> Self {
        let round = |angle: f32| 180.0 - 2.0 * ((180.0 - angle.clamp(0.01, 179.0)) * 0.5).trunc();
        Self {
            x: round(self.x),
            y: round(self.y),
        }
    }
}

/// Computes `(fov_x, fov_y)` matching `ShineEng::ClientCalculateViewFieldOfView` (`0x10015940`).
#[allow(clippy::too_many_arguments)]
pub fn calculate_view_fov(
    base_horizontal_fov: f32,
    zoom_horizontal_fov: f32,
    zoom_fraction: f32,
    width: i32,
    height: i32,
    submerged: bool,
    intermission: bool,
    time_sec: f64,
) -> ViewFov {
    let mut x = if intermission {
        DEFAULT_HORIZONTAL_FOV
    } else {
        let base = if base_horizontal_fov.is_finite() {
            base_horizontal_fov.clamp(ENGINE_FOV_MIN, ENGINE_FOV_MAX)
        } else {
            DEFAULT_HORIZONTAL_FOV
        };
        let zoom = if zoom_horizontal_fov.is_finite() {
            zoom_horizontal_fov.clamp(ENGINE_FOV_MIN, ENGINE_FOV_MAX)
        } else {
            DEFAULT_ZOOM_FOV
        };
        let t = if zoom_fraction.is_finite() {
            zoom_fraction.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if t == 0.0 {
            base
        } else if t == 1.0 {
            zoom
        } else {
            base + (zoom - base) * t
        }
    };
    let mut y = vertical_fov_from_horizontal(x, width, height);
    if submerged {
        let warp = (time_sec * (0.4 * 2.0 * PI)).sin() as f32;
        x += warp;
        y -= warp;
    } else if intermission {
        let warp = (2.0 * (time_sec * (0.6 * 2.0 * PI)).sin()) as f32;
        x += warp;
        y -= warp;
    }
    ViewFov {
        x: x.clamp(0.01, 179.0),
        y: y.clamp(0.01, 179.0),
    }
}

/// Vertical viewmodel offset when horizontal `v_fov` exceeds 90 degrees,
/// matching `ClientQueueFirstPersonWeaponModel` (`0x10014a80`).
pub fn view_weapon_fov_drop(horizontal_fov: f32) -> f32 {
    if !horizontal_fov.is_finite() {
        return 0.0;
    }
    -(horizontal_fov - 90.0).max(0.0) * 0.2
}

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

    #[test]
    fn horizontal_to_vertical_fov_matches_og_dll() {
        assert!((vertical_fov_from_horizontal(90.0, 1280, 720) - 58.71551).abs() < 0.0001);
        assert!((vertical_fov_from_horizontal(90.0, 800, 600) - 73.73979).abs() < 0.0001);
    }

    #[test]
    fn horizontal_vertical_round_trip() {
        for &(w, h) in &[(800, 600), (1024, 768), (1280, 720), (1600, 900), (2560, 1080)] {
            for fov_x in [50.0, 75.0, 90.0, 110.0, 120.0] {
                let fov_y = vertical_fov_from_horizontal(fov_x, w, h);
                let back = horizontal_fov_from_vertical(fov_y, f64::from(w) / f64::from(h));
                assert!((back - fov_x).abs() < 0.001, "{w}x{h} {fov_x} -> {fov_y} -> {back}");
            }
        }
    }

    #[test]
    fn frustum_half_extents_match_og_projection_scales() {
        let near = 2.0;
        let fov_4_3 = ViewFov::from_horizontal(90.0, 800, 600);
        let (rx, ry) = fov_4_3.frustum_half_extents(near);
        assert!(((near / rx) as f32 - 1.0).abs() < 1e-6);
        assert!(((near / ry) as f32 - 4.0 / 3.0).abs() < 1e-5);

        let fov_16_9 = ViewFov::from_horizontal(90.0, 1280, 720);
        let (rx, ry) = fov_16_9.frustum_half_extents(near);
        assert!(((near / rx) as f32 - 1.0).abs() < 1e-6);
        assert!(((near / ry) as f32 - 16.0 / 9.0).abs() < 1e-5);
    }

    #[test]
    fn calculate_view_fov_covers_zoom_clamp_and_warps() {
        let normal = calculate_view_fov(90.0, 22.0, 0.0, 1600, 900, false, false, 1.0);
        assert_eq!(normal.x, 90.0);
        assert!((normal.y - 58.71551).abs() < 0.0001);

        let mid = calculate_view_fov(90.0, 22.0, 0.5, 1600, 900, false, false, 1.0);
        assert!((mid.x - 56.0).abs() < 0.0001);

        let zoomed = calculate_view_fov(90.0, 22.0, 1.0, 1600, 900, false, false, 1.0);
        assert_eq!(zoomed.x, 22.0);
        assert!((zoomed.y - vertical_fov_from_horizontal(22.0, 1600, 900)).abs() < 0.0001);

        let clamped_low = calculate_view_fov(-10.0, -5.0, 0.0, 800, 600, false, false, 0.0);
        assert_eq!(clamped_low.x, ENGINE_FOV_MIN);
        let clamped_high = calculate_view_fov(200.0, 200.0, 1.0, 800, 600, false, false, 0.0);
        assert_eq!(clamped_high.x, ENGINE_FOV_MAX);

        // At t = 0.625s: 0.4 * 0.625 = 0.25 cycles -> sin(pi/2) = +1.0
        let t_sub = 0.625;
        let sub = calculate_view_fov(90.0, 22.0, 0.0, 800, 600, true, false, t_sub);
        let base_y = vertical_fov_from_horizontal(90.0, 800, 600);
        assert!((sub.x - 91.0).abs() < 1e-4);
        assert!((sub.y - (base_y - 1.0)).abs() < 1e-4);

        // Intermission forces 90 deg horizontal even if custom FOV/zoom set, with 2*sin(0.6*2pi*t)
        let t_int = 1.0 / (4.0 * 0.6);
        let inter = calculate_view_fov(115.0, 22.0, 1.0, 800, 600, false, true, t_int);
        assert!((inter.x - 92.0).abs() < 1e-4);
        assert!((inter.y - (base_y - 2.0)).abs() < 1e-4);

        // Underwater warp takes precedence over intermission warp.
        let both = calculate_view_fov(115.0, 22.0, 1.0, 800, 600, true, true, t_sub);
        assert!((both.x - 91.0).abs() < 1e-4);
        assert!((both.y - (base_y - 1.0)).abs() < 1e-4);
    }

    #[test]
    fn og_cull_fov_truncates_half_angle_difference() {
        let fov = ViewFov { x: 90.0, y: 73.73979 };
        let cull = fov.og_cull_fov();
        // (180 - 73.73979) * 0.5 = 53.1301 -> trunc 53 -> 180 - 106 = 74.0
        assert_eq!(cull.x, 90.0);
        assert_eq!(cull.y, 74.0);
    }

    #[test]
    fn view_weapon_fov_drop_matches_shine_eng() {
        assert_eq!(view_weapon_fov_drop(75.0), 0.0);
        assert_eq!(view_weapon_fov_drop(90.0), 0.0);
        assert!((view_weapon_fov_drop(100.0) + 2.0).abs() < 1e-6);
        assert_eq!(view_weapon_fov_drop(f32::NAN), 0.0);
    }
}
