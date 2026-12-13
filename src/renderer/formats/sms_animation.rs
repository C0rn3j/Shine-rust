//! Bounded parser for simple action-only SMS animation files shipped with models.
//! Other SMS constructs are deliberately rejected.
use super::sma::{Action, BoneTrack, KeyFrame};

/// Extract a single simple FileAnim basename from a model's text descriptor.
pub fn animation_basename(text: &str) -> Option<&str> {
    descriptor_basename(text, "FileAnim")
}

/// Extract a bounded sibling alias-script name without permitting paths.
pub fn alias_basename(text: &str) -> Option<&str> {
    descriptor_basename(text, "FileAlias")
}

fn descriptor_basename<'a>(text: &'a str, wanted: &str) -> Option<&'a str> {
    if text.len() > 4096 || !text.is_ascii() { return None; }
    let mut found = None;
    for line in text.lines() {
        let line = line.split(';').next()?.trim();
        let Some((key, value)) = line.split_once('=') else { continue; };
        if !key.trim().eq_ignore_ascii_case(wanted) { continue; }
        let value = value.trim();
        if value.is_empty() || value.len() > 64
            || !value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') || found.is_some() {
            return None;
        }
        found = Some(value);
    }
    found
}

/// Read the simple `Alias 'name' = bone` declarations used in shipped player
/// SMS files. Group declarations are deliberately not interpreted.
pub fn parse_named_bone_aliases(text: &str) -> Result<Vec<(Vec<u8>, Vec<u8>)>, &'static str> {
    if text.len() > 8 * 1024 * 1024 || !text.is_ascii() { return Err("invalid alias SMS size or encoding"); }
    let mut aliases: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for line in text.lines() {
        let line = line.split(';').next().unwrap_or("").trim();
        let Some((head, bone)) = line.split_once('=') else { continue; };
        let head = head.trim();
        let Some((keyword, quoted)) = head.split_once(char::is_whitespace) else { continue; };
        if !keyword.eq_ignore_ascii_case("Alias") { continue; }
        let quoted = quoted.trim();
        let name = quoted.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')).ok_or("invalid alias name")?;
        let bone = bone.trim();
        if name.is_empty() || name.len() > 63 || bone.is_empty() || bone.len() > 63
            || !name.bytes().chain(bone.bytes()).all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || aliases.len() >= 128 || aliases.iter().any(|(old, _)| old.eq_ignore_ascii_case(name.as_bytes()))
        { return Err("invalid or duplicate bone alias"); }
        aliases.push((name.as_bytes().to_vec(), bone.as_bytes().to_vec()));
    }
    Ok(aliases)
}

/// Resolve an alias to an unambiguous model bone using the loader's base-name
/// convention. Unknown or ambiguous names must not manufacture a bone index.
pub fn resolve_bone_alias(aliases: &[(Vec<u8>, Vec<u8>)], bones: &[Vec<u8>], name: &[u8]) -> Option<usize> {
    let target = &aliases.iter().find(|(alias, _)| alias.eq_ignore_ascii_case(name))?.1;
    let mut matches = bones.iter().enumerate().filter(|(_, bone)| {
        let end = bone.iter().position(|&b| b == b'+' || b == b'-').unwrap_or(bone.len());
        bone[..end].eq_ignore_ascii_case(target)
    });
    let index = matches.next()?.0;
    if matches.next().is_some() { None } else { Some(index) }
}

/// Bind the simple multiline Group/Bone declarations from player FileAlias
/// scripts. The last group containing a bone wins, as in model finalization.
/// Eleven groups fit the entity's group-selection bytes at +0x8c..+0x96.
pub fn parse_bone_groups(text: &str, bones: &[Vec<u8>]) -> Result<(usize, Vec<Option<usize>>), &'static str> {
    if text.len() > 8 * 1024 * 1024 || !text.is_ascii() { return Err("invalid alias SMS size or encoding"); }
    let mut groups = 0usize;
    let mut waiting = false;
    let mut inside = false;
    let mut mapping = vec![None; bones.len()];
    for line in text.lines() {
        let line = line.split(';').next().unwrap_or("").trim();
        if line.eq_ignore_ascii_case("Group") {
            if waiting || inside || groups == 11 { return Err("unsupported bone groups"); }
            waiting = true;
        } else if line == "{" && waiting {
            waiting = false;
            inside = true;
            groups += 1;
        } else if line == "}" && inside {
            inside = false;
        } else if inside {
            if let Some((key, value)) = line.split_once('=') {
                if key.trim().eq_ignore_ascii_case("Bone") {
                    let name = value.trim().as_bytes();
                    if name.is_empty() || name.len() > 63
                        || !name.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_') {
                        return Err("invalid group bone");
                    }
                    let mut matches = bones.iter().enumerate().filter(|(_, bone)| {
                        let end = bone.iter().position(|&b| b == b'+' || b == b'-').unwrap_or(bone.len());
                        bone[..end].eq_ignore_ascii_case(name)
                    });
                    let index = matches.next().ok_or("group bone not found")?.0;
                    if matches.next().is_some() { return Err("ambiguous group bone"); }
                    mapping[index] = Some(groups - 1);
                }
            }
        } else if waiting && !line.is_empty() {
            return Err("invalid group opening");
        }
    }
    if waiting || inside { return Err("unterminated group"); }
    Ok((groups, mapping))
}

/// Restrict the weapon fallback to a descriptor naming its own sibling SMS.
pub fn uses_sibling_animation(text: &str, model_stem: &str) -> bool {
    animation_basename(text).is_some_and(|name| name.eq_ignore_ascii_case(model_stem))
}

#[cfg(test)]
#[test]
fn weapon_sibling_animation_requires_matching_safe_basename() {
    assert!(uses_sibling_animation("FileAnim = Elektra", "elektra"));
    assert!(!uses_sibling_animation("FileAnim = Other", "elektra"));
    assert!(!uses_sibling_animation("FileAnim = ../elektra", "elektra"));
    assert!(!uses_sibling_animation("FileAnim = elektra\nFileAnim = elektra", "elektra"));
}

struct Tokens<'a> {
    text: &'a str,
    pos: usize,
}

impl<'a> Tokens<'a> {
    fn next(&mut self) -> Option<&'a str> {
        let b = self.text.as_bytes();
        loop {
            while self.pos < b.len() && b[self.pos].is_ascii_whitespace() { self.pos += 1; }
            if self.pos < b.len() && b[self.pos] == b';' {
                while self.pos < b.len() && b[self.pos] != b'\n' { self.pos += 1; }
            } else { break; }
        }
        if self.pos == b.len() { return None; }
        let start = self.pos;
        if b[start] == b'(' || b[start] == b')' {
            self.pos += 1;
            return Some(&self.text[start..self.pos]);
        }
        if b[start] == b'\'' {
            self.pos += 1;
            let begin = self.pos;
            while self.pos < b.len() && b[self.pos] != b'\'' { self.pos += 1; }
            if self.pos == b.len() { return None; }
            let result = &self.text[begin..self.pos];
            self.pos += 1;
            return Some(result);
        }
        while self.pos < b.len() && !b[self.pos].is_ascii_whitespace()
            && !matches!(b[self.pos], b'(' | b')' | b';' | b'\'') { self.pos += 1; }
        Some(&self.text[start..self.pos])
    }

    fn expect(&mut self, expected: &str) -> Result<(), &'static str> {
        if self.next().is_some_and(|s| s.eq_ignore_ascii_case(expected)) { Ok(()) }
        else { Err("unexpected SMS token") }
    }
    fn name(&mut self) -> Result<Vec<u8>, &'static str> {
        let s = self.next().ok_or("missing SMS name")?;
        if s.is_empty() || s.len() > 63 || !s.is_ascii() { return Err("invalid SMS name"); }
        Ok(s.as_bytes().to_vec())
    }
    fn number(&mut self) -> Result<f32, &'static str> {
        let value: f32 = self.next().ok_or("missing SMS number")?.parse().map_err(|_| "invalid SMS number")?;
        if value.is_finite() { Ok(value) } else { Err("nonfinite SMS number") }
    }
    fn vector(&mut self) -> Result<[f32; 3], &'static str> {
        self.expect("(")?;
        let value = [self.number()?, self.number()?, self.number()?];
        self.expect(")")?;
        Ok(value)
    }
}

/// Parse the shipped action-only dialect, with conservative resource bounds.
/// Missing rotation or translation inherits the previous key in the same bone
/// track, as in ParseSmdBoneKeyFrame and ParseSmdActionBoneTrack.
pub fn parse_player_actions(text: &str) -> Result<Vec<Action>, &'static str> {
    if text.len() > 8 * 1024 * 1024 || !text.is_ascii() { return Err("invalid SMS size or encoding"); }
    let mut t = Tokens { text, pos: 0 };
    t.expect(".StartScript")?;
    t.expect("Version")?;
    t.expect("(")?;
    t.expect("1.00")?;
    t.expect(")")?;
    let mut actions = Vec::new();
    let mut total_keys = 0usize;
    loop {
        let token = t.next().ok_or("missing SMS end")?;
        if token.eq_ignore_ascii_case(".EndScript") { break; }
        if !token.eq_ignore_ascii_case(".Action") || actions.len() >= 256 { return Err("unsupported SMS action"); }
        let name = t.name()?;
        t.expect("(")?;
        t.expect("Input")?;
        t.expect("(")?;
        t.expect("Var")?;
        t.expect("FrameTime")?;
        t.expect("(")?;
        let frame_time = t.number()?;
        if frame_time <= 0.0 { return Err("invalid SMS frame time"); }
        t.expect("V0")?;
        t.expect(")")?;
        t.expect(")")?;
        let mut tracks = Vec::new();
        loop {
            let token = t.next().ok_or("unterminated SMS action")?;
            if token == ")" { break; }
            if !token.eq_ignore_ascii_case("Bone") || tracks.len() >= 128 { return Err("unsupported SMS bone"); }
            let bone_name = t.name()?;
            t.expect("(")?;
            let mut keys = Vec::new();
            let mut last_rotation = [0.; 3];
            let mut last_translation = [0.; 3];
            loop {
                let token = t.next().ok_or("unterminated SMS bone")?;
                if token == ")" { break; }
                if !token.eq_ignore_ascii_case("Keyframe") { return Err("unsupported SMS key"); }
                let frame: u16 = t.next().ok_or("missing SMS frame")?.parse().map_err(|_| "invalid SMS frame")?;
                t.expect("(")?;
                let mut rotation = None;
                let mut translation = None;
                loop {
                    let token = t.next().ok_or("unterminated SMS key")?;
                    if token == ")" { break; }
                    if token.eq_ignore_ascii_case("Rot") && rotation.is_none() {
                        rotation = Some(t.vector()?);
                    } else if token.eq_ignore_ascii_case("Trans") && translation.is_none() {
                        translation = Some(t.vector()?);
                    } else { return Err("unsupported SMS key component"); }
                }
                total_keys += 1;
                if total_keys > 200_000 { return Err("SMS key limit exceeded"); }
                if let Some(value) = rotation { last_rotation = value; }
                if let Some(value) = translation { last_translation = value; }
                keys.push(KeyFrame { frame, flags: 0, rotation: last_rotation, translation: last_translation });
            }
            tracks.push(BoneTrack { bone_name, keys });
        }
        actions.push(Action { name, track_count: tracks.len(), frame_time: Some(frame_time), tracks });
    }
    if t.next().is_some() { return Err("trailing SMS tokens"); }
    Ok(actions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_ron_groups_bind_waist_and_hips_when_available() {
        let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return; };
        let directory = std::path::Path::new(&data).join("models/players");
        let model = super::super::smd::SmdModelData::parse(&std::fs::read(directory.join("ron.smd")).unwrap()).unwrap();
        let bones = model.skeleton.unwrap().bone_names;
        let text = std::fs::read_to_string(directory.join("RonAlias.sms")).unwrap();
        let (count, mapping) = parse_bone_groups(&text, &bones).unwrap();
        let index = |name: &[u8]| bones.iter().position(|b| b.eq_ignore_ascii_case(name)).unwrap();
        assert_eq!(count, 7);
        assert_eq!(mapping[index(b"Waist")], Some(3));
        assert_eq!(mapping[index(b"R_hip")], Some(0));
        assert_eq!(mapping[index(b"L_hip")], Some(1));
    }

    #[test]
    fn shipped_player_group_files_bind_when_available() {
        let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return; };
        let dir = std::path::Path::new(&data).join("models/players");
        let files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
        for stem in ["ron", "kc_301f", "baster", "cat", "lr300", "paul", "rd_600m", "rock_ray", "soldier", "fatMan"] {
            let find = |name: &str| files.iter().find(|p| p.file_name().unwrap().to_string_lossy().eq_ignore_ascii_case(name)).unwrap();
            let descriptor = std::fs::read_to_string(find(&format!("{stem}.txt"))).unwrap();
            let alias = alias_basename(&descriptor).unwrap();
            let text = std::fs::read_to_string(find(&format!("{alias}.sms"))).unwrap();
            let model = super::super::smd::SmdModelData::parse(&std::fs::read(find(&format!("{stem}.smd"))).unwrap()).unwrap();
            let skeleton = model.skeleton.unwrap();
            let (count, mapping) = parse_bone_groups(&text, &skeleton.bone_names)
                .unwrap_or_else(|e| panic!("{stem}: {e}"));
            assert!(count > 0 && count <= 11, "{stem}");
            let waist = resolve_bone_alias(&parse_named_bone_aliases(&text).unwrap(), &skeleton.bone_names, b"Waist").unwrap();
            assert!(mapping[waist].is_some(), "{stem}");
        }
    }

    #[test]
    fn bone_group_parser_bounds_and_last_group_wins() {
        let bones = vec![b"root".to_vec(), b"Arm+mesh".to_vec()];
        let text = "Group\n{\nBone = Arm\n}\nGroup\n{\nBone = Arm\n}\n";
        assert_eq!(parse_bone_groups(text, &bones).unwrap(), (2, vec![None, Some(1)]));
        assert!(parse_bone_groups("Group\n{\nBone = missing\n}", &bones).is_err());
        assert!(parse_bone_groups("Group\n{\n", &bones).is_err());
        assert!(parse_bone_groups(&"Group\n{\n}\n".repeat(12), &bones).is_err());
    }

    #[test]
    fn named_bone_aliases_are_bounded_and_resolve_unambiguously() {
        let aliases = parse_named_bone_aliases("Aliases (\nAlias 'Weapon' = R_wrist\nGroup\n{\nAlias = RHand\n}\n)").unwrap();
        let bones = vec![b"root".to_vec(), b"r_WRIST+mesh".to_vec()];
        assert_eq!(resolve_bone_alias(&aliases, &bones, b"weapon"), Some(1));
        assert_eq!(resolve_bone_alias(&aliases, &bones, b"missing"), None);
        assert_eq!(resolve_bone_alias(&aliases, &[bones[1].clone(), bones[1].clone()], b"Weapon"), None);
        assert!(parse_named_bone_aliases("Alias 'Weapon' = R_wrist\nAlias 'weapon' = Other").is_err());
        assert_eq!(alias_basename("FileAlias = RonAlias"), Some("RonAlias"));
        assert_eq!(alias_basename("FileAlias = ../bad"), None);
    }

    #[test]
    fn shipped_ron_weapon_alias_resolves_when_assets_are_available() {
        let Ok(data) = std::env::var("SHINE_TEST_DATA_DIRECTORY") else { return; };
        let directory = std::path::Path::new(&data).join("models/players");
        let descriptor = std::fs::read_to_string(directory.join("ron.txt")).unwrap();
        let alias_file = directory.join(format!("{}.sms", alias_basename(&descriptor).unwrap()));
        let aliases = parse_named_bone_aliases(&std::fs::read_to_string(alias_file).unwrap()).unwrap();
        let model = super::super::smd::SmdModelData::parse(&std::fs::read(directory.join("ron.smd")).unwrap()).unwrap();
        let bones = &model.skeleton.unwrap().bone_names;
        let index = resolve_bone_alias(&aliases, bones, b"Weapon").unwrap();
        assert!(index > 0 && index < bones.len());
        assert!(bones[index].split(|b| *b == b'+' || *b == b'-').next().unwrap().eq_ignore_ascii_case(b"R_wrist"));
    }

    #[test]
    fn rejects_bad_or_unsupported_script() {
        assert!(parse_player_actions(".StartScript Version (1.00) .Action 'x' ( Input ( Var 'FrameTime' (NaN V0))) .EndScript").is_err());
        assert!(parse_player_actions(".StartScript Version (1.00) Aliases () .EndScript").is_err());
        assert_eq!(animation_basename("FileAnim = PlayerAnim\nFileAlias = Other"), Some("PlayerAnim"));
        assert_eq!(animation_basename("FileAnim = ../bad"), None);
        assert_eq!(animation_basename("FileAnim=x\nFileAnim=y"), None);
    }

    #[test]
    fn omitted_key_components_inherit_within_bone() {
        let text = ".StartScript Version (1.00) .Action 'a' ( Input (Var 'FrameTime' (0.1 V0)) \
            Bone 'b' (Keyframe '0' (Trans (1 2 3) Rot (4 5 6)) Keyframe '1' (Rot (7 8 9)))) .EndScript";
        let parsed = parse_player_actions(text).unwrap();
        assert_eq!(parsed[0].tracks[0].keys[1].translation, [1., 2., 3.]);
    }

    #[test]
    fn shared_player_script_when_available() {
        let path = std::path::Path::new("../NMG/HTT/Data/models/players/PlayerAnim.sms");
        if !path.exists() { return; }
        let actions = parse_player_actions(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(actions.len(), 57);
        assert_eq!(actions[0].name, b"staying_legs");
        assert_eq!(actions[0].tracks.len(), 33);
        assert_eq!(actions[0].tracks[0].keys[0].translation, [-0.399525, -1.385538, -2.740678]);
        let compiled_path = path.with_file_name("lr300.sma");
        if compiled_path.exists() {
            let compiled = super::super::sma::parse_actions(&std::fs::read(compiled_path).unwrap()).unwrap();
            assert_eq!(actions.len(), compiled.len());
            assert!(actions.iter().zip(&compiled).all(|(a, b)| a.name == b.name));
            assert_eq!(actions[0], compiled[0]);
        }
    }

    #[test]
    fn shared_script_samples_kc_player_when_available() {
        let root = std::path::Path::new("../NMG/HTT/Data/models/players");
        let path = root.join("kc_301f.smd");
        if !path.exists() || !root.join("PlayerAnim.sms").exists() { return; }
        let descriptor = std::fs::read_to_string(root.join("kc_301f.txt")).unwrap();
        assert_eq!(animation_basename(&descriptor), Some("PlayerAnim"));
        let model = super::super::smd::SmdModelData::parse(&std::fs::read(path).unwrap()).unwrap();
        let actions = parse_player_actions(&std::fs::read_to_string(root.join("PlayerAnim.sms")).unwrap()).unwrap();
        let action = actions.iter().find(|a| a.name == b"walking_legs").unwrap();
        let skeleton = model.skeleton.as_ref().unwrap();
        let first = skeleton.animated_rigid_vertices(&model.vertices, action, 0, 1, 0.).unwrap();
        let later = skeleton.animated_rigid_vertices(&model.vertices, action, 10, 11, 0.5).unwrap();
        let world = skeleton.animated_world_rigid_vertices(&model.vertices, action, 10, 11, 0.5).unwrap();
        assert_ne!(first, later);
        assert!(first.iter().chain(&later).flatten().all(|v| v.is_finite()));
        let mapping = super::super::sma::bind_tracks(action, &skeleton.bone_names).unwrap();
        let root_track = action.tracks.iter().zip(mapping).find(|(_, bone)| *bone == 0).unwrap().0;
        let (_, root_translation) = super::super::sma::sample_track(root_track, 10, 11, 0.5, skeleton.scale).unwrap();
        assert!(root_translation[0].abs() + root_translation[1].abs() > 0.01);
        for (free, fixed) in later.iter().zip(&world) {
            assert!((free[0] - fixed[0] - root_translation[0]).abs() < 0.001);
            assert!((free[1] - fixed[1] - root_translation[1]).abs() < 0.001);
            assert!((free[2] - fixed[2]).abs() < 0.001);
        }
    }
}
