//! Stage settings read by v50 00432e10 and v51 00435300.
//! Paths and file creation stay under CLI control.
use crate::plan::Pass;
use shinemap::light::Sampling;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub struct Directories {
    pub maps: Option<PathBuf>,
    pub slv: Option<PathBuf>,
    pub temp: Option<PathBuf>,
    pub textures: Option<PathBuf>,
    pub effectors: Option<PathBuf>,
    pub models: Option<PathBuf>,
}

// CIniFile_ParseStream (00468cf0) recognizes a comment at the first
// nonblank character. An inline semicolon remains in the value.
fn line_text(raw: &[u8], legacy: bool) -> &[u8] {
    let text = raw.trim_ascii();
    if text.starts_with(b";") {
        return &[];
    }
    if legacy {
        // A missing closing bracket does not start a named section.
        // Apply the same rule to directory and stage lookups.
        if text.starts_with(b"[") && !text.contains(&b']') {
            return &[];
        }
        text
    } else {
        text.split(|&b| b == b';').next().unwrap().trim_ascii_end()
    }
}

// The byte-oriented original only recognizes '[' at the first nonblank
// byte. A UTF-8 BOM hides that first header, but not subsequent sections.
fn lines(bytes: &[u8], legacy: bool) -> impl Iterator<Item = &[u8]> {
    let bytes = if legacy {
        bytes
    } else {
        bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)
    };
    bytes
        .split(|&b| b == b'\n')
        .map(move |raw| line_text(raw, legacy))
}

/// Relative paths in portable builds use the supplied INI's directory as
/// the original Bin directory. Keep Windows separators usable on Unix.
pub fn directories(
    bytes: &[u8],
    path: &Path,
    explicit_textures: bool,
    legacy: bool,
) -> Result<Directories, String> {
    let mut dirs = Directories::default();
    let mut active = false;
    let mut seen = HashSet::new();
    for text in lines(bytes, legacy) {
        if let Some(header) = text.strip_prefix(b"[") {
            if active {
                break;
            }
            active = header
                .split(|&b| b == b']')
                .next()
                .unwrap()
                .trim_ascii()
                .eq_ignore_ascii_case(b"directories");
        } else if active && let Some(i) = text.iter().position(|&b| b == b'=') {
            let key = text[..i].trim_ascii().to_ascii_lowercase();
            let dst = match key.as_slice() {
                b"mapspath" => &mut dirs.maps,
                b"slvpath" => &mut dirs.slv,
                b"temppath" => &mut dirs.temp,
                b"texturespath" => &mut dirs.textures,
                b"effectorspath" => &mut dirs.effectors,
                b"modelspath" => &mut dirs.models,
                _ => continue,
            };
            let value = text[i + 1..].trim_ascii();
            if !seen.insert(key) || value.is_empty() {
                continue;
            }
            let value = std::str::from_utf8(value).map_err(|_| "invalid UTF-8 directory in INI")?;
            *dst = Some(
                path.parent()
                    .unwrap_or(Path::new("."))
                    .join(value.replace('\\', "/")),
            );
        }
    }
    // Both 0044e180 (v50) and 00469640 (v51) use Maps under Bin
    // for sources, but the sibling Data/Maps for compiled archives.
    let bin = path.parent().unwrap_or(Path::new("."));
    let data = bin.join("../Data");
    dirs.maps.get_or_insert_with(|| bin.join("Maps"));
    dirs.slv.get_or_insert_with(|| data.join("Maps"));
    dirs.temp.get_or_insert_with(|| bin.join("TempShineMap"));
    // Keep asset-free maps usable without an installed game. Explicit
    // roots still report missing paths and override all inferred roots.
    // The INI resolver looks up all three defaults independently.
    // A CLI texture root keeps the portable sibling lookup instead.
    if !explicit_textures {
        for (root, name) in [
            (&mut dirs.textures, "Textures"),
            (&mut dirs.effectors, "Effectors"),
            (&mut dirs.models, "Models"),
        ] {
            if root.is_none() && data.join(name).is_dir() {
                *root = Some(data.join(name));
            }
        }
    }
    Ok(dirs)
}

// 0046fcdb consumes a signed decimal prefix with 32-bit arithmetic.
pub(crate) fn integer(value: &[u8], legacy: bool) -> Option<i32> {
    if !legacy {
        return std::str::from_utf8(value).ok()?.parse().ok();
    }
    Some(shinemap::map::legacy_decimal(value))
}

// ConvertStringToDouble (0046fc84) accepts trailing text. A partial
// exponent ends the number before the 'e'. Keep nonfinite scales out.
pub(crate) fn real(value: &[u8], legacy: bool) -> Option<f32> {
    if !legacy {
        return std::str::from_utf8(value)
            .ok()?
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite());
    }
    let result = real64(value, legacy)? as f32;
    result.is_finite().then_some(result)
}

pub(crate) fn real64(value: &[u8], legacy: bool) -> Option<f64> {
    let text = if legacy {
        shinemap::map::real_prefix(value).map_or("0", |(prefix, _)| prefix)
    } else {
        std::str::from_utf8(value).ok()?
    };
    let result = text.parse::<f64>().ok()?;
    result.is_finite().then_some(result)
}

fn boolean(value: &[u8], legacy: bool) -> Option<bool> {
    match value.to_ascii_lowercase().as_slice() {
        b"yes" | b"true" | b"on" => Some(true),
        b"no" | b"false" | b"off" => Some(false),
        v => Some(integer(v, legacy)? != 0),
    }
}

/// Returns whether a selected stage requested verbose diagnostics.
pub fn apply(
    bytes: &[u8],
    passes: &mut [Pass],
    v51: bool,
    legacy: bool,
    diagnostics: &mut crate::plan::Diagnostics,
) -> Result<bool, String> {
    let mut section = Vec::new();
    let mut sections = HashSet::new();
    let mut keys = HashSet::new();
    let mut verbose = false;
    let mut wide = false;
    for (line, text) in lines(bytes, legacy).enumerate() {
        if text.starts_with(b"[") {
            // LookupIniString (00469390) stops at the first matching
            // section, then at the first matching key in that section.
            let end = text
                .iter()
                .position(|&b| b == b']')
                .ok_or_else(|| format!("invalid section at line {}", line + 1))?;
            section = text[1..end].trim_ascii().to_ascii_lowercase();
            if !matches!(section.as_slice(), b"bsp" | b"vis" | b"light")
                || !sections.insert(section.clone())
            {
                section.clear();
            }
            keys.clear();
            continue;
        }
        if section.is_empty() {
            continue;
        }
        let Some(eq) = text.iter().position(|&b| b == b'=') else {
            continue;
        };
        let key = text[..eq].trim_ascii().to_ascii_lowercase();
        let value = text[eq + 1..].trim_ascii();
        if !keys.insert(key.clone()) || value.is_empty() {
            continue;
        }
        let invalid = || {
            format!(
                "invalid {} at line {}",
                String::from_utf8_lossy(&key),
                line + 1
            )
        };
        let enabled = || boolean(value, legacy).ok_or_else(invalid);
        let number = || real(value, legacy).ok_or_else(invalid);
        for pass in passes.iter_mut() {
            match (pass, section.as_slice(), key.as_slice()) {
                (Pass::Bsp { .. }, b"bsp", b"verbose") | (Pass::Vis(_), b"vis", b"verbose") => {
                    verbose |= enabled()?
                }
                (Pass::Bsp { options, .. }, b"bsp", b"nowater") => options.no_water |= enabled()?,
                (
                    Pass::Bsp {
                        only_objects: false,
                        options: shinemap::slv::BspOptions { lm_resolution, .. },
                    }
                    | Pass::Light(shinemap::light::LightOptions { lm_resolution, .. }),
                    b"light",
                    b"lmresolution",
                ) => {
                    let v = number()?;
                    *lm_resolution = (v != 0.).then(|| v.clamp(2., 64.) as u32);
                }
                (
                    Pass::Bsp {
                        only_objects: false,
                        options,
                    },
                    b"bsp",
                    b"fogtess",
                ) => {
                    options.fog_tess = if legacy {
                        integer(value, true).ok_or_else(invalid)?.max(0) as u32
                    } else {
                        std::str::from_utf8(value)
                            .ok()
                            .and_then(|v| v.parse::<u32>().ok())
                            .ok_or_else(invalid)?
                    };
                }
                (
                    Pass::Bsp {
                        only_objects: false,
                        options,
                    },
                    b"bsp",
                    b"nofog",
                ) => options.no_fog |= enabled()?,
                (
                    Pass::Bsp {
                        only_objects: false,
                        options,
                    },
                    b"bsp",
                    b"notjunctions",
                ) => options.no_tjunctions |= enabled()?,
                (Pass::Vis(o), b"vis", b"fast") => o.fast |= enabled()?,
                (Pass::Vis(o), b"vis", b"nosort") => o.no_sort |= enabled()?,
                (Pass::Vis(_), b"vis", b"testlevel") => {
                    // Parsed for diagnostics only, like -level.
                    let level = integer(value, legacy).ok_or_else(invalid)?;
                    if v51 && level != 0 {
                        diagnostics.test_level.get_or_insert(level);
                    }
                }
                (Pass::Vis(o), b"vis", b"merge") if v51 => o.merge |= enabled()?,
                (Pass::Vis(o), b"vis", b"nopassage") if v51 => o.no_passage |= enabled()?,
                (Pass::Light(o), b"light", b"notracetrees") if v51 => {
                    o.no_trace_trees |= enabled()?;
                }
                (Pass::Light(o), b"light", b"noflarelights") if v51 => {
                    o.no_flare_lights |= enabled()?
                }
                (Pass::Light(o), b"light", b"stylesmin") if v51 && o.styles_min.is_none() => {
                    let n = integer(value, legacy).ok_or_else(invalid)?;
                    o.styles_min = Some(if (1..=128).contains(&n) { n } else { 5 });
                }
                (Pass::Light(o), b"light", b"scalepointlight" | b"scalearealight") => {
                    let factor = number()?;
                    // 00432e10 ignores zero in the INI, unlike -point or -area.
                    if factor != 0. {
                        let scale = if key == b"scalepointlight" {
                            o.point_scale *= f64::from(factor);
                            o.point_power_scale()
                        } else {
                            o.area_scale *= factor;
                            o.area_scale
                        };
                        if !scale.is_finite() {
                            return Err(invalid());
                        }
                    }
                }
                (Pass::Light(o), b"light", b"extra") => {
                    if enabled()? && o.sampling == Sampling::Normal {
                        o.sampling = Sampling::Extra;
                    }
                }
                (Pass::Light(_), b"light", b"extrawide") => wide = enabled()?,
                _ => {}
            }
        }
    }
    // 004437f0 reports ExtraWide even when Extra is off.
    diagnostics.extra_wide = wide;
    // 0043b9c0 only consults ExtraWide inside the Extra sampling path.
    // The CLI's -extrawide switch sets both flags; the INI keys are independent.
    for pass in passes {
        if wide
            && let Pass::Light(o) = pass
            && o.sampling == Sampling::Extra
        {
            o.sampling = Sampling::ExtraWide;
        }
    }
    Ok(verbose)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::CompilePlan;
    use std::ffi::OsString;

    fn apply(bytes: &[u8], passes: &mut [Pass]) -> Result<bool, String> {
        super::apply(bytes, passes, true, false, &mut Default::default())
    }

    #[test]
    fn legacy_directory_lookup_skips_unterminated_headers() {
        let ini = b"[Directories\nMapsPath=wrong\n[Directories]\n[broken\nMapsPath=Source";
        let dirs = directories(ini, Path::new("Bin/ShineMap.ini"), false, true).unwrap();
        assert_eq!(dirs.maps.unwrap(), Path::new("Bin/Source"));
    }

    #[test]
    fn legacy_semicolons_preserve_boolean_suffixes_and_directory_names() {
        let ini = b"[Directories]\n ; MapsPath=ignored\nMapsPath=Maps;Archive\n[BSP]\nNoFog=yes ; note\nNoWater=1 ; note\n[LIGHT]\nExtra=true;note";
        for legacy in [false, true] {
            let dirs = directories(ini, Path::new("Bin/ShineMap.ini"), false, legacy).unwrap();
            assert_eq!(
                dirs.maps.unwrap(),
                Path::new("Bin").join(if legacy { "Maps;Archive" } else { "Maps" })
            );
            for v51 in [false, true] {
                let mut plan =
                    CompilePlan::parse(["+bsp", "+light", "room"].map(OsString::from)).unwrap();
                super::apply(ini, &mut plan.passes, v51, legacy, &mut plan.diagnostics).unwrap();
                let [Pass::Bsp { options, .. }, Pass::Light(light)] = plan.passes.as_slice() else {
                    panic!()
                };
                assert_eq!(options.no_fog, !legacy);
                assert!(options.no_water);
                assert_eq!(light.sampling == Sampling::Extra, !legacy);
            }
        }
    }

    #[test]
    fn legacy_ini_uses_signed_numeric_prefixes() {
        let ini = b"[BSP]\nFogTess=-2unit\nNoFog=garbage\n[LIGHT]\nScalePointLight=1.5e+0units\nLMResolution=8px\nExtra=+01xx\nExtraWide=bad\nStylesMin=11x";
        for v51 in [false, true] {
            let mut plan =
                CompilePlan::parse(["+bsp", "+light", "room"].map(OsString::from)).unwrap();
            assert!(
                super::apply(ini, &mut plan.passes, v51, false, &mut plan.diagnostics).is_err()
            );
            super::apply(ini, &mut plan.passes, v51, true, &mut plan.diagnostics).unwrap();
            let [Pass::Bsp { options, .. }, Pass::Light(light)] = plan.passes.as_slice() else {
                panic!()
            };
            assert_eq!(options.fog_tess, 0);
            assert!(!options.no_fog);
            assert_eq!(options.lm_resolution, Some(8));
            assert_eq!(light.point_scale, 1.5);
            assert_eq!(light.sampling, Sampling::Extra);
            assert_eq!(light.styles_min, v51.then_some(11));
        }
        assert_eq!(integer(b"4294967297!", true), Some(1));
        assert_eq!(real(b"-.25E2x", true), Some(-25.));
        assert_eq!(real(b"2e+", true), Some(2.));
        assert_eq!(real(b"-.", true), Some(0.));
        assert_eq!(real(b"1e50000", true), None);
    }

    #[test]
    fn first_section_and_key_win_even_when_empty() {
        let mut passes = [Pass::Light(Default::default())];
        apply(b"[ Light ]\nScaleAreaLight=3\nscalearealight=2\nExtra=\nExtra=yes\n[LIGHT]\nScalePointLight=4", &mut passes).unwrap();
        let Pass::Light(light) = passes[0] else {
            panic!()
        };
        assert_eq!((light.area_scale, light.point_scale), (3., 1.));
        assert_eq!(light.sampling, Sampling::Normal);
    }

    #[test]
    fn v50_ignores_v51_defaults() {
        let ini = b"[BSP]\nVerbose=yes\n[VIS]\nMerge=1\nNoPassage=on\nTestLevel=4\n[LIGHT]\nNoTraceTrees=1\nNoFlareLights=1\nStylesMin=11";
        for v51 in [true, false] {
            let mut plan =
                CompilePlan::parse(["+bsp", "+vis", "+light", "room"].map(OsString::from)).unwrap();
            assert!(
                super::apply(ini, &mut plan.passes, v51, false, &mut plan.diagnostics).unwrap()
            );
            assert_eq!(plan.diagnostics.test_level, v51.then_some(4));
            let [_, Pass::Vis(vis), Pass::Light(light)] = plan.passes.as_slice() else {
                panic!()
            };
            assert_eq!(light.no_trace_trees, v51);
            assert_eq!(vis.merge, v51);
            assert_eq!(vis.no_passage, v51);
            assert_eq!(light.no_flare_lights, v51);
            assert_eq!(light.styles_min, v51.then_some(11));
            assert_eq!(
                super::apply(
                    b"[LIGHT]\nNoTraceTrees=bad",
                    &mut plan.passes,
                    v51,
                    false,
                    &mut plan.diagnostics
                )
                .is_err(),
                v51
            );
        }
    }

    #[test]
    fn v51_cli_overrides_ini_ranges() {
        let mut plan = CompilePlan::parse(
            [
                "+bsp",
                "+light",
                "-samplesize",
                "0",
                "-stylesmin",
                "500",
                "-nosurf",
                "room",
            ]
            .map(OsString::from),
        )
        .unwrap();
        apply(b"[LIGHT]\nLMResolution=32\nStylesMin=8", &mut plan.passes).unwrap();
        let Pass::Light(light) = plan.passes[1] else {
            panic!()
        };
        assert_eq!(light.sample_size, Some(1));
        assert_eq!(light.styles_min, Some(500));
        assert!(light.no_surface_trace && !light.no_trace);
        for (setting, expected) in [(0, 5), (128, 128), (129, 5)] {
            let mut passes = [Pass::Light(Default::default())];
            apply(
                format!("[LIGHT]\nStylesMin={setting}").as_bytes(),
                &mut passes,
            )
            .unwrap();
            let Pass::Light(light) = passes[0] else {
                panic!()
            };
            assert_eq!(light.styles_min, Some(expected));
        }
    }

    #[test]
    fn v51_light_switches_and_ini() {
        for (vertex, grid) in [
            ("-novertex", "-nogrid"),
            ("-novertexlighting", "-nogridlighting"),
        ] {
            let mut plan =
                CompilePlan::parse(["+light", vertex, grid, "room"].map(OsString::from)).unwrap();
            apply(b"[LIGHT]\nNoFlareLights=yes", &mut plan.passes).unwrap();
            let Pass::Light(o) = plan.passes[0] else {
                panic!()
            };
            assert!(o.no_vertex && o.no_grid && o.no_flare_lights);
        }
    }

    #[test]
    fn vis_settings_preserve_cli_overrides() {
        for (switches, ini) in [
            (vec!["+vis", "room"], "1"),
            (vec!["+vis", "-merge", "-nopassage", "room"], "0"),
        ] {
            let mut plan = CompilePlan::parse(switches.into_iter().map(OsString::from)).unwrap();
            apply(
                format!("[VIS]\nMerge={ini}\nNoPassage={ini}").as_bytes(),
                &mut plan.passes,
            )
            .unwrap();
            assert!(matches!(plan.passes[0],Pass::Vis(v) if v.merge && v.no_passage));
        }
    }

    #[test]
    fn stage_defaults_preserve_explicit_switches() {
        let mut plan = CompilePlan::parse(
            ["+bsp", "-nofog", "+vis", "+light", "-extra", "room"].map(OsString::from),
        )
        .unwrap();
        apply(b"\xef\xbb\xbf[Bsp]\r\nFogTess = 32 ; spacing\r\nNoFog=off\nNoTJunctions=YES\n[VIS]\nFast=1\nNoSort=on\n[light]\nExtraWide=True\nExtra=0\n[Directories]\nMapsPath=\xff",&mut plan.passes).unwrap();
        let [
            Pass::Bsp { options, .. },
            Pass::Vis(vis),
            Pass::Light(light),
        ] = plan.passes.as_slice()
        else {
            panic!()
        };
        assert_eq!(options.fog_tess, 32);
        assert!(options.no_fog && options.no_tjunctions && vis.fast && vis.no_sort);
        assert_eq!(light.sampling, Sampling::ExtraWide);
    }

    #[test]
    fn scales_and_wide_sampling_are_independent() {
        let (mut plan, scales) = CompilePlan::parse_stages(
            ["+light", "-point", "3", "-area", "0", "room"].map(OsString::from),
            false,
        )
        .unwrap();
        apply(
            b"[Light]\nScalePointLight=.5\nScaleAreaLight=3\nExtraWide=1",
            &mut plan.passes,
        )
        .unwrap();
        crate::plan::apply_light_scales(&mut plan.passes, scales).unwrap();
        let Pass::Light(light) = plan.passes[0] else {
            panic!()
        };
        assert_eq!((light.point_scale, light.area_scale), (1.5, 0.));
        assert_eq!(light.sampling, Sampling::Normal);
        assert!(apply(b"[Light]\nScaleAreaLight=NaN", &mut plan.passes).is_err());
    }

    #[test]
    fn validate_only_selected_stages() {
        let mut plan = CompilePlan::parse(["+vis", "room"].map(OsString::from)).unwrap();
        apply(b"[BSP]\nFogTess=-1", &mut plan.passes).unwrap();
        assert!(
            apply(b"[VIS]\nFast=maybe", &mut plan.passes)
                .unwrap_err()
                .contains("line 2")
        );
    }
}
