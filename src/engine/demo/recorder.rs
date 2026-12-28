use std::io;

/// Minimal `.sdm` demo recorder writing 4-byte `0xffffffff` header, `GameContext` (0x06),
/// per-frame `Snapshot` (0x1a) records, and end-of-demo (0x02) on `finish`
/// (`ClientRecordDemoCommand` `0x1001b2b0`, `ClientWriteDemoMessage` `0x1001b020`).
pub struct DemoRecorder {
    file: std::io::BufWriter<std::fs::File>,
    sequence: u32,
}

#[derive(Default)]
struct BitWriter {
    bytes: Vec<u8>,
    bits: usize,
}

impl BitWriter {
    fn put(&mut self, value: u32, width: usize) {
        for bit in 0..width {
            if self.bits % 8 == 0 {
                self.bytes.push(0);
            }
            self.bytes[self.bits / 8] |= (((value >> bit) & 1) as u8) << (self.bits % 8);
            self.bits += 1;
        }
    }

    fn put_string(&mut self, text: &[u8]) {
        if self.bits % 8 != 0 {
            self.put(0, 8 - (self.bits % 8));
        }
        for &b in text {
            self.put(u32::from(b), 8);
        }
        self.put(0, 8);
    }
}

impl DemoRecorder {
    pub fn create(path: &std::path::Path, map_name: &str) -> io::Result<Self> {
        use std::io::Write;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);
        file.write_all(&0xffff_ffffu32.to_le_bytes())?;

        let mut w = BitWriter::default();
        w.put(0x06, 8); // GameContext
        w.put(7.0f32.to_bits(), 32);
        w.put(0, 16); // reset_mode
        w.put(1, 8); // max_clients
        w.put(0, 8); // game_type
        w.put(0, 32); // game_mode
        w.put_string(b""); // level_description
        let slv_name = if map_name.to_ascii_lowercase().ends_with(".slv") {
            map_name.to_string()
        } else {
            format!("{map_name}.slv")
        };
        w.put_string(slv_name.as_bytes());
        w.put_string(b""); // end models
        w.put_string(b""); // end sounds
        w.put(0, 32); // effect_count
        w.put(0, 16); // variable_count
        w.put_string(b""); // fog_mode
        w.put(0.0f32.to_bits(), 32);
        w.put(0.0f32.to_bits(), 32);
        w.put(0.0f32.to_bits(), 32);
        w.put(0.0f32.to_bits(), 32);

        let mut rec = Self { file, sequence: 0 };
        rec.write_packet(&w.bytes)?;
        Ok(rec)
    }

    #[cfg(test)]
    pub(crate) fn record_test_commands(&mut self, payload: &[u8]) -> io::Result<()> {
        self.write_packet(payload)
    }

    fn write_packet(&mut self, payload: &[u8]) -> io::Result<()> {
        use std::io::Write;
        let len = u32::try_from(10 + payload.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "demo packet too large"))?;
        self.file.write_all(&len.to_le_bytes())?;
        self.file.write_all(&[0u8; 10])?;
        self.file.write_all(payload)?;
        self.file.write_all(&0u32.to_le_bytes())?;
        self.file.flush()
    }

    pub fn record_snapshot(
        &mut self,
        server_time: f32,
        origin: [f32; 3],
        view_angles: [f32; 3],
        view_height: i32,
    ) -> io::Result<()> {
        self.sequence = self.sequence.wrapping_add(1).max(1);
        let mut w = BitWriter::default();
        w.put(0x1a, 8); // Snapshot
        w.put(self.sequence, 32);
        w.put(server_time.to_bits(), 32);
        w.put(0, 8); // distance = 0 (full)
        w.put(0, 8); // flags
        for idx in 0..52 {
            match idx {
                6..=8 => {
                    w.put(1, 1);
                    w.put(1, 1);
                    w.put(origin[idx - 6].to_bits(), 32);
                }
                24..=26 => {
                    w.put(1, 1);
                    w.put(1, 1);
                    w.put(view_angles[idx - 24].to_bits(), 32);
                }
                27 => {
                    w.put(1, 1);
                    w.put((view_height as u32) & 0xff, 8);
                }
                _ => w.put(0, 1),
            }
        }
        w.put(0, 1); // stats
        w.put(0, 1); // persistent
        w.put(0, 1); // ammo
        w.put(0, 1); // powerups
        w.put(0, 10); // object terminator
        w.put(0, 8); // area_count = 0
        self.write_packet(&w.bytes)
    }

    pub fn finish(mut self) -> io::Result<()> {
        use std::io::Write;
        self.file.write_all(&1u32.to_le_bytes())?;
        self.file.write_all(&[0x02])?;
        self.file.flush()
    }
}

