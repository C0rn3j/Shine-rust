//! Expand script includes at the file boundary, before borrowing map tokens.
use super::Lexer;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

pub(super) const LIMIT: usize = 64 * 1024 * 1024;
struct Source {
    root: PathBuf,
    stack: Vec<PathBuf>,
    remaining: usize,
    files: usize,
    bytes: Vec<u8>,
}

impl Source {
    fn append(&mut self, path: PathBuf) -> Result<(), String> {
        // 00433cf0 starts at 01d1f010, 00433e40 stops at 01d20c80 (stride 0x410).
        if self.stack.len() >= 7 {
            return Err("include depth exceeds 7 files".into());
        }
        if self.stack.contains(&path) {
            return Err(format!("cyclic include: {}", path.display()));
        }
        if !path.starts_with(&self.root) {
            return Err("include escapes source directory".into());
        }
        self.files += 1;
        if self.files > 4096 {
            return Err("too many include files".into());
        }
        if !path.is_file() {
            return Err(format!("expected file: {}", path.display()));
        }
        let mut data = Vec::new();
        fs::File::open(&path)
            .and_then(|f| f.take(self.remaining as u64 + 1).read_to_end(&mut data))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        self.remaining = self
            .remaining
            .checked_sub(data.len())
            .ok_or("map input exceeds 64 MiB")?;
        self.stack.push(path.clone());
        let mut lex = Lexer::new(&data);
        let mut start = 0;
        while let Some(super::lexer::Include { range, line, file }) =
            lex.next_include(data.len())
                .map_err(|e| format!("{}: {e}", path.display()))?
        {
            self.bytes.extend_from_slice(&data[start..range.start]);
            self.bytes.push(b'\n');
            let name = std::str::from_utf8(file)
                .map_err(|_| format!("{}:{line}: invalid UTF-8 include path", path.display()))?
                .replace('\\', "/");
            let child = path.parent().unwrap().join(&name);
            fs::canonicalize(&child)
                .map_err(|e| format!("{}: {e}", child.display()))
                .and_then(|p| self.append(p))
                .map_err(|e| format!("{}:{line} includes {name}: {e}", path.display()))?;
            self.bytes.push(b'\n');
            start = range.end;
        }
        self.bytes.extend_from_slice(&data[start..]);
        self.stack.pop();
        Ok(())
    }
}

pub fn read_source(path: &Path) -> Result<Vec<u8>, String> {
    let path = fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let root = path.parent().ok_or("missing source directory")?.to_owned();
    let mut source = Source {
        root,
        stack: Vec::new(),
        remaining: LIMIT,
        files: 0,
        bytes: Vec::new(),
    };
    source.append(path)?;
    Ok(source.bytes)
}
