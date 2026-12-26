//! ShineMap's LZSS search tree (00451470, 004515b0, 00451710).
//! Ties keep the first match visited; a full match replaces the old node.
const N: usize = 4096;
const LOOK: usize = 18;
const START: usize = N - LOOK;
const NIL: u16 = N as u16;
const _: () = assert!(N + 256 <= u16::MAX as usize);

// A tree root already selects the first byte. The mirrored end of the
// ring makes the entire 18-byte lookahead contiguous even across wrap.
fn match_len(a: &[u8; LOOK], b: &[u8; LOOK]) -> usize {
    let mut len = 1;
    while len < LOOK && a[len] == b[len] {
        len += 1;
    }
    len
}

struct Tree {
    ring: [u8; N + LOOK - 1],
    parent: Vec<u16>,
    children: Vec<[u16; 2]>,
}

impl Tree {
    fn replace(&mut self, old: usize, new: u16) {
        let parent = self.parent[old];
        let links = &mut self.children[parent as usize];
        let side = usize::from(links[1] as usize == old);
        links[side] = new;
        self.parent[new as usize] = parent;
        self.parent[old] = NIL;
    }

    fn remove(&mut self, p: usize) {
        if self.parent[p] == NIL {
            return;
        }
        let [left, right] = self.children[p];
        if left == NIL || right == NIL {
            self.replace(p, if left == NIL { right } else { left });
            return;
        }
        let mut pred = left as usize;
        while self.children[pred][1] != NIL {
            pred = self.children[pred][1] as usize;
        }
        if pred != left as usize {
            self.replace(pred, self.children[pred][0]);
            self.children[pred][0] = left;
            self.parent[left as usize] = pred as u16;
        }
        self.children[pred][1] = right;
        self.parent[right as usize] = pred as u16;
        self.replace(p, pred as u16);
    }

    fn insert(&mut self, p: usize) -> (usize, usize) {
        let mut node = N + 1 + self.ring[p] as usize;
        let mut side = 1;
        let mut best = (0, 0);
        self.children[p] = [NIL; 2];
        loop {
            let next = self.children[node][side];
            if next == NIL {
                self.children[node][side] = p as u16;
                self.parent[p] = node as u16;
                return best;
            }
            node = next as usize;
            let a = self.ring[p..].first_chunk::<LOOK>().unwrap();
            let b = self.ring[node..].first_chunk::<LOOK>().unwrap();
            let len = match_len(a, b);
            if len > best.1 {
                best = (node, len);
            }
            if len == LOOK {
                self.children[p] = self.children[node];
                for child in self.children[p] {
                    self.parent[child as usize] = p as u16;
                }
                self.replace(node, p as u16);
                return best;
            }
            side = usize::from(a[len] > b[len]);
        }
    }
}

pub(super) fn encode(data: &[u8]) -> Vec<u8> {
    let mut out = (data.len() as u32).to_le_bytes().to_vec();
    if data.is_empty() {
        return out;
    }
    let mut tree = Tree {
        ring: [0; N + LOOK - 1],
        parent: vec![NIL; N + 1],
        children: vec![[NIL; 2]; N + 257],
    };
    tree.ring[..START].fill(b' ');
    let initial = data.len().min(LOOK);
    tree.ring[START..START + initial].copy_from_slice(&data[..initial]);
    for i in 1..=LOOK {
        tree.insert(START - i);
    }
    let mut best = tree.insert(START);
    let mut pos = 0;
    while pos < data.len() {
        let flags = out.len();
        out.push(0);
        for bit in 0..8 {
            let (slot, len) = best;
            let mut count = len.min(data.len() - pos);
            if count < 3 {
                count = 1;
                out[flags] |= 1 << bit;
                out.push(data[pos]);
            } else {
                out.push(slot as u8);
                out.push(((slot >> 4) as u8 & 0xf0) | (count - 3) as u8);
            }
            for _ in 0..count {
                let tail = pos % N;
                tree.remove(tail);
                if let Some(&v) = data.get(pos + LOOK) {
                    tree.ring[tail] = v;
                    if tail < LOOK - 1 {
                        tree.ring[N + tail] = v;
                    }
                }
                pos += 1;
                if pos == data.len() {
                    return out;
                }
                best = tree.insert((START + pos) % N);
            }
        }
    }
    out
}

#[test]
fn match_ties_across_ring_wrap_keep_the_same_tokens() {
    // Two different periods create repeated prefixes with different tails.
    // Hash the pre-compaction encoder's tokens, including its length word.
    let mut data = Vec::new();
    for i in 0..9000u32 {
        data.extend((i % 187).to_le_bytes());
        data.push((i * 71) as u8);
    }
    let encoded = encode(&data);
    assert_eq!(encoded.len(), 29460);
    let hash = encoded.iter().fold(0xcbf29ce484222325u64, |h, &v| {
        (h ^ u64::from(v)).wrapping_mul(0x100000001b3)
    });
    assert_eq!(hash, 0x2a2fb6e581fd3c67);
}

#[test]
#[cfg(not(debug_assertions))]
#[ignore = "requires SHINE_TEST_DATA_DIRECTORY with shipped Maps"]
fn shipped_compressed_payloads_match() {
    use crate::spck::ResourceArchive;
    use std::{env, fs, path::PathBuf};
    let root = PathBuf::from(env::var_os("SHINE_TEST_DATA_DIRECTORY").unwrap());
    let mut checked = 0;
    for file in fs::read_dir(root.join("Maps")).unwrap() {
        let path = file.unwrap().path();
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("slv"))
        {
            continue;
        }
        let bytes = fs::read(&path).unwrap();
        let archive = ResourceArchive::parse(&bytes).unwrap();
        for entry in archive.entries().iter().filter(|e| e.compression == 2) {
            let data = archive
                .read(entry.name, super::FILE_LIMIT)
                .unwrap()
                .unwrap();
            let start = entry.file_offset as usize;
            let expected = &bytes[start..start + entry.stored_size as usize];
            assert!(
                encode(&data) == expected,
                "{}: {}",
                path.display(),
                String::from_utf8_lossy(entry.name)
            );
            checked += 1;
        }
    }
    assert!(checked > 0);
}
