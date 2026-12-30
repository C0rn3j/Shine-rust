#ifndef SHINE_DECOMP_OGL_BIND_H
#define SHINE_DECOMP_OGL_BIND_H

#include "ogl_calls.h"
#include "ogl_renderer.h"

static inline void BindTexture2DImpl(OGLRenderer* renderer, uint handle) {
    if (renderer->bound_texture[renderer->active_texture_unit] != handle) {
        renderer->bound_texture[renderer->active_texture_unit] = handle;
        glBindTexture(0xde1, handle);
    }
}

#endif
