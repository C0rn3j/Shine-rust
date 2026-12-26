//! Selected x87 operations where cancellation or float storage makes the
//! eleven extra significand bits observable in the compiled level.
#[derive(Clone, Copy)]
pub(crate) struct Wide(pub f64, pub f64);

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
