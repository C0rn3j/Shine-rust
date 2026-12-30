#ifndef SHINE_DECOMP_OGL_WATER_INIT_H
#define SHINE_DECOMP_OGL_WATER_INIT_H

#include "ogl_proc.h"

#ifdef OGL_INLINE_WATER_INIT
inline
#endif
OGLWaterProcedure::OGLWaterProcedure() {
    pSimulation_buffer = 0;
    bSimulation_frame = 0;
    for (int i = 0; i < 1536; ++i) {
        int value = i / 2 - 256 + (i - 200 < 256);
        if (value < 0) value = 0;
        else if (value > 255) value = 255;
        aColor_lookup[i] = (uchar)value;
    }
}

#endif
