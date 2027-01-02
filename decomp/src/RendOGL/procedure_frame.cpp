#include "ogl_proc.h"
#include "ogl_texture.h"

extern "C" {
#pragma data_seg("data")
uchar *g_pSparkFilterPixels = 0, *g_pSparkFilterHeat = 0;
int g_nSparkFilterWidth = 0, g_nSparkFilterHeight = 0;
uchar* g_pSparkFilterEnd = 0;
int g_nSparkFilterSpanA = 0, g_nSparkFilterSpanB = 0;
uchar* g_pSparkFilterRowEnd = 0;
uint g_dwSparkFilterFirstPixel = 0;
// Variant A preserves one row for wraparound; variant B preserves two.
// Inferred capacity from the next aligned kernel at 0x205909e0.
uchar g_abSparkFilterRows[65536] = { 0 };
#pragma data_seg()

void __cdecl SparksRunPatchedFilterVariantA();
void __cdecl SparksRunPatchedFilterVariantB();
}

static inline void AdvanceWater(OGLWaterProcedure* water) {
    water->ApplyWaterDropsToSimulationBuffers();
    DispatchWaterSimulationKernel(water->pixel_data, water->pSimulation_buffer,
        water->aWave_lookup, water->aColor_lookup, water->width, water->height,
        ++water->bSimulation_frame);
}

void OGLWaterWarpProcedure::StepFixedTimestep(int force) {
    try {
        if (width < 8 || height < 8) return;
        if (!force) AdvanceWater(this);
        WarpWaterSourceTexture();
    } OGL_CATCH("CWaterProcedure::mfFrame")
}

void OGLWaterPhongProcedure::StepFixedTimestep(int force) {
    try {
        if (width < 8 || height < 8) return;
        if (!force) AdvanceWater(this);
        if (warp_enabled) WarpWaterPhongSourceTexture();
    } OGL_CATCH("CWaterPhongProcedure::mfFrame")
}

static inline void SetSparkFilterInputs(uchar* pixels, uchar* heat, int width, int height) {
    g_pSparkFilterPixels = pixels;
    g_pSparkFilterHeat = heat;
    g_nSparkFilterWidth = width;
    g_nSparkFilterHeight = height;
}

void OGLSparksProcedure::StepFixedTimestep(int force) {
    try {
        if (width < 8 || height < 8) return;
        if (!texture) g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", "mSource",
            "F:\\prejects\\shine2\\RENDERDLL\\Common\\ProcTextures\\TexProcs.cpp", 0xe6d);
        if (!texture->indexed_pixels) g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", "mSource->Data",
            "F:\\prejects\\shine2\\RENDERDLL\\Common\\ProcTextures\\TexProcs.cpp", 0xe6e);
        pixel_data = texture->indexed_pixels;
        if (!force) {
            UpdateSparkRecordsAndPixels();
            if (nFilter_variant & 1) {
                SetSparkFilterInputs(pixel_data, heat_lookup, width, height);
                SparksRunPatchedFilterVariantB();
            } else {
                SetSparkFilterInputs(pixel_data, heat_lookup, width, height);
                SparksRunPatchedFilterVariantA();
            }
            UpdateSparkType22PixelOverrides();
        }
    } OGL_CATCH("CSparksProcedure::mfFrame")
}
