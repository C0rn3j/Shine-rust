#ifndef SHINE_DECOMP_OGL_SCENE_OBJECT_H
#define SHINE_DECOMP_OGL_SCENE_OBJECT_H

#include "ogl_scene_entry.h"

extern "C" void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)

// The standalone 0x400-byte object and the 0x46c-byte pool entries
// initialize only the orientation, flags and two pointers.
inline OGLSceneObject::OGLSceneObject() {
    memset(origin, 0, sizeof(origin) + sizeof(aRender_axis));
    render_flags = 0;
    client_effect = 0;
    effector = 0;
}

#endif
