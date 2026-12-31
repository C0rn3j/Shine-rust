use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use super::{Sdl3Window, settings::native_progress_dir};
use crate::frontend::gl_backend::{GL_RGBA, GL_UNSIGNED_BYTE, glGetError, glReadPixels};

impl Sdl3Window {
    pub(super) fn capture_pending_screenshot(&mut self) {
        if !std::mem::take(&mut self.screenshot_pending) {
            return;
        }
        let message = match self.capture_screenshot() {
            Ok(path) => format!("Saved screenshot: {}", path.display()),
            Err(error) => format!("Screenshot failed: {error}"),
        };
        self.push_console_line(message);
    }

    fn capture_screenshot(&self) -> io::Result<PathBuf> {
        let dir = native_progress_dir().and_then(|p| p.parent().map(|d| d.join("Screenshots")))
            .ok_or_else(|| io::Error::other("no user data directory"))?;
        let (x, y, w, h) = unsafe { self.game_viewport_pixels() };
        if !(1..=65535).contains(&w) || !(1..=65535).contains(&h) {
            return Err(io::Error::other("invalid TGA dimensions"));
        }
        let bytes = (w as usize).checked_mul(h as usize).and_then(|n| n.checked_mul(4))
            .ok_or_else(|| io::Error::other("framebuffer too large"))?;
        let mut pixels = Vec::<u8>::new();
        pixels.try_reserve_exact(bytes).map_err(io::Error::other)?;
        pixels.resize(bytes, 0);
        // RGBA keeps rows aligned even for odd-width windows.
        unsafe {
            glReadPixels(x, y, w, h, GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_mut_ptr().cast());
            let error = glGetError();
            if error != 0 {
                return Err(io::Error::other(format!("OpenGL error {error:#x}")));
            }
        }
        save_tga(&dir, w as u16, h as u16, &pixels)
    }
}

fn save_tga(dir: &Path, width: u16, height: u16, rgba: &[u8]) -> io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    for index in 0..100 {
        let path = dir.join(format!("Shine{index:02}.tga"));
        let file = match File::create_new(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let result = write_tga(BufWriter::new(file), width, height, rgba);
        if let Err(e) = result {
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
        super::settings::sync_web_storage();
        return Ok(path);
    }
    Err(io::Error::other("all 100 screenshot slots are occupied"))
}

fn write_tga(mut out: impl Write, width: u16, height: u16, rgba: &[u8]) -> io::Result<()> {
    // Uncompressed true color, bottom-left origin like OpenGL.
    let mut header = [0u8; 18];
    header[2] = 2;
    header[12..14].copy_from_slice(&width.to_le_bytes());
    header[14..16].copy_from_slice(&height.to_le_bytes());
    header[16] = 24;
    out.write_all(&header)?;
    for pixel in rgba.chunks_exact(4) {
        out.write_all(&[pixel[2], pixel[1], pixel[0]])?;
    }
    out.flush()
}

#[test]
fn screenshot_preserves_bottom_up_rows_and_writes_24_bit_bgr() {
    let mut bytes = Vec::new();
    write_tga(&mut bytes, 1, 2, &[1, 2, 3, 4, 5, 6, 7, 8]).unwrap();
    assert_eq!(bytes[2], 2);
    assert_eq!(&bytes[12..], &[1, 0, 2, 0, 24, 0, 3, 2, 1, 7, 6, 5]);
}
