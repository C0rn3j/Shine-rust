//! Pure-Rust RIFF/AVI demuxer and Cinepak (`cvid`) + PCM audio decoder
//! for *Hired Team: Trial* intro/outro movies (`intronmg.avi`, `introhtt.avi`, `outrohtt.avi`).

use std::path::Path;

#[derive(Debug, Clone)]
pub struct AviVideoStream {
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub frame_count: usize,
}

#[derive(Debug, Clone)]
pub struct AviAudioStream {
    pub sample_rate: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub pcm_bytes: Vec<u8>,
}

pub struct AviMovie {
    pub video: AviVideoStream,
    pub audio: Option<AviAudioStream>,
    video_chunks: Vec<(usize, usize)>,
    raw: Vec<u8>,
    cinepak: CinepakDecoder,
}

impl AviMovie {
    pub fn open(path: &Path) -> Result<Self, String> {
        let raw = std::fs::read(path)
            .map_err(|e| format!("failed to read AVI {}: {e}", path.display()))?;
        Self::from_bytes(raw)
    }

    pub fn from_bytes(raw: Vec<u8>) -> Result<Self, String> {
        if raw.len() < 12 || &raw[0..4] != b"RIFF" || &raw[8..12] != b"AVI " {
            return Err("not a RIFF AVI file".to_string());
        }

        let mut width = 0u32;
        let mut height = 0u32;
        let mut fps_num = 25u32;
        let mut fps_den = 1u32;
        let mut microsec_per_frame = 40_000u32;
        let mut video_fcc = [0u8; 4];

        let mut audio_sample_rate = 0u32;
        let mut audio_channels = 0u16;
        let mut audio_bits = 0u16;
        let mut audio_pcm = Vec::new();
        let mut video_chunks = Vec::new();

        let mut current_stream_is_video = false;
        let mut current_stream_is_audio = false;

        let mut pos = 12usize;
        let riff_end = (12usize.max(8 + le_u32(&raw, 4) as usize)).min(raw.len());

        // Iterative RIFF/LIST stack: (end_offset, is_movi)
        let mut stack: Vec<(usize, bool)> = vec![(riff_end, false)];
        while let Some(&(end, in_movi)) = stack.last() {
            if pos + 8 > end {
                stack.pop();
                continue;
            }
            let fourcc = &raw[pos..pos + 4];
            let size = le_u32(&raw, pos + 4) as usize;
            let data_start = pos + 8;
            let data_end = data_start.saturating_add(size).min(end);
            let next_pos = data_end + (size & 1);

            if fourcc == b"LIST" && data_start + 4 <= data_end {
                let list_type = &raw[data_start..data_start + 4];
                pos = data_start + 4;
                stack.push((data_end.min(end), in_movi || list_type == b"movi"));
                if next_pos > data_end && stack.len() >= 2 {
                    // Padding after LIST is handled when parent continues, but since
                    // data_end is bounded, we advance pos inside LIST.
                }
                continue;
            }

            if in_movi {
                if fourcc == b"00dc" || fourcc == b"00db" {
                    video_chunks.push((data_start, data_end));
                } else if fourcc == b"01wb" && data_end > data_start {
                    audio_pcm.extend_from_slice(&raw[data_start..data_end]);
                }
            } else if fourcc == b"avih" && data_end - data_start >= 40 {
                microsec_per_frame = le_u32(&raw, data_start);
                width = le_u32(&raw, data_start + 32);
                height = le_u32(&raw, data_start + 36);
            } else if fourcc == b"strh" && data_end - data_start >= 28 {
                let fcc_type = &raw[data_start..data_start + 4];
                current_stream_is_video = fcc_type == b"vids";
                current_stream_is_audio = fcc_type == b"auds";
                if current_stream_is_video {
                    let scale = le_u32(&raw, data_start + 20);
                    let rate = le_u32(&raw, data_start + 24);
                    if scale > 0 && rate > 0 {
                        fps_den = scale;
                        fps_num = rate;
                    } else if microsec_per_frame > 0 {
                        fps_num = 1_000_000;
                        fps_den = microsec_per_frame;
                    }
                }
            } else if fourcc == b"strf" {
                if current_stream_is_video && data_end - data_start >= 20 {
                    let w = le_u32(&raw, data_start + 4);
                    let h = le_u32(&raw, data_start + 8);
                    if w > 0 && h > 0 {
                        width = w;
                        height = h;
                    }
                    video_fcc.copy_from_slice(&raw[data_start + 16..data_start + 20]);
                } else if current_stream_is_audio && data_end - data_start >= 16 {
                    let format_tag = le_u16(&raw, data_start);
                    if format_tag == 1 {
                        audio_channels = le_u16(&raw, data_start + 2);
                        audio_sample_rate = le_u32(&raw, data_start + 4);
                        audio_bits = le_u16(&raw, data_start + 14);
                    }
                }
            }

            pos = next_pos;
        }

        if width == 0 || height == 0 || video_chunks.is_empty() {
            return Err("AVI has no video frames".to_string());
        }
        if !video_fcc.eq_ignore_ascii_case(b"cvid") {
            return Err(format!(
                "unsupported AVI video codec {:?}",
                String::from_utf8_lossy(&video_fcc)
            ));
        }

        let audio = if audio_sample_rate > 0 && audio_channels > 0 && audio_bits == 16 && !audio_pcm.is_empty() {
            Some(AviAudioStream {
                sample_rate: audio_sample_rate,
                channels: audio_channels,
                bits_per_sample: audio_bits,
                pcm_bytes: audio_pcm,
            })
        } else {
            None
        };

        let frame_count = video_chunks.len();
        Ok(Self {
            video: AviVideoStream {
                width,
                height,
                fps_num,
                fps_den,
                frame_count,
            },
            audio,
            video_chunks,
            raw,
            cinepak: CinepakDecoder::new(width as usize, height as usize),
        })
    }

    pub fn frame_duration_secs(&self) -> f64 {
        self.video.fps_den as f64 / self.video.fps_num.max(1) as f64
    }

    pub fn decode_frame_rgba(&mut self, index: usize) -> Result<&[u8], String> {
        let &(start, end) = self
            .video_chunks
            .get(index)
            .ok_or_else(|| format!("frame index {index} out of range"))?;
        self.cinepak.decode_frame(&self.raw[start..end])?;
        Ok(&self.cinepak.rgba)
    }
}

#[derive(Clone, Copy, Default)]
struct CodebookEntry {
    y: [u8; 4],
    u: i8,
    v: i8,
}

#[derive(Clone)]
struct StripCodebooks {
    v4: [CodebookEntry; 256],
    v1: [CodebookEntry; 256],
}

impl Default for StripCodebooks {
    fn default() -> Self {
        Self {
            v4: [CodebookEntry::default(); 256],
            v1: [CodebookEntry::default(); 256],
        }
    }
}

struct CinepakDecoder {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
    strips: Vec<StripCodebooks>,
}

impl CinepakDecoder {
    fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            rgba: vec![0u8; width * height * 4],
            strips: Vec::new(),
        }
    }

    fn decode_frame(&mut self, data: &[u8]) -> Result<(), String> {
        if data.len() < 10 {
            return Err("truncated Cinepak frame header".to_string());
        }
        let strip_count = be_u16(data, 8) as usize;
        if self.strips.len() < strip_count {
            self.strips.resize(strip_count, StripCodebooks::default());
        }

        let mut pos = 10usize;
        let mut prev_y1 = 0usize;
        for strip_idx in 0..strip_count {
            if pos + 12 > data.len() {
                break;
            }
            let strip_size = (be_u24(data, pos + 1) as usize).max(12);
            let mut y0 = be_u16(data, pos + 4) as usize;
            let x0 = be_u16(data, pos + 6) as usize;
            let mut y1 = be_u16(data, pos + 8) as usize;
            let x1 = (be_u16(data, pos + 10) as usize).min(self.width);

            if y0 == 0 {
                y0 = prev_y1;
                y1 = prev_y1 + y1;
            }
            y1 = y1.min(self.height);
            prev_y1 = y1;

            let strip_end = pos.saturating_add(strip_size).min(data.len());
            if strip_idx > 0 && data[0] & 1 == 0 {
                self.strips[strip_idx] = self.strips[strip_idx - 1].clone();
            }

            let mut cpos = pos + 12;
            while cpos + 4 <= strip_end {
                let chunk_id = data[cpos];
                let chunk_size = (be_u24(data, cpos + 1) as usize).max(4);
                let chunk_end = cpos.saturating_add(chunk_size).min(strip_end);
                let payload = &data[cpos + 4..chunk_end];

                match chunk_id {
                    0x20 => decode_codebook_12bit_full(payload, &mut self.strips[strip_idx].v4),
                    0x21 => decode_codebook_12bit_partial(payload, &mut self.strips[strip_idx].v4),
                    0x22 => decode_codebook_12bit_full(payload, &mut self.strips[strip_idx].v1),
                    0x23 => decode_codebook_12bit_partial(payload, &mut self.strips[strip_idx].v1),
                    0x24 => decode_codebook_8bit_full(payload, &mut self.strips[strip_idx].v4),
                    0x25 => decode_codebook_8bit_partial(payload, &mut self.strips[strip_idx].v4),
                    0x26 => decode_codebook_8bit_full(payload, &mut self.strips[strip_idx].v1),
                    0x27 => decode_codebook_8bit_partial(payload, &mut self.strips[strip_idx].v1),
                    0x30 => decode_vectors_intra(
                        payload,
                        &self.strips[strip_idx],
                        x0,
                        y0,
                        x1,
                        y1,
                        self.width,
                        &mut self.rgba,
                    ),
                    0x31 => decode_vectors_inter(
                        payload,
                        &self.strips[strip_idx],
                        x0,
                        y0,
                        x1,
                        y1,
                        self.width,
                        &mut self.rgba,
                    ),
                    0x32 => decode_vectors_all_v1(
                        payload,
                        &self.strips[strip_idx],
                        x0,
                        y0,
                        x1,
                        y1,
                        self.width,
                        &mut self.rgba,
                    ),
                    _ => {}
                }

                cpos = chunk_end;
            }

            pos = strip_end;
        }
        Ok(())
    }
}

fn decode_codebook_12bit_full(payload: &[u8], book: &mut [CodebookEntry; 256]) {
    let count = (payload.len() / 6).min(256);
    for (i, chunk) in payload.chunks_exact(6).take(count).enumerate() {
        book[i] = CodebookEntry {
            y: [chunk[0], chunk[1], chunk[2], chunk[3]],
            u: chunk[4] as i8,
            v: chunk[5] as i8,
        };
    }
}

fn decode_codebook_12bit_partial(payload: &[u8], book: &mut [CodebookEntry; 256]) {
    let mut pos = 0usize;
    let mut idx = 0usize;
    while idx < 256 && pos + 4 <= payload.len() {
        let mask = be_u32(payload, pos);
        pos += 4;
        for bit in 0..32 {
            if idx >= 256 {
                break;
            }
            if (mask & (0x8000_0000 >> bit)) != 0 {
                if pos + 6 > payload.len() {
                    return;
                }
                book[idx] = CodebookEntry {
                    y: [payload[pos], payload[pos + 1], payload[pos + 2], payload[pos + 3]],
                    u: payload[pos + 4] as i8,
                    v: payload[pos + 5] as i8,
                };
                pos += 6;
            }
            idx += 1;
        }
    }
}

fn decode_codebook_8bit_full(payload: &[u8], book: &mut [CodebookEntry; 256]) {
    let count = (payload.len() / 4).min(256);
    for (i, chunk) in payload.chunks_exact(4).take(count).enumerate() {
        book[i] = CodebookEntry {
            y: [chunk[0], chunk[1], chunk[2], chunk[3]],
            u: 0,
            v: 0,
        };
    }
}

fn decode_codebook_8bit_partial(payload: &[u8], book: &mut [CodebookEntry; 256]) {
    let mut pos = 0usize;
    let mut idx = 0usize;
    while idx < 256 && pos + 4 <= payload.len() {
        let mask = be_u32(payload, pos);
        pos += 4;
        for bit in 0..32 {
            if idx >= 256 {
                break;
            }
            if (mask & (0x8000_0000 >> bit)) != 0 {
                if pos + 4 > payload.len() {
                    return;
                }
                book[idx] = CodebookEntry {
                    y: [payload[pos], payload[pos + 1], payload[pos + 2], payload[pos + 3]],
                    u: 0,
                    v: 0,
                };
                pos += 4;
            }
            idx += 1;
        }
    }
}

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    mask: u32,
    bits_left: u8,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            mask: 0,
            bits_left: 0,
        }
    }

    fn next_bit(&mut self) -> Option<bool> {
        if self.bits_left == 0 {
            if self.pos + 4 > self.data.len() {
                return None;
            }
            self.mask = be_u32(self.data, self.pos);
            self.pos += 4;
            self.bits_left = 32;
        }
        let bit = (self.mask & 0x8000_0000) != 0;
        self.mask <<= 1;
        self.bits_left -= 1;
        Some(bit)
    }

    fn next_byte(&mut self) -> Option<u8> {
        let b = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }
}

fn decode_vectors_intra(
    payload: &[u8],
    cb: &StripCodebooks,
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
    stride: usize,
    rgba: &mut [u8],
) {
    let mut reader = BitReader::new(payload);
    let mut y = y0;
    while y < y1 {
        let mut x = x0;
        while x < x1 {
            let Some(is_v4) = reader.next_bit() else {
                return;
            };
            if is_v4 {
                let (Some(i0), Some(i1), Some(i2), Some(i3)) = (
                    reader.next_byte(),
                    reader.next_byte(),
                    reader.next_byte(),
                    reader.next_byte(),
                ) else {
                    return;
                };
                draw_v4(rgba, stride, x, y, x1, y1, cb, [i0, i1, i2, i3]);
            } else {
                let Some(idx) = reader.next_byte() else {
                    return;
                };
                draw_v1(rgba, stride, x, y, x1, y1, cb.v1[idx as usize]);
            }
            x += 4;
        }
        y += 4;
    }
}

fn decode_vectors_inter(
    payload: &[u8],
    cb: &StripCodebooks,
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
    stride: usize,
    rgba: &mut [u8],
) {
    let mut reader = BitReader::new(payload);
    let mut y = y0;
    while y < y1 {
        let mut x = x0;
        while x < x1 {
            let Some(coded) = reader.next_bit() else {
                return;
            };
            if coded {
                let Some(is_v4) = reader.next_bit() else {
                    return;
                };
                if is_v4 {
                    let (Some(i0), Some(i1), Some(i2), Some(i3)) = (
                        reader.next_byte(),
                        reader.next_byte(),
                        reader.next_byte(),
                        reader.next_byte(),
                    ) else {
                        return;
                    };
                    draw_v4(rgba, stride, x, y, x1, y1, cb, [i0, i1, i2, i3]);
                } else {
                    let Some(idx) = reader.next_byte() else {
                        return;
                    };
                    draw_v1(rgba, stride, x, y, x1, y1, cb.v1[idx as usize]);
                }
            }
            x += 4;
        }
        y += 4;
    }
}

fn decode_vectors_all_v1(
    payload: &[u8],
    cb: &StripCodebooks,
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
    stride: usize,
    rgba: &mut [u8],
) {
    let mut pos = 0usize;
    let mut y = y0;
    while y < y1 {
        let mut x = x0;
        while x < x1 {
            let Some(&idx) = payload.get(pos) else {
                return;
            };
            pos += 1;
            draw_v1(rgba, stride, x, y, x1, y1, cb.v1[idx as usize]);
            x += 4;
        }
        y += 4;
    }
}

#[inline]
fn yuv_to_rgba(y: u8, u: i8, v: i8) -> [u8; 4] {
    let y = y as i32;
    let u = u as i32;
    let v = v as i32;
    let r = (y + v * 2).clamp(0, 255) as u8;
    let g = (y - (u >> 1) - v).clamp(0, 255) as u8;
    let b = (y + u * 2).clamp(0, 255) as u8;
    [r, g, b, 255]
}

#[inline]
fn put_pixel(rgba: &mut [u8], stride: usize, x: usize, y: usize, x1: usize, y1: usize, px: [u8; 4]) {
    if x < x1 && y < y1 {
        let off = (y * stride + x) * 4;
        if off + 4 <= rgba.len() {
            rgba[off..off + 4].copy_from_slice(&px);
        }
    }
}

fn draw_v4(
    rgba: &mut [u8],
    stride: usize,
    x: usize,
    y: usize,
    x1: usize,
    y1: usize,
    cb: &StripCodebooks,
    idx: [u8; 4],
) {
    let quads = [(0usize, 0usize), (2, 0), (0, 2), (2, 2)];
    for (q, &(qx, qy)) in quads.iter().enumerate() {
        let e = cb.v4[idx[q] as usize];
        put_pixel(rgba, stride, x + qx, y + qy, x1, y1, yuv_to_rgba(e.y[0], e.u, e.v));
        put_pixel(rgba, stride, x + qx + 1, y + qy, x1, y1, yuv_to_rgba(e.y[1], e.u, e.v));
        put_pixel(rgba, stride, x + qx, y + qy + 1, x1, y1, yuv_to_rgba(e.y[2], e.u, e.v));
        put_pixel(rgba, stride, x + qx + 1, y + qy + 1, x1, y1, yuv_to_rgba(e.y[3], e.u, e.v));
    }
}

fn draw_v1(
    rgba: &mut [u8],
    stride: usize,
    x: usize,
    y: usize,
    x1: usize,
    y1: usize,
    e: CodebookEntry,
) {
    let c0 = yuv_to_rgba(e.y[0], e.u, e.v);
    let c1 = yuv_to_rgba(e.y[1], e.u, e.v);
    let c2 = yuv_to_rgba(e.y[2], e.u, e.v);
    let c3 = yuv_to_rgba(e.y[3], e.u, e.v);
    for dy in 0..2 {
        for dx in 0..2 {
            put_pixel(rgba, stride, x + dx, y + dy, x1, y1, c0);
            put_pixel(rgba, stride, x + 2 + dx, y + dy, x1, y1, c1);
            put_pixel(rgba, stride, x + dx, y + 2 + dy, x1, y1, c2);
            put_pixel(rgba, stride, x + 2 + dx, y + 2 + dy, x1, y1, c3);
        }
    }
}

#[inline]
fn le_u16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

#[inline]
fn le_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

#[inline]
fn be_u16(b: &[u8], off: usize) -> u16 {
    u16::from_be_bytes([b[off], b[off + 1]])
}

#[inline]
fn be_u24(b: &[u8], off: usize) -> u32 {
    ((b[off] as u32) << 16) | ((b[off + 1] as u32) << 8) | b[off + 2] as u32
}

#[inline]
fn be_u32(b: &[u8], off: usize) -> u32 {
    u32::from_be_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn strip_codebooks_follow_frame_inheritance_flag() {
        fn frame(flags: u8) -> Vec<u8> {
            let mut data = vec![flags, 0, 0, 0, 0, 4, 0, 8, 0, 2];
            // First strip updates V1 entry zero and draws it.
            data.extend_from_slice(&[
                0x10, 0, 0, 25, 0, 0, 0, 0, 0, 4, 0, 4,
                0x26, 0, 0, 8, 100, 100, 100, 100,
                0x32, 0, 0, 5, 0,
            ]);
            // Second strip draws the same index without updating its codebook.
            data.extend_from_slice(&[
                0x10, 0, 0, 17, 0, 0, 0, 0, 0, 4, 0, 4,
                0x32, 0, 0, 5, 0,
            ]);
            data
        }
        let mut decoder = CinepakDecoder::new(4, 8);
        decoder.decode_frame(&frame(0)).unwrap();
        assert_eq!(&decoder.rgba[4 * 4 * 4..4 * 4 * 4 + 4], &[100, 100, 100, 255]);
        let mut decoder = CinepakDecoder::new(4, 8);
        decoder.decode_frame(&frame(1)).unwrap();
        assert_eq!(&decoder.rgba[4 * 4 * 4..4 * 4 * 4 + 4], &[0, 0, 0, 255]);
    }

    #[test]
    fn cinepak_reads_24_bit_strip_and_chunk_lengths() {
        let mut data = vec![0, 0, 0, 0, 0, 4, 0, 4, 0, 1];
        let strip_size = 12 + 65536 + 8 + 5;
        data.extend_from_slice(&[0x10, (strip_size >> 16) as u8, (strip_size >> 8) as u8, strip_size as u8,
            0, 0, 0, 0, 0, 4, 0, 4]);
        data.extend_from_slice(&[0x7f, 1, 0, 0]);
        data.resize(data.len() + 65532, 0);
        data.extend_from_slice(&[0x26, 0, 0, 8, 77, 77, 77, 77, 0x32, 0, 0, 5, 0]);
        let mut decoder = CinepakDecoder::new(4, 4);
        decoder.decode_frame(&data).unwrap();
        assert_eq!(&decoder.rgba[..4], &[77, 77, 77, 255]);
    }

    #[test]
    fn shipped_frames_match_ffmpeg_when_available() {
        let base = std::env::var_os("SHINE_TEST_DATA_DIRECTORY")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("../NMG/HTT/Data"));
        for name in ["Video/intronmg.avi", "Video/introhtt.avi"] {
            let path = base.join(name);
            if !path.is_file() { continue; }
            let output = match std::process::Command::new("ffmpeg")
                .args(["-v", "error", "-i"]).arg(&path)
                .args(["-frames:v", "40", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
                .output() {
                    Ok(output) => output,
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => return,
                    Err(err) => panic!("run ffmpeg: {err}"),
                };
            assert!(output.status.success(), "ffmpeg: {}", String::from_utf8_lossy(&output.stderr));
            let mut movie = AviMovie::open(&path).unwrap();
            let frame_bytes = movie.video.width as usize * movie.video.height as usize * 3;
            assert_eq!(output.stdout.len(), frame_bytes * 40);
            for (index, expected) in output.stdout.chunks_exact(frame_bytes).enumerate() {
                let rgba = movie.decode_frame_rgba(index).unwrap();
                for (pixel, (actual, reference)) in rgba.chunks_exact(4).zip(expected.chunks_exact(3)).enumerate() {
                    assert!(actual[..3].iter().zip(reference).all(|(&a, &b)| a.abs_diff(b) <= 1),
                        "{name} frame {index} pixel {pixel}: {:?} != {:?}", &actual[..3], reference);
                }
            }
        }
    }

    #[test]
    fn decodes_shipped_intro_avis_if_present() {
        let base = std::env::var_os("SHINE_TEST_DATA_DIRECTORY")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("../NMG/HTT/Data"));
        for name in ["Video/intronmg.avi", "Video/introhtt.avi"] {
            let path = base.join(name);
            if !path.is_file() {
                continue;
            }
            let mut movie = AviMovie::open(&path).expect("open intro AVI");
            assert_eq!(movie.video.width, 512);
            assert_eq!(movie.video.height, 384);
            assert!(movie.video.frame_count > 100);
            let audio = movie.audio.as_ref().expect("PCM audio stream");
            assert_eq!(audio.sample_rate, 44100);
            assert_eq!(audio.channels, 1);
            for i in 0..10 {
                let rgba = movie.decode_frame_rgba(i).expect("decode frame");
                assert_eq!(rgba.len(), 512 * 384 * 4);
            }
        }
    }
}
