#ifndef SHINE_DECOMP_OGL_PROC_INIT_H
#define SHINE_DECOMP_OGL_PROC_INIT_H

#include "ogl_proc.h"

#ifdef OGL_INLINE_PROC_INIT
inline
#endif
OGLTextureProcedure::OGLTextureProcedure() {
    rate_b = 0.0f;
    rate_a = 0.0f;
    texture = 0;
    direct_bind = 0;
    flags |= 8;
    warmup_target = 0;
    warmup_done = 0;
    accumulated_time = 0.0f;
    last_time = 0.0f;
}

#ifdef OGL_INLINE_PROC_INIT
inline
#endif
OGLAnimatedProcedure::OGLAnimatedProcedure() {
    flags |= 3;
    InitProcedureSharedLookupTables();
    sequence_counter = 0;
    sequence_base = 0;
    frame_counter = 0;
}

#endif
