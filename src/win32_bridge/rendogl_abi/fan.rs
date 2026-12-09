//! Safe, portable subset of the recovered queued-fan batching behavior.
//! This is not yet connected to the engine ABI or OpenGL submission.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub position: [f32; 4],
    pub uv: [f32; 2],
    pub rgba: [u8; 4],
}

/// One original 0x18c-byte queued 2D fan. The trailing 24 bytes are not
/// interpreted here. Addresses are PE32 values, never host references.
#[repr(C)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueuedFan2D32 {
    pub effector_address: u32,
    pub vertex_count: u16,
    pub index_count: u16,
    pub vertices: [[u8; 20]; 16],
    pub indices: [u8; 44],
    pub unknown_tail: [u8; 24],
}

impl QueuedFan2D32 {
    /// Builds the layout at 0x20049360 while enforcing the fixed record bounds
    /// that the original does not check. No address is dereferenced.
    pub fn from_vertices(effector_address: u32, vertices: &[Vertex]) -> Result<Self, &'static str> {
        if effector_address == 0 || !(3..=16).contains(&vertices.len()) {
            return Err("invalid queued 2D fan");
        }
        let mut result = Self {
            effector_address, vertex_count: vertices.len() as u16,
            index_count: ((vertices.len() - 2) * 3) as u16,
            vertices: [[0; 20]; 16], indices: [0; 44], unknown_tail: [0; 24],
        };
        for (out, vertex) in result.vertices.iter_mut().zip(vertices) {
            for (offset, value) in [(0, vertex.position[0]), (4, vertex.position[1]),
                (8, vertex.uv[0]), (12, vertex.uv[1])] {
                out[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            }
            out[16..20].copy_from_slice(&vertex.rgba);
        }
        for triangle in 0..vertices.len() - 2 {
            result.indices[triangle * 3..triangle * 3 + 3]
                .copy_from_slice(&[0, (triangle + 1) as u8, (triangle + 2) as u8]);
        }
        Ok(result)
    }
}

/// Bounded FIFO, separate from sorting and GL submission. The original drops
/// new fans when full; this model reports that condition to its caller.
#[derive(Default)]
pub struct FanQueue2D {
    records: Vec<QueuedFan2D32>,
}

impl FanQueue2D {
    pub fn push(&mut self, effector_address: u32, vertices: &[Vertex]) -> Result<(), &'static str> {
        if self.records.len() >= 0x800 {
            return Err("2D fan queue full");
        }
        self.records.push(QueuedFan2D32::from_vertices(effector_address, vertices)?);
        Ok(())
    }

    pub fn records(&self) -> &[QueuedFan2D32] { &self.records }
    pub fn clear(&mut self) { self.records.clear(); }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchError {
    UnsupportedFormat,
    InvalidIndex,
    FanTooLarge,
    FlushRequired,
    CountOverflow,
}

/// Whether a fan fits the DLL's strict-less-than vertex and index thresholds.
/// A full existing batch must be submitted before retrying; an oversized fan is
/// rejected even on an empty batch instead of copying beyond the buffers.
pub fn check_capacity(
    vertices: usize, indices: usize, incoming_vertices: usize, incoming_indices: usize,
    vertex_limit: usize, triangle_limit: usize,
) -> Result<(), BatchError> {
    let index_limit = triangle_limit.checked_mul(3).ok_or(BatchError::CountOverflow)?;
    if incoming_vertices >= vertex_limit || incoming_indices >= index_limit {
        return Err(BatchError::FanTooLarge);
    }
    if vertices.checked_add(incoming_vertices).ok_or(BatchError::CountOverflow)? >= vertex_limit
        || indices.checked_add(incoming_indices).ok_or(BatchError::CountOverflow)? >= index_limit {
        return Err(BatchError::FlushRequired);
    }
    Ok(())
}

/// Append batch-relative indices and 2D vertices in the 32-byte work layout.
/// The separate arrays are indexed by the existing vertex count and include
/// placeholder entries in formats that do not use them. Unwritten interleaved
/// fields are zeroed rather than retaining stale DLL buffer contents.
#[derive(Default, Debug)]
pub struct Batch2D {
    pub vertices: Vec<[u8; 32]>,
    pub indices: Vec<u32>,
    pub separate_uv: Vec<[f32; 2]>,
    pub separate_color: Vec<[u8; 4]>,
}

impl Batch2D {
    pub fn append(&mut self, input: &[Vertex], indices: &[u8], format: u32,
        swap_red_blue: bool, vertex_limit: usize, triangle_limit: usize) -> Result<(), BatchError> {
        let format = format & !0x20;
        if !matches!(format, 0 | 1 | 2 | 3 | 8 | 10) {
            return Err(BatchError::UnsupportedFormat);
        }
        check_capacity(self.vertices.len(), self.indices.len(), input.len(), indices.len(),
            vertex_limit, triangle_limit)?;
        if indices.iter().any(|&i| i as usize >= input.len()) {
            return Err(BatchError::InvalidIndex);
        }
        let base = u32::try_from(self.vertices.len()).map_err(|_| BatchError::CountOverflow)?;
        if input.len() > u32::MAX as usize - base as usize {
            return Err(BatchError::CountOverflow);
        }
        for &index in indices {
            self.indices.push(base + u32::from(index));
        }
        for vertex in input {
            let mut work = [0u8; 32];
            for (offset, value) in [(0, vertex.position[0]), (4, vertex.position[1]), (8, 0.0), (12, 1.0)] {
                work[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            }
            let mut color = vertex.rgba;
            if matches!(format, 2 | 3 | 10) {
                if swap_red_blue { color.swap(0, 2); }
                work[16..20].copy_from_slice(&color);
            }
            if matches!(format, 1 | 3) {
                work[24..28].copy_from_slice(&vertex.uv[0].to_le_bytes());
                work[28..32].copy_from_slice(&vertex.uv[1].to_le_bytes());
            }
            self.vertices.push(work);
            self.separate_uv.push(if matches!(format, 8 | 10) { vertex.uv } else { [0.0; 2] });
            self.separate_color.push(if matches!(format, 1 | 8) { vertex.rgba } else { [0; 4] });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn vertex() -> Vertex {
        Vertex { position: [2.0, 3.0, 9.0, 9.0], uv: [0.25, 0.75], rgba: [1, 2, 3, 4] }
    }

    #[test]
    fn queued_record_layout_and_fan_indices() {
        use std::mem::{offset_of, size_of};
        assert_eq!(size_of::<QueuedFan2D32>(), 0x18c);
        assert_eq!(offset_of!(QueuedFan2D32, vertices), 8);
        assert_eq!(offset_of!(QueuedFan2D32, indices), 0x148);
        let record = QueuedFan2D32::from_vertices(0x1234, &[vertex(); 4]).unwrap();
        assert_eq!(record.effector_address, 0x1234);
        assert_eq!((record.vertex_count, record.index_count), (4, 6));
        assert_eq!(&record.indices[..6], &[0, 1, 2, 0, 2, 3]);
        assert_eq!(&record.vertices[0][8..12], &0.25f32.to_le_bytes());
        assert_eq!(&record.vertices[0][16..20], &[1, 2, 3, 4]);
        assert!(QueuedFan2D32::from_vertices(0, &[vertex(); 4]).is_err());
        assert!(QueuedFan2D32::from_vertices(1, &[vertex(); 17]).is_err());
    }

    #[test]
    fn bounded_queue_rejection_does_not_mutate() {
        let mut queue = FanQueue2D::default();
        for _ in 0..0x800 { queue.push(1, &[vertex(); 3]).unwrap(); }
        assert!(queue.push(1, &[vertex(); 3]).is_err());
        assert_eq!(queue.records().len(), 0x800);
        queue.clear();
        assert!(queue.records().is_empty());
        assert!(queue.push(0, &[vertex(); 3]).is_err());
        assert!(queue.records().is_empty());
    }
    #[test]
    fn formats_and_relative_indices() {
        for format in [0, 1, 2, 3, 8, 10] {
            let mut batch = Batch2D::default();
            batch.append(&[vertex()], &[0], format | 0x20, true, 10, 10).unwrap();
            batch.append(&[vertex()], &[0], format, true, 10, 10).unwrap();
            assert_eq!(batch.indices, [0, 1]);
            assert_eq!(&batch.vertices[0][8..16], &[0, 0, 0, 0, 0, 0, 128, 63]);
            assert_eq!(&batch.vertices[0][16..20], if matches!(format, 2 | 3 | 10) { &[3, 2, 1, 4] } else { &[0; 4] });
            let uv = &batch.vertices[0][24..32];
            let expected_uv = if matches!(format, 1 | 3) {
                [0, 0, 128, 62, 0, 0, 64, 63]
            } else { [0; 8] };
            assert_eq!(uv, expected_uv);
            assert_eq!(batch.separate_color[0], if matches!(format, 1 | 8) { [1, 2, 3, 4] } else { [0; 4] });
            assert_eq!(batch.separate_uv[0], if matches!(format, 8 | 10) { [0.25, 0.75] } else { [0.0; 2] });
        }
    }
    #[test]
    fn strict_limits_and_atomic_rejections() {
        assert_eq!(check_capacity(2, 0, 2, 0, 4, 4), Err(BatchError::FlushRequired));
        assert_eq!(check_capacity(0, 0, 4, 0, 4, 4), Err(BatchError::FanTooLarge));
        assert_eq!(check_capacity(0, 0, 0, 12, 4, 4), Err(BatchError::FanTooLarge));
        let mut batch = Batch2D::default();
        assert_eq!(batch.append(&[vertex()], &[1], 3, false, 4, 4), Err(BatchError::InvalidIndex));
        assert_eq!(batch.append(&[vertex()], &[0], 4, false, 4, 4), Err(BatchError::UnsupportedFormat));
        assert!(batch.vertices.is_empty() && batch.indices.is_empty());
    }
}
