use super::*;

const GENERATE: usize = 0x4a040;
const CALLS: [usize; 2] = [0x74136, 0x74699];
const BINDS: [usize; 2] = [0x6eafa, 0x6ee20];
static BASE: AtomicPtr<u8> = AtomicPtr::new(ptr::null_mut());
static FIRST_LIMIT: std::sync::Once = std::sync::Once::new();

// GenerateAndModifyLayerTexcoords reads only the first two fields of
// OGLEffectorLayer. Leave the actual count intact for subsequent draw dispatch.
#[repr(C)]
struct LayerHeader {
    textures: *const *const u8,
    count: i32,
}

type Generate = unsafe extern "system" fn(*const LayerHeader);

unsafe extern "system" fn generate_bounded(layer: *const LayerHeader) {
    let base = BASE.load(Ordering::Acquire);
    let generate: Generate = std::mem::transmute(base.add(GENERATE));
    let stride = base.add(0x4ff494).cast::<i32>().read();
    let offset = base.add(0x4ff498).cast::<i32>().read();
    // UV set i occupies [offset + 8*i, offset + 8*i + 8). The DOT3
    // pass sources its other coordinates from separate tangent arrays.
    let capacity = stride.saturating_sub(offset).max(0) / 8;
    if (*layer).count <= capacity {
        return generate(layer);
    }
    FIRST_LIMIT.call_once(|| {
        let saved = GetLastError();
        log(&format!(
            "RendOGL bounded UV generation: layers={} slots={capacity} stride={stride} offset={offset}",
            (*layer).count
        ));
        SetLastError(saved);
    });
    generate(&LayerHeader {
        textures: (*layer).textures,
        count: capacity,
    });
}

unsafe fn call_target(site: *const u8) -> *const u8 {
    site.add(5)
        .wrapping_offset(site.add(1).cast::<i32>().read_unaligned() as isize)
}

pub(super) unsafe fn install(renderer: Handle) -> Result<(), String> {
    verify_renderer(renderer)?;
    let base = renderer.cast::<u8>();
    for rva in CALLS {
        let site = base.add(rva);
        if site.read() != 0xe8 || call_target(site) != base.add(GENERATE) {
            return Err("UV generator call differs from baseline".into());
        }
    }
    for rva in BINDS {
        let site = base.add(rva);
        // push 128; push GL_TEXTURE_2D; call [relocated glBindTexture slot]
        if std::slice::from_raw_parts(site.sub(5), 12)
            != [0x68, 0x80, 0, 0, 0, 0x68, 0xe1, 0x0d, 0, 0, 0xff, 0x15]
            || site.add(7).cast::<usize>().read_unaligned() != base.add(0x4beba4) as usize
        {
            return Err("normalization map bind differs from baseline".into());
        }
    }
    // Both pairs are each within one code page. Acquire both before writing.
    let mut pages = [(base.add(CALLS[0]), 0), (base.add(BINDS[0]), 0)];
    for i in 0..pages.len() {
        if VirtualProtect(pages[i].0.cast(), 1, 0x40, &mut pages[i].1) == 0 {
            let error = GetLastError();
            for &(page, old) in &pages[..i] {
                if VirtualProtect(page.cast(), 1, old, &mut 0) == 0 {
                    log("fatal: could not restore bump code protection");
                    std::process::exit(1);
                }
            }
            return Err(format!("VirtualProtect failed: {error}"));
        }
    }
    BASE.store(base, Ordering::Release);
    for rva in CALLS {
        let next = base.add(rva + 5) as u32;
        let delta = (generate_bounded as *const () as u32).wrapping_sub(next);
        base.add(rva + 1).cast::<u32>().write_unaligned(delta);
    }
    for rva in BINDS {
        // InitializeRendererGLState creates texture 128 as GL_TEXTURE_CUBE_MAP.
        base.add(rva + 1).cast::<u32>().write_unaligned(0x8513);
    }
    for (page, old) in pages {
        if VirtualProtect(page.cast(), 1, old, &mut 0) == 0
            || FlushInstructionCache(GetCurrentProcess(), page.cast(), 0x600) == 0
        {
            log("fatal: could not finalize bump layer fix");
            std::process::exit(1);
        }
    }
    log("RendOGL bump layer fix installed");
    Ok(())
}

// Hooks-only process: run the DLL generator against padded synthetic vertices.
// Reproduce the original overwrite, then exercise both redirected targets.
pub(super) unsafe fn test_generation(renderer: Handle) {
    let base = renderer.cast::<u8>();
    let original: Generate = std::mem::transmute(base.add(GENERATE));
    let mut texture = [0u32; 8];
    texture[0] = 1; // non-null current_texture, only tested by this routine
    texture[3] = 2 << 8; // TEXGEN_TEXTURE at byte 13
    let textures = [texture.as_ptr().cast::<u8>(); 3];
    let layer = LayerHeader {
        textures: textures.as_ptr(),
        count: 3,
    };
    let uv = [0.25f32, 0.5, 0.75, 1.0];
    let mut vertices = [-10f32; 24];
    let mut slots = [
        (0x4ff494, 32usize),
        (0x4ff498, 16),
        (0x4ff4a0, vertices.as_mut_ptr() as usize),
        (0x4ff4b0, 2),
        (0x4ff580, uv.as_ptr() as usize),
    ];
    for (rva, value) in &mut slots {
        ptr::swap(base.add(*rva).cast::<usize>(), value);
    }
    original(&layer);
    assert_eq!(&vertices[8..10], &uv[..2]);
    assert_eq!(&vertices[16..18], &uv[2..]);
    for rva in CALLS {
        let run: Generate = std::mem::transmute(call_target(base.add(rva)));
        for (stride, offset) in [(24, 16), (32, 16), (40, 16), (36, 28), (32, 24)] {
            base.add(0x4ff494).cast::<usize>().write(stride);
            base.add(0x4ff498).cast::<usize>().write(offset);
            vertices.fill(-10.0);
            run(&layer);
            let mut expected = [-10f32; 24];
            for vertex in 0..2 {
                for set in 0..(stride - offset) / 8 {
                    let start = (vertex * stride + offset + set * 8) / 4;
                    expected[start..start + 2].copy_from_slice(&uv[vertex * 2..vertex * 2 + 2]);
                }
            }
            assert_eq!(vertices, expected);
            assert_eq!(layer.count, 3);
        }
    }
    for rva in BINDS {
        assert_eq!(base.add(rva + 1).cast::<u32>().read_unaligned(), 0x8513);
    }
    for (rva, value) in slots {
        base.add(rva).cast::<usize>().write(value);
    }
    log("RendOGL UV overwrite reproduced and prevented: 2 sites x 5 layouts");
}
