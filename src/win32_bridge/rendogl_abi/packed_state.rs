//! Cached fixed-function render state recovered from 0x20055670.

pub trait PackedStateGl {
    fn texture_parameter(&mut self, name: u32, value: f32);
    fn depth_func(&mut self, func: u32);
    fn enable(&mut self, capability: u32);
    fn disable(&mut self, capability: u32);
    fn blend_func(&mut self, source: u32, destination: u32);
    fn depth_mask(&mut self, enabled: bool);
    fn polygon_mode(&mut self, face: u32, mode: u32);
    fn alpha_func(&mut self, func: u32, reference: f32);
    fn get_error(&mut self) -> u32;
}

/// Cache is valid only when initialized from known matching GL state and while
/// all changes to the corresponding GL state pass through this object.
pub struct PackedState { current: Option<u32> }

impl PackedState {
    pub fn from_known_state(state: u32) -> Self { Self { current: Some(state) } }
    pub fn current(&self) -> Option<u32> { self.current }

    /// Invalid blend encodings are rejected before mutation. Unlike the DLL,
    /// GL errors invalidate the cache instead of silently preserving it.
    pub fn apply(&mut self, gl: &mut impl PackedStateGl, requested: u32) -> Result<(), &'static str> {
        let old = self.current.ok_or("render state cache invalid")?;
        let changed = old ^ requested;
        if changed == 0 { return Ok(()); }
        let low = requested & 0xff;
        let blend = if changed & 0xff != 0 && low != 0 && low != 0xff {
            let source = match low & 15 {
                1 => 0, 2 => 1, 3 => 0x306, 4 => 0x307, 5 => 0x302,
                6 => 0x303, 7 => 0x304, 8 => 0x305, 9 => 0x308,
                _ => return Err("invalid source blend factor"),
            };
            let destination = match low & 0xf0 {
                0x10 => 0, 0x20 => 1, 0x30 => 0x300, 0x40 => 0x301,
                0x50 => 0x302, 0x60 => 0x303, 0x70 => 0x304, 0x80 => 0x305,
                _ => return Err("invalid destination blend factor"),
            };
            Some((source, destination))
        } else { None };
        if gl.get_error() != 0 { return Err("preexisting GL error"); }
        if changed & 0x2000 != 0 {
            let value = if requested & 0x2000 != 0 { 0x2900 } else { 0x2901 };
            gl.texture_parameter(0x2802, value as f32);
            gl.texture_parameter(0x2803, value as f32);
        }
        if changed & 0x100000 != 0 {
            gl.depth_func(if requested & 0x100000 != 0 { 0x202 } else { 0x203 });
        }
        if changed & 0xff != 0 {
            if low == 0 { gl.disable(0x0be2); }
            else if let Some((source, destination)) = blend {
                gl.enable(0x0be2);
                gl.blend_func(source, destination);
            }
        }
        if changed & 0x100 != 0 { gl.depth_mask(requested & 0x100 != 0); }
        if changed & 0x1000 != 0 {
            gl.polygon_mode(0x408, if requested & 0x1000 != 0 { 0x1b01 } else { 0x1b02 });
        }
        if changed & 0x10000 != 0 {
            if requested & 0x10000 != 0 { gl.disable(0x0b71); } else { gl.enable(0x0b71); }
        }
        if changed & 0x70000000 != 0 {
            match requested & 0x70000000 {
                0 => gl.disable(0x0bc0),
                0x10000000 => { gl.enable(0x0bc0); gl.alpha_func(0x204, 0.0); }
                0x20000000 => { gl.enable(0x0bc0); gl.alpha_func(0x201, 0.5); }
                0x40000000 => { gl.enable(0x0bc0); gl.alpha_func(0x206, 0.5); }
                _ => {} // DLL caches unrecognized combinations without a call.
            }
        }
        if gl.get_error() != 0 {
            self.current = None;
            return Err("GL error applying packed state");
        }
        self.current = Some(if low == 0xff { (requested & !0xff) | (old & 0xff) } else { requested });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Mock { calls: Vec<String>, errors: Vec<u32> }
    impl PackedStateGl for Mock {
        fn texture_parameter(&mut self,n:u32,v:f32) { self.calls.push(format!("tex {n:x} {v}")); }
        fn depth_func(&mut self,n:u32) { self.calls.push(format!("depth {n:x}")); }
        fn enable(&mut self,n:u32) { self.calls.push(format!("enable {n:x}")); }
        fn disable(&mut self,n:u32) { self.calls.push(format!("disable {n:x}")); }
        fn blend_func(&mut self,s:u32,d:u32) { self.calls.push(format!("blend {s:x} {d:x}")); }
        fn depth_mask(&mut self,b:bool) { self.calls.push(format!("mask {b}")); }
        fn polygon_mode(&mut self,f:u32,m:u32) { self.calls.push(format!("poly {f:x} {m:x}")); }
        fn alpha_func(&mut self,f:u32,r:f32) { self.calls.push(format!("alpha {f:x} {r}")); }
        fn get_error(&mut self) -> u32 { if self.errors.is_empty() { 0 } else { self.errors.remove(0) } }
    }
    #[test]
    fn startup_to_2d_and_blend_preservation() {
        let mut gl = Mock::default();
        let mut state = PackedState::from_known_state(0x10100);
        assert_eq!(state.apply(&mut gl, 0x10065), Ok(()));
        assert_eq!(gl.calls, ["enable be2", "blend 302 303", "mask false"]);
        gl.calls.clear();
        assert_eq!(state.apply(&mut gl, 0x120ff), Ok(()));
        assert_eq!(state.current(), Some(0x12065));
        assert_eq!(gl.calls, ["tex 2802 10496", "tex 2803 10496"]);
    }
    #[test]
    fn transitions_and_invalidations() {
        let mut gl = Mock::default();
        let mut state = PackedState::from_known_state(0x10100);
        assert!(state.apply(&mut gl, 0x1010a).is_err());
        assert!(gl.calls.is_empty());
        assert_eq!(state.current(), Some(0x10100));
        assert_eq!(state.apply(&mut gl, 0x20103000), Ok(()));
        assert_eq!(gl.calls, ["tex 2802 10496", "tex 2803 10496", "depth 202",
            "mask false", "poly 408 1b01", "enable b71", "enable bc0", "alpha 201 0.5"]);
        gl.errors = vec![0, 0x500];
        assert!(state.apply(&mut gl, 0x10100).is_err());
        assert_eq!(state.current(), None);
        assert!(state.apply(&mut gl, 0x10100).is_err());
    }
}
