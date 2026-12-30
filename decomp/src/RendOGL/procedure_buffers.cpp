#include "ogl_proc.h"
#include "ogl_texture.h"

extern "C" void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)

void OGLWaterProcedure::InitTextureProcedureDimensions() {
    OGLTextureProcedure::InitTextureProcedureDimensions();
    width_mask = width - 1;
    height_mask = height - 1;
    if (!pSimulation_buffer) {
        pSimulation_buffer = AllocateTextureBytes(width * height / 2);
        memset(pSimulation_buffer, 128, width * height / 2);
    }
}

static inline void AllocatePixels(OGLTextureProcedure* proc) {
    int size = proc->width * proc->height;
    proc->pixel_data = new uchar[size];
    memset(proc->pixel_data, 0, size);
}

void OGLWaterWarpProcedure::InitTextureProcedureDimensions() {
    OGLWaterProcedure::InitTextureProcedureDimensions();
    if (nCached_wave_amplitude != bWave_amplitude) {
        for (int i = 0; i < 1024; ++i) {
            int wave = (int)((i - 511) * (bWave_amplitude / 512.0f));
            if (wave < -128) wave = -128;
            else if (wave > 127) wave = 127;
            aWave_lookup[i] = (uchar)wave;
        }
        nCached_wave_amplitude = bWave_amplitude;
    }
    AllocatePixels(this);
}

void OGLWaterPhongProcedure::InitTextureProcedureDimensions() {
    OGLWaterProcedure::InitTextureProcedureDimensions();
    BuildWaterPhongLookupTable();
    AllocatePixels(this);
}

void OGLGlassProcedure::InitTextureProcedureDimensions() {
    OGLTextureProcedure::InitTextureProcedureDimensions();
    width_mask = width - 1;
    height_mask = height - 1;
    if (width < 8 || height < 8) glass_texture = 0;
    else if (!glass_texture || width != glass_texture->width) glass_texture = 0;
    else if (height != glass_texture->height) glass_texture = 0;
    else software_mode = 0;
    force_update = 1;
    AllocatePixels(this);
}
