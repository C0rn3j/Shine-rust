//! Bounded SMA action metadata. This does not execute animation or callbacks.
use super::resource::ResourceArchive;

#[derive(Debug, PartialEq)]
pub struct Action {
    pub name: Vec<u8>,
    pub track_count: usize,
    pub frame_time: Option<f32>,
}

fn short(b: &[u8], off: usize) -> i16 {
    i16::from_le_bytes([b[off], b[off + 1]])
}

fn range(first: i16, count: i16, limit: usize) -> Result<std::ops::Range<usize>, String> {
    if first < 0 || count < 0 { return Err("negative SMA range".into()); }
    let start = first as usize;
    let end = start.checked_add(count as usize).filter(|&n| n <= limit)
        .ok_or("SMA range out of bounds")?;
    Ok(start..end)
}

pub fn parse_actions(bytes: &[u8]) -> Result<Vec<Action>, String> {
    let archive = ResourceArchive::parse(bytes).map_err(|e| format!("{e:?}"))?;
    let section = |name: &[u8]| -> Result<Vec<u8>, String> {
        archive.read(name, 16 * 1024 * 1024).map_err(|e| format!("{e:?}"))?
            .ok_or_else(|| format!("missing {}", String::from_utf8_lossy(name)))
    };
    let header = section(b"MAHeader")?;
    if header.len() != 20 || f32::from_le_bytes(header[16..20].try_into().unwrap()) != 1.0 {
        return Err("unsupported SMA header".into());
    }
    let actions = section(b"MAActions")?;
    let tracks = section(b"MABones")?;
    let params = section(b"MAParams")?;
    let data = section(b"MAParamData")?;
    let keys = section(b"MAKeyFrames")?;
    let names = section(b"MABoneNames")?;
    if actions.len() % 40 != 0 || tracks.len() % 6 != 0
        || params.len() % 72 != 0 || keys.len() % 32 != 0 || names.len() % 32 != 0 {
        return Err("invalid SMA section length".into());
    }
    let mut result = Vec::new();
    for action in actions.chunks_exact(40) {
        let end = action[..32].iter().position(|&b| b == 0).ok_or("unterminated action name")?;
        if end == 0 { return Err("empty SMA action name".into()); }
        let track_range = range(short(action, 34), short(action, 32), tracks.len() / 6)?;
        let param_range = range(short(action, 38), short(action, 36), params.len() / 72)?;
        for i in track_range.clone() {
            let r = &tracks[i * 6..i * 6 + 6];
            range(short(r, 0), 1, names.len() / 32)?;
            range(short(r, 4), short(r, 2), keys.len() / 32)?;
        }
        let mut frame_time = None;
        for i in param_range {
            let p = &params[i * 72..i * 72 + 72];
            let n = p[..32].iter().position(|&b| b == 0).ok_or("unterminated parameter name")?;
            if p[..n].eq_ignore_ascii_case(b"FrameTime") {
                if p[32] > 1 { return Err("unsupported FrameTime type".into()); }
                let offset = u32::from_le_bytes(p[36..40].try_into().unwrap()) as usize;
                let raw = data.get(offset..offset.checked_add(4).ok_or("parameter offset overflow")?)
                    .ok_or("parameter data out of bounds")?;
                let v = f32::from_le_bytes(raw.try_into().unwrap());
                if !v.is_finite() || v <= 0.0 { return Err("invalid FrameTime".into()); }
                frame_time = Some(v);
            }
        }
        result.push(Action { name: action[..end].to_vec(), track_count: track_range.len(), frame_time });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    #[test]
    fn pistol_action_metadata_when_available() {
        let path = std::path::Path::new("../NMG/HTT/Data/models/pistol/pistol.sma");
        if !path.exists() { return; }
        let actions = super::parse_actions(&std::fs::read(path).unwrap()).unwrap();
        let pistol = actions.iter().find(|a| a.name.eq_ignore_ascii_case(b"pistol")).unwrap();
        assert!(pistol.track_count > 0);
        assert!(pistol.frame_time.is_some());
        for weapon in ["shotgun", "machinegun", "glauncher", "rifle", "rlauncher", "hyperblaster", "supersonic"] {
            let path = std::path::Path::new("../NMG/HTT/Data/models").join(weapon).join(format!("{weapon}.sma"));
            if path.exists() {
                let actions = super::parse_actions(&std::fs::read(&path).unwrap())
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                assert!(!actions.is_empty(), "{}", path.display());
            }
        }
    }

    #[test]
    fn rejects_invalid_archive_and_ranges() {
        assert!(super::parse_actions(b"bad").is_err());
        assert!(super::range(-1, 1, 8).is_err());
        assert!(super::range(8, 1, 8).is_err());
    }
}
