//! Layered data-root overlays and isolated custom-map pack discovery.
//!
//! Custom maps live outside the original `Data/` directory (for example in
//! `Shine-archive/custom-maps/<pack>/` on native or `/CustomMaps/<pack>/` in
//! `ShineWeb`). Each pack is resolved through its own ordered `DataLayers`
//! overlay so conflicting files (such as `Effectors/basic/Materials.ses` or
//! `Effectors/Nazar/nazar.ses`) never leak between packs or into OG `Data/`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

static CLI_CUSTOM_MAPS_DIRS: OnceLock<Mutex<Vec<PathBuf>>> = OnceLock::new();

fn cli_dirs_slot() -> &'static Mutex<Vec<PathBuf>> {
    CLI_CUSTOM_MAPS_DIRS.get_or_init(|| Mutex::new(Vec::new()))
}

/// Register custom-map root directories passed via CLI (`--custom-maps <dir>`).
pub fn set_cli_custom_maps_dirs(dirs: Vec<PathBuf>) {
    if let Ok(mut guard) = cli_dirs_slot().lock() {
        *guard = dirs;
    }
}

/// Return any custom-map root directories registered via CLI.
pub fn cli_custom_maps_dirs() -> Vec<PathBuf> {
    cli_dirs_slot()
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

fn canonical_or_raw(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn push_unique_dir(out: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>, dir: PathBuf) {
    if !dir.is_dir() {
        return;
    }
    let key = canonical_or_raw(&dir);
    if seen.insert(key) {
        out.push(dir);
    }
}

/// Resolve a relative directory path beneath `root` case-insensitively.
pub fn find_relative_dir_ci(root: &Path, rel_parts: &[&str]) -> Option<PathBuf> {
    let mut cur = root.to_path_buf();
    for part in rel_parts {
        let direct = cur.join(part);
        if direct.is_dir() {
            cur = direct;
            continue;
        }
        let entries = std::fs::read_dir(&cur).ok()?;
        let mut matched = None;
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().eq_ignore_ascii_case(part)
                && entry.path().is_dir()
            {
                matched = Some(entry.path());
                break;
            }
        }
        cur = matched?;
    }
    cur.is_dir().then_some(cur)
}

/// Resolve a relative file path beneath `root` case-insensitively.
pub fn find_relative_file_ci(root: &Path, rel_parts: &[&str]) -> Option<PathBuf> {
    if rel_parts.is_empty() {
        return None;
    }
    let mut cur = root.to_path_buf();
    for (idx, part) in rel_parts.iter().enumerate() {
        let is_last = idx + 1 == rel_parts.len();
        let direct = cur.join(part);
        if if is_last { direct.is_file() } else { direct.is_dir() } {
            cur = direct;
            continue;
        }
        let entries = std::fs::read_dir(&cur).ok()?;
        let mut matched = None;
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().eq_ignore_ascii_case(part) {
                let p = entry.path();
                if if is_last { p.is_file() } else { p.is_dir() } {
                    matched = Some(p);
                    break;
                }
            }
        }
        cur = matched?;
    }
    cur.is_file().then_some(cur)
}

/// Find `<map_name>.slv` case-insensitively inside a `Maps/` directory.
pub fn find_map_in_dir_ci(maps_dir: &Path, map_name: &str) -> Option<PathBuf> {
    let trimmed = map_name.trim();
    if trimmed.is_empty() {
        return None;
    }
    let stem = trimmed
        .strip_suffix(".slv")
        .or_else(|| trimmed.strip_suffix(".SLV"))
        .unwrap_or(trimmed);
    let wanted = format!("{stem}.slv");
    let direct = maps_dir.join(&wanted);
    if direct.is_file() {
        return Some(direct);
    }
    let entries = std::fs::read_dir(maps_dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.eq_ignore_ascii_case(&wanted) && entry.path().is_file() {
            return Some(entry.path());
        }
    }
    None
}

/// Ordered stack of `Data/`-layout directories.
///
/// Entries are ordered from highest priority (pack `Overrides/Data`, pack
/// `Data`, shared custom `Data`) down to lowest priority (the base OG `Data/`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DataLayers {
    pub roots: Vec<PathBuf>,
}

impl DataLayers {
    pub fn single(base: PathBuf) -> Self {
        Self { roots: vec![base] }
    }

    pub fn with_overlays(overlays: Vec<PathBuf>, base: PathBuf) -> Self {
        let mut roots = Vec::with_capacity(overlays.len() + 1);
        let mut seen = HashSet::new();
        for dir in overlays {
            push_unique_dir(&mut roots, &mut seen, dir);
        }
        let base_key = canonical_or_raw(&base);
        if seen.insert(base_key) {
            roots.push(base);
        }
        Self { roots }
    }

    /// Return the lowest-priority base `Data/` directory, if any.
    pub fn base(&self) -> Option<&Path> {
        self.roots.last().map(PathBuf::as_path)
    }

    /// Return only the overlay roots (all entries except the final base `Data/`).
    pub fn overlay_roots(&self) -> &[PathBuf] {
        if self.roots.len() > 1 {
            &self.roots[..self.roots.len() - 1]
        } else {
            &[]
        }
    }

    /// Return the first matching file across `self.roots` in priority order.
    pub fn find_relative_file_ci(&self, rel_parts: &[&str]) -> Option<PathBuf> {
        for root in &self.roots {
            if let Some(path) = find_relative_file_ci(root, rel_parts) {
                return Some(path);
            }
        }
        None
    }

    /// Return all matching directories across `self.roots` in priority order.
    pub fn find_relative_dirs_ci(&self, rel_parts: &[&str]) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for root in &self.roots {
            if let Some(dir) = find_relative_dir_ci(root, rel_parts) {
                out.push(dir);
            }
        }
        out
    }

    /// Return matching directories from overlay roots only, in priority order.
    pub fn find_overlay_dirs_ci(&self, rel_parts: &[&str]) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for root in self.overlay_roots() {
            if let Some(dir) = find_relative_dir_ci(root, rel_parts) {
                out.push(dir);
            }
        }
        out
    }

    /// Find `<map_name>.slv` case-insensitively under `Maps/` across `self.roots`.
    pub fn find_map_file_ci(&self, map_name: &str) -> Option<PathBuf> {
        for root in &self.roots {
            if let Some(maps_dir) = find_relative_dir_ci(root, &["Maps"])
                && let Some(path) = find_map_in_dir_ci(&maps_dir, map_name)
            {
                return Some(path);
            }
        }
        None
    }
}

/// Discovered custom map pack backed by its own isolated overlay roots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomMapPack {
    pub id: String,
    pub map_name: String,
    pub slv_path: PathBuf,
    pub preview_png: Option<PathBuf>,
    pub overlay_roots: Vec<PathBuf>,
    pub task_type: String,
    pub title: String,
    pub has_botmap: bool,
}

impl CustomMapPack {
    pub fn data_layers(&self, base_data: &Path) -> DataLayers {
        DataLayers::with_overlays(self.overlay_roots.clone(), base_data.to_path_buf())
    }

    pub fn matches_query(&self, query: &str) -> bool {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return false;
        }
        let stem = trimmed
            .strip_suffix(".slv")
            .or_else(|| trimmed.strip_suffix(".SLV"))
            .unwrap_or(trimmed);
        self.id.eq_ignore_ascii_case(stem) || self.map_name.eq_ignore_ascii_case(stem)
    }

    /// Short mode badge suitable for compact UI lists.
    pub fn short_mode(&self) -> &'static str {
        if self.task_type.eq_ignore_ascii_case("CTF") {
            "CTF"
        } else if self.task_type.eq_ignore_ascii_case("Domination") {
            "DOM"
        } else if (self.task_type.len() >= 4
            && self.task_type.as_bytes()[..4].eq_ignore_ascii_case(b"Team"))
            || self.task_type.eq_ignore_ascii_case("TDM")
        {
            "TDM"
        } else if self.task_type.eq_ignore_ascii_case("Assault") {
            "AS"
        } else {
            "DM"
        }
    }
}

fn strip_slv_suffix(name: &str) -> &str {
    name.strip_suffix(".slv")
        .or_else(|| name.strip_suffix(".SLV"))
        .unwrap_or(name)
}

fn has_botmap_for_stem(overlay_roots: &[PathBuf], stem: &str) -> bool {
    let rmp_7z = format!("{stem}_rmp.7z");
    let rmp_map = format!("{stem}_rmp.map");
    for root in overlay_roots {
        if find_relative_file_ci(root, &["BotMaps", &rmp_7z]).is_some()
            || find_relative_file_ci(root, &["BotMaps", &rmp_map]).is_some()
        {
            return true;
        }
    }
    false
}

/// Extract optional worldspawn `"message"` and infer multiplayer gametype from `SObjects`.
pub fn parse_slv_metadata_from_objects(objects: &[u8], id: &str, map_name: &str) -> (String, String) {
    let text = String::from_utf8_lossy(objects);
    let mut title: Option<String> = None;
    let mut has_blue_flag = false;
    let mut has_red_flag = false;
    let mut has_cpoint = false;
    let mut has_team1 = false;
    let mut has_team2 = false;
    let mut has_dm = false;

    for block in text.split('{').skip(1) {
        let body = block.split('}').next().unwrap_or("");
        let mut tokens = Vec::new();
        let mut rest = body;
        while let Some(start) = rest.find('"') {
            let after_start = &rest[start + 1..];
            let Some(end) = after_start.find('"') else { break };
            tokens.push(&after_start[..end]);
            rest = &after_start[end + 1..];
        }
        let mut classname = "";
        let mut message = None;
        for pair in tokens.chunks_exact(2) {
            let key = pair[0];
            let val = pair[1];
            if key.eq_ignore_ascii_case("classname") {
                classname = val;
            } else if key.eq_ignore_ascii_case("message") {
                let trimmed = val.trim();
                if !trimmed.is_empty() {
                    message = Some(trimmed);
                }
            }
        }
        if classname.eq_ignore_ascii_case("worldspawn") && title.is_none() {
            title = message.map(str::to_string);
        } else if classname.eq_ignore_ascii_case("team_CTF_blueflag") {
            has_blue_flag = true;
        } else if classname.eq_ignore_ascii_case("team_CTF_redflag") {
            has_red_flag = true;
        } else if classname.eq_ignore_ascii_case("team_cpoint") {
            has_cpoint = true;
        } else if classname.eq_ignore_ascii_case("info_player_team1") {
            has_team1 = true;
        } else if classname.eq_ignore_ascii_case("info_player_team2") {
            has_team2 = true;
        } else if classname.eq_ignore_ascii_case("info_player_deathmatch") {
            has_dm = true;
        }
    }

    let id_lower = id.to_ascii_lowercase();
    let map_lower = map_name.to_ascii_lowercase();
    let has_suffix = |suf: &str| id_lower.ends_with(suf) || map_lower.ends_with(suf);

    let task_type = if has_blue_flag && has_red_flag {
        "CTF"
    } else if has_cpoint {
        "Domination"
    } else if has_team1 && has_team2 && (!has_dm || has_suffix("_tdm")) {
        "Team"
    } else if has_suffix("_ctf") {
        "CTF"
    } else if has_suffix("_tdm") {
        "Team"
    } else if has_suffix("_dom") {
        "Domination"
    } else {
        "Deathmatch"
    };

    let resolved_title = title.unwrap_or_else(|| map_name.to_string());
    (resolved_title, task_type.to_string())
}

fn inspect_slv_title_and_mode(slv_path: &Path, id: &str, map_name: &str) -> (String, String) {
    match crate::renderer::formats::slv::read_slv_objects_from_file(slv_path) {
        Ok(objects) => parse_slv_metadata_from_objects(&objects, id, map_name),
        Err(_) => parse_slv_metadata_from_objects(&[], id, map_name),
    }
}

fn user_custom_maps_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|p| Path::new(p).is_absolute())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")));
    base.map(|p| p.join("ShineNative").join("custom-maps"))
}

/// Discover custom-map root directories in priority order:
/// 1. CLI `--custom-maps <dir>` directories
/// 2. `SHINE_CUSTOM_MAPS_DIR` environment variable (empty string disables auto-discovery)
/// 3. `config_dir` from `Shine.toml` (`[engine] custom_maps_dir`)
/// 4. Conventional local/archive/browser locations (e.g. `/CustomMaps`, `../Shine-archive/custom-maps`)
pub fn discover_custom_map_roots(base_data: Option<&Path>, config_dir: Option<&str>) -> Vec<PathBuf> {
    let env_override = std::env::var_os("SHINE_CUSTOM_MAPS_DIR");
    discover_custom_map_roots_with_env(base_data, config_dir, env_override.as_deref())
}

pub(crate) fn discover_custom_map_roots_with_env(
    base_data: Option<&Path>,
    config_dir: Option<&str>,
    env_override: Option<&std::ffi::OsStr>,
) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut seen = HashSet::new();

    for dir in cli_custom_maps_dirs() {
        push_unique_dir(&mut roots, &mut seen, dir);
    }

    if let Some(env_val) = env_override {
        let trimmed = env_val.to_string_lossy();
        if trimmed.trim().is_empty() {
            return roots;
        }
        for part in std::env::split_paths(env_val) {
            if !part.as_os_str().is_empty() {
                push_unique_dir(&mut roots, &mut seen, part);
            }
        }
    }

    if let Some(cfg) = config_dir.map(str::trim).filter(|s| !s.is_empty()) {
        push_unique_dir(&mut roots, &mut seen, PathBuf::from(cfg));
    }

    for candidate in [
        "/CustomMaps",
        "CustomMaps",
        "../CustomMaps",
        "custom-maps",
        "../custom-maps",
        "Shine-archive/custom-maps",
        "../Shine-archive/custom-maps",
        "../../Shine-archive/custom-maps",
        "../../../Shine-archive/custom-maps",
    ] {
        push_unique_dir(&mut roots, &mut seen, PathBuf::from(candidate));
    }

    if let Some(base) = base_data {
        let abs_base = canonical_or_raw(base);
        if let Some(game_root) = abs_base.parent() {
            push_unique_dir(&mut roots, &mut seen, game_root.join("CustomMaps"));
            push_unique_dir(&mut roots, &mut seen, game_root.join("custom-maps"));
        }
        let mut cur = abs_base.as_path();
        for _ in 0..4 {
            if let Some(parent) = cur.parent() {
                push_unique_dir(
                    &mut roots,
                    &mut seen,
                    parent.join("Shine-archive").join("custom-maps"),
                );
                cur = parent;
            } else {
                break;
            }
        }
    }

    if let Some(user_dir) = user_custom_maps_dir() {
        push_unique_dir(&mut roots, &mut seen, user_dir);
    }

    roots
}

fn find_preview_png(pack_dir: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(pack_dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.eq_ignore_ascii_case("preview.png") && entry.path().is_file() {
            return Some(entry.path());
        }
    }
    None
}

fn list_slv_files(maps_dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(maps_dir) else {
        return Vec::new();
    };
    let mut out: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_file() {
                return None;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.to_ascii_lowercase().ends_with(".slv") {
                Some((strip_slv_suffix(&name).to_string(), path))
            } else {
                None
            }
        })
        .collect();
    out.sort_by_key(|(stem, _)| stem.to_ascii_lowercase());
    out
}

fn build_overlay_roots(pack_dir: &Path, shared_data: Option<&Path>) -> Vec<PathBuf> {
    let mut overlays = Vec::new();
    if let Some(ovr_data) = find_relative_dir_ci(pack_dir, &["Overrides", "Data"]) {
        overlays.push(ovr_data);
    }
    if let Some(pack_data) = find_relative_dir_ci(pack_dir, &["Data"]) {
        overlays.push(pack_data);
    }
    if let Some(shared) = shared_data {
        overlays.push(shared.to_path_buf());
    }
    overlays
}

/// Scan the supplied custom-map root directories and return deduplicated,
/// alphabetically sorted playable custom map packs.
///
/// Supports both pack-per-subdirectory (`<root>/<pack>/Data/Maps/*.slv` with
/// optional `<root>/<pack>/Overrides/Data/`, `<root>/<pack>/preview.png`, and
/// `<root>/_shared/Data/`) and flat layout (`<root>/Data/Maps/*.slv`).
pub fn discover_custom_maps(roots: &[PathBuf]) -> Vec<CustomMapPack> {
    let mut packs = Vec::new();
    let mut seen_ids = HashSet::new();

    for root in roots {
        if !root.is_dir() {
            continue;
        }
        let shared_data = find_relative_dir_ci(root, &["_shared", "Data"]);

        // Flat layout: `<root>/Data/Maps/*.slv` directly inside root.
        if let Some(flat_data) = find_relative_dir_ci(root, &["Data"])
            && let Some(maps_dir) = find_relative_dir_ci(&flat_data, &["Maps"])
        {
            let overlays = build_overlay_roots(root, shared_data.as_deref());
            let preview = find_preview_png(root);
            for (map_name, slv_path) in list_slv_files(&maps_dir) {
                let id_key = map_name.to_ascii_lowercase();
                if seen_ids.insert(id_key) {
                    let has_botmap = has_botmap_for_stem(&overlays, &map_name);
                    let (title, task_type) = inspect_slv_title_and_mode(&slv_path, &map_name, &map_name);
                    packs.push(CustomMapPack {
                        id: map_name.clone(),
                        map_name,
                        slv_path,
                        preview_png: preview.clone(),
                        overlay_roots: overlays.clone(),
                        task_type,
                        title,
                        has_botmap,
                    });
                }
            }
        }

        // Pack-per-subdirectory layout: `<root>/<pack>/Data/Maps/*.slv`.
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        let mut child_dirs: Vec<(String, PathBuf)> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if !path.is_dir() {
                    return None;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') || name.eq_ignore_ascii_case("_shared") {
                    return None;
                }
                Some((name, path))
            })
            .collect();
        child_dirs.sort_by_key(|(name, _)| name.to_ascii_lowercase());

        for (dir_name, pack_dir) in child_dirs {
            let Some(pack_data) = find_relative_dir_ci(&pack_dir, &["Data"]) else {
                continue;
            };
            let Some(maps_dir) = find_relative_dir_ci(&pack_data, &["Maps"]) else {
                continue;
            };
            let slvs = list_slv_files(&maps_dir);
            if slvs.is_empty() {
                continue;
            }
            let overlays = build_overlay_roots(&pack_dir, shared_data.as_deref());
            let preview = find_preview_png(&pack_dir);
            let single = slvs.len() == 1;
            for (map_name, slv_path) in slvs {
                let id = if single {
                    dir_name.clone()
                } else {
                    format!("{dir_name}/{map_name}")
                };
                let id_key = id.to_ascii_lowercase();
                if seen_ids.insert(id_key) {
                    let has_botmap = has_botmap_for_stem(&overlays, &map_name);
                    let (title, task_type) = inspect_slv_title_and_mode(&slv_path, &id, &map_name);
                    packs.push(CustomMapPack {
                        id,
                        map_name,
                        slv_path,
                        preview_png: preview.clone(),
                        overlay_roots: overlays.clone(),
                        task_type,
                        title,
                        has_botmap,
                    });
                }
            }
        }
    }

    packs.sort_by_key(|p| p.id.to_ascii_lowercase());
    packs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_dir(label: &str) -> PathBuf {
        static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("shine_custom_maps_{label}_{}_{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn data_layers_respects_priority_and_case_insensitivity() {
        let root = unique_temp_dir("priority");
        let ovr = root.join("ovr");
        let pack = root.join("pack");
        let shared = root.join("shared");
        let base = root.join("base");
        std::fs::create_dir_all(ovr.join("Effectors/basic")).unwrap();
        std::fs::create_dir_all(pack.join("Effectors/BASIC")).unwrap();
        std::fs::create_dir_all(shared.join("Textures")).unwrap();
        std::fs::create_dir_all(base.join("Effectors/basic")).unwrap();
        std::fs::create_dir_all(base.join("Textures")).unwrap();

        std::fs::write(ovr.join("Effectors/basic/Materials.ses"), b"ovr").unwrap();
        std::fs::write(pack.join("Effectors/BASIC/materials.ses"), b"pack").unwrap();
        std::fs::write(base.join("Effectors/basic/Materials.ses"), b"base").unwrap();
        std::fs::write(shared.join("Textures/shared.7z"), b"shared-tex").unwrap();
        std::fs::write(base.join("Textures/base.7z"), b"base-tex").unwrap();

        let layers = DataLayers::with_overlays(vec![ovr.clone(), pack.clone(), shared.clone()], base.clone());
        assert_eq!(
            std::fs::read(layers.find_relative_file_ci(&["effectors", "basic", "materials.ses"]).unwrap()).unwrap(),
            b"ovr"
        );
        assert_eq!(
            std::fs::read(layers.find_relative_file_ci(&["textures", "shared.7z"]).unwrap()).unwrap(),
            b"shared-tex"
        );
        assert_eq!(
            std::fs::read(layers.find_relative_file_ci(&["textures", "base.7z"]).unwrap()).unwrap(),
            b"base-tex"
        );
        assert_eq!(layers.find_relative_dirs_ci(&["textures"]).len(), 2);
        assert_eq!(layers.find_overlay_dirs_ci(&["textures"]).len(), 1);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn discovers_packs_skips_source_only_and_isolates_conflicts() {
        let root = unique_temp_dir("discover");
        let shared = root.join("_shared/Data/Textures");
        std::fs::create_dir_all(&shared).unwrap();
        std::fs::write(shared.join("common.stx"), b"shared").unwrap();

        // Source-only folder (no .slv) must be skipped.
        std::fs::create_dir_all(root.join("src_only/Extras")).unwrap();
        std::fs::write(root.join("src_only/Extras/foo.sdm"), b"demo").unwrap();

        // Pack A with override and botmap.
        std::fs::create_dir_all(root.join("alpha/Data/Maps")).unwrap();
        std::fs::create_dir_all(root.join("alpha/Data/BotMaps")).unwrap();
        std::fs::create_dir_all(root.join("alpha/Overrides/Data/Effectors/basic")).unwrap();
        std::fs::write(root.join("alpha/Data/Maps/Alpha.slv"), b"not-a-real-slv").unwrap();
        std::fs::write(root.join("alpha/Data/BotMaps/Alpha_rmp.7z"), b"bot").unwrap();
        std::fs::write(root.join("alpha/Overrides/Data/Effectors/basic/Materials.ses"), b"alpha-mat").unwrap();
        std::fs::write(root.join("alpha/preview.png"), b"png").unwrap();

        // Pack B with conflicting Materials.ses.
        std::fs::create_dir_all(root.join("beta_ctf/Data/Maps")).unwrap();
        std::fs::create_dir_all(root.join("beta_ctf/Overrides/Data/Effectors/BASIC")).unwrap();
        std::fs::write(root.join("beta_ctf/Data/Maps/beta_ctf.slv"), b"not-a-real-slv").unwrap();
        std::fs::write(root.join("beta_ctf/Overrides/Data/Effectors/BASIC/Materials.ses"), b"beta-mat").unwrap();

        let packs = discover_custom_maps(&[root.clone()]);
        assert_eq!(packs.len(), 2);
        assert_eq!(packs[0].id, "alpha");
        assert_eq!(packs[0].map_name, "Alpha");
        assert!(packs[0].has_botmap);
        assert!(packs[0].preview_png.is_some());
        assert_eq!(packs[0].task_type, "Deathmatch");
        assert_eq!(packs[0].overlay_roots.len(), 3); // Overrides/Data, Data, _shared/Data

        assert_eq!(packs[1].id, "beta_ctf");
        assert_eq!(packs[1].task_type, "CTF");
        assert_eq!(packs[1].short_mode(), "CTF");
        let mut tdm_pack = packs[0].clone();
        for alias in ["Team", "TeamDeathmatch", "TeamDM", "TDM", "tdm"] {
            tdm_pack.task_type = alias.to_string();
            assert_eq!(tdm_pack.short_mode(), "TDM", "{alias}");
        }
        assert!(!packs[1].has_botmap);
        assert_eq!(packs[1].overlay_roots.len(), 3);

        // Verify strict isolation between pack A and pack B.
        let base = root.join("og_base");
        std::fs::create_dir_all(&base).unwrap();
        let a_mat = packs[0].data_layers(&base).find_relative_file_ci(&["Effectors", "basic", "Materials.ses"]).unwrap();
        let b_mat = packs[1].data_layers(&base).find_relative_file_ci(&["Effectors", "basic", "Materials.ses"]).unwrap();
        assert_eq!(std::fs::read(a_mat).unwrap(), b"alpha-mat");
        assert_eq!(std::fs::read(b_mat).unwrap(), b"beta-mat");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn infers_mode_and_title_from_sobjects() {
        let obj = br#"{
"classname" "worldspawn"
"message" "Stone girdle by 'Maxxx'"
}
{
"classname" "team_CTF_blueflag"
"origin" "0 0 0"
}
{
"classname" "team_CTF_redflag"
"origin" "10 0 0"
}
"#;
        let (title, mode) = parse_slv_metadata_from_objects(obj, "celtic", "celtic");
        assert_eq!(title, "Stone girdle by 'Maxxx'");
        assert_eq!(mode, "CTF");

        let (t2, m2) = parse_slv_metadata_from_objects(
            br#"{"classname" "info_player_team1" "origin" "0 0 0"} {"classname" "info_player_team2" "origin" "1 0 0"}"#,
            "u_tdm",
            "u_tdm",
        );
        assert_eq!(t2, "u_tdm");
        assert_eq!(m2, "Team");
    }
}
