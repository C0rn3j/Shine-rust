#include "ogl_pbuffer.h"
#include "ogl_runtime.h"
#include "ogl_calls.h"

extern "C" {
__declspec(dllimport) uint __stdcall GetLastError();
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
}

#define WGL_CALL(ret, name, args) ((ret (__stdcall *) args)g_pfnActive_LogWgl##name)
#define wglQueryPbufferARB WGL_CALL(int, QueryPbufferARB, (void*, int, int*))
#define PBUFFER_ERROR(text) g_pEngine_import->methods->log(g_pEngine_import, 3, text)

OGLWindowsPbuffer::OGLWindowsPbuffer(int w, int h, uint options) {
    dc = 0;
    context = 0;
    handle = 0;
    flags = options;
    width = w;
    height = h;
}

inline void OGLWindowsPbuffer::ReleaseResources() {
    if (handle) {
        WGL_CALL(int, DeleteContext, (void*))(context);
        WGL_CALL(int, ReleasePbufferDCARB, (void*, void*))(handle, dc);
        WGL_CALL(int, DestroyPbufferARB, (void*))(handle);
    }
}

OGLWindowsPbuffer::~OGLWindowsPbuffer() {
    ReleaseResources();
}

void OGLWindowsPbuffer::RecreateLostWindowsPbuffer() {
    int lost = 0;
    wglQueryPbufferARB(handle, 0x2036, &lost);
    if (lost) {
        ReleaseResources();
        CreateWindowsPbufferResources(0);
    }
}

int OGLWindowsPbuffer::CreateWindowsPbufferResources(int share_lists) {
    void* current_dc = WGL_CALL(void*, GetCurrentDC, ())();
    void* current_context = WGL_CALL(void*, GetCurrentContext, ())();
    int formats[256];
    float float_attributes[64];
    int attributes[64];
    uint count;
    memset(float_attributes, 0, sizeof(float_attributes));
    memset(attributes, 0, sizeof(attributes));
    attributes[0] = 0x202d;
    attributes[1] = 1;
    attributes[2] = 0x2013;
    attributes[3] = 0x202c;
    if (!(flags & 2)) attributes[3] = 0x202b;
    int i = 2;
    if (flags & 4) {
        attributes[i * 2] = 0x2011;
        attributes[i * 2 + 1] = 1;
        ++i;
    }
    if (flags & 8) {
        attributes[i * 2] = 0x2022;
        attributes[i * 2 + 1] = 1;
        ++i;
    }
    if (flags & 16) {
        attributes[i * 2] = 0x2023;
        attributes[i * 2 + 1] = 1;
        ++i;
    }
    if (flags & 32) {
        attributes[i * 2] = 0x201d;
        attributes[i * 2 + 1] = 1;
        ++i;
    }
    attributes[i * 2] = 0x2010;
    attributes[i * 2 + 1] = 1;
    if (!WGL_CALL(int, ChoosePixelFormatARB, (void*, int*, float*, uint, int*, uint*))(
            current_dc, attributes, float_attributes, 256, formats, &count)) {
        PBUFFER_ERROR("PBuffer creation error:  Couldn't find a suitable pixel format.\n");
        return 0;
    }
    attributes[0] = 0;
    handle = WGL_CALL(void*, CreatePbufferARB, (void*, int, int, int, int*))(
        current_dc, formats[0], width, height, attributes);
    if (!handle) {
        uint error = GetLastError();
        PBUFFER_ERROR("PBuffer creation error:  wglCreatePbufferARB() failed\n");
        if (error == 2000) PBUFFER_ERROR("ERROR_INVALID_PIXEL_FORMAT\n");
        else if (error == 1450) PBUFFER_ERROR("ERROR_NO_SYSTEM_RESOURCES\n");
        else if (error == 13) PBUFFER_ERROR("ERROR_INVALID_DATA\n");
        return 0;
    }
    dc = WGL_CALL(void*, GetPbufferDCARB, (void*))(handle);
    if (!dc) {
        PBUFFER_ERROR("PBuffer creation error:  wglGetPbufferDCARB() failed\n");
        return 0;
    }
    context = WGL_CALL(void*, CreateContext, (void*))(dc);
    if (!context) {
        PBUFFER_ERROR("PBuffer creation error:  wglCreateContext() failed\n");
        return 0;
    }
    if (share_lists && !WGL_CALL(int, ShareLists, (void*, void*))(current_context, context)) {
        PBUFFER_ERROR("PBuffer: wglShareLists() failed\n");
        return 0;
    }
    wglQueryPbufferARB(handle, 0x2034, &width);
    return wglQueryPbufferARB(handle, 0x2035, &height);
}

int OGLWindowsPbuffer::MakeWindowsPbufferCurrent() {
    if (!WGL_CALL(int, MakeCurrent, (void*, void*))(dc, context)) {
        PBUFFER_ERROR("SPBuffer::mfMakeCurrent() failed.\n");
        return 0;
    }
    return 1;
}
