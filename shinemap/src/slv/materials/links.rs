//! v50 CacheStxTextureMetadata and FindOrCreateSlvTextureInfo (004345a0,
//! 004348f0). Keep the disk-only link word out of the shared LIGHT layout.
use super::{BTreeMap, Materials, ResourceArchive, read, word};
use std::{collections::HashMap, path::PathBuf};

// v50 strips one suffix when publishing the linked name, then one
// more when looking up its STX entry. Only '/' stops the reverse scan.
fn strip_suffix(path: &[u8]) -> &[u8] {
    match path.iter().rposition(|&b| matches!(b, b'.' | b'/')) {
        Some(i) if i > 0 && path[i] == b'.' => &path[..i],
        _ => path,
    }
}

impl Materials {
    pub(super) fn cache_link(&mut self, name: &[u8], data: &[u8]) -> Result<(), String> {
        let field = data.get(44..76).ok_or("short linked STX header")?;
        let end = field
            .iter()
            .position(|&b| b == 0)
            .ok_or("unterminated STX link")?;
        if end != 0 {
            self.links
                .insert(name.to_vec(), strip_suffix(&field[..end]).to_vec());
        }
        Ok(())
    }

    pub(super) fn load_links(
        &mut self,
        archives: &BTreeMap<Vec<u8>, PathBuf>,
    ) -> Result<(), String> {
        // Only reopen archives for frames absent from the source map. Bound
        // total reads even if a chain repeatedly crosses archive boundaries.
        let mut pending: Vec<_> = self
            .links
            .values()
            .map(|n| n.to_ascii_lowercase())
            .collect();
        let mut seen = std::collections::BTreeSet::new();
        let mut budget = 256usize << 20;
        while let Some(mut name) = pending.pop() {
            let Some(split) = name.iter().position(|&c| matches!(c, b'/' | b'\\')) else {
                continue;
            };
            let stem = name[..split].to_vec();
            let Some(path) = archives.get(&stem) else {
                continue;
            };
            if self.defaults.contains_key(&name) || seen.contains(&name) {
                continue;
            }
            let bytes = read(path, budget.min(128 << 20))?;
            budget -= bytes.len();
            let archive =
                ResourceArchive::parse(&bytes).map_err(|e| format!("linked STX: {e:?}"))?;
            loop {
                if self.defaults.contains_key(&name) || !seen.insert(name.clone()) {
                    break;
                }
                if seen.len() > 1024 {
                    return Err("too many linked STX frames".into());
                }
                let Some(key) = strip_suffix(&name).get(split + 1..) else {
                    break;
                };
                let Some(data) = archive
                    .read(key, budget.min(64 << 20))
                    .map_err(|e| format!("linked STX: {e:?}"))?
                else {
                    break;
                };
                budget -= data.len();
                self.cache_link(&name, &data)?;
                let Some(next) = self.links.get(&name) else {
                    break;
                };
                name = next.to_ascii_lowercase();
                if !name.starts_with(&stem) || !matches!(name.get(split), Some(b'/' | b'\\')) {
                    pending.push(name);
                    break;
                }
            }
        }
        Ok(())
    }

    pub(in crate::slv) fn link_textures(
        &self,
        entries: &mut [(&str, Vec<u8>)],
        raw: &HashMap<usize, [u8; 8]>,
    ) -> Result<(), String> {
        if self.links.is_empty() {
            return Ok(());
        }
        let table = &mut entries.iter_mut().find(|e| e.0 == "STexInfo").unwrap().1;
        let (linked, remap) = self.expand_links(table, raw, &[])?;
        *table = linked;
        for (name, data) in entries {
            let (stride, offset) = match *name {
                "SBrushSides" => (8, 4),
                "SSurfaces" => (136, 0),
                _ => continue,
            };
            for record in data.chunks_exact_mut(stride) {
                let old = word(record, offset) as i32;
                if old >= 0 {
                    let id = remap
                        .get(old as usize)
                        .ok_or("invalid source texture index")?;
                    record[offset..offset + 4].copy_from_slice(&id.to_le_bytes());
                }
            }
        }
        Ok(())
    }

    pub(in crate::slv) fn expand_links(
        &self,
        table: &[u8],
        raw: &HashMap<usize, [u8; 8]>,
        existing: &[u8],
    ) -> Result<(Vec<u8>, Vec<u32>), String> {
        let mut ids = HashMap::new();
        let mut sources = std::collections::HashSet::new();
        // -onlyobjs retains every loaded frame, even duplicates. The link
        // word is output metadata and does not participate in lookup.
        let mut frames = existing.as_chunks::<76>().0.to_vec();
        let start = frames.len();
        let mut remap: Vec<_> = (0..start as u32).collect();
        for (i, mut key) in frames.iter().copied().enumerate() {
            let link = word(&key, 72);
            if link != u32::MAX && link as usize >= start {
                return Err(format!("invalid STexInfo link at {i}"));
            }
            key[72..].fill(0xff);
            if table.get(i * 76..(i + 1) * 76) != Some(key.as_slice()) {
                return Err(
                    "texture replay would modify existing records; rebuild geometry".into(),
                );
            }
            ids.entry(key).or_insert(i);
        }
        for (original, &source) in table.as_chunks::<76>().0.iter().enumerate().skip(start) {
            let mut frame = source;
            // Publish the unmodified side first: a cycle can point back
            // to it, or a previous chain may already have created it.
            if let Some(fields) = raw.get(&original) {
                frame[32..40].copy_from_slice(fields);
            }
            let lookup = frame;
            let mut previous: Option<usize> = None;
            loop {
                let index = frames.len();
                // SES can make distinct source records identical after
                // interning. Only a newly introduced frame can replace one.
                let id = if previous.is_none() && !sources.insert(frame) {
                    index
                } else {
                    *ids.entry(frame).or_insert(index)
                };
                if let Some(parent) = previous {
                    frames[parent][72..].copy_from_slice(&(id as u32).to_le_bytes());
                } else {
                    remap.push(id as u32);
                }
                // Publish before following the next name so cycles terminate.
                if id != index {
                    break;
                }
                if index >= 32768 {
                    return Err("linked texture limit exceeded".into());
                }
                frames.push(frame);
                let name = frame[40..72].split(|&c| c == 0).next().unwrap();
                let Some(next) = self.links.get(&name.to_ascii_lowercase()) else {
                    break;
                };
                frame[40..72].fill(0);
                frame[40..40 + next.len()].copy_from_slice(next);
                previous = Some(id);
            }
            if lookup != source {
                let id = remap[original] as usize;
                frames[id][32..40].copy_from_slice(&source[32..40]);
                ids.remove(&lookup);
                ids.entry(source).or_insert(id);
                sources.remove(&lookup);
            }
        }
        Ok((frames.into_flattened(), remap))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linked_frame_spelling_and_archive_key_strip_separate_suffixes() {
        for (link, frame, lookup) in [
            ("other/Vil2.1.tga", "other/Vil2.1", "other/Vil2"),
            ("other/Vil2.a.b.c", "other/Vil2.a.b", "other/Vil2.a"),
            ("other.ext/Vil2", "other.ext/Vil2", "other.ext/Vil2"),
            ("other/Vil2.abc\\z", "other/Vil2", "other/Vil2"),
            (".hidden", ".hidden", ".hidden"),
            ("other/.tga", "other/", "other/"),
        ] {
            let mut header = [0; 76];
            header[44..44 + link.len()].copy_from_slice(link.as_bytes());
            let mut materials = Materials::default();
            materials.cache_link(b"source", &header).unwrap();
            let next = &materials.links[b"source".as_slice()];
            assert_eq!(next, frame.as_bytes());
            assert_eq!(strip_suffix(next), lookup.as_bytes());
        }
    }

    #[test]
    fn cycle_closes_before_source_flags_change() {
        let mut materials = Materials::default();
        materials.links.insert(b"a".to_vec(), b"B".to_vec());
        materials.links.insert(b"b".to_vec(), b"A".to_vec());
        // The source may already be a frame of an earlier chain.
        for earlier in [false, true] {
            let mut table = Vec::new();
            let mut frame = [0; 76];
            frame[72..].fill(255);
            if earlier {
                frame[40] = b'B';
                table.extend(frame);
            }
            frame[40] = b'A';
            frame[32..36].copy_from_slice(&0x200000u32.to_le_bytes());
            table.extend(frame);
            let mut entries = [("STexInfo", table)];
            let raw = HashMap::from([(usize::from(earlier), [0; 8])]);
            materials.link_textures(&mut entries, &raw).unwrap();
            let table = &entries[0].1;
            assert_eq!(table.len(), 2 * 76);
            assert_eq!(word(table, 72), 1);
            assert_eq!(word(table, 76 + 72), 0);
            assert_eq!(word(table, usize::from(earlier) * 76 + 32), 0x200000);
        }
    }

    #[test]
    fn cycle_reuses_source_and_preserves_duplicate_side_records() {
        let mut materials = Materials::default();
        let mut header = [0; 108];
        header[44..76].fill(b'x');
        assert!(materials.cache_link(b"a", &header).is_err());
        materials.links.insert(b"a".to_vec(), b"B".to_vec());
        materials.links.insert(b"b".to_vec(), b"A".to_vec());
        let mut table = Vec::new();
        for name in b"ACCB" {
            let mut frame = [0; 76];
            frame[40] = *name;
            frame[72..].fill(255);
            table.extend(frame);
        }
        let mut entries = [("STexInfo", table), ("SBrushSides", vec![0; 32])];
        for (i, side) in entries[1].1.as_chunks_mut::<8>().0.iter_mut().enumerate() {
            side[4] = i as u8;
        }
        materials
            .link_textures(&mut entries, &HashMap::new())
            .unwrap();
        assert_eq!(entries[0].1.len(), 4 * 76);
        assert_eq!(word(&entries[0].1, 72), 1);
        assert_eq!(word(&entries[0].1, 76 + 72), 0);
        assert_eq!(
            entries[1]
                .1
                .as_chunks::<8>()
                .0
                .iter()
                .map(|s| word(s, 4))
                .collect::<Vec<_>>(),
            [0, 2, 3, 1]
        );
    }
}
