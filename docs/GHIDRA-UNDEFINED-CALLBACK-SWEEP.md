# Ghidra Sweep Guide: Indirectly Undefined Functions (`&LAB_*`)

Many callbacks in `ShineEng.dll` (and `RendOGL.dll`) are never called directly via `CALL rel32`. Instead, their addresses are passed as data pointers to registrars, vtables, entity spawn tables, or console command tables. When Ghidra's auto-analyzer misses those targets, they stay as raw `&LAB_*` addresses — invisible to `find_functions`, `FUN_*` scans, and `progress/*.csv` exports.

This was how `AICallback_CTF_CarrierDefender_Think` (`0x100954e0`), `AICallback_CTF_CarrierDefender_GetTargetsFild` (`0x10095670`), `AICallback_CTF_FlagReturn_Think` (`0x10095950`), `AICallback_CTF_FlagReturn_GetTargetsFild` (`0x10095c40`), and `AICallback_CTF_Carrier_GetTargetsFild` (`0x10094c80`) were missed until a direct registrar sweep caught **36 missing callbacks** across 170 `RegistryConstructNamedTaggedEntry` callers.

## 1. Sweep a Specific Registrar Function

Use `run_script_inline` on `ghidra-htt` to find every caller of a registrar (e.g., `RegistryConstructNamedTaggedEntry`, a command/cvar registrar, or an entity-class registrar) and list any `.text` `DATA` reference that lacks a defined `Function` at its target address:

```java
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.*;
import ghidra.program.model.symbol.*;
import ghidra.program.model.address.*;
import ghidra.program.model.mem.*;
import java.util.*;

public class ScanRegistrarGaps extends GhidraScript {
    public void run() throws Exception {
        String registrarName = "RegistryConstructNamedTaggedEntry"; // replace as needed
        FunctionManager fm = currentProgram.getFunctionManager();
        ReferenceManager rm = currentProgram.getReferenceManager();
        MemoryBlock text = currentProgram.getMemory().getBlock(".text");

        Function regFn = null;
        for (Function f : fm.getFunctions(true)) {
            if (f.getName().equals(registrarName)) { regFn = f; break; }
        }
        if (regFn == null) { println("Not found: " + registrarName); return; }

        Set<Function> callers = new LinkedHashSet<>();
        for (Reference r : rm.getReferencesTo(regFn.getEntryPoint())) {
            Function caller = fm.getFunctionContaining(r.getFromAddress());
            if (caller != null) callers.add(caller);
        }

        int missing = 0;
        for (Function f : callers) {
            AddressIterator it = f.getBody().getAddresses(true);
            while (it.hasNext()) {
                for (Reference r : rm.getReferencesFrom(it.next())) {
                    if (!r.getReferenceType().isData()) continue;
                    Address to = r.getToAddress();
                    if (text != null && text.contains(to) && fm.getFunctionAt(to) == null) {
                        println("REG_MISSING: " + f.getName() + " (" + f.getEntryPoint() + ") -> " + to);
                        missing++;
                    }
                }
            }
        }
        println("TOTAL_CALLERS=" + callers.size() + " REG_MISSING=" + missing);
    }
}
```

## 2. Full-Binary Sweep (Code Pointers in Data & Code)

To sweep **an entire DLL** (not just one registrar) — catching vtables, static callback arrays, entity spawn tables, window procs, thread procs, and event dispatch tables — scan every `DATA` reference pointing into `.text` where no function starts at the target address and no function already contains it (filtering out mid-function switch/jump targets):

```java
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.*;
import ghidra.program.model.symbol.*;
import ghidra.program.model.address.*;
import ghidra.program.model.mem.*;
import java.util.*;

public class ScanWholeBinaryUndefinedTargets extends GhidraScript {
    public void run() throws Exception {
        FunctionManager fm = currentProgram.getFunctionManager();
        ReferenceManager rm = currentProgram.getReferenceManager();
        Listing listing = currentProgram.getListing();
        MemoryBlock text = currentProgram.getMemory().getBlock(".text");
        if (text == null) { println("No .text block"); return; }

        Set<Address> seen = new HashSet<>();
        int count = 0;
        // Scan all references targeting .text (from .rdata, .data, and .text).
        AddressSet textSet = new AddressSet(text.getStart(), text.getEnd());
        AddressIterator it = rm.getReferenceDestinationIterator(textSet, true);
        while (it.hasNext()) {
            Address to = it.next();
            if (fm.getFunctionAt(to) != null) continue;
            if (fm.getFunctionContaining(to) != null) continue; // skip mid-function targets

            ReferenceIterator refs = rm.getReferencesTo(to);
            while (refs.hasNext()) {
                Reference r = refs.next();
                if (!r.getReferenceType().isData()) continue;
                if (!seen.add(to)) break;
                Instruction ins = listing.getInstructionAt(to);
                String kind = (ins != null) ? "DISASM:" + ins.getMnemonicString() : "UNDEF";
                Function fromFn = fm.getFunctionContaining(r.getFromAddress());
                String src = (fromFn != null) ? fromFn.getName() : r.getFromAddress().toString();
                println("CANDIDATE: " + to + " (" + kind + ") <- " + src + " @ " + r.getFromAddress());
                count++;
                break;
            }
        }
        println("TOTAL_CANDIDATES=" + count);
    }
}
```

### Filtering False Positives
When triaging `CANDIDATE:` output from the full-binary sweep:
- **Valid function entries** almost always start with a standard prologue (`push ebp; mov ebp, esp`, `sub esp, ...`, `push esi/edi/ebx`, `mov eax, [esp+4]`, or `mov eax, [ecx+...]`).
- **False positives** include:
  - Switch jump tables (contiguous arrays of pointers into the *middle* of a function; `getFunctionContaining(to) != null` filters most of these).
  - Exception-handler unwind stubs (`LAB_*` referenced only from `puStack_c` / `ExceptionList` / `.rdata` `UnwindMapEntry`).
  - String/float constants accidentally placed inside `.text` by the compiler (check for ASCII or aligned IEEE-754 floats before calling `disassemble`).

## 3. Triage & Definition Workflow

1. **Create**: call `disassemble(addr)` then `createFunction(addr, name)` (or use `create_function` for individual addresses).
2. **Decompile**: call `force_decompile` to verify the actual logic and parameter list.
3. **Name & Type**: set the real PascalCase/module-prefixed name (`rename_function`) and exact prototype/calling convention (`set_function_prototype`, e.g., `__cdecl`, `__thiscall`, `__fastcall`).
4. **Document**: add a plate comment summarizing Algorithm, Parameters, and Returns (`set_comment` with `type="plate"`).
5. **Save**: always finish with `save_all_programs` so changes persist in the Ghidra DB.

## 4. High-Value Targets to Sweep Next

- `ShineEng.dll`:
  - Entity spawn / classname dispatch tables (`.data` / `.rdata` pairs of `"classname"` string ptr + spawn fn ptr).
  - Console command / cvar change-callback registrars.
  - Vtable slots (`__thiscall` methods in `.rdata` pointing to `&LAB_*`).
- `RendOGL.dll`:
  - Full-binary sweep for renderer/shader/menu callbacks passed as function pointers.

## Completed Sweeps

- **`ShineEng.dll` — `RegistryConstructNamedTaggedEntry` (170 callers)**:
  - Found and created **36** missing AI callbacks (`29` from `AIRegister_*` and `7` from non-`AIRegister_` callers) plus `AICallback_CTF_CarrierDefender_Think` (`0x100954e0`), `AICallback_CTF_CarrierDefender_GetTargetsFild` (`0x10095670`), `AICallback_CTF_FlagReturn_Think` (`0x10095950`), `AICallback_CTF_FlagReturn_GetTargetsFild` (`0x10095c40`), and `AICallback_CTF_Carrier_GetTargetsFild` (`0x10094c80`).
  - Result: **13/13** `_GetTargetsFild` callbacks and **0** remaining undefined targets across all `RegistryConstructNamedTaggedEntry` callers.
- **`ShineEng.dll` — Full-binary `.text` `DATA`-reference sweep**:
  - Created and named **12** real undefined functions:
    - AI/object factories: `InitIdealObjectSubstruct100c9cb0` (`0x100c9cb0`), `CreateBotIdealWorldInstance` (`0x100f6080`).
    - Entity spawn/trigger table: `Spawn_trigger_once` (`0x1011a4a0`), `Spawn_trigger_relay` (`0x1011a540`), `Spawn_worldspawn` (`0x1011e0d0`), `Spawn_light` (`0x1011e1b0`), `Spawn_target_portal` (`0x1011e3d0`).
    - Weapon use table: `WeaponUse_GrenadeLauncher` (`0x1011c5c0`), `WeaponUse_Railgun` (`0x1011cd00`), `WeaponUse_Pistol` (`0x1011d320`), `WeaponUse_Hyperblaster` (`0x1011d6f0`).
    - Input/cmd table: `Callback_in_initmouse_or_cvar` (`0x10131180`).
  - **`RegisterExitCallback_*` (`atexit` destructor thunks)**: created, named, and typed **`425/425`** missing `void __cdecl ExitCallback_<addr>(void)` functions (`0` failures).
  - **`.text` prologue-filtered callback sweep**: found and created **`20`** additional inline-registered callbacks:
    - 5 bot combat weapon evaluators (~4.5 KB each): `BotSelectCombatWeapons_10075d60`, `BotSelectCombatWeapons_1007c870`, `BotSelectCombatWeapons_10082c40`, `BotSelectCombatWeapons_100886f0`, `BotSelectCombatWeapons_1008dd40`.
    - `PathCornerCallback_10119ec0`, 4 `CmdSysCallback_*`, `StartupCfgCallback_1013cb10`, 8 `GameCmdCallback_*`, `SaveIniCallback_1014e910`.
- **`RendOGL.dll` — Full-binary `.text` `DATA`-reference sweep**:
  - Found `TOTAL=1031 FROM_DATA=28 FROM_CODE=1003 DISASM=810`. Created, renamed, and typed all **5** real non-CRT callbacks:
    - `SunFlaresUpdateStageFrames` (`0x200406b0`, `.rdata@20090658`)
    - `BatchColorFillFromEntityRgba` (`0x20042f70`, `.data@200ab3c8`)
    - `BatchColorFillFromEntityRgbaZeroFlag` (`0x20042fe0`, `.data@200ab3cc`)
    - `BatchAlphaFillFromEntityAlpha` (`0x20043050`, `.data@200ab398`)
    - `BatchAlphaFillFromEntityOneMinusAlpha` (`0x20043090`, `.data@200ab39c`)
  - **`.text` prologue-filtered callback sweep**: found and created **`20`** additional inline-registered callbacks (12 `NvShaderScriptCb_*`, 4 `GlLogCb_*`, 4 `EffectorDrawCb_*`).
