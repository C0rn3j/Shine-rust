#ifndef SHINE_DECOMP_OGL_BYTE_CLEANUP_H
#define SHINE_DECOMP_OGL_BYTE_CLEANUP_H

#include "ogl_renderer.h"

inline OGLByteArray::~OGLByteArray() {
    if (count < 0)
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "ArrayNum>=0", "..\\..\\Shared/TCommon.h", 729);
    if (capacity < count)
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "ArrayMax>=ArrayNum", "..\\..\\Shared/TCommon.h", 730);
    RemoveByteArrayRange(0, count);
}

#endif
