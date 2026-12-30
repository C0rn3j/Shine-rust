#include "ogl_texture.h"

extern "C" {
extern uchar DAT_2021469c;
void* __cdecl memcpy(void*, const void*, uint);
#pragma intrinsic(memcpy)
}

OGLMapName::OGLMapName() {}

static inline int CheckedLength(const OGLByteArray& str) {
    if (str.count < 0)
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "ArrayNum>=0", "..\\..\\Shared/TCommon.h", 595);
    if (str.capacity < str.count)
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "ArrayMax>=ArrayNum", "..\\..\\Shared/TCommon.h", 596);
    return str.count;
}

OGLMapName& OGLMapName::operator=(const OGLMapName& src) {
    if (this != &src) {
        count = capacity = CheckedLength(src);
        data = (uchar*)ReallocateMemory(data, count, "TArray");
        if (count) memcpy(&(*this)(0), CheckedLength(src) ? &src(0) : &DAT_2021469c, count);
    }
    return *this;
}

OGLEffectorTextureSequence& OGLEffectorTextureSequence::operator=(const OGLEffectorTextureSequence& src) {
    first_texture = src.first_texture;
    map_name = src.map_name;
    random_start = src.random_start;
    frame_count = src.frame_count;
    loop_enabled = src.loop_enabled;
    frame_time = src.frame_time;
    return *this;
}

template struct OGLTArray<OGLTextureLayer*>;
template struct OGLTArray<OGLEffectorHardwarePassEntry>;
