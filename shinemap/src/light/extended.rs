//! x87 arithmetic for grid lighting, v51 radiosity and volume seams.
//! Both versions keep the red accumulators in x87 registers (0043ce43 / 0043eb6a).
//! A tiny error near a float midpoint can change the stored peak and
//! therefore the result of the subsequent 255/peak normalization.
use super::Point;
use crate::extended::Wide;

// 0045c990 spills the fraction, then 0045c9b7..0045c9c4 keeps the
// subtraction, product and sum in x87 registers until the float store.
pub(super) fn winding_coordinate(a: f64, b: f64, fraction: f64) -> f64 {
    let value = a + fraction * (b - a);
    // At a normal f32 midpoint the 29 discarded bits are 100...0.
    // Recover the residual only on that rare path through the clipper.
    if value.to_bits() & 0x1fff_ffff != 0x1000_0000 {
        return f64::from(value as f32);
    }
    let delta = Wide(b, 0.).add(Wide(-a, 0.));
    Wide(a, 0.).add(delta.mul(fraction)).stored()
}

#[test]
fn winding_intersection_keeps_the_residual_at_a_float_midpoint() {
    // PONR water patch 35, pixel (11,4), last edge of the fifth cut.
    let a = -2186.87060546875;
    let b = -2186.93408203125;
    let t = f64::from(1f32 / 520.);
    assert_eq!(f64::from((a + t * (b - a)) as f32), a);
    assert_eq!(winding_coordinate(a, b, t), -2186.870849609375);
}

pub(super) fn near_midpoint(red: f64, count: usize) -> bool {
    if red <= 255. || count == 0 || !red.is_finite() {
        return false;
    }
    let rounded = red as f32;
    let neighbor = if red > f64::from(rounded) {
        rounded.next_up()
    } else {
        rounded.next_down()
    };
    let midpoint = (f64::from(rounded) + f64::from(neighbor)) * 0.5;
    (red - midpoint).abs() <= red * f64::EPSILON * (count + 8) as f64
}

// 00463c1d multiplies two stored floats before applying the double
// constant 0.05. Its small positive error survives until the power spill.
// The per-bounce factor of two is exact and folded into point_scale.
pub(super) fn bounce_power(point_scale: f64, magnitude: f32, area: f64) -> f64 {
    let numerator = Wide(point_scale * f64::from(magnitude), 0.).mul(0.05);
    let quotient = numerator.0 / area;
    let residual = (-quotient).mul_add(area, numerator.0) + numerator.1;
    Wide::rounded(quotient, residual / area).stored()
}

#[test]
fn bounce_power_keeps_the_residual_at_a_float_midpoint() {
    // ht_dm2, LMResolution=64, second bounce from texel 40870.
    let magnitude = 1_707_919_515_058_176_f32;
    let midpoint = 187.5 * f64::from(magnitude) / 2048.;
    assert_eq!(
        bounce_power(3750., magnitude, 2048.),
        f64::from((midpoint as f32).next_up())
    );
}

// 0045ddbf multiplies by two double constants in x87 registers.
// Their sum is slightly below one, significant at f32 midpoints.
pub(super) fn seam(local: f64, neighbor: f64) -> f64 {
    Wide(local, 0.)
        .mul(0.3)
        .add(Wide(neighbor, 0.).mul(0.7))
        .stored()
}

#[test]
fn seam_rounding_preserves_the_blue_peak_before_red_normalization() {
    // ht_dm2 surface 1965 at (3, 2), Wine 0045ea94.
    let blue = seam(287.7324523925781, 287.726806640625);
    assert_eq!(blue, 287.7284851074219);
    assert_eq!(super::scaled_red(115.09140014648438, blue, true), 102);
}

pub(super) fn ambient_red(ambient: f64, sum: Point, lights: &[(Point, Point)], v51: bool) -> f64 {
    let [x, y, z] = sum;
    let squared = Wide(x * x, 0.).add(Wide(y * y, 0.)).add(Wide(z * z, 0.));
    let root = squared.0.sqrt();
    let inv = if root == 0. {
        Wide(0., 0.)
    } else {
        let length = Wide::rounded(
            root,
            ((-root).mul_add(root, squared.0) + squared.1) / (2. * root),
        );
        let q = length.0.recip();
        Wide::rounded(q, ((-q).mul_add(length.0, 1.) - q * length.1) * q)
    };
    let (x, y, z) = (inv.mul(x).stored(), inv.mul(y).stored(), inv.mul(z));
    // 0043ea7f spills all three components before the contribution loop.
    let z = if v51 { Wide(z.stored(), 0.) } else { z };
    let mut indirect = Wide(ambient, 0.);
    let mut direct = Wide(0., 0.);
    for &([dx, dy, dz], [red, _, _]) in lights {
        let mut weight = Wide(x * dx, 0.).add(Wide(y * dy, 0.)).add(z.mul(dz));
        if weight.0 < 0. {
            weight = Wide(0., 0.);
        }
        direct = direct.add(weight.mul(red));
        let rest = Wide(1., 0.).add(Wide(-weight.0, -weight.1));
        indirect = indirect.add(rest.mul(0.25 * red));
    }
    indirect.add(direct.mul(0.25)).stored()
}

#[test]
fn residual_selects_the_float_at_a_saturated_grid_midpoint() {
    let mid = 483.66835021972656;
    let step = 2f64.powi(-55);
    assert!(near_midpoint(mid - 2. * f64::EPSILON * mid, 245));
    assert!(!near_midpoint(mid + 0.000001, 245));
    let low = Wide::rounded(mid, step * 0.5).stored();
    let high = Wide::rounded(mid, step * 2.).stored();
    assert_eq!(low, 483.6683349609375);
    assert_eq!(high, 483.6683654785156);
    assert_eq!(super::scaled_red(low, low, true), 255);
    assert_eq!(super::scaled_red(high, high, true), 254);
}
