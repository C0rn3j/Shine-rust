//! Geometry emitted by the DLL's bound-texture 2D quad method.
//! State, texture binding and renderer ABI are intentionally separate.

pub trait QuadGl {
    fn begin(&mut self, mode: u32);
    fn tex_coord(&mut self, s: i32, t: i32);
    fn vertex(&mut self, x: i32, y: i32);
    fn end(&mut self);
}

/// Emits the GL_QUADS geometry at 0x20057d00. The caller must set projection,
/// state and texture before calling; this does not implement its vtable slot.
pub fn draw_bound_quad_geometry(gl: &mut impl QuadGl, x: i32, y: i32, width: i32, height: i32) {
    let right = x.wrapping_add(width);
    let bottom = y.wrapping_add(height);
    gl.begin(7);
    for (s, t, vx, vy) in [(0, 0, x, y), (1, 0, right, y),
        (1, 1, right, bottom), (0, 1, x, bottom)] {
        gl.tex_coord(s, t);
        gl.vertex(vx, vy);
    }
    gl.end();
}

/// Portable input to the original queued effect-quad path. Color values
/// outside [0,1] are rejected because x87 conversion edge cases are not
/// reproduced here. No engine pointer or GL operation is performed.
pub fn effect_quad_vertices(
    x: i32, y: i32, width: i32, height: i32, rgba: [f32; 4],
) -> Result<[super::fan::Vertex; 4], &'static str> {
    if rgba.iter().any(|v| !v.is_finite() || !(0.0..=1.0).contains(v)) {
        return Err("unsupported effect quad color");
    }
    let color = rgba.map(|v| (v * 255.0).trunc() as u8);
    let left = x as f32;
    let top = y as f32;
    let right = x.wrapping_add(width) as f32;
    let bottom = y.wrapping_add(height) as f32;
    Ok([
        super::fan::Vertex { position: [left, top, 0.0, 1.0], uv: [0.0, 0.0], rgba: color },
        super::fan::Vertex { position: [right, top, 0.0, 1.0], uv: [1.0, 0.0], rgba: color },
        super::fan::Vertex { position: [right, bottom, 0.0, 1.0], uv: [1.0, 1.0], rgba: color },
        super::fan::Vertex { position: [left, bottom, 0.0, 1.0], uv: [0.0, 1.0], rgba: color },
    ])
}

/// Append the known two-triangle fan geometry to an existing portable batch.
/// The caller must group batches by effector and submit them separately.
pub fn append_effect_quad(
    batch: &mut super::fan::Batch2D, rect: [i32; 4], rgba: [f32; 4],
    format: u32, swap_red_blue: bool, vertex_limit: usize, triangle_limit: usize,
) -> Result<(), &'static str> {
    let vertices = effect_quad_vertices(rect[0], rect[1], rect[2], rect[3], rgba)?;
    batch.append(&vertices, &[0, 1, 2, 0, 2, 3], format, swap_red_blue,
        vertex_limit, triangle_limit).map_err(|_| "effect quad batch rejected")
}

/// Queue one effect quad without accessing an engine pointer. The caller must
/// resolve and validate the effector address before invoking this function.
pub fn queue_effect_quad(
    queue: &mut super::fan::FanQueue2D, effector_address: u32,
    rect: [i32; 4], rgba: [f32; 4],
) -> Result<(), &'static str> {
    let vertices = effect_quad_vertices(rect[0], rect[1], rect[2], rect[3], rgba)?;
    queue.push(effector_address, &vertices)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Mock(Vec<String>);
    impl QuadGl for Mock {
        fn begin(&mut self, mode: u32) { self.0.push(format!("begin {mode}")); }
        fn tex_coord(&mut self, s: i32, t: i32) { self.0.push(format!("uv {s} {t}")); }
        fn vertex(&mut self, x: i32, y: i32) { self.0.push(format!("vertex {x} {y}")); }
        fn end(&mut self) { self.0.push("end".into()); }
    }
    #[test]
    fn dll_quad_order_and_x86_wrapping() {
        let mut gl = Mock::default();
        draw_bound_quad_geometry(&mut gl, i32::MAX, -3, 1, 8);
        assert_eq!(gl.0, ["begin 7", "uv 0 0", "vertex 2147483647 -3",
            "uv 1 0", "vertex -2147483648 -3", "uv 1 1",
            "vertex -2147483648 5", "uv 0 1", "vertex 2147483647 5", "end"]);
    }

    #[test]
    fn effect_quad_builds_and_batches_fan() {
        let vertices = effect_quad_vertices(10, 20, 30, 40, [1.0, 0.5, 0.0, 1.0]).unwrap();
        assert_eq!(vertices[0].position, [10.0, 20.0, 0.0, 1.0]);
        assert_eq!(vertices[2].position, [40.0, 60.0, 0.0, 1.0]);
        assert_eq!(vertices[3].uv, [0.0, 1.0]);
        assert_eq!(vertices[0].rgba, [255, 127, 0, 255]);
        let mut batch = super::super::fan::Batch2D::default();
        append_effect_quad(&mut batch, [10, 20, 30, 40], [1.0; 4], 3, false, 32, 32).unwrap();
        append_effect_quad(&mut batch, [0, 0, 1, 1], [1.0; 4], 3, false, 32, 32).unwrap();
        assert_eq!(batch.indices, [0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]);
        assert!(effect_quad_vertices(0, 0, 1, 1, [f32::NAN; 4]).is_err());
        assert!(effect_quad_vertices(0, 0, 1, 1, [1.1; 4]).is_err());
        let mut queue = super::super::fan::FanQueue2D::default();
        queue_effect_quad(&mut queue, 0x1234, [10, 20, 30, 40], [1.0; 4]).unwrap();
        assert_eq!(queue.records()[0].effector_address, 0x1234);
        assert_eq!(&queue.records()[0].indices[..6], &[0, 1, 2, 0, 2, 3]);
        assert!(queue_effect_quad(&mut queue, 0, [0; 4], [1.0; 4]).is_err());
        assert_eq!(queue.records().len(), 1);
    }
}
