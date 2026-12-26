use super::*;
use std::sync::atomic::AtomicBool;

const LOCK: usize = 0x4bebb0;
const UNLOCK: usize = 0x4be5e8;
const RESET: usize = 0x6e9a0;
const CLIENT_SELECT: usize = 0x4beb9c;
const LOCK_SITES: [usize; 2] = [0x740df, 0x74642];
const UNLOCK_SITES: [usize; 2] = [0x74185, 0x746e8];
const RESET_SITE: usize = 0x75e91;
static BASE: AtomicPtr<u8> = AtomicPtr::new(ptr::null_mut());
static SKIPPED: AtomicBool = AtomicBool::new(false);
static FIRST_SKIP: std::sync::Once = std::sync::Once::new();

// These batches share one global vertex buffer. A three-texture layer
// regenerates UVs and switches arrays during the lock interval. Keep the
// DLL's draw dispatch intact, but skip the paired EXT calls for this batch.
unsafe extern "fastcall" fn lock_batch(count: i32) {
    let base = BASE.load(Ordering::Acquire);
    let lock = base.add(LOCK).cast::<usize>().read();
    let layers = base.add(0x5427a8).cast::<*const u8>().read();
    let skip = lock != 0
        && !layers.is_null()
        && (0..count).any(|i| layers.add(i as usize * 0x38 + 4).cast::<i32>().read() == 3);
    SKIPPED.store(skip, Ordering::Relaxed);
    if skip {
        FIRST_SKIP.call_once(|| {
            let saved = GetLastError();
            log("RendOGL skipped compiled array lock for bump batch");
            SetLastError(saved);
        });
    } else if lock != 0 {
        let invoke: unsafe extern "system" fn(i32, i32) = std::mem::transmute(lock);
        invoke(0, base.add(0x4ff4b0).cast::<i32>().read());
    }
}

unsafe extern "C" fn unlock_slot() -> usize {
    if SKIPPED.swap(false, Ordering::Relaxed) {
        0
    } else {
        BASE.load(Ordering::Acquire)
            .add(UNLOCK)
            .cast::<usize>()
            .read()
    }
}

type GlUnit = unsafe extern "system" fn(u32);
type Reset = unsafe extern "system" fn(*const c_void);

unsafe extern "system" fn reset(layer: *const c_void) {
    let base = BASE.load(Ordering::Acquire);
    let select = base.add(CLIENT_SELECT).cast::<GlUnit>().read();
    let original: Reset = std::mem::transmute(base.add(RESET));
    // The DLL changes only the server unit. Its glDisableClientState
    // must target unit 1's tangent vectors, not unit 0's base UVs.
    select(0x84c1);
    original(layer);
    select(0x84c0);
}

pub(super) unsafe fn install(renderer: Handle) -> Result<(), String> {
    verify_renderer(renderer)?;
    let base = renderer.cast::<u8>();
    let sites = [
        (LOCK_SITES[0], LOCK, lock_batch as *const ()),
        (LOCK_SITES[1], LOCK, lock_batch as *const ()),
        (UNLOCK_SITES[0], UNLOCK, unlock_slot as *const ()),
        (UNLOCK_SITES[1], UNLOCK, unlock_slot as *const ()),
        (RESET_SITE, RESET, reset as *const ()),
    ];
    for (rva, slot, _) in sites {
        let p = base.add(rva);
        let operand = p.add(1).cast::<u32>().read_unaligned();
        let valid = if rva == RESET_SITE {
            p.read() == 0xe8 && (rva as u32 + 5).wrapping_add(operand) == RESET as u32
        } else if slot == LOCK {
            let (reg, push) = if rva == LOCK_SITES[0] {
                (0x0d, 0x51)
            } else {
                (0x15, 0x52)
            };
            p.read() == 0xa1
                && operand == base.add(LOCK) as u32
                && std::slice::from_raw_parts(p.add(5), 6) == [0x85, 0xc0, 0x74, 11, 0x8b, reg]
                && p.add(11).cast::<usize>().read_unaligned() == base.add(0x4ff4b0) as usize
                && std::slice::from_raw_parts(p.add(15), 5) == [push, 0x6a, 0, 0xff, 0xd0]
        } else {
            // mov eax,[unlock]; test eax,eax. Existing NULL branch skips the call.
            p.read() == 0xa1
                && operand == base.add(slot) as u32
                && std::slice::from_raw_parts(p.add(5), 2) == [0x85, 0xc0]
        };
        if !valid {
            return Err(format!("unexpected bump state instruction at {rva:#x}"));
        }
    }
    // Both adjacent pages are in the same executable .text section.
    let start = base.add(LOCK_SITES[0]);
    let len = RESET_SITE + 5 - LOCK_SITES[0];
    let mut old = 0;
    if VirtualProtect(start.cast(), len, 0x40, &mut old) == 0 {
        return Err(format!("VirtualProtect failed: {}", GetLastError()));
    }
    BASE.store(base, Ordering::Release);
    for (rva, slot, callback) in sites {
        let mut p = base.add(rva);
        if slot == LOCK {
            // Both draw loops compare against [ebp-0x20], including hardware
            // passes whose entry_count can differ from the global layer count.
            ptr::copy_nonoverlapping([0x8b, 0x4d, 0xe0].as_ptr(), p, 3);
            ptr::write_bytes(p.add(8), 0x90, 12);
            p = p.add(3);
        }
        let delta = (callback as u32).wrapping_sub(p.add(5) as u32);
        p.write(0xe8);
        p.add(1).cast::<u32>().write_unaligned(delta);
    }
    if VirtualProtect(start.cast(), len, old, &mut 0) == 0
        || FlushInstructionCache(GetCurrentProcess(), start.cast(), len) == 0
    {
        log("fatal: could not finalize bump state fix");
        std::process::exit(1);
    }
    log("RendOGL bump state fix installed");
    Ok(())
}

pub(super) unsafe fn test_state(renderer: Handle) {
    static LOCKED: AtomicBool = AtomicBool::new(false);
    unsafe extern "system" fn lock_arrays(first: i32, count: i32) {
        assert_eq!((first, count), (0, 42));
        LOCKED.store(true, Ordering::Relaxed);
    }
    static UNIT: AtomicUsize = AtomicUsize::new(0);
    static DISABLED: AtomicUsize = AtomicUsize::new(0);
    unsafe extern "system" fn select(unit: u32) {
        UNIT.store(unit as usize, Ordering::Relaxed);
    }
    unsafe extern "system" fn disable(array: u32) {
        assert_eq!(array, 0x8078);
        DISABLED.store(UNIT.load(Ordering::Relaxed), Ordering::Relaxed);
    }
    unsafe extern "system" fn noop(_: u32) {}
    let base = renderer.cast::<u8>();
    let target = |rva: usize| {
        let p = base.add(rva);
        assert_eq!(p.read(), 0xe8);
        p.add(5)
            .wrapping_offset(p.add(1).cast::<i32>().read_unaligned() as isize)
    };
    let mut layers = [0i32; 28];
    layers[1] = 2;
    let mut slots = [
        (LOCK, lock_arrays as *const () as usize),
        (UNLOCK, 12),
        (0x4ff4b0, 42),
        (0x5427a8, layers.as_ptr() as usize),
        (CLIENT_SELECT, select as *const () as usize),
        (0x4beb98, disable as *const () as usize),
        (0x4bebbc, noop as *const () as usize),
        (0x4beba0, noop as *const () as usize),
        (0x4bebc0, noop as *const () as usize),
    ];
    for (rva, value) in &mut slots {
        ptr::swap(base.add(*rva).cast::<usize>(), value);
    }
    for (lock, unlock) in LOCK_SITES.into_iter().zip(UNLOCK_SITES) {
        assert_eq!(
            std::slice::from_raw_parts(base.add(lock), 3),
            [0x8b, 0x4d, 0xe0]
        );
        let begin: unsafe extern "fastcall" fn(i32) = std::mem::transmute(target(lock + 3));
        let end: unsafe extern "C" fn() -> usize = std::mem::transmute(target(unlock));
        for (count, active) in [(1, 2), (3, 1), (3, 2), (2, 2)] {
            layers[15] = count;
            begin(active);
            let pair = (LOCKED.swap(false, Ordering::Relaxed), end());
            let skip = count == 3 && active == 2;
            assert_eq!(pair, if skip { (false, 0) } else { (true, 12) });
        }
    }
    let cleanup: Reset = std::mem::transmute(target(RESET_SITE));
    select(0x84c0);
    cleanup(ptr::null());
    assert_eq!(DISABLED.load(Ordering::Relaxed), 0x84c1);
    assert_eq!(UNIT.load(Ordering::Relaxed), 0x84c0);
    for (rva, value) in slots {
        base.add(rva).cast::<usize>().write(value);
    }
    log("RendOGL bump array pairing and client cleanup test passed");
}
