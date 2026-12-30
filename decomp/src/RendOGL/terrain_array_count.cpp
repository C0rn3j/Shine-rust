#include "ogl_terrain.h"

struct OGLCheckedArray {
    void* data;
    int count;
    int capacity;
    int GetCheckedCount();
};

// 0x200264d0: GetTArrayCheckedCount
int OGLCheckedArray::GetCheckedCount() {
    if (count < 0)
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "ArrayNum>=0", "..\\..\\Shared/TCommon.h", 595);
    if (capacity < count)
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "ArrayMax>=ArrayNum", "..\\..\\Shared/TCommon.h", 596);
    return count;
}
