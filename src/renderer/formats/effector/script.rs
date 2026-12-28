/// Tokenize an effector `.ses` script: strips `//` and `;` line comments,
/// preserves `'...'` quoted strings (including multi-line) as single tokens
/// (lowercased, without quotes), and splits `(`, `)`, `=` as standalone tokens.
pub fn tokenize_effector_script(input: &[u8]) -> Result<Vec<String>, &'static str> {
    if input.len() > 2 * 1024 * 1024 {
        return Err("unsupported script");
    }
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < input.len() {
        let b = input[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b';' || (b == b'/' && input.get(i + 1) == Some(&b'/')) {
            while i < input.len() && input[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && input.get(i + 1) == Some(&b'*') {
            i += 2;
            while i + 1 < input.len() && !(input[i] == b'*' && input[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(input.len());
            continue;
        }
        if matches!(b, b'(' | b')' | b'=' | b'{' | b'}') {
            let ch = match b {
                b'{' => '(',
                b'}' => ')',
                _ => b as char,
            };
            tokens.push(ch.to_string());
            i += 1;
            continue;
        }
        if b == b'\'' {
            i += 1;
            let mut quoted = String::new();
            let mut closed = false;
            while i < input.len() {
                let qb = input[i];
                i += 1;
                if qb == b'\'' {
                    closed = true;
                    break;
                }
                if !qb.is_ascii() {
                    return Err("unsupported non-ascii quoted token");
                }
                quoted.push((qb as char).to_ascii_lowercase());
            }
            if !closed {
                return Err("unterminated quoted token");
            }
            tokens.push(quoted);
            continue;
        }
        if !b.is_ascii() {
            return Err("unsupported non-ascii script");
        }
        let mut word = String::new();
        while i < input.len() {
            let wb = input[i];
            if wb.is_ascii_whitespace()
                || matches!(wb, b'(' | b')' | b'=' | b'{' | b'}' | b'\'' | b';')
                || (wb == b'/' && matches!(input.get(i + 1), Some(&b'/') | Some(&b'*')))
            {
                break;
            }
            if !wb.is_ascii() {
                return Err("unsupported non-ascii script");
            }
            word.push((wb as char).to_ascii_lowercase());
            i += 1;
        }
        tokens.push(word);
    }
    Ok(tokens)
}

#[derive(Clone, Debug, Default)]
pub struct EffectorScriptIndex {
    entries: std::sync::Arc<std::collections::HashMap<String, Vec<String>>>,
}

impl EffectorScriptIndex {
    pub fn add_script_bytes(&mut self, input: &[u8]) -> Result<(), &'static str> {
        let tokens = tokenize_effector_script(input)?;
        let mut i = 0;
        while i < tokens.len() {
            if tokens[i] == ".effector" {
                let name = tokens.get(i + 1).ok_or("missing effector name")?;
                if tokens.get(i + 2).map(String::as_str) != Some("(") {
                    return Err("missing effector body");
                }
                let body_start = i + 3;
                let mut depth = 1usize;
                let mut j = body_start;
                while j < tokens.len() && depth > 0 {
                    match tokens[j].as_str() {
                        "(" => depth += 1,
                        ")" => depth -= 1,
                        _ => {}
                    }
                    j += 1;
                }
                if depth != 0 {
                    return Err("unbalanced effector parentheses");
                }
                let body = tokens[body_start..j - 1].to_vec();
                std::sync::Arc::make_mut(&mut self.entries).entry(name.clone()).or_insert(body);
                i = j;
            } else {
                i += 1;
            }
        }
        Ok(())
    }

    pub fn scan_directory(data_directory: &std::path::Path) -> Result<Self, String> {
        Self::scan_directories(&[data_directory.to_path_buf()])
    }

    /// Scan one or more `Data/`-layout directories in priority order (highest
    /// priority first). Earlier definitions win via `or_insert`, so per-pack
    /// overrides (e.g. `Overrides/Data/Effectors/basic/Materials.ses`) shadow
    /// lower-priority packs and the base OG `Data/Effectors/`.
    pub fn scan_directories(data_directories: &[std::path::PathBuf]) -> Result<Self, String> {
        use std::collections::HashMap;
        use std::io::Read;
        use std::path::PathBuf;
        use std::sync::{Mutex, OnceLock};
        use std::time::SystemTime;

        type CacheSig = Vec<(PathBuf, u64, Option<SystemTime>)>;
        type CacheMap = HashMap<Vec<PathBuf>, (CacheSig, EffectorScriptIndex)>;
        static CACHE: OnceLock<Mutex<CacheMap>> = OnceLock::new();

        const MAX_FILES: usize = 2048;
        const FILE_LIMIT: u64 = 2 * 1024 * 1024;
        let mut signature: CacheSig = Vec::new();
        let mut files_read = 0usize;
        for data_directory in data_directories {
            let Some(effectors_dir) = crate::engine::custom_maps::find_relative_dir_ci(
                data_directory,
                &["Effectors"],
            ) else {
                continue;
            };
            let mut stack = vec![effectors_dir];
            while let Some(dir) = stack.pop() {
                let entries = std::fs::read_dir(&dir)
                    .map_err(|error| format!("read_dir {}: {error}", dir.display()))?;
                let mut paths = Vec::new();
                for entry in entries {
                    let entry = entry.map_err(|error| format!("dir entry: {error}"))?;
                    paths.push(entry.path());
                }
                paths.sort_by_key(|p| {
                    p.file_name()
                        .map(|n| n.to_string_lossy().to_ascii_lowercase())
                        .unwrap_or_default()
                });
                let mut subdirs = Vec::new();
                for path in paths {
                    if path.is_dir() {
                        subdirs.push(path);
                    } else if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("ses")) {
                        files_read += 1;
                        if files_read > MAX_FILES {
                            return Err("too many .ses files".into());
                        }
                        let meta = std::fs::metadata(&path)
                            .map_err(|error| format!("open {}: {error}", path.display()))?;
                        signature.push((path, meta.len(), meta.modified().ok()));
                    }
                }
                for sub in subdirs.into_iter().rev() {
                    stack.push(sub);
                }
            }
        }
        let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        if let Ok(guard) = cache.lock()
            && let Some((cached_sig, cached_index)) = guard.get(data_directories)
            && cached_sig == &signature
        {
            return Ok(cached_index.clone());
        }
        let mut index = Self::default();
        for (path, _, _) in &signature {
            let file = std::fs::File::open(path)
                .map_err(|error| format!("open {}: {error}", path.display()))?;
            let mut bytes = Vec::new();
            file.take(FILE_LIMIT + 1).read_to_end(&mut bytes)
                .map_err(|error| format!("read {}: {error}", path.display()))?;
            index.add_script_bytes(&bytes)
                .map_err(|error| format!("parse {}: {error}", path.display()))?;
        }
        if let Ok(mut guard) = cache.lock() {
            guard.insert(data_directories.to_vec(), (signature, index.clone()));
        }
        Ok(index)
    }

    /// Effective definitions after applying pack priority and duplicate resolution.
    pub fn definitions(&self) -> impl Iterator<Item = (&str, &[String])> {
        self.entries.iter().map(|(name, body)| (name.as_str(), body.as_slice()))
    }

    pub fn get(&self, name: &str) -> Option<&[String]> {
        self.entries.get(&name.to_ascii_lowercase()).map(Vec::as_slice)
    }
}

