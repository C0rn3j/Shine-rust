//! Resolve SES and STX metadata for BSP and LIGHT.
mod filter;
mod lighting;
mod links;
mod palette;
mod tree;
use crate::{
    map::Entity,
    spck::{ResourceArchive, word},
};
pub(crate) use filter::Filter;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::Path,
};
pub(super) use tree::Tree;

#[derive(Default)]
pub(crate) struct Materials {
    filter_bytes: usize,
    links: BTreeMap<Vec<u8>, Vec<u8>>,
    sizes: BTreeMap<Vec<u8>, [f64; 2]>,
    defaults: BTreeMap<Vec<u8>, [i32; 3]>,
    effects: BTreeMap<Vec<u8>, Effect>,
    colors: BTreeMap<Vec<u8>, [f64; 3]>,
    filters: BTreeMap<Vec<u8>, std::sync::Arc<Filter>>,
}

#[derive(Default)]
struct Effect {
    point_effect: bool,
    mins: [f32; 3],
    maxs: [f32; 3],
    emit_back: bool,
    tree: Option<tree::Definition>,
    generated_tree: Option<Tree>,
    no_draw: bool,
    contents: u32,
    filter: filter::Settings,
    sky: Sky,
    lm_res: u32,
    tess_size: u32,
    color: Option<[f64; 3]>,
    flags: i32,
    value: f32,
    flare: Option<Vec<u8>>,
    flare_scale: f32,
    flare_rgba: Option<[f32; 4]>,
    fixed: Option<[f64; 3]>,
    texture_rgb: bool,
    offset: f32,
    // SurfLStyle and RgbStyle LightStyle write the same slot in source order.
    style: u32,
    no_break: bool,
    image: Vec<u8>,
}

impl Effect {
    // ApplyEffectorToTextureInfo (0042f570 / 00430fe0) runs for both
    // brush sides and explicit patches, after the raw texture lookup.
    fn surface_fields(&self, flags: i32, value: i32) -> [i32; 2] {
        let flags = flags | self.flags;
        if flags & 1 != 0 || (self.flare.is_some() && (value != 0 || self.value == 0.)) {
            super::draw::texture_fields(flags | 1, value)
        } else {
            [flags | i32::from(self.value != 0.), self.value as i32]
        }
    }
}

pub(super) fn read(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(limit as u64 + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.len() > limit {
        return Err(format!("{} exceeds file limit", path.display()));
    }
    Ok(bytes)
}

fn archives(dir: &Path) -> Result<BTreeMap<Vec<u8>, std::path::PathBuf>, String> {
    let mut archives = BTreeMap::new();
    for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("stx"))
        {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if archives
            .insert(stem.as_bytes().to_ascii_lowercase(), path)
            .is_some()
        {
            return Err("ambiguous STX archive names".into());
        }
    }
    Ok(archives)
}

pub(super) fn alpha_map(
    dir: &Path,
    name: &[u8],
    budget: &mut usize,
) -> Result<([usize; 2], Vec<u8>), String> {
    let split = name
        .iter()
        .position(|&c| matches!(c, b'/' | b'\\'))
        .ok_or("expected archive/texture alphamap")?;
    let (stem, key) = (&name[..split], &name[split + 1..]);
    let paths = archives(dir)?;
    let path = paths.get(stem).ok_or("missing alphamap archive")?;
    let bytes = read(path, 128 * 1024 * 1024)?;
    let archive = ResourceArchive::parse(&bytes).map_err(|e| format!("alphamap STX: {e:?}"))?;
    let data = archive
        .read(key.split(|&c| c == b'.').next().unwrap(), 64 * 1024 * 1024)
        .map_err(|e| format!("alphamap: {e:?}"))?
        .filter(|d| d.len() >= 108)
        .ok_or("missing or invalid alphamap")?;
    let size = [32, 36].map(|i| word(&data, i) as usize);
    if size.iter().any(|&v| !(2..=65536).contains(&v)) {
        return Err("invalid alphamap dimensions (minimum 2x2)".into());
    }
    let pixels = filter::decode_pixels(&archive, &data, budget)?;
    // LoadAlphaMap (00436de0) reads consecutive bytes of LoadBakeTexture's
    // RGBA buffer, stopping after width * height bytes.
    Ok((size, pixels.as_flattened()[..pixels.len()].to_vec()))
}

// Keep names as byte slices, including legacy code pages. The original
// accepts single-quoted arguments and both kinds of block delimiters.
fn tokens(mut input: &[u8]) -> Vec<&[u8]> {
    let mut out: Vec<&[u8]> = Vec::new();
    while let Some(&c) = input.first() {
        if c.is_ascii_whitespace() {
            input = &input[1..];
            continue;
        }
        if c == b';' || input.starts_with(b"//") {
            input = &input[input
                .iter()
                .position(|&b| b == b'\n')
                .unwrap_or(input.len())..];
            continue;
        }
        if let Some(rest) = input.strip_prefix(b"/*") {
            let Some(i) = rest.windows(2).position(|w| w == b"*/") else {
                break;
            };
            input = &rest[i + 2..];
            continue;
        }
        if c == b'\'' {
            let quoted = input;
            input = &input[1..];
            let Some(i) = input.iter().position(|&b| b == b'\'') else {
                break;
            };
            // ReadEffectorDirective strips a quoted name before '='.
            // After '=' the quote itself reaches the SurfLight scanner.
            if matches!(
                out.as_slice(),
                [.., b"surflight" | b"surflstyle" | b"surfcolor", b"="]
            ) {
                out.push(&quoted[..i + 2]);
            } else {
                out.push(&input[..i]);
            }
            input = &input[i + 1..];
            continue;
        }
        let n = input
            .iter()
            .position(|b| b.is_ascii_whitespace() || b"(){}=';".contains(b))
            .unwrap_or(input.len())
            .max(1);
        out.push(&input[..n]);
        input = &input[n..];
    }
    out
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Sky {
    pub disabled: bool,
    pub direction: [f64; 3],
    pub sun: [f64; 3],
    pub diffuse: [f64; 3],
}

fn first_frame(pattern: &[u8]) -> Option<Vec<u8>> {
    let (prefix, range) = pattern.split_at(pattern.iter().position(|&b| b == b'#')?);
    let width = range.iter().take_while(|&&b| b == b'#').count();
    if width > 9 {
        return None;
    }
    // 00443720 / 0044d650 scan decimal digits, skip one separator
    // byte and scan the end frame. The separator need not be '_'.
    let digits = &range[width..];
    let (first, rest) = digits.split_at(digits.iter().take_while(|c| c.is_ascii_digit()).count());
    let (_, rest) = rest.split_first()?;
    let (last, suffix) = rest.split_at(rest.iter().take_while(|c| c.is_ascii_digit()).count());
    let number = |s: &[u8]| std::str::from_utf8(s).ok()?.parse::<u32>().ok();
    let n = number(first)?;
    if n > number(last)? || !prefix.contains(&b'/') {
        return None;
    }
    Some([prefix, format!("{n:0width$}").as_bytes(), suffix].concat())
}

#[cfg(test)]
fn parse_effect(script: &[u8], format: super::Format) -> Effect {
    parse_named_effect(
        b"test",
        &tokens(script),
        format,
        script,
        script,
        false,
        |_, _| {},
    )
    .unwrap()
}

// ParseEffectorInteger (00443fd0 / 0044dfb0) scans %i. Unlike INI
// integers, leading zeroes select octal and 0x selects hexadecimal.
fn effect_integer(text: &[u8]) -> i32 {
    scan_integer(text).unwrap_or_default()
}

fn scan_integer(text: &[u8]) -> Option<i32> {
    let text = text.trim_ascii_start();
    let (negative, digits) = match text {
        [sign @ (b'-' | b'+'), rest @ ..] => (*sign == b'-', rest),
        _ => (false, text),
    };
    if !digits.first().is_some_and(u8::is_ascii_digit) {
        return None;
    }
    let (base, digits) = match digits {
        [b'0', b'x' | b'X', rest @ ..] => (16, rest),
        [b'0', ..] => (8, digits),
        _ => (10, digits),
    };
    let mut result = 0i32;
    for &byte in digits {
        let Some(digit) = char::from(byte).to_digit(base) else {
            break;
        };
        result = result.wrapping_mul(base as i32).wrapping_add(digit as i32);
    }
    Some(if negative {
        result.wrapping_neg()
    } else {
        result
    })
}

// Consecutive %f conversions stop at the first unreadable character,
// including a suffix in the middle of a token.
fn effect_floats<'a>(args: &'a [&'a [u8]]) -> impl Iterator<Item = f32> + 'a {
    let mut input = args.iter().copied();
    let mut remaining = &[][..];
    std::iter::from_fn(move || {
        while remaining.trim_ascii().is_empty() {
            remaining = input.next()?;
        }
        let (prefix, rest) = crate::map::real_prefix(remaining)?;
        remaining = rest;
        prefix.parse::<f32>().ok().filter(|v| v.is_finite())
    })
    .fuse()
}

// ParseEffectorColorOrRgba (004453e0 / 0044efc0) is shared by
// ShineMap SurfColor and Flare RgbStyle 'Fixed'.
fn effect_rgb(args: &[&[u8]]) -> [f64; 3] {
    palette::named(args).unwrap_or_else(|| {
        let mut rgb = [1.; 3];
        for (channel, v) in rgb.iter_mut().zip(effect_floats(args)) {
            *channel = f64::from(v.clamp(0., 1.));
        }
        rgb
    })
}

fn parse_named_effect(
    name: &[u8],
    body: &[&[u8]],
    format: super::Format,
    script: &[u8],
    source: &[u8],
    legacy_map: bool,
    mut unknown: impl FnMut(&[u8], &[u8]),
) -> Result<Effect, String> {
    let mut effect = Effect::default();
    let mut wave = false;
    let mut surf_light = 0.;
    let mut section = &[][..];
    let mut depth = 0;
    let mut explicit = false;
    let mut active_layers = 0;
    let mut layer_map: Option<&[u8]> = None;
    let mut sequence_map = None;
    let mut pending_maps: Option<&[u8]> = None;
    let mut sequence = false;
    let mut next_directive = 0;
    let offset = |s: &[u8]| s.as_ptr().addr().checked_sub(script.as_ptr().addr());
    // ReadEffectorDirective returns the entire block, including whitespace.
    // Named colors and Cull compare that text; numeric scanners skip spaces.
    let block = |open: &[u8], args: &[&[u8]]| {
        let close = if open == b"(" { b")" } else { b"}" };
        let mut nesting = 1;
        let end = args.iter().find(|s| {
            if **s == open {
                nesting += 1;
            } else if **s == close {
                nesting -= 1;
            }
            nesting == 0
        })?;
        script.get(offset(open)? + 1..offset(end)?)
    };
    let quoted = |s: &[u8]| {
        offset(s)
            .and_then(|pos| pos.checked_sub(1))
            .and_then(|pos| script.get(pos))
            == Some(&b'\'')
    };
    let has_argument = |rest: &[&[u8]]| match rest {
        [b"(" | b"{" | b"=", ..] => true,
        [arg, ..] => quoted(arg),
        [] => false,
    };
    let missing = |label: &str| {
        format!(
            "missing {label} in Effector '{}'",
            String::from_utf8_lossy(name)
        )
    };
    for (i, &key) in body.iter().enumerate() {
        match key {
            b"(" | b"{" => {
                depth += 1;
                continue;
            }
            b")" | b"}" => {
                depth -= 1;
                if depth == 1 {
                    // ParseEffectorSequence commits the image only after
                    // reading the block. An aborted later sequence leaves
                    // the earlier layer texture in place.
                    if let Some(pattern) = pending_maps.take() {
                        if pattern.contains(&b'#') {
                            if let Some(frame) = first_frame(pattern) {
                                sequence_map = Some(frame);
                            }
                        } else {
                            sequence_map = pattern.contains(&b'/').then(|| pattern.to_vec());
                        }
                    }
                    sequence = false;
                    wave = false;
                } else if depth == 0 {
                    // 00442780 / 0044bf30 resolve the final Map at the
                    // end of the layer, overwriting any Sequence texture.
                    let sequence = sequence_map.take();
                    let image = match layer_map.take() {
                        None => sequence,
                        Some(b"$lightmap") => None,
                        Some(b"$whiteimage") => Some(b"t00/white".to_vec()),
                        Some(map) if map.contains(&b'/') => Some(map.to_vec()),
                        _ => None,
                    };
                    if let Some(image) = image {
                        if active_layers == 0 && !explicit {
                            effect.image = image;
                        }
                        active_layers += 1;
                    }
                }
                continue;
            }
            _ => (),
        }
        if depth == 0 {
            // 00443590 / 0044cea0 read the quoted section name and
            // value together with the keyword. A label such as 'Params'
            // must not change the dispatch of the following block.
            if i < next_directive {
                continue;
            }
            if lighting::section_keyword(b"effector", key, format) != Some(key) {
                unknown(b"effector", key);
                break;
            }
            next_directive = i + 1;
            if body.get(next_directive).is_some_and(|s| quoted(s)) {
                next_directive += 1;
            }
            if legacy_map
                && key == b"params"
                && !matches!(body.get(next_directive), Some(&b"(" | &b"{"))
            {
                return Err(missing("Params block"));
            }
            if body.get(next_directive) == Some(&b"=".as_slice()) {
                next_directive += 2;
            }
            section = b"";
            if key == b"clienteffect" {
                effect.point_effect = true;
                section = key;
                if format == super::Format::V51
                    && let Some(tree) = tree::Definition::parse(&body[i + 1..])
                {
                    effect.tree = Some(tree);
                }
            }
            if [b"shinemap".as_slice(), b"params", b"layer"].contains(&key) {
                section = key;
                if key == b"layer" && active_layers == 0 {
                    effect.filter.alpha = None;
                }
            } else if key == b"flare" {
                // 00440cf0 / 0044a490 mark the point effect before
                // checking the linked flare reference or RGB style.
                effect.point_effect = true;
                effect.flare_scale = 1.;
                section = key;
            }
            continue;
        }
        let in_sequence = depth == 2 && sequence;
        let in_wave = depth == 2 && wave;
        if (depth != 1 && !in_sequence && !in_wave) || i < next_directive {
            continue;
        }
        let rest = &body[i + 1..];
        if legacy_map && !has_argument(rest) {
            match (section, key) {
                (b"params", b"tesssize") => return Err(missing("TessSize value")),
                (b"shinemap", b"surflight") => return Err(missing("SurfLight value")),
                _ => (),
            }
        }
        if section == b"shinemap" {
            // ReadEffectorDirective returns zero on an unknown keyword.
            // Both lighting loops stop there, leaving other sections intact.
            let Some(keyword) = lighting::keyword(key, format) else {
                // Allow v50 editor markers without an image.
                effect.no_draw |= key == b"nodraw";
                unknown(section, key);
                section = b"";
                continue;
            };
            // A flag prefix still takes effect before a bad suffix.
            let flag = lighting::apply_flag(&mut effect, keyword);
            if keyword.len() < key.len() {
                unknown(section, &key[keyword.len()..]);
                section = b"";
                continue;
            }
            // '=' consumes one word. Quoted arguments are already a single
            // token; nested blocks are skipped by the depth check above.
            if rest.first() == Some(&b"=".as_slice()) {
                next_directive = i + 3;
            } else if !flag && !matches!(rest.first().copied(), Some(b"(" | b"{")) {
                next_directive = i + 2;
            }
            if flag {
                continue;
            }
        }
        if matches!(section, b"params" | b"layer" | b"flare") {
            let table = if in_wave {
                b"wave".as_slice()
            } else if in_sequence {
                b"sequence".as_slice()
            } else {
                section
            };
            let keyword = lighting::section_keyword(table, key, format).unwrap_or_default();
            if keyword == b"fogonly" {
                effect.flags |= 0x200410;
            }
            // v51 004429f0 checks both flags before allocating an
            // automatic style. Explicit RgbStyle LightStyle survives.
            if matches!(keyword, b"nobreakable" | b"nolstyle") {
                effect.no_break = true;
            }
            if keyword.is_empty() || keyword.len() != key.len() {
                unknown(table, &key[keyword.len()..]);
                if in_wave || (legacy_map && table == b"params") {
                    wave = false;
                    // The original unknown-token diagnostic needs a newline
                    // before the end of the nested block.
                    let tail = key
                        .as_ptr()
                        .addr()
                        .checked_sub(script.as_ptr().addr())
                        .and_then(|start| script.get(start..))
                        .unwrap_or_default();
                    if tail.iter().find(|&&c| matches!(c, b'\n' | b')' | b'}')) != Some(&b'\n') {
                        return Err(format!(
                            "invalid {} directive in Effector '{}': {}",
                            if in_wave { "Wave" } else { "Params" },
                            String::from_utf8_lossy(name),
                            String::from_utf8_lossy(key)
                        ));
                    }
                    if !in_wave {
                        section = b"";
                    }
                } else if in_sequence {
                    sequence = false;
                } else {
                    section = b"";
                }
                continue;
            }
            let argument = match rest {
                [b"=", b")" | b"}", ..] if legacy_map && key == b"tesssize" => {
                    next_directive = i + 2;
                    &[][..]
                }
                [b"=", arg, ..] if !matches!(*arg, b")" | b"}") => {
                    next_directive = i + 3;
                    *arg
                }
                [open @ (b"(" | b"{"), args @ ..] => block(open, args).unwrap_or_default(),
                // ReadEffectorDirective also consumes a single-quoted
                // name. tokens() returns the slice inside those quotes.
                [arg, ..] if quoted(arg) => {
                    next_directive = i + 2;
                    *arg
                }
                _ => &[][..],
            };
            if section == b"layer" {
                // 00440770 / 00449f10: Wave changes the generator mode,
                // but the waveform itself is evaluated only by the renderer.
                if in_wave {
                    if key != b"clamp" && argument.is_empty() {
                        return Err(format!(
                            "missing Wave {} value in Effector '{}'",
                            String::from_utf8_lossy(key),
                            String::from_utf8_lossy(name)
                        ));
                    }
                    continue;
                }
                if matches!(key, b"alphagen" | b"rgbgen") && argument == b"wave" {
                    if !matches!(rest, [b"wave", b"(" | b"{", ..]) {
                        return Err(format!(
                            "{} 'Wave' requires a block in Effector '{}'",
                            String::from_utf8_lossy(key),
                            String::from_utf8_lossy(name)
                        ));
                    }
                    wave = true;
                }
                if in_sequence && argument.is_empty() && key != b"loop" {
                    // 00442540 / 0044bcf0 abort this sequence on a
                    // missing Maps, Time or Random argument.
                    let label = match key {
                        b"maps" => "Maps",
                        b"time" => "Time",
                        _ => "Random",
                    };
                    eprintln!(
                        "ShineMap: missing {label} Sequence argument for layer {active_layers} in Effector '{}'",
                        String::from_utf8_lossy(name)
                    );
                    pending_maps = None;
                    sequence = false;
                } else if key == b"sequence" {
                    sequence = matches!(rest, [b"(" | b"{", ..] | [_, b"(" | b"{", ..]);
                } else if key == b"maps" {
                    pending_maps = Some(argument);
                } else if key == b"map" && !argument.is_empty() {
                    layer_map = Some(argument);
                } else if key == b"map" {
                    eprintln!(
                        "ShineMap: missing Map argument for layer {active_layers} in Effector '{}'",
                        String::from_utf8_lossy(name)
                    );
                }
                if active_layers == 0 && matches!(key, b"alphagen" | b"rgbgen") {
                    effect.filter.layer_gen(key, argument, rest);
                }
                continue;
            }
            if section == b"flare" {
                if argument.is_empty() {
                    lighting::missing_flare(key, name, format);
                    continue;
                }
                if key == b"flare" {
                    effect.flare = Some(argument.to_vec());
                }
                if key == b"offset" {
                    effect.offset = effect_floats(&[argument]).next().unwrap_or_default();
                }
                if key == b"colorscale" {
                    effect.flare_scale = effect_floats(&[argument])
                        .next()
                        .filter(|v| *v > 0.)
                        .unwrap_or(1.);
                }
                if key == b"rgbstyle" {
                    let params = match rest {
                        [_, b"(" | b"{", params @ ..] => params,
                        _ => &[],
                    };
                    effect.texture_rgb = argument == b"poly";
                    effect.flare_rgba = None;
                    effect.fixed = (argument == b"fixed").then(|| {
                        let rgb = effect_rgb(params);
                        let alpha = effect_floats(params).nth(3).unwrap_or(1.).clamp(0., 1.);
                        let [r, g, b] = rgb.map(|c| c as f32);
                        effect.flare_rgba = Some([r, g, b, alpha]);
                        let peak = rgb.into_iter().fold(f64::NEG_INFINITY, f64::max);
                        if peak == 0. {
                            [0.; 3]
                        } else {
                            rgb.map(|x| f64::from((x / peak) as f32))
                        }
                    });
                    if argument == b"lightstyle" {
                        effect.style = params.first().map_or(0, |v| effect_integer(v) as u32);
                    }
                }
                continue;
            }
            if key == b"tesssize" && (legacy_map || !argument.is_empty()) {
                // A failed %i scan still generated an alternate mesh in
                // Wine. Use a grid beyond the map bounds instead of the
                // uninitialized integer. Explicit zero disables the mesh.
                let fallback = if legacy_map { i32::MAX } else { 0 };
                effect.tess_size = scan_integer(argument).unwrap_or(fallback).max(0) as u32;
            } else if argument.is_empty() {
                if key == b"cull" {
                    effect.emit_back = false;
                }
                lighting::missing_param(key, name, format);
            } else if key == b"cull" {
                // 00441070 / 0044a820: invalid values preserve the last
                // mode, whereas an absent argument resets it to Front.
                if matches!(argument, b"none" | b"twosided" | b"disable") {
                    effect.emit_back = true;
                } else if argument.starts_with(b"back") || argument.starts_with(b"front") {
                    effect.emit_back = false;
                } else {
                    let raw = offset(argument)
                        .and_then(|i| source.get(i..i + argument.len()))
                        .unwrap_or(argument);
                    eprintln!(
                        "ShineMap: invalid Cull parm '{}' in Effector '{}'",
                        String::from_utf8_lossy(raw),
                        String::from_utf8_lossy(name)
                    );
                }
            } else if key == b"skybox" {
                effect.flags |= 4;
            }
            continue;
        }
        if section != b"shinemap" {
            continue;
        }
        // 00443230 / 0044c9e0 prefer a quoted name, then a single
        // assignment word or the full contents of a delimited block.
        let argument = match rest {
            [b"=", arg, ..] if !matches!(*arg, b")" | b"}") => Some(*arg),
            [b"=", ..] if legacy_map && key == b"surflight" => Some(b"".as_slice()),
            [open @ (b"(" | b"{"), args @ ..] => block(open, args),
            [arg, ..] if !matches!(*arg, b")" | b"}") => Some(*arg),
            _ => None,
        };
        let value = argument.unwrap_or_default();
        let args = argument.as_slice();
        let number = || {
            crate::map::real_prefix(value)?
                .0
                .parse::<f32>()
                .ok()
                .filter(|x| x.is_finite())
        };
        match key {
            b"lftype" => {
                effect.filter.mode = match value {
                    b"color" => 1,
                    b"alpha" => 2,
                    b"alphacolor" | b"coloralpha" => 3,
                    _ => {
                        // 00443230 / 0044c9e0 leave the previous mode intact.
                        eprintln!(
                            "ShineMap: unknown LFType {:?} in effector {:?}",
                            String::from_utf8_lossy(value),
                            String::from_utf8_lossy(name)
                        );
                        continue;
                    }
                }
            }
            // Modulate is the sole function and also the default.
            b"lffunc" if value != b"modulate" => {
                eprintln!(
                    "ShineMap: unknown LFFunc {:?} in effector {:?}",
                    String::from_utf8_lossy(value),
                    String::from_utf8_lossy(name)
                );
            }
            b"lfscale" => effect.filter.scale = number(),
            b"surflstyle" => {
                let style = effect_integer(value);
                // 00443230 stores the raw integer; 0044c9e0 limits only
                // this directive, not RgbStyle LightStyle (0044a490).
                effect.style = if format == super::Format::V51 && !(0..=127).contains(&style) {
                    0
                } else {
                    style as u32
                };
            }
            b"sunparms" => {
                // 00443444: missing trailing fields remain zero.
                let mut fields = [0f32; 6];
                for (field, v) in fields.iter_mut().zip(effect_floats(args)) {
                    *field = v;
                }
                let [r, g, b, intensity, az, el] = fields;
                let peak = r.max(g).max(b);
                if peak != 0. {
                    effect.sky.sun = [r, g, b].map(|x| f64::from(x / peak * intensity));
                }
                let angles = [az, el].map(|x| {
                    (f64::from(x) * f64::from(1f32 / 180.) * std::f64::consts::PI).sin_cos()
                });
                let [(sa, ca), (se, ce)] = angles;
                effect.sky.direction = [ca * ce, sa * ce, se].map(|x| f64::from(x as f32));
            }
            b"lmres" => effect.lm_res = effect_integer(value).max(0) as u32,
            b"surfcolor" => {
                // Black requests the texture color only for SurfColor.
                let rgb = match argument {
                    None => [f64::from(0.988235f32); 3],
                    Some(_) => effect_rgb(args),
                };
                effect.color = (rgb != [0.; 3]).then_some(rgb);
            }
            b"mins" | b"maxs" if format == super::Format::V51 => {
                // 0044dfd0 writes only the successfully scanned components.
                let coords = if key == b"mins" {
                    &mut effect.mins
                } else {
                    &mut effect.maxs
                };
                for (coord, v) in coords.iter_mut().zip(effect_floats(args)) {
                    *coord = v;
                }
            }
            b"surflight" => {
                // A failed scan of "= '55'" leaves pointer bits in the
                // original float. Use a deterministic tiny power to retain
                // its grid direction without adding visible energy.
                surf_light = number().unwrap_or_else(|| {
                    if value.starts_with(b"'") || argument == Some(b"") {
                        f32::EPSILON
                    } else {
                        0.
                    }
                });
                effect.value = surf_light;
            }
            b"maptexture" => {
                effect.image = value.to_vec();
                explicit = true;
            }
            _ => (),
        }
    }
    if let Some(rgb) = effect.color
        && rgb.iter().sum::<f64>() != 0.
    {
        effect.sky.diffuse = rgb.map(|c| f64::from(c as f32 * surf_light));
    }
    Ok(effect)
}

impl Materials {
    fn optional_marker(&self, name: &[u8]) -> bool {
        let effect = self.effects.get(name);
        effect.is_none_or(|e| e.filter.mode == 0 && e.image.is_empty())
            && (name == b"common/terrain" || effect.is_some_and(|e| e.no_draw))
    }

    pub(crate) fn tree(&self, texture: &[u8]) -> Option<&Tree> {
        self.effects
            .get(&texture_name(texture))?
            .generated_tree
            .as_ref()
    }

    pub(crate) fn texture_filter(&self, texture: &[u8]) -> Option<&std::sync::Arc<Filter>> {
        if self.filters.is_empty() {
            return None;
        }
        self.filters.get(&texture_name(texture))
    }
    fn scripts(
        &mut self,
        root: &Path,
        names: Option<&BTreeSet<Vec<u8>>>,
        format: super::Format,
        legacy_map: bool,
    ) -> Result<(), String> {
        let mut stack = vec![root.to_owned()];
        let mut visited = BTreeSet::new();
        let mut paths = Vec::new();
        while let Some(dir) = stack.pop() {
            // Asset overlays can link individual SES files or whole directories.
            // Visit each directory once, through its first Wine-ordered alias.
            let real = dir
                .canonicalize()
                .map_err(|e| format!("{}: {e}", dir.display()))?;
            if !visited.insert(real) {
                continue;
            }
            let first_child = stack.len();
            for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
                let entry = entry.map_err(|e| e.to_string())?;
                let kind = entry.file_type().map_err(|e| e.to_string())?;
                let path = entry.path();
                let kind = if kind.is_symlink() {
                    match fs::metadata(&path) {
                        Ok(metadata) => metadata.file_type(),
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                        Err(e) => return Err(format!("{}: {e}", path.display())),
                    }
                } else {
                    kind
                };
                if kind.is_dir() {
                    stack.push(path);
                } else if kind.is_file()
                    && path
                        .extension()
                        .is_some_and(|s| s.eq_ignore_ascii_case("ses"))
                {
                    paths.push(path);
                    if paths.len() > 128 {
                        return Err("more than 128 effector scripts".into());
                    }
                }
            }
            stack[first_child..].sort_by_cached_key(|p| {
                std::cmp::Reverse(script_component(p.file_name().unwrap()))
            });
        }
        // ScanEffectorDirectory (0043fe60 / 004495d0) recurses in
        // FindFirstFileA order. Wine compares uppercase components:
        // z precedes _, and ä precedes Ö. Keep ß distinct from SS.
        // Break ties at each directory before considering its children.
        paths.sort_by_cached_key(|path| {
            path.strip_prefix(root)
                .unwrap_or(path)
                .iter()
                .map(script_component)
                .collect::<Vec<_>>()
        });
        let mut definitions = BTreeSet::new();
        for path in paths {
            let source = read(&path, 2 * 1024 * 1024)?;
            let bytes = source.to_ascii_lowercase();
            let items = tokens(&bytes);
            for (i, w) in items.windows(3).enumerate() {
                if w[0] != b".effector" || !matches!(w[2], b"(" | b"{") {
                    continue;
                }
                definitions.insert(w[1].to_vec());
                if names.is_some_and(|names| !names.contains(w[1])) {
                    continue;
                }
                let body = &items[i + 3..];
                let mut depth = 1;
                let end = body
                    .iter()
                    .position(|&s| {
                        match s {
                            b"(" | b"{" => depth += 1,
                            b")" | b"}" => depth -= 1,
                            _ => (),
                        }
                        depth == 0
                    })
                    .ok_or_else(|| format!("{}: unterminated effector", path.display()))?;
                if let std::collections::btree_map::Entry::Vacant(entry) =
                    self.effects.entry(w[1].to_vec())
                {
                    // Token slices refer to the case-folded script at
                    // the same byte offsets as the original input.
                    let offset = |s: &[u8]| s.as_ptr().addr() - bytes.as_ptr().addr();
                    let name = match format {
                        super::Format::V50 => &source[offset(w[1])..][..w[1].len()],
                        super::Format::V51 => w[1],
                    };
                    let effect = parse_named_effect(
                        name,
                        &body[..end],
                        format,
                        &bytes,
                        &source,
                        legacy_map,
                        |section, token| {
                            let line = source[offset(token)..]
                                .split(|&b| matches!(b, b'\r' | b'\n'))
                                .next()
                                .unwrap();
                            eprintln!(
                                "ShineMap: {}: {}",
                                path.display(),
                                lighting::diagnostic(name, line, format, section)
                            );
                        },
                    )
                    .map_err(|error| format!("{}: {error}", path.display()))?;
                    entry.insert(effect);
                }
            }
        }
        // 00440cf0 / 0044a490 require an effector reference, even if a
        // texture by that name exists. Resolve forward and cross-file names.
        for effect in self.effects.values_mut() {
            if effect
                .flare
                .as_ref()
                .is_some_and(|target| !definitions.contains(target))
            {
                effect.flare = None;
            }
        }
        Ok(())
    }
    pub(crate) fn tess_grid(&self, name: &[u8], fog_grid: u32) -> u32 {
        let grid = self
            .effects
            .get(&name.to_ascii_lowercase())
            .map_or(0, |e| e.tess_size);
        // 0042a360: fog can introduce a grid or refine an effector grid.
        match (grid, fog_grid) {
            (0, n) | (n, 0) => n,
            (a, b) => a.min(b),
        }
    }
    pub(super) fn image_less_effector(&self, name: &[u8]) -> bool {
        self.effects
            .get(&name.to_ascii_lowercase())
            .is_some_and(|e| e.image.is_empty())
    }

    pub fn size(&self, name: &[u8]) -> [f64; 2] {
        self.sizes
            .get(&name.to_ascii_lowercase())
            .copied()
            .unwrap_or([64.; 2])
    }
    pub(super) fn load(
        dir: super::AssetPaths<'_>,
        entities: &[Entity<'_>],
        format: super::Format,
        follow_links: bool,
        legacy_bugs: bool,
    ) -> Result<Self, String> {
        let names: BTreeSet<_> = entities
            .iter()
            .flat_map(|e| {
                e.brushes
                    .iter()
                    .flatten()
                    .map(|f| f.material)
                    .chain(e.patches.iter().map(|p| p.material))
                    // SetTerrainTextures resolves this even when all source
                    // sides use ordinary materials. Its MapTexture supplies
                    // the remapped planar UV dimensions.
                    .chain(
                        (format == super::Format::V51 && super::collision::terrain_group(e))
                            .then_some(b"common/terrain".as_slice()),
                    )
                    .chain(
                        e.class_is(b"map_effect")
                            .then(|| super::mesh::field(e, b"clefname")),
                    )
            })
            .map(|s| s.to_ascii_lowercase())
            .collect();
        let images = (!legacy_bugs).then_some(&names);
        let mut result = Self::load_names(dir, &names, images, &names, format, follow_links, 0)?;
        if result.effects.values().any(|e| e.tree.is_some()) {
            result.generate_trees(entities)?;
        }
        Ok(result)
    }

    // 00449950 caches resolved effectors. Geometry requests them while
    // parsing the map; 0042ddf0 then visits map_effects in entity order.
    // Script filenames and the sorted texture lookup table do not set RNG order.
    fn generate_trees(&mut self, entities: &[Entity<'_>]) -> Result<(), String> {
        let mut rng = tree::Generator::default();
        let mut resolve = |name: &[u8]| -> Result<(), String> {
            if let Some(effect) = self.effects.get_mut(&name.to_ascii_lowercase())
                && let Some(definition) = effect.tree.take()
            {
                effect.generated_tree = Some(definition.generate(&mut rng)?);
            }
            Ok(())
        };
        for entity in entities {
            let mut patches = entity.patches.iter().enumerate().peekable();
            for (i, brush) in entity.brushes.iter().enumerate() {
                while let Some((_, patch)) = patches
                    .next_if(|(j, _)| entity.patch_brush_counts.get(*j).is_some_and(|&n| n <= i))
                {
                    resolve(patch.material)?;
                }
                for face in brush {
                    resolve(face.material)?;
                }
            }
            for (_, patch) in patches {
                resolve(patch.material)?;
            }
        }
        for entity in entities.iter().filter(|e| e.class_is(b"map_effect")) {
            resolve(super::mesh::field(entity, b"clefname"))?;
        }
        Ok(())
    }

    pub(crate) fn sky(&self, name: &[u8]) -> Sky {
        self.effects
            .get(&name.to_ascii_lowercase())
            .map(|e| e.sky)
            .unwrap_or_default()
    }

    pub(crate) fn lightmap_step(&self, texture: &[u8], default: Option<u32>) -> f64 {
        match self.effects.get(&texture_name(texture)).map(|e| e.lm_res) {
            None | Some(0) => f64::from(default.unwrap_or(16).max(1)),
            Some(step) => f64::from(step),
        }
    }

    pub(crate) fn emission_options(&self, texture: &[u8]) -> (i32, bool, f64) {
        let effect = self.effects.get(&texture_name(texture));
        // 004423e0 falls back to the untruncated material power.
        let value = super::word(texture, 36) as i32;
        let power = if value == 0 {
            effect.map_or(0., |e| f64::from(e.value))
        } else {
            f64::from(value)
        };
        (
            effect.map_or(0, |e| e.style as i32),
            effect.is_some_and(|e| e.emit_back),
            power,
        )
    }

    pub fn emission(&self, texture: &[u8]) -> [f64; 3] {
        let name = texture_name(texture);
        if let Some(effect) = self.effects.get(&name) {
            if let Some(color) = effect.color {
                return color;
            }
            if effect.flare.is_some() && !effect.texture_rgb {
                return effect.fixed.unwrap_or([1.; 3]);
            }
        }
        self.colors.get(&name).copied().unwrap_or([1.; 3])
    }

    pub(crate) fn flare(&self, texture: &[u8]) -> Option<([f64; 3], f32, u32, bool)> {
        let name = texture_name(texture);
        let e = self.effects.get(&name).filter(|e| e.flare.is_some())?;
        // 0042c1d8 keeps scale * alpha in the FPU until each channel
        // store. The final reciprocal also stays in the FPU (0042c235).
        let [r, g, b, a] = e.flare_rgba.unwrap_or([1.; 4]);
        let scale = f64::from(e.flare_scale) * f64::from(a);
        let rgb = [r, g, b].map(|c| (f64::from(c) * scale) as f32);
        let peak = rgb.into_iter().fold(0f32, f32::max);
        let color = if peak > 0. && peak.is_finite() {
            rgb.map(|c| f64::from(c / peak))
        } else {
            [0.; 3]
        };
        Some((
            color,
            if e.offset == 0. { 1. } else { e.offset },
            e.style,
            e.no_break,
        ))
    }

    // 00437e20 supplies the v50 default during LIGHT. A nonzero SES
    // SurfLight suppresses the default even when it truncates to zero.
    pub(crate) fn default_flare_power(&self, tex: &[u8]) -> bool {
        word(tex, 36) == 0
            && self
                .effects
                .get(&texture_name(tex))
                .is_some_and(|e| e.flare.is_some() && e.value == 0.)
    }

    pub(super) fn point_bounds(
        &self,
        name: &[u8],
        origin: [f32; 3],
        legacy: bool,
    ) -> Option<crate::bsp::Bounds> {
        let e = self.effects.get(&name.to_ascii_lowercase());
        if legacy && !e.is_some_and(|e| e.point_effect) {
            return None;
        }
        let offset = |v: [f32; 3]| std::array::from_fn(|i| f64::from(origin[i] + v[i]));
        Some(crate::bsp::Bounds {
            min: offset(e.map_or([0.; 3], |e| e.mins)),
            max: offset(e.map_or([0.; 3], |e| e.maxs)),
        })
    }

    pub(super) fn point_effect(&self, name: &[u8]) -> Result<[i32; 3], String> {
        let key = name.to_ascii_lowercase();
        if !self.effects.contains_key(&key) {
            return Err(format!(
                "map_effect: unknown clefname {} (check --textures and Effectors)",
                String::from_utf8_lossy(name)
            ));
        }
        // 00438340 registers the default texture, without applying the
        // effector's brush flags or synthesizing a flare light.
        Ok(self.defaults.get(&key).copied().unwrap_or_default())
    }

    // SMD skin names first become available after the world draw pass.
    // Resolve them as LIGHT does when reading an existing archive.
    pub(super) fn load_mesh_filters(
        &mut self,
        assets: super::AssetPaths<'_>,
        draw: &super::draw::Draw,
    ) -> Result<(), String> {
        let textures = draw.textures.as_chunks::<{ super::TEX_SIZE }>().0;
        let names: BTreeSet<_> = draw
            .surfaces
            .as_chunks::<136>()
            .0
            .iter()
            .filter(|s| word(*s, 8) == 3)
            .filter_map(|s| textures.get(word(s, 0) as usize))
            .map(|t| texture_name(t))
            .filter(|name| !self.effects.contains_key(name))
            .collect();
        if !names.is_empty() {
            let extra = Self::load_names(
                assets,
                &names,
                Some(&BTreeSet::new()),
                &names,
                draw.format,
                false,
                self.filter_bytes,
            )?;
            self.filter_bytes = extra.filter_bytes;
            self.effects.extend(extra.effects);
            self.filters.extend(extra.filters);
            self.colors.extend(extra.colors);
            self.sizes.extend(extra.sizes);
        }
        Ok(())
    }

    pub fn from_disk(
        dir: super::AssetPaths<'_>,
        textures: &[u8],
        surfaces: &[u8],
        format: super::Format,
    ) -> Result<Self, String> {
        let records = textures.as_chunks::<{ super::TEX_SIZE }>().0;
        // load_names adds filter images after resolving the SES definitions.
        let names = records.iter().map(|t| texture_name(t)).collect();
        // Keep sky metadata for hidden sides, but only visible surfaces
        // can use image data. mining.slv has an unused e1u1/ceil1_1 emitter
        // on a brush side whose STX is absent from the shipped data.
        let used = surfaces
            .as_chunks::<136>()
            .0
            .iter()
            .filter_map(|s| records.get(word(s, 0) as usize));
        let visible = used.clone().map(|t| texture_name(t)).collect();
        // v51 adds a material-colored point source to unsplit sky facets
        // even before LIGHT has written sky power into the texture record.
        let emitter_flags = if format == super::Format::V51 { 5 } else { 1 };
        let images = used
            .filter(|t| word(&t[..], 32) & emitter_flags != 0 || word(&t[..], 36) != 0)
            .map(|t| texture_name(t))
            .collect();
        Self::load_names(dir, &names, Some(&images), &visible, format, false, 0)
    }

    // Standalone LIGHT resolves type 4 effects in surface order at
    // 0043e160. All instances of a named tree share its geometry.
    pub(super) fn generate_disk_trees(
        &mut self,
        textures: &[u8],
        surfaces: &[u8],
    ) -> Result<(), String> {
        let records = textures.as_chunks::<{ super::TEX_SIZE }>().0;
        let mut rng = tree::Generator::default();
        for s in surfaces.as_chunks::<136>().0 {
            if word(s, 8) == 4
                && let Some(tex) = records.get(word(s, 0) as usize)
                && let Some(effect) = self.effects.get_mut(&texture_name(tex))
                && let Some(definition) = effect.tree.take()
            {
                effect.generated_tree = Some(definition.generate(&mut rng)?);
            }
        }
        Ok(())
    }

    fn load_names(
        assets: super::AssetPaths<'_>,
        names: &BTreeSet<Vec<u8>>,
        // None allows missing bare MAP projections in legacy mode.
        // Otherwise require the listed images and any explicit filters.
        images: Option<&BTreeSet<Vec<u8>>>,
        visible: &BTreeSet<Vec<u8>>,
        format: super::Format,
        follow_links: bool,
        filter_bytes: usize,
    ) -> Result<Self, String> {
        let mut result = Self::default();
        // Only legacy MAP compilation permits missing bare image projections.
        let legacy_map = images.is_none();
        if let Some(root) = assets.effectors {
            result.scripts(root, Some(names), format, legacy_map)?;
        } else if let Some(root) = assets
            .textures
            .and_then(Path::parent)
            .map(|p| p.join("Effectors"))
            .filter(|p| p.is_dir())
        {
            result.scripts(&root, Some(names), format, legacy_map)?;
        }
        let mut needed = BTreeMap::<_, Vec<_>>::new();
        let mut missing_archives = BTreeSet::new();
        let archives = assets
            .textures
            .map(archives)
            .transpose()?
            .unwrap_or_default();
        for name in visible {
            let filtered = result.effects.get(name).is_some_and(|e| e.filter.mode != 0);
            // A Tree client effect is a container for bark and foliage.
            // A slash in the effector name does not imply a matching STX.
            if !filtered
                && result
                    .effects
                    .get(name)
                    .is_some_and(|e| e.tree.is_some() && e.image.is_empty())
            {
                continue;
            }
            // An SES-only installation can still supply surface flags
            // and emission. Keep the usual 64x64 fallback without an
            // STX root, but never silently discard a requested filter.
            if !filtered && (assets.textures.is_none() || images.is_some_and(|s| !s.contains(name)))
            {
                continue;
            }
            let image = result
                .effects
                .get(name)
                .map(|e| &e.image)
                .filter(|s| !s.is_empty())
                .unwrap_or(name);
            if let Some(i) = image.iter().position(|&c| matches!(c, b'/' | b'\\')) {
                // Editor markers can also appear in isolated map packs
                // without the entire common.stx archive.
                if !archives.contains_key(&image[..i])
                    && (result.optional_marker(name) || (!filtered && image == b"t00/white"))
                {
                    continue;
                }
                // Both compilers continue with nonfinite UVs for a bare
                // MAP texture with no archive. Keep the 64x64 projection
                // used without --textures. SES and LIGHT still require
                // their image data, and corrupt archives are errors.
                if images.is_none()
                    && !result.effects.contains_key(name)
                    && !archives.contains_key(&image[..i])
                {
                    if missing_archives.insert(&image[..i]) {
                        eprintln!(
                            "ShineMap: missing {}.stx; using 64x64 for its MAP textures",
                            String::from_utf8_lossy(&image[..i])
                        );
                    }
                    continue;
                }
                let key = image[i + 1..].split(|&c| c == b'.').next().unwrap();
                needed.entry(image[..i].to_vec()).or_default().push((
                    name,
                    key.to_vec(),
                    image == name,
                    false,
                ));
            } else if filtered {
                result.filters.insert(name.clone(), Default::default());
            }
            // v50 CacheStxTextureMetadata uses the side's own name even
            // when the effector selects a different image for projection.
            if follow_links
                && image != name
                && let Some(i) = name.iter().position(|&c| matches!(c, b'/' | b'\\'))
                && archives.contains_key(&name[..i])
            {
                let key = name[i + 1..].split(|&c| c == b'.').next().unwrap();
                needed.entry(name[..i].to_vec()).or_default().push((
                    name,
                    key.to_vec(),
                    true,
                    true,
                ));
            }
        }
        const LIMIT: usize = 256 * 1024 * 1024;
        let mut budget = LIMIT - filter_bytes;
        for (stem, entries) in needed {
            let path = archives
                .get(&stem)
                .ok_or_else(|| format!("missing {}.stx", String::from_utf8_lossy(&stem)))?;
            let bytes = read(path, 128 * 1024 * 1024)?;
            let archive =
                ResourceArchive::parse(&bytes).map_err(|e| format!("{}: {e:?}", path.display()))?;
            for (name, key, direct, metadata_only) in entries {
                let data = archive
                    .read(&key, 64 * 1024 * 1024)
                    .map_err(|e| format!("STX: {e:?}"))?;
                if metadata_only {
                    if let Some(data) = data.filter(|b| b.len() >= 108) {
                        result.cache_link(name, &data)?;
                        result.defaults.insert(
                            name.clone(),
                            [0x58, 0x50, 0x5c].map(|i| word(&data, i) as i32),
                        );
                    }
                    continue;
                }
                // Retail common.stx lacks editor markers such as caulk and
                // trigger. Explicit image references and filters still need data.
                if data.is_none() && direct && result.optional_marker(name) {
                    continue;
                }
                if data.is_none() && images.is_none() && !result.effects.contains_key(name) {
                    eprintln!(
                        "ShineMap: missing texture {}; using 64x64",
                        String::from_utf8_lossy(name)
                    );
                    continue;
                }
                let data = data.filter(|b| b.len() >= 108).ok_or_else(|| {
                    format!(
                        "missing or invalid texture {}",
                        String::from_utf8_lossy(name)
                    )
                })?;
                let size = [word(&data, 32), word(&data, 36)];
                if size.iter().any(|&v| v == 0 || v > 65536) {
                    return Err("invalid STX dimensions".into());
                }
                // In both versions an image-less effector can inherit
                // side flags and links from its namesake STX. It keeps
                // the default projection and white emission, however.
                let no_image =
                    direct && result.effects.get(name).is_some_and(|e| e.image.is_empty());
                let size = if no_image { [64, 64] } else { size };
                result.sizes.insert(name.clone(), size.map(f64::from));
                // 00445730 and 00437e20: normalize STX average RGB by peak.
                let rgb = [0x60, 0x64, 0x68].map(|i| word(&data, i) as f32 * (1.0 / 255.0));
                if let Some(e) = result.effects.get(name).filter(|e| e.filter.mode != 0) {
                    let filter = Filter::load(e, &archive, &data, rgb, &mut budget)?;
                    result.filters.insert(name.clone(), filter.into());
                }
                let peak = rgb.into_iter().fold(0f32, f32::max);
                if peak > 0. && !no_image {
                    // Poly first normalizes all four texture channels,
                    // including the initial alpha of one.
                    if let Some(e) = result.effects.get_mut(name).filter(|e| e.texture_rgb) {
                        let a = peak.recip();
                        let [r, g, b] = rgb.map(|c| c * a);
                        e.flare_rgba = Some([r, g, b, a]);
                    }
                    result
                        .colors
                        .insert(name.clone(), rgb.map(|c| f64::from(c / peak)));
                }
                if direct {
                    if follow_links {
                        result.cache_link(name, &data)?;
                    }
                    result.defaults.insert(
                        name.clone(),
                        [0x58, 0x50, 0x5c].map(|i| word(&data, i) as i32),
                    );
                }
            }
        }
        if follow_links {
            result.load_links(&archives)?;
        }
        result.filter_bytes = LIMIT - budget;
        Ok(result)
    }

    pub(super) fn defaults_for(&self, face: &crate::map::Face<'_>) -> [i32; 3] {
        face.overrides
            .or_else(|| {
                self.defaults
                    .get(&face.material.to_ascii_lowercase())
                    .copied()
            })
            .unwrap_or_default()
    }

    pub(super) fn patch_flags(&self, material: &[u8], mask: i32) -> i32 {
        if mask == 0 {
            self.defaults
                .get(&material.to_ascii_lowercase())
                .map_or(0, |v| v[1])
        } else {
            mask
        }
    }

    pub fn apply(&self, entities: &mut [Entity<'_>], legacy: bool) {
        for entity in entities {
            for face in entity.brushes.iter_mut().flatten() {
                let name = face.material.to_ascii_lowercase();
                let mut fields = self.defaults_for(face);
                if let Some(effect) = self.effects.get(&name) {
                    // 00430fe0 applies the effector after source flags.
                    if effect.contents & 0x800 != 0 {
                        fields[0] &= !0x0800_0000;
                    }
                    fields[0] |= effect.contents as i32;
                    if effect.contents & 0x80000000 != 0 {
                        fields[0] &= !1;
                    }
                    [fields[1], fields[2]] = effect.surface_fields(fields[1], fields[2]);
                }
                face.overrides = Some(fields);
            }
            for patch in &mut entity.patches {
                let name = patch.material.to_ascii_lowercase();
                let flags = self.patch_flags(&name, patch.parameters[0] as i32);
                let value = patch.parameters[1] as i32;
                let fields = if let Some(effect) = self.effects.get(&name) {
                    effect.surface_fields(flags, value)
                } else if legacy {
                    super::draw::brush_fields(flags, flags, value)
                } else {
                    super::draw::texture_fields(flags, value)
                };
                patch.parameters[..2].copy_from_slice(&fields.map(f64::from));
            }
        }
    }
}

fn script_component(name: &std::ffi::OsStr) -> (std::ffi::OsString, std::ffi::OsString) {
    let key = match name.to_str() {
        Some(text) => text
            .chars()
            .map(|c| {
                let mut upper = c.to_uppercase();
                let first = upper.next().unwrap();
                if upper.next().is_none() { first } else { c }
            })
            .collect::<String>()
            .into(),
        None => name.to_ascii_uppercase(),
    };
    (key, name.to_owned())
}

/// Static editor previews use the same image selection and duplicate
/// definition order as BSP. Names are ASCII case folded like SES lookups.
pub fn effector_images(
    root: &Path,
    format: super::Format,
) -> Result<BTreeMap<Vec<u8>, Vec<u8>>, String> {
    let mut materials = Materials::default();
    materials.scripts(root, None, format, false)?;
    Ok(materials
        .effects
        .into_iter()
        .filter(|(_, effect)| !effect.image.is_empty())
        .map(|(name, effect)| (name, effect.image))
        .collect())
}

fn texture_name(record: &[u8]) -> Vec<u8> {
    record[40..super::TEX_SIZE]
        .split(|&b| b == 0)
        .next()
        .unwrap()
        .to_ascii_lowercase()
}

#[test]
fn flare_and_surface_styles_share_the_last_assignment() {
    use super::Format::{V50, V51};
    for (version, high) in [(V50, 128), (V51, 0)] {
        let surface = "shinemap ( surflstyle = 7 )";
        let flare = "flare ( flare = glow rgbstyle 'lightstyle' (9) )";
        let style = |s: &str| parse_effect(s.as_bytes(), version).style;
        assert_eq!(style(&format!("{surface} {flare}")), 9);
        assert_eq!(style(&format!("{flare} {surface}")), 7);
        assert_eq!(style("shinemap ( surflstyle = 128 )"), high);
        assert_eq!(style("flare ( rgbstyle 'lightstyle' (128) )"), 128);
    }
}

#[test]
fn flare_rgb_modes_use_shared_ses_color_and_integer_parsers() {
    for version in [super::Format::V50, super::Format::V51] {
        let parse = |s: &str| {
            let text = format!("flare ( flare = glow rgbstyle {s} )");
            parse_effect(text.as_bytes(), version)
        };
        assert_eq!(parse("'lightstyle' (010)").style, 8);
        assert_eq!(parse("'lightstyle' (0x0a)").style, 10);
        assert_eq!(parse("'lightstyle' (12abc)").style, 12);
        assert_eq!(parse("'fixed' (red)").fixed, Some([1., 0., 0.]));
        assert_eq!(parse("'fixed' (2 .5 .75 1)").fixed, Some([1., 0.5, 0.75]));
        assert_eq!(
            parse("'fixed' (.2 .3)").fixed,
            Some([0.2f32, 0.3, 1.].map(f64::from))
        );
        assert_eq!(parse("'fixed' (0 0 0 1)").fixed, Some([0.; 3]));
        assert_eq!(parse("'fixed' (.5 .2 1) rgbstyle = identity").fixed, None);
        assert_eq!(parse("'lightstyle' (7) rgbstyle = identity").style, 7);
    }
}

#[test]
fn numeric_surface_colors_and_partial_bounds() {
    for (input, expected) in [
        ("(.25)", Some([0.25, 1., 1.])),
        ("(.25 .5units 0)", Some([0.25, 0.5, 1.])),
        ("(2 .5 -1)", Some([1., 0.5, 0.])),
        ("(0 0 0)", None),
        ("= '.25 .5 1'", Some([1.; 3])),
        ("'.25 .5 1'", Some([0.25, 0.5, 1.])),
        (
            "(darkorchild)",
            Some([0.6f32, 0.196078, 0.8].map(f64::from)),
        ),
        ("(darkorchid)", Some([1.; 3])),
        ("(black)", None),
        ("(red )", Some([1.; 3])),
        ("( red)", Some([1.; 3])),
        ("( .25 .5 .75 )", Some([0.25, 0.5, 0.75])),
        ("= red*2", Some([2., 0., 0.])),
        ("(blue * .5)", Some([0., 0., 0.5])),
        ("'blue * .5'", Some([0., 0., 0.5])),
    ] {
        let text = format!("shinemap ( surfcolor {input} mins (1 2 3) mins (-4 5px 6) )");
        for version in [super::Format::V50, super::Format::V51] {
            let effect = parse_effect(text.as_bytes(), version);
            assert_eq!(effect.color, expected, "{input}");
            assert_eq!(
                effect.mins,
                if version == super::Format::V51 {
                    [-4., 5., 3.]
                } else {
                    [0.; 3]
                }
            );
        }
    }
}

#[test]
fn duplicate_scripts_follow_wine_directory_order() {
    let root = std::env::temp_dir().join(format!("shinemap-order-{}", std::process::id()));
    for (first, last) in [
        ("z", "_"),
        ("nested/a", "nested/["),
        ("ä", "Ö"),
        ("äa", "Äz"),
        ("é", "ß"),
        // Wine CP1251, CP1250 and CP932 respectively. Keep the same
        // selection when the host's ANSI code page cannot encode a name.
        ("ё", "е"),
        ("а/z", "б/a"),
        ("ł", "Ż"),
        ("あ", "ほ"),
        ("日", "雪"),
    ] {
        for (path, image) in [(last, "later"), (first, "first")] {
            let file = root.join(format!("{path}.ses"));
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(
                file,
                format!(".Effector 'Wall' ( Layer '0' ( Map = demo/{image} ) )"),
            )
            .unwrap();
        }
        for format in [super::Format::V50, super::Format::V51] {
            assert_eq!(
                effector_images(&root, format).unwrap()[b"wall".as_slice()],
                b"demo/first"
            );
        }
        fs::remove_dir_all(&root).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn linked_scripts_follow_overlay_order_without_revisiting_directories() {
    use std::os::unix::fs::symlink;
    let root = std::env::temp_dir().join(format!("shinemap-overlay-{}", std::process::id()));
    let scripts = root.join("Effectors");
    fs::create_dir_all(&scripts).unwrap();
    fs::create_dir(root.join("shared")).unwrap();
    fs::write(
        root.join("shared/a.ses"),
        ".Effector 'Wall' ( Layer '0' ( Map = demo/first ) )",
    )
    .unwrap();
    fs::write(
        scripts.join("b.ses"),
        ".Effector 'Wall' ( Layer '0' ( Map = demo/last ) )",
    )
    .unwrap();
    fs::write(
        root.join("panel"),
        ".Effector 'Panel' ( Layer '0' ( Map = demo/sign ) )",
    )
    .unwrap();
    symlink("../shared", scripts.join("z")).unwrap();
    symlink("../shared", scripts.join("a")).unwrap();
    symlink("../Effectors", root.join("shared/back")).unwrap();
    symlink("../panel", scripts.join("panel.ses")).unwrap();
    symlink("../missing", scripts.join("broken.ses")).unwrap();
    for format in [super::Format::V50, super::Format::V51] {
        let images = effector_images(&scripts, format).unwrap();
        assert_eq!(images[b"wall".as_slice()], b"demo/first");
        assert_eq!(images[b"panel".as_slice()], b"demo/sign");
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn sequence_frames_and_aborted_overrides() {
    for version in [super::Format::V50, super::Format::V51] {
        for separator in ["_", "-", "."] {
            let script = format!("layer ( sequence ( maps = anim/f##03{separator}12w ) )");
            assert_eq!(parse_effect(script.as_bytes(), version).image, b"anim/f03w");
        }
        for tail in ["time", "random", "maps"] {
            let script = format!(
                "layer ( sequence ( maps = anim/first ) sequence ( maps = anim/last {tail} ) )"
            );
            assert_eq!(
                parse_effect(script.as_bytes(), version).image,
                b"anim/first"
            );
        }
    }
}

#[test]
fn unknown_filter_directives_keep_previous_transmission() {
    let body =
        b"shinemap ( lftype = coloralpha lffunc = modulate lftype = invalid lffunc = invalid )";
    for version in [super::Format::V50, super::Format::V51] {
        assert_eq!(parse_effect(body, version).filter.mode, 3);
    }
}

#[test]
fn standalone_light_only_requires_images_for_referenced_emitters() {
    let root = std::env::temp_dir().join(format!("shinemap-hidden-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let dir = root.join("Textures");
    fs::create_dir(&dir).unwrap();
    let mut records = [0u8; 2 * super::TEX_SIZE];
    records[32] = 1;
    records[40..52].copy_from_slice(b"e1u1/ceil1_1");
    records[super::TEX_SIZE + 40..][..4].copy_from_slice(b"wall");
    let mut surface = [0u8; 136];
    assert!(
        matches!(Materials::from_disk(Some(dir.as_path()).into(),&records,&surface,super::Format::V50),Err(msg) if msg=="missing e1u1.stx")
    );
    surface[0] = 1;
    Materials::from_disk(
        Some(dir.as_path()).into(),
        &records,
        &surface,
        super::Format::V50,
    )
    .unwrap();
    fs::remove_dir_all(root).unwrap();
}
