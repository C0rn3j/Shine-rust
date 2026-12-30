#include "ogl_texture.h"

extern "C" {
extern uchar DAT_2021469c;
void* __cdecl memcpy(void*, const void*, uint);
uint __cdecl strlen(const char*);
#pragma intrinsic(memcpy, strlen)
}

struct OGLByteArrBase {
    uchar* data;
    int count, capacity;
    OGLByteArrBase(int n) : data(0), count(n), capacity(n) {
        data = (uchar*)ReallocateMemory(0, count, "TArray");
    }
    ~OGLByteArrBase() { ClearByteArrayAndReserve(0); }
    void ClearByteArrayAndReserve(int) {}
    uchar& operator()(int i);
    const uchar& operator()(int i) const;
};

struct OGLMapNameExtra : OGLByteArrBase {
    OGLMapNameExtra(const char* text);
    const char* GetDataOrEmpty() const;
};

// 0x200265a0: OGLTArrayHeader::InitializeByteArrayFromCString
OGLMapNameExtra::OGLMapNameExtra(const char* text)
    : OGLByteArrBase(*text ? strlen(text) + 1 : 0) {
    if (count) memcpy(&(*this)(0), text, count);
}

// 0x20026770: GetByteArrayDataOrEmpty
const char* OGLMapNameExtra::GetDataOrEmpty() const {
    if (count < 0)
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "ArrayNum>=0", "..\\..\\Shared/TCommon.h", 595);
    if (capacity < count)
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "ArrayMax>=ArrayNum", "..\\..\\Shared/TCommon.h", 596);
    return (const char*)(count ? &(*this)(0) : &DAT_2021469c);
}
