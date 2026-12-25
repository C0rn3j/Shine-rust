//! ShineMap's LZSS search tree (00451470, 004515b0, 00451710).
//! Ties keep the first match visited; a full match replaces the old node.
const N: usize = 4096;
const LOOK: usize = 18;
const START: usize = N - LOOK;
const NIL: usize = N;

struct Tree {
    ring: [u8; N + LOOK - 1],
    parent: Vec<usize>,
    children: Vec<[usize; 2]>,
}

impl Tree {
    fn replace(&mut self, old: usize, new: usize) {
        let parent = self.parent[old];
        let side = usize::from(self.children[parent][1] == old);
        self.children[parent][side] = new;
        self.parent[new] = parent;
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
        let mut pred = left;
        while self.children[pred][1] != NIL {
            pred = self.children[pred][1];
        }
        if pred != left {
            self.replace(pred, self.children[pred][0]);
            self.children[pred][0] = left;
            self.parent[left] = pred;
        }
        self.children[pred][1] = right;
        self.parent[right] = pred;
        self.replace(p, pred);
    }

    fn insert(&mut self, p: usize) -> (usize, usize) {
        let mut node = N + 1 + self.ring[p] as usize;
        let mut side = 1;
        let mut best = (0, 0);
        self.children[p] = [NIL; 2];
        loop {
            let next = self.children[node][side];
            if next == NIL {
                self.children[node][side] = p;
                self.parent[p] = node;
                return best;
            }
            node = next;
            let mut len = 1;
            while len < LOOK && self.ring[p + len] == self.ring[node + len] {
                len += 1;
            }
            if len > best.1 {
                best = (node, len);
            }
            if len == LOOK {
                self.children[p] = self.children[node];
                for child in self.children[p] {
                    self.parent[child] = p;
                }
                self.replace(node, p);
                return best;
            }
            side = usize::from(self.ring[p + len] > self.ring[node + len]);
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
