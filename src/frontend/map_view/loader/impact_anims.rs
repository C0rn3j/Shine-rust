use crate::renderer::formats::effector::EffectorScriptIndex;
use crate::renderer::formats::resource::{
    parse_orient_table, parse_poly_blend_spec, wall_effect_spec, OrientBasis, PolyBlendSpec,
};

use super::super::types::*;
use super::super::*;
use super::helpers::shock_wave_mods;
use super::TextureLoader;

pub(super) fn load_impact_anims<F>(
    layers: Option<&crate::engine::custom_maps::DataLayers>,
    scripts: Option<&EffectorScriptIndex>,
    spark_procedures: &mut Vec<(u32, crate::renderer::fire::GenericSparkFire)>,
    tex: &mut TextureLoader<'_, F>,
) -> ImpactAnimSet
where
    F: FnMut(&[u8]) -> Option<u32>,
{
    let mut impact_anims = ImpactAnimSet::default();
    if let Some(scripts) = scripts.as_ref() {
        let orient_table: Vec<OrientBasis> = scripts
            .get("Orients")
            .map(parse_orient_table)
            .unwrap_or_else(|| vec![OrientBasis::default()]);
        let mut load_anim = |name: &str| -> Option<(PolyBlendSpec, Vec<u32>)> {
            let tokens = scripts.get(name)?;
            let spec = parse_poly_blend_spec(tokens, &orient_table)?;
            // OG LoadNumberedTextureSequence (0x2003f840 @ 0x2003fa7a) passes flags=0,
            // so animated sequences (e.g. ExpN01) do not get TEX_FLAG_NOMIPMAPS.
            let no_mips = !spec.is_anim && tokens.iter().any(|t| t.eq_ignore_ascii_case("nomipmaps"));
            let frames: Vec<u32> = spec
                .frames
                .iter()
                .map(|f| {
                    tex.load_cached_mode(f, no_mips)
                })
                .collect();
            frames.iter().any(|&id| id != 0).then_some((spec, frames))
        };
        for name in ["Explode0", "Explode1", "Explode2", "Explode3", "Explode4", "Explode5", "Explode6"] {
            if let Some(v) = load_anim(name) { impact_anims.explode.push(v); }
        }
        for name in ["PlasmaExp0", "PlasmaExp1", "PlasmaExp2", "PlasmaExp3"] {
            if let Some(v) = load_anim(name) { impact_anims.plasma.push(v); }
        }
        for name in ["smokeGrey0", "smokeGrey1", "smokeGrey2"] {
            if let Some(v) = load_anim(name) { impact_anims.smoke.push(v); }
        }
        impact_anims.beam_blaster = load_anim("polyBeamBlaster0");
        impact_anims.beam_mgun = load_anim("polyBeamMgun0");
        impact_anims.beam_sonic = load_anim("polyBeamSonic0");
        impact_anims.proj_sonic = load_anim("SonicProjectile");
        impact_anims.rocket_glow = load_anim("Rocket_Glow");
        for name in ["HBExp1", "HBExp2"] {
            if let Some(v) = load_anim(name) { impact_anims.hb_exp.push(v); }
        }
        // ClientDispatchSnapshotEvent (0x10008e40): SNAP_EVENT_ROCKET_MARK spawns only
        // ExpN01 (AnimPolyBlend) + partExplRocketSpark0 (spray) + 8 debris + burn mark;
        // SNAP_EVENT_GRENADE_MARK spawns only the 3 sprays + 5 debris + burn mark.
        if let Some(v) = load_anim("ExpN01") {
            impact_anims.rocket_exp.push(v);
        }
        impact_anims.sonic_preshot = load_anim("SonicPreShot");
        impact_anims.pulser_ribbon = load_anim("PulserRibbon");
        drop(load_anim);
        let mut load_sprite_anim = |name: &str, default_size: f32| -> Option<(PolyBlendSpec, Vec<u32>)> {
            let tokens = scripts.get(name)?;
            let mut spec = crate::renderer::formats::resource::parse_effector_sprite_spec(tokens, &orient_table)?;
            spec.width = default_size;
            spec.height = default_size;
            spec.loop_anim = false;
            let no_mips = !spec.is_anim && tokens.iter().any(|t| t.eq_ignore_ascii_case("nomipmaps"));
            let frames: Vec<u32> = spec
                .frames
                .iter()
                .map(|f| {
                    tex.load_cached_mode(f, no_mips)
                })
                .collect();
            frames.iter().any(|&id| id != 0).then_some((spec, frames))
        };
        // Blood.ses defines individual single-map materials. Client time selects
        // the hit frame; trails keep their own material throughout their life.
        let mut blood_texture = |name: &str| load_sprite_anim(name, 20.0)?.1.into_iter().find(|&id| id != 0);
        impact_anims.blood = (1..=5).filter_map(|i| blood_texture(&format!("polyBloodExplode{i}"))).collect();
        impact_anims.oil = (1..=5).filter_map(|i| blood_texture(&format!("polyOilExplode{i}"))).collect();
        impact_anims.blood_trail = ["BloodTrail0", "BloodTrail1"].map(blood_texture);
        impact_anims.screen_blood = load_sprite_anim("ScreenBlood0", 20.0);
        // These effectors have no `ClientEffect` block, only `Layer '0'`.
        impact_anims.proj_blaster = load_sprite_anim("HBFly", 6.0);
        impact_anims.hb_fly_trail = load_sprite_anim("HBfly_trail", 10.0).map(|(spec, frames)| {
            let mods = scripts.get("HBfly_trail").and_then(shock_wave_mods).unwrap_or_default();
            (spec, frames, mods)
        });
        impact_anims.water_bubble = load_sprite_anim("waterBubble0", 3.0);
        impact_anims.hb_wave = load_sprite_anim("HBExpWave", 8.0);
        // ClientEmitEntitySpriteEffect (0x1000f440): ClientCreateSpriteEffect(..., 0x4a, 0x1000, 0.1, 0.0, 10.0, [252/255, 252/255, 252/255, 1.0]).
        impact_anims.friend_sprite = load_sprite_anim("PlSprFriend", 10.0).map(|(mut spec, frames)| {
            spec.tint = [0.988_235, 0.988_235, 0.988_235, 1.0];
            (spec, frames)
        });
        impact_anims.shock_wave = load_sprite_anim("ShockWave", 1.0).map(|(spec, frames)| ShockWaveMaterial {
            texture: frames[0],
            blend: (spec.blend_src, spec.blend_dst),
            mods: scripts.get("ShockWave").and_then(shock_wave_mods).unwrap_or_default(),
        });
        drop(load_sprite_anim);
        if impact_anims.pulser_ribbon.is_none() {
            // `PulserRibbon` in `weapon_actions.ses` has no `ClientEffect` block, only `Layer '0'`.
            let tex_id = (tex.upload)(b"gfx/pulser_ribbon").unwrap_or(0);
            if tex_id != 0 {
                tex.owned.push(tex_id);
                tex.cache.insert(b"gfx/pulser_ribbon".to_vec(), tex_id);
                let spec = PolyBlendSpec {
                    is_anim: false,
                    sort_order: 6,
                    width: 1.5,
                    height: 1.5,
                    is_beam: false,
                    orients: vec![OrientBasis::default()],
                    frames: vec![b"gfx/pulser_ribbon".to_vec()],
                    frame_seconds: 0.1,
                    loop_anim: false,
                    blend_src: 1,
                    blend_dst: 1,
                    tint: [1.0; 4],
                    no_depth_test: false,
                    rgb_decay: None,
                    alpha_decay: None,
                    cur_flare: None,
                };
                impact_anims.pulser_ribbon = Some((spec, vec![tex_id]));
            }
        }
        let mut load_spray = |name: &str| -> Option<(ParticleSprayConfig, u32)> {
            let tokens = scripts.get(name)?;
            let mut cfg = parse_particle_spray_config(tokens)?;
            // RendOGL 0x2002c9c0 initializes VarEmits to 15. Grenade
            // fire inherits it, filling the pool over multiple ticks.
            if name.starts_with("partExpl") && !tokens.iter().any(|t| t.eq_ignore_ascii_case("VarEmits")) {
                cfg.var_emits = 15;
            }
            let tex_id = if let Some(tex_name) = &cfg.texture_name {
                // RendOGL 0x2007ee90 caches textures by normalized path alone (first loader
                // wins mipmap mode): when a map contains BubbleN01 (LENS/A0#3_5 sequence,
                // loaded earlier in load_world_effects with mipmaps), player_spawn inherits
                // that mipmapped Lens/a03; maps without it (e.g. Atmosphere02) honor Nomipmaps.
                let lower = tex_name.to_ascii_lowercase();
                let nomip = cfg.no_mipmaps && !tex.cache.contains_key(&lower);
                tex.load_cached_mode(tex_name, nomip)
            } else {
                0
            };
            Some((cfg, tex_id))
        };
        impact_anims.player_spawn = load_spray("player_spawn");
        impact_anims.sonic_cloud = load_spray("SonicCloud");
        impact_anims.tele_out = load_spray("tele_out");
        if let Some(s) = load_spray("partExplRocketSpark0") {
            impact_anims.rocket_sprays.push(s);
        }
        for name in ["partExplGrenFire0", "partExplGrenSmoke0", "partExplGrenSpark0"] {
            if let Some(s) = load_spray(name) { impact_anims.grenade_sprays.push(s); }
        }
        for name in ["partGrey0", "partGrey1", "partGrey2"] {
            if let Some(s) = load_spray(name) { impact_anims.bullet_sparks.push(s); }
        }
        drop(load_spray);
        let mut load_mark = |name: &str| -> u32 {
            let Some(tokens) = scripts.get(name) else { return 0; };
            let Some(spec) = crate::renderer::formats::resource::parse_effector_sprite_spec(tokens, &orient_table) else { return 0; };
            let Some(first) = spec.frames.first() else { return 0; };
            let no_mips = !spec.is_anim && tokens.iter().any(|t| t.eq_ignore_ascii_case("nomipmaps"));
            tex.load_cached_mode(first, no_mips)
        };
        impact_anims.mark_bullet = load_mark("S/bullet_mrk");
        impact_anims.mark_burn = load_mark("S/burn_med_mrk");
        for name in ["BloodMark0", "BloodMark1", "BloodMark2", "BloodMark3"] {
            let id = load_mark(name);
            if id != 0 { impact_anims.mark_blood.push(id); }
        }
        for name in ["OilMark0", "OilMark1", "OilMark2", "OilMark3"] {
            let id = load_mark(name);
            if id != 0 { impact_anims.mark_oil.push(id); }
        }
        impact_anims.mark_blood_flow = load_mark("markBloodFlow0");
        impact_anims.mark_oil_flow = load_mark("markOilFlow0");
        impact_anims.mark_hb = load_mark("HB_Mark");
        impact_anims.mark_shadow = load_mark("ShadowMark");
        impact_anims.mark_wake = load_mark("WakeMark");
        impact_anims.mark_wake_layers = scripts
            .get("WakeMark")
            .and_then(wall_effect_spec)
            .map(|spec| {
                let mut layers = Vec::with_capacity(1 + spec.extra_layers.len());
                layers.push(crate::renderer::formats::resource::WallEffectLayer {
                    base_name: spec.base_name,
                    sequence: spec.sequence,
                    blend: spec.blend,
                    tint: spec.tint,
                    tc_mods: spec.tc_mods,
                    tex_gen: spec.tex_gen,
                    rgb_wave: spec.rgb_wave,
                    alpha_wave: spec.alpha_wave,
                    rgb_mode: spec.rgb_mode,
                    alpha_mode: spec.alpha_mode,
                    alpha_func: spec.alpha_func,
                    depth_mask: spec.depth_mask,
                    depth_func: spec.depth_func,
                    clamp_tex_coords: spec.clamp_tex_coords,
                });
                layers.extend(spec.extra_layers);
                layers
            })
            .unwrap_or_default();
        // Blood.ses omits markOilFlow0 in the shipped data, but blood.stx has the pool.
        if impact_anims.mark_oil_flow == 0 {
            let key = b"blood/blood_7oil";
            impact_anims.mark_oil_flow = *tex.cache.entry(key.to_vec()).or_insert_with(|| {
                let id = (tex.upload)(key).unwrap_or(0);
                if id != 0 { tex.owned.push(id); }
                id
            });
        }
        // OG Player.ses Layer 1 progressive body-damage overlays (Blood/bloodlevel1, Blood/bloodlevel2);
        // all referencing Player.ses effectors request NoMipmaps.
        for (slot, tex_name) in ["Blood/bloodlevel1", "Blood/bloodlevel2"].into_iter().enumerate() {
            impact_anims.blood_overlay[slot] = tex.load_cached_mode(tex_name.as_bytes(), true);
        }
        // OG Player.ses robot (lr300) progressive damage overlays (Sparks::LightningBlue256_01/02).
        if let Some(d) = layers {
            for (slot, (tex_name, proc_name)) in [
                (&b"test/bluegradientrobo256_01"[..], "Sparks::LightningBlue256_01"),
                (&b"test/bluegradientrobo256_02"[..], "Sparks::LightningBlue256_02"),
            ]
            .into_iter()
            .enumerate()
            {
                if let Some((id, fire)) = upload_spark_procedure(d, tex_name, proc_name) {
                    tex.owned.push(id);
                    spark_procedures.push((id, fire));
                    impact_anims.robot_damage_overlay[slot] = id;
                }
            }
        }
    }

    impact_anims
}
