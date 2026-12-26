use super::*;

// The DLL saves ExtractTextureChannelOrRgbAverage's allocation at
// [esp+0x54] after argument cleanup, then frees it after normal upload.
// Copy it row-major into the existing grid. The original loop reads
// [esp+0x4c] (RGBA) one byte at a time and fills columns first.
unsafe extern "fastcall" fn fill(src: *const u8, grid: *const usize) {
    let width = grid.read();
    let height = grid.add(1).read();
    let dst = grid.add(2).read() as *mut u8;
    if src.is_null()
        || dst.is_null()
        || !(1..=16384).contains(&width)
        || !(1..=16384).contains(&height)
    {
        return;
    }
    ptr::copy_nonoverlapping(src, dst, width * height);
    static FIRST: std::sync::Once = std::sync::Once::new();
    FIRST.call_once(|| {
        let saved = GetLastError();
        log(&format!(
            "RendOGL extracted bump heightmap: {width}x{height}"
        ));
        SetLastError(saved);
    });
}

pub(super) unsafe fn install(renderer: Handle) -> Result<(), String> {
    verify_renderer(renderer)?;
    let site = renderer.cast::<u8>().add(0x7e1db);
    if std::slice::from_raw_parts(site, 10)
        != [0x8b, 0x4c, 0x24, 0x4c, 0x33, 0xff, 0x85, 0xdb, 0x7e, 0x31]
        || std::slice::from_raw_parts(site.add(0x35), 6) != [0x7c, 0xd3, 0x8b, 0x6c, 0x24, 0x54]
    {
        return Err("unexpected height grid loop".into());
    }
    // ECX = extracted bytes, EDX = &grid. Resume at the original EBP
    // reload. EAX/ECX/EDX are dead; the DLL reloads EDI/EBX downstream.
    let mut code = [
        0x8bu8, 0x4c, 0x24, 0x54, 0x8d, 0x54, 0x24, 0x14, 0xe8, 0, 0, 0, 0, 0xeb, 0x28,
    ];
    let delta = (fill as *const () as u32).wrapping_sub(site.add(13) as u32);
    code[9..13].copy_from_slice(&delta.to_le_bytes());
    let mut old = 0;
    if VirtualProtect(site.cast(), code.len(), 0x40, &mut old) == 0 {
        return Err(format!("VirtualProtect failed: {}", GetLastError()));
    }
    ptr::copy_nonoverlapping(code.as_ptr(), site, code.len());
    if VirtualProtect(site.cast(), code.len(), old, &mut 0) == 0
        || FlushInstructionCache(GetCurrentProcess(), site.cast(), code.len()) == 0
    {
        log("fatal: could not finalize bump height fix");
        std::process::exit(1);
    }
    log("RendOGL bump height fix installed");
    if std::env::var_os("SHINE_TEST_HOOKS_ONLY").as_deref() == Some(std::ffi::OsStr::new("1")) {
        let mut dst = [99u8; 8];
        let grid = [3usize, 2, dst.as_mut_ptr().add(1) as usize];
        let target = site
            .add(13)
            .wrapping_offset(site.add(9).cast::<i32>().read_unaligned() as isize);
        let run: unsafe extern "fastcall" fn(*const u8, *const usize) = std::mem::transmute(target);
        run([1, 2, 3, 4, 5, 6].as_ptr(), grid.as_ptr());
        assert_eq!(dst, [99, 1, 2, 3, 4, 5, 6, 99]);
        assert_eq!(site.add(15 + site.add(14).read() as usize), site.add(0x37));
        log("RendOGL bump height grid test passed");
    }
    Ok(())
}
