//! Offline, deterministic preview of the menu logo. Frames are piped to FFmpeg.
use shine_launcher::renderer::formats::{resource::load_named_texture_source, smd::SmdModelData};
use shine_launcher::renderer::fire::DeskFire;
use std::{io::{Read, Seek, SeekFrom, Write}, path::Path, process::{Command, Stdio}};

const FPS: usize = 60;
const FRAMES: usize = 8 * FPS;

fn main() {
    if let Err(e) = run() {
        eprintln!("RenderDeskLogo: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() != 5 { return Err("usage: RenderDeskLogo DATA_DIR OUTPUT.webp SIZE QUALITY".into()); }
    let size: usize = args[3].parse()?;
    if !(32..=2048).contains(&size) { return Err("size must be between 32 and 2048".into()); }
    let quality: u8 = args[4].parse()?;
    if quality > 100 { return Err("quality must be between 0 and 100".into()); }
    let data = Path::new(&args[1]);
    let model = SmdModelData::parse(&std::fs::read(data.join("models/DeskLogo.smd"))?)?;
    let tex_dir = data.join("Textures");
    let tex = load_named_texture_source(&tex_dir, b"interface2/desklogo", 32 * 1024 * 1024, 8 * 1024 * 1024)?;
    let script = std::fs::read(data.join("Effectors/RudyBear/Procedures4.ses"))?;
    let palette = load_named_texture_source(&tex_dir, b"test/desk_logo", 32 * 1024 * 1024, 8 * 1024 * 1024)
        .ok()
        .and_then(|src| src.indexed.map(|idx| idx.palette))
        .unwrap_or_else(|| std::array::from_fn(|i| {
            if i < 64 { [(i * 4) as u8, 0, 0, 255] }
            else if i < 128 { [255, ((i - 64) * 4) as u8, 0, 255] }
            else if i < 192 { [255, 255, ((i - 128) * 4) as u8, 255] }
            else { [255, 255, 255, 255] }
        }));
    let mut fire = DeskFire::from_script(&script, palette)?;
    // Warm up in bounded steps; the resulting still is shared by all frames.
    for frame in [100, 200] { fire.advance(frame); }
    let mut child = Command::new("ffmpeg").args([
        "-hide_banner", "-loglevel", "error", "-y", "-f", "rawvideo",
        "-pixel_format", "rgba", "-video_size", &format!("{size}x{size}"),
        "-framerate", "60", "-i", "pipe:0", "-an", "-c:v", "libwebp_anim",
        "-lossless", "0", "-quality", &quality.to_string(), "-loop", "0", "-f", "webp", &args[2],
    ]).stdin(Stdio::piped()).spawn()?;
    let mut input = child.stdin.take().ok_or("ffmpeg stdin unavailable")?;
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        for frame in 0..FRAMES {
            let fire_pixels = fire.advance(300 + (frame / 2) as u32);
            let image = render(&model, &tex.pixels, tex.width as usize, tex.height as usize, &fire_pixels, size, frame);
            input.write_all(&image)?;
            if frame % 60 == 0 { eprintln!("Rendering frame {}/{}", frame + 1, FRAMES); }
        }
        Ok(())
    })();
    drop(input);
    let status = child.wait()?;
    result?;
    if !status.success() { return Err(format!("ffmpeg failed: {status}").into()); }
    fix_duration(Path::new(&args[2]))?;
    eprintln!("Saved {} (480 frames, 8 seconds, infinitely looping)", args[2]);
    Ok(())
}

// WebP stores integer milliseconds. FFmpeg may round the final timestamp down;
// compensate on the last frame so the 16/17 ms cadence totals exactly 8000 ms.
fn fix_duration(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut file = std::fs::OpenOptions::new().read(true).write(true).open(path)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return Err("ffmpeg produced an invalid WebP".into());
    }
    let mut offset = 12usize;
    let mut total = 0u32;
    let mut last = None;
    while offset + 8 <= bytes.len() {
        let len = u32::from_le_bytes(bytes[offset+4..offset+8].try_into()?) as usize;
        let end = offset.checked_add(8).and_then(|n| n.checked_add(len)).ok_or("invalid WebP chunk")?;
        if end > bytes.len() { return Err("truncated WebP chunk".into()); }
        if &bytes[offset..offset+4] == b"ANMF" {
            if len < 16 { return Err("invalid WebP frame".into()); }
            let pos = offset + 20;
            let duration = u32::from_le_bytes([bytes[pos], bytes[pos+1], bytes[pos+2], 0]);
            total += duration;
            last = Some((pos, duration));
        }
        offset = end + (len & 1);
    }
    let (pos, duration) = last.ok_or("WebP has no animation frames")?;
    let corrected = i64::from(duration) + 8000 - i64::from(total);
    if !(1..=0xff_ffff).contains(&corrected) { return Err("invalid corrected WebP duration".into()); }
    file.seek(SeekFrom::Start(pos as u64))?;
    file.write_all(&(corrected as u32).to_le_bytes()[..3])?;
    Ok(())
}

fn sample(pixels: &[[u8; 4]], w: usize, h: usize, u: f32, v: f32) -> [u8; 4] {
    let x = ((u.rem_euclid(1.0) * w as f32) as usize).min(w - 1);
    let y = ((v.rem_euclid(1.0) * h as f32) as usize).min(h - 1);
    pixels[y * w + x]
}

fn render(model: &SmdModelData, texture: &[[u8; 4]], tw: usize, th: usize,
          fire: &[[u8; 4]], size: usize, frame: usize) -> Vec<u8> {
    let mut out = vec![0; size * size * 4];
    let mut depth = vec![f32::INFINITY; size * size];
    let center = std::array::from_fn::<_, 3, _>(|i| (model.bounds_min[i] + model.bounds_max[i]) * 0.5);
    let extent = (0..3).map(|i| (model.bounds_max[i] - model.bounds_min[i]) * 0.5).fold(1.0f32, f32::max);
    let angle = std::f32::consts::TAU * frame as f32 / FRAMES as f32;
    let (sin, cos) = angle.sin_cos();
    let project = |v: [f32; 3]| {
        // Same model-view transform and field of view as draw_desk_logo_3d.
        let x = -(v[0] - center[0]);
        let y = -(v[1] - center[1]) - extent * 0.08;
        let z = v[2] - center[2];
        let distance = extent * 2.15 + sin * x - cos * z;
        [(0.5 + (cos * x + sin * z) / distance / 1.1) * size as f32,
         (0.5 - y / distance / 1.1) * size as f32, distance]
    };
    for &(vi, ti) in &model.faces {
        let vertices = vi.map(|i| model.vertices[i as usize]);
        let p = vertices.map(project);
        let uv = ti.map(|i| model.texcoords[i as usize]);
        let e1 = std::array::from_fn::<_, 3, _>(|i| vertices[1][i] - vertices[0][i]);
        let e2 = std::array::from_fn::<_, 3, _>(|i| vertices[2][i] - vertices[0][i]);
        let n = [e1[1]*e2[2]-e1[2]*e2[1], e1[2]*e2[0]-e1[0]*e2[2], e1[0]*e2[1]-e1[1]*e2[0]];
        let area3 = 0.5 * n.iter().map(|x| x*x).sum::<f32>().sqrt();
        let area_uv = 0.5 * ((uv[1][0]-uv[0][0])*(uv[2][1]-uv[0][1])-(uv[2][0]-uv[0][0])*(uv[1][1]-uv[0][1])).abs();
        let fuv = if area_uv >= area3 * (0.5 / extent).powi(2) * 0.2 { uv } else {
            vertices.map(|v| {
                let inv = 0.5 / extent;
                if n[0].abs() >= n[1].abs() && n[0].abs() >= n[2].abs() { [v[2]*inv, v[1]*inv] }
                else if n[1].abs() >= n[0].abs() && n[1].abs() >= n[2].abs() { [v[0]*inv, v[2]*inv] }
                else { [v[0]*inv, v[1]*inv] }
            })
        };
        let edge = |a: [f32; 3], b: [f32; 3], x: f32, y: f32| (x-a[0])*(b[1]-a[1])-(y-a[1])*(b[0]-a[0]);
        let area = edge(p[0], p[1], p[2][0], p[2][1]);
        if area.abs() < 0.0001 || p.iter().any(|v| v[2] <= 0.0) { continue; }
        let minx = p.iter().map(|v| v[0]).fold(f32::INFINITY, f32::min).floor().max(0.0) as usize;
        let maxx = p.iter().map(|v| v[0]).fold(f32::NEG_INFINITY, f32::max).ceil().clamp(0.0, size as f32) as usize;
        let miny = p.iter().map(|v| v[1]).fold(f32::INFINITY, f32::min).floor().max(0.0) as usize;
        let maxy = p.iter().map(|v| v[1]).fold(f32::NEG_INFINITY, f32::max).ceil().clamp(0.0, size as f32) as usize;
        for y in miny..maxy { for x in minx..maxx {
            let px = x as f32 + 0.5; let py = y as f32 + 0.5;
            let b = [edge(p[1],p[2],px,py)/area, edge(p[2],p[0],px,py)/area, edge(p[0],p[1],px,py)/area];
            if b.iter().any(|v| *v < 0.0) { continue; }
            let invz = (0..3).map(|i| b[i]/p[i][2]).sum::<f32>();
            let z = 1.0/invz; let index = y*size+x;
            if z >= depth[index] { continue; }
            depth[index] = z;
            let coord = |uv: [[f32;2];3], axis: usize| (0..3).map(|i| b[i]*uv[i][axis]/p[i][2]).sum::<f32>() * z;
            let base = sample(fire,128,128,coord(fuv,0)*4.0,coord(fuv,1)*4.0);
            let top = sample(texture,tw,th,coord(uv,0),coord(uv,1));
            let a = top[3] as u32;
            for c in 0..3 { out[index*4+c] = ((top[c] as u32*a + base[c] as u32*(255-a))/255) as u8; }
            out[index*4+3] = 255;
        }}
    }
    out
}
