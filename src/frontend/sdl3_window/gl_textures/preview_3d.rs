//! 3D desk logo and player skin preview loading and rendering.

use std::ffi::c_int;
use std::path::Path;
use crate::renderer::fire::DeskFire;
use crate::renderer::formats::resource::load_named_texture_source;
use crate::renderer::formats::smd::SmdModelData;
use super::super::ffi::*;
use super::super::settings::*;
use super::upload_rgba_texture;

pub(in crate::frontend::sdl3_window) struct DeskLogo3D {
    pub(in crate::frontend::sdl3_window) model: SmdModelData,
    pub(in crate::frontend::sdl3_window) texture: GlTexture,
    pub(in crate::frontend::sdl3_window) fire: Option<DeskFire>,
    pub(in crate::frontend::sdl3_window) fire_texture_id: u32,
}

pub(in crate::frontend::sdl3_window) fn default_fire_palette() -> [[u8; 4]; 256] {
    std::array::from_fn(|i| {
        let v = i as u8;
        if i < 64 {
            [v * 4, 0, 0, 255]
        } else if i < 128 {
            [255, ((i - 64) * 4).min(255) as u8, 0, 255]
        } else if i < 192 {
            [255, 255, ((i - 128) * 4).min(255) as u8, 255]
        } else {
            [255, 255, 255, 255]
        }
    })
}

pub(in crate::frontend::sdl3_window) fn load_desk_logo_3d(
    models_dir: Option<&Path>,
    tex_dir: Option<&Path>,
    effectors_dir: Option<&Path>,
) -> Option<DeskLogo3D> {
    let bytes = std::fs::read(models_dir?.join("DeskLogo.smd")).ok()?;
    let model = SmdModelData::parse(&bytes).ok()?;
    let texture = upload_rgba_texture(tex_dir?, b"interface2/desklogo", false)?;
    let fire_palette = load_named_texture_source(
        tex_dir?,
        b"test/desk_logo",
        32 * 1024 * 1024,
        8 * 1024 * 1024,
    )
    .ok()
    .and_then(|src| src.indexed.map(|idx| idx.palette))
    .unwrap_or_else(default_fire_palette);
    let fire = effectors_dir
        .and_then(|d| std::fs::read(d.join("RudyBear/Procedures4.ses")).ok())
        .and_then(|script| DeskFire::from_script(&script, fire_palette).ok());
    let mut fire_texture_id = 0u32;
    if fire.is_some() {
        unsafe {
            glGenTextures(1, &mut fire_texture_id);
            if fire_texture_id != 0 {
                glBindTexture(GL_TEXTURE_2D, fire_texture_id);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
            }
        }
    }
    Some(DeskLogo3D {
        model,
        texture,
        fire,
        fire_texture_id,
    })
}

pub(in crate::frontend::sdl3_window) fn fire_uv_for_face(
    v0: [f32; 3],
    v1: [f32; 3],
    v2: [f32; 3],
    tc: [[f32; 2]; 3],
    inv_span: f32,
) -> [[f32; 2]; 3] {
    let e1 = [v1[0] - v0[0], v1[1] - v0[1], v1[2] - v0[2]];
    let e2 = [v2[0] - v0[0], v2[1] - v0[1], v2[2] - v0[2]];
    let n = [
        e1[1] * e2[2] - e1[2] * e2[1],
        e1[2] * e2[0] - e1[0] * e2[2],
        e1[0] * e2[1] - e1[1] * e2[0],
    ];
    let area_3d = 0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    let uv_area = 0.5
        * ((tc[1][0] - tc[0][0]) * (tc[2][1] - tc[0][1])
            - (tc[2][0] - tc[0][0]) * (tc[1][1] - tc[0][1]))
            .abs();
    let expected_uv_area = area_3d * inv_span * inv_span;
    if expected_uv_area > 0.0 && uv_area >= expected_uv_area * 0.2 {
        return tc;
    }
    let ax = n[0].abs();
    let ay = n[1].abs();
    let az = n[2].abs();
    let project = |v: [f32; 3]| -> [f32; 2] {
        if ax >= ay && ax >= az {
            [v[2] * inv_span, v[1] * inv_span]
        } else if ay >= ax && ay >= az {
            [v[0] * inv_span, v[2] * inv_span]
        } else {
            [v[0] * inv_span, v[1] * inv_span]
        }
    };
    [project(v0), project(v1), project(v2)]
}

pub(in crate::frontend::sdl3_window) struct PlayerPreview3D {
    pub(in crate::frontend::sdl3_window) model_name: Vec<u8>,
    pub(in crate::frontend::sdl3_window) color: i32,
    pub(in crate::frontend::sdl3_window) mesh: SmdModelData,
    pub(in crate::frontend::sdl3_window) texture: Option<GlTexture>,
}

/// Resolves the actual 3D UV skin texture in `Player.stx` for a `(model, color)` pair,
/// translating `Menus.ses` 2D `Interface/*` effector names when needed.
pub(in crate::frontend::sdl3_window) fn player_skin_texture_candidates(model: &[u8], color: i32, effector_tex: Option<&[u8]>) -> Vec<String> {
    let mut cands = Vec::new();
    let lower_model = String::from_utf8_lossy(model).to_ascii_lowercase();
    let mapped = match (lower_model.as_str(), color) {
        ("baster", 0) => Some("player/BasterSkin"),
        ("baster", 1) => Some("player/BasterBLUE"),
        ("baster", 2) => Some("player/BasterRED"),
        ("lr300", 0) => Some("player/roboDEFAULT"),
        ("lr300", 1) => Some("player/roboBLUE"),
        ("lr300", 2) => Some("player/roboRED"),
        ("cat", 0) => Some("player/GirlSkin2"),
        ("cat", 1) => Some("player/GirlBLUE"),
        ("cat", 2) => Some("player/GirlRED"),
        ("cat", 3) => Some("player/GirlSkin"),
        ("ron", 0) => Some("player/MakSkin"),
        ("ron", 1) => Some("player/MakBLUE"),
        ("ron", 2) => Some("player/MakRED"),
        ("ron", 3) => Some("player/MakSkin3"),
        ("fatman", 0) => Some("player/Fatman_default"),
        ("fatman", 1) => Some("player/Fatman_blue"),
        ("fatman", 2) => Some("player/Fatman_red"),
        ("fatman", 3) => Some("player/Fatman_green"),
        ("fatman", 4) => Some("player/Fatman_sand"),
        ("fatman", 5) => Some("player/Fatman_blood"),
        ("kc_301f", 0) => Some("player/KC_301F_default"),
        ("kc_301f", 1) => Some("player/KC_301F_blue"),
        ("kc_301f", 2) => Some("player/KC_301F_red"),
        ("paul", 0) => Some("player/paul_default"),
        ("paul", 1) => Some("player/paul_blue"),
        ("paul", 2) => Some("player/PAUL_RED"),
        ("rd_600m", 0) => Some("player/RD_600M_default"),
        ("rd_600m", 1) => Some("player/RD_600M_blue"),
        ("rd_600m", 2) => Some("player/RD_600M_red"),
        ("rock_ray", 0) => Some("player/Rock_Ray_default"),
        ("rock_ray", 1) => Some("player/Rock_Ray_blue"),
        ("rock_ray", 2) => Some("player/Rock_Ray_red"),
        _ => None,
    };
    if let Some(m) = mapped {
        cands.push(m.to_string());
    }
    if let Some(eff_tex) = effector_tex {
        let s = String::from_utf8_lossy(eff_tex);
        if let Some(stem) = s.strip_prefix("Interface/").or_else(|| s.strip_prefix("interface/")) {
            cands.push(format!("player/{stem}"));
        } else {
            cands.push(s.into_owned());
        }
    }
    cands
}

pub(in crate::frontend::sdl3_window) fn load_player_preview_3d(
    data_dir: Option<&Path>,
    tex_dir: Option<&Path>,
    model: &[u8],
    color: i32,
    effector_name: Option<&[u8]>,
) -> Option<PlayerPreview3D> {
    let data = data_dir?;
    let safe_name = !model.is_empty() && model.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_');
    if !safe_name {
        return None;
    }
    let filename = format!("{}.smd", String::from_utf8_lossy(model));
    let model_path = find_path_ci(data, &["models", "players", &filename])?;
    let bytes = std::fs::read(model_path).ok()?;
    let mut mesh = SmdModelData::parse(&bytes).ok()?;
    mesh.prepare_rigid_player_preview();

    let scripts = crate::renderer::formats::effector::EffectorScriptIndex::scan_directory(data).ok();
    let mut eff_tex: Option<Vec<u8>> = None;
    if let Some(idx) = scripts.as_ref() {
        let eff_candidates: Vec<String> = {
            let mut c = Vec::new();
            if let Some(eff) = effector_name && !eff.is_empty() {
                c.push(String::from_utf8_lossy(eff).into_owned());
            }
            let default_eff = String::from_utf8_lossy(&mesh.default_effector).into_owned();
            if !default_eff.is_empty() {
                c.push(default_eff);
            }
            c
        };
        for cand in &eff_candidates {
            if let Some(body) = idx.get(cand)
                && let Ok(parsed) = crate::renderer::formats::effector::parse_ui_effector_body(body)
                && let Some(tex_name) = parsed.texture_name
            {
                eff_tex = Some(tex_name);
                break;
            }
        }
    }
    let mut texture = None;
    if let Some(td) = tex_dir {
        for tex_name in player_skin_texture_candidates(model, color, eff_tex.as_deref()) {
            if let Some(t) = upload_rgba_texture(td, tex_name.as_bytes(), false) {
                texture = Some(t);
                break;
            }
        }
    }
    Some(PlayerPreview3D {
        model_name: model.to_vec(),
        color,
        mesh,
        texture,
    })
}

fn find_path_ci(base: &Path, parts: &[&str]) -> Option<std::path::PathBuf> {
    let mut cur = base.to_path_buf();
    for part in parts {
        let direct = cur.join(part);
        if direct.exists() {
            cur = direct;
            continue;
        }
        let mut found = None;
        for entry in std::fs::read_dir(&cur).ok()?.flatten() {
            if entry.file_name().to_string_lossy().eq_ignore_ascii_case(part) {
                found = Some(entry.path());
                break;
            }
        }
        cur = found?;
    }
    Some(cur)
}

pub(in crate::frontend::sdl3_window) unsafe fn draw_player_preview_3d(
    preview: &PlayerPreview3D,
    vp: (i32, i32, i32, i32),
    elapsed_s: f32,
) { unsafe {
    let (vx, vy, vw, vh) = vp;
    if vw <= 1 || vh <= 1 {
        return;
    }
    let (bmin, bmax) = (preview.mesh.bounds_min, preview.mesh.bounds_max);
    let cx = (bmin[0] + bmax[0]) * 0.5;
    let cy = (bmin[1] + bmax[1]) * 0.5;
    let cz = (bmin[2] + bmax[2]) * 0.5;
    let span_x = (bmax[0] - bmin[0]).abs();
    let span_y = (bmax[1] - bmin[1]).abs();
    let span_z = (bmax[2] - bmin[2]).abs();
    let height = span_z.max(1.0);
    let radius = span_x.max(span_y).max(height * 0.5).max(1.0);

    crate::frontend::gl_backend::flush();
    glViewport(vx, vy, vw, vh);
    glClear(GL_DEPTH_BUFFER_BIT);

    let aspect = (vw as f64) / (vh as f64);
    let near = 1.0f64;
    let top = near * 0.45;
    let right = top * aspect;
    glMatrixMode(GL_PROJECTION);
    glLoadIdentity();
    glFrustum(-right, right, -top, top, near, f64::from(radius * 20.0));

    glMatrixMode(GL_MODELVIEW);
    glLoadIdentity();
    let dist = (height * 0.62 / 0.45).max(radius * 2.1);
    glTranslatef(0.0, 0.0, -dist);
    glRotatef(-90.0, 1.0, 0.0, 0.0);
    glRotatef(180.0 + elapsed_s * 35.0, 0.0, 0.0, 1.0);
    glTranslatef(-cx, -cy, -cz);

    glDisable(GL_BLEND);
    glEnable(GL_DEPTH_TEST);
    glDepthFunc(GL_LEQUAL);
    glColor4f(1.0, 1.0, 1.0, 1.0);

    if let Some(tex) = preview.texture {
        glEnable(GL_TEXTURE_2D);
        glBindTexture(GL_TEXTURE_2D, tex.id);
    } else {
        glDisable(GL_TEXTURE_2D);
    }

    glBegin(GL_TRIANGLES);
    for &(vi, ti) in &preview.mesh.faces {
        for corner in 0..3 {
            if let Some(tc) = preview.mesh.texcoords.get(usize::from(ti[corner])) {
                glTexCoord2f(tc[0], tc[1]);
            }
            if let Some(v) = preview.mesh.vertices.get(usize::from(vi[corner])) {
                glVertex3f(v[0], v[1], v[2]);
            }
        }
    }
    glEnd();

    glDisable(GL_TEXTURE_2D);
    glDepthFunc(GL_LESS);
    glDisable(GL_DEPTH_TEST);
    crate::frontend::gl_backend::flush();
}}

pub(in crate::frontend::sdl3_window) unsafe fn draw_desk_logo_3d(logo: &mut DeskLogo3D, win_w: i32, win_h: i32, elapsed_s: f32) { unsafe {
    let (bmin, bmax) = (logo.model.bounds_min, logo.model.bounds_max);
    let cx = (bmin[0] + bmax[0]) * 0.5;
    let cy = (bmin[1] + bmax[1]) * 0.5;
    let cz = (bmin[2] + bmax[2]) * 0.5;
    let half_w = (bmax[0] - bmin[0]) * 0.5;
    let half_h = (bmax[1] - bmin[1]) * 0.5;
    let half_d = (bmax[2] - bmin[2]) * 0.5;
    let extent = half_w.max(half_h).max(half_d).max(1.0);


    let aspect = (win_w.max(1) as f64) / (win_h.max(1) as f64);
    let near = 0.5f64;
    let top = near * 0.55;
    let right = top * aspect;
    glMatrixMode(GL_PROJECTION);
    glLoadIdentity();
    glFrustum(-right, right, -top, top, near, 500.0);

    glMatrixMode(GL_MODELVIEW);
    glLoadIdentity();
    glTranslatef(0.0, -extent * 0.08, -extent * 2.15);
    glRotatef(elapsed_s * 45.0, 0.0, 1.0, 0.0);
    glRotatef(180.0, 0.0, 0.0, 1.0);
    glTranslatef(-cx, -cy, -cz);

    glDisable(GL_BLEND);
    glEnable(GL_DEPTH_TEST);
    glDepthFunc(GL_LEQUAL);
    glEnable(GL_TEXTURE_2D);
    glColor4f(1.0, 1.0, 1.0, 1.0);

    if let Some(fire) = &mut logo.fire {
        if logo.fire_texture_id != 0 {
            let target_frame = (elapsed_s * 25.0) as u32;
            let pixels = fire.advance(target_frame);
            glBindTexture(GL_TEXTURE_2D, logo.fire_texture_id);
            glTexImage2D(
                GL_TEXTURE_2D,
                0,
                GL_RGBA as c_int,
                128,
                128,
                0,
                GL_RGBA,
                GL_UNSIGNED_BYTE,
                pixels.as_ptr().cast(),
            );
            let inv_span = 0.5 / extent;
            glBegin(GL_TRIANGLES);
            for &(vi, ti) in &logo.model.faces {
                let v0 = logo.model.vertices[vi[0] as usize];
                let v1 = logo.model.vertices[vi[1] as usize];
                let v2 = logo.model.vertices[vi[2] as usize];
                let tc0 = logo.model.texcoords[ti[0] as usize];
                let tc1 = logo.model.texcoords[ti[1] as usize];
                let tc2 = logo.model.texcoords[ti[2] as usize];
                let fire_tcs = fire_uv_for_face(v0, v1, v2, [tc0, tc1, tc2], inv_span);
                let verts = [v0, v1, v2];
                for k in 0..3 {
                    glTexCoord2f(fire_tcs[k][0] * 4.0, fire_tcs[k][1] * 4.0);
                    glVertex3f(verts[k][0], verts[k][1], verts[k][2]);
                }
            }
            glEnd();
        }
    }

    glEnable(GL_BLEND);
    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
    glBindTexture(GL_TEXTURE_2D, logo.texture.id);
    glBegin(GL_TRIANGLES);
    for &(vi, ti) in &logo.model.faces {
        for k in 0..3 {
            let v = logo.model.vertices[vi[k] as usize];
            let tc = logo.model.texcoords[ti[k] as usize];
            glTexCoord2f(tc[0], tc[1]);
            glVertex3f(v[0], v[1], v[2]);
        }
    }
    glEnd();
    glDepthFunc(GL_LESS);
    glDisable(GL_TEXTURE_2D);
    glDisable(GL_DEPTH_TEST);
}}
