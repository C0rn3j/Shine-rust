use super::{super::Format, Effect};

// ParseEffectorParams tables at 004645b0 / 004832f0. Renderer-only
// directives still control whether the compiler reaches later settings.
fn params(format: Format) -> impl Iterator<Item = &'static str> {
    [
        "NoMipmaps",
        "NoSpots",
        "Material",
        "PolygonOffset",
        "FogParms",
        "FogGen",
        "Portal",
        "Lightning",
        "DeformVertexes",
        "NoDeformEdges",
        "TessSize",
        "SkyBox",
        "SkyTessPoint",
        "SkySmoothZone0",
        "SkySmoothZone1",
        "SkyBorderColor",
        "SkySmoothLayersMask",
        "Cull",
        "FogOnly",
        "Sort",
        "Detail",
        "NoDetail",
        "Normal",
        "BumpEval",
        "BumpScale",
        "BumpOffset",
        "SndEnvironment",
    ]
    .into_iter()
    .chain((format == Format::V51).then_some("LightMaterial"))
}

pub(super) fn missing_param(key: &[u8], name: &[u8], format: Format) {
    let kind = match key {
        b"lightning" | b"material" => "name",
        b"skybox"
        | b"skytesspoint"
        | b"skysmoothzone0"
        | b"skysmoothzone1"
        | b"skysmoothlayersmask"
        | b"skybordercolor"
        | b"cull"
        | b"detail"
        | b"bumpeval" => "argument",
        _ => return,
    };
    if let Some(label) = params(format).find(|s| key.eq_ignore_ascii_case(s.as_bytes())) {
        eprintln!(
            "ShineMap: missing {label} {kind} in Effector '{}'",
            String::from_utf8_lossy(name)
        );
    }
}

// ReadEffectorDirective uses ordered prefix matches. Even renderer-only
// names determine whether the compiler reaches a later Map or Offset.
// Layer: 004647c8 / 00483510. Flare: 00464578 / 004832b0.
fn section_names(section: &[u8], format: Format) -> &'static [&'static str] {
    const FLARE: &[&str] = &[
        "Flare",
        "RgbStyle",
        "ColorScale",
        "Offset",
        "EmitType",
        "NoBreakable",
        "NoLStyle",
    ];
    match section {
        b"effector" => &[
            "Params",
            "Flare",
            "SunFlares",
            "CurFlare",
            "Layer",
            "ClientEffect",
            "Orient",
            "ShineMap",
            "TexProcedure",
            "LightStyle",
            "DeclareMaterial",
        ],
        b"sequence" => &["Maps", "Time", "Random", "Loop"],
        b"wave" => &["Type", "Level", "Amp", "Phase", "Freq", "Clamp"],
        b"layer" => &[
            "Map",
            "TexType",
            "Blend",
            "NoPortalBlend",
            "DepthFunc",
            "AlphaFunc",
            "ClampTexCoords",
            "rgbGen",
            "AlphaGen",
            "TexGen",
            "tcGen",
            "TexCoordMod",
            "tcMod",
            "DepthMask",
            "NoDepthTest",
            "Sequence",
            "Procedure",
            "NoMipmaps",
            "BumpDetect",
            "TexColorOp",
            "CloudsDepth",
            "CloudsSize",
            "CloudsSpeed",
            "SkyPointColor",
            "SkyCornerColor",
            "SkySmoothCornerColor0",
            "SkySmoothCornerColor1",
        ],
        b"flare" if format == Format::V50 => &FLARE[..6],
        b"flare" => FLARE,
        _ => &[],
    }
}

pub(super) fn missing_flare(key: &[u8], name: &[u8], format: Format) {
    if let Some(label) = section_names(b"flare", format)[..5]
        .iter()
        .find(|s| key.eq_ignore_ascii_case(s.as_bytes()))
    {
        eprintln!(
            "ShineMap: missing {label} argument for Light Stage in Effector '{}'",
            String::from_utf8_lossy(name)
        );
    }
}

pub(super) fn section_keyword<'a>(
    section: &[u8],
    key: &'a [u8],
    format: Format,
) -> Option<&'a [u8]> {
    let prefix = |s: &'static str| {
        key.get(..s.len())
            .filter(|p| p.eq_ignore_ascii_case(s.as_bytes()))
    };
    if section == b"params" {
        params(format).find_map(prefix)
    } else {
        section_names(section, format)
            .iter()
            .copied()
            .find_map(prefix)
    }
}

// Order matters for prefix matching (TransHole precedes Trans) and is
// also the order printed by ReadEffectorDirective (00443c80 / 0044dbc0).
fn keywords(format: Format) -> impl Iterator<Item = &'static str> {
    let v51 = format == Format::V51;
    ["LMRes", "TransHole", "NoLightmap"]
        .into_iter()
        .chain(
            [
                "NoDraw",
                "NoSolid",
                "NoDamage",
                "NoImpact",
                "Hint",
                "Fog",
                "Sky",
                "AreaPortal",
                "Trans",
                "Structural",
                "Water",
                "Slime",
                "Lava",
                "PlayerClip",
                "MonsterClip",
                "Origin",
            ]
            .into_iter()
            .filter(move |_| v51),
        )
        .chain([
            "SurfLight",
            "SurfLStyle",
            "SurfColor",
            "SunParms",
            "MapTexture",
            "NoSkyLight",
            "LFType",
            "LFFunc",
            "LFScale",
            "LFPerPixel",
            "LFNormalizedColor",
        ])
        .chain(["Mins", "Maxs"].into_iter().filter(move |_| v51))
}

pub(super) fn keyword(key: &[u8], format: Format) -> Option<&[u8]> {
    keywords(format).find_map(|s| {
        key.get(..s.len())
            .filter(|prefix| prefix.eq_ignore_ascii_case(s.as_bytes()))
    })
}

pub(super) fn diagnostic(name: &[u8], line: &[u8], format: Format, section: &[u8]) -> String {
    let names: Vec<_> = match section {
        b"params" => params(format).collect(),
        b"shinemap" => keywords(format).collect(),
        _ => section_names(section, format).to_vec(),
    };
    format!(
        "Effector '{}' script error!\n*** Found token '{}' which was not one of the list (Skipping).\n    {}",
        String::from_utf8_lossy(name),
        String::from_utf8_lossy(line),
        names.join("\n    ")
    )
}

// Return false for directives that need a value.
pub(super) fn apply_flag(effect: &mut Effect, key: &[u8]) -> bool {
    match key {
        b"lfnormalizedcolor" => effect.filter.normalize = true,
        b"lfperpixel" => effect.filter.per_pixel = true,
        b"noskylight" => effect.sky.disabled = true,
        b"nolightmap" => effect.flags |= 0x200000,
        b"transhole" => effect.flags |= 0x800000,
        b"nodraw" => {
            effect.no_draw = true;
            effect.flags |= 0x80;
        }
        b"hint" => effect.flags |= 0x100,
        b"noimpact" => effect.flags |= 0x200,
        b"nodamage" => effect.flags |= 0x1000000,
        b"sky" => effect.flags |= 4,
        b"structural" => effect.contents |= 0x800,
        b"fog" => effect.contents |= 0x80000080,
        b"areaportal" => effect.contents |= 0x80008000,
        b"trans" => effect.contents |= 0x10000000,
        b"origin" => effect.contents |= 0x81000000,
        b"water" => effect.contents |= 0x80000020,
        b"slime" => effect.contents |= 0x80000010,
        b"lava" => effect.contents |= 0x80000008,
        b"nosolid" => effect.contents |= 0x80000000,
        b"playerclip" => {
            effect.contents |= 0x80010000;
            effect.flags |= 0x2000000;
        }
        b"monsterclip" => effect.contents |= 0x80020000,
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::super::{parse_named_effect, tokens};
    use super::*;

    #[test]
    fn unknown_keyword_stops_only_the_current_lighting_section() {
        let body = tokens(b"shinemap ( maptexture = a/b transhole bogus = xxx surflight = 55 ) params ( cull = none )");
        for format in [Format::V50, Format::V51] {
            let mut messages = vec![];
            let effect =
                parse_named_effect(b"test", &body, format, &[], &[], false, |section, token| {
                    assert_eq!(token, b"bogus");
                    messages.push(diagnostic(b"test", b"Bogus = xxx", format, section));
                })
                .unwrap();
            assert_eq!(messages.len(), 1);
            assert!(messages[0].contains("Found token 'Bogus = xxx'"));
            assert_eq!(messages[0].contains("NoDraw"), format == Format::V51);
            assert_eq!(
                keywords(format).count(),
                if format == Format::V51 { 32 } else { 14 }
            );
            assert_eq!(effect.image, b"a/b");
            assert_eq!(effect.flags, 0x800000);
            assert_eq!(effect.contents, 0);
            assert_eq!(effect.value, 0.);
            assert!(effect.emit_back);
        }
    }

    #[test]
    fn flag_prefix_and_filter_value_recovery_follow_version_tables() {
        for format in [Format::V50, Format::V51] {
            let body = tokens(b"shinemap ( hintwrong surflight = 55 )");
            let mut bad = Vec::new();
            let effect = parse_named_effect(b"test", &body, format, &[], &[], false, |_, key| {
                bad.extend_from_slice(key)
            })
            .unwrap();
            if format == Format::V51 {
                assert_eq!(bad, b"wrong");
                assert_eq!(effect.flags, 0x100);
            } else {
                assert_eq!(bad, b"hintwrong");
                assert_eq!(effect.flags, 0);
            }
            assert_eq!(effect.value, 0.);
            let body = tokens(b"shinemap ( lftype = bogus surflstyle = 256 surflight = 55 )");
            let effect =
                parse_named_effect(b"test", &body, format, &[], &[], false, |_, _| panic!())
                    .unwrap();
            assert_eq!(effect.value, 55.);
        }
    }
}
