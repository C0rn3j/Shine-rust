//! Default-on Rust hooks for `ShineEng.dll` savegame/loadgame and GPF diagnostics:
//!
//! 1. `loadgame slot<N>` prefix fix (`RVA 0x144703`):
//!    OG `HandleLoadGameCommand` passes bare arguments directly to `atoi`, so
//!    `loadgame slot1` parses as `0` and tries to load `slot0/`. This hook wraps
//!    the `CommandArgumentsGetByIndex` call right before `atoi` and skips a
//!    case-insensitive `"slot"` prefix when followed by an ASCII digit.
//!
//! 2. `ServerLoadSaveGameFiles` light-style blank-line fix (`RVA 0x589ae`, `RVA 0x589d0`):
//!    OG `ServerWriteSaveGameFiles` writes `"\n"` for empty `lightStyles[i]`
//!    slots, while `ServerLoadSaveGameFiles` reads them with `fscanf("%s")`,
//!    skipping blank lines and shifting `waypointGraph.nodeCount` and later
//!    `CVAR_SAVEGAME` reads. These hooks consume the line terminator after the
//!    light-style count and read each light-style entry as a single line.
//!
//! 3. `PRINT_GPF_FATAL` logging & double-fault guard (`RVA 0x1486f5`):
//!    OG `SystemPrintFormatted` calls `ShutdownServerClients(1)` *before*
//!    writing the GPF text to `ShineLog.txt`. If `ShutdownServerClients` throws,
//!    its `SHINE_UNGUARD` rethrows `_CxxThrowException(0, 0)`, which crashes in
//!    Wine Wow64 `kernelbase` and hides the real GPF message. This hook logs the
//!    formatted GPF text immediately to `shine-rust.log` and skips
//!    `ShutdownServerClients` if `g_pServer_clients` contains a null connection.
//!
//! Opt out with `SHINE_FIX_SAVEGAME=0`.

use std::ffi::{c_char, c_void};
use std::ptr;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::{
    FlushInstructionCache, GetCurrentProcess, GetLastError, GetModuleHandleA, GetProcAddress,
    Handle, VirtualProtect, install_call_hook, log, replacement_enabled, verify_engine,
};

const RVA_LOADGAME_ARG_CALL: usize = 0x144703;
const EXPECTED_LOADGAME_ARG_CALL: [u8; 5] = [0xe8, 0xf8, 0xfb, 0xfd, 0xff];
const RVA_CMD_ARG_BY_INDEX: usize = 0x124300;

const RVA_LS_COUNT_BLOCK: usize = 0x589ae;
const EXPECTED_LS_COUNT_BLOCK: [u8; 17] = [
    0x8d, 0x4c, 0x24, 0x14, 0x89, 0x7c, 0x24, 0x14, 0x51, 0x68, 0x84, 0x05, 0x17, 0x10, 0x52,
    0xff, 0xd5,
];

const RVA_LS_ENTRY_BLOCK: usize = 0x589d0;
const EXPECTED_LS_ENTRY_BLOCK: [u8; 22] = [
    0x8b, 0x0d, 0xec, 0xcc, 0x33, 0x10, 0x8d, 0x84, 0x24, 0x28, 0x05, 0x00, 0x00, 0x50, 0x68,
    0xb8, 0x96, 0x16, 0x10, 0x51, 0xff, 0xd5,
];

const RVA_DELETE_DIR_CALL_SAVEGAME: usize = 0x144553;
const EXPECTED_DELETE_DIR_CALL_SAVEGAME: [u8; 5] = [0xe8, 0x38, 0xfc, 0xff, 0xff];
const RVA_DELETE_DIR_CALL_CLEARCACHE: usize = 0x1448a7;
const EXPECTED_DELETE_DIR_CALL_CLEARCACHE: [u8; 5] = [0xe8, 0xe4, 0xf8, 0xff, 0xff];

const RVA_GPF_SHUTDOWN_CALL: usize = 0x1486f5;
const EXPECTED_GPF_SHUTDOWN_CALL: [u8; 5] = [0xe8, 0x86, 0x3e, 0xff, 0xff];
const RVA_SHUTDOWN_SERVER_CLIENTS: usize = 0x13c580;

const RVA_LOAD_SERIALIZED_OBJECTS_CALL: usize = 0x58bea;
const EXPECTED_LOAD_SERIALIZED_OBJECTS_CALL: [u8; 5] = [0xe8, 0x31, 0x00, 0x00, 0x00];
const RVA_LOAD_SERIALIZED_OBJECTS: usize = 0x58c20;
const RVA_INITIALIZE_BODYQUE_POOL: usize = 0x117010;

const RVA_BOT_LOAD_AI_WORLD_CALL: usize = 0xf6a9f;
const EXPECTED_BOT_LOAD_AI_WORLD_CALL: [u8; 5] = [0xe8, 0x1c, 0xff, 0xfe, 0xff];
const RVA_IDEAL_WORLD_INIT_SESSION: usize = 0xca620;
const RVA_IDEAL_WORLD_LOAD_SCRIPT: usize = 0xcaac0;
const RVA_BOT_WORLD_OFFSET: usize = 0x524;
const BOT_OFF_AI_FILE: usize = 0x2fb0;
const WORLD_OFF_AI_FILE: usize = 0x1f78 - 0x524;
const CPLAYERSTATE_SIZE: usize = 0x67c;

const RVA_SAVEGAME_PS_BLOCK: usize = 0x14432f;
const EXPECTED_SAVEGAME_PS_BLOCK: [u8; 19] = [
    0xa1, 0x44, 0xc4, 0x32, 0x10, 0xc7, 0x44, 0x24, 0x10, 0xff, 0xff, 0xff, 0xff, 0x8b, 0x80,
    0x58, 0x03, 0x00, 0x00,
];
const RVA_G_CURRENT_CLIENT_ENTITY: usize = 0x32c444;

const RVA_INIT_CONNECTED_CLIENT: usize = 0x53ec0;
const RVA_INIT_CONNECTED_CLIENT_CALL_1: usize = 0x541d0;
const EXPECTED_INIT_CONNECTED_CLIENT_CALL_1: [u8; 5] = [0xe8, 0xeb, 0xfc, 0xff, 0xff];
const RVA_INIT_CONNECTED_CLIENT_CALL_2: usize = 0x5678e;
const EXPECTED_INIT_CONNECTED_CLIENT_CALL_2: [u8; 5] = [0xe8, 0x2d, 0xd7, 0xff, 0xff];

const RVA_G_SERVER_ACTIVE: usize = 0x3379f8;
const RVA_G_SERVER_CLIENTS: usize = 0x2a7b98;
const RVA_G_SERVER_MAX_CLIENTS: usize = 0x2a7b90;
const RVA_G_OBJECT_TABLE: usize = 0x2a83c0;
const RVA_G_MAX_SERVER_ENTITIES: usize = 0x337e74;
const CSERVER_OFF_LOADING_SAVE: usize = 0x8fe78;
const CCLIENT_STRIDE: usize = 0xf6f8;
const CCLIENT_OFF_CONNECTION: usize = 0x20;
const CCLIENT_OFF_ALLOCATED_PLAYER: usize = 0x2044;
const CCLIENT_OFF_PLAYER_STATE: usize = 0x2048;
const CENTITY_OFF_PLAYER_STATE: usize = 0x358;
const CENTITY_OFF_CLIENT: usize = 0x35c;
const CPLAYERSTATE_OFF_ENTITY_INDEX: usize = 0x20;
const LIGHTSTYLE_BUF_CAP: usize = 1024;
const GPF_BUF_CAP: usize = 2048;

type CommandArgByIndexFn = unsafe extern "thiscall" fn(*mut c_void, i32) -> *const c_char;
type ShutdownServerClientsFn = unsafe extern "thiscall" fn(*mut c_void, i32);
type InitConnectedClientFn = unsafe extern "thiscall" fn(*mut u8, i32);
type LoadSerializedObjectsFn = unsafe extern "thiscall" fn(*mut c_void, *mut c_char, *mut c_char) -> i32;
type InitBodyQuePoolFn = unsafe extern "C" fn();
type BotInitAiWorldSessionFn = unsafe extern "thiscall" fn(*mut u8);
type BotLoadAiScriptFn = unsafe extern "thiscall" fn(*mut u8, i32);

static mut EMPTY_PLAYER_STATE: [u8; CPLAYERSTATE_SIZE] = [0u8; CPLAYERSTATE_SIZE];
type FscanfIntFn = unsafe extern "C" fn(*mut c_void, *const c_char, *mut i32) -> i32;
type FgetcFn = unsafe extern "C" fn(*mut c_void) -> i32;

static ENGINE_BASE: AtomicUsize = AtomicUsize::new(0);
static MSVCRT_FSCANF: AtomicUsize = AtomicUsize::new(0);
static MSVCRT_FGETC: AtomicUsize = AtomicUsize::new(0);

/// Pure helper: strips a case-insensitive `"slot"` prefix when followed by an ASCII digit.
pub(crate) fn strip_slot_prefix_len(bytes: &[u8]) -> usize {
    if bytes.len() >= 5
        && bytes[..4].eq_ignore_ascii_case(b"slot")
        && bytes[4].is_ascii_digit()
    {
        4
    } else {
        0
    }
}

unsafe extern "thiscall" fn loadgame_arg_by_index_strip_slot(
    this: *mut c_void,
    index: i32,
) -> *const c_char {
    let base = ENGINE_BASE.load(Ordering::Relaxed);
    if base == 0 {
        return ptr::null();
    }
    let orig: CommandArgByIndexFn = std::mem::transmute(base + RVA_CMD_ARG_BY_INDEX);
    let arg = orig(this, index);
    if arg.is_null() {
        return arg;
    }
    let mut len = 0usize;
    while len < 6 && *arg.add(len) != 0 {
        len += 1;
    }
    let slice = std::slice::from_raw_parts(arg.cast::<u8>(), len);
    let skip = strip_slot_prefix_len(slice);
    if skip != 0 {
        log(&format!("savegame_fix: stripped \"slot\" prefix from loadgame argument"));
        arg.add(skip)
    } else {
        arg
    }
}

unsafe extern "C" fn read_lightstyle_count_and_eol(
    file: *mut c_void,
    fmt: *const c_char,
    out_count: *mut i32,
) -> i32 {
    if !out_count.is_null() {
        *out_count = 0;
    }
    let fscanf_addr = MSVCRT_FSCANF.load(Ordering::Relaxed);
    let fgetc_addr = MSVCRT_FGETC.load(Ordering::Relaxed);
    if file.is_null() || fscanf_addr == 0 || fgetc_addr == 0 {
        return 0;
    }
    let fscanf: FscanfIntFn = std::mem::transmute(fscanf_addr);
    let fgetc: FgetcFn = std::mem::transmute(fgetc_addr);
    let ret = fscanf(file, fmt, out_count);
    if ret == 1 {
        // Consume the remainder of the count line (e.g. "\r\n" or "\n") so
        // subsequent line-based lightstyle reads align with line 1.
        loop {
            let ch = fgetc(file);
            if ch == -1 || ch == b'\n' as i32 {
                break;
            }
        }
    }
    ret
}

unsafe extern "C" fn read_lightstyle_line(
    file: *mut c_void,
    _unused: *const c_char,
    buf: *mut c_char,
) -> i32 {
    if buf.is_null() {
        return 0;
    }
    *buf = 0;
    let fgetc_addr = MSVCRT_FGETC.load(Ordering::Relaxed);
    if file.is_null() || fgetc_addr == 0 {
        return 0;
    }
    let fgetc: FgetcFn = std::mem::transmute(fgetc_addr);
    let mut len = 0usize;
    loop {
        let ch = fgetc(file);
        if ch == -1 || ch == b'\n' as i32 {
            break;
        }
        if ch == b'\r' as i32 {
            continue;
        }
        if len + 1 < LIGHTSTYLE_BUF_CAP {
            *buf.add(len) = ch as c_char;
            len += 1;
        }
    }
    *buf.add(len) = 0;
    1
}

unsafe fn read_cstr_lossy(ptr: *const u8, max_len: usize) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while len < max_len && *ptr.add(len) != 0 {
        len += 1;
    }
    let bytes = std::slice::from_raw_parts(ptr, len);
    String::from_utf8_lossy(bytes).into_owned()
}

unsafe fn server_clients_look_sane(base: usize) -> bool {
    let active = *((base + RVA_G_SERVER_ACTIVE) as *const i32);
    if active == 0 {
        return true;
    }
    let clients = *((base + RVA_G_SERVER_CLIENTS) as *const *const u8);
    let max_clients = *((base + RVA_G_SERVER_MAX_CLIENTS) as *const i32);
    if clients.is_null() || max_clients < 0 || max_clients > 256 {
        return false;
    }
    for i in 0..(max_clients as usize) {
        let slot = clients.add(i * CCLIENT_STRIDE);
        let state = *(slot as *const i32);
        if state != 0 {
            let conn = *(slot.add(CCLIENT_OFF_CONNECTION) as *const usize);
            if conn == 0 {
                return false;
            }
        }
    }
    true
}

unsafe extern "C" fn get_savegame_player_state_or_empty() -> *mut u8 {
    let base = ENGINE_BASE.load(Ordering::Relaxed);
    if base != 0 {
        let ent = *((base + RVA_G_CURRENT_CLIENT_ENTITY) as *const *mut u8);
        if !ent.is_null() {
            let ps = *(ent.add(CENTITY_OFF_PLAYER_STATE) as *const *mut u8);
            if !ps.is_null() {
                return ps;
            }
        }
    }
    log("savegame_fix: savegame had null current client entity/playerState; using empty user name");
    ptr::addr_of_mut!(EMPTY_PLAYER_STATE) as *mut u8
}

/// Replaces `world.LoadIdealObjectsMapFile` during `loadgame` with a clean
/// `CIdealWorld::InitializeBotIdealWorldSession` + script load (avoiding
/// double-inserting `botLink` into `g_botList` and leaving entity/playerState
/// untouched). Fixes `Error in save file .../IdealAIWorld.sve` and the
/// `Fatman` crash in `CIdeal_Objective_Object::mfGetTargetsFild`.
unsafe extern "thiscall" fn load_bot_ai_world_clean(world: *mut u8, _dir: *const c_char) {
    let base = ENGINE_BASE.load(Ordering::Relaxed);
    if base == 0 || world.is_null() {
        return;
    }
    let bot = world.sub(RVA_BOT_WORLD_OFFSET);
    let ai_file = *(bot.add(BOT_OFF_AI_FILE) as *const usize);
    if ai_file == 0 {
        return;
    }
    let init_session: BotInitAiWorldSessionFn =
        std::mem::transmute(base + RVA_IDEAL_WORLD_INIT_SESSION);
    let load_script: BotLoadAiScriptFn =
        std::mem::transmute(base + RVA_IDEAL_WORLD_LOAD_SCRIPT);
    init_session(world);
    *(world.add(WORLD_OFF_AI_FILE) as *mut usize) = ai_file;
    load_script(world, 0);
    log("savegame_fix: cleanly reinitialized bot AI world from script on loadgame");
}

unsafe extern "thiscall" fn load_serialized_objects_and_rebuild_bodyque(
    this: *mut c_void,
    stream: *mut c_char,
    directory: *mut c_char,
) -> i32 {
    let base = ENGINE_BASE.load(Ordering::Relaxed);
    if base == 0 {
        return 0;
    }
    let orig: LoadSerializedObjectsFn = std::mem::transmute(base + RVA_LOAD_SERIALIZED_OBJECTS);
    let ret = orig(this, stream, directory);
    let init_bodyque: InitBodyQuePoolFn = std::mem::transmute(base + RVA_INITIALIZE_BODYQUE_POOL);
    init_bodyque();
    log("savegame_fix: rebuilt 4-slot bodyque pool after CSObjects.map load");
    ret
}

unsafe extern "C" fn delete_directory_recursive_fix(path: *const c_char, _depth: i32) {
    if path.is_null() {
        return;
    }
    let dir = read_cstr_lossy(path.cast::<u8>(), 1024);
    let trimmed = dir.trim_end_matches(['/', '\\']);
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || (trimmed.len() == 2 && trimmed.as_bytes()[1] == b':')
    {
        log(&format!("savegame_fix: refusing to delete unsafe directory path {dir:?}"));
        return;
    }
    let p = std::path::Path::new(trimmed);
    if !p.exists() {
        return;
    }
    match std::fs::remove_dir_all(p) {
        Ok(()) => log(&format!("savegame_fix: cleared directory {trimmed}")),
        Err(err) => log(&format!("savegame_fix: failed to clear directory {trimmed}: {err}")),
    }
}

unsafe extern "thiscall" fn init_connected_client_fix(this: *mut u8, client_index: i32) {
    let base = ENGINE_BASE.load(Ordering::Relaxed);
    if base == 0 {
        return;
    }
    let mut restored_loading_save: Option<i32> = None;
    if !this.is_null() && client_index >= 0 {
        let loading_save = *(this.add(CSERVER_OFF_LOADING_SAVE) as *const i32);
        let clients = *((base + RVA_G_SERVER_CLIENTS) as *const *mut u8);
        let max_clients = *((base + RVA_G_SERVER_MAX_CLIENTS) as *const i32);
        if loading_save != 0 && !clients.is_null() && client_index < max_clients {
            let client = clients.add(client_index as usize * CCLIENT_STRIDE);
            let cur_ps = *(client.add(CCLIENT_OFF_PLAYER_STATE) as *const usize);
            if cur_ps == 0 {
                let ent_idx = (client_index + 1) as usize;
                let max_ents = *((base + RVA_G_MAX_SERVER_ENTITIES) as *const i32);
                let obj_table = *((base + RVA_G_OBJECT_TABLE) as *const *mut *mut u8);
                let mut relinked = false;
                if !obj_table.is_null() && (ent_idx as i32) < max_ents {
                    let ent = *obj_table.add(ent_idx);
                    if !ent.is_null() {
                        let ent_ps = *(ent.add(CENTITY_OFF_PLAYER_STATE) as *const usize);
                        if ent_ps != 0 {
                            *(client.add(CCLIENT_OFF_ALLOCATED_PLAYER) as *mut usize) = ent_ps;
                            *(client.add(CCLIENT_OFF_PLAYER_STATE) as *mut usize) = ent_ps;
                            *(ent.add(CENTITY_OFF_CLIENT) as *mut usize) = client as usize;
                            *((ent_ps + CPLAYERSTATE_OFF_ENTITY_INDEX) as *mut i32) = ent_idx as i32;
                            relinked = true;
                            log(&format!(
                                "savegame_fix: relinked playerState={ent_ps:#x} for client {client_index} from entity {ent_idx}"
                            ));
                        }
                    }
                }
                if !relinked {
                    log(&format!(
                        "savegame_fix: client {client_index} had null playerState with loadingSave={loading_save}; falling back to entity init"
                    ));
                    restored_loading_save = Some(loading_save);
                    *(this.add(CSERVER_OFF_LOADING_SAVE) as *mut i32) = 0;
                }
            }
        }
    }
    let orig: InitConnectedClientFn = std::mem::transmute(base + RVA_INIT_CONNECTED_CLIENT);
    orig(this, client_index);
    if let Some(prev) = restored_loading_save {
        *(this.add(CSERVER_OFF_LOADING_SAVE) as *mut i32) = prev;
    }
}

unsafe extern "thiscall" fn gpf_shutdown_server_clients_hook(
    this: *mut c_void,
    reason: i32,
) {
    // At hook entry: esp_hook = esp_before_push1 - 8, &reason = esp_hook + 4,
    // and SystemPrintFormatted's formatted text buffer is at esp_before_push1 + 0x104.
    let gpf_buf = (&reason as *const i32 as *const u8).add(0x108);
    let msg = read_cstr_lossy(gpf_buf, GPF_BUF_CAP);
    log(&format!("GPF_FATAL intercepted before ShutdownServerClients: {msg}"));

    let base = ENGINE_BASE.load(Ordering::Relaxed);
    if base == 0 {
        return;
    }
    if !server_clients_look_sane(base) {
        log("savegame_fix: skipping ShutdownServerClients due to null/corrupt client slot");
        *((base + RVA_G_SERVER_ACTIVE) as *mut i32) = 0;
        return;
    }
    let orig: ShutdownServerClientsFn = std::mem::transmute(base + RVA_SHUTDOWN_SERVER_CLIENTS);
    orig(this, reason);
}

unsafe fn patch_code(
    engine: Handle,
    site_rva: usize,
    expected: &[u8],
    patch: &[u8],
) -> Result<(), String> {
    assert_eq!(expected.len(), patch.len());
    verify_engine(engine)?;
    let site = (engine as usize + site_rva) as *mut u8;
    if std::slice::from_raw_parts(site, expected.len()) != expected {
        return Err(format!("bytes at RVA {site_rva:#x} differ from expected baseline"));
    }
    let mut old = 0;
    if VirtualProtect(site.cast(), patch.len(), 0x40, &mut old) == 0 {
        return Err(format!("VirtualProtect failed: {}", GetLastError()));
    }
    ptr::copy_nonoverlapping(patch.as_ptr(), site, patch.len());
    let mut ignored = 0;
    if VirtualProtect(site.cast(), patch.len(), old, &mut ignored) == 0
        || FlushInstructionCache(GetCurrentProcess(), site.cast(), patch.len()) == 0
    {
        log(&format!("fatal: could not restore protection/flush cache at {site_rva:#x}"));
        std::process::exit(1);
    }
    Ok(())
}

fn rel32(site_va: usize, target_va: usize) -> [u8; 4] {
    let disp = (target_va as u32).wrapping_sub((site_va as u32).wrapping_add(5));
    disp.to_le_bytes()
}

/// Installs default-on savegame/loadgame and GPF diagnostic hooks into `ShineEng.dll`.
pub(super) unsafe fn install(engine: Handle) {
    if !replacement_enabled("SHINE_FIX_SAVEGAME") {
        log("savegame fixes disabled (SHINE_FIX_SAVEGAME=0)");
        return;
    }
    let base = engine as usize;
    ENGINE_BASE.store(base, Ordering::Relaxed);

    if let Err(err) = install_call_hook(
        engine,
        RVA_LOADGAME_ARG_CALL,
        EXPECTED_LOADGAME_ARG_CALL,
        loadgame_arg_by_index_strip_slot as *const (),
    ) {
        log(&format!("savegame_fix: loadgame slot prefix hook not installed: {err}"));
    }

    if let Err(err) = install_call_hook(
        engine,
        RVA_BOT_LOAD_AI_WORLD_CALL,
        EXPECTED_BOT_LOAD_AI_WORLD_CALL,
        load_bot_ai_world_clean as *const (),
    ) {
        log(&format!("savegame_fix: bot AI clean reload hook not installed: {err}"));
    }

    // 1014432f..10144342 (19 bytes):
    //   mov dword ptr [esp+0x10], -1          (8B)
    //   push edx                              (1B) (preserve edx == 0 for loop at 0x1014437e)
    //   call get_savegame_player_state_or_empty (5B)
    //   pop edx                               (1B)
    //   nop * 4                               (4B)
    let mut savegame_ps_patch = [0x90u8; 19];
    savegame_ps_patch[0..8].copy_from_slice(&[0xc7, 0x44, 0x24, 0x10, 0xff, 0xff, 0xff, 0xff]);
    savegame_ps_patch[8] = 0x52;
    savegame_ps_patch[9] = 0xe8;
    savegame_ps_patch[10..14].copy_from_slice(&rel32(
        base + RVA_SAVEGAME_PS_BLOCK + 9,
        get_savegame_player_state_or_empty as *const () as usize,
    ));
    savegame_ps_patch[14] = 0x5a;
    match patch_code(
        engine,
        RVA_SAVEGAME_PS_BLOCK,
        &EXPECTED_SAVEGAME_PS_BLOCK,
        &savegame_ps_patch,
    ) {
        Ok(()) => log("savegame_fix: savegame null-client guard installed"),
        Err(err) => log(&format!("savegame_fix: savegame null-client guard not installed: {err}")),
    }

    if let Err(err) = install_call_hook(
        engine,
        RVA_LOAD_SERIALIZED_OBJECTS_CALL,
        EXPECTED_LOAD_SERIALIZED_OBJECTS_CALL,
        load_serialized_objects_and_rebuild_bodyque as *const (),
    ) {
        log(&format!("savegame_fix: bodyque pool rebuild hook not installed: {err}"));
    }

    for (rva, expected) in [
        (RVA_DELETE_DIR_CALL_SAVEGAME, EXPECTED_DELETE_DIR_CALL_SAVEGAME),
        (RVA_DELETE_DIR_CALL_CLEARCACHE, EXPECTED_DELETE_DIR_CALL_CLEARCACHE),
    ] {
        if let Err(err) = install_call_hook(
            engine,
            rva,
            expected,
            delete_directory_recursive_fix as *const (),
        ) {
            log(&format!("savegame_fix: DeleteDirectoryRecursive hook at {rva:#x} not installed: {err}"));
        }
    }

    if let Err(err) = install_call_hook(
        engine,
        RVA_GPF_SHUTDOWN_CALL,
        EXPECTED_GPF_SHUTDOWN_CALL,
        gpf_shutdown_server_clients_hook as *const (),
    ) {
        log(&format!("savegame_fix: GPF ShutdownServerClients hook not installed: {err}"));
    }

    for (rva, expected) in [
        (RVA_INIT_CONNECTED_CLIENT_CALL_1, EXPECTED_INIT_CONNECTED_CLIENT_CALL_1),
        (RVA_INIT_CONNECTED_CLIENT_CALL_2, EXPECTED_INIT_CONNECTED_CLIENT_CALL_2),
    ] {
        if let Err(err) = install_call_hook(
            engine,
            rva,
            expected,
            init_connected_client_fix as *const (),
        ) {
            log(&format!("savegame_fix: connect playerState hook at {rva:#x} not installed: {err}"));
        }
    }

    let msvcrt = GetModuleHandleA(b"msvcrt.dll\0".as_ptr().cast());
    if msvcrt.is_null() {
        log("savegame_fix: msvcrt.dll not loaded; light-style blank-line fix skipped");
        return;
    }
    let fscanf = GetProcAddress(msvcrt, b"fscanf\0".as_ptr().cast());
    let fgetc = GetProcAddress(msvcrt, b"fgetc\0".as_ptr().cast());
    if fscanf.is_null() || fgetc.is_null() {
        log("savegame_fix: msvcrt fscanf/fgetc not found; light-style blank-line fix skipped");
        return;
    }
    MSVCRT_FSCANF.store(fscanf as usize, Ordering::Relaxed);
    MSVCRT_FGETC.store(fgetc as usize, Ordering::Relaxed);

    // 100589ae..100589bf (17 bytes):
    //   lea ecx, [esp+0x14]   (4B)
    //   push ecx              (1B)
    //   push 0x10170584       (5B) ("%i")
    //   push edx              (1B) (g_pFileServerLoadGame)
    //   call read_lightstyle_count_and_eol (5B)
    //   nop                   (1B)
    let mut count_patch = [0u8; 17];
    count_patch[0..4].copy_from_slice(&[0x8d, 0x4c, 0x24, 0x14]);
    count_patch[4] = 0x51;
    count_patch[5..10].copy_from_slice(&[0x68, 0x84, 0x05, 0x17, 0x10]);
    count_patch[10] = 0x52;
    count_patch[11] = 0xe8;
    count_patch[12..16].copy_from_slice(&rel32(
        base + RVA_LS_COUNT_BLOCK + 11,
        read_lightstyle_count_and_eol as usize,
    ));
    count_patch[16] = 0x90;

    // 100589d0..100589e6 (22 bytes):
    //   mov ecx, [0x1033ccec] (6B) (g_pFileServerLoadGame)
    //   lea eax, [esp+0x528]  (7B) (value buffer)
    //   push eax              (1B) (buf)
    //   push eax              (1B) (unused slot; keeps esp-12 matching mov al,[esp+0x534] + add esp,0xc)
    //   push ecx              (1B) (file)
    //   call read_lightstyle_line (5B)
    //   nop                   (1B)
    let mut entry_patch = [0u8; 22];
    entry_patch[0..6].copy_from_slice(&[0x8b, 0x0d, 0xec, 0xcc, 0x33, 0x10]);
    entry_patch[6..13].copy_from_slice(&[0x8d, 0x84, 0x24, 0x28, 0x05, 0x00, 0x00]);
    entry_patch[13] = 0x50;
    entry_patch[14] = 0x50;
    entry_patch[15] = 0x51;
    entry_patch[16] = 0xe8;
    entry_patch[17..21].copy_from_slice(&rel32(
        base + RVA_LS_ENTRY_BLOCK + 16,
        read_lightstyle_line as usize,
    ));
    entry_patch[21] = 0x90;

    match (
        patch_code(engine, RVA_LS_COUNT_BLOCK, &EXPECTED_LS_COUNT_BLOCK, &count_patch),
        patch_code(engine, RVA_LS_ENTRY_BLOCK, &EXPECTED_LS_ENTRY_BLOCK, &entry_patch),
    ) {
        (Ok(()), Ok(())) => log("savegame_fix: light-style blank-line hooks installed"),
        (r1, r2) => log(&format!(
            "savegame_fix: light-style blank-line hooks incomplete: count={r1:?} entry={r2:?}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::strip_slot_prefix_len;

    #[test]
    fn strip_slot_prefix_matches_case_insensitively_with_digits() {
        assert_eq!(strip_slot_prefix_len(b"slot1"), 4);
        assert_eq!(strip_slot_prefix_len(b"SLOT12"), 4);
        assert_eq!(strip_slot_prefix_len(b"Slot0"), 4);
        assert_eq!(strip_slot_prefix_len(b"slot"), 0);
        assert_eq!(strip_slot_prefix_len(b"slots"), 0);
        assert_eq!(strip_slot_prefix_len(b"1"), 0);
        assert_eq!(strip_slot_prefix_len(b"s=1"), 0);
    }
}
