//! Owned WGL bootstrap, with optional engine window procedure and HWND output.
use std::ffi::{c_char, c_void, CStr};
use std::ptr;

type Handle = *mut c_void;
type WndProc = unsafe extern "system" fn(Handle, u32, usize, isize) -> isize;

#[repr(C)]
struct WndClass {
    style: u32,
    proc: WndProc,
    class_extra: i32,
    window_extra: i32,
    instance: Handle,
    icon: Handle,
    cursor: Handle,
    background: Handle,
    menu: *const c_char,
    name: *const c_char,
}

#[repr(C)]
struct PixelFormat {
    size: u16, version: u16, flags: u32, pixel_type: u8, color: u8,
    red: u8, red_shift: u8, green: u8, green_shift: u8, blue: u8,
    blue_shift: u8, alpha: u8, alpha_shift: u8, accum: u8, accum_red: u8,
    accum_green: u8, accum_blue: u8, accum_alpha: u8, depth: u8, stencil: u8,
    aux: u8, layer: u8, reserved: u8, layer_mask: u32, visible_mask: u32,
    damage_mask: u32,
}

#[repr(C)]
struct Rect { left: i32, top: i32, right: i32, bottom: i32 }

#[repr(C)]
#[derive(Clone, Copy)]
struct DeviceMode {
    device_name: [u8; 32],
    spec_version: u16,
    driver_version: u16,
    size: u16,
    driver_extra: u16,
    fields: u32,
    display_position_and_orientation: [u8; 16],
    color: i16,
    duplex: i16,
    y_resolution: i16,
    tt_option: i16,
    collate: i16,
    form_name: [u8; 32],
    log_pixels: u16,
    bits_per_pixel: u32,
    width: u32,
    height: u32,
    display_flags: u32,
    display_frequency: u32,
    icm_method: u32,
    icm_intent: u32,
    media_type: u32,
    dither_type: u32,
    reserved1: u32,
    reserved2: u32,
    panning_width: u32,
    panning_height: u32,
}

#[repr(C)]
struct Message {
    window: Handle, message: u32, wparam: usize, lparam: isize,
    time: u32, x: i32, y: i32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassA(class: *const WndClass) -> u16;
    fn UnregisterClassA(name: *const c_char, instance: Handle) -> i32;
    fn CreateWindowExA(ex: u32, class: *const c_char, title: *const c_char,
        style: u32, x: i32, y: i32, width: i32, height: i32, parent: Handle,
        menu: Handle, instance: Handle, param: Handle) -> Handle;
    fn DestroyWindow(window: Handle) -> i32;
    fn DefWindowProcA(window: Handle, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn GetDC(window: Handle) -> Handle;
    fn ReleaseDC(window: Handle, dc: Handle) -> i32;
    fn AdjustWindowRect(rect: *mut Rect, style: u32, menu: i32) -> i32;
    fn ShowWindow(window: Handle, command: i32) -> i32;
    fn UpdateWindow(window: Handle) -> i32;
    fn PeekMessageA(message: *mut Message, window: Handle, min: u32, max: u32, remove: u32) -> i32;
    fn TranslateMessage(message: *const Message) -> i32;
    fn DispatchMessageA(message: *const Message) -> isize;
    fn ChangeDisplaySettingsA(mode: *const DeviceMode, flags: u32) -> i32;
    fn EnumDisplaySettingsA(device: *const c_char, mode_number: u32, mode: *mut DeviceMode) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn ChoosePixelFormat(dc: Handle, format: *const PixelFormat) -> i32;
    fn SetPixelFormat(dc: Handle, index: i32, format: *const PixelFormat) -> i32;
    fn SwapBuffers(dc: Handle) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleA(name: *const c_char) -> Handle;
    fn LoadLibraryA(name: *const c_char) -> Handle;
    fn FreeLibrary(module: Handle) -> i32;
    fn GetProcAddress(module: Handle, name: *const c_char) -> *mut c_void;
    fn GetLastError() -> u32;
    fn GetTickCount() -> u32;
    fn Sleep(milliseconds: u32);
}

unsafe extern "system" fn window_proc(window: Handle, msg: u32, wparam: usize, lparam: isize) -> isize {
    DefWindowProcA(window, msg, wparam, lparam)
}

type MakeCurrent = unsafe extern "system" fn(Handle, Handle) -> i32;
type DeleteContext = unsafe extern "system" fn(Handle) -> i32;
type GetCurrent = unsafe extern "system" fn() -> Handle;

struct GlFns {
    clear_color: unsafe extern "system" fn(f32, f32, f32, f32),
    clear_depth: unsafe extern "system" fn(f64),
    cull_face: unsafe extern "system" fn(u32),
    color: unsafe extern "system" fn(f32, f32, f32, f32),
    enable: unsafe extern "system" fn(u32),
    disable: unsafe extern "system" fn(u32),
    shade_model: unsafe extern "system" fn(u32),
    depth_func: unsafe extern "system" fn(u32),
    fog: unsafe extern "system" fn(u32, f32),
    enable_client_state: unsafe extern "system" fn(u32),
    polygon_mode: unsafe extern "system" fn(u32, u32),
    depth_mask: unsafe extern "system" fn(u8),
    get_error: unsafe extern "system" fn() -> u32,
}

impl shine_launcher::rendogl_abi::gl_state::GlState for GlFns {
    fn clear_color(&mut self, r:f32,g:f32,b:f32,a:f32) { unsafe { (self.clear_color)(r,g,b,a) } }
    fn clear_depth(&mut self, n:f64) { unsafe { (self.clear_depth)(n) } }
    fn cull_face(&mut self, n:u32) { unsafe { (self.cull_face)(n) } }
    fn color(&mut self,r:f32,g:f32,b:f32,a:f32) { unsafe { (self.color)(r,g,b,a) } }
    fn enable(&mut self,n:u32) { unsafe { (self.enable)(n) } }
    fn disable(&mut self,n:u32) { unsafe { (self.disable)(n) } }
    fn shade_model(&mut self,n:u32) { unsafe { (self.shade_model)(n) } }
    fn depth_func(&mut self,n:u32) { unsafe { (self.depth_func)(n) } }
    fn fog(&mut self,n:u32,v:f32) { unsafe { (self.fog)(n,v) } }
    fn enable_client_state(&mut self,n:u32) { unsafe { (self.enable_client_state)(n) } }
    fn polygon_mode(&mut self,f:u32,m:u32) { unsafe { (self.polygon_mode)(f,m) } }
    fn depth_mask(&mut self,b:bool) { unsafe { (self.depth_mask)(b as u8) } }
    fn get_error(&mut self) -> u32 { unsafe { (self.get_error)() } }
}

struct GlParameters {
    parameter: unsafe extern "system" fn(u32, u32, f32),
    get_error: unsafe extern "system" fn() -> u32,
}

impl shine_launcher::rendogl_abi::gl_state::GlTextureParameters for GlParameters {
    fn parameter(&mut self, name: u32, value: f32) { unsafe { (self.parameter)(0x0de1, name, value) } }
    fn get_error(&mut self) -> u32 { unsafe { (self.get_error)() } }
}

struct GlQuad {
    begin: unsafe extern "system" fn(u32),
    tex_coord: unsafe extern "system" fn(i32, i32),
    vertex: unsafe extern "system" fn(i32, i32),
    end: unsafe extern "system" fn(),
}

struct DiagnosticDraw {
    quad: GlQuad,
    bind: unsafe extern "system" fn(u32, u32),
    clear: unsafe extern "system" fn(u32),
    draw_buffer: unsafe extern "system" fn(u32),
    get_error: unsafe extern "system" fn() -> u32,
    width: i32,
    height: i32,
}

impl shine_launcher::rendogl_abi::quad::QuadGl for GlQuad {
    fn begin(&mut self, mode: u32) { unsafe { (self.begin)(mode) } }
    fn tex_coord(&mut self, s: i32, t: i32) { unsafe { (self.tex_coord)(s, t) } }
    fn vertex(&mut self, x: i32, y: i32) { unsafe { (self.vertex)(x, y) } }
    fn end(&mut self) { unsafe { (self.end)() } }
}

struct GlCursor {
    quad: GlQuad,
    enable: unsafe extern "system" fn(u32),
    disable: unsafe extern "system" fn(u32),
    blend_func: unsafe extern "system" fn(u32, u32),
    bind: unsafe extern "system" fn(u32, u32),
    color: unsafe extern "system" fn(u8, u8, u8, u8),
}

impl shine_launcher::renderer::formats::effector::CursorGl for GlCursor {
    fn blend(&mut self, enabled: bool) { unsafe { (if enabled { self.enable } else { self.disable })(0x0be2) } }
    fn blend_func(&mut self, s: u32, d: u32) { unsafe { (self.blend_func)(s, d) } }
    fn depth_test(&mut self, enabled: bool) { unsafe { (if enabled { self.enable } else { self.disable })(0x0b71) } }
    fn cull_face(&mut self, _enabled: bool) { unsafe { (self.disable)(0x0b44) } }
}

impl shine_launcher::rendogl_abi::quad::QuadGl for GlCursor {
    fn begin(&mut self, mode: u32) { shine_launcher::rendogl_abi::quad::QuadGl::begin(&mut self.quad, mode) }
    fn tex_coord(&mut self, s: i32, t: i32) { shine_launcher::rendogl_abi::quad::QuadGl::tex_coord(&mut self.quad, s, t) }
    fn vertex(&mut self, x: i32, y: i32) { shine_launcher::rendogl_abi::quad::QuadGl::vertex(&mut self.quad, x, y) }
    fn end(&mut self) { shine_launcher::rendogl_abi::quad::QuadGl::end(&mut self.quad) }
}

impl shine_launcher::renderer::formats::effector::CursorDrawGl for GlCursor {
    fn texture_2d(&mut self, enabled: bool) { unsafe { (if enabled { self.enable } else { self.disable })(0x0de1) } }
    fn bind_texture_2d(&mut self, texture: u32) { unsafe { (self.bind)(0x0de1, texture) } }
    fn color_rgba(&mut self, rgba: [u8; 4]) { unsafe { (self.color)(rgba[0], rgba[1], rgba[2], rgba[3]) } }
}

#[derive(Clone, Copy)]
struct GlUiQuad {
    enable: unsafe extern "system" fn(u32),
    disable: unsafe extern "system" fn(u32),
    blend_func: unsafe extern "system" fn(u32, u32),
    bind: unsafe extern "system" fn(u32, u32),
    color: unsafe extern "system" fn(u8, u8, u8, u8),
    begin: unsafe extern "system" fn(u32),
    tex_coord_f32: unsafe extern "system" fn(f32, f32),
    vertex_i32: unsafe extern "system" fn(i32, i32),
    end: unsafe extern "system" fn(),
}

#[derive(Clone, Copy)]
struct Cached2dGl {
    ui: GlUiQuad,
    viewport: unsafe extern "system" fn(i32, i32, i32, i32),
    scissor: unsafe extern "system" fn(i32, i32, i32, i32),
    matrix_mode: unsafe extern "system" fn(u32),
    load_identity: unsafe extern "system" fn(),
    ortho: unsafe extern "system" fn(f64, f64, f64, f64, f64, f64),
    depth_range: unsafe extern "system" fn(f64, f64),
    depth_mask: unsafe extern "system" fn(u8),
    color4f: unsafe extern "system" fn(f32, f32, f32, f32),
    get_error: unsafe extern "system" fn() -> u32,
}

impl shine_launcher::renderer::formats::effector::UiQuadGl for GlUiQuad {
    fn blend(&mut self, enabled: bool) { unsafe { (if enabled { self.enable } else { self.disable })(0x0be2) } }
    fn blend_func(&mut self, s: u32, d: u32) { unsafe { (self.blend_func)(s, d) } }
    fn depth_test(&mut self, enabled: bool) { unsafe { (if enabled { self.enable } else { self.disable })(0x0b71) } }
    fn cull_face(&mut self, _enabled: bool) { unsafe { (self.disable)(0x0b44) } }
    fn texture_2d(&mut self, enabled: bool) { unsafe { (if enabled { self.enable } else { self.disable })(0x0de1) } }
    fn bind_texture_2d(&mut self, texture: u32) { unsafe { (self.bind)(0x0de1, texture) } }
    fn color_rgba(&mut self, rgba: [u8; 4]) { unsafe { (self.color)(rgba[0], rgba[1], rgba[2], rgba[3]) } }
    fn begin(&mut self, mode: u32) { unsafe { (self.begin)(mode) } }
    fn tex_coord_f32(&mut self, s: f32, t: f32) { unsafe { (self.tex_coord_f32)(s, t) } }
    fn vertex_i32(&mut self, x: i32, y: i32) { unsafe { (self.vertex_i32)(x, y) } }
    fn end(&mut self) { unsafe { (self.end)() } }
}

impl shine_launcher::rendogl_abi::quad::QuadGl for GlUiQuad {
    fn begin(&mut self, mode: u32) { unsafe { (self.begin)(mode) } }
    fn tex_coord(&mut self, s: i32, t: i32) { unsafe { (self.tex_coord_f32)(s as f32, t as f32) } }
    fn vertex(&mut self, x: i32, y: i32) { unsafe { (self.vertex_i32)(x, y) } }
    fn end(&mut self) { unsafe { (self.end)() } }
}

struct GlPackedState<'a> {
    gl: &'a mut GlFns,
    parameter: unsafe extern "system" fn(u32, u32, f32),
    blend: unsafe extern "system" fn(u32, u32),
    alpha: unsafe extern "system" fn(u32, f32),
}

impl shine_launcher::rendogl_abi::packed_state::PackedStateGl for GlPackedState<'_> {
    fn texture_parameter(&mut self, n:u32, v:f32) { unsafe { (self.parameter)(0x0de1,n,v) } }
    fn depth_func(&mut self, n:u32) { unsafe { (self.gl.depth_func)(n) } }
    fn enable(&mut self, n:u32) { unsafe { (self.gl.enable)(n) } }
    fn disable(&mut self, n:u32) { unsafe { (self.gl.disable)(n) } }
    fn blend_func(&mut self, s:u32, d:u32) { unsafe { (self.blend)(s,d) } }
    fn depth_mask(&mut self, b:bool) { unsafe { (self.gl.depth_mask)(b as u8) } }
    fn polygon_mode(&mut self, f:u32, m:u32) { unsafe { (self.gl.polygon_mode)(f,m) } }
    fn alpha_func(&mut self, f:u32, r:f32) { unsafe { (self.alpha)(f,r) } }
    fn get_error(&mut self) -> u32 { unsafe { (self.gl.get_error)() } }
}

/// Owns the current context and its window; never move it to another thread.
/// Dropping this value tears down every acquired resource and restores any
/// display mode changed by this context.
pub struct WindowContext {
    instance: Handle,
    class_name: &'static [u8],
    registered: bool,
    window: Handle,
    dc: Handle,
    module: Handle,
    context: Handle,
    current: bool,
    make_current: Option<MakeCurrent>,
    delete_context: Option<DeleteContext>,
    get_current_context: Option<GetCurrent>,
    get_current_dc: Option<GetCurrent>,
    previous_context: Handle,
    previous_dc: Handle,
    output: *mut Handle,
    previous_output: Handle,
    published: bool,
    diagnostic_texture: u32,
    registry_textures: Vec<u32>,
    delete_texture: Option<unsafe extern "system" fn(i32, *const u32)>,
    texture_error: Option<unsafe extern "system" fn() -> u32>,
    diagnostic_draw: Option<DiagnosticDraw>,
    cached_2d_gl: Option<Cached2dGl>,
    slv_preview_list: Option<(usize, usize, u32)>,
    previous_display_mode: Option<DeviceMode>,
    _thread_bound: std::marker::PhantomData<std::rc::Rc<()>>,
}

const CLASS: &[u8] = b"ShineRustWglBootstrap\0";

impl Drop for WindowContext {
    fn drop(&mut self) {
        unsafe {
            let owns_current = self.current && self.get_current_context
                .map_or(false, |get_current| get_current() == self.context);
            if owns_current && !self.registry_textures.is_empty() {
                if let Some(delete) = self.delete_texture {
                    delete(self.registry_textures.len() as i32, self.registry_textures.as_ptr());
                }
            }
            if owns_current {
                if let Some((_, _, list_id)) = self.slv_preview_list.take() {
                    let sym = GetProcAddress(self.module, b"glDeleteLists\0".as_ptr().cast());
                    if !sym.is_null() {
                        let delete_lists: unsafe extern "system" fn(u32, i32) = std::mem::transmute(sym);
                        delete_lists(list_id, 1);
                    }
                }
            }
            if owns_current && self.diagnostic_texture != 0 {
                if let Some(delete) = self.delete_texture {
                    delete(1, &self.diagnostic_texture);
                    if self.texture_error.map_or(false, |get_error| get_error() != 0) {
                        super::log("Rust renderer: cleanup deleting diagnostic texture reported GL error");
                    } else {
                        super::log("Rust renderer: diagnostic texture deleted before context teardown");
                    }
                }
            } else if self.current && self.diagnostic_texture != 0 {
                super::log("Rust renderer: diagnostic context is no longer current; texture left to context destruction");
            }
            if owns_current {
                if let Some(make_current) = self.make_current {
                    if make_current(self.previous_dc, self.previous_context) == 0 {
                        super::log("Rust renderer: cleanup restoring previous WGL context failed");
                        if make_current(ptr::null_mut(), ptr::null_mut()) == 0 {
                            super::log("Rust renderer: cleanup clearing WGL context failed");
                        }
                    }
                }
            }
            if !self.context.is_null() {
                if let Some(delete_context) = self.delete_context {
                    if delete_context(self.context) == 0 { super::log("Rust renderer: cleanup wglDeleteContext failed"); }
                }
            }
            if !self.dc.is_null() && ReleaseDC(self.window, self.dc) == 0 { super::log("Rust renderer: cleanup ReleaseDC failed"); }
            if !self.window.is_null() && DestroyWindow(self.window) == 0 { super::log("Rust renderer: cleanup DestroyWindow failed"); }
            if let Some(ref previous) = self.previous_display_mode {
                let result = ChangeDisplaySettingsA(previous, 0);
                if result != 0 {
                    super::log(&format!("Rust renderer: failed to restore display mode: {result}"));
                } else {
                    super::log("Rust renderer: restored desktop display mode");
                }
            }
            if self.published {
                let mut current: Handle = ptr::null_mut();
                let mut count = 0usize;
                if ReadProcessMemory(GetCurrentProcess(), self.output.cast(), (&mut current as *mut Handle).cast(), 4, &mut count) != 0
                    && count == 4 && current == self.window {
                    if WriteProcessMemory(GetCurrentProcess(), self.output.cast(), (&self.previous_output as *const Handle).cast(), 4, &mut count) == 0 || count != 4 {
                        super::log("Rust renderer: cleanup restoring engine HWND failed");
                    } else {
                        super::log("Rust renderer: previous engine HWND restored");
                    }
                } else {
                    super::log("Rust renderer: cleanup did not restore changed or unreadable engine HWND");
                }
            }
            if self.registered && UnregisterClassA(self.class_name.as_ptr().cast(), self.instance) == 0 { super::log("Rust renderer: cleanup UnregisterClassA failed"); }
            if !self.module.is_null() && FreeLibrary(self.module) == 0 { super::log("Rust renderer: cleanup FreeLibrary failed"); }
        }
    }
}

impl WindowContext {
    /// Experimental Cursor submission; caller must configure projection and
    /// viewport and account for changed GL state. Not wired to engine slots.
    #[allow(dead_code)]
    pub unsafe fn draw_cursor(&mut self, texture: u32, rect: [i32; 4], color: [f32; 4]) -> Result<(), String> {
        if self.get_current_context.map_or(true, |get| get() != self.context)
            || self.get_current_dc.map_or(true, |get| get() != self.dc) {
            return Err("Cursor drawing requires the owning WGL context and DC".into());
        }
        if !self.registry_textures.contains(&texture) {
            return Err("Cursor texture is not owned by this context".into());
        }
        let symbol = |name: &'static [u8]| -> Result<*mut c_void, String> {
            let address = GetProcAddress(self.module, name.as_ptr().cast());
            if address.is_null() { Err(format!("missing GL export {}", String::from_utf8_lossy(&name[..name.len()-1]))) } else { Ok(address) }
        };
        let get_error: unsafe extern "system" fn() -> u32 = std::mem::transmute(symbol(b"glGetError\0")?);
        let mut gl = GlCursor {
            quad: GlQuad {
                begin: std::mem::transmute(symbol(b"glBegin\0")?),
                tex_coord: std::mem::transmute(symbol(b"glTexCoord2i\0")?),
                vertex: std::mem::transmute(symbol(b"glVertex2i\0")?),
                end: std::mem::transmute(symbol(b"glEnd\0")?),
            },
            enable: std::mem::transmute(symbol(b"glEnable\0")?),
            disable: std::mem::transmute(symbol(b"glDisable\0")?),
            blend_func: std::mem::transmute(symbol(b"glBlendFunc\0")?),
            bind: std::mem::transmute(symbol(b"glBindTexture\0")?),
            color: std::mem::transmute(symbol(b"glColor4ub\0")?),
        };
        let error = get_error();
        if error != 0 { return Err(format!("preexisting GL error {error:#x}")); }
        shine_launcher::renderer::formats::effector::draw_cursor(&mut gl, texture, rect, color).map_err(str::to_string)?;
        let error = get_error();
        if error != 0 { return Err(format!("Cursor draw GL error {error:#x}")); }
        Ok(())
    }

    unsafe fn ensure_2d_gl(&mut self) -> Result<Cached2dGl, String> {
        if let Some(cached) = self.cached_2d_gl {
            return Ok(cached);
        }
        let module = self.module;
        let symbol = |name: &'static [u8]| -> Result<*mut c_void, String> {
            let address = GetProcAddress(module, name.as_ptr().cast());
            if address.is_null() {
                Err(format!("missing GL export {}", String::from_utf8_lossy(&name[..name.len() - 1])))
            } else {
                Ok(address)
            }
        };
        let cached = Cached2dGl {
            ui: GlUiQuad {
                enable: std::mem::transmute(symbol(b"glEnable\0")?),
                disable: std::mem::transmute(symbol(b"glDisable\0")?),
                blend_func: std::mem::transmute(symbol(b"glBlendFunc\0")?),
                bind: std::mem::transmute(symbol(b"glBindTexture\0")?),
                color: std::mem::transmute(symbol(b"glColor4ub\0")?),
                begin: std::mem::transmute(symbol(b"glBegin\0")?),
                tex_coord_f32: std::mem::transmute(symbol(b"glTexCoord2f\0")?),
                vertex_i32: std::mem::transmute(symbol(b"glVertex2i\0")?),
                end: std::mem::transmute(symbol(b"glEnd\0")?),
            },
            viewport: std::mem::transmute(symbol(b"glViewport\0")?),
            scissor: std::mem::transmute(symbol(b"glScissor\0")?),
            matrix_mode: std::mem::transmute(symbol(b"glMatrixMode\0")?),
            load_identity: std::mem::transmute(symbol(b"glLoadIdentity\0")?),
            ortho: std::mem::transmute(symbol(b"glOrtho\0")?),
            depth_range: std::mem::transmute(symbol(b"glDepthRange\0")?),
            depth_mask: std::mem::transmute(symbol(b"glDepthMask\0")?),
            color4f: std::mem::transmute(symbol(b"glColor4f\0")?),
            get_error: std::mem::transmute(symbol(b"glGetError\0")?),
        };
        self.cached_2d_gl = Some(cached);
        Ok(cached)
    }

    pub unsafe fn set_orthographic_2d_viewport(&mut self, width: i32, height: i32) -> Result<(), String> {
        if self.get_current_context.map_or(true, |get| get() != self.context)
            || self.get_current_dc.map_or(true, |get| get() != self.dc) {
            return Err("2D viewport setup requires the owning WGL context and DC".into());
        }
        if width < 1 || height < 1 {
            return Err("invalid 2D viewport dimensions".into());
        }
        let gl = self.ensure_2d_gl()?;
        (gl.viewport)(0, 0, width, height);
        (gl.scissor)(0, 0, width, height);
        (gl.matrix_mode)(0x1701); // GL_PROJECTION
        (gl.load_identity)();
        (gl.ortho)(0.0, width as f64, height as f64, 0.0, -100000.0, 100000.0);
        (gl.matrix_mode)(0x1700); // GL_MODELVIEW
        (gl.load_identity)();
        (gl.ui.disable)(0x0b44); // GL_CULL_FACE
        (gl.ui.disable)(0x3000); // GL_CLIP_PLANE0
        (gl.ui.disable)(0x0bc0); // GL_ALPHA_TEST
        (gl.ui.disable)(0x0b50); // GL_LIGHTING
        (gl.ui.disable)(0x0b60); // GL_FOG
        let tex_envi_sym = GetProcAddress(self.module, b"glTexEnvi\0".as_ptr().cast());
        if !tex_envi_sym.is_null() {
            let tex_envi: unsafe extern "system" fn(u32, u32, i32) = std::mem::transmute(tex_envi_sym);
            tex_envi(0x2300, 0x2200, 0x2100); // GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_MODULATE
        }
        (gl.depth_range)(0.0, 0.0);
        (gl.color4f)(1.0, 1.0, 1.0, 1.0);
        Ok(())
    }

    pub unsafe fn draw_ui_quad(
        &mut self,
        texture: (u32, i32, i32),
        extra_textures: &[(u32, i32, i32)],
        eff_size: (i32, i32),
        exact_layer_uv: bool,
        state: &shine_launcher::renderer::formats::effector::ParsedUiEffector,
        quad: &shine_launcher::renderer::formats::effector::QueuedUiQuad,
        time_secs: f32,
    ) -> Result<(), String> {
        if self.get_current_context.map_or(true, |get| get() != self.context)
            || self.get_current_dc.map_or(true, |get| get() != self.dc) {
            return Err("UI quad drawing requires the owning WGL context and DC".into());
        }
        if !self.registry_textures.contains(&texture.0) {
            return Err("UI quad texture is not owned by this context".into());
        }
        for &(extra, _, _) in extra_textures {
            if extra != 0 && !self.registry_textures.contains(&extra) {
                return Err("UI quad extra layer texture is not owned by this context".into());
            }
        }
        let mut gl = self.ensure_2d_gl()?.ui;
        shine_launcher::renderer::formats::effector::draw_ui_quad(
            &mut gl,
            texture,
            extra_textures,
            eff_size,
            exact_layer_uv,
            state,
            quad,
            time_secs,
        ).map_err(str::to_string)?;
        Ok(())
    }

    /// Experimental untextured SLV preview. Material and visibility handling
    /// are not implemented; caller chooses the map explicitly.
    pub unsafe fn draw_slv_preview(&mut self, screen_h: i32, vp: [i32; 4],
        fov_x: f32, fov_y: f32, cam_origin: [f32; 3], cam_angles: [f32; 3], render_time: f32,
        meshes: &[shine_launcher::renderer::formats::slv_geometry::SurfaceMesh],
        materials: &[Option<(u32, i32, i32, bool, Option<(u32, f32, [f32; 2], bool, bool)>, bool, bool, Option<f32>)>], invisible: &[bool], animated: &[bool], additive: &[Option<shine_launcher::renderer::formats::resource::FallbackWallBlend>],
        lightflow: &[Option<shine_launcher::renderer::formats::resource::VertDecay>], lightflow_maxima: &[Option<f32>], lava: &[Option<[f32; 4]>], lightmaps: &[u32]) -> Result<(), String>
    {
        if self.get_current_context.map_or(true, |get| get() != self.context)
            || self.get_current_dc.map_or(true, |get| get() != self.dc) {
            return Err("SLV preview requires the owning WGL context and DC".into());
        }
        if vp[2] <= 0 || vp[3] <= 0 { return Err("invalid SLV viewport".into()); }
        if lightmaps.iter().any(|id| !self.registry_textures.contains(id)) {
            return Err("SLV lightmap is not owned by this context".into());
        }
        if materials.iter().flatten().any(|(id, w, h, _, overlay, _, _, alpha)| !self.registry_textures.contains(id) || *w <= 0 || *h <= 0
            || alpha.is_some_and(|a| !a.is_finite() || !(0.0..=1.0).contains(&a))
            || overlay.is_some_and(|(id, alpha, scale, _, _)| !self.registry_textures.contains(&id)
                || !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) || scale.iter().any(|v| !v.is_finite()))) {
            return Err("SLV material texture is invalid or not owned by this context".into());
        }
        let gl = self.ensure_2d_gl()?;
        let symbol = |name: &'static [u8]| -> Result<*mut c_void, String> {
            let p = GetProcAddress(self.module, name.as_ptr().cast());
            if p.is_null() { Err(format!("missing GL export {:?}", name)) } else { Ok(p) }
        };
        let frustum: unsafe extern "system" fn(f64, f64, f64, f64, f64, f64) = std::mem::transmute(symbol(b"glFrustum\0")?);
        let rotate: unsafe extern "system" fn(f32, f32, f32, f32) = std::mem::transmute(symbol(b"glRotatef\0")?);
        let translate: unsafe extern "system" fn(f32, f32, f32) = std::mem::transmute(symbol(b"glTranslatef\0")?);
        let vertex: unsafe extern "system" fn(f32, f32, f32) = std::mem::transmute(symbol(b"glVertex3f\0")?);
        let texcoord: unsafe extern "system" fn(f32, f32) = std::mem::transmute(symbol(b"glTexCoord2f\0")?);
        let tex_envi: unsafe extern "system" fn(u32, u32, i32) = std::mem::transmute(symbol(b"glTexEnvi\0")?);
        let alpha_func: unsafe extern "system" fn(u32, f32) = std::mem::transmute(symbol(b"glAlphaFunc\0")?);
        let depth_func: unsafe extern "system" fn(u32) = std::mem::transmute(symbol(b"glDepthFunc\0")?);
        let clear: unsafe extern "system" fn(u32) = std::mem::transmute(symbol(b"glClear\0")?);
        let gen_lists: unsafe extern "system" fn(i32) -> u32 = std::mem::transmute(symbol(b"glGenLists\0")?);
        let new_list: unsafe extern "system" fn(u32, u32) = std::mem::transmute(symbol(b"glNewList\0")?);
        let end_list: unsafe extern "system" fn() = std::mem::transmute(symbol(b"glEndList\0")?);
        let call_list: unsafe extern "system" fn(u32) = std::mem::transmute(symbol(b"glCallList\0")?);
        let delete_lists: unsafe extern "system" fn(u32, i32) = std::mem::transmute(symbol(b"glDeleteLists\0")?);
        let get_error: unsafe extern "system" fn() -> u32 = std::mem::transmute(symbol(b"glGetError\0")?);
        let [left, right, bottom, top, near, far] = shine_launcher::renderer::projection::world_frustum(fov_x, fov_y);
        (gl.viewport)(vp[0], (screen_h - vp[1] - vp[3]).max(0), vp[2], vp[3]);
        (gl.scissor)(vp[0], (screen_h - vp[1] - vp[3]).max(0), vp[2], vp[3]);
        (gl.matrix_mode)(0x1701);
        (gl.load_identity)();
        frustum(left, right, bottom, top, near, far);
        (gl.matrix_mode)(0x1700);
        (gl.load_identity)();
        rotate(-90.0, 1.0, 0.0, 0.0);
        rotate(90.0, 0.0, 0.0, 1.0);
        rotate(-cam_angles[2], 1.0, 0.0, 0.0);
        rotate(-cam_angles[0], 0.0, 1.0, 0.0);
        rotate(-cam_angles[1], 0.0, 0.0, 1.0);
        translate(-cam_origin[0], -cam_origin[1], -cam_origin[2]);
        (gl.depth_range)(0.0, 1.0);
        (gl.depth_mask)(1);
        depth_func(0x0203);
        clear(0x0100);
        (gl.ui.enable)(0x0b71);
        (gl.ui.disable)(0x0b44);
        (gl.ui.disable)(0x0be2);
        (gl.ui.disable)(0x0de1);
        (gl.ui.disable)(0x0bc0);
        tex_envi(0x2300, 0x2200, 0x2100);
        let key = (meshes.as_ptr() as usize, meshes.len());
        let list_id = match self.slv_preview_list {
            Some((ptr_k, len_k, id)) if ptr_k == key.0 && len_k == key.1 && id != 0 => id,
            old => {
                if let Some((_, _, old_id)) = old {
                    if old_id != 0 {
                        delete_lists(old_id, 1);
                    }
                }
                let id = gen_lists(1);
                if id == 0 {
                    return Err("glGenLists returned 0".into());
                }
                new_list(id, 0x1300); // GL_COMPILE
                for mesh in meshes {
                    if invisible.get(mesh.texture_info).copied().unwrap_or(false) { continue; }
                    if additive.get(mesh.texture_info).copied().flatten().is_some() && materials.get(mesh.texture_info).is_some_and(Option::is_some) { continue; }
                    if animated.get(mesh.texture_info).copied().unwrap_or(false) { continue; }
                    let material = materials.get(mesh.texture_info).copied().flatten();
                    let lightmap = shine_launcher::renderer::formats::lightmap::surface_lightmap(mesh.lightmap, lightmaps.len())
                        .map(|index| lightmaps[index]);
                    if material.is_some_and(|(_, _, _, _, _, _, _, alpha)| alpha.is_some()) { continue; }
                    let cutout = material.is_some_and(|(_, _, _, _, _, cutout, _, _)| cutout);
                    if cutout {
                        (gl.ui.enable)(0x0bc0); // GL_ALPHA_TEST
                        alpha_func(0x0206, 0.5); // GL_GEQUAL
                    } else {
                        (gl.ui.disable)(0x0bc0);
                    }
                    if let Some((texture, _, _, _, _, _, _, _)) = material {
                        (gl.ui.enable)(0x0de1);
                        (gl.ui.bind)(0x0de1, texture);
                    } else if let Some(texture) = lightmap {
                        (gl.ui.enable)(0x0de1);
                        (gl.ui.bind)(0x0de1, texture);
                    } else {
                        (gl.ui.disable)(0x0de1);
                    }
                    (gl.ui.begin)(4);
                    for &i in &mesh.indices {
                        let v = &mesh.vertices[i as usize];
                        let identity = material.is_some_and(|(_, _, _, _, _, _, identity, _)| identity);
                        let color = shine_launcher::renderer::formats::slv_geometry::preview_wall_color(v.color, identity);
                        (gl.ui.color)(color[0], color[1], color[2], color[3]);
                        if let Some((_, w, h, _, _, _, _, _)) = material {
                            let uv = shine_launcher::renderer::formats::slv_geometry::base_texture_uv(
                                mesh.kind, mesh.uv_normalized, v.texture_uv, w as u32, h as u32).unwrap_or([0.0, 0.0]);
                            texcoord(uv[0], uv[1]);
                        } else {
                            texcoord(v.lightmap_uv[0], v.lightmap_uv[1]);
                        }
                        vertex(v.position[0], v.position[1], v.position[2]);
                    }
                    (gl.ui.end)();
                }
                (gl.ui.disable)(0x0bc0);
                (gl.ui.enable)(0x0be2);
                (gl.ui.blend_func)(0x0306, 0); // GL_DST_COLOR, GL_ZERO
                (gl.depth_mask)(0);
                depth_func(0x0202); // GL_EQUAL
                (gl.ui.color)(255, 255, 255, 255);
                for mesh in meshes {
                    if invisible.get(mesh.texture_info).copied().unwrap_or(false) { continue; }
                    if additive.get(mesh.texture_info).copied().flatten().is_some() { continue; }
                    if animated.get(mesh.texture_info).copied().unwrap_or(false) { continue; }
                    if !materials.get(mesh.texture_info).copied().flatten().is_some_and(|(_, _, _, use_lightmap, _, _, _, _)| use_lightmap) { continue; }
                    let Some(index) = shine_launcher::renderer::formats::lightmap::surface_lightmap(mesh.lightmap, lightmaps.len()) else { continue; };
                    (gl.ui.enable)(0x0de1);
                    (gl.ui.bind)(0x0de1, lightmaps[index]);
                    (gl.ui.begin)(4);
                    for &i in &mesh.indices {
                        let v = &mesh.vertices[i as usize];
                        texcoord(v.lightmap_uv[0], v.lightmap_uv[1]);
                        vertex(v.position[0], v.position[1], v.position[2]);
                    }
                    (gl.ui.end)();
                }
                (gl.ui.disable)(0x0be2);
                depth_func(0x0203);
                (gl.depth_mask)(1);
                end_list();
                self.slv_preview_list = Some((key.0, key.1, id));
                id
            }
        };
        call_list(list_id);
        // Animated diffuse layers use the current frame outside the static
        // display list. Their recognized scripts are opaque and lightmapped.
        (gl.ui.disable)(0x0be2);
        (gl.ui.disable)(0x0bc0);
        (gl.depth_mask)(1);
        depth_func(0x0203); // LEQUAL
        (gl.ui.color)(255, 255, 255, 255);
        for mesh in meshes {
            if !animated.get(mesh.texture_info).copied().unwrap_or(false)
                || invisible.get(mesh.texture_info).copied().unwrap_or(false)
                || additive.get(mesh.texture_info).copied().flatten().is_some() { continue; }
            let Some((texture, w, h, _, _, _, _, _)) = materials.get(mesh.texture_info).copied().flatten() else { continue; };
            (gl.ui.enable)(0x0de1);
            (gl.ui.bind)(0x0de1, texture);
            (gl.ui.begin)(4);
            for &i in &mesh.indices {
                let v = &mesh.vertices[i as usize];
                let uv = shine_launcher::renderer::formats::slv_geometry::base_texture_uv(
                    mesh.kind, mesh.uv_normalized, v.texture_uv, w as u32, h as u32).unwrap_or([0.0, 0.0]);
                texcoord(uv[0], uv[1]);
                vertex(v.position[0], v.position[1], v.position[2]);
            }
            (gl.ui.end)();
        }
        (gl.ui.enable)(0x0be2);
        (gl.ui.blend_func)(0x0306, 0); // DST_COLOR, ZERO
        (gl.depth_mask)(0);
        depth_func(0x0202); // EQUAL
        for mesh in meshes {
            if !animated.get(mesh.texture_info).copied().unwrap_or(false)
                || invisible.get(mesh.texture_info).copied().unwrap_or(false)
                || additive.get(mesh.texture_info).copied().flatten().is_some() { continue; }
            if !materials.get(mesh.texture_info).copied().flatten().is_some_and(|(_, _, _, lit, _, _, _, _)| lit) { continue; }
            let Some(index) = shine_launcher::renderer::formats::lightmap::surface_lightmap(mesh.lightmap, lightmaps.len()) else { continue; };
            (gl.ui.enable)(0x0de1);
            (gl.ui.bind)(0x0de1, lightmaps[index]);
            (gl.ui.begin)(4);
            for &i in &mesh.indices {
                let v = &mesh.vertices[i as usize];
                texcoord(v.lightmap_uv[0], v.lightmap_uv[1]);
                vertex(v.position[0], v.position[1], v.position[2]);
            }
            (gl.ui.end)();
        }
        // Environment coordinates depend on the current camera and therefore
        // must not be compiled into the static geometry display list.
        (gl.ui.enable)(0x0be2);
        (gl.ui.blend_func)(0x0302, 0x0303); // SRC_ALPHA, ONE_MINUS_SRC_ALPHA
        tex_envi(0x2300, 0x2200, 0x2100); // GL_TEXTURE_ENV_MODE = GL_MODULATE
        (gl.depth_mask)(0);
        depth_func(0x0202); // EQUAL
        for mesh in meshes {
            if invisible.get(mesh.texture_info).copied().unwrap_or(false) { continue; }
            let Some((_, _, _, _, Some((texture, alpha, scale, additive_overlay, turbulence)), _, _, _)) =
                materials.get(mesh.texture_info).copied().flatten() else { continue; };
            if additive_overlay {
                (gl.ui.blend_func)(1, 1); // ONE, ONE
            } else {
                (gl.ui.blend_func)(0x0302, 0x0303); // SRC_ALPHA, ONE_MINUS_SRC_ALPHA
            }
            (gl.ui.enable)(0x0de1);
            (gl.ui.bind)(0x0de1, texture);
            (gl.ui.color)(255, 255, 255, (alpha * 255.0).round() as u8);
            (gl.ui.begin)(4);
            for triangle in mesh.indices.chunks_exact(3) {
                let vertices = [ &mesh.vertices[triangle[0] as usize], &mesh.vertices[triangle[1] as usize],
                    &mesh.vertices[triangle[2] as usize] ];
                let coords = vertices.map(|v| {
                    let uv = shine_launcher::renderer::formats::slv_geometry::environment_texture_uv(
                        v.position, v.normal, cam_origin, scale)?;
                    if turbulence {
                        Some(shine_launcher::renderer::formats::slv_geometry::lighting_n04_turbulence(
                            uv, v.position, render_time).unwrap_or(uv))
                    } else { Some(uv) }
                });
                if let [Some(a), Some(b), Some(c)] = coords {
                    for (v, uv) in vertices.into_iter().zip([a, b, c]) {
                        texcoord(uv[0], uv[1]);
                        vertex(v.position[0], v.position[1], v.position[2]);
                    }
                }
            }
            (gl.ui.end)();
        }
        // Additive sequences use the current frame (or the first-frame
        // fallback), test against opaque depth, and do not write depth.
        (gl.ui.enable)(0x0be2);
        (gl.ui.blend_func)(1, 1); // GL_ONE, GL_ONE
        (gl.depth_mask)(0);
        depth_func(0x0203); // LEQUAL
        (gl.ui.color)(255, 255, 255, 255);
        for mesh in meshes {
            let Some(blend) = additive.get(mesh.texture_info).copied().flatten() else { continue; };
            if invisible.get(mesh.texture_info).copied().unwrap_or(false) { continue; }
            let source = if blend == shine_launcher::renderer::formats::resource::FallbackWallBlend::AdditiveAlpha { 0x0302 } else { 1 };
            (gl.ui.blend_func)(source, 1);
            let Some((texture, w, h, _, _, _, _, _)) = materials.get(mesh.texture_info).copied().flatten() else { continue; };
            (gl.ui.enable)(0x0de1);
            (gl.ui.bind)(0x0de1, texture);
            (gl.ui.begin)(4);
            for &i in &mesh.indices {
                let v = &mesh.vertices[i as usize];
                let uv = shine_launcher::renderer::formats::slv_geometry::base_texture_uv(
                    mesh.kind, mesh.uv_normalized, v.texture_uv, w as u32, h as u32).unwrap_or([0.0, 0.0]);
                texcoord(uv[0], uv[1]);
                vertex(v.position[0], v.position[1], v.position[2]);
            }
            (gl.ui.end)();
        }
        (gl.ui.blend_func)(0x0302, 0x0303); // restore alpha blending for glass
        // Approximate back-to-front ordering by surface center. Intersecting
        // or very large translucent surfaces still require proper sorting.
        let mut transparent = meshes.iter().enumerate().filter_map(|(mesh_index, mesh)| {
            if invisible.get(mesh.texture_info).copied().unwrap_or(false) { return None; }
            let (texture, w, h, _, _, _, _, Some(alpha)) = materials.get(mesh.texture_info).copied().flatten()? else { return None; };
            if mesh.vertices.is_empty() { return None; }
            let mut center = [0.0f64; 3];
            for v in &mesh.vertices {
                for axis in 0..3 { center[axis] += v.position[axis] as f64; }
            }
            let distance = (0..3).map(|axis| {
                let delta = center[axis] / mesh.vertices.len() as f64 - cam_origin[axis] as f64;
                delta * delta
            }).sum::<f64>();
            if !distance.is_finite() { return None; }
            let decay = lightflow.get(mesh.texture_info).copied().flatten()
                .zip(lightflow_maxima.get(mesh_index).copied().flatten());
            let tint = lava.get(mesh.texture_info).copied().flatten();
            Some((distance, mesh, texture, w, h, alpha, decay, tint))
        }).collect::<Vec<_>>();
        transparent.sort_by(|a, b| b.0.total_cmp(&a.0));
        depth_func(0x0203); // LEQUAL against opaque depth
        for (_, mesh, texture, w, h, alpha, decay, tint) in transparent {
            (gl.ui.enable)(0x0de1);
            (gl.ui.bind)(0x0de1, texture);
            let tint = tint.unwrap_or([1.0, 1.0, 1.0, alpha]);
            (gl.ui.color)((tint[0] * 255.0).round() as u8, (tint[1] * 255.0).round() as u8,
                (tint[2] * 255.0).round() as u8, (tint[3] * 255.0).round() as u8);
            (gl.ui.begin)(4);
            for &i in &mesh.indices {
                let v = &mesh.vertices[i as usize];
                if let Some((decay, max_z)) = decay {
                    let alpha = shine_launcher::renderer::formats::resource::vert_decay_alpha(decay, max_z, v.position[2]).unwrap_or(0);
                    (gl.ui.color)(255, 255, 255, alpha);
                }
                let uv = shine_launcher::renderer::formats::slv_geometry::base_texture_uv(
                    mesh.kind, mesh.uv_normalized, v.texture_uv, w as u32, h as u32).unwrap_or([0.0, 0.0]);
                let uv = if lava.get(mesh.texture_info).copied().flatten().is_some() {
                    shine_launcher::renderer::formats::resource::lava_preview_uv(uv, v.position, render_time)
                } else { uv };
                texcoord(uv[0], uv[1]);
                vertex(v.position[0], v.position[1], v.position[2]);
            }
            (gl.ui.end)();
        }
        (gl.ui.disable)(0x0be2);
        depth_func(0x0203);
        (gl.ui.disable)(0x0de1);
        (gl.ui.disable)(0x0b71);
        (gl.depth_mask)(0);
        let error = get_error();
        if error != 0 { return Err(format!("SLV preview GL error {error:#x}")); }
        Ok(())
    }

    pub unsafe fn draw_smd_3d(
        &mut self,
        screen_h: i32,
        vp: [i32; 4],
        fov_x: f32,
        fov_y: f32,
        cam_origin: [f32; 3],
        cam_angles: [f32; 3],
        ent_origin: [f32; 3],
        ent_angles: [f32; 3],
        smd: &shine_launcher::renderer::formats::smd::SmdModelData,
        gl_texture: u32,
        gl_layer1: u32,
        fire: Option<&mut shine_launcher::renderer::fire::DeskFire>,
        clear_depth: bool,
        player_skeleton: bool,
        omitted_vertex_range: Option<(usize, usize)>,
        preview_offset: [f32; 3],
        posed_vertices: Option<&[[f32; 3]]>,
        attachment_matrix: Option<&[f32; 16]>,
    ) -> Result<(), String> {
        if self.get_current_context.map_or(true, |get| get() != self.context)
            || self.get_current_dc.map_or(true, |get| get() != self.dc) {
            return Err("3D SMD drawing requires the owning WGL context and DC".into());
        }
        if (gl_texture != 0 && !self.registry_textures.contains(&gl_texture))
            || (gl_layer1 != 0 && !self.registry_textures.contains(&gl_layer1)) {
            return Err("3D SMD texture is not owned by this context".into());
        }
        let gl = self.ensure_2d_gl()?;
        let module = self.module;
        let symbol = |name: &'static [u8]| -> Result<*mut c_void, String> {
            let address = GetProcAddress(module, name.as_ptr().cast());
            if address.is_null() {
                Err(format!("missing GL export {}", String::from_utf8_lossy(&name[..name.len() - 1])))
            } else {
                Ok(address)
            }
        };
        let frustum: unsafe extern "system" fn(f64, f64, f64, f64, f64, f64) = std::mem::transmute(symbol(b"glFrustum\0")?);
        let translatef: unsafe extern "system" fn(f32, f32, f32) = std::mem::transmute(symbol(b"glTranslatef\0")?);
        let rotatef: unsafe extern "system" fn(f32, f32, f32, f32) = std::mem::transmute(symbol(b"glRotatef\0")?);
        let vertex3f: unsafe extern "system" fn(f32, f32, f32) = std::mem::transmute(symbol(b"glVertex3f\0")?);
        let depth_func: unsafe extern "system" fn(u32) = std::mem::transmute(symbol(b"glDepthFunc\0")?);
        let clear: unsafe extern "system" fn(u32) = std::mem::transmute(symbol(b"glClear\0")?);

        let vp_y = (screen_h - vp[1] - vp[3]).max(0);
        (gl.viewport)(vp[0], vp_y, vp[2], vp[3]);
        (gl.scissor)(vp[0], vp_y, vp[2], vp[3]);
        (gl.matrix_mode)(0x1701); // GL_PROJECTION
        (gl.load_identity)();
        let [left, right, bottom, top, near, far] = shine_launcher::renderer::projection::world_frustum(fov_x, fov_y);
        frustum(left, right, bottom, top, near, far);

        (gl.matrix_mode)(0x1700); // GL_MODELVIEW
        (gl.load_identity)();
        // Shine world coords: +X forward, +Y left, +Z up -> OpenGL: -Z forward, -X left, +Y up
        rotatef(-90.0, 1.0, 0.0, 0.0);
        rotatef(90.0, 0.0, 0.0, 1.0);
        rotatef(-cam_angles[2], 1.0, 0.0, 0.0);
        rotatef(-cam_angles[0], 0.0, 1.0, 0.0);
        rotatef(-cam_angles[1], 0.0, 0.0, 1.0);
        translatef(-cam_origin[0], -cam_origin[1], -cam_origin[2]);

        translatef(ent_origin[0], ent_origin[1], ent_origin[2]);
        rotatef(ent_angles[1], 0.0, 0.0, 1.0);
        rotatef(ent_angles[0], 0.0, 1.0, 0.0);
        rotatef(ent_angles[2], 1.0, 0.0, 0.0);
        if let Some(matrix) = attachment_matrix {
            let mult_matrix: unsafe extern "system" fn(*const f32) = std::mem::transmute(symbol(b"glMultMatrixf\0")?);
            mult_matrix(matrix.as_ptr());
        }
        translatef(preview_offset[0], preview_offset[1], preview_offset[2]);
        let show_skeleton = player_skeleton && smd.skeleton.is_some()
            && std::env::var_os("SHINE_SMD_SKELETON").is_some_and(|v| v == "1");
        // Skeleton positions have already been converted to the renderer's
        // model coordinates. The mesh's additional rotation lies them on their side.
        if !show_skeleton && !smd.rigid_player_preview {
            rotatef(-90.0, 1.0, 0.0, 0.0);
        }
        let desk_logo = smd.default_effector.eq_ignore_ascii_case(b"desk_modef");

        (gl.depth_range)(0.0, 1.0);
        (gl.depth_mask)(1);
        depth_func(0x0203); // GL_LEQUAL
        if clear_depth {
            clear(0x0100); // GL_DEPTH_BUFFER_BIT
        }
        (gl.ui.enable)(0x0b71); // GL_DEPTH_TEST
        (gl.ui.disable)(0x0b44); // GL_CULL_FACE
        (gl.ui.disable)(0x0be2); // GL_BLEND
        (gl.ui.color)(255, 255, 255, 255);
        if gl_texture != 0 {
            (gl.ui.enable)(0x0de1);
            (gl.ui.bind)(0x0de1, gl_texture);
            if let Some(fire) = fire {
                static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
                let frame = (START.get_or_init(std::time::Instant::now).elapsed().as_secs_f32() * 25.0) as u32;
                let pixels = fire.advance(frame);
                let sub_image: unsafe extern "system" fn(u32, i32, i32, i32, i32, i32, u32, u32, *const c_void) =
                    std::mem::transmute(symbol(b"glTexSubImage2D\0")?);
                sub_image(0x0de1, 0, 0, 0, 128, 128, 0x1908, 0x1401, pixels.as_ptr().cast());
            }
        } else {
            (gl.ui.disable)(0x0de1);
        }

        let emit_smd_tris = |uv_scale: f32| {
            (gl.ui.begin)(4); // GL_TRIANGLES
            for (vi, ti) in &smd.faces {
                if omitted_vertex_range.is_some_and(|range|
                    shine_launcher::renderer::formats::smd::face_in_vertex_range(*vi, range)) { continue; }
                for corner in 0..3 {
                    let tc = smd.texcoords.get(ti[corner] as usize).copied().unwrap_or([0.0, 0.0]);
                    let v = posed_vertices.unwrap_or(&smd.vertices).get(vi[corner] as usize).copied().unwrap_or([0.0, 0.0, 0.0]);
                    (gl.ui.tex_coord_f32)(tc[0] * uv_scale, tc[1] * uv_scale);
                    vertex3f(v[0], v[1], v[2]);
                }
            }
            (gl.ui.end)();
        };
        if show_skeleton {
            if let Some(skeleton) = &smd.skeleton {
                let point_size: unsafe extern "system" fn(f32) = std::mem::transmute(symbol(b"glPointSize\0")?);
                (gl.ui.disable)(0x0de1);
                (gl.ui.disable)(0x0bc0);
                (gl.ui.color)(255, 220, 32, 255);
                (gl.ui.begin)(1); // GL_LINES
                for &(a, b) in &skeleton.edges {
                    for p in [skeleton.positions[a], skeleton.positions[b]] {
                        vertex3f(p[0], p[1], p[2]);
                    }
                }
                (gl.ui.end)();
                (gl.ui.color)(255, 64, 32, 255);
                point_size(4.0);
                (gl.ui.begin)(0); // GL_POINTS
                for p in &skeleton.positions { vertex3f(p[0], p[1], p[2]); }
                (gl.ui.end)();
                point_size(1.0);
            } else {
                emit_smd_tris(if desk_logo { 4.0 } else { 1.0 });
            }
        } else {
            emit_smd_tris(if desk_logo { 4.0 } else { 1.0 });
        }
        if !show_skeleton && gl_layer1 != 0 {
            (gl.ui.enable)(0x0be2); // GL_BLEND
            (gl.ui.blend_func)(0x0302, 0x0303); // SRC_ALPHA, ONE_MINUS_SRC_ALPHA
            (gl.ui.enable)(0x0de1);
            (gl.ui.bind)(0x0de1, gl_layer1);
            emit_smd_tris(1.0);
            (gl.ui.disable)(0x0be2);
        }
        (gl.ui.bind)(0x0de1, 0);
        (gl.ui.disable)(0x0b71);
        (gl.depth_mask)(0);
        let get_error: unsafe extern "system" fn() -> u32 = std::mem::transmute(symbol(b"glGetError\0")?);
        let err = get_error();
        if err != 0 {
            return Err(format!("draw_smd_3d GL error {err:#x}"));
        }
        Ok(())
    }

    /// Draw using the already bound texture, leaving color untouched.
    pub unsafe fn draw_bound_texture_quad_2d(
        &mut self, x: i32, y: i32, width: i32, height: i32, flags: u32,
    ) -> Result<(), String> {
        if self.get_current_context.map_or(true, |get| get() != self.context)
            || self.get_current_dc.map_or(true, |get| get() != self.dc) {
            return Err("bound 2D quad requires the owning WGL context and DC".into());
        }
        let gl = self.ensure_2d_gl()?;
        (gl.ui.disable)(0x0b44);
        (gl.ui.disable)(0x0b71);
        (gl.ui.disable)(0x0bc0);
        (gl.ui.disable)(0x0b50);
        (gl.ui.disable)(0x0b60);
        (gl.ui.enable)(0x0de1);
        if flags & 1 != 0 {
            (gl.ui.enable)(0x0be2);
            (gl.ui.blend_func)(0x0302, 0x0303);
        } else {
            (gl.ui.disable)(0x0be2);
        }
        (gl.depth_mask)(0);
        let mut ui = gl.ui;
        shine_launcher::rendogl_abi::quad::draw_bound_quad_geometry(&mut ui, x, y, width, height);
        (gl.ui.bind)(0x0de1, 0);
        let error = (gl.get_error)();
        if error != 0 { return Err(format!("bound 2D quad GL error {error:#x}")); }
        Ok(())
    }

    pub unsafe fn draw_texture_quad_2d(
        &mut self,
        gl_texture: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> Result<(), String> {
        if self.get_current_context.map_or(true, |get| get() != self.context)
            || self.get_current_dc.map_or(true, |get| get() != self.dc) {
            return Err("2D texture quad drawing requires the owning WGL context and DC".into());
        }
        if !self.registry_textures.contains(&gl_texture) {
            return Err("2D texture quad texture is not owned by this context".into());
        }
        let gl = self.ensure_2d_gl()?;
        (gl.ui.disable)(0x0b44); // GL_CULL_FACE
        (gl.ui.disable)(0x0b71); // GL_DEPTH_TEST
        (gl.ui.disable)(0x0bc0); // GL_ALPHA_TEST
        (gl.ui.disable)(0x0b50); // GL_LIGHTING
        (gl.ui.disable)(0x0b60); // GL_FOG
        (gl.ui.enable)(0x0de1); // GL_TEXTURE_2D
        if (flags & 1) != 0 {
            (gl.ui.enable)(0x0be2); // GL_BLEND
            (gl.ui.blend_func)(0x0302, 0x0303);
        } else {
            (gl.ui.disable)(0x0be2);
        }
        (gl.depth_mask)(0);
        (gl.ui.color)(255, 255, 255, 255);
        (gl.ui.bind)(0x0de1, gl_texture);
        (gl.ui.begin)(7); // GL_QUADS
        (gl.ui.tex_coord_f32)(0.0, 0.0);
        (gl.ui.vertex_i32)(x, y);
        (gl.ui.tex_coord_f32)(1.0, 0.0);
        (gl.ui.vertex_i32)(x + width, y);
        (gl.ui.tex_coord_f32)(1.0, 1.0);
        (gl.ui.vertex_i32)(x + width, y + height);
        (gl.ui.tex_coord_f32)(0.0, 1.0);
        (gl.ui.vertex_i32)(x, y + height);
        (gl.ui.end)();
        (gl.ui.bind)(0x0de1, 0);
        let error = (gl.get_error)();
        if error != 0 { return Err(format!("2D texture quad GL error {error:#x}")); }
        Ok(())
    }

    pub unsafe fn draw_texture_subrect_2d(
        &mut self,
        gl_texture: u32,
        dst: [i32; 4],
        uv: [f32; 4],
        rgba: [f32; 4],
        blend: bool,
    ) -> Result<(), String> {
        if self.get_current_context.map_or(true, |get| get() != self.context)
            || self.get_current_dc.map_or(true, |get| get() != self.dc) {
            return Err("2D texture subrect drawing requires the owning WGL context and DC".into());
        }
        if !self.registry_textures.contains(&gl_texture) {
            return Err("2D texture subrect texture is not owned by this context".into());
        }
        let gl = self.ensure_2d_gl()?;
        (gl.ui.disable)(0x0b44); // GL_CULL_FACE
        (gl.ui.disable)(0x0b71); // GL_DEPTH_TEST
        (gl.ui.disable)(0x0bc0); // GL_ALPHA_TEST
        (gl.ui.disable)(0x0b50); // GL_LIGHTING
        (gl.ui.disable)(0x0b60); // GL_FOG
        (gl.ui.enable)(0x0de1); // GL_TEXTURE_2D
        if blend {
            (gl.ui.enable)(0x0be2); // GL_BLEND
            (gl.ui.blend_func)(0x0302, 0x0303);
        } else {
            (gl.ui.disable)(0x0be2);
        }
        (gl.depth_mask)(0);
        let to_u8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        (gl.ui.color)(to_u8(rgba[0]), to_u8(rgba[1]), to_u8(rgba[2]), to_u8(rgba[3]));
        (gl.ui.bind)(0x0de1, gl_texture);
        (gl.ui.begin)(7); // GL_QUADS
        (gl.ui.tex_coord_f32)(uv[0], uv[1]);
        (gl.ui.vertex_i32)(dst[0], dst[1]);
        (gl.ui.tex_coord_f32)(uv[2], uv[1]);
        (gl.ui.vertex_i32)(dst[0] + dst[2], dst[1]);
        (gl.ui.tex_coord_f32)(uv[2], uv[3]);
        (gl.ui.vertex_i32)(dst[0] + dst[2], dst[1] + dst[3]);
        (gl.ui.tex_coord_f32)(uv[0], uv[3]);
        (gl.ui.vertex_i32)(dst[0], dst[1] + dst[3]);
        (gl.ui.end)();
        (gl.ui.bind)(0x0de1, 0);
        (gl.ui.color)(255, 255, 255, 255);
        let error = (gl.get_error)();
        if error != 0 { return Err(format!("2D texture subrect GL error {error:#x}")); }
        Ok(())
    }

    pub unsafe fn clear_buffers(&mut self, r: f32, g: f32, b: f32, a: f32, mask: u32) -> Result<(), String> {
        if self.get_current_context.map_or(true, |get| get() != self.context)
            || self.get_current_dc.map_or(true, |get| get() != self.dc) {
            return Err("clear_buffers requires the owning WGL context and DC".into());
        }
        let symbol = |name: &'static [u8]| -> Result<*mut c_void, String> {
            let address = GetProcAddress(self.module, name.as_ptr().cast());
            if address.is_null() { Err(format!("missing GL export {}", String::from_utf8_lossy(&name[..name.len()-1]))) } else { Ok(address) }
        };
        let clear_color: unsafe extern "system" fn(f32, f32, f32, f32) = std::mem::transmute(symbol(b"glClearColor\0")?);
        let clear: unsafe extern "system" fn(u32) = std::mem::transmute(symbol(b"glClear\0")?);
        let get_error: unsafe extern "system" fn() -> u32 = std::mem::transmute(symbol(b"glGetError\0")?);
        let prior = get_error();
        if prior != 0 { return Err(format!("preexisting GL error {prior:#x}")); }
        clear_color(r, g, b, a);
        let mut gl_mask = 0u32;
        if mask & 1 != 0 { gl_mask |= 0x4000; }
        if mask & 2 != 0 { gl_mask |= 0x0100; }
        if gl_mask != 0 {
            clear(gl_mask);
        }
        let error = get_error();
        if error != 0 { return Err(format!("clear_buffers GL error {error:#x}")); }
        Ok(())
    }

    pub unsafe fn delete_registry_textures(&mut self, textures: &[u32]) -> Result<(), String> {
        if self.get_current_context.map_or(true, |get| get() != self.context)
            || self.get_current_dc.map_or(true, |get| get() != self.dc) {
            return Err("texture deletion requires the owning WGL context and DC".into());
        }
        if textures.iter().any(|texture| !self.registry_textures.contains(texture)) {
            return Err("texture deletion requested an unowned texture".into());
        }
        let delete = self.delete_texture.ok_or("missing texture deletion function")?;
        let get_error = self.texture_error.ok_or("missing texture error function")?;
        let prior = get_error();
        if prior != 0 { return Err(format!("preexisting GL error {prior:#x}")); }
        delete(textures.len() as i32, textures.as_ptr());
        let error = get_error();
        if error != 0 { return Err(format!("texture deletion GL error {error:#x}")); }
        self.registry_textures.retain(|texture| !textures.contains(texture));
        Ok(())
    }

    /// Upload a standalone RGBA level on the owning context. This deliberately
    /// uses linear non-mipmapped filtering; it is not the full DLL upload path.
    pub unsafe fn upload_registry_texture(&mut self, source: &shine_launcher::renderer::formats::resource::ArchivedTexture) -> Result<u32, String> {
        if self.get_current_context.map_or(true, |get| get() != self.context)
            || self.get_current_dc.map_or(true, |get| get() != self.dc) {
            return Err("texture upload requires the owning WGL context and DC".into());
        }
        let expected = (source.width as usize).checked_mul(source.height as usize).ok_or("texture size overflow")?;
        if expected != source.pixels.len() || source.width > i32::MAX as u32 || source.height > i32::MAX as u32 {
            return Err("invalid texture dimensions".into());
        }
        let symbol = |name: &'static [u8]| -> Result<*mut c_void, String> {
            let address = GetProcAddress(self.module, name.as_ptr().cast());
            if address.is_null() { Err(format!("missing GL export {}", String::from_utf8_lossy(&name[..name.len()-1]))) } else { Ok(address) }
        };
        let gen_textures: unsafe extern "system" fn(i32, *mut u32) = std::mem::transmute(symbol(b"glGenTextures\0")?);
        let bind: unsafe extern "system" fn(u32, u32) = std::mem::transmute(symbol(b"glBindTexture\0")?);
        let parameter: unsafe extern "system" fn(u32, u32, i32) = std::mem::transmute(symbol(b"glTexParameteri\0")?);
        let image: unsafe extern "system" fn(u32, i32, i32, i32, i32, i32, u32, u32, *const c_void) =
            std::mem::transmute(symbol(b"glTexImage2D\0")?);
        let get_integer: unsafe extern "system" fn(u32, *mut i32) = std::mem::transmute(symbol(b"glGetIntegerv\0")?);
        let get_error: unsafe extern "system" fn() -> u32 = std::mem::transmute(symbol(b"glGetError\0")?);
        let delete = self.delete_texture.ok_or("missing texture deletion function")?;
        let prior_error = get_error();
        if prior_error != 0 { return Err(format!("preexisting GL error {prior_error:#x}")); }
        let mut previous = 0i32;
        get_integer(0x8069, &mut previous);
        let mut texture = 0u32;
        gen_textures(1, &mut texture);
        if texture == 0 { return Err("glGenTextures returned zero".into()); }
        bind(0x0de1, texture);
        parameter(0x0de1, 0x2801, 0x2601);
        parameter(0x0de1, 0x2800, 0x2601);
        image(0x0de1, 0, 0x1908, source.width as i32, source.height as i32,
            0, 0x1908, 0x1401, source.pixels.as_ptr().cast());
        let error = get_error();
        bind(0x0de1, previous as u32);
        let restore_error = get_error();
        if error != 0 || restore_error != 0 {
            delete(1, &texture);
            return Err(format!("texture upload GL error {error:#x}, binding restore error {restore_error:#x}"));
        }
        self.registry_textures.push(texture);
        Ok(texture)
    }

    pub unsafe fn update_registry_texture(
        &mut self,
        handle: u32,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Result<(), String> {
        if self.get_current_context.map_or(true, |get| get() != self.context)
            || self.get_current_dc.map_or(true, |get| get() != self.dc)
        {
            return Err("texture update requires the owning WGL context and DC".into());
        }
        if rgba.len() != (width as usize) * (height as usize) * 4 {
            return Err("invalid RGBA buffer length".into());
        }
        let symbol = |name: &'static [u8]| -> Result<*mut c_void, String> {
            let address = GetProcAddress(self.module, name.as_ptr().cast());
            if address.is_null() {
                Err(format!(
                    "missing GL export {}",
                    String::from_utf8_lossy(&name[..name.len() - 1])
                ))
            } else {
                Ok(address)
            }
        };
        let bind: unsafe extern "system" fn(u32, u32) = std::mem::transmute(symbol(b"glBindTexture\0")?);
        let image: unsafe extern "system" fn(u32, i32, i32, i32, i32, i32, u32, u32, *const c_void) =
            std::mem::transmute(symbol(b"glTexImage2D\0")?);
        let get_integer: unsafe extern "system" fn(u32, *mut i32) =
            std::mem::transmute(symbol(b"glGetIntegerv\0")?);
        let mut previous = 0i32;
        get_integer(0x8069, &mut previous);
        bind(0x0de1, handle);
        image(
            0x0de1,
            0,
            0x1908,
            width as i32,
            height as i32,
            0,
            0x1908,
            0x1401,
            rgba.as_ptr().cast(),
        );
        bind(0x0de1, previous as u32);
        Ok(())
    }

    /// Checked update for renderer-owned procedural textures. Keep a failed
    /// update from silently replacing a texture outside this context's registry.
    pub unsafe fn update_procedural_texture(&mut self, handle: u32, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
        if self.get_current_context.map_or(true, |get| get() != self.context)
            || self.get_current_dc.map_or(true, |get| get() != self.dc) {
            return Err("procedural texture update requires the owning WGL context and DC".into());
        }
        if !self.registry_textures.contains(&handle) {
            return Err("procedural texture is not owned by this context".into());
        }
        let expected = (width as usize).checked_mul(height as usize).and_then(|n| n.checked_mul(4))
            .ok_or("procedural texture size overflow")?;
        if width == 0 || height == 0 || width > i32::MAX as u32 || height > i32::MAX as u32 || rgba.len() != expected {
            return Err("invalid procedural texture dimensions".into());
        }
        let get_error = self.texture_error.ok_or("missing texture error function")?;
        let prior = get_error();
        if prior != 0 { return Err(format!("preexisting GL error {prior:#x}")); }
        self.update_registry_texture(handle, width, height, rgba)?;
        let error = get_error();
        if error != 0 { return Err(format!("procedural texture update GL error {error:#x}")); }
        Ok(())
    }

    pub unsafe fn delete_registry_texture(&mut self, handle: u32) {
        if handle != 0 {
            if let Some(delete) = self.delete_texture {
                delete(1, &handle);
            }
        }
    }

    /// Deliberately incomplete engine experiment: render the retained
    /// diagnostic texture, not the engine's scene.
    pub unsafe fn experimental_begin_frame(&mut self, separation: f32) -> Result<(), String> {
        if self.get_current_context.map_or(true, |get| get() != self.context)
            || self.get_current_dc.map_or(true, |get| get() != self.dc) {
            return Err("engine frame entered on a different WGL context or DC".into());
        }
        let (draw_buffer_fn, clear_fn, width, height) = {
            let draw = self.diagnostic_draw.as_mut().ok_or("missing diagnostic draw state")?;
            (draw.draw_buffer, draw.clear, draw.width, draw.height)
        };
        (draw_buffer_fn)(shine_launcher::renderer::frame::draw_buffer(separation, b"GL_BACK"));
        self.set_orthographic_2d_viewport(width, height)?;
        (clear_fn)(0x4100);
        Ok(())
    }

    pub unsafe fn experimental_end_frame(&mut self) -> Result<(), String> {
        if self.get_current_context.map_or(true, |get| get() != self.context)
            || self.get_current_dc.map_or(true, |get| get() != self.dc) {
            return Err("engine frame ended on a different WGL context or DC".into());
        }
        if SwapBuffers(self.dc) == 0 { return Err(format!("SwapBuffers failed: {}", GetLastError())); }
        Ok(())
    }

    /// Isolated diagnostic: create a second context while this one is current,
    /// destroy it, and verify both the original context and DC were restored.
    pub unsafe fn test_nested_context_restore(&mut self, filter: &str) -> Result<(), String> {
        let current = self.get_current_context.ok_or("missing wglGetCurrentContext")?;
        let current_dc = self.get_current_dc.ok_or("missing wglGetCurrentDC")?;
        if current() != self.context || current_dc() != self.dc {
            return Err("outer diagnostic context is not current".into());
        }
        let (nested, _) = probe_with_class(64, 64, 32, 24, 8, 8, None, filter, false, false, false,
            b"ShineRustWglNestedDiagnostic\0", None)?;
        if current() != nested.context || current_dc() != nested.dc {
            return Err("nested diagnostic context is not current".into());
        }
        drop(nested);
        if current() != self.context || current_dc() != self.dc {
            return Err("nested diagnostic failed to restore outer context and DC".into());
        }
        super::log("Rust renderer: nested WGL context restored previous context and DC");
        Ok(())
    }

    /// Render and present repeated diagnostic frames while the same GL
    /// context and texture stay alive. Not an engine BeginFrame/EndFrame.
    pub unsafe fn present_diagnostic(&mut self, milliseconds: u32) -> Result<(), String> {
        let start = GetTickCount();
        let mut frames = 0u32;
        while GetTickCount().wrapping_sub(start) < milliseconds {
            let mut message: Message = std::mem::zeroed();
            while PeekMessageA(&mut message, ptr::null_mut(), 0, 0, 1) != 0 {
                if message.message == 0x0012 || (message.window == self.window && message.message == 0x0010) {
                    super::log(&format!("Rust renderer: diagnostic presented {frames} frames"));
                    return Ok(()); // WM_QUIT / WM_CLOSE; owner destroys window.
                }
                TranslateMessage(&message);
                DispatchMessageA(&message);
            }
            if self.get_current_context.map_or(true, |get_current| get_current() != self.context)
                || self.get_current_dc.map_or(true, |get_dc| get_dc() != self.dc) {
                return Err("diagnostic WGL context or device context is no longer current".into());
            }
            let draw = self.diagnostic_draw.as_mut().ok_or("missing diagnostic draw state")?;
            // Exercise the non-stereo, back-buffer decisions from the DLL's
            // frame methods; the rest of those methods is not implemented.
            let configured_buffer = b"GL_BACK";
            (draw.draw_buffer)(shine_launcher::renderer::frame::draw_buffer(0.0, configured_buffer));
            (draw.bind)(0x0de1, self.diagnostic_texture);
            (draw.clear)(0x4000);
            // A moving quad demonstrates multiple distinct frames rather than
            // repeatedly swapping an unchanged back buffer.
            let offset = ((GetTickCount().wrapping_sub(start) % 2000) as i32 * (draw.width / 2)) / 2000;
            shine_launcher::rendogl_abi::quad::draw_bound_quad_geometry(
                &mut draw.quad, offset, draw.height / 4, draw.width / 4, draw.height / 2);
            let error = (draw.get_error)();
            if error != 0 { return Err(format!("diagnostic frame GL error {error:#x}")); }
            if shine_launcher::renderer::frame::should_swap(configured_buffer)
                && SwapBuffers(self.dc) == 0 {
                return Err(format!("SwapBuffers failed: {}", GetLastError()));
            }
            frames += 1;
            Sleep(33);
        }
        super::log(&format!("Rust renderer: diagnostic presented {frames} frames"));
        Ok(())
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> Handle;
    fn ReadProcessMemory(process: Handle, address: *const c_void, buffer: *mut c_void, size: usize, read: *mut usize) -> i32;
    fn WriteProcessMemory(process: Handle, address: *mut c_void, buffer: *const c_void, size: usize, written: *mut usize) -> i32;
}

pub struct EngineWindow {
    pub instance: Handle,
    pub procedure: usize,
    pub output: *mut Handle,
    pub title: Vec<u8>,
    pub x: i32,
    pub y: i32,
}

pub unsafe fn synthetic_engine_window(output: *mut Handle) -> EngineWindow {
    EngineWindow {
        instance: GetModuleHandleA(ptr::null()), procedure: window_proc as *const () as usize,
        output, title: b"Synthetic engine window\0".to_vec(), x: 20, y: 30,
    }
}

pub unsafe fn desktop_dimensions() -> Result<(i32, i32), String> {
    let mut mode: DeviceMode = std::mem::zeroed();
    mode.size = std::mem::size_of::<DeviceMode>() as u16;
    if EnumDisplaySettingsA(ptr::null(), u32::MAX, &mut mode) == 0 {
        return Err(format!("cannot query current display mode: {}", GetLastError()));
    }
    if mode.width == 0 || mode.height == 0 || mode.width > i32::MAX as u32 || mode.height > i32::MAX as u32 {
        return Err("invalid current desktop dimensions".into());
    }
    Ok((mode.width as i32, mode.height as i32))
}

/// Returns the live resource owner. Engine HWND publication is restored when
/// the owner is dropped. Visible engine windows are experimental.
pub unsafe fn probe(width: i32, height: i32, color: u8, depth: u8, alpha: u8, stencil: u8, engine: Option<EngineWindow>, filter: &str, visible: bool, fullscreen: bool, borderless: bool, startup_sources: Option<&shine_launcher::renderer::formats::resource::StartupTextureSources>) -> Result<(WindowContext, String), String> {
    probe_with_class(width, height, color, depth, alpha, stencil, engine, filter, visible, fullscreen, borderless, CLASS, startup_sources)
}

unsafe fn probe_with_class(width: i32, height: i32, color: u8, depth: u8, alpha: u8, stencil: u8, engine: Option<EngineWindow>, filter: &str, visible: bool, fullscreen: bool, borderless: bool, class_name: &'static [u8], startup_sources: Option<&shine_launcher::renderer::formats::resource::StartupTextureSources>) -> Result<(WindowContext, String), String> {
    debug_assert_eq!(std::mem::size_of::<PixelFormat>(), 40);
    debug_assert_eq!(std::mem::size_of::<DeviceMode>(), 156);
    let mut state = WindowContext {
        instance: GetModuleHandleA(ptr::null()), class_name, registered: false, window: ptr::null_mut(),
        dc: ptr::null_mut(), module: ptr::null_mut(), context: ptr::null_mut(), current: false,
        make_current: None, delete_context: None,
        get_current_context: None, get_current_dc: None,
        previous_context: ptr::null_mut(), previous_dc: ptr::null_mut(),
        output: ptr::null_mut(), previous_output: ptr::null_mut(), published: false,
        diagnostic_texture: 0, registry_textures: Vec::new(), delete_texture: None, texture_error: None, diagnostic_draw: None, cached_2d_gl: None, slv_preview_list: None, previous_display_mode: None,
        _thread_bound: std::marker::PhantomData,
    };
    if let Some(ref engine) = engine {
        if engine.instance.is_null() || engine.procedure == 0 || engine.output.is_null() {
            return Err("null engine window input".into());
        }
        state.instance = engine.instance;
        state.output = engine.output;
        let mut read = 0;
        if ReadProcessMemory(GetCurrentProcess(), state.output.cast(), (&mut state.previous_output as *mut Handle).cast(), 4, &mut read) == 0 || read != 4 {
            return Err("unreadable engine HWND output".into());
        }
    }
    if state.instance.is_null() { return Err(format!("GetModuleHandleA failed: {}", GetLastError())); }
    let class = WndClass {
        style: 0x20, proc: engine.as_ref().map_or(window_proc as WndProc, |e| std::mem::transmute(e.procedure)),
        class_extra: 0, window_extra: 0, instance: state.instance,
        icon: ptr::null_mut(), cursor: ptr::null_mut(), background: ptr::null_mut(),
        menu: ptr::null(), name: class_name.as_ptr().cast(),
    };
    if RegisterClassA(&class) == 0 { return Err(format!("RegisterClassA failed: {}", GetLastError())); }
    state.registered = true;
    let title = engine.as_ref().map_or(&b"Shine Rust WGL bootstrap\0"[..], |e| e.title.as_slice());
    let fullscreen = visible && fullscreen;
    let x = if fullscreen { 0 } else { engine.as_ref().map_or(0, |e| e.x) };
    let y = if fullscreen { 0 } else { engine.as_ref().map_or(0, |e| e.y) };
    if fullscreen && !borderless {
        if width <= 0 || height <= 0 { return Err("invalid fullscreen dimensions".into()); }
        let mut mode: DeviceMode = std::mem::zeroed();
        mode.size = std::mem::size_of::<DeviceMode>() as u16;
        let mut previous: DeviceMode = std::mem::zeroed();
        previous.size = std::mem::size_of::<DeviceMode>() as u16;
        if EnumDisplaySettingsA(ptr::null(), u32::MAX, &mut previous) == 0 { // ENUM_CURRENT_SETTINGS
            return Err(format!("cannot query current display mode: {}", GetLastError()));
        }
        mode.fields = 0x00080000 | 0x00100000 | 0x00040000; // width, height, bits per pixel
        mode.width = width as u32;
        mode.height = height as u32;
        mode.bits_per_pixel = color as u32;
        let result = ChangeDisplaySettingsA(&mode, 0x00000004); // CDS_FULLSCREEN
        if result != 0 {
            return Err(format!("fullscreen display mode {width}x{height}x{color} failed: {result}"));
        }
        state.previous_display_mode = Some(previous);
        super::log(&format!("Rust renderer: fullscreen display mode {width}x{height}x{color} activated"));
    } else if fullscreen {
        super::log(&format!("Rust renderer: borderless desktop window {width}x{height}; display mode unchanged"));
    }
    let style = if visible && !fullscreen { 0x00cf0000 } else { 0x80000000 }; // WS_OVERLAPPEDWINDOW / WS_POPUP
    let mut rect = Rect { left: 0, top: 0, right: width, bottom: height };
    if visible && !fullscreen && AdjustWindowRect(&mut rect, style, 0) == 0 {
        return Err(format!("AdjustWindowRect failed: {}", GetLastError()));
    }
    state.window = CreateWindowExA(0, class_name.as_ptr().cast(), title.as_ptr().cast(),
        style, x, y, rect.right - rect.left, rect.bottom - rect.top,
        ptr::null_mut(), ptr::null_mut(), state.instance, ptr::null_mut());
    if state.window.is_null() { return Err(format!("CreateWindowExA failed: {}", GetLastError())); }
    if visible {
        ShowWindow(state.window, if fullscreen { 5 } else { 4 }); // SW_SHOW / SW_SHOWNOACTIVATE
        UpdateWindow(state.window);
    }
    if !state.output.is_null() {
        let mut written = 0;
        if WriteProcessMemory(GetCurrentProcess(), state.output.cast(), (&state.window as *const Handle).cast(), 4, &mut written) == 0 || written != 4 {
            return Err("cannot publish engine HWND".into());
        }
        state.published = true;
        super::log("Rust renderer: temporary HWND published to engine output");
    }
    state.dc = GetDC(state.window);
    if state.dc.is_null() { return Err(format!("GetDC failed: {}", GetLastError())); }
    let mut format: PixelFormat = std::mem::zeroed();
    format.size = 40;
    format.version = 1;
    format.flags = 0x25; // DRAW_TO_WINDOW | SUPPORT_OPENGL | DOUBLEBUFFER
    format.color = color;
    format.depth = depth;
    format.alpha = alpha;
    format.stencil = stencil;
    let index = ChoosePixelFormat(state.dc, &format);
    if index == 0 { return Err(format!("ChoosePixelFormat failed: {}", GetLastError())); }
    if SetPixelFormat(state.dc, index, &format) == 0 { return Err(format!("SetPixelFormat failed: {}", GetLastError())); }
    state.module = LoadLibraryA(b"opengl32.dll\0".as_ptr().cast());
    if state.module.is_null() { return Err(format!("LoadLibraryA(opengl32.dll) failed: {}", GetLastError())); }
    let gl_module = state.module;
    let symbol = |name: &'static [u8]| -> Result<*mut c_void, String> {
        let address = GetProcAddress(gl_module, name.as_ptr().cast());
        if address.is_null() { Err(format!("missing OpenGL export {}", String::from_utf8_lossy(&name[..name.len()-1]))) }
        else { Ok(address) }
    };
    let create: unsafe extern "system" fn(Handle) -> Handle = std::mem::transmute(symbol(b"wglCreateContext\0")?);
    state.make_current = Some(std::mem::transmute(symbol(b"wglMakeCurrent\0")?));
    state.delete_context = Some(std::mem::transmute(symbol(b"wglDeleteContext\0")?));
    state.get_current_context = Some(std::mem::transmute(symbol(b"wglGetCurrentContext\0")?));
    state.get_current_dc = Some(std::mem::transmute(symbol(b"wglGetCurrentDC\0")?));
    let get_string: unsafe extern "system" fn(u32) -> *const c_char = std::mem::transmute(symbol(b"glGetString\0")?);
    state.context = create(state.dc);
    if state.context.is_null() { return Err(format!("wglCreateContext failed: {}", GetLastError())); }
    state.previous_context = state.get_current_context.unwrap()();
    state.previous_dc = state.get_current_dc.unwrap()();
    if state.make_current.unwrap()(state.dc, state.context) == 0 {
        let error = GetLastError();
        // A failed wglMakeCurrent can leave the calling thread without its
        // former context. Restore it even though this owner never became current.
        if !state.previous_context.is_null()
            && state.make_current.unwrap()(state.previous_dc, state.previous_context) == 0 {
            super::log("Rust renderer: restoring previous WGL context after failed bind failed");
        }
        return Err(format!("wglMakeCurrent failed: {error}"));
    }
    state.current = true;
    let renderer = get_string(0x1f01);
    if renderer.is_null() { return Err("glGetString(GL_RENDERER) returned null".into()); }
    let renderer = CStr::from_ptr(renderer).to_string_lossy().into_owned();
    let mut gl = GlFns {
        clear_color: std::mem::transmute(symbol(b"glClearColor\0")?),
        clear_depth: std::mem::transmute(symbol(b"glClearDepth\0")?),
        cull_face: std::mem::transmute(symbol(b"glCullFace\0")?),
        color: std::mem::transmute(symbol(b"glColor4f\0")?),
        enable: std::mem::transmute(symbol(b"glEnable\0")?),
        disable: std::mem::transmute(symbol(b"glDisable\0")?),
        shade_model: std::mem::transmute(symbol(b"glShadeModel\0")?),
        depth_func: std::mem::transmute(symbol(b"glDepthFunc\0")?),
        fog: std::mem::transmute(symbol(b"glFogf\0")?),
        enable_client_state: std::mem::transmute(symbol(b"glEnableClientState\0")?),
        polygon_mode: std::mem::transmute(symbol(b"glPolygonMode\0")?),
        depth_mask: std::mem::transmute(symbol(b"glDepthMask\0")?),
        get_error: std::mem::transmute(symbol(b"glGetError\0")?),
    };
    shine_launcher::rendogl_abi::gl_state::initialize_core_state(&mut gl)
        .map_err(|error| format!("core GL state failed: GL error {error:#x}"))?;
    let mut params = GlParameters {
        parameter: std::mem::transmute(symbol(b"glTexParameterf\0")?),
        get_error: gl.get_error,
    };
    let (min, mag) = shine_launcher::rendogl_abi::gl_state::texture_filter(filter)
        .ok_or("unsupported texture filter")?;
    shine_launcher::rendogl_abi::gl_state::initialize_texture_parameters(&mut params, filter)
        .map_err(|error| format!("texture parameter probe failed: {error}"))?;
    let get_parameter: unsafe extern "system" fn(u32, u32, *mut i32) =
        std::mem::transmute(symbol(b"glGetTexParameteriv\0")?);
    for (name, expected) in [(0x2801, min as i32), (0x2800, mag as i32), (0x2802, 0x2901), (0x2803, 0x2901)] {
        let mut actual = 0;
        get_parameter(0x0de1, name, &mut actual);
        let error = (gl.get_error)();
        if error != 0 || actual != expected {
            return Err(format!("texture parameter {name:#x}: expected {expected:#x}, got {actual:#x}, GL error {error:#x}"));
        }
    }
    super::log("Rust renderer: core GL state and configured texture parameters verified (registry, caches and extensions pending)");
    let gen_textures: unsafe extern "system" fn(i32, *mut u32) = std::mem::transmute(symbol(b"glGenTextures\0")?);
    let bind: unsafe extern "system" fn(u32, u32) = std::mem::transmute(symbol(b"glBindTexture\0")?);
    let parameter: unsafe extern "system" fn(u32, u32, i32) = std::mem::transmute(symbol(b"glTexParameteri\0")?);
    let image: unsafe extern "system" fn(u32, i32, i32, i32, i32, i32, u32, u32, *const c_void) =
        std::mem::transmute(symbol(b"glTexImage2D\0")?);
    let get_level: unsafe extern "system" fn(u32, i32, u32, *mut i32) =
        std::mem::transmute(symbol(b"glGetTexLevelParameteriv\0")?);
    let delete: unsafe extern "system" fn(i32, *const u32) = std::mem::transmute(symbol(b"glDeleteTextures\0")?);
    let viewport: unsafe extern "system" fn(i32, i32, i32, i32) = std::mem::transmute(symbol(b"glViewport\0")?);
    let scissor: unsafe extern "system" fn(i32, i32, i32, i32) = std::mem::transmute(symbol(b"glScissor\0")?);
    let matrix_mode: unsafe extern "system" fn(u32) = std::mem::transmute(symbol(b"glMatrixMode\0")?);
    let load_identity: unsafe extern "system" fn() = std::mem::transmute(symbol(b"glLoadIdentity\0")?);
    let ortho: unsafe extern "system" fn(f64, f64, f64, f64, f64, f64) = std::mem::transmute(symbol(b"glOrtho\0")?);
    let clear: unsafe extern "system" fn(u32) = std::mem::transmute(symbol(b"glClear\0")?);
    let draw_buffer: unsafe extern "system" fn(u32) = std::mem::transmute(symbol(b"glDrawBuffer\0")?);
    let blend: unsafe extern "system" fn(u32, u32) = std::mem::transmute(symbol(b"glBlendFunc\0")?);
    let alpha_func: unsafe extern "system" fn(u32, f32) = std::mem::transmute(symbol(b"glAlphaFunc\0")?);
    let read_pixels: unsafe extern "system" fn(i32, i32, i32, i32, u32, u32, *mut c_void) =
        std::mem::transmute(symbol(b"glReadPixels\0")?);
    let mut quad = GlQuad {
        begin: std::mem::transmute(symbol(b"glBegin\0")?),
        tex_coord: std::mem::transmute(symbol(b"glTexCoord2i\0")?),
        vertex: std::mem::transmute(symbol(b"glVertex2i\0")?),
        end: std::mem::transmute(symbol(b"glEnd\0")?),
    };
    let pixels = shine_launcher::renderer::fog::generate_fog_rgba();
    let mut texture = 0u32;
    gen_textures(1, &mut texture);
    if texture == 0 { return Err("glGenTextures returned zero for fog image".into()); }
    state.diagnostic_texture = texture;
    state.delete_texture = Some(delete);
    state.texture_error = Some(gl.get_error);
    if std::env::var_os("SHINE_TEST_RUST_RENDERER_VISIBLE").is_some() {
        if let Some(sources) = startup_sources {
            let uploaded = state.upload_registry_texture(&sources.white)?;
            let get_image: unsafe extern "system" fn(u32, i32, u32, u32, *mut c_void) =
                std::mem::transmute(symbol(b"glGetTexImage\0")?);
            let mut readback = vec![[0u8; 4]; sources.white.pixels.len()];
            bind(0x0de1, uploaded);
            get_image(0x0de1, 0, 0x1908, 0x1401, readback.as_mut_ptr().cast());
            let error = (gl.get_error)();
            if error != 0 || readback != sources.white.pixels {
                return Err(format!("registry texture readback mismatch or GL error {error:#x}"));
            }
            super::log("Rust renderer: experimental registry texture upload readback verified");
        }
    }
    bind(0x0de1, texture);
    // Linear filtering makes this standalone, level-zero probe complete. The
    // original texture-registry flags/filter selection are not implemented.
    parameter(0x0de1, 0x2801, 0x2601);
    parameter(0x0de1, 0x2800, 0x2601);
    let rgba: Vec<[u8; 4]> = pixels.chunks_exact(4)
        .map(|p| [p[0], p[1], p[2], p[3]]).collect();
    let levels = shine_launcher::rendogl_abi::texture::box_mip_chain(&rgba, 256, 32)
        .map_err(|error| format!("diagnostic mipmap preparation failed: {error}"))?;
    for (level, mip) in levels.iter().enumerate() {
        image(0x0de1, level as i32, 0x1908, mip.width as i32, mip.height as i32,
            0, 0x1908, 0x1401, mip.pixels.as_ptr().cast());
        let mut actual_width = 0;
        let mut actual_height = 0;
        get_level(0x0de1, level as i32, 0x1000, &mut actual_width);
        get_level(0x0de1, level as i32, 0x1001, &mut actual_height);
        let error = (gl.get_error)();
        if error != 0 || actual_width != mip.width as i32 || actual_height != mip.height as i32 {
            return Err(format!("diagnostic mipmap level {level} upload failed: GL error {error:#x}, size {actual_width}x{actual_height}"));
        }
    }
    // The DLL's rectangular chain stops at 8x1, so a mipmap minification
    // filter would make this texture incomplete. Keep GL_LINEAR for the probe.
    super::log(&format!("Rust renderer: diagnostic texture uploaded {} verified box mip levels", levels.len()));
    let mut uploaded_width = 0;
    let mut uploaded_height = 0;
    get_level(0x0de1, 0, 0x1000, &mut uploaded_width);
    get_level(0x0de1, 0, 0x1001, &mut uploaded_height);
    let error = (gl.get_error)();
    let draw_result = if error == 0 && uploaded_width == 256 && uploaded_height == 32 {
        if width < 8 || height < 8 {
            Err("drawable too small for quad probe".to_string())
        } else {
            // Exercise the DLL's 2D state, then disable blending for a simple
            // RGB readback independent of the fog texture's variable alpha.
            viewport(0, 0, width, height);
            scissor(0, 0, width, height);
            matrix_mode(0x1701); // GL_PROJECTION
            load_identity();
            ortho(0.0, width as f64, height as f64, 0.0, -100000.0, 100000.0);
            matrix_mode(0x1700); // GL_MODELVIEW
            load_identity();
            let mut packed = shine_launcher::rendogl_abi::packed_state::PackedState::from_known_state(0x10100);
            let mut state_gl = GlPackedState { gl: &mut gl, parameter: params.parameter, blend, alpha: alpha_func };
            let state_result = packed.apply(&mut state_gl, 0x10065)
                .and_then(|_| packed.apply(&mut state_gl, 0x10000));
            (gl.disable)(0x0b44); // GL_CULL_FACE
            (gl.disable)(0x0b60); // GL_FOG
            (gl.enable)(0x0de1);
            (gl.color)(1.0, 1.0, 1.0, 1.0);
            (gl.clear_color)(0.0, 0.0, 0.0, 0.0);
            clear(0x4000); // GL_COLOR_BUFFER_BIT
            shine_launcher::rendogl_abi::quad::draw_bound_quad_geometry(
                &mut quad, width / 4, height / 4, width / 2, height / 2);
            let mut center = [0u8; 4];
            let mut corner = [0u8; 4];
            read_pixels(width / 2, height / 2, 1, 1, 0x1908, 0x1401, center.as_mut_ptr().cast());
            read_pixels(0, 0, 1, 1, 0x1908, 0x1401, corner.as_mut_ptr().cast());
            let draw_error = (gl.get_error)();
            if let Err(error) = state_result {
                Err(format!("packed state probe failed: {error}"))
            } else if draw_error != 0 || center[..3].iter().any(|&v| v < 240) || corner[..3].iter().any(|&v| v > 15) {
                Err(format!("quad readback failed: center {center:?}, corner {corner:?}, GL error {draw_error:#x}"))
            } else { Ok(()) }
        }
    } else { Err("fog upload failed before draw".into()) };
    if error != 0 || uploaded_width != 256 || uploaded_height != 32 {
        return Err(format!("fog texture upload failed: GL error {error:#x}, size {uploaded_width}x{uploaded_height}"));
    }
    draw_result?;
    super::log("Rust renderer: diagnostic fog-textured quad drawn; center/corner pixels verified");
    if std::env::var_os("SHINE_TEST_RUST_RENDERER_VISIBLE").is_some() {
        let source = shine_launcher::renderer::formats::resource::ArchivedTexture {
            width: 1, height: 1, payload_format: 3,
            pixels: vec![[255, 0, 0, 255]], indexed: None, compressed: None,
        };
        let cursor_texture = state.upload_registry_texture(&source)?;
        (gl.disable)(0x0b60); // fog
        (gl.disable)(0x0bc0); // alpha test
        (gl.clear_color)(0.0, 0.0, 0.0, 0.0);
        clear(0x4000);
        state.draw_cursor(cursor_texture, [width / 4, height / 4, width / 2, height / 2],
            [1.0, 1.0, 1.0, 0.5])?;
        let mut center = [0u8; 4];
        let mut corner = [0u8; 4];
        read_pixels(width / 2, height / 2, 1, 1, 0x1908, 0x1401, center.as_mut_ptr().cast());
        read_pixels(0, 0, 1, 1, 0x1908, 0x1401, corner.as_mut_ptr().cast());
        let error = (gl.get_error)();
        if error != 0 || !(115..=140).contains(&center[0])
            || center[1] > 10 || center[2] > 10 || corner[..3].iter().any(|&v| v > 10) {
            return Err(format!("Cursor draw readback failed: center {center:?}, corner {corner:?}, GL error {error:#x}"));
        }
        super::log("Rust renderer: synthetic Cursor GL blend and quad readback verified");
        bind(0x0de1, texture);
        (gl.disable)(0x0be2); // restore diagnostic's unblended path
        (gl.color)(1.0, 1.0, 1.0, 1.0);
    }
    super::log("Rust renderer: 256x32 fog pixels uploaded to owned diagnostic texture (DLL lookup matched Wine oracle; registry pending)");
    // Either an engine-directory startup source or an explicit diagnostic
    // archive. WHITE is checked before drawing, so readback does not depend on
    // unverified orientation or arbitrary filtering.
    let startup_white = startup_sources.map(|sources| &sources.white);
    let explicit_white = if startup_white.is_none() {
        if let Some(path) = std::env::var_os("SHINE_TEST_RUST_RENDERER_T00") {
            use std::io::Read;
            const ARCHIVE_LIMIT: u64 = 32 * 1024 * 1024;
            let file = std::fs::File::open(&path)
                .map_err(|error| format!("diagnostic T00 open failed: {error}"))?;
            let mut bytes = Vec::new();
            file.take(ARCHIVE_LIMIT + 1).read_to_end(&mut bytes)
                .map_err(|error| format!("diagnostic T00 read failed: {error}"))?;
            if bytes.len() as u64 > ARCHIVE_LIMIT {
                return Err("diagnostic T00 archive exceeds size limit".into());
            }
            let archive = shine_launcher::renderer::formats::resource::ResourceArchive::parse(&bytes)
                .map_err(|error| format!("diagnostic T00 archive invalid: {error:?}"))?;
            let (_, entry) = shine_launcher::renderer::formats::resource::split_startup_texture_name(b"T00/white")
                .ok_or("invalid diagnostic texture name")?;
            Some(archive.load_texture_source(entry, 1024 * 1024)
                .map_err(|error| format!("diagnostic WHITE decode failed: {error:?}"))?
                .ok_or("diagnostic T00 has no WHITE entry")?)
        } else { None }
    } else { None };
    if let Some(white) = startup_white.or(explicit_white.as_ref()) {
        if white.width != 64 || white.height != 64 || white.pixels.len() != 64 * 64
            || white.pixels.iter().any(|pixel| *pixel != [255; 4]) {
            return Err("diagnostic WHITE is not the expected opaque 64x64 source".into());
        }
        image(0x0de1, 0, 0x1908, 64, 64, 0, 0x1908, 0x1401, white.pixels.as_ptr().cast());
        let mut actual_width = 0;
        let mut actual_height = 0;
        get_level(0x0de1, 0, 0x1000, &mut actual_width);
        get_level(0x0de1, 0, 0x1001, &mut actual_height);
        let error = (gl.get_error)();
        if error != 0 || actual_width != 64 || actual_height != 64 {
            return Err(format!("diagnostic WHITE upload failed: size {actual_width}x{actual_height}, GL error {error:#x}"));
        }
        let get_image: unsafe extern "system" fn(u32, i32, u32, u32, *mut c_void) =
            std::mem::transmute(symbol(b"glGetTexImage\0")?);
        let mut downloaded = vec![[0u8; 4]; white.pixels.len()];
        get_image(0x0de1, 0, 0x1908, 0x1401, downloaded.as_mut_ptr().cast());
        clear(0x4000);
        shine_launcher::rendogl_abi::quad::draw_bound_quad_geometry(
            &mut quad, width / 4, height / 4, width / 2, height / 2);
        let mut center = [0u8; 4];
        let mut corner = [0u8; 4];
        read_pixels(width / 2, height / 2, 1, 1, 0x1908, 0x1401, center.as_mut_ptr().cast());
        read_pixels(0, 0, 1, 1, 0x1908, 0x1401, corner.as_mut_ptr().cast());
        let error = (gl.get_error)();
        if error != 0 || downloaded != white.pixels
            || center[..3].iter().any(|&v| v < 240)
            || corner[..3].iter().any(|&v| v > 15) {
            return Err(format!("diagnostic WHITE upload/draw failed: center {center:?}, corner {corner:?}, GL error {error:#x}"));
        }
        if startup_white.is_some() {
            super::log("Rust renderer: engine-directory T00 WHITE source uploaded, texture readback matched and quad verified (not engine registry or DLL upload equivalence)");
        } else {
            super::log("Rust renderer: explicit T00 WHITE source uploaded, texture readback matched and quad verified (not engine registry or DLL upload equivalence)");
        }
    }
    if let Some(sources) = startup_sources {
        let notex = &sources.notex;
        if notex.width != 64 || notex.height != 64 || notex.pixels.len() != 64 * 64 {
            return Err("diagnostic NOTEX is not a 64x64 source".into());
        }
        parameter(0x0de1, 0x2801, 0x2600); // GL_NEAREST: deterministic source sampling.
        parameter(0x0de1, 0x2800, 0x2600);
        image(0x0de1, 0, 0x1908, 64, 64, 0, 0x1908, 0x1401, notex.pixels.as_ptr().cast());
        let mut actual_width = 0;
        let mut actual_height = 0;
        get_level(0x0de1, 0, 0x1000, &mut actual_width);
        get_level(0x0de1, 0, 0x1001, &mut actual_height);
        let error = (gl.get_error)();
        if error != 0 || actual_width != 64 || actual_height != 64 {
            return Err(format!("diagnostic NOTEX upload failed: size {actual_width}x{actual_height}, GL error {error:#x}"));
        }
        clear(0x4000);
        shine_launcher::rendogl_abi::quad::draw_bound_quad_geometry(
            &mut quad, width / 4, height / 4, width / 2, height / 2);
        let x = width / 2;
        let y = height / 2;
        let sx = ((2 * x + 1 - 2 * (width / 4)) * 64 / (2 * (width / 2))) as usize;
        let sy = ((2 * (height - 1 - y) + 1 - 2 * (height / 4)) * 64 / (2 * (height / 2))) as usize;
        let expected = notex.pixels[sy * 64 + sx];
        let mut center = [0u8; 4];
        let mut corner = [0u8; 4];
        read_pixels(x, y, 1, 1, 0x1908, 0x1401, center.as_mut_ptr().cast());
        read_pixels(0, 0, 1, 1, 0x1908, 0x1401, corner.as_mut_ptr().cast());
        let error = (gl.get_error)();
        if error != 0 || (0..3).any(|i| center[i].abs_diff(expected[i]) > 8)
            || corner[..3].iter().any(|&v| v > 15) {
            return Err(format!("diagnostic NOTEX draw failed: center {center:?}, expected {expected:?}, corner {corner:?}, GL error {error:#x}"));
        }
        super::log("Rust renderer: engine-directory T00 NOTEX source drawn; sampled source color and corner verified (not DLL quantization)");
    }
    state.diagnostic_draw = Some(DiagnosticDraw { quad, bind, clear, draw_buffer, get_error: gl.get_error, width, height });
    Ok((state, renderer))
}
