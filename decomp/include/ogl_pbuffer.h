#ifndef SHINE_DECOMP_OGL_PBUFFER_H
#define SHINE_DECOMP_OGL_PBUFFER_H

#include "ogl_types.h"

struct OGLWindowsPbuffer {
    void *dc, *context, *handle;
    uint flags;
    int width, height;

    OGLWindowsPbuffer(int, int, uint);
    ~OGLWindowsPbuffer();
    void ReleaseResources();
    void RecreateLostWindowsPbuffer();
    int CreateWindowsPbufferResources(int share_lists);
    int MakeWindowsPbufferCurrent();
};
typedef char CheckPbufferSize[sizeof(OGLWindowsPbuffer) == 24 ? 1 : -1];

#endif
