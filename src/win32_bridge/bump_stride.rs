use super::*;

const TEX_COORD_POINTER: usize = 0x4be724;
const BATCH_STRIDE: usize = 0x4ff494;
static RENDERER: AtomicPtr<u8> = AtomicPtr::new(ptr::null_mut());
static FIRST_DRAW: std::sync::Once = std::sync::Once::new();

type TexCoordPointer = unsafe extern "system" fn(i32, u32, i32, *const c_void);

// Only the common unit-0 call in OpenGLDrawBumpPassGeometry. Unit 1 has
// separate, padded float3 arrays. Reload the GL entry after context changes.
unsafe extern "system" fn set_bump_uv(size: i32, kind: u32, _stride: i32, uv: *const c_void) {
    let base = RENDERER.load(Ordering::Acquire);
    let stride = base.add(BATCH_STRIDE).cast::<i32>().read();
    let gl = base.add(TEX_COORD_POINTER).cast::<TexCoordPointer>().read();
    FIRST_DRAW.call_once(|| {
        let saved = GetLastError();
        let offset = base.add(0x4ff498).cast::<i32>().read();
        log(&format!(
            "RendOGL first bump UV draw: stride={stride} offset={offset}"
        ));
        SetLastError(saved);
    });
    gl(size, kind, stride, uv);
}

pub(super) unsafe fn install(renderer: Handle) -> Result<(), String> {
    verify_renderer(renderer)?;
    let base = renderer.cast::<u8>();
    let site = base.add(0x76068);
    // push 0; push GL_FLOAT; push 2; call [relocated glTexCoordPointer slot]
    if std::slice::from_raw_parts(site.sub(9), 11)
        != [0x6a, 0, 0x68, 6, 0x14, 0, 0, 0x6a, 2, 0xff, 0x15]
        || site.add(2).cast::<usize>().read_unaligned() != base.add(TEX_COORD_POINTER) as usize
    {
        return Err("bump UV instructions differ from baseline".into());
    }
    let mut patch = [0xe8, 0, 0, 0, 0, 0x90];
    let delta = (set_bump_uv as *const () as u32).wrapping_sub(site.add(5) as u32);
    patch[1..5].copy_from_slice(&delta.to_le_bytes());
    let mut old = 0;
    if VirtualProtect(site.cast(), patch.len(), 0x40, &mut old) == 0 {
        return Err(format!("VirtualProtect failed: {}", GetLastError()));
    }
    RENDERER.store(base, Ordering::Release);
    ptr::copy_nonoverlapping(patch.as_ptr(), site, patch.len());
    let mut ignored = 0;
    if VirtualProtect(site.cast(), patch.len(), old, &mut ignored) == 0
        || FlushInstructionCache(GetCurrentProcess(), site.cast(), patch.len()) == 0
    {
        log("fatal: could not finalize bump UV stride fix");
        std::process::exit(1);
    }
    log("RendOGL bump UV stride fix installed");
    Ok(())
}

// Hooks-only Wine process, before any GL initialization. Execute the actual
// patched DLL routine and intercept its GL calls, without requiring NV hardware.
pub(super) unsafe fn test_draw(renderer: Handle) {
    static UNIT: AtomicUsize = AtomicUsize::new(0);
    static UV: AtomicUsize = AtomicUsize::new(0);
    static STRIDE: AtomicI32 = AtomicI32::new(0);
    static VECTORS: AtomicUsize = AtomicUsize::new(0);
    unsafe extern "system" fn select(unit: usize) {
        UNIT.store(unit, Ordering::Relaxed);
    }
    unsafe extern "system" fn state(_: u32) {}
    unsafe extern "system" fn draw(_: u32, _: i32, _: u32, _: *const c_void) {}
    unsafe extern "system" fn coords(size: i32, kind: u32, stride: i32, p: *const c_void) {
        assert_eq!(kind, 0x1406);
        match UNIT.load(Ordering::Relaxed) {
            0x84c0 => {
                assert_eq!(size, 2);
                UV.store(p as usize, Ordering::Relaxed);
                STRIDE.store(stride, Ordering::Relaxed);
            }
            0x84c1 => {
                assert_eq!((size, stride), (3, 16));
                VECTORS.fetch_add(1, Ordering::Relaxed);
            }
            _ => panic!("unexpected client texture unit"),
        }
    }
    let base = renderer.cast::<u8>();
    let run: unsafe extern "C" fn(*const c_void, i32, i32) = std::mem::transmute(base.add(0x75f80));
    let vertices = [0u8; 80];
    let mut slots = [
        (0x4beb9c, select as *const () as usize),
        (0x4beb98, state as *const () as usize),
        (0x4bea80, state as *const () as usize),
        (0x4bebac, draw as *const () as usize),
        (TEX_COORD_POINTER, coords as *const () as usize),
        (0x4ff4a0, vertices.as_ptr() as usize),
        (BATCH_STRIDE, 0),
        (0x4ff498, 0),
    ];
    for (rva, value) in &mut slots {
        ptr::swap(base.add(*rva).cast::<usize>(), value);
    }
    for (stride, offset) in [(24, 16), (32, 16), (40, 16), (36, 28), (32, 24)] {
        base.add(BATCH_STRIDE).cast::<i32>().write(stride);
        base.add(0x4ff498).cast::<usize>().write(offset);
        for mode in 0..=4 {
            run(ptr::null(), mode, 0);
            assert_eq!(STRIDE.swap(0, Ordering::Relaxed), stride);
            assert_eq!(
                UV.load(Ordering::Relaxed),
                vertices.as_ptr().add(offset) as usize
            );
            assert_eq!(VECTORS.swap(0, Ordering::Relaxed), usize::from(mode != 0));
        }
    }
    for (rva, value) in slots {
        base.add(rva).cast::<usize>().write(value);
    }
    log("RendOGL bump UV draw test passed: 5 layouts x 5 modes");
}
