//! Surface, sky, wave-deformation, fog, glow, and visibility OpenGL helpers.

use std::os::raw::c_int;

use crate::renderer::formats::resource::{
    apply_texcoord_mods, lava_preview_uv,
    ShaderColorMode, TexCoordMod, TexGenMode, WaveDeformSpec,
};
use crate::renderer::formats::slv_geometry::Vertex;

use super::gl::*;
use super::types::*;

unsafe fn draw_sky_faces(sky: &SkyPreview, sky_rend_type: bool, origin: [f32; 3]) {
    // BuildSkyboxFaceVertex (0x200700d0): signed axes at 0x200ab434,
    // remapped by 0x200ab47c into the loader's ft, bk, lf, rt, dn, up order.
    let d = 1024.0;
    let low = -256.0;
    let high = 768.0;
    let faces = [
        [[d,-d,low], [-d,-d,low], [-d,-d,high], [d,-d,high]],
        [[-d,d,low], [d,d,low], [d,d,high], [-d,d,high]],
        [[-d,-d,low], [-d,d,low], [-d,d,high], [-d,-d,high]],
        [[d,d,low], [d,-d,low], [d,-d,high], [d,d,high]],
        [[-d,d,low], [-d,-d,low], [d,-d,low], [d,d,low]],
        [[d,d,high], [d,-d,high], [-d,-d,high], [-d,d,high]],
    ];
    unsafe {
        // Match DrawSkyAndCloudLayers (0x20070250) r_SkyRendType state:
        // nonzero -> 0x40000100 (opaque + GL_ALPHA_TEST GL_GEQUAL 0.5)
        // zero    -> 0x165      (GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA + alpha test off)
        if sky_rend_type {
            glDisable(GL_BLEND);
            glEnable(GL_ALPHA_TEST);
            glAlphaFunc(GL_GEQUAL, 0.5);
        } else {
            glEnable(GL_BLEND);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            glDisable(GL_ALPHA_TEST);
        }
        for (texture, vertices) in sky.faces.iter().zip(faces) {
            if *texture == 0 { continue; }
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, *texture);
            // Live RendOGL sky border RGB (0x2049de9c) for the stock skies.
            glColor4f(0.988235, 0.988235, 0.988235, 1.0);
            glBegin(GL_QUADS);
            for (p, uv) in vertices.iter().zip([[0.0125,0.9875], [0.9875,0.9875], [0.9875,0.0125], [0.0125,0.0125]]) {
                glTexCoord2f(uv[0], uv[1]);
                glVertex3f(origin[0]+p[0], origin[1]+p[1], origin[2]+p[2]);
            }
            glEnd();
        }
    }
}

// DrawSkyAndCloudLayers (0x20070250) uses nested rectangles, split into
// six fans per band, plus one center fan (table at 0x200ab498).
fn cloud_fans(gradient: SkyGradient, mut submit: impl FnMut(&[([f32; 2], usize)])) {
    let rect = |radius: f32| {
        let [x, y] = gradient.point;
        let norm = |v: f32| (v / 32768.).clamp(-1., 1.);
        [norm(x-radius), norm(x+radius), norm(y-radius), norm(y+radius)]
    };
    let mut outer = [-1., 1., -1., 1.];
    for level in [2, 1] {
        let inner = rect(gradient.zones[level-1]);
        for side in 0..2 {
            let a = ([inner[side], inner[2]], level);
            let b = ([inner[side], inner[3]], level);
            let c = ([outer[side], outer[2]], level+1);
            let d = ([outer[side], outer[3]], level+1);
            submit(&[a, ([inner[side], outer[2]], level+1), c, b]);
            submit(&[b, c, d, ([inner[side], outer[3]], level+1)]);
        }
        for corner in [2, 3] {
            submit(&[([inner[0],outer[corner]],level+1),
                ([inner[0],inner[corner]],level),
                ([inner[1],inner[corner]],level),
                ([inner[1],outer[corner]],level+1)]);
        }
        outer = inner;
    }
    let [l,r,b,t] = outer;
    submit(&[(gradient.point.map(|v| v/32768.),0),([l,b],1),([l,t],1),([r,t],1),([r,b],1),([l,b],1)]);
}

#[test]
fn sky_cloud_fans_cover_plane_once_with_scripted_color_zones() {
    let gradient = SkyGradient {
        point: [3500., 2000.], zones: [4000., 6000.], colors: [[1.; 3]; 4],
    };
    let mut total = 0.;
    let mut counts = [0; 4];
    cloud_fans(gradient, |fan| {
        for &(_, level) in fan { counts[level] += 1; }
        if fan.len() == 6 {
            assert_eq!(fan[0], ([3500./32768., 2000./32768.], 0));
            assert_eq!(fan[1], ([-500./32768., -2000./32768.], 1));
            assert_eq!(fan[1], fan[5]);
        }
        let [x, y] = fan[0].0;
        for pair in fan[1..].windows(2) {
            let [a, b] = pair[0].0;
            let [c, d] = pair[1].0;
            total += ((a-x)*(d-y) - (b-y)*(c-x)).abs() / 2.;
        }
    });
    assert_eq!(counts, [1, 15, 24, 14]);
    assert!((total - 4.).abs() < 1e-5);
}

pub(super) unsafe fn draw_sky_preview(sky: &SkyPreview, time: f32, sky_rend_type: bool,
    origin: [f32; 3], planes: Option<&[[f32; 4]; 4]>) {
    let active_lightning = sky.lightning.as_ref().and_then(|cell| {
        let mut rt = cell.borrow_mut();
        rt.update(time).map(|(dir, dist)| (rt.texture, rt.depth, rt.size, dir, dist))
    });
    let cloud_boost = if active_lightning.is_some() { 1.5 } else { 1.0 };
    unsafe {
        glDisable(GL_CULL_FACE);
        for (index, layer) in sky.layers.iter().enumerate() {
            glDisable(GL_ALPHA_TEST);
            if index == 0 { glDisable(GL_BLEND); } else {
                glEnable(GL_BLEND);
                glBlendFunc(GL_ONE, GL_ONE);
            }
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, layer.cloud);
            let quad = cloud_preview_quad(layer.depth, layer.size, layer.speed, time);
            if !layer.smooth {
                glColor4f(1.,1.,1.,1.);
                glBegin(GL_QUADS);
                for ([x,y,z],[u,v]) in quad {
                    glTexCoord2f(u,v);
                    glVertex3f(origin[0]+x,origin[1]+y,origin[2]+z);
                }
                glEnd();
                continue;
            }
            cloud_fans(layer.gradient, |fan| {
                let z = layer.depth / 16.;
                if let Some(planes) = planes {
                    let mut lo = [origin[0]+1024., origin[1]+1024., origin[2]+z];
                    let mut hi = [origin[0]-1024., origin[1]-1024., origin[2]+z];
                    for (pos, _) in fan {
                        for k in 0..2 {
                            let p = origin[k] + pos[k]*1024.;
                            lo[k] = lo[k].min(p);
                            hi[k] = hi[k].max(p);
                        }
                    }
                    if super::render::aabb_outside_frustum(planes, lo, hi) { return; }
                }
                glBegin(GL_TRIANGLE_FAN);
                for &([x,y], level) in fan {
                    let [r,g,b] = layer.gradient.colors[level].map(|c| (c * cloud_boost).min(1.));
                    glColor4f(r,g,b,1.);
                    glTexCoord2f((1.+x)*layer.size + quad[0].1[0], (1.+y)*layer.size + quad[0].1[1]);
                    glVertex3f(origin[0]+x*1024.,origin[1]+y*1024.,origin[2]+z);
                }
                glEnd();
            });
        }
        draw_sky_faces(sky, sky_rend_type, origin);
        glDisable(GL_ALPHA_TEST);
        if let Some((bolt_tex, bolt_depth, _bolt_size, dir, dist)) = active_lightning {
            if bolt_tex != 0 {
                let r = (dist / 16.0).clamp(200.0, 850.0);
                let cx = origin[0] + dir[0] * r;
                let cy = origin[1] + dir[1] * r;
                let cz = origin[2] + dir[2] * r;
                let horiz = dir[0].hypot(dir[1]).max(1e-4);
                let right = [-dir[1] / horiz, dir[0] / horiz, 0.0];
                let half_w = (bolt_depth / 16.0).clamp(64.0, 256.0);
                let half_h = half_w * 1.5;
                glEnable(GL_BLEND);
                glBlendFunc(GL_ONE, GL_ONE);
                glDepthMask(0);
                glEnable(GL_TEXTURE_2D);
                glBindTexture(GL_TEXTURE_2D, bolt_tex);
                glColor4f(1.0, 1.0, 1.0, 1.0);
                glBegin(GL_QUADS);
                glTexCoord2f(0.0, 1.0);
                glVertex3f(cx - right[0] * half_w, cy - right[1] * half_w, cz - half_h);
                glTexCoord2f(1.0, 1.0);
                glVertex3f(cx + right[0] * half_w, cy + right[1] * half_w, cz - half_h);
                glTexCoord2f(1.0, 0.0);
                glVertex3f(cx + right[0] * half_w, cy + right[1] * half_w, cz + half_h);
                glTexCoord2f(0.0, 0.0);
                glVertex3f(cx - right[0] * half_w, cy - right[1] * half_w, cz + half_h);
                glEnd();
                glDepthMask(1);
                glDisable(GL_BLEND);
            }
        }
        glDisable(GL_ALPHA_TEST);
        glDisable(GL_BLEND);
        glColor4f(1.0, 1.0, 1.0, 1.0);
    }
}

pub(super) unsafe fn apply_cull_mode(cull_mode: u8) { unsafe {
    match cull_mode {
        0 => {
            glEnable(GL_CULL_FACE);
            glCullFace(GL_FRONT);
        }
        1 => {
            glEnable(GL_CULL_FACE);
            glCullFace(GL_BACK);
        }
        _ => {
            glDisable(GL_CULL_FACE);
        }
    }
}}

pub(super) fn surface_lod_indices<'a>(
    surf: &'a LoadedSurface,
    cam_pos: [f32; 3],
    cam_forward: [f32; 3],
    lod_bias: f32,
) -> std::borrow::Cow<'a, [u32]> {
    let Some(src) = &surf.patch_source else {
        return std::borrow::Cow::Borrowed(&surf.indices);
    };
    let dot = (surf.center[0] - cam_pos[0]) * cam_forward[0]
        + (surf.center[1] - cam_pos[1]) * cam_forward[1]
        + (surf.center[2] - cam_pos[2]) * cam_forward[2];
    let depth = (dot.abs() - src.radius).max(1.0);
    match crate::renderer::formats::slv_geometry::Geometry::filter_patch_lod_indices(
        src.grid_width,
        src.grid_height,
        &src.row_lod_errors,
        &src.col_lod_errors,
        lod_bias,
        depth,
    ) {
        Some(filtered) => std::borrow::Cow::Owned(filtered),
        None => std::borrow::Cow::Borrowed(&surf.indices),
    }
}

#[test]
fn fog_uv_uses_forward_depth_and_clips_at_the_volume_plane() {
    let fog = BspFogVolume {
        min: [0.0; 3], max: [144.0; 3], color: [1.0; 3],
        density: 300.0, texture_depth_scale: 1.0, axis: 1, fog_gen: None,
    };
    let uv = |eye_z, x, z| fog.prepare([0.0, 0.0, eye_z], 0.0).uv([0.0, 1.0, 0.0], [x, 150.0, z]);
    assert_eq!(uv(55.0, 0.0, 0.0), [150.0 / 4800.0 + 1.0 / 512.0, 30.5 / 32.0]);
    assert_eq!(uv(55.0, 0.0, 0.0), uv(55.0, 72.0, 144.0));
    assert_eq!(uv(200.0, 0.0, 144.0)[1], 0.03125);
    assert_eq!(uv(200.0, 0.0, 88.0)[1], 0.03125 + 0.96875 / 2.0);
    let shared = BspFogVolume { texture_depth_scale: 0.5, ..fog };
    let eye = [0.0, 0.0, 55.0];
    let point = [0.0, 150.0, 72.0];
    let view = shared.prepare(eye, 0.0);
    assert_eq!(view.uv([0.0, 1.0, 0.0], point)[0], 150.0 / 9600.0 + 1.0 / 512.0);
    assert_eq!(view.alpha(point, true), fog.prepare(eye, 0.0).alpha(point, true));
}

pub(super) unsafe fn draw_surface_fog_pass(
    surf: &LoadedSurface,
    fog: BspFogVolume,
    lod_indices: &[u32],
    cam_pos: [f32; 3],
    cam_forward: [f32; 3],
    fog_texture: u32,
    two_part_fog: bool,
    fog_quality_high: bool,
    time_sec: f32,
) {
    unsafe {
        let view = fog.prepare(cam_pos, time_sec);
        if !fog_quality_high && fog_texture != 0 {
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, fog_texture);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            glColor4f(fog.color[0], fog.color[1], fog.color[2], 1.0);
            glBegin(GL_TRIANGLES);
            for &idx in lod_indices {
                let p = surf.vertices[idx as usize].position;
                let [s, t] = view.uv(cam_forward, p);
                glTexCoord2f(s, t);
                glVertex3f(p[0], p[1], p[2]);
            }
            glEnd();
            glDisable(GL_TEXTURE_2D);
            return;
        }
        let draw_pass = |src: u32, dst: u32, color_fn: &dyn Fn(f32) -> [f32; 4]| {
            glBlendFunc(src, dst);
            glBegin(GL_TRIANGLES);
            for &idx in lod_indices {
                let p = surf.vertices[idx as usize].position;
                let c = color_fn(view.alpha(p, fog_quality_high))
                    .map(|v| f32::from((v * 255.) as u8) / 255.);
                glColor4f(c[0], c[1], c[2], c[3]);
                glVertex3f(p[0], p[1], p[2]);
            }
            glEnd();
        };
        if two_part_fog {
            // BeginEffectorRenderBuffersWithLightmap (0x2006fbc0):
            // r_TwoPartFog != 0 splits into 0x13 (GL_DST_COLOR, GL_ZERO) + 0x22 (GL_ONE, GL_ONE).
            draw_pass(GL_DST_COLOR, GL_ZERO, &|a| { let inv = 1.0 - a; [inv, inv, inv, 1.0] });
            draw_pass(GL_ONE, GL_ONE, &|a| [fog.color[0] * a, fog.color[1] * a, fog.color[2] * a, 1.0]);
        } else {
            draw_pass(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA, &|a| [fog.color[0], fog.color[1], fog.color[2], a]);
        }
    }
}

unsafe fn draw_surface_base(surf: &LoadedSurface, indices: &[u32], opaque: bool, lightmap_first: bool) { unsafe {
    glBegin(GL_TRIANGLES);
    // Inside glBegin, Mesa interpolates even a constant color like OG's
    // vertex array. Setting it before glBegin shifts some lightmapped
    // pixels by one level. Other passes supply their own current color.
    if opaque {
        glColor4f(surf.tint[0], surf.tint[1], surf.tint[2], 1.0);
    }
    for &idx in indices {
        let v = &surf.vertices[idx as usize];
        let (a, b) = if lightmap_first { (v.lightmap_uv, v.texture_uv) } else { (v.texture_uv, v.lightmap_uv) };
        glTexCoord2f(a[0], a[1]);
        glTexCoord2fLightmap(b[0], b[1]);
        glVertex3f(v.position[0], v.position[1], v.position[2]);
    }
    glEnd();
}}

#[inline]
pub(super) fn wave_deformed_position_scaled(
    v: &Vertex,
    wave: Option<WaveDeformSpec>,
    time: f32,
    opts: &super::RenderOptions,
) -> [f32; 3] {
    use crate::renderer::formats::resource::DeformKind;
    let Some(w) = wave else { return v.position };
    let div = if w.div.abs() > 1e-4 { w.div } else { 150.0 };
    let amp = w.amp * opts.wave_scale;
    let p = v.position;
    let (phase, dir) = match w.kind {
        DeformKind::Bulge => (time * w.freq + w.phase, v.normal),
        DeformKind::Wave => {
            // RendOGL 200432f0 indexes the 1024-entry table initialized
            // at 2006f5f0 with both endpoints of the sine period included.
            let t = f64::from(opts.material_time.unwrap_or(time));
            let sum = f64::from(p[0]) + f64::from(p[2]) + f64::from(p[1]);
            let cycles = t * f64::from(w.freq) + sum * f64::from(div.recip()) + f64::from(w.phase);
            let index = (cycles * 1024.0).round_ties_even() as i64 & 1023;
            // 200436c8 keeps the displacement in an x87 register until
            // each deformed coordinate is stored.
            let disp = f64::from(w.level) + f64::from(opts.wave_scale)
                * f64::from(super::WAVE_SINE[index as usize]) * f64::from(w.amp);
            return std::array::from_fn(|i| (f64::from(p[i]) + f64::from(v.normal[i]) * disp) as f32);
        }
        DeformKind::Squeeze => (
            time * w.freq + (p[0] + p[1] + p[2] + v.texture_uv[0] + v.texture_uv[1]) / div + w.phase,
            v.normal,
        ),
        DeformKind::FromCenter => {
            let len = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            if len <= 1e-4 {
                return p;
            }
            (time * w.freq + w.phase, [p[0] / len, p[1] / len, p[2] / len])
        }
    };
    let disp = w.level + amp * (phase * std::f32::consts::TAU).sin();
    [p[0] + dir[0] * disp, p[1] + dir[1] * disp, p[2] + dir[2] * disp]
}

// Simple animated walls share a single offset or rotation across the draw.
// Keep ordered chains and position-dependent modifiers on the general path.
pub(super) enum LayerUv<'a> {
    Turbulence { amp: f32, phase: f32, stretch: Option<f32> },
    Offset([f32; 2]),
    Rotation(f32, f32),
    General(&'a [TexCoordMod], f32),
}

impl<'a> LayerUv<'a> {
    pub(super) fn prepare(mods: &'a [TexCoordMod], time: f32) -> Self {
        match mods {
            [TexCoordMod::Turbulence { amp, phase, freq }, tail @ ..]
                if time.is_finite() && matches!(tail, [] | [TexCoordMod::Stretch { .. }]) =>
            {
                // Liquid layers share one stretch wave and phase across all vertices.
                let stretch = match tail {
                    [TexCoordMod::Stretch { form, base, amp, phase, freq }] => {
                        crate::renderer::formats::resource::stretch_factor(
                            *form, *base, *amp, *phase, *freq, time)
                    }
                    _ => None,
                };
                Self::Turbulence { amp: *amp, phase: time.mul_add(*freq, *phase), stretch }
            }
            [TexCoordMod::Scroll(speed)] if time.is_finite() =>
                Self::Offset(crate::renderer::formats::resource::scroll_offset(*speed, time)),
            [TexCoordMod::Rotate(rate)] if time.is_finite() => {
                let (s, c) = crate::renderer::formats::resource::rotation_components(*rate, time);
                Self::Rotation(s, c)
            }
            _ => Self::General(mods, time),
        }
    }

    pub(super) fn apply(&self, uv: [f32; 2], pos: [f32; 3]) -> [f32; 2] {
        if !uv[0].is_finite() || !uv[1].is_finite() { return uv; }
        match *self {
            Self::Turbulence { amp, phase, stretch } => {
                let mut out = crate::renderer::formats::resource::turbulent_uv(uv, pos, amp, phase);
                if let Some(inv) = stretch {
                    out = out.map(|v| ((f64::from(v) - 0.5) * f64::from(inv) + 0.5) as f32);
                }
                out
            }
            Self::Offset([du, dv]) => [uv[0] + du, uv[1] + dv],
            Self::Rotation(s, c) => {
                let (u, v) = (uv[0] - 0.5, uv[1] - 0.5);
                [u * c - v * s + 0.5, u * s + v * c + 0.5]
            }
            Self::General(mods, time) => apply_texcoord_mods(uv, pos, time, mods),
        }
    }
}

#[test]
fn prepared_layer_uv_matches_ordered_modifiers() {
    use TexCoordMod::{Rotate, Scroll};
    let panel = [Scroll([0.6, 0.6])];
    let offset = LayerUv::prepare(&panel, 2048.0).apply([0.0; 2], [0.0; 3]);
    assert_eq!(offset, [-0.19995117; 2]);
    let offset = LayerUv::prepare(&panel, 2040.0).apply([0.0; 2], [0.0; 3]);
    assert_eq!(offset, [-0.99995136, 0.0]);
    let scroll = Scroll([-0.25, 4.0]);
    let rotation = Rotate(45.0);
    let turb = TexCoordMod::Turbulence { amp: 0.2, phase: 0.1, freq: 0.02 };
    let stretch = TexCoordMod::Stretch { form: 7, base: 1.0, amp: 0.1, phase: 64.0, freq: 0.3 };
    for mods in [&[scroll][..], &[rotation], &[scroll, rotation], &[rotation, scroll],
                 &[turb], &[turb, stretch], &[turb, rotation]] {
        for t in [-2.0, 0.0, 2.03833, f32::INFINITY] {
            let prepared = LayerUv::prepare(mods, t);
            for uv in [[0.0, 1.0], [-4.25, 0.8], [0.25, f32::INFINITY]] {
                let pos = [15328.0, 192.0, 8.0];
                assert_eq!(prepared.apply(uv, pos), apply_texcoord_mods(uv, pos, t, mods));
            }
        }
    }
}

pub(super) unsafe fn draw_surface_animated_base(
    surf: &LoadedSurface,
    indices: &[u32],
    cam_pos: [f32; 3],
    rot: Option<&RotatingBrush>,
    time: f32,
    opts: &super::RenderOptions,
    opaque_textures: Option<(u32, u32)>,
) {
    // Fixed-function GL modulates in unit order. Match the shader's
    // (primary * lightmap) * diffuse, including intermediate rounding.
    let lightmap_first = opaque_textures.is_some_and(|(_, lm)| lm != 0)
        && !crate::frontend::gl_backend::is_modern();
    if let Some((diffuse, lm)) = opaque_textures {
        unsafe { glBindTexture(GL_TEXTURE_2D, if lightmap_first { lm } else { diffuse }); }
        set_lightmap_texture(if lightmap_first { diffuse } else { lm });
    }
    if !surf.lava_animation
        && surf.wave_deform.is_none()
        && surf.base_tc_mod.is_none()
        && surf.tc_mods.is_empty()
        && surf.tex_gen == TexGenMode::Base
        && surf.rgb_wave.is_none()
        && surf.alpha_wave.is_none()
        && surf.rgb_mode == ShaderColorMode::Identity
        && surf.alpha_mode == ShaderColorMode::Identity
    {
        unsafe { draw_surface_base(surf, indices, opaque_textures.is_some(), lightmap_first) };
        return;
    }
    unsafe {
        let mut mv = [0.0f32; 16];
        if surf.tex_gen == TexGenMode::SphereMap {
            glGetFloatv(GL_MODELVIEW_MATRIX, mv.as_mut_ptr());
        }
        let per_vertex_color = matches!(
            surf.rgb_mode,
            ShaderColorMode::Vertex | ShaderColorMode::OneMinusVertex | ShaderColorMode::LightingDiffuse
        ) || matches!(
            surf.alpha_mode,
            ShaderColorMode::Vertex | ShaderColorMode::OneMinusVertex
        );
        let material_time = opts.material_time.unwrap_or(time);
        let base_rgb = match surf.rgb_mode {
            ShaderColorMode::Wave(w) => {
                let c = w.eval(material_time).clamp(0.0, 1.0);
                [c, c, c]
            }
            ShaderColorMode::Fixed | ShaderColorMode::Entity => [surf.tint[0], surf.tint[1], surf.tint[2]],
            ShaderColorMode::OneMinusEntity => [1.0 - surf.tint[0], 1.0 - surf.tint[1], 1.0 - surf.tint[2]],
            _ => [1.0, 1.0, 1.0],
        };
        let base_alpha = match surf.alpha_mode {
            ShaderColorMode::Wave(w) => w.eval(material_time).clamp(0.0, 1.0),
            ShaderColorMode::Fixed | ShaderColorMode::Entity => surf.tint[3],
            ShaderColorMode::OneMinusEntity => 1.0 - surf.tint[3],
            _ => surf.tint[3],
        };
        let tc = LayerUv::prepare(&surf.tc_mods, material_time);
        glBegin(GL_TRIANGLES);
        if !per_vertex_color {
            glColor4f(base_rgb[0], base_rgb[1], base_rgb[2], base_alpha);
        }
        for &idx in indices {
            let v = &surf.vertices[idx as usize];
            if per_vertex_color {
                let vc = [
                    f32::from(v.color[0]) / 255.0,
                    f32::from(v.color[1]) / 255.0,
                    f32::from(v.color[2]) / 255.0,
                    f32::from(v.color[3]) / 255.0,
                ];
                let rgb = match surf.rgb_mode {
                    ShaderColorMode::Vertex | ShaderColorMode::LightingDiffuse => [vc[0], vc[1], vc[2]],
                    ShaderColorMode::OneMinusVertex => [1.0 - vc[0], 1.0 - vc[1], 1.0 - vc[2]],
                    _ => base_rgb,
                };
                let a = match surf.alpha_mode {
                    ShaderColorMode::Vertex => vc[3],
                    ShaderColorMode::OneMinusVertex => 1.0 - vc[3],
                    _ => base_alpha,
                };
                glColor4f(rgb[0], rgb[1], rgb[2], a);
            }
            // RendOGL deforms the batch before generating any layer's UVs.
            let pos = wave_deformed_position_scaled(v, surf.wave_deform, time, opts);
            let mut uv = match surf.tex_gen {
                TexGenMode::Base => {
                    if surf.lava_animation {
                        lava_preview_uv(v.texture_uv, pos, time)
                    } else {
                        v.texture_uv
                    }
                }
                TexGenMode::Environment => crate::renderer::formats::slv_geometry::environment_texture_uv(
                    pos,
                    v.normal,
                    cam_pos,
                    [1.0, 1.0],
                )
                .unwrap_or(v.texture_uv),
                TexGenMode::SphereMap => [
                    (v.normal[0] * mv[0] + v.normal[1] * mv[4] + v.normal[2] * mv[8] + 1.0) * 0.5,
                    (1.0 - (v.normal[0] * mv[1] + v.normal[1] * mv[5] + v.normal[2] * mv[9])) * 0.5,
                ],
                TexGenMode::SphereMapEnvironment => {
                    let n = if let Some(r) = rot {
                        r.rotate_vector(v.normal, time, false)
                    } else {
                        v.normal
                    };
                    [(n[0] + 1.0) * 0.5, (n[1] + 1.0) * 0.5]
                }
            };
            if let Some((scale, rotate_deg_per_sec)) = surf.base_tc_mod {
                let r = crate::renderer::formats::slv_geometry::rotate_uv(
                    uv,
                    rotate_deg_per_sec,
                    material_time,
                );
                uv = [
                    (r[0] - 0.5) * scale[0] + 0.5,
                    (r[1] - 0.5) * scale[1] + 0.5,
                ];
            }
            if !surf.tc_mods.is_empty() {
                uv = tc.apply(uv, pos);
            }
            let (a, b) = if lightmap_first { (v.lightmap_uv, uv) } else { (uv, v.lightmap_uv) };
            glTexCoord2f(a[0], a[1]);
            glTexCoord2fLightmap(b[0], b[1]);
            glVertex3f(pos[0], pos[1], pos[2]);
        }
        glEnd();
    }
}

pub(super) unsafe fn draw_extra_wall_layers(
    surf: &LoadedSurface,
    lod_indices: &[u32],
    cam_pos: [f32; 3],
    rot: Option<&RotatingBrush>,
    time: f32,
    opts: &super::RenderOptions,
) {
    use crate::renderer::formats::resource::WallEffectBlend;
    unsafe {
        let mut mv = [0.0f32; 16];
        for layer in &surf.extra_wall_layers {
            let tex_id = layer.texture_at(opts.material_time.unwrap_or(time));
            if tex_id == 0 {
                continue;
            }
            match layer.blend {
                WallEffectBlend::DstColorSrcAlpha => {
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_DST_COLOR, GL_SRC_ALPHA);
                }
                WallEffectBlend::Additive => {
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_ONE, GL_ONE);
                }
                WallEffectBlend::AdditiveAlpha => {
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE);
                }
                WallEffectBlend::Alpha(_) | WallEffectBlend::VertDecay(_) => {
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                }
                WallEffectBlend::Opaque => {
                    glDisable(GL_BLEND);
                }
            }
            glEnable(GL_TEXTURE_2D);
            glBindTexture(GL_TEXTURE_2D, tex_id);
            if layer.tex_gen == TexGenMode::SphereMap {
                glGetFloatv(GL_MODELVIEW_MATRIX, mv.as_mut_ptr());
            }
            let material_time = opts.material_time.unwrap_or(time);
            let base_rgb = match layer.rgb_mode {
                ShaderColorMode::Wave(w) => {
                    let c = w.eval(material_time).clamp(0.0, 1.0);
                    [c, c, c]
                }
                ShaderColorMode::Fixed | ShaderColorMode::Entity => {
                    [layer.tint[0], layer.tint[1], layer.tint[2]]
                }
                ShaderColorMode::OneMinusEntity => {
                    [1.0 - layer.tint[0], 1.0 - layer.tint[1], 1.0 - layer.tint[2]]
                }
                _ => [1.0, 1.0, 1.0],
            };
            let base_alpha = match layer.alpha_mode {
                ShaderColorMode::Wave(w) => w.eval(material_time).clamp(0.0, 1.0),
                ShaderColorMode::Fixed | ShaderColorMode::Entity => layer.tint[3],
                ShaderColorMode::OneMinusEntity => 1.0 - layer.tint[3],
                _ => layer.tint[3],
            };
            let vert_decay = match layer.blend {
                WallEffectBlend::VertDecay(decay) => Some(decay),
                _ => None,
            };
            let decay_max_z = if vert_decay.is_some() {
                lod_indices
                    .iter()
                    .map(|&idx| surf.vertices[idx as usize].position[2])
                    .fold(-99999.0f32, f32::max)
            } else {
                0.0
            };
            glColor4f(base_rgb[0], base_rgb[1], base_rgb[2], base_alpha);
            let tc = LayerUv::prepare(&layer.tc_mods, material_time);
            glBegin(GL_TRIANGLES);
            for &idx in lod_indices {
                let v = &surf.vertices[idx as usize];
                let pos = wave_deformed_position_scaled(v, surf.wave_deform, time, opts);
                let mut uv = match layer.tex_gen {
                    TexGenMode::Base => v.texture_uv,
                    TexGenMode::Environment => {
                        crate::renderer::formats::slv_geometry::environment_texture_uv(
                            pos,
                            v.normal,
                            cam_pos,
                            [1.0, 1.0],
                        )
                        .unwrap_or(v.texture_uv)
                    }
                    TexGenMode::SphereMap => [
                        (v.normal[0] * mv[0] + v.normal[1] * mv[4] + v.normal[2] * mv[8] + 1.0)
                            * 0.5,
                        (1.0 - (v.normal[0] * mv[1] + v.normal[1] * mv[5] + v.normal[2] * mv[9]))
                            * 0.5,
                    ],
                    TexGenMode::SphereMapEnvironment => {
                        let n = if let Some(r) = rot {
                            r.rotate_vector(v.normal, time, false)
                        } else {
                            v.normal
                        };
                        [(n[0] + 1.0) * 0.5, (n[1] + 1.0) * 0.5]
                    }
                };
                if !layer.tc_mods.is_empty() {
                    uv = tc.apply(uv, pos);
                }
                if let Some(decay) = vert_decay {
                    let a = crate::renderer::formats::resource::vert_decay_alpha(decay, decay_max_z, pos[2])
                        .map_or(base_alpha, |u| f32::from(u) / 255.0);
                    glColor4f(base_rgb[0], base_rgb[1], base_rgb[2], a);
                }
                glTexCoord2f(uv[0], uv[1]);
                glVertex3f(pos[0], pos[1], pos[2]);
            }
            glEnd();
        }
    }
}

pub(super) unsafe fn draw_glow_box(c: [f32; 3], r: f32, cr: f32, cg: f32, cb: f32, ca: f32) {
    unsafe {
        glColor4f(cr, cg, cb, ca);
        glBegin(GL_TRIANGLES);
        let pts = [
            [c[0] - r, c[1] - r, c[2] - r],
            [c[0] + r, c[1] - r, c[2] - r],
            [c[0] + r, c[1] + r, c[2] - r],
            [c[0] - r, c[1] + r, c[2] - r],
            [c[0] - r, c[1] - r, c[2] + r],
            [c[0] + r, c[1] - r, c[2] + r],
            [c[0] + r, c[1] + r, c[2] + r],
            [c[0] - r, c[1] + r, c[2] + r],
        ];
        let tris = [
            [0, 1, 2], [0, 2, 3],
            [4, 5, 6], [4, 6, 7],
            [0, 1, 5], [0, 5, 4],
            [2, 3, 7], [2, 7, 6],
            [0, 3, 7], [0, 7, 4],
            [1, 2, 6], [1, 6, 5],
        ];
        for t in tris {
            for idx in t {
                let p = pts[idx];
                glVertex3f(p[0], p[1], p[2]);
            }
        }
        glEnd();
    }
}

pub(super) fn build_perp_basis(n: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let ref_axis = if n[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let u = [
        ref_axis[1] * n[2] - ref_axis[2] * n[1],
        ref_axis[2] * n[0] - ref_axis[0] * n[2],
        ref_axis[0] * n[1] - ref_axis[1] * n[0],
    ];
    let u_len = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt().max(1e-6);
    let u = [u[0] / u_len, u[1] / u_len, u[2] / u_len];
    let v = [
        n[1] * u[2] - n[2] * u[1],
        n[2] * u[0] - n[0] * u[2],
        n[0] * u[1] - n[1] * u[0],
    ];
    (u, v)
}

pub(super) fn axis_sin_cos(angle: f32) -> (f32, f32) {
    // RendOGL AnglesToDirectionVectors (0x20002850) keeps radians wide.
    // Rounding before cosine shifts texel sampling even at quarter turns.
    let (s, c) = f64::from(angle).to_radians().sin_cos();
    (s as f32, c as f32)
}

pub(super) fn pickup_yaw_matrix(angle: f32) -> [f32; 16] {
    let (s, c) = axis_sin_cos(angle);
    [
        c, s, 0.0, 0.0,
        -s, c, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        0.0, 0.0, 0.0, 1.0,
    ]
}

pub(super) fn portal_angles_to_basis(angles: [f32; 3]) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let [(sp, cp), (sy, cy), (sr, cr)] = angles.map(axis_sin_cos);
    let forward = [cp * cy, cp * sy, -sp];
    let right = [
        -sr * sp * cy + cr * sy,
        -sr * sp * sy - cr * cy,
        -sr * cp,
    ];
    let up = [
        cr * sp * cy + sr * sy,
        cr * sp * sy - sr * cy,
        cr * cp,
    ];
    (forward, right, up)
}

#[test]
fn portal_quarter_turn_preserves_target_axis() {
    let (forward, right, up) = portal_angles_to_basis([0.0, 90.0, 0.0]);
    assert!(forward[0].abs() < 1e-12 && right[1].abs() < 1e-12);
    assert_eq!([forward[1], right[0], up[2]], [1.0; 3]);
    let yaw = pickup_yaw_matrix(90.0);
    assert_eq!(&yaw[..3], &forward);
    assert_eq!(&yaw[4..7], &right.map(|v| -v));
}

/// Returns `Some(true)` when `center` is inside the frustum and not occluded by >= 24 units.
/// Uses `glReadPixels(GL_DEPTH_COMPONENT, GL_FLOAT)` on desktop and `LoadedMap::trace_ray`
/// on Emscripten/WebGL 2.0 (where depth-buffer `glReadPixels` is forbidden by the spec).
/// None: clipped before submission. Some(false): queued but occluded.
pub(super) unsafe fn point_depth_visibility(
    center: [f32; 3],
    cam_pos: [f32; 3],
    view: &[f32; 16],
    proj: &[f32; 16],
    viewport: &[c_int; 4],
    map: &super::LoadedMap,
) -> Option<bool> {
    let mul_mat4_vec4 = |m: &[f32; 16], v: [f32; 4]| -> [f32; 4] {
        std::array::from_fn(|r| m[r] * v[0] + m[4 + r] * v[1] + m[8 + r] * v[2] + m[12 + r] * v[3])
    };
    let eye = mul_mat4_vec4(view, [center[0], center[1], center[2], 1.0]);
    let [cx, cy, cz, cw] = mul_mat4_vec4(proj, eye);
    let ez = eye[2];
    if cw <= 0.0 {
        return None;
    }
    let ndc_x = cx / cw;
    let ndc_y = cy / cw;
    let ndc_z = cz / cw;
    if ndc_x.abs() >= 1.0 || ndc_y.abs() >= 1.0 || ndc_z <= -1.0 || ndc_z >= 1.0 {
        return None;
    }
    #[cfg(target_os = "emscripten")]
    {
        let _ = (ez, viewport);
        let d = [
            center[0] - cam_pos[0],
            center[1] - cam_pos[1],
            center[2] - cam_pos[2],
        ];
        let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if dist <= 24.0 {
            return Some(true);
        }
        let dir = [d[0] / dist, d[1] / dist, d[2] / dist];
        Some(map.trace_ray(cam_pos, dir, dist - 24.0).is_none())
    }
    #[cfg(not(target_os = "emscripten"))]
    {
        let _ = (cam_pos, map);
        let sx = viewport[0] + ((ndc_x * 0.5 + 0.5) * viewport[2] as f32) as c_int;
        let sy = viewport[1] + ((ndc_y * 0.5 + 0.5) * viewport[3] as f32) as c_int;
        let mut depth_sample = 1.0f32;
        unsafe {
            glReadPixels(
                sx,
                sy,
                1,
                1,
                GL_DEPTH_COMPONENT,
                GL_FLOAT,
                (&mut depth_sample as *mut f32).cast(),
            );
        }
        if depth_sample < 0.999_999 {
            let denom = (2.0 * depth_sample - 1.0) * proj[11] - proj[10];
            if denom.abs() > 1e-6 {
                let z_buf = proj[14] / denom;
                if z_buf - ez >= 24.0 {
                    return Some(false);
                }
            }
        }
        Some(true)
    }
}

pub(super) fn step_fade_alpha(cell: &std::cell::Cell<f32>, visible: bool, fade_step: f32) -> f32 {
    let prev_alpha = cell.get();
    let next_alpha = if visible {
        (prev_alpha + fade_step).min(1.0)
    } else {
        (prev_alpha - fade_step).max(0.0)
    };
    cell.set(next_alpha);
    next_alpha
}
