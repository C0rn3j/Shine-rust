//! Safe, portable subset of the recovered queued-fan batching behavior.
//! This is not yet connected to the engine ABI or OpenGL submission.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub position: [f32; 4],
    pub uv: [f32; 2],
    pub rgba: [u8; 4],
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
