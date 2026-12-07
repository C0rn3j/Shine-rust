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
}
