//! Temporary, private WGL bootstrap. This is not yet the engine-owned window.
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

#[link(name = "user32")]
extern "system" {
    fn RegisterClassA(class: *const WndClass) -> u16;
    fn UnregisterClassA(name: *const c_char, instance: Handle) -> i32;
    fn CreateWindowExA(ex: u32, class: *const c_char, title: *const c_char,
        style: u32, x: i32, y: i32, width: i32, height: i32, parent: Handle,
        menu: Handle, instance: Handle, param: Handle) -> Handle;
    fn DestroyWindow(window: Handle) -> i32;
    fn DefWindowProcA(window: Handle, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn GetDC(window: Handle) -> Handle;
    fn ReleaseDC(window: Handle, dc: Handle) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn ChoosePixelFormat(dc: Handle, format: *const PixelFormat) -> i32;
    fn SetPixelFormat(dc: Handle, index: i32, format: *const PixelFormat) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleA(name: *const c_char) -> Handle;
    fn LoadLibraryA(name: *const c_char) -> Handle;
    fn FreeLibrary(module: Handle) -> i32;
    fn GetProcAddress(module: Handle, name: *const c_char) -> *mut c_void;
    fn GetLastError() -> u32;
}

unsafe extern "system" fn window_proc(window: Handle, msg: u32, wparam: usize, lparam: isize) -> isize {
    DefWindowProcA(window, msg, wparam, lparam)
}

type MakeCurrent = unsafe extern "system" fn(Handle, Handle) -> i32;
type DeleteContext = unsafe extern "system" fn(Handle) -> i32;

struct Bootstrap {
    instance: Handle,
    registered: bool,
    window: Handle,
    dc: Handle,
    module: Handle,
    context: Handle,
    current: bool,
    make_current: Option<MakeCurrent>,
    delete_context: Option<DeleteContext>,
}

const CLASS: &[u8] = b"ShineRustWglBootstrap\0";

impl Drop for Bootstrap {
    fn drop(&mut self) {
        unsafe {
            if self.current {
                if let Some(make_current) = self.make_current {
                    if make_current(ptr::null_mut(), ptr::null_mut()) == 0 { super::log("Rust renderer: cleanup wglMakeCurrent failed"); }
                }
            }
            if !self.context.is_null() {
                if let Some(delete_context) = self.delete_context {
                    if delete_context(self.context) == 0 { super::log("Rust renderer: cleanup wglDeleteContext failed"); }
                }
            }
            if !self.dc.is_null() && ReleaseDC(self.window, self.dc) == 0 { super::log("Rust renderer: cleanup ReleaseDC failed"); }
            if !self.window.is_null() && DestroyWindow(self.window) == 0 { super::log("Rust renderer: cleanup DestroyWindow failed"); }
            if self.registered && UnregisterClassA(CLASS.as_ptr().cast(), self.instance) == 0 { super::log("Rust renderer: cleanup UnregisterClassA failed"); }
            if !self.module.is_null() && FreeLibrary(self.module) == 0 { super::log("Rust renderer: cleanup FreeLibrary failed"); }
        }
    }
}

/// Returns only after the temporary context, DC, window, class and DLL reference
/// have been released. No display mode or engine HWND storage is changed.
pub unsafe fn probe(width: i32, height: i32, color: u8, depth: u8, alpha: u8, stencil: u8) -> Result<String, String> {
    debug_assert_eq!(std::mem::size_of::<PixelFormat>(), 40);
    let mut state = Bootstrap {
        instance: GetModuleHandleA(ptr::null()), registered: false, window: ptr::null_mut(),
        dc: ptr::null_mut(), module: ptr::null_mut(), context: ptr::null_mut(), current: false,
        make_current: None, delete_context: None,
    };
    if state.instance.is_null() { return Err(format!("GetModuleHandleA failed: {}", GetLastError())); }
    let class = WndClass {
        style: 0x20, proc: window_proc, class_extra: 0, window_extra: 0, instance: state.instance,
        icon: ptr::null_mut(), cursor: ptr::null_mut(), background: ptr::null_mut(),
        menu: ptr::null(), name: CLASS.as_ptr().cast(),
    };
    if RegisterClassA(&class) == 0 { return Err(format!("RegisterClassA failed: {}", GetLastError())); }
    state.registered = true;
    state.window = CreateWindowExA(0, CLASS.as_ptr().cast(), b"Shine Rust WGL bootstrap\0".as_ptr().cast(),
        0x80000000, 0, 0, width, height, ptr::null_mut(), ptr::null_mut(), state.instance, ptr::null_mut());
    if state.window.is_null() { return Err(format!("CreateWindowExA failed: {}", GetLastError())); }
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
    let symbol = |name: &'static [u8]| -> Result<*mut c_void, String> {
        let address = GetProcAddress(state.module, name.as_ptr().cast());
        if address.is_null() { Err(format!("missing OpenGL export {}", String::from_utf8_lossy(&name[..name.len()-1]))) }
        else { Ok(address) }
    };
    let create: unsafe extern "system" fn(Handle) -> Handle = std::mem::transmute(symbol(b"wglCreateContext\0")?);
    state.make_current = Some(std::mem::transmute(symbol(b"wglMakeCurrent\0")?));
    state.delete_context = Some(std::mem::transmute(symbol(b"wglDeleteContext\0")?));
    let get_string: unsafe extern "system" fn(u32) -> *const c_char = std::mem::transmute(symbol(b"glGetString\0")?);
    state.context = create(state.dc);
    if state.context.is_null() { return Err(format!("wglCreateContext failed: {}", GetLastError())); }
    if state.make_current.unwrap()(state.dc, state.context) == 0 {
        return Err(format!("wglMakeCurrent failed: {}", GetLastError()));
    }
    state.current = true;
    let renderer = get_string(0x1f01);
    if renderer.is_null() { return Err("glGetString(GL_RENDERER) returned null".into()); }
    Ok(CStr::from_ptr(renderer).to_string_lossy().into_owned())
}
