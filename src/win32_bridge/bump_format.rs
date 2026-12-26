use super::*;

// Diagnostic only. Leave the caller's cdecl argument cleanup, combiner
// configuration and subsequent lightmap draw intact.
pub(super) unsafe fn base_only(renderer: Handle) -> Result<(), String> {
    verify_renderer(renderer)?;
    let base = renderer.cast::<u8>();
    let sites = [0x75dde, 0x75e0b, 0x75e6f];
    for rva in sites {
        let site = base.add(rva);
        if site.read() != 0xe8
            || site
                .add(5)
                .wrapping_offset(site.add(1).cast::<i32>().read_unaligned() as isize)
                != base.add(0x75f80)
            || std::slice::from_raw_parts(site.add(5), 3) != [0x83, 0xc4, 12]
        {
            return Err(format!("unexpected draw at {rva:#x}"));
        }
    }
    let start = base.add(sites[0]);
    let len = sites[2] + 5 - sites[0];
    let mut old = 0;
    if VirtualProtect(start.cast(), len, 0x40, &mut old) == 0 {
        return Err(format!("VirtualProtect failed: {}", GetLastError()));
    }
    for rva in sites {
        ptr::write_bytes(base.add(rva), 0x90, 5);
    }
    if VirtualProtect(start.cast(), len, old, &mut 0) == 0
        || FlushInstructionCache(GetCurrentProcess(), start.cast(), len) == 0
    {
        log("fatal: could not finalize bump diagnostic");
        std::process::exit(1);
    }
    log("RendOGL diagnostic: skipped DOT3 lighting draws");
    Ok(())
}

// FinalizeEffectorRenderLayers: EBP = effector, ESI = format. Replay the
// sort-order load and test; the next instruction consumes ZF.
#[unsafe(naked)]
unsafe extern "C" fn finalize() {
    std::arch::naked_asm!(
        "push ecx", "push edx", "mov ecx, ebp", "mov edx, esi",
        "call {choose}", "pop edx", "pop ecx",
        "mov eax, [ebp+24]", "test eax, eax", "ret",
        choose = sym choose,
    )
}

unsafe extern "fastcall" fn choose(effect: *mut u8, format: u32) {
    effect.add(20).cast::<u32>().write_unaligned(format);
    if effect.add(32).cast::<i32>().read_unaligned() != 1
        || effect.add(120).cast::<i32>().read_unaligned() < 1
    {
        return;
    }
    let layers = effect.add(116).cast::<*mut u8>().read_unaligned();
    if layers.is_null() || layers.add(4).cast::<i32>().read_unaligned() != 3 {
        return;
    }
    let mut result = format;
    // EmitFaceRenderElementBatch has matching normal-producing variants.
    if matches!(format, 0 | 1 | 2 | 3 | 5 | 7 | 8 | 10 | 12 | 14 | 24 | 26) {
        result |= 0x20;
    }
    let mut kind = 255;
    // Reflective materials such as EnvN03 append chrome after the lightmap.
    if effect.add(120).cast::<i32>().read_unaligned() >= 2
        && layers.add(60).cast::<i32>().read_unaligned() == 1
    {
        let diffuse = layers.cast::<*mut *mut u8>().read_unaligned().read();
        let light = layers
            .add(56)
            .cast::<*mut *mut u8>()
            .read_unaligned()
            .read();
        kind = light.add(13).read();
        // Undo the compiler's "already interleaved" optimization only
        // for the two known sources. Both draws consume UV slot zero.
        let packed = matches!(result, 0x25 | 0x27) && diffuse.add(13).read() == 6;
        // 0x2c/0x2e already source base UVs separately. Flag 0x04
        // puts the lightmap at +24, but its solo draw reads +16.
        let mixed = matches!(result, 0x2c | 0x2e);
        if kind == 6 && (mixed || (packed && light.add(14).read() != 0)) {
            if packed {
                diffuse.add(13).write(2);
            }
            light.add(13).write(1);
            result = 0x38 | (format & 2);
        }
    }
    effect.add(20).cast::<u32>().write_unaligned(result);
    static SAMPLES: AtomicUsize = AtomicUsize::new(0);
    if SAMPLES.fetch_add(1, Ordering::Relaxed) < 24 {
        let saved = GetLastError();
        let bytes = std::slice::from_raw_parts(effect.add(36), 64);
        let name = String::from_utf8_lossy(bytes.split(|b| *b == 0).next().unwrap());
        log(&format!(
            "RendOGL bump format: {name} {format:#x}->{result:#x} second_texgen={kind}"
        ));
        SetLastError(saved);
    }
}

pub(super) unsafe fn install(renderer: Handle) -> Result<(), String> {
    verify_renderer(renderer)?;
    let base = renderer.cast::<u8>();
    let site = base.add(0x3860a);
    if std::slice::from_raw_parts(site, 10)
        != [0x8b, 0x45, 0x18, 0x89, 0x75, 0x14, 0x85, 0xc0, 0x75, 7]
    {
        return Err("unexpected effector format store".into());
    }
    let mut old = 0;
    if VirtualProtect(site.cast(), 8, 0x40, &mut old) == 0 {
        return Err(format!("VirtualProtect failed: {}", GetLastError()));
    }
    site.write(0xe8);
    site.add(1)
        .cast::<u32>()
        .write_unaligned((finalize as *const () as u32).wrapping_sub(site.add(5) as u32));
    ptr::write_bytes(site.add(5), 0x90, 3);
    if VirtualProtect(site.cast(), 8, old, &mut 0) == 0
        || FlushInstructionCache(GetCurrentProcess(), site.cast(), 8) == 0
    {
        log("fatal: could not finalize bump format fix");
        std::process::exit(1);
    }
    log("RendOGL bump format fix installed");
    if std::env::var_os("SHINE_TEST_HOOKS_ONLY").as_deref() == Some(std::ffi::OsStr::new("1")) {
        test_format(base);
    }
    Ok(())
}

unsafe fn test_format(base: *mut u8) {
    let mut effect = [0usize; 76];
    let mut layers = [0usize; 42];
    let mut diffuse = [1u32, 0, 0, 6 << 8, 0, 0, 0, 0];
    let mut light = [1u32, 0, 0, 0x10600, 0, 0, 0, 0];
    let textures = [diffuse.as_mut_ptr(), light.as_mut_ptr()];
    effect[29] = layers.as_mut_ptr() as usize;
    effect[30] = 2;
    layers[0] = textures.as_ptr() as usize;
    layers[14] = textures.as_ptr().add(1) as usize;
    layers[15] = 1;
    for (media, count, input, expected) in [
        (3, 3, 7, 7),
        (1, 2, 7, 7),
        (1, 3, 0x1a, 0x3a),
        (1, 3, 7, 0x3a),
    ] {
        effect[8] = media;
        layers[1] = count;
        choose(effect.as_mut_ptr().cast(), input);
        assert_eq!(effect[5], expected);
    }
    let generate: unsafe extern "system" fn(*const usize) = std::mem::transmute(base.add(0x4a040));
    let mut vertices = [0f32; 16];
    let uv = [0.1f32, 0.2, 0.3, 0.4];
    let lm = [0.5f32, 0.6, 0.7, 0.8];
    let mut slots = [
        (0x4ff494, 32usize),
        (0x4ff498, 16),
        (0x4ff4a0, vertices.as_mut_ptr() as usize),
        (0x4ff4b0, 2),
        (0x4ff580, uv.as_ptr() as usize),
        (0x4ff584, lm.as_ptr() as usize),
    ];
    for (rva, value) in &mut slots {
        ptr::swap(base.add(*rva).cast::<usize>(), value);
    }
    for input in [7, 0xe, 0x2c, 0x2e] {
        if input != 7 {
            effect[30] = if input == 0x2c { 3 } else { 2 };
            light[3] = 6 << 8;
            layers[1] = 3;
            choose(effect.as_mut_ptr().cast(), input);
            assert_eq!(effect[5], 0x38 | (input as usize & 2));
        }
        layers[1] = 1;
        for (index, source) in [(0, uv), (14, lm)] {
            generate(layers.as_ptr().add(index));
            assert_eq!(vertices[4..6], source[..2]);
            assert_eq!(vertices[12..14], source[2..]);
        }
    }
    for (rva, value) in slots {
        base.add(rva).cast::<usize>().write(value);
    }
    log("RendOGL bump format UV handoff passed");
}
