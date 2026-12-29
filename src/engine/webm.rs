//! Pure-Rust WebM (Matroska/EBML) demuxer with native AV1 (`libdav1d`) and
//! Opus (`libopus`) decoding for intro/outro movies (`intronmg.webm`,
//! `introhtt.webm`, `outrohtt.webm`).

use std::path::Path;

// EBML / Matroska element IDs (with VINT marker bits preserved).
const ID_SEGMENT: u32 = 0x1853_8067;
const ID_INFO: u32 = 0x1549_A966;
const ID_TIMECODE_SCALE: u32 = 0x2AD7_B1;
const ID_DURATION: u32 = 0x4489;
const ID_TRACKS: u32 = 0x1654_AE6B;
const ID_TRACK_ENTRY: u32 = 0xAE;
const ID_TRACK_NUMBER: u32 = 0xD7;
const ID_TRACK_TYPE: u32 = 0x83;
const ID_DEFAULT_DURATION: u32 = 0x23E3_83;
const ID_CODEC_ID: u32 = 0x86;
const ID_VIDEO: u32 = 0xE0;
const ID_PIXEL_WIDTH: u32 = 0xB0;
const ID_PIXEL_HEIGHT: u32 = 0xBA;
const ID_AUDIO: u32 = 0xE1;
const ID_SAMPLING_FREQ: u32 = 0xB5;
const ID_CHANNELS: u32 = 0x9F;
const ID_CLUSTER: u32 = 0x1F43_B675;
const ID_TIMECODE: u32 = 0xE7;
const ID_SIMPLE_BLOCK: u32 = 0xA3;
const ID_BLOCK_GROUP: u32 = 0xA0;
const ID_BLOCK: u32 = 0xA1;

const TRACK_TYPE_VIDEO: u64 = 1;
const TRACK_TYPE_AUDIO: u64 = 2;

#[derive(Debug, Clone)]
pub struct WebmDemux {
    pub width: u32,
    pub height: u32,
    pub frame_duration_secs: f64,
    pub duration_secs: f64,
    pub audio_channels: u16,
    pub audio_sample_rate: u32,
    pub video_packets: Vec<(u64, Vec<u8>)>,
    pub audio_packets: Vec<(u64, Vec<u8>)>,
}

/// Read an EBML element ID (keeps the leading marker bit).
fn read_id(data: &[u8], pos: usize) -> Option<(u32, usize)> {
    let first = *data.get(pos)?;
    if first == 0 {
        return None;
    }
    let len = first.leading_zeros() as usize + 1;
    if len > 4 || pos + len > data.len() {
        return None;
    }
    let mut val = 0u32;
    for &b in &data[pos..pos + len] {
        val = (val << 8) | u32::from(b);
    }
    Some((val, len))
}

/// Read an EBML VINT size (strips the leading marker bit).
/// Returns `None` for the size value if it is the Matroska "unknown size" sentinel.
fn read_vint_size(data: &[u8], pos: usize) -> Option<(Option<u64>, usize)> {
    let first = *data.get(pos)?;
    if first == 0 {
        return None;
    }
    let len = first.leading_zeros() as usize + 1;
    if len > 8 || pos + len > data.len() {
        return None;
    }
    let mask = if len == 8 { 0 } else { 0xFFu8 >> len };
    let mut val = u64::from(first & mask);
    let mut all_ones = (first & mask) == mask;
    for &b in &data[pos + 1..pos + len] {
        if b != 0xFF {
            all_ones = false;
        }
        val = (val << 8) | u64::from(b);
    }
    Some((if all_ones { None } else { Some(val) }, len))
}

fn read_uint(data: &[u8]) -> u64 {
    let mut v = 0u64;
    for &b in data {
        v = (v << 8) | u64::from(b);
    }
    v
}

fn read_float(data: &[u8]) -> f64 {
    match data.len() {
        4 => f64::from(f32::from_be_bytes([data[0], data[1], data[2], data[3]])),
        8 => f64::from_be_bytes([
            data[0], data[1], data[2], data[3], data[4], data[5], data[6], data[7],
        ]),
        _ => 0.0,
    }
}

impl WebmDemux {
    pub fn open(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path)
            .map_err(|e| format!("failed to read WebM {}: {e}", path.display()))?;
        Self::parse(&bytes)
    }

    pub fn parse(data: &[u8]) -> Result<Self, String> {
        let mut timecode_scale_ns: u64 = 1_000_000;
        let mut duration_ticks: f64 = 0.0;
        let mut width: u32 = 0;
        let mut height: u32 = 0;
        let mut default_duration_ns: u64 = 0;
        let mut video_track: Option<u64> = None;
        let mut audio_track: Option<u64> = None;
        let mut audio_channels: u16 = 0;
        let mut video_codec = String::new();
        let mut audio_codec = String::new();
        let mut video_packets: Vec<(u64, Vec<u8>)> = Vec::new();
        let mut audio_packets: Vec<(u64, Vec<u8>)> = Vec::new();

        // Find Segment element.
        let mut pos = 0usize;
        let mut seg_range = None;
        while pos < data.len() {
            let (id, id_len) = read_id(data, pos).ok_or("invalid EBML element ID")?;
            let (sz, sz_len) = read_vint_size(data, pos + id_len).ok_or("invalid EBML size")?;
            let payload_start = pos + id_len + sz_len;
            let payload_end = sz
                .map(|s| payload_start.saturating_add(s as usize).min(data.len()))
                .unwrap_or(data.len());
            if id == ID_SEGMENT {
                seg_range = Some((payload_start, payload_end));
                break;
            }
            pos = payload_end;
        }
        let (mut spos, send) = seg_range.ok_or("missing Matroska Segment")?;

        while spos < send {
            let Some((id, id_len)) = read_id(data, spos) else {
                break;
            };
            let Some((sz, sz_len)) = read_vint_size(data, spos + id_len) else {
                break;
            };
            let pstart = spos + id_len + sz_len;
            let pend = sz
                .map(|s| pstart.saturating_add(s as usize).min(send))
                .unwrap_or(send);

            match id {
                ID_INFO => {
                    let mut ip = pstart;
                    while ip < pend {
                        let Some((iid, il)) = read_id(data, ip) else {
                            break;
                        };
                        let Some((isz, sl)) = read_vint_size(data, ip + il) else {
                            break;
                        };
                        let istart = ip + il + sl;
                        let iend = isz
                            .map(|s| istart.saturating_add(s as usize).min(pend))
                            .unwrap_or(pend);
                        match iid {
                            ID_TIMECODE_SCALE => timecode_scale_ns = read_uint(&data[istart..iend]),
                            ID_DURATION => duration_ticks = read_float(&data[istart..iend]),
                            _ => {}
                        }
                        ip = iend;
                    }
                }
                ID_TRACKS => {
                    let mut tp = pstart;
                    while tp < pend {
                        let Some((tid, tl)) = read_id(data, tp) else {
                            break;
                        };
                        let Some((tsz, sl)) = read_vint_size(data, tp + tl) else {
                            break;
                        };
                        let tstart = tp + tl + sl;
                        let tend = tsz
                            .map(|s| tstart.saturating_add(s as usize).min(pend))
                            .unwrap_or(pend);
                        if tid == ID_TRACK_ENTRY {
                            let mut num = 0u64;
                            let mut ttype = 0u64;
                            let mut codec = String::new();
                            let mut def_dur = 0u64;
                            let mut pw = 0u32;
                            let mut ph = 0u32;
                            let mut ch = 0u16;
                            let mut ep = tstart;
                            while ep < tend {
                                let Some((eid, el)) = read_id(data, ep) else {
                                    break;
                                };
                                let Some((esz, esl)) = read_vint_size(data, ep + el) else {
                                    break;
                                };
                                let estart = ep + el + esl;
                                let eend = esz
                                    .map(|s| estart.saturating_add(s as usize).min(tend))
                                    .unwrap_or(tend);
                                match eid {
                                    ID_TRACK_NUMBER => num = read_uint(&data[estart..eend]),
                                    ID_TRACK_TYPE => ttype = read_uint(&data[estart..eend]),
                                    ID_DEFAULT_DURATION => def_dur = read_uint(&data[estart..eend]),
                                    ID_CODEC_ID => {
                                        codec = String::from_utf8_lossy(&data[estart..eend])
                                            .trim_end_matches('\0')
                                            .to_string();
                                    }
                                    ID_VIDEO => {
                                        let mut vp = estart;
                                        while vp < eend {
                                            let Some((vid, vl)) = read_id(data, vp) else {
                                                break;
                                            };
                                            let Some((vsz, vsl)) = read_vint_size(data, vp + vl)
                                            else {
                                                break;
                                            };
                                            let vstart = vp + vl + vsl;
                                            let vend = vsz
                                                .map(|s| vstart.saturating_add(s as usize).min(eend))
                                                .unwrap_or(eend);
                                            match vid {
                                                ID_PIXEL_WIDTH => {
                                                    pw = read_uint(&data[vstart..vend]) as u32
                                                }
                                                ID_PIXEL_HEIGHT => {
                                                    ph = read_uint(&data[vstart..vend]) as u32
                                                }
                                                _ => {}
                                            }
                                            vp = vend;
                                        }
                                    }
                                    ID_AUDIO => {
                                        let mut ap = estart;
                                        while ap < eend {
                                            let Some((aid, al)) = read_id(data, ap) else {
                                                break;
                                            };
                                            let Some((asz, asl)) = read_vint_size(data, ap + al)
                                            else {
                                                break;
                                            };
                                            let astart = ap + al + asl;
                                            let aend = asz
                                                .map(|s| astart.saturating_add(s as usize).min(eend))
                                                .unwrap_or(eend);
                                            match aid {
                                                ID_CHANNELS => {
                                                    ch = read_uint(&data[astart..aend]) as u16
                                                }
                                                ID_SAMPLING_FREQ => {
                                                    let _ = read_float(&data[astart..aend]);
                                                }
                                                _ => {}
                                            }
                                            ap = aend;
                                        }
                                    }
                                    _ => {}
                                }
                                ep = eend;
                            }
                            if ttype == TRACK_TYPE_VIDEO && video_track.is_none() {
                                video_track = Some(num);
                                video_codec = codec;
                                width = pw;
                                height = ph;
                                default_duration_ns = def_dur;
                            } else if ttype == TRACK_TYPE_AUDIO && audio_track.is_none() {
                                audio_track = Some(num);
                                audio_codec = codec;
                                audio_channels = ch;
                            }
                        }
                        tp = tend;
                    }
                }
                ID_CLUSTER => {
                    let mut cluster_tc: u64 = 0;
                    let mut cp = pstart;
                    while cp < pend {
                        let Some((cid, cl)) = read_id(data, cp) else {
                            break;
                        };
                        let Some((csz, sl)) = read_vint_size(data, cp + cl) else {
                            break;
                        };
                        let cstart = cp + cl + sl;
                        let cend = csz
                            .map(|s| cstart.saturating_add(s as usize).min(pend))
                            .unwrap_or(pend);
                        match cid {
                            ID_TIMECODE => cluster_tc = read_uint(&data[cstart..cend]),
                            ID_SIMPLE_BLOCK => {
                                parse_block(
                                    &data[cstart..cend],
                                    cluster_tc,
                                    timecode_scale_ns,
                                    video_track,
                                    audio_track,
                                    &mut video_packets,
                                    &mut audio_packets,
                                );
                            }
                            ID_BLOCK_GROUP => {
                                let mut bp = cstart;
                                while bp < cend {
                                    let Some((bid, bl)) = read_id(data, bp) else {
                                        break;
                                    };
                                    let Some((bsz, bsl)) = read_vint_size(data, bp + bl) else {
                                        break;
                                    };
                                    let bstart = bp + bl + bsl;
                                    let bend = bsz
                                        .map(|s| bstart.saturating_add(s as usize).min(cend))
                                        .unwrap_or(cend);
                                    if bid == ID_BLOCK {
                                        parse_block(
                                            &data[bstart..bend],
                                            cluster_tc,
                                            timecode_scale_ns,
                                            video_track,
                                            audio_track,
                                            &mut video_packets,
                                            &mut audio_packets,
                                        );
                                    }
                                    bp = bend;
                                }
                            }
                            _ => {}
                        }
                        cp = cend;
                    }
                }
                _ => {}
            }
            spos = pend;
        }

        if video_track.is_none() || video_codec != "V_AV1" {
            return Err(format!("expected V_AV1 video track in WebM, got `{video_codec}`"));
        }
        if audio_track.is_some() && audio_codec != "A_OPUS" {
            return Err(format!("expected A_OPUS audio track in WebM, got `{audio_codec}`"));
        }
        if width == 0 || height == 0 {
            return Err("WebM video has zero dimensions".to_string());
        }

        // Sort packets by presentation timestamp (AV1 uses B-frames / alt-ref frames in WebM).
        let frame_duration_secs = if default_duration_ns > 0 {
            default_duration_ns as f64 / 1_000_000_000.0
        } else if video_packets.len() >= 2 {
            let mut pts: Vec<u64> = video_packets.iter().map(|(t, _)| *t).collect();
            pts.sort_unstable();
            let span_ns = pts.last().unwrap() - pts.first().unwrap();
            if span_ns > 0 {
                (span_ns as f64 / (pts.len() - 1) as f64) / 1_000_000_000.0
            } else {
                0.04
            }
        } else {
            0.04
        };
        let duration_secs = if duration_ticks > 0.0 {
            duration_ticks * (timecode_scale_ns as f64 / 1_000_000_000.0)
        } else {
            video_packets.len() as f64 * frame_duration_secs
        };

        Ok(Self {
            width,
            height,
            frame_duration_secs,
            duration_secs,
            audio_channels: audio_channels.max(1),
            audio_sample_rate: 48_000, // Opus always decodes at 48 kHz.
            video_packets,
            audio_packets,
        })
    }
}

fn parse_block(
    block: &[u8],
    cluster_tc: u64,
    timecode_scale_ns: u64,
    video_track: Option<u64>,
    audio_track: Option<u64>,
    video_packets: &mut Vec<(u64, Vec<u8>)>,
    audio_packets: &mut Vec<(u64, Vec<u8>)>,
) {
    let Some((Some(track), tl)) = read_vint_size(block, 0) else {
        return;
    };
    if tl + 3 > block.len() {
        return;
    }
    let rel_tc = i16::from_be_bytes([block[tl], block[tl + 1]]) as i64;
    let flags = block[tl + 2];
    let lacing = (flags >> 1) & 0x03;
    let payload = &block[tl + 3..];
    let tc = (cluster_tc as i64 + rel_tc).max(0) as u64;
    let pts_ns = tc.saturating_mul(timecode_scale_ns);

    let frames: Vec<&[u8]> = if lacing == 0 {
        vec![payload]
    } else if lacing == 2 && !payload.is_empty() {
        // Fixed-size lacing
        let count = payload[0] as usize + 1;
        let data = &payload[1..];
        let fsz = data.len() / count;
        (0..count).map(|i| &data[i * fsz..(i + 1) * fsz]).collect()
    } else {
        // Xiph / EBML lacing
        if payload.is_empty() {
            return;
        }
        let count = payload[0] as usize + 1;
        let mut p = 1usize;
        let mut sizes = Vec::with_capacity(count);
        let mut sum = 0usize;
        if lacing == 1 {
            for _ in 0..count - 1 {
                let mut sz = 0usize;
                while p < payload.len() {
                    let b = payload[p];
                    p += 1;
                    sz += b as usize;
                    if b < 255 {
                        break;
                    }
                }
                sizes.push(sz);
                sum += sz;
            }
        } else {
            // EBML lacing
            let mut prev = 0i64;
            for i in 0..count - 1 {
                let Some((Some(raw), len)) = read_vint_size(payload, p) else {
                    return;
                };
                p += len;
                let sz = if i == 0 {
                    raw as i64
                } else {
                    let bias = (1i64 << (7 * len - 1)) - 1;
                    prev + (raw as i64 - bias)
                };
                prev = sz;
                if sz < 0 {
                    return;
                }
                sizes.push(sz as usize);
                sum += sz as usize;
            }
        }
        if p + sum > payload.len() {
            return;
        }
        let last = payload.len() - p - sum;
        sizes.push(last);
        let mut out = Vec::with_capacity(count);
        for s in sizes {
            out.push(&payload[p..p + s]);
            p += s;
        }
        out
    };

    for frame in frames {
        if frame.is_empty() {
            continue;
        }
        if Some(track) == video_track {
            video_packets.push((pts_ns, frame.to_vec()));
        } else if Some(track) == audio_track {
            audio_packets.push((pts_ns, frame.to_vec()));
        }
    }
}

/// Native AV1 (`libdav1d`) + Opus (`libopus`) WebM player.
#[cfg(all(unix, not(target_os = "emscripten")))]
pub mod native {
    use super::WebmDemux;
    use std::ffi::c_void;
    use std::path::Path;
    use std::ptr;

    const DAV1D_EAGAIN: i32 = -11;
    const DAV1D_PIXEL_LAYOUT_I420: i32 = 1;

    #[repr(C)]
    struct Dav1dSettings {
        raw: [u8; 96],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Dav1dUserData {
        data: *const u8,
        ref_ptr: *mut c_void,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Dav1dDataProps {
        timestamp: i64,
        duration: i64,
        offset: i64,
        size: usize,
        user_data: Dav1dUserData,
    }

    #[repr(C)]
    struct Dav1dData {
        data: *const u8,
        sz: usize,
        ref_ptr: *mut c_void,
        m: Dav1dDataProps,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Dav1dPictureParameters {
        w: i32,
        h: i32,
        layout: i32,
        bpc: i32,
    }

    #[repr(C)]
    struct Dav1dPicture {
        seq_hdr: *mut c_void,
        frame_hdr: *mut c_void,
        data: [*mut u8; 3],
        stride: [isize; 2],
        p: Dav1dPictureParameters,
        m: Dav1dDataProps,
        _rest: [u8; 272 - 112],
    }

    #[link(name = "dav1d")]
    unsafe extern "C" {
        fn dav1d_default_settings(s: *mut Dav1dSettings);
        fn dav1d_open(c_out: *mut *mut c_void, s: *const Dav1dSettings) -> i32;
        fn dav1d_data_create(data: *mut Dav1dData, sz: usize) -> *mut u8;
        fn dav1d_send_data(c: *mut c_void, data: *mut Dav1dData) -> i32;
        fn dav1d_get_picture(c: *mut c_void, out: *mut Dav1dPicture) -> i32;
        fn dav1d_picture_unref(p: *mut Dav1dPicture);
        fn dav1d_data_unref(data: *mut Dav1dData);
        fn dav1d_close(c_out: *mut *mut c_void);
    }

    #[link(name = "opus")]
    unsafe extern "C" {
        fn opus_decoder_create(fs: i32, channels: i32, error: *mut i32) -> *mut c_void;
        fn opus_decode(
            st: *mut c_void,
            data: *const u8,
            len: i32,
            pcm: *mut i16,
            frame_size: i32,
            decode_fec: i32,
        ) -> i32;
        fn opus_decoder_destroy(st: *mut c_void);
    }

    pub struct WebmMovie {
        pub width: u32,
        pub height: u32,
        pub frame_duration_secs: f64,
        pub audio_sample_rate: u32,
        pub audio_channels: u16,
        pub audio_pcm_bytes: Vec<u8>,
        video_packets: Vec<(u64, Vec<u8>)>,
        next_pkt: usize,
        pending: Option<Dav1dData>,
        ctx: *mut c_void,
        pub rgba: Vec<u8>,
        pub frame_pts_ns: u64,
    }

    impl WebmMovie {
        pub fn open(path: &Path) -> Result<Self, String> {
            let demux = WebmDemux::open(path)?;
            let audio_pcm_bytes = if !demux.audio_packets.is_empty() {
                decode_opus_all(&demux.audio_packets, demux.audio_channels)?
            } else {
                Vec::new()
            };

            let mut settings = Dav1dSettings { raw: [0; 96] };
            let mut ctx: *mut c_void = ptr::null_mut();
            unsafe {
                dav1d_default_settings(&mut settings);
                let rc = dav1d_open(&mut ctx, &settings);
                if rc != 0 || ctx.is_null() {
                    return Err(format!("dav1d_open failed with error {rc}"));
                }
            }

            let rgba = vec![0u8; (demux.width as usize) * (demux.height as usize) * 4];
            Ok(Self {
                width: demux.width,
                height: demux.height,
                frame_duration_secs: demux.frame_duration_secs,
                audio_sample_rate: demux.audio_sample_rate,
                audio_channels: demux.audio_channels,
                audio_pcm_bytes,
                video_packets: demux.video_packets,
                next_pkt: 0,
                pending: None,
                ctx,
                rgba,
                frame_pts_ns: 0,
            })
        }

        /// Decode the next picture into `self.rgba`. Returns `Ok(true)` if a frame
        /// was decoded, `Ok(false)` at EOF.
        pub fn decode_next_frame(&mut self) -> Result<bool, String> {
            loop {
                // First try pulling any already-ready picture.
                let mut pic: Dav1dPicture = unsafe { std::mem::zeroed() };
                let got = unsafe { dav1d_get_picture(self.ctx, &mut pic) };
                if got == 0 {
                    let res = i420_to_rgba(&pic, self.width as usize, self.height as usize, &mut self.rgba);
                    self.frame_pts_ns = pic.m.timestamp.max(0) as u64;
                    unsafe { dav1d_picture_unref(&mut pic) };
                    res?;
                    return Ok(true);
                }
                if got != DAV1D_EAGAIN {
                    return Err(format!("dav1d_get_picture failed with error {got}"));
                }

                // Feed pending or next packet.
                if self.pending.is_none() {
                    if self.next_pkt >= self.video_packets.len() {
                        // Drain remaining frames at EOF.
                        let mut pic2: Dav1dPicture = unsafe { std::mem::zeroed() };
                        let got2 = unsafe { dav1d_get_picture(self.ctx, &mut pic2) };
                        if got2 == 0 {
                            let res = i420_to_rgba(&pic2, self.width as usize, self.height as usize, &mut self.rgba);
                            self.frame_pts_ns = pic2.m.timestamp.max(0) as u64;
                            unsafe { dav1d_picture_unref(&mut pic2) };
                            res?;
                            return Ok(true);
                        }
                        return Ok(false);
                    }
                    let (pts_ns, ref bytes) = self.video_packets[self.next_pkt];
                    self.next_pkt += 1;
                    let mut d: Dav1dData = unsafe { std::mem::zeroed() };
                    unsafe {
                        let dst = dav1d_data_create(&mut d, bytes.len());
                        if dst.is_null() {
                            return Err("dav1d_data_create failed".to_string());
                        }
                        ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
                        d.m.timestamp = pts_ns as i64;
                    }
                    self.pending = Some(d);
                }

                let mut d = self.pending.take().unwrap();
                let sent = unsafe { dav1d_send_data(self.ctx, &mut d) };
                if sent == DAV1D_EAGAIN {
                    self.pending = Some(d);
                } else if sent != 0 {
                    unsafe { dav1d_data_unref(&mut d) };
                    return Err(format!("dav1d_send_data failed with error {sent}"));
                }
            }
        }
    }

    impl Drop for WebmMovie {
        fn drop(&mut self) {
            unsafe {
                if let Some(mut d) = self.pending.take() {
                    dav1d_data_unref(&mut d);
                }
                if !self.ctx.is_null() {
                    dav1d_close(&mut self.ctx);
                }
            }
        }
    }

    fn i420_to_rgba(
        pic: &Dav1dPicture,
        out_w: usize,
        out_h: usize,
        rgba: &mut [u8],
    ) -> Result<(), String> {
        if pic.p.layout != DAV1D_PIXEL_LAYOUT_I420 || pic.p.bpc != 8 {
            return Err(format!(
                "unsupported AV1 pixel format layout={} bpc={}",
                pic.p.layout, pic.p.bpc
            ));
        }
        let w = (pic.p.w as usize).min(out_w);
        let h = (pic.p.h as usize).min(out_h);
        let sy = pic.stride[0] as usize;
        let suv = pic.stride[1] as usize;
        let y_ptr = pic.data[0];
        let u_ptr = pic.data[1];
        let v_ptr = pic.data[2];
        for row in 0..h {
            let y_row = unsafe { std::slice::from_raw_parts(y_ptr.add(row * sy), w) };
            let u_row = unsafe { std::slice::from_raw_parts(u_ptr.add((row / 2) * suv), (w + 1) / 2) };
            let v_row = unsafe { std::slice::from_raw_parts(v_ptr.add((row / 2) * suv), (w + 1) / 2) };
            let dst = &mut rgba[row * out_w * 4..(row * out_w + w) * 4];
            for col in 0..w {
                let c = y_row[col] as i32 - 16;
                let d = u_row[col / 2] as i32 - 128;
                let e = v_row[col / 2] as i32 - 128;
                let r = ((298 * c + 409 * e + 128) >> 8).clamp(0, 255) as u8;
                let g = ((298 * c - 100 * d - 208 * e + 128) >> 8).clamp(0, 255) as u8;
                let b = ((298 * c + 516 * d + 128) >> 8).clamp(0, 255) as u8;
                let o = col * 4;
                dst[o] = r;
                dst[o + 1] = g;
                dst[o + 2] = b;
                dst[o + 3] = 255;
            }
        }
        Ok(())
    }

    fn decode_opus_all(packets: &[(u64, Vec<u8>)], channels: u16) -> Result<Vec<u8>, String> {
        let ch = i32::from(channels.clamp(1, 2));
        let mut err = 0i32;
        let dec = unsafe { opus_decoder_create(48_000, ch, &mut err) };
        if dec.is_null() || err != 0 {
            return Err(format!("opus_decoder_create failed with error {err}"));
        }
        // Max Opus frame size at 48 kHz is 120 ms = 5760 samples per channel.
        let max_frame = 5760usize;
        let mut tmp = vec![0i16; max_frame * ch as usize];
        let mut pcm_bytes = Vec::with_capacity(packets.len() * 960 * ch as usize * 2);
        for (_, pkt) in packets {
            let n = unsafe {
                opus_decode(
                    dec,
                    pkt.as_ptr(),
                    pkt.len() as i32,
                    tmp.as_mut_ptr(),
                    max_frame as i32,
                    0,
                )
            };
            if n < 0 {
                unsafe { opus_decoder_destroy(dec) };
                return Err(format!("opus_decode failed with error {n}"));
            }
            for &s in &tmp[..(n as usize) * ch as usize] {
                pcm_bytes.extend_from_slice(&s.to_le_bytes());
            }
        }
        unsafe { opus_decoder_destroy(dec) };
        Ok(pcm_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_webm_if_present() {
        let base = match std::env::var_os("SHINE_TEST_DATA_DIRECTORY") {
            Some(v) => std::path::PathBuf::from(v),
            None => return,
        };
        let path = base.join("Video").join("outrohtt.webm");
        if !path.is_file() {
            return;
        }
        let demux = WebmDemux::open(&path).expect("parse outrohtt.webm");
        assert_eq!(demux.width, 512);
        assert_eq!(demux.height, 384);
        assert!(demux.video_packets.len() >= 400);
        assert!(!demux.audio_packets.is_empty());

        #[cfg(all(unix, not(target_os = "emscripten")))]
        {
            let mut movie = native::WebmMovie::open(&path).expect("open WebM with dav1d+opus");
            assert!(!movie.audio_pcm_bytes.is_empty());
            let got = movie.decode_next_frame().expect("decode first AV1 frame");
            assert!(got);
            assert_eq!(movie.rgba.len(), 512 * 384 * 4);
            assert!(movie.rgba.iter().any(|&b| b != 0));
        }
    }

    #[cfg(feature = "frontend")]
    #[test]
    fn prefers_webm_over_avi() {
        let dir = std::env::temp_dir().join(format!("shine_video_pref_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("intro.avi"), b"avi").unwrap();
        std::fs::write(dir.join("intro.webm"), b"webm").unwrap();
        std::fs::write(dir.join("only_avi.avi"), b"avi").unwrap();

        let p1 = crate::frontend::sdl3_window::resolve_video_path_in_dir(&dir, "intro.avi").unwrap();
        assert_eq!(p1.file_name().unwrap(), "intro.webm");

        let p2 = crate::frontend::sdl3_window::resolve_video_path_in_dir(&dir, "only_avi.avi").unwrap();
        assert_eq!(p2.file_name().unwrap(), "only_avi.avi");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
