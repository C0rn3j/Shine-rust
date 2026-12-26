// RegisterNamedEffectorColors (0044e000; v50 00444020). Preserve the
// original float constants, spelling and aliases, including DarkOrchild.
pub(super) fn named(args: &[&[u8]]) -> Option<[f64; 3]> {
    let first = *args.first()?;
    // 0044efc0 tests the very first character before palette lookup.
    // Leading whitespace sends the whole argument to the numeric scanner.
    if !first.first()?.is_ascii_alphabetic() {
        return None;
    }
    let mut parts = first.splitn(2, |&b| b == b'*');
    let name = parts.next()?;
    let factor = parts.next();
    // Only the multiplier syntax terminates the name at a space.
    let name = if factor.is_some() {
        name.split(|&b| b == b' ').next()?
    } else {
        name
    };
    let rgb: [f32; 3] = match name {
        b"aquamarine" => [0.439216, 0.858824, 0.576471],
        b"black" => [0.; 3],
        b"blue" => [0., 0., 1.],
        b"blueviolet" => [0.623529, 0.372549, 0.623529],
        b"brown" => [0.647059, 0.164706, 0.164706],
        b"cadetblue" => [0.372549, 0.623529, 0.623529],
        b"coral" => [1., 0.498039, 0.],
        b"cornflowerblue" => [0.258824, 0.258824, 0.435294],
        b"cyan" => [0., 1., 1.],
        b"darkgreen" => [0.184314, 0.309804, 0.184314],
        b"darkolivegreen" => [0.309804, 0.309804, 0.184314],
        b"darkorchild" => [0.6, 0.196078, 0.8],
        b"darkslateblue" => [0.419608, 0.137255, 0.556863],
        b"darkslategray" | b"darkslategrey" => [0.184314, 0.309804, 0.309804],
        b"darkturquoise" => [0.439216, 0.576471, 0.858824],
        b"darkwood" => [0.05, 0.01, 0.005],
        b"dimgray" | b"dimgrey" => [0.329412; 3],
        b"firebrick" => [0.9, 0.4, 0.3],
        b"forestgreen" => [0.137255, 0.556863, 0.137255],
        b"gold" => [0.8, 0.498039, 0.196078],
        b"goldenrod" => [0.858824, 0.858824, 0.439216],
        b"gray" | b"grey" => [0.752941; 3],
        b"green" => [0., 1., 0.],
        b"greenyellow" => [0.576471, 0.858824, 0.439216],
        b"indianred" => [0.309804, 0.184314, 0.184314],
        b"khaki" => [0.623529, 0.623529, 0.372549],
        b"lightblue" => [0.74902, 0.847059, 0.847059],
        b"lightgray" | b"lightgrey" => [0.658824; 3],
        b"lightsteelblue" => [0.560784, 0.560784, 0.737255],
        b"lightwood" => [0.6, 0.24, 0.1],
        b"limegreen" => [0.196078, 0.8, 0.196078],
        b"magenta" => [1., 0., 1.],
        b"maroon" => [0.556863, 0.137255, 0.419608],
        b"medianwood" => [0.3, 0.12, 0.03],
        b"mediumaquamarine" => [0.196078, 0.8, 0.6],
        b"mediumblue" => [0.196078, 0.196078, 0.8],
        b"mediumforestgreen" => [0.419608, 0.556863, 0.137255],
        b"mediumgoldenrod" => [0.917647, 0.917647, 0.678431],
        b"mediumorchid" => [0.576471, 0.439216, 0.858824],
        b"mediumseagreen" => [0.258824, 0.435294, 0.258824],
        b"mediumslateblue" => [0.498039, 0., 1.],
        b"mediumspringgreen" => [0.498039, 1., 0.],
        b"mediumturquoise" => [0.439216, 0.858824, 0.858824],
        b"mediumvioletred" => [0.858824, 0.439216, 0.576471],
        b"midnightblue" => [0.184314, 0.184314, 0.309804],
        b"navy" | b"navyblue" => [0.137255, 0.137255, 0.556863],
        b"orange" => [0.8, 0.196078, 0.196078],
        b"orangered" => [0., 0., 0.498039],
        b"orchid" => [0.858824, 0.439216, 0.858824],
        b"palegreen" => [0.560784, 0.737255, 0.560784],
        b"pink" => [0.737255, 0.560784, 0.560784],
        b"plum" => [0.917647, 0.678431, 0.917647],
        b"red" => [1., 0., 0.],
        b"salmon" => [0.435294, 0.258824, 0.258824],
        b"seagreen" => [0.137255, 0.556863, 0.419608],
        b"sienna" => [0.556863, 0.419608, 0.137255],
        b"skyblue" => [0.196078, 0.6, 0.8],
        b"slateblue" => [0., 0.498039, 1.],
        b"springgreen" => [0., 1., 0.498039],
        b"steelblue" => [0.137255, 0.419608, 0.556863],
        b"tan" => [0.858824, 0.576471, 0.439216],
        b"thistle" => [0.847059, 0.74902, 0.847059],
        b"turquoise" => [0.678431, 0.917647, 0.917647],
        b"violet" => [0.309804, 0.184314, 0.309804],
        b"violetred" => [0.8, 0.196078, 0.6],
        b"wheat" => [0.847059, 0.847059, 0.74902],
        b"white" => [0.988235; 3],
        b"yellow" => [1., 1., 0.],
        b"yellowgreen" => [0.6, 0.8, 0.196078],
        _ => return None,
    };
    // 0044efc0 returns named colors before the numeric clamping pass.
    let multiplier = match (factor, args.get(1)) {
        (Some(b""), next) => next.copied(),
        (Some(s), _) => Some(s),
        (None, Some(&b"*")) => args.get(2).copied(),
        (None, Some(s)) => s.strip_prefix(b"*"),
        _ => None,
    };
    let scale = multiplier
        .and_then(|s| super::effect_floats(&[s]).next())
        .unwrap_or(1.);
    Some(rgb.map(|v| f64::from(v * scale)))
}
