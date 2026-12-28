use crate::renderer::formats::effector::parse_ui_effector_body;
use crate::renderer::formats::resource::{ShaderWave, parse_shader_wave};
use super::super::gl::{GL_ONE_MINUS_SRC_ALPHA, GL_SRC_ALPHA};
use super::teleporter::{MAX_PART_MOVE_STAGES, ParticleMovementKind, ParticleMovementStage};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::frontend::map_view) enum ParticleSprayMode {
    Points,
    Lines,
    PolySegs,
    Polygons,
    Beam,
}

#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct ParticleStageConfig {
    pub(in crate::frontend::map_view) mode: ParticleSprayMode,
    pub(in crate::frontend::map_view) smooth: bool,
    pub(in crate::frontend::map_view) yaw: f32,
    pub(in crate::frontend::map_view) var_yaw: f32,
    pub(in crate::frontend::map_view) pitch: f32,
    pub(in crate::frontend::map_view) var_pitch: f32,
    pub(in crate::frontend::map_view) speed: f32,
    pub(in crate::frontend::map_view) var_speed: f32,
    pub(in crate::frontend::map_view) life: i32,
    pub(in crate::frontend::map_view) var_life: i32,
    pub(in crate::frontend::map_view) start_color: [f32; 4],
    pub(in crate::frontend::map_view) var_start_color: [f32; 4],
    pub(in crate::frontend::map_view) end_color: [f32; 4],
    pub(in crate::frontend::map_view) var_end_color: [f32; 4],
    pub(in crate::frontend::map_view) force: [f32; 3],
    pub(in crate::frontend::map_view) size: f32,
    pub(in crate::frontend::map_view) start_size: f32,
    pub(in crate::frontend::map_view) var_start_size: f32,
    pub(in crate::frontend::map_view) end_size: f32,
    pub(in crate::frontend::map_view) var_end_size: f32,
    pub(in crate::frontend::map_view) segm_offs: f32,
    pub(in crate::frontend::map_view) segms_max: usize,
    pub(in crate::frontend::map_view) stack_size: i32,
    pub(in crate::frontend::map_view) squeeze_scale: f32,
    pub(in crate::frontend::map_view) movement_axis_base: [f32; 3],
    pub(in crate::frontend::map_view) movement_axis_variation: [f32; 3],
    pub(in crate::frontend::map_view) movement_stages: Vec<ParticleMovementStage>,
}

impl Default for ParticleStageConfig {
    fn default() -> Self {
        Self {
            mode: ParticleSprayMode::Points,
            smooth: false,
            yaw: 0.0,
            var_yaw: 0.0,
            pitch: 0.0,
            var_pitch: 0.0,
            speed: 0.0,
            var_speed: 0.0,
            life: 60,
            var_life: 0,
            start_color: [1.0; 4],
            var_start_color: [0.0; 4],
            end_color: [1.0, 1.0, 1.0, 0.0],
            var_end_color: [0.0; 4],
            force: [0.0; 3],
            size: 1.0,
            start_size: 1.0,
            var_start_size: 0.0,
            end_size: 1.0,
            var_end_size: 0.0,
            segm_offs: 0.25,
            segms_max: 1,
            stack_size: 1,
            squeeze_scale: 0.0,
            movement_axis_base: [0.0; 3],
            movement_axis_variation: [0.0; 3],
            movement_stages: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct ParticleCollidePlane {
    pub(in crate::frontend::map_view) plane_axis: [f32; 3],
    pub(in crate::frontend::map_view) plane_offset: [f32; 3],
    pub(in crate::frontend::map_view) num_sparks: usize,
    pub(in crate::frontend::map_view) sparks: ParticleStageConfig,
}

#[derive(Clone, Debug)]
pub(in crate::frontend::map_view) struct ParticleSprayConfig {
    pub(in crate::frontend::map_view) mode: ParticleSprayMode,
    pub(in crate::frontend::map_view) sort_order: i32,
    pub(in crate::frontend::map_view) smooth: bool,
    pub(in crate::frontend::map_view) no_mipmaps: bool,
    pub(in crate::frontend::map_view) fixed_rgba: Option<[f32; 4]>,
    pub(in crate::frontend::map_view) start_pos: [f32; 3],
    pub(in crate::frontend::map_view) var_start_pos: [f32; 3],
    pub(in crate::frontend::map_view) total_particles: usize,
    pub(in crate::frontend::map_view) emits: i32,
    pub(in crate::frontend::map_view) var_emits: i32,
    pub(in crate::frontend::map_view) yaw: f32,
    pub(in crate::frontend::map_view) var_yaw: f32,
    pub(in crate::frontend::map_view) pitch: f32,
    pub(in crate::frontend::map_view) var_pitch: f32,
    pub(in crate::frontend::map_view) speed: f32,
    pub(in crate::frontend::map_view) var_speed: f32,
    pub(in crate::frontend::map_view) life: i32,
    pub(in crate::frontend::map_view) var_life: i32,
    pub(in crate::frontend::map_view) start_color: [f32; 4],
    pub(in crate::frontend::map_view) var_start_color: [f32; 4],
    pub(in crate::frontend::map_view) end_color: [f32; 4],
    pub(in crate::frontend::map_view) var_end_color: [f32; 4],
    pub(in crate::frontend::map_view) force: [f32; 3],
    pub(in crate::frontend::map_view) size: f32,
    pub(in crate::frontend::map_view) start_size: f32,
    pub(in crate::frontend::map_view) var_start_size: f32,
    pub(in crate::frontend::map_view) end_size: f32,
    pub(in crate::frontend::map_view) var_end_size: f32,
    pub(in crate::frontend::map_view) segm_offs: f32,
    pub(in crate::frontend::map_view) segms_max: usize,
    pub(in crate::frontend::map_view) stack_size: i32,
    pub(in crate::frontend::map_view) squeeze_scale: f32,
    pub(in crate::frontend::map_view) movement_axis_base: [f32; 3],
    pub(in crate::frontend::map_view) movement_axis_variation: [f32; 3],
    pub(in crate::frontend::map_view) movement_stages: Vec<ParticleMovementStage>,
    pub(in crate::frontend::map_view) collide_plane: Option<ParticleCollidePlane>,
    pub(in crate::frontend::map_view) emitter_life: Option<f32>,
    pub(in crate::frontend::map_view) texture_name: Option<Vec<u8>>,
    pub(in crate::frontend::map_view) sequence: Option<crate::renderer::formats::effector::TextureSequence>,
    pub(in crate::frontend::map_view) blend_src: u32,
    pub(in crate::frontend::map_view) blend_dst: u32,
}


// RendOGL 2002d4a0, scale at 2009028c. Vector arguments are drawn

pub(in crate::frontend::map_view) fn parse_particle_spray_config(tokens: &[String]) -> Option<ParticleSprayConfig> {
    let effector = parse_ui_effector_body(tokens).ok()?;
    let spray = effector
        .client_effects
        .iter()
        .find(|ce| ce.name.eq_ignore_ascii_case("ParticleSpray"))?;
    let (blend_src, blend_dst) = if effector.blend_enabled {
        (effector.blend_src, effector.blend_dst)
    } else {
        (GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA)
    };
    // The UI parser rounds fixed colors. World batches truncate all four
    // channels, including the alpha supplied by a four-component RgbGen.
    let fixed_rgba = tokens.windows(8).find_map(|w| {
        if w[0] != "rgbgen" || w[1] != "fixed" || w[2] != "(" || w[7] != ")" { return None; }
        let mut rgba = [0.; 4];
        for (dst, token) in rgba.iter_mut().zip(&w[3..7]) {
            *dst = f32::from((token.parse::<f32>().ok()? * 255.) as u8) / 255.;
        }
        Some(rgba)
    });
    let mut cfg = ParticleSprayConfig {
        fixed_rgba,
        mode: ParticleSprayMode::Points,
        sort_order: effector.sort_order,
        smooth: false,
        no_mipmaps: effector.no_mipmaps,
        start_pos: [0.0; 3],
        var_start_pos: [0.0; 3],
        total_particles: 30,
        emits: 1,
        var_emits: 0,
        yaw: 0.0,
        var_yaw: 0.0,
        pitch: 0.0,
        var_pitch: 0.0,
        speed: 0.0,
        var_speed: 0.0,
        life: 60,
        var_life: 0,
        start_color: [1.0; 4],
        var_start_color: [0.0; 4],
        end_color: [1.0, 1.0, 1.0, 0.0],
        var_end_color: [0.0; 4],
        force: [0.0; 3],
        size: 1.0,
        start_size: 1.0,
        var_start_size: 0.0,
        end_size: 1.0,
        var_end_size: 0.0,
        segm_offs: 0.25,
        segms_max: 1,
        stack_size: 1,
        squeeze_scale: 0.0,
        movement_axis_base: [0.0; 3],
        movement_axis_variation: [0.0; 3],
        movement_stages: Vec::new(),
        collide_plane: None,
        emitter_life: None,
        texture_name: effector.texture_name.clone(),
        sequence: effector.sequence.clone(),
        blend_src,
        blend_dst,
    };

    pub(in crate::frontend::map_view) fn read_scalar(tokens: &[String], i: &mut usize) -> Option<f32> {
        if tokens.get(*i + 1).map(String::as_str) == Some("=") {
            *i += 2;
        } else {
            *i += 1;
        }
        tokens.get(*i)?.parse::<f32>().ok().filter(|v| v.is_finite())
    }
    pub(in crate::frontend::map_view) fn read_vec3(tokens: &[String], i: &mut usize) -> Option<[f32; 3]> {
        if tokens.get(*i + 1).map(String::as_str) != Some("(") {
            return None;
        }
        let x = tokens.get(*i + 2)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        let y = tokens.get(*i + 3)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        let z = tokens.get(*i + 4)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        *i += 5;
        Some([x, y, z])
    }
    pub(in crate::frontend::map_view) fn read_vec4(tokens: &[String], i: &mut usize) -> Option<[f32; 4]> {
        if tokens.get(*i + 1).map(String::as_str) != Some("(") {
            return None;
        }
        let r = tokens.get(*i + 2)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        let g = tokens.get(*i + 3)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        let b = tokens.get(*i + 4)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        let a = tokens.get(*i + 5)?.parse::<f32>().ok().filter(|v| v.is_finite())?;
        *i += 6;
        Some([r, g, b, a])
    }

    pub(in crate::frontend::map_view) fn parse_stage_block(st: &[String], open_idx: usize) -> (ParticleStageConfig, bool, usize) {
        let mut stage = ParticleStageConfig::default();
        if st[open_idx - 1].eq_ignore_ascii_case("particle") {
            // RendOGL 0x2002c9c0 initializes the primary stage before parsing.
            stage.var_yaw = 360.;
            stage.pitch = 90.;
            stage.var_pitch = 40.;
            stage.speed = 0.05;
            stage.var_speed = 0.01;
            stage.var_life = 15;
            stage.start_color = [0.6, 0.6, 0.8, 1.0];
            stage.end_color = [0.0, 0.0, 0.8, 0.1];
            stage.var_start_color = [0.1; 4];
            stage.var_end_color = [0.1, 0.1, 0.2, 0.1];
            stage.force[2] = -0.001;
        }
        let mut has_mode = false;
        let mut j = open_idx + 1;
        let mut depth = 1usize;
        while j < st.len() && depth > 0 {
            let pt = st[j].as_str();
            if pt == "(" { depth += 1; }
            else if pt == ")" { depth -= 1; }
            else if depth == 1 {
                if pt.eq_ignore_ascii_case("points") {
                    stage.mode = ParticleSprayMode::Points;
                    has_mode = true;
                } else if pt.eq_ignore_ascii_case("lines") {
                    stage.mode = ParticleSprayMode::Lines;
                    has_mode = true;
                } else if pt.eq_ignore_ascii_case("polysegs") {
                    stage.mode = ParticleSprayMode::PolySegs;
                    has_mode = true;
                } else if pt.eq_ignore_ascii_case("polygons") {
                    stage.mode = ParticleSprayMode::Polygons;
                    has_mode = true;
                } else if pt.eq_ignore_ascii_case("beam") {
                    stage.mode = ParticleSprayMode::Beam;
                    has_mode = true;
                } else if pt.eq_ignore_ascii_case("smooth") {
                    stage.smooth = true;
                } else if pt.eq_ignore_ascii_case("yaw") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.yaw = v; }
                } else if pt.eq_ignore_ascii_case("varyaw") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.var_yaw = v; }
                } else if pt.eq_ignore_ascii_case("pitch") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.pitch = v; }
                } else if pt.eq_ignore_ascii_case("varpitch") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.var_pitch = v; }
                } else if pt.eq_ignore_ascii_case("speed") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.speed = v; }
                } else if pt.eq_ignore_ascii_case("varspeed") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.var_speed = v; }
                } else if pt.eq_ignore_ascii_case("life") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.life = v.round().max(1.0) as i32; }
                } else if pt.eq_ignore_ascii_case("varlife") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.var_life = v.round().max(0.0) as i32; }
                } else if pt.eq_ignore_ascii_case("startcolor") {
                    if let Some(v) = read_vec4(st, &mut j) { stage.start_color = v; }
                } else if pt.eq_ignore_ascii_case("varstartcolor") {
                    if let Some(v) = read_vec4(st, &mut j) { stage.var_start_color = v; }
                } else if pt.eq_ignore_ascii_case("endcolor") {
                    if let Some(v) = read_vec4(st, &mut j) { stage.end_color = v; }
                } else if pt.eq_ignore_ascii_case("varendcolor") {
                    if let Some(v) = read_vec4(st, &mut j) { stage.var_end_color = v; }
                } else if pt.eq_ignore_ascii_case("force") {
                    if let Some(v) = read_vec3(st, &mut j) { stage.force = v; }
                } else if pt.eq_ignore_ascii_case("size") {
                    if let Some(v) = read_scalar(st, &mut j) {
                        stage.size = v.max(0.5);
                        stage.start_size = v.max(0.0);
                        stage.end_size = v.max(0.0);
                    }
                } else if pt.eq_ignore_ascii_case("startsize") {
                    if let Some(v) = read_scalar(st, &mut j) {
                        stage.size = v.max(0.5);
                        stage.start_size = v.max(0.0);
                    }
                } else if pt.eq_ignore_ascii_case("varstartsize") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.var_start_size = v.max(0.0); }
                } else if pt.eq_ignore_ascii_case("endsize") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.end_size = v.max(0.0); }
                } else if pt.eq_ignore_ascii_case("varendsize") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.var_end_size = v.max(0.0); }
                } else if pt.eq_ignore_ascii_case("segmoffs") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.segm_offs = v.max(0.0); }
                } else if pt.eq_ignore_ascii_case("segmsmax") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.segms_max = v.round().max(1.0) as usize; }
                } else if pt.eq_ignore_ascii_case("stacksize") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.stack_size = v.round() as i32; }
                } else if pt.eq_ignore_ascii_case("squeeze") {
                    if let Some(v) = read_scalar(st, &mut j) { stage.squeeze_scale = v; }
                } else if pt.eq_ignore_ascii_case("dir") {
                    if let Some(v) = read_vec3(st, &mut j) { stage.movement_axis_base = v; }
                } else if pt.eq_ignore_ascii_case("vardir") {
                    if let Some(v) = read_vec3(st, &mut j) { stage.movement_axis_variation = v; }
                } else if pt.eq_ignore_ascii_case("move") && st.get(j + 1).map(String::as_str) == Some("(") {
                    let mut m = j + 2;
                    let mut mdepth = 1usize;
                    let mut parsed_stage: Option<ParticleMovementStage> = None;
                    while m < st.len() && mdepth > 0 {
                        let mt = st[m].as_str();
                        if mt == "(" {
                            mdepth += 1;
                        } else if mt == ")" {
                            mdepth -= 1;
                        } else if mdepth == 1 {
                            if mt.eq_ignore_ascii_case("dir") {
                                if let Some(v) = read_vec3(st, &mut m) {
                                    stage.movement_axis_base = v;
                                }
                            } else if mt.eq_ignore_ascii_case("vardir") {
                                if let Some(v) = read_vec3(st, &mut m) {
                                    stage.movement_axis_variation = v;
                                }
                            } else if mt.eq_ignore_ascii_case("type") {
                                if st.get(m + 1).map(String::as_str) == Some("=") {
                                    m += 1;
                                }
                                let kind = st.get(m + 1).and_then(|s| {
                                    if s.eq_ignore_ascii_case("wave") {
                                        Some(ParticleMovementKind::Wave)
                                    } else if s.eq_ignore_ascii_case("whirl") {
                                        Some(ParticleMovementKind::Whirl)
                                    } else if s.eq_ignore_ascii_case("squeeze") {
                                        Some(ParticleMovementKind::Squeeze)
                                    } else {
                                        None
                                    }
                                });
                                m += 1;
                                if let Some(k) = kind
                                    && st.get(m + 1).map(String::as_str) == Some("(")
                                {
                                    let mut w = m + 2;
                                    let mut wdepth = 1usize;
                                    let mut wf: Option<ShaderWave> = None;
                                    while w < st.len() && wdepth > 0 {
                                        let wt = st[w].as_str();
                                        if wt == "(" {
                                            wdepth += 1;
                                        } else if wt == ")" {
                                            wdepth -= 1;
                                        } else if wdepth == 1
                                            && wt.eq_ignore_ascii_case("waveform")
                                            && st.get(w + 1).map(String::as_str) == Some("(")
                                        {
                                            let body_start = w + 2;
                                            let mut body_end = body_start;
                                            let mut fdepth = 1usize;
                                            while body_end < st.len() && fdepth > 0 {
                                                if st[body_end] == "(" {
                                                    fdepth += 1;
                                                } else if st[body_end] == ")" {
                                                    fdepth -= 1;
                                                }
                                                body_end += 1;
                                            }
                                            if fdepth == 0 {
                                                wf = parse_shader_wave(&st[body_start..body_end - 1]);
                                            }
                                            w = body_end;
                                            continue;
                                        }
                                        w += 1;
                                    }
                                    if let Some(waveform) = wf {
                                        parsed_stage = Some(ParticleMovementStage { kind: k, waveform });
                                    }
                                    m = w;
                                    continue;
                                }
                            }
                        }
                        m += 1;
                    }
                    if let Some(ms) = parsed_stage
                        && stage.movement_stages.len() < MAX_PART_MOVE_STAGES
                    {
                        stage.movement_stages.push(ms);
                    }
                    j = m;
                    continue;
                }
            }
            j += 1;
        }
        (stage, has_mode, j)
    }

    let mut has_supported_mode = false;
    let st = &spray.tokens;
    let mut i = 0;
    while i < st.len() {
        let tok = st[i].as_str();
        if tok.eq_ignore_ascii_case("startpos") {
            if let Some(v) = read_vec3(st, &mut i) { cfg.start_pos = v; }
        } else if tok.eq_ignore_ascii_case("varstartpos") {
            if let Some(v) = read_vec3(st, &mut i) { cfg.var_start_pos = v; }
        } else if tok.eq_ignore_ascii_case("totalparticles") {
            if let Some(v) = read_scalar(st, &mut i) {
                cfg.total_particles = (v.round().max(1.0) as usize).min(2048);
            }
        } else if tok.eq_ignore_ascii_case("emits") {
            if let Some(v) = read_scalar(st, &mut i) { cfg.emits = v.round().max(0.0) as i32; }
        } else if tok.eq_ignore_ascii_case("varemits") {
            if let Some(v) = read_scalar(st, &mut i) { cfg.var_emits = v.round().max(0.0) as i32; }
        } else if tok.eq_ignore_ascii_case("life") {
            if let Some(v) = read_scalar(st, &mut i) { cfg.emitter_life = Some(v); }
        } else if tok.eq_ignore_ascii_case("particle") && st.get(i + 1).map(String::as_str) == Some("(") {
            let (stage, has_mode, next_i) = parse_stage_block(st, i + 1);
            if has_mode {
                has_supported_mode = true;
            }
            cfg.mode = stage.mode;
            cfg.smooth = stage.smooth;
            cfg.yaw = stage.yaw;
            cfg.var_yaw = stage.var_yaw;
            cfg.pitch = stage.pitch;
            cfg.var_pitch = stage.var_pitch;
            cfg.speed = stage.speed;
            cfg.var_speed = stage.var_speed;
            cfg.life = stage.life;
            cfg.var_life = stage.var_life;
            cfg.start_color = stage.start_color;
            cfg.var_start_color = stage.var_start_color;
            cfg.end_color = stage.end_color;
            cfg.var_end_color = stage.var_end_color;
            cfg.force = stage.force;
            cfg.size = stage.size;
            cfg.start_size = stage.start_size;
            cfg.var_start_size = stage.var_start_size;
            cfg.end_size = stage.end_size;
            cfg.var_end_size = stage.var_end_size;
            cfg.segm_offs = stage.segm_offs;
            cfg.segms_max = stage.segms_max;
            cfg.stack_size = stage.stack_size;
            cfg.squeeze_scale = stage.squeeze_scale;
            cfg.movement_axis_base = stage.movement_axis_base;
            cfg.movement_axis_variation = stage.movement_axis_variation;
            cfg.movement_stages = stage.movement_stages;
            i = next_i;
            continue;
        } else if tok.eq_ignore_ascii_case("collide")
            && st.get(i + 1).is_some_and(|s| s.eq_ignore_ascii_case("plane"))
            && st.get(i + 2).map(String::as_str) == Some("(")
        {
            let mut plane = ParticleCollidePlane {
                plane_axis: [0.0, 0.0, -1.0],
                plane_offset: [0.0, 0.0, 0.0],
                num_sparks: 4,
                sparks: ParticleStageConfig::default(),
            };
            let mut j = i + 3;
            let mut depth = 1usize;
            while j < st.len() && depth > 0 {
                let ct = st[j].as_str();
                if ct == "(" { depth += 1; }
                else if ct == ")" { depth -= 1; }
                else if depth == 1 {
                    if ct.eq_ignore_ascii_case("planeaxis") {
                        if let Some(v) = read_vec3(st, &mut j) { plane.plane_axis = v; }
                    } else if ct.eq_ignore_ascii_case("planeoffs") {
                        if let Some(v) = read_vec3(st, &mut j) { plane.plane_offset = v; }
                    } else if ct.eq_ignore_ascii_case("numsparks") {
                        if let Some(v) = read_scalar(st, &mut j) { plane.num_sparks = v.round().max(0.0) as usize; }
                    } else if ct.eq_ignore_ascii_case("sparks") && st.get(j + 1).map(String::as_str) == Some("(") {
                        let (sparks_stage, _, next_j) = parse_stage_block(st, j + 1);
                        plane.sparks = sparks_stage;
                        j = next_j;
                        continue;
                    }
                }
                j += 1;
            }
            cfg.collide_plane = Some(plane);
            i = j;
            continue;
        }
        i += 1;
    }

    has_supported_mode.then_some(cfg)
}

