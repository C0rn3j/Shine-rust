#ifndef SHINE_DECOMP_OGL_RENDER_KEY_H
#define SHINE_DECOMP_OGL_RENDER_KEY_H

#include "ogl_types.h"

struct OGLRenderKeyPair {
    uint key;
    uint element;
};
typedef char OGLRenderKeyPair_size_check[(sizeof(OGLRenderKeyPair) == 8) ? 1 : -1];

extern "C" {
extern OGLRenderKeyPair g_aRender_key_queue[65536];
extern uint g_render_key_queue_count;
void __cdecl SortRenderKeyPointerPairs(OGLRenderKeyPair*, int);
}

#endif
