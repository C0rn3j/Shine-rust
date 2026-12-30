#include "ogl_renderer.h"

#define ARRAY_ASSERT(condition, text, line) \
    if (!(condition)) g_pEngine_import->methods->fatal(g_pEngine_import, \
        "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", \
        text, "..\\..\\Shared/TCommon.h", line)

struct OGLBS {
    uchar* data;
    int count, capacity;
    ~OGLBS();
};

struct OGLBA : OGLBS {
    void ClearByteArrayAndReserve(int);
    void RemoveByteArrayRange(int, int);
    ~OGLBA() {
        ARRAY_ASSERT(count >= 0, "ArrayNum>=0", 729);
        ARRAY_ASSERT(capacity >= count, "ArrayMax>=ArrayNum", 730);
        RemoveByteArrayRange(0, count);
    }
};

struct OGLByteArrayDestroy : OGLBA {
    ~OGLByteArrayDestroy();
};

// 0x20025ac0: OGLTArrayHeader::DestroyByteArrayWithRangeClear
OGLByteArrayDestroy::~OGLByteArrayDestroy() {
    ClearByteArrayAndReserve(0);
}
