use shinemap::light::{LightOptions, Sampling, VolumeOptions};
use shinemap::slv::BspOptions;
use shinemap::{Workers, vis::VisOptions};
use std::{ffi::OsString, path::PathBuf};

// Declaration order is execution order in RunShineMapCompiler (00433470).
#[derive(Debug, PartialEq)]
pub enum Pass {
    Bsp {
        only_objects: bool,
        options: BspOptions,
    },
    Vis(VisOptions),
    Light(LightOptions),
}

pub enum LightScale {
    Area(f64),
    Point(f64),
}

// LoadCompilerSettings precedes ParseLightingOptions in both 00433470
// and 00435a60. Each CLI multiplication stores a float (0043d2a0,
// 004433f0), so folding the factors before the INI changes rounding.
pub fn apply_light_scales(passes: &mut [Pass], scales: Vec<LightScale>) -> Result<(), String> {
    let Some(Pass::Light(o)) = passes.last_mut() else {
        return Ok(());
    };
    for scale in scales {
        // The CLI multiplies the stored power by ConvertStringToDouble's
        // return value directly (0043d400 / 004434b8). Only the product
        // goes through a single-precision store.
        let (value, switch) = match scale {
            LightScale::Area(v) => {
                o.area_scale = (f64::from(o.area_scale * 0.25) * v) as f32 * 4.;
                (o.area_scale, "-area")
            }
            LightScale::Point(v) => {
                let power = (f64::from(o.point_power_scale()) * v) as f32;
                o.point_scale = f64::from(power) / 7500.;
                (power, "-point")
            }
        };
        if !value.is_finite() {
            return Err(format!("{switch} scale overflow"));
        }
    }
    Ok(())
}

pub struct CompilePlan {
    // Archive relights discover the target version after parsing.
    v50_option_error: Option<String>,
    pub map: PathBuf,
    pub passes: Vec<Pass>,
    pub verbose: bool,
    pub fake_map: bool,
    pub test_expand: bool,
    pub tmp_in: bool,
    pub tmp_out: bool,
    pub delete_portals: bool,
    pub diagnostics: Diagnostics,
}

// Keep diagnostic-only switches out of the BSP and VIS payload options.
#[derive(Default)]
pub struct Diagnostics {
    pub test_level: Option<i32>,
    pub extra_wide: bool,
    light_threads: Option<usize>,
    micro: f32,
    draw: bool,
    no_weld: bool,
    no_fill: bool,
    no_merge: bool,
    no_subdiv: bool,
    verbose_objects: bool,
}

impl Diagnostics {
    pub fn lines(&self, pass: &Pass, v51: bool) -> Vec<String> {
        fn flags(lines: &mut Vec<String>, pairs: &[(bool, &str)]) {
            for &(enabled, name) in pairs {
                if enabled {
                    lines.push(format!("{name} = true"));
                }
            }
        }
        let mut lines = Vec::new();
        match pass {
            Pass::Bsp {
                only_objects,
                options: o,
            } => {
                flags(
                    &mut lines,
                    &[
                        (
                            self.draw && o.format == shinemap::slv::Format::V50,
                            "drawflag",
                        ),
                        (self.no_weld, "noweld"),
                        (o.no_tjunctions, "notjunc"),
                        (o.no_water, "nowater"),
                        (self.no_fill, "nofill"),
                        (self.no_merge, "nomerge"),
                        (self.no_subdiv, "nosubdiv"),
                        (o.no_detail, "nodetail"),
                        (o.full_detail, "fulldetail"),
                        (*only_objects, "onlyobjects"),
                    ],
                );
                if self.micro != 0. {
                    lines.push(format!("microvolume = {:.6}", self.micro));
                }
                flags(
                    &mut lines,
                    &[
                        (o.leak_test, "leaktest"),
                        (o.no_fog, "nofog"),
                        (self.verbose_objects, "verboseobjects"),
                    ],
                );
                if o.show_seams {
                    lines.push("Showing seams on terrain.".into());
                }
            }
            Pass::Vis(o) => {
                flags(
                    &mut lines,
                    &[
                        (o.fast, "fastvis"),
                        (o.merge, "merge"),
                        (o.no_passage, "nopassage"),
                    ],
                );
                if let Some(level) = self.test_level {
                    lines.push(format!("testlevel = {level}"));
                }
                if o.no_sort {
                    lines.push("nosort = true".into());
                }
            }
            Pass::Light(o) => {
                if let Some(v) = o.volume {
                    flags(
                        &mut lines,
                        &[
                            (o.no_vertex, "no vertex lighting"),
                            (o.no_grid, "no grid lighting"),
                            (v.no_stitching, "no stitching"),
                            (v.trace_light, "default trace light"),
                        ],
                    );
                    if v.radiosity != 0 {
                        lines.push(format!("radiosity = {}", v.radiosity));
                    }
                    flags(
                        &mut lines,
                        &[
                            (v.no_backface_culling, "no backface culling"),
                            (v.accurate_filter, "Accurate filter"),
                        ],
                    );
                } else {
                    for (enabled, message) in [
                        (o.no_trace, "No occlusion tracing"),
                        (o.patch_shadows, "Patch shadow casting enabled"),
                    ] {
                        if enabled {
                            lines.push(message.into());
                        }
                    }
                    if self.extra_wide || o.sampling == Sampling::ExtraWide {
                        lines.push("Extra wide detail tracing".into());
                    } else if o.sampling == Sampling::Extra {
                        lines.push("Extra detail tracing".into());
                    }
                    if v51 && o.no_trace_trees {
                        lines.push("Not tracing Procedural trees".into());
                    }
                    if v51 || o.styles_min.is_some() {
                        lines.push(format!("Min styles value: {}", o.styles_min.unwrap_or(5)));
                    }
                    for (enabled, message) in [
                        (o.border, "Adding debug border to lightmaps"),
                        (o.no_surface_trace, "Not tracing against surfaces"),
                        (o.no_flare_lights, "No lighting from Light Flares"),
                        (o.no_vertex, "No vertex lighting"),
                        (o.no_grid, "No grid lighting"),
                        (o.dump, "Dumping occlusion maps"),
                    ] {
                        if enabled {
                            lines.push(message.into());
                        }
                    }
                }
                for (name, value, default) in [
                    ("area", o.area_scale * 0.25, 0.25),
                    ("point", o.point_power_scale(), 7500.),
                ] {
                    if value != default {
                        lines.push(format!("{name} light scaling at {value:.6}"));
                    }
                }
                if o.volume.is_some() {
                    if let Some(n) = self.light_threads {
                        lines.push(format!("num threads = {n}"));
                    }
                    if o.no_flare_lights {
                        lines.push("No lighting from Light Flares".into());
                    }
                }
                let resolution = o.sample_size.or(o.lm_resolution).unwrap_or(16);
                lines.push(format!("Default Lightmap resolution: {resolution}"));
            }
        }
        lines
    }
}

pub fn is_light(token: &std::ffi::OsStr) -> bool {
    token.eq_ignore_ascii_case("+light")
        || token
            .as_encoded_bytes()
            .get(..4)
            .is_some_and(|s| s.eq_ignore_ascii_case(b"+rad"))
}

pub fn is_vis(token: &std::ffi::OsStr) -> bool {
    token
        .as_encoded_bytes()
        .get(..4)
        .is_some_and(|s| s.eq_ignore_ascii_case(b"+vis"))
}

impl CompilePlan {
    pub fn validate_legacy_options(&self, v51: bool) -> Result<(), String> {
        if !v51 && let Some(error) = &self.v50_option_error {
            return Err(error.clone());
        }
        if v51 && self.diagnostics.draw {
            return Err("-draw requires v50 BSP".into());
        }
        if !v51 {
            let unsupported = self.passes.iter().find_map(|pass| match pass {
                Pass::Bsp { options, .. } if options.show_seams => Some("-showseams"),
                Pass::Vis(_) if self.delete_portals => Some("-delprt"),
                Pass::Vis(o) if o.merge => Some("-merge"),
                Pass::Vis(o) if o.no_passage => Some("-nopassage"),
                _ => None,
            });
            if let Some(flag) = unsupported {
                return Err(format!("{flag} requires v51"));
            }
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Self, String> {
        Self::parse_with_legacy(args, false)
    }

    #[cfg(test)]
    fn parse_with_legacy(
        args: impl IntoIterator<Item = OsString>,
        legacy: bool,
    ) -> Result<Self, String> {
        let (mut plan, scales) = Self::parse_stages(args, legacy)?;
        apply_light_scales(&mut plan.passes, scales)?;
        Ok(plan)
    }

    pub fn parse_stages(
        args: impl IntoIterator<Item = OsString>,
        legacy: bool,
    ) -> Result<(Self, Vec<LightScale>), String> {
        // 00434ce0, 0043cd40 and 004433f0 share the INI numeric converters.
        let integer = |v: OsString| crate::ini::integer(v.as_encoded_bytes(), legacy);
        let real = |v: OsString| crate::ini::real(v.as_encoded_bytes(), legacy);
        let mut passes = Vec::new();
        let mut scales = Vec::new();
        let mut map = None;
        let mut verbose = false;
        let mut diagnostics = Diagnostics::default();
        let mut fake_map = false;
        let mut test_expand = false;
        let mut tmp_in = false;
        let mut tmp_out = false;
        let mut delete_portals = false;
        let mut v50_option_error = None;
        // v51 004433f0 collects these independently of the engine selector.
        // 00435a60 decides which engine runs after parsing all arguments.
        let mut volume = VolumeOptions::default();
        let mut use_volume = false;
        let mut args = args.into_iter();
        let auto_workers =
            || Workers::new(std::thread::available_parallelism().map_or(1, |n| n.get().min(8)));
        while let Some(arg) = args.next() {
            if map.is_some() {
                return Err("expected exactly one map argument at the end".into());
            }
            let token = arg.to_ascii_lowercase();
            let pass = match token.to_str() {
                Some("+bsp") => Pass::Bsp {
                    only_objects: false,
                    options: Default::default(),
                },
                Some(_) if is_vis(&token) => Pass::Vis(VisOptions {
                    workers: auto_workers()?,
                    ..Default::default()
                }),
                Some(_) if is_light(&token) => Pass::Light(LightOptions {
                    workers: auto_workers()?,
                    ..Default::default()
                }),
                Some("") => return Err("empty map name".into()),
                Some(s) if s.starts_with('+') => return Err(format!("unknown stage: {s}")),
                Some(s) if s.starts_with('-') => {
                    // Both BSP parsers and v50 VIS/LIGHT compare literal
                    // bytes. v51 0043cd40 and 004433f0 fold case.
                    if legacy && arg != token {
                        if matches!(passes.last(), Some(Pass::Bsp { .. })) {
                            return Err(format!("case-sensitive BSP option: {}", arg.display()));
                        }
                        v50_option_error.get_or_insert_with(|| {
                            format!("case-sensitive v50 option: {}", arg.display())
                        });
                    }
                    // 0043d2a0 accepts only these LIGHT options. Check
                    // presence before unused volume settings are discarded
                    // (including an explicit -radiosity 0). The two Rust
                    // precision switches are also accepted here.
                    if legacy
                        && matches!(passes.last(), Some(Pass::Light(_)))
                        && !matches!(
                            s,
                            "-threads"
                                | "-v"
                                | "-area"
                                | "-point"
                                | "-notrace"
                                | "-extra"
                                | "-extrawide"
                                | "-border"
                                | "-nosurf"
                                | "-dump"
                                | "-x87"
                                | "-legacyfans"
                        )
                    {
                        v50_option_error.get_or_insert_with(|| format!("{s} requires v51 LIGHT"));
                    }
                    match (passes.last_mut(), s) {
                        (Some(_), "-v") => verbose = true,
                        (Some(Pass::Bsp { .. }), "-verboseobjects") => {
                            verbose = true;
                            diagnostics.verbose_objects = true;
                        }
                        (Some(Pass::Bsp { options, .. }), "-showseams") => {
                            options.show_seams = true
                        }
                        (Some(Pass::Bsp { only_objects, .. }), "-onlyobjs") => *only_objects = true,
                        (Some(Pass::Bsp { options, .. }), "-notjunc") => {
                            options.no_tjunctions = true
                        }
                        (Some(Pass::Bsp { options, .. }), "-nofog") => options.no_fog = true,
                        (Some(Pass::Bsp { options, .. }), "-nowater") => options.no_water = true,
                        (Some(Pass::Bsp { options, .. }), "-nodetail") => options.no_detail = true,
                        (Some(Pass::Bsp { options, .. }), "-fulldetail") => {
                            options.full_detail = true
                        }
                        (Some(Pass::Bsp { options, .. }), "-ignoreleak") => {
                            options.ignore_leak = true
                        }
                        (Some(Pass::Bsp { options, .. }), "-leaktest") => options.leak_test = true,
                        // Only the BSP diagnostics read the parsed volume
                        // (00433470 / 00435a60); no brushes are filtered.
                        (Some(Pass::Bsp { .. }), "-micro") => {
                            diagnostics.micro = args
                                .next()
                                .and_then(real)
                                .ok_or("missing or invalid -micro volume")?;
                        }
                        // 00432880 sets diagnostic globals only for these.
                        (Some(Pass::Bsp { .. }), "-noweld") => diagnostics.no_weld = true,
                        (Some(Pass::Bsp { .. }), "-nomerge") => diagnostics.no_merge = true,
                        (Some(Pass::Bsp { .. }), "-nosubdiv") => diagnostics.no_subdiv = true,
                        (Some(Pass::Bsp { .. }), "-nofill") => diagnostics.no_fill = true,
                        (Some(Pass::Bsp { .. }), "-draw") => diagnostics.draw = true,
                        (Some(Pass::Bsp { .. }), "-glview") => (),
                        (Some(Pass::Bsp { .. }), "-testexpand") => test_expand = true,
                        (Some(Pass::Bsp { .. }), "-fakemap") => fake_map = true,
                        (Some(Pass::Bsp { .. } | Pass::Vis(_)), "-tmpout") => tmp_out = true,
                        (Some(Pass::Vis(_)), "-tmpin") => tmp_in = true,
                        (Some(Pass::Vis(_)), "-delprt") => delete_portals = true,
                        (Some(Pass::Vis(o)), "-fast") => o.fast = true,
                        // v50 004370d0 and v51 0043cd40 parse TestLevel.
                        // Neither portal flow reads it, even for -level 4.
                        (Some(Pass::Vis(_)), "-level") => {
                            diagnostics.test_level = Some(
                                args.next()
                                    .and_then(integer)
                                    .ok_or("missing or invalid -level integer")?,
                            );
                        }
                        (Some(Pass::Vis(o)), "-nosort") => o.no_sort = true,
                        (Some(Pass::Vis(o)), "-merge") => o.merge = true,
                        (Some(Pass::Vis(o)), "-nopassage") => o.no_passage = true,
                        (Some(pass), "-threads") => {
                            let count = args
                                .next()
                                .and_then(integer)
                                .and_then(|n| usize::try_from(n).ok())
                                .ok_or("missing or invalid -threads count")?;
                            let workers = Workers::new(count)?;
                            match pass {
                                Pass::Vis(o) => o.workers = workers,
                                Pass::Light(o) => {
                                    diagnostics.light_threads = Some(count);
                                    o.workers = workers;
                                }
                                // The BSP builder currently runs serially.
                                Pass::Bsp { .. } => (),
                            }
                        }
                        (Some(Pass::Light(_)), s) if s == "-new" || s.starts_with("-vol") => {
                            use_volume = true
                        }
                        (Some(Pass::Light(_)), "-nostitching") => volume.no_stitching = true,
                        (Some(Pass::Light(_)), "-nofilter") => volume.no_filter = true,
                        (Some(Pass::Light(_)), "-accuratefilter") => volume.accurate_filter = true,
                        (Some(Pass::Light(_)), "-nobackfaceculling") => {
                            volume.no_backface_culling = true
                        }
                        (Some(Pass::Light(_)), "-tracelight") => volume.trace_light = true,
                        (Some(Pass::Light(_)), "-radiosity") => {
                            volume.radiosity = args
                                .next()
                                .and_then(integer)
                                .ok_or("missing or invalid -radiosity integer")?;
                        }
                        (Some(Pass::Light(o)), "-notracetrees") => o.no_trace_trees = true,
                        (Some(Pass::Light(o)), "-dump") => o.dump = true,
                        (Some(Pass::Light(_)), "-area" | "-point") => {
                            let factor = args
                                .next()
                                .and_then(|v| crate::ini::real64(v.as_encoded_bytes(), legacy))
                                .ok_or_else(|| format!("missing or invalid {s} scale"))?;
                            scales.push(if s == "-area" {
                                LightScale::Area(factor)
                            } else {
                                LightScale::Point(factor)
                            });
                        }
                        (Some(Pass::Light(o)), "-extra") => {
                            if o.sampling == Sampling::Normal {
                                o.sampling = Sampling::Extra
                            }
                        }
                        (Some(Pass::Light(o)), "-extrawide") => o.sampling = Sampling::ExtraWide,
                        (Some(Pass::Light(o)), "-border") => o.border = true,
                        (Some(Pass::Light(o)), "-notrace") => o.no_trace = true,
                        (Some(Pass::Light(o)), "-nosurf") => o.no_surface_trace = true,
                        (Some(Pass::Light(o)), "-stylesmin" | "-samplesize") => {
                            let value = args
                                .next()
                                .and_then(integer)
                                .ok_or_else(|| format!("missing or invalid {s} integer"))?;
                            if s == "-stylesmin" {
                                o.styles_min = Some(value);
                            } else {
                                o.sample_size = Some(value.max(1) as u32);
                            }
                        }
                        (Some(Pass::Light(o)), "-novertex" | "-novertexlighting") => {
                            o.no_vertex = true
                        }
                        (Some(Pass::Light(o)), "-nogrid" | "-nogridlighting") => o.no_grid = true,
                        (Some(Pass::Light(o)), "-noflarelights") => o.no_flare_lights = true,
                        (Some(Pass::Light(o)), "-patchshadows") => o.patch_shadows = true,
                        (Some(Pass::Light(o)), "-x87") => o.x87 = true,
                        (Some(Pass::Light(o)), "-legacyfans") => o.legacy_fans = true,
                        _ => return Err(format!("unsupported or misplaced option: {s}")),
                    }
                    continue;
                }
                _ => {
                    map = Some(PathBuf::from(arg));
                    continue;
                }
            };
            // 00433470 matches whole stage names. Only 00435a60
            // recognizes +vis* and +rad* prefixes.
            if legacy && !matches!(token.to_str(), Some("+bsp" | "+vis" | "+light")) {
                v50_option_error.get_or_insert_with(|| format!("{} requires v51", arg.display()));
            }
            if let Some(index) = passes
                .iter()
                .position(|p| std::mem::discriminant(p) == std::mem::discriminant(&pass))
            {
                if !legacy {
                    return Err(format!("duplicate stage: {}", arg.to_string_lossy()));
                }
                // A repeated selector resumes the existing options. The
                // final sort below still schedules each stage only once.
                passes[index..].rotate_left(1);
                continue;
            }
            passes.push(pass);
        }
        if passes.is_empty() {
            return Err("select at least one of +bsp, +vis, +light".into());
        }
        passes.sort_by_key(|pass| match pass {
            Pass::Bsp { .. } => 0,
            Pass::Vis(_) => 1,
            Pass::Light(_) => 2,
        });
        // Both originals accept these flags together. Object edits skip the
        // flood and draw passes; -ignoreleak lets a flood continue before
        // -leaktest would stop it. Keep the portable CLI's conflict checks.
        if !legacy
            && let Some(Pass::Bsp {
                only_objects,
                options,
            }) = passes.first()
        {
            if options.leak_test && (*only_objects || options.ignore_leak) {
                return Err("-leaktest conflicts with -ignoreleak and -onlyobjs".into());
            }
            if *only_objects
                && (options.no_fog
                    || options.no_tjunctions
                    || options.ignore_leak
                    || options.show_seams)
            {
                return Err("only brush filters can accompany -onlyobjs".into());
            }
        }
        if use_volume && let Some(Pass::Light(o)) = passes.last_mut() {
            o.volume = Some(volume);
        }
        let plan = Self {
            v50_option_error,
            map: map.ok_or("missing map name or path")?,
            passes,
            verbose,
            fake_map,
            test_expand,
            tmp_in,
            tmp_out,
            delete_portals,
            diagnostics,
        };
        Ok((plan, scales))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_repeated_stages_resume_existing_options() {
        let parse = |s: &str| {
            CompilePlan::parse_with_legacy(s.split_whitespace().map(OsString::from), true).unwrap()
        };
        for (repeated, combined) in [
            (
                "+bsp -nowater +bsp -nofog room",
                "+bsp -nowater -nofog room",
            ),
            (
                "+bsp -nofog +light -extra +bsp -nowater +light -notrace room",
                "+bsp -nofog -nowater +light -extra -notrace room",
            ),
            (
                "+bsp +vis -fast +light +vis -v room",
                "+bsp +vis -fast -v +light room",
            ),
            ("+bsp +light -extra +light room", "+bsp +light -extra room"),
            (
                "+bsp +light -point 2 +light -point 3 room",
                "+bsp +light -point 6 room",
            ),
        ] {
            assert_eq!(parse(repeated).passes, parse(combined).passes, "{repeated}");
            assert!(CompilePlan::parse(repeated.split_whitespace().map(OsString::from)).is_err());
        }
    }

    #[test]
    fn volume_engine_selection_is_independent_of_stage_and_option_order() {
        for stage in ["+light", "+RAD", "+radiosity"] {
            for mode in ["-new", "-VOL", "-volume", ""] {
                let command = format!(
                    "{stage} -nostitching -radiosity -1 -accuratefilter {mode} -nofilter -nobackfaceculling -tracelight -threads 3 +visibility -fast +bsp -showseams -threads 1 room"
                );
                let plan =
                    CompilePlan::parse(command.split_whitespace().map(OsString::from)).unwrap();
                let [
                    Pass::Bsp { options, .. },
                    Pass::Vis(vis),
                    Pass::Light(light),
                ] = plan.passes.as_slice()
                else {
                    panic!()
                };
                assert!(options.show_seams && vis.fast);
                assert_eq!(light.workers, Workers::new(3).unwrap());
                assert_eq!(
                    light.volume,
                    (!mode.is_empty()).then_some(VolumeOptions {
                        radiosity: -1,
                        no_stitching: true,
                        no_filter: true,
                        accurate_filter: true,
                        no_backface_culling: true,
                        trace_light: true,
                    })
                );
            }
        }
    }

    #[test]
    fn compatibility_switches_leave_payload_options_alone() {
        let parse = |s: &str| CompilePlan::parse(s.split_whitespace().map(OsString::from)).unwrap();
        let baseline = parse("+bsp room");
        for switches in [
            "-noweld",
            "-nofill",
            "-nomerge",
            "-nosubdiv",
            "-noweld -nofill -nomerge -nosubdiv",
        ] {
            let plan = parse(&format!("+bsp {switches} room"));
            assert_eq!(plan.passes, baseline.passes, "{switches}");
        }
        let plan = parse(
            "+bsp -draw -glview -verboseobjects -tmpout -fakemap -testexpand +vis -tmpin -tmpout -delprt +light -v -notracetrees -dump room",
        );
        assert!(plan.verbose);
        assert!(plan.fake_map && plan.test_expand);
        assert!(plan.tmp_in && plan.tmp_out && plan.delete_portals);
        assert_eq!(
            plan.passes,
            parse("+bsp +vis +light -notracetrees -dump room").passes
        );
    }

    #[test]
    fn stage_order_and_options() {
        let plan = CompilePlan::parse(
            [
                "+LIGHT",
                "-extrawide",
                "-extra",
                "-border",
                "-notrace",
                "-threads",
                "4",
                "+vis",
                "-threads",
                "2",
                "-FAST",
                "-nosort",
                "+bsp",
                "-onlyobjs",
                "Maps/Test Room.map",
            ]
            .map(OsString::from),
        )
        .unwrap();
        assert_eq!(plan.map, PathBuf::from("Maps/Test Room.map"));
        assert_eq!(
            plan.passes,
            [
                Pass::Bsp {
                    only_objects: true,
                    options: Default::default()
                },
                Pass::Vis(VisOptions {
                    workers: Workers::new(2).unwrap(),
                    fast: true,
                    no_sort: true,
                    merge: false,
                    no_passage: false
                }),
                Pass::Light(LightOptions {
                    workers: Workers::new(4).unwrap(),
                    sampling: Sampling::ExtraWide,
                    border: true,
                    no_trace: true,
                    ..Default::default()
                }),
            ]
        );
    }

    #[test]
    fn vis_test_level_does_not_change_flow_or_override_fast() {
        let parse = |s: &str| CompilePlan::parse(s.split_whitespace().map(OsString::from));
        for mode in ["", "-fast"] {
            let plain = parse(&format!("+vis {mode} room")).unwrap();
            let level = parse(&format!("+vis {mode} -level 4 room")).unwrap();
            assert_eq!(level.passes, plain.passes);
            assert_eq!(level.map, plain.map);
        }
        for bad in ["+vis -level", "+vis -level x room", "+light -level 4 room"] {
            assert!(parse(bad).is_err());
        }
    }

    #[test]
    fn fan_shadows_can_be_combined_with_portable_style_cropping() {
        let parse = |s: &str| CompilePlan::parse(s.split_whitespace().map(OsString::from));
        let plan = parse("+light -legacyfans -x87 -stylesmin 5 room").unwrap();
        let [Pass::Light(light)] = plan.passes.as_slice() else {
            panic!()
        };
        assert!(light.legacy_fans && light.x87 && !light.legacy_bugs);
        assert_eq!(light.styles_min, Some(5));
        assert!(parse("+bsp -legacyfans room").is_err());
        assert!(parse("+vis -legacyfans room").is_err());
    }

    #[test]
    fn light_auto_workers_and_explicit_serial_are_stage_local() {
        let parse = |s: &str| CompilePlan::parse(s.split_whitespace().map(OsString::from)).unwrap();
        let plan = parse("+vis -threads 16 +light room");
        let [Pass::Vis(vis), Pass::Light(light)] = plan.passes.as_slice() else {
            panic!("expected VIS followed by LIGHT");
        };
        assert_eq!(vis.workers, Workers::new(16).unwrap());
        let expected = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
        assert_eq!(light.workers, Workers::new(expected).unwrap());
        assert_eq!(
            parse("+light -threads 1 room").passes,
            [Pass::Light(LightOptions::default())]
        );
    }

    #[test]
    fn standalone_vis_does_not_schedule_bsp() {
        let plan = CompilePlan::parse(["+vis", "enter"].map(OsString::from)).unwrap();
        let [Pass::Vis(options)] = plan.passes.as_slice() else {
            panic!("expected only VIS");
        };
        assert!((1..=8).any(|n| options.workers == Workers::new(n).unwrap()));
        let serial =
            CompilePlan::parse(["+vis", "-threads", "1", "enter"].map(OsString::from)).unwrap();
        assert_eq!(serial.passes, [Pass::Vis(VisOptions::default())]);
    }

    #[test]
    fn bsp_geometry_switches() {
        let plan = CompilePlan::parse(
            [
                "+bsp",
                "-noFog",
                "-notjunc",
                "-nowater",
                "-nodetail",
                "-fulldetail",
                "-ignoreleak",
                "room",
            ]
            .map(OsString::from),
        )
        .unwrap();
        assert_eq!(
            plan.passes,
            [Pass::Bsp {
                only_objects: false,
                options: BspOptions {
                    no_fog: true,
                    no_water: true,
                    no_detail: true,
                    full_detail: true,
                    ignore_leak: true,
                    no_tjunctions: true,
                    ..Default::default()
                }
            }]
        );
    }

    #[test]
    fn legacy_switch_values_use_decimal_prefixes_and_keep_worker_bounds() {
        let parse = |s: &str, legacy| {
            CompilePlan::parse_with_legacy(s.split_whitespace().map(OsString::from), legacy)
        };
        let command = "+bsp -micro 1.25units -threads 1x +vis -level +4x +light -point 1.5e0units -area .5units -stylesmin 8x -samplesize 8x -vol -radiosity 1x -threads 1x room";
        assert!(parse(command, false).is_err());
        let plan = parse(command, true).unwrap();
        assert_eq!(plan.diagnostics.micro, 1.25);
        assert_eq!(plan.diagnostics.test_level, Some(4));
        let Pass::Light(o) = plan.passes[2] else {
            panic!()
        };
        assert_eq!((o.point_scale, o.area_scale), (1.5, 0.5));
        assert_eq!((o.styles_min, o.sample_size), (Some(8), Some(8)));
        assert_eq!(o.volume.unwrap().radiosity, 1);
        assert_eq!(o.workers, Workers::new(1).unwrap());
        for bad in [
            "+vis -threads 17x room",
            "+light -point 1e500x room",
            "+bsp -micro",
        ] {
            assert!(parse(bad, true).is_err());
        }
    }

    #[test]
    fn rejects_invalid_commands() {
        for args in [
            "",
            "map",
            "+bsp",
            "+vis -onlyobjs map",
            "+vis -nofog map",
            "+light -notjunc map",
            "+bsp -onlyobjs -nofog map",
            "+bsp -leaktest -ignoreleak map",
            "+bsp -onlyobjs -leaktest map",
            "+vis -nowater map",
            "+bad map",
            "+bsp +BSP map",
            "+light map extra",
            "-fast +vis map",
            "+light -threads 0 map",
            "+vis -threads 17 map",
            "+light -threads map",
            "+light -area NaN map",
            "+light -point inf map",
            "+light -point map",
            "+light -stylesmin map",
            "+light -samplesize 1.5 map",
            "+bsp -nosurf map",
            "+bsp -micro NaN map",
            "+bsp -micro map",
            "+vis -micro 1 map",
            "+bsp -patchshadows map",
            "+vis -area 2 map",
            "+bsp -threads 0 room",
            "+bsp -onlyobjs -showseams room",
            "+vis -new room",
            "+bsp -vol room",
            "+rad -radiosity room",
            "+rad -radiosity 1.5 room",
            "+rad +light room",
            "+light -showseams room",
        ] {
            assert!(
                CompilePlan::parse(args.split_whitespace().map(OsString::from)).is_err(),
                "{args}"
            );
        }
    }
}
