//! Selected x87 operations where cancellation or float storage makes the
//! eleven extra significand bits observable in the compiled level.
#[derive(Clone, Copy)]
pub(crate) struct Wide(pub f64, pub f64);

// Both v51 brush clipping (0046cc18..0046cc59) and LIGHT (0045c990..
// 0045c9c4) spill the fraction, then keep the subtraction, product and
// sum in x87 registers until the float store.
pub(crate) fn winding_coordinate(a: f64, b: f64, fraction: f64) -> f64 {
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

impl Wide {
    pub fn rounded(hi: f64, lo: f64) -> Self {
        let sum = hi + lo;
        if sum == 0. {
            return Self(0., 0.);
        }
        let remainder = (hi - sum) + lo;
        let binade = f64::from_bits(sum.abs().to_bits() & (0x7ff << 52));
        let mut step = binade * 2f64.powi(-63);
        if sum.abs() == binade && remainder * sum < 0. {
            step *= 0.5;
        }
        Self(sum, (remainder / step).round_ties_even() * step)
    }

    pub fn add(self, rhs: Self) -> Self {
        let sum = self.0 + rhs.0;
        let b = sum - self.0;
        let error = (self.0 - (sum - b)) + (rhs.0 - b);
        Self::rounded(sum, error + (self.1 + rhs.1))
    }

    pub fn mul(self, rhs: f64) -> Self {
        let product = self.0 * rhs;
        Self::rounded(product, self.0.mul_add(rhs, -product) + self.1 * rhs)
    }

    pub fn sqrt(self) -> Self {
        let root = self.0.sqrt();
        if root == 0. {
            return Self(0., 0.);
        }
        Self::rounded(root, ((-root).mul_add(root, self.0) + self.1) / (2. * root))
    }

    pub fn stored(self) -> f64 {
        // Avoid double rounding when the high part is itself a midpoint.
        let rounded = self.0 as f32;
        let neighbor = if self.0 > f64::from(rounded) {
            rounded.next_up()
        } else {
            rounded.next_down()
        };
        if self.0 == (f64::from(rounded) + f64::from(neighbor)) * 0.5
            && self.1 * (f64::from(neighbor) - self.0) > 0.
        {
            return f64::from(neighbor);
        }
        f64::from(rounded)
    }
}
