#include "ogl_proc_init.h"

OGLTextureProcedure::~OGLTextureProcedure() {}
OGLAnimatedProcedure::~OGLAnimatedProcedure() {}

OGLWaterProcedure::~OGLWaterProcedure() {
    if (pSimulation_buffer) g_ppMemory_allocator->free_allocation(pSimulation_buffer);
}

OGLWaterWarpProcedure::~OGLWaterWarpProcedure() {
    if (pixel_data) {
        delete[] pixel_data;
        pixel_data = 0;
    }
}

OGLWaterPhongProcedure::~OGLWaterPhongProcedure() {
    if (pixel_data) {
        delete[] pixel_data;
        pixel_data = 0;
    }
}

OGLGlassProcedure::~OGLGlassProcedure() {
    if (pixel_data) {
        delete[] pixel_data;
        pixel_data = 0;
    }
}

// Spark pixels belong to the texture. Only the record array is owned here.
OGLSparksProcedure::~OGLSparksProcedure() {}
