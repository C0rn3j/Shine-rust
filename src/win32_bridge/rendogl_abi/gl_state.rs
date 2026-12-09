//! The unconditional, core OpenGL subset of RendOGL's startup state.
//! Texture filters, capability-dependent units, and renderer-side caches are
//! intentionally excluded until their configuration and ownership exist.

pub trait GlState {
    fn clear_color(&mut self, r: f32, g: f32, b: f32, a: f32);
    fn clear_depth(&mut self, depth: f64);
    fn cull_face(&mut self, face: u32);
    fn color(&mut self, r: f32, g: f32, b: f32, a: f32);
    fn enable(&mut self, capability: u32);
    fn disable(&mut self, capability: u32);
    fn shade_model(&mut self, mode: u32);
    fn depth_func(&mut self, function: u32);
    fn fog(&mut self, name: u32, value: f32);
    fn enable_client_state(&mut self, array: u32);
    fn polygon_mode(&mut self, face: u32, mode: u32);
    fn depth_mask(&mut self, enabled: bool);
    fn get_error(&mut self) -> u32;
}

/// Filter names and GL enum pairs from the DLL's table at 0x200ac868.
/// Unknown names leave the caller's current selection unchanged in the DLL.
pub fn texture_filter(name: &str) -> Option<(u32, u32)> {
    const FILTERS: [(&str, u32, u32); 6] = [
        ("GL_NEAREST", 0x2600, 0x2600),
        ("GL_LINEAR", 0x2601, 0x2601),
        ("GL_NEAREST_MIPMAP_NEAREST", 0x2700, 0x2600),
        ("GL_LINEAR_MIPMAP_NEAREST", 0x2701, 0x2601),
        ("GL_NEAREST_MIPMAP_LINEAR", 0x2702, 0x2600),
        ("GL_LINEAR_MIPMAP_LINEAR", 0x2703, 0x2601),
    ];
    FILTERS.iter().find(|(candidate, _, _)| candidate.eq_ignore_ascii_case(name))
        .map(|&(_, min, mag)| (min, mag))
}

pub trait GlTextureParameters {
    fn parameter(&mut self, name: u32, value: f32);
    fn get_error(&mut self) -> u32;
}

/// Initialize parameters of the currently bound 2D texture as in the
/// unconditional unit-zero path. Selection and registry updates are separate.
pub fn initialize_texture_parameters(gl: &mut impl GlTextureParameters, name: &str) -> Result<(), &'static str> {
    let (min, mag) = texture_filter(name).ok_or("unknown texture filter")?;
    if gl.get_error() != 0 { return Err("preexisting GL error"); }
    gl.parameter(0x2801, min as f32);
    gl.parameter(0x2800, mag as f32);
    gl.parameter(0x2802, 0x2901 as f32); // GL_REPEAT
    gl.parameter(0x2803, 0x2901 as f32);
    if gl.get_error() != 0 { return Err("texture parameter GL error"); }
    Ok(())
}

/// Requires a current compatibility context. These calls match the corresponding
/// unconditional instructions at 0x20055a80, but are not the complete routine.
pub fn initialize_core_state(gl: &mut impl GlState) -> Result<(), u32> {
    let preexisting = gl.get_error();
    if preexisting != 0 { return Err(preexisting); }
    gl.clear_color(1.0, 0.0, 0.5, 0.5);
    gl.clear_depth(1.0);
    gl.cull_face(0x0404); // GL_FRONT
    gl.color(1.0, 1.0, 1.0, 1.0);
    gl.enable(0x0de1); // GL_TEXTURE_2D
    gl.shade_model(0x1d01); // GL_SMOOTH
    gl.depth_func(0x0203); // GL_LEQUAL
    gl.fog(0x0b65, 0x2601 as f32); // GL_FOG_MODE = GL_LINEAR
    gl.fog(0x0b63, 0.0); // GL_FOG_START
    gl.fog(0x0b64, 255.0); // GL_FOG_END
    gl.enable_client_state(0x8074); // GL_VERTEX_ARRAY
    gl.polygon_mode(0x0408, 0x1b02); // GL_FRONT_AND_BACK, GL_FILL
    gl.depth_mask(true);
    gl.disable(0x0b71); // GL_DEPTH_TEST
    gl.disable(0x0b44); // GL_CULL_FACE
    gl.disable(0x0be2); // GL_BLEND
    gl.enable(0x0c11); // GL_SCISSOR_TEST
    let error = gl.get_error();
    if error == 0 { Ok(()) } else { Err(error) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Mock { calls: Vec<String>, error: u32 }
    impl GlState for Mock {
        fn clear_color(&mut self, r:f32,g:f32,b:f32,a:f32) { self.calls.push(format!("clear {r} {g} {b} {a}")); }
        fn clear_depth(&mut self, n:f64) { self.calls.push(format!("clear_depth {n}")); }
        fn cull_face(&mut self, n:u32) { self.calls.push(format!("cull {n:x}")); }
        fn color(&mut self, r:f32,g:f32,b:f32,a:f32) { self.calls.push(format!("color {r} {g} {b} {a}")); }
        fn enable(&mut self,n:u32) { self.calls.push(format!("enable {n:x}")); }
        fn disable(&mut self,n:u32) { self.calls.push(format!("disable {n:x}")); }
        fn shade_model(&mut self,n:u32) { self.calls.push(format!("shade {n:x}")); }
        fn depth_func(&mut self,n:u32) { self.calls.push(format!("depth_func {n:x}")); }
        fn fog(&mut self,n:u32,v:f32) { self.calls.push(format!("fog {n:x} {v}")); }
        fn enable_client_state(&mut self,n:u32) { self.calls.push(format!("array {n:x}")); }
        fn polygon_mode(&mut self,f:u32,m:u32) { self.calls.push(format!("polygon {f:x} {m:x}")); }
        fn depth_mask(&mut self,b:bool) { self.calls.push(format!("mask {b}")); }
        fn get_error(&mut self) -> u32 { self.error }
    }
    #[test]
    fn applies_verified_unconditional_sequence() {
        let mut gl = Mock::default();
        assert_eq!(initialize_core_state(&mut gl), Ok(()));
        assert_eq!(gl.calls, [
            "clear 1 0 0.5 0.5", "clear_depth 1", "cull 404", "color 1 1 1 1",
            "enable de1", "shade 1d01", "depth_func 203", "fog b65 9729",
            "fog b63 0", "fog b64 255", "array 8074", "polygon 408 1b02",
            "mask true", "disable b71", "disable b44", "disable be2", "enable c11",
        ]);
    }
    #[test]
    fn preexisting_error_stops_before_mutation() {
        let mut gl = Mock { error: 0x500, ..Default::default() };
        assert_eq!(initialize_core_state(&mut gl), Err(0x500));
        assert!(gl.calls.is_empty());
    }

    #[test]
    fn filter_table_matches_dll_and_rejects_unknown() {
        assert_eq!(texture_filter("gl_nearest"), Some((0x2600, 0x2600)));
        assert_eq!(texture_filter("GL_LINEAR"), Some((0x2601, 0x2601)));
        assert_eq!(texture_filter("GL_NEAREST_MIPMAP_NEAREST"), Some((0x2700, 0x2600)));
        assert_eq!(texture_filter("GL_LINEAR_MIPMAP_NEAREST"), Some((0x2701, 0x2601)));
        assert_eq!(texture_filter("GL_NEAREST_MIPMAP_LINEAR"), Some((0x2702, 0x2600)));
        assert_eq!(texture_filter("GL_LINEAR_MIPMAP_LINEAR"), Some((0x2703, 0x2601)));
        assert_eq!(texture_filter("linear"), None);
    }

    #[test]
    fn texture_parameters_follow_dll_order_and_fail_closed() {
        #[derive(Default)]
        struct Parameters(Vec<(u32, f32)>, u32);
        impl GlTextureParameters for Parameters {
            fn parameter(&mut self, n: u32, v: f32) { self.0.push((n, v)); }
            fn get_error(&mut self) -> u32 { self.1 }
        }
        let mut gl = Parameters::default();
        assert!(initialize_texture_parameters(&mut gl, "invalid").is_err());
        assert!(gl.0.is_empty());
        assert_eq!(initialize_texture_parameters(&mut gl, "gl_linear_mipmap_nearest"), Ok(()));
        assert_eq!(gl.0, [(0x2801, 0x2701 as f32), (0x2800, 0x2601 as f32),
            (0x2802, 0x2901 as f32), (0x2803, 0x2901 as f32)]);
        let mut errored = Parameters(Vec::new(), 0x500);
        assert!(initialize_texture_parameters(&mut errored, "GL_LINEAR").is_err());
        assert!(errored.0.is_empty());
    }
}
