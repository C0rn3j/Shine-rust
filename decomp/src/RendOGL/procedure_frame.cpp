#include "ogl_proc.h"
#include "ogl_texture.h"

extern "C" {
uchar *g_pSparkFilterPixels, *g_pSparkFilterHeat;
int g_nSparkFilterWidth, g_nSparkFilterHeight;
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
            g_pSparkFilterPixels = pixel_data;
            g_pSparkFilterHeat = heat_lookup;
            g_nSparkFilterWidth = width;
            g_nSparkFilterHeight = height;
            if (nFilter_variant & 1) SparksRunPatchedFilterVariantB();
            else SparksRunPatchedFilterVariantA();
            UpdateSparkType22PixelOverrides();
        }
    } OGL_CATCH("CSparksProcedure::mfFrame")
}
