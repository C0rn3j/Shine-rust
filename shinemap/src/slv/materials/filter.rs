//! v50 LIGHT transmission (00439e10) and BakeTexture decoding (00445730).
use super::{Effect, ResourceArchive, word};

#[derive(Default, Clone, Copy)]
pub(super) struct Settings {
    pub mode: u8,
    pub scale: Option<f32>,
    pub alpha: Option<u8>,
    pub normalize: bool,
    pub per_pixel: bool,
}

impl Settings {
    // Both Layer parsers share the fixed RGBA bytes. Only mode 11
    // exposes the alpha byte to LIGHT. An unknown mode leaves it alone.
    pub(super) fn layer_gen(&mut self, key: &[u8], mode: &[u8], rest: &[&[u8]]) {
        let values = match rest {
            [_, b"(" | b"{", args @ ..] => args,
            _ => &[][..],
        };
        match (key, mode) {
            (b"alphagen", b"fixed") => {
                // With "= Fixed" the numeric scanner sees "Fixed" itself.
                let fallback = if rest.first() == Some(&b"=".as_slice()) {
                    0.
                } else {
                    1.
                };
                let alpha = super::effect_floats(values).next().unwrap_or(fallback);
                // 00442cee truncates and stores only the low byte.
                self.alpha = Some((f64::from(alpha) * 255.) as i64 as u8);
            }
            (
                b"alphagen",
                b"identity"
                | b"object"
                | b"oneminusobject"
                | b"fromclient"
                | b"oneminusfromclient"
                | b"lightingspecular"
                | b"dynlightingspecular"
                | b"portal"
                | b"wave"
                | b"vertdecay"
                | b"timedecay",
            ) => self.alpha = None,
            (b"rgbgen", b"fixed") if self.alpha.is_some() && !values.is_empty() => {
                let alpha = super::effect_floats(values).nth(3).unwrap_or(1.);
                self.alpha = Some((alpha.clamp(0., 1.) * 255.) as u8);
            }
            _ => (),
        }
    }
}

#[derive(Default)]
pub(crate) struct Filter {
    settings: Settings,
    rgb: [f32; 3],
    size: [usize; 2],
    pixels: Vec<[u8; 4]>,
}

impl Filter {
    pub(crate) fn per_pixel(&self) -> bool {
        self.settings.per_pixel
    }

    pub(crate) fn dimension(&self, k: usize) -> f64 {
        self.size[k] as f64
    }
    pub(super) fn load(
        effect: &Effect,
        archive: &ResourceArchive<'_>,
        data: &[u8],
        header: [f32; 3],
        budget: &mut usize,
    ) -> Result<Self, String> {
        let size = [32, 36].map(|i| word(data, i) as usize);
        let rgb = effect
            .color
            .or(effect.fixed)
            .map(|c| c.map(|x| x as f32))
            .unwrap_or(if effect.flare.is_some() && !effect.texture_rgb {
                [1.; 3]
            } else {
                header
            });
        let mut filter = Self {
            settings: effect.filter,
            rgb,
            size,
            pixels: Vec::new(),
        };
        if !effect.filter.per_pixel {
            return Ok(filter);
        }
        filter.pixels = decode_pixels(archive, data, budget)?;
        Ok(filter)
    }
}

pub(super) fn decode_pixels(
    archive: &ResourceArchive<'_>,
    data: &[u8],
    budget: &mut usize,
) -> Result<Vec<[u8; 4]>, String> {
    let size = [32, 36].map(|i| word(data, i) as usize);
    let n = size[0].checked_mul(size[1]).ok_or("STX area overflow")?;
    if n > *budget / 4 {
        return Err("STX pixel budget exceeded".into());
    }
    *budget -= n * 4;
    let offset = word(data, 40) as usize;
    let flags = word(data, 84);
    if offset < 108 || flags & 0x1c00000 != 0 {
        return Err("unsupported LIGHT filter texture layout".into());
    }
    let raw = data.get(offset..).ok_or("invalid STX pixel offset")?;
    let truncated = "truncated STX filter image";
    let pixels = match word(data, 76) {
        0 => {
            let shared;
            let (palette, indices) = if flags & 1 != 0 {
                raw.split_at_checked(1024).ok_or(truncated)?
            } else {
                shared = archive
                    .read(b"Palette", 1024)
                    .map_err(|_| "invalid STX palette")?
                    .filter(|p| p.len() == 1024)
                    .ok_or("missing STX palette")?;
                (shared.as_slice(), raw)
            };
            indices
                .get(..n)
                .ok_or(truncated)?
                .iter()
                .map(|&i| {
                    let p = i as usize * 4;
                    [palette[p + 2], palette[p + 1], palette[p], palette[p + 3]]
                })
                .collect()
        }
        2 => raw
            .get(..n * 3)
            .ok_or(truncated)?
            .as_chunks::<3>()
            .0
            .iter()
            .map(|&[b, g, r]| [r, g, b, 255])
            .collect(),
        3 => raw
            .get(..n * 4)
            .ok_or(truncated)?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[b, g, r, a]| [r, g, b, a])
            .collect(),
        _ => return Err("unsupported STX filter image format".into()),
    };
    Ok(pixels)
}

impl Filter {
    // 0045ec40 truncates the five-by-five window at the image edges.
    // Average raw RGBA first: normalization and opacity are nonlinear.
    pub(crate) fn accurate_factor(&self, texels: [f64; 2]) -> [f32; 3] {
        if !self.per_pixel() || !texels.iter().all(|v| v.is_finite()) {
            return self.factor(texels);
        }
        let [width, height] = self.size;
        let [x, y] = self.wrapped(texels);
        let mut sum = [0f32; 4];
        let mut count = 0;
        for i in x.saturating_sub(2)..(x + 3).min(width) {
            for j in y.saturating_sub(2)..(y + 3).min(height) {
                let pixel = self.pixels[j * width + i];
                for (total, byte) in sum.iter_mut().zip(pixel) {
                    *total = (f64::from(*total) + f64::from(byte) / 255.) as f32;
                }
                count += 1;
            }
        }
        let [r, g, b, a] = sum.map(|v| v / count as f32);
        self.transmission(
            [r, g, b],
            a * (f32::from(self.settings.alpha.unwrap_or(255)) / 255.),
        )
    }

    fn wrapped(&self, texels: [f64; 2]) -> [usize; 2] {
        std::array::from_fn(|k| texels[k].rem_euclid(self.size[k] as f64) as usize % self.size[k])
    }

    pub(crate) fn factor(&self, texels: [f64; 2]) -> [f32; 3] {
        let s = self.settings;
        if s.mode == 0 {
            return [0.; 3];
        }
        let mut rgb = self.rgb;
        let mut alpha = f32::from(s.alpha.unwrap_or(255)) / 255.;
        if s.per_pixel {
            if !texels.iter().all(|v| v.is_finite()) {
                return [0.; 3];
            }
            let [x, y] = self.wrapped(texels);
            let [r, g, b, a] = self.pixels[y * self.size[0] + x];
            rgb = [r, g, b].map(|v| f32::from(v) / 255.);
            alpha *= f32::from(a) / 255.;
        }
        self.transmission(rgb, alpha)
    }

    fn transmission(&self, mut rgb: [f32; 3], alpha: f32) -> [f32; 3] {
        let s = self.settings;
        let peak = rgb.into_iter().fold(0., f32::max);
        if s.normalize && peak > 0. {
            rgb = rgb.map(|c| c / peak);
        }
        let scale = s.scale.unwrap_or(1.);
        let opacity = if s.mode & 2 != 0 {
            1. - (alpha * scale).min(1.)
        } else {
            1.
        };
        if s.mode & 1 != 0 {
            rgb.map(|c| c * scale * opacity)
        } else {
            [opacity; 3]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accurate_filter_truncates_at_edges_before_normalizing() {
        let f = Filter {
            settings: Settings {
                mode: 1,
                per_pixel: true,
                normalize: true,
                ..Default::default()
            },
            size: [8, 8],
            pixels: (0..64).map(|i| [i % 8, i / 8, 6, 255]).collect(),
            ..Default::default()
        };
        for (uv, expected) in [([1.25, 3.5], [0.25, 0.5, 1.]), ([7., 7.], [1.; 3])] {
            for (actual, target) in f.accurate_factor(uv).into_iter().zip(expected) {
                assert!((actual - target).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn wrapped_texels_scale_opacity_and_keep_bright_rgb() {
        let mut f = Filter {
            settings: Settings {
                mode: 3,
                per_pixel: true,
                scale: Some(2.),
                normalize: true,
                ..Default::default()
            },
            size: [2, 1],
            pixels: vec![[255; 4], [30, 60, 0, 0]],
            ..Default::default()
        };
        assert_eq!(f.factor([-0.5, 1.]), [1., 2., 0.]);
        assert_eq!(f.factor([2., -3.]), [0.; 3]);
        assert_eq!(f.factor([f64::NAN, 0.]), [0.; 3]);
        f.settings.mode = 2;
        f.settings.alpha = Some(51);
        assert_eq!(f.factor([0., 0.]), [0.6; 3]);
    }

    #[test]
    fn first_diffuse_layer_owns_alpha() {
        let body = b"shinemap ( lftype = alphacolor ) layer '0' ( map = $lightmap alphagen 'fixed' ( 0.1 ) ) layer '1' ( map = t01/glass alphagen 'fixed' ( 0.5 ) ) layer '2' ( map = t01/fire alphagen 'fixed' ( 1 ) )";
        let effect = super::super::parse_effect(body, crate::slv::Format::V50);
        assert_eq!(effect.filter.mode, 3);
        assert_eq!(effect.image, b"t01/glass");
        assert_eq!(effect.filter.alpha, Some(127));
    }
}
