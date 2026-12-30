#define OGL_INLINE_PROC_INIT
#define OGL_INLINE_WATER_INIT
#include "ogl_proc_init.h"
// The water-base case calls the animated constructor at 0x200036e0.
// The glass case below inlines that same constructor.
#pragma inline_depth(1)
#include "ogl_water_init.h"
#pragma inline_depth()

inline OGLWaterWarpProcedure::OGLWaterWarpProcedure() {
    texture = 0;
}

inline OGLWaterPhongProcedure::OGLWaterPhongProcedure() {
    warp_enabled = 0;
    flags &= ~8;
}

inline OGLGlassProcedure::OGLGlassProcedure() {
    last_x = -1;
    last_y = -1;
    elapsed = 0;
    software_mode = 0;
    force_update = 1;
    pixel_data = 0;
}

extern "C" OGLTextureProcedure* __cdecl AllocTextureProcedureByType(OGLTextureProcedureType type) {
    try {
        int index = OGLProcedureRegistry::procedures.count;
        if (index >= 1024)
            g_pEngine_import->methods->log(g_pEngine_import, 3, "MAX_PROCEDURES hit\n");
        OGLTextureProcedure* proc;
        switch (type) {
        case TEXPROC_WATER_BASE: proc = new OGLWaterProcedure; break;
        case TEXPROC_WATER: proc = new OGLWaterWarpProcedure; break;
        case TEXPROC_SPARKS: proc = new OGLSparksProcedure; break;
        case TEXPROC_WATER_PHONG: proc = new OGLWaterPhongProcedure; break;
        case TEXPROC_GLASS: proc = new OGLGlassProcedure; break;
        case TEXPROC_UNKNOWN: proc = new OGLTextureProcedure; break;
        default: return 0;
        }
        if (!proc) {
            const char* label = ProcedureTypeLabel(type);
            g_pEngine_import->methods->fatal(g_pEngine_import,
                "CTexProcedure::mfAlloc: Can't allocate procedural texture '%s' (number %d)\n",
                label, index);
        }
        OGLProcedureRegistry::procedures.Grow(1);
        OGLProcedureRegistry::procedures[index] = proc;
        proc->type = type;
        proc->registry_index = index;
        return proc;
    } OGL_CATCH("CTexProcedure::mfAlloc")
}
