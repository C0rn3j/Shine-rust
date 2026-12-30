#ifndef SHINE_DECOMP_OGL_LAYER_CLEANUP_H
#define SHINE_DECOMP_OGL_LAYER_CLEANUP_H

#include "ogl_texture.h"
#include "ogl_texcoord.h"
#include "ogl_byte_cleanup.h"

// The build-entry destructor inlines this cleanup. The texture layer unit
// also emits the out-of-line copy used when destroying separate layers.
#ifdef OGL_INLINE_LAYER_CLEANUP
inline
#endif
OGLTextureLayer::~OGLTextureLayer() {
    for (int i = 0; i < modifiers.count; ++i)
        if (modifiers[i]) delete modifiers[i];
    modifiers.Free();
    if (animation) {
        delete animation;
        animation = 0;
    }
}

#endif
