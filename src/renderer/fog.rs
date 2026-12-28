//! T00_fog has a 256×32 logical image and a square GPU texture.
pub const WIDTH: usize = 256;
pub const HEIGHT: usize = 32;

pub fn generate_fog_rgba() -> Vec<u8> {
    let mut pixels = vec![255; WIDTH * HEIGHT * 4];
    for y in 0..HEIGHT {
        let t = (y as f64 + 0.5) / 32.0;
        for x in 0..WIDTH {
            // The input is first rounded to float by the caller.
            let s = ((x as f64 + 0.5) / 256.0) as f32 as f64;
            let mut factor = s - 1.0 / 512.0;
            if factor < 0.0 || t < 1.0 / 32.0 {
                factor = 0.0;
            } else {
                if t < 31.0 / 32.0 {
                    factor *= (t - 1.0 / 32.0) * (32.0 / 30.0);
                }
                factor = (factor * 8.0).min(1.0);
            }
            // x87 ftol truncates toward zero after multiplication by -255;
            // the stored table consists of float32 pow(index / 255, 0.5).
            let index = (factor * 255.0) as usize;
            let table_value = ((index as f64 / 255.0).sqrt()) as f32;
            pixels[(y * WIDTH + x) * 4 + 3] = (table_value as f64 * 255.0) as u8;
        }
    }
    pixels
}

pub(crate) fn upload_pixels() -> Vec<[u8; 4]> {
    let pixels = generate_fog_rgba();
    super::resize_square(pixels.as_chunks::<4>().0, WIDTH, HEIGHT, WIDTH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fog_upload_matches_rendogl_readback() {
        let pixels = upload_pixels();
        assert_eq!(pixels.len(), 256 * 256);
        // FNV-1a of the original level-zero RGBA readback, including interpolated rows.
        let hash = pixels.as_flattened().iter().fold(0x811c9dc5u32, |h, &b| {
            (h ^ u32::from(b)).wrapping_mul(0x01000193)
        });
        assert_eq!(hash, 0xeb1ac0c1);
    }
    #[test]
    fn image_layout_and_edges() {
        let image = generate_fog_rgba();
        assert_eq!(image.len(), WIDTH * HEIGHT * 4);
        assert!(image.chunks_exact(4).all(|p| p[..3] == [255, 255, 255]));
        assert!(image[..WIDTH * 4].chunks_exact(4).all(|p| p[3] == 0));
        assert_eq!(image[((HEIGHT - 1) * WIDTH) * 4 + 3], 0);
        assert_eq!(image[(WIDTH * HEIGHT - 1) * 4 + 3], 255);
        for row in image.chunks_exact(WIDTH * 4) {
            assert!(row.chunks_exact(4).map(|p| p[3]).collect::<Vec<_>>().windows(2).all(|p| p[0] <= p[1]));
        }
    }
}
