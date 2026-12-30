#include "ogl_proc.h"

extern "C" {

// External CRT imports from MSVCRT.DLL.
__declspec(dllimport) int __cdecl sprintf(char* buf, const char* fmt, ...);
__declspec(dllimport) int __cdecl rand(void);

// Inline x87 intrinsics matching MSVC 6.0 /Oi codegen without CRT headers.
extern double __cdecl sin(double);
extern double __cdecl cos(double);
#pragma intrinsic(sin, cos)

// External RendOGL globals & helpers.
extern int g_nProcedureTablesInitialized;
extern uchar g_abSparkSinTable[256];
extern uchar g_abSparkCosTable[256];
extern uchar g_abSparkHeatSinTable[256];
extern uchar g_abProcedureRandomTable[512];
extern uint g_dwProcedureRandomIndex;

// The unprefixed data segment starts with the shared kernel arguments.
// Each parity keeps its own last key and destination for operand updates.
#pragma data_seg("data")
void* g_pWaterKernelPixelData = 0;
void* g_pWaterKernelSimBuffer = 0;
uchar* g_pWaterKernelWaveLookup = 0;
uchar* g_pWaterKernelColorLookup = 0;
int g_nWaterKernelHalfWidth = 0;
int g_nWaterKernelHalfHeight = 0;
void* g_pWaterKernelKey = 0;
void* g_pWaterKernelEvenKey = 0;
void* g_pWaterKernelOddKey = 0;
void* g_pWaterKernelEvenPixels = 0;
void* g_pWaterKernelOddPixels = 0;
int g_nWaterKernelSimByteSize = 0;
#pragma data_seg()

extern void __cdecl RunPatchedWaterKernelEvenFrame(void);
extern void __cdecl RunPatchedWaterKernelOddFrame(void);

// 0x20002ae0: ClearProcedureRegistryTexturePointers
void __cdecl ClearProcedureRegistryTexturePointers(void) {
    for (int i = 0; i < OGLProcedureRegistry::procedures.count; i++) {
        if (OGLProcedureRegistry::procedures.data[i] != 0)
            OGLProcedureRegistry::procedures.data[i]->texture = 0;
    }
}

} // extern "C"

// 0x200037b0: the inlined glass constructor passes this in ECX.
void OGLAnimatedProcedure::InitProcedureSharedLookupTables() {
    if (g_nProcedureTablesInitialized != 0)
        return;

    for (int i = 0; i < 256; i++) {
        double angle = (float)i * (1.0f / 256.0f) * 6.283185307179586;
        g_abSparkSinTable[i] = (uchar)(int)(sin(angle) * 127.5 + 127.45);
        g_abSparkCosTable[i] = (uchar)(int)(cos(angle) * 127.5 + 127.45);
    }

    for (int j = 0; j < 256; j++) {
        int val = g_abSparkSinTable[j] + 32;
        if (val < 0)
            val = 0;
        else if (val > 255)
            val = 255;
        g_abSparkHeatSinTable[j] = (uchar)val;
    }

    for (int k = 0; k < 512; k++) {
        g_abProcedureRandomTable[k] = (uchar)rand();
    }

    g_dwProcedureRandomIndex = 0;
    g_nProcedureTablesInitialized = 1;
}

// 0x20005990: DispatchWaterSimulationKernel
extern "C" void __cdecl DispatchWaterSimulationKernel(
    void* pixel_data,
    void* sim_buffer,
    uchar* wave_lookup,
    uchar* color_lookup,
    int width,
    int height,
    int sim_frame
) {
    g_pWaterKernelPixelData = pixel_data;
    g_pWaterKernelSimBuffer = sim_buffer;
    g_pWaterKernelWaveLookup = wave_lookup;
    g_pWaterKernelColorLookup = color_lookup;
    g_nWaterKernelHalfWidth = width >> 1;
    g_nWaterKernelHalfHeight = height >> 1;
    g_nWaterKernelSimByteSize = g_nWaterKernelHalfHeight * g_nWaterKernelHalfWidth * 2;
    g_pWaterKernelKey = pixel_data;
    if (sim_frame & 1)
        RunPatchedWaterKernelOddFrame();
    else
        RunPatchedWaterKernelEvenFrame();
}

// 0x20002b10: OGLTextureProcedure::FormatTextureProcedureLabel
void OGLTextureProcedure::FormatTextureProcedureLabel(char* out_buf) {
    sprintf(out_buf, "%s::%s", ProcedureTypeLabel(type), name);
}

// 0x20002f20: UnregisterAndDeleteTextureProcedure
void OGLTextureProcedure::UnregisterSlot() {
    OGLProcedureRegistry::procedures.data[registry_index] = 0;
    if (this) delete this;
}

// 0x20003400: OGLTextureProcedure::InitTextureProcedureDimensions
void OGLTextureProcedure::InitTextureProcedureDimensions() {
    if (extent_x < 0)
        extent_x = 0;
    else if (extent_x > width)
        extent_x = width;

    if (extent_y < 0)
        extent_y = 0;
    else if (extent_y > height)
        extent_y = height;

    int shift = 0;
    while ((width & (1 << shift)) == 0)
        shift++;
    width_shift = (uchar)shift;

    shift = 0;
    while ((height & (1 << shift)) == 0)
        shift++;
    height_shift = (uchar)shift;

    accumulated_time = 0.0f;
    warmup_target = 0;
    warmup_done = 0;
    if (rate_a == 0.0f)
        rate_a = 15.0f;
    if (rate_b == 0.0f)
        rate_b = rate_a;
    last_time = 0.0f;
}

// 0x20003580: OGLTextureProcedure::StepTextureProcedureOnSchedule
void OGLTextureProcedure::StepTextureProcedureOnSchedule(float delta_time) {
    if (delta_time == 0.0f)
        StepFixedTimestep(1);

    while (warmup_done < warmup_target) {
        warmup_done++;
        StepFixedTimestep(0);
    }

    if (rate_b == 0.0f) {
        StepFixedTimestep(0);
        return;
    }

    float r_b = rate_b;
    if (r_b < 0.01f)
        r_b = 0.01f;
    else if (r_b >= 100.0f)
        r_b = 100.0f;
    float min_step = 1.0f / r_b;

    float r_a = rate_a;
    if (r_a < 0.01f)
        r_a = 0.01f;
    else if (r_a >= 100.0f)
        r_a = 100.0f;
    float max_step = 1.0f / r_a;

    accumulated_time += delta_time;
    if (accumulated_time >= min_step) {
        if (accumulated_time < max_step) {
            StepFixedTimestep(0);
            accumulated_time = 0.0f;
            return;
        }
        StepFixedTimestep(0);
        accumulated_time -= max_step;
        if (accumulated_time > max_step)
            accumulated_time = max_step;
    }
}

void OGLTextureProcedure::ParseSettings(const char*) {}
void OGLTextureProcedure::Reset(uchar) {}
void OGLTextureProcedure::Slot18(int, int) {}
void OGLTextureProcedure::StepFixedTimestep(int) {}
void OGLTextureProcedure::Drag(uint, float, float) {}
void OGLTextureProcedure::Click(uint, float, float) {}
void OGLAnimatedProcedure::WritePixel(int, int, float) {}
void OGLGlassProcedure::Slot38(uint, float, float) {}
void OGLWaterProcedure::UnregisterSlot() {}

// 0x200039c0: OGLWaterProcedure::WriteWaterProcedureHeightSample
void OGLWaterProcedure::WritePixel(int x, int y, float value) {
    pSimulation_buffer[y + (y << width_shift)] = (uchar)(int)value;
}

// 0x20003c70: OGLWaterProcedure::ResetWaterSimulationState
void OGLWaterProcedure::Reset(uchar flags) {
    if ((flags & 2) != 0) {
        for (int i = 0; i < (width * height) / 2; i++) {
            ((uchar*)pSimulation_buffer)[i] = 0x80;
        }
    }
    if ((flags & 1) != 0) {
        nDrop_count = 0;
    }
}

// 0x20007190: OGLSparksProcedure::WriteSparkProcedurePixel
void OGLSparksProcedure::WritePixel(int x, int y, float value) {
    pixel_data[x + (y << width_shift)] = (uchar)(int)value;
}

// 0x200071c0: OGLSparksProcedure::ResetSparkProcedureFlag
void OGLSparksProcedure::Reset(uchar flags) {
    if ((flags & 1) != 0) {
        active_count = 0;
        bFirst_frame_flag = 0;
    }
}
