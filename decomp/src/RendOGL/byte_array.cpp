#include "ogl_renderer.h"
#include "ogl_array.h"

extern "C" __declspec(dllimport) void* __cdecl memmove(void*, const void*, uint);

OGLByteStorage::~OGLByteStorage() {
    try {
        if (data) g_ppMemory_allocator->free_allocation(data);
        data = 0;
        count = capacity = 0;
    } OGL_CATCH("CBArray::~CBArray")
}

OGLByteArray::OGLByteArray(int size) : OGLByteStorage(size) {}

#define ARRAY_ASSERT(condition, text, line) \
    if (!(condition)) g_pEngine_import->methods->fatal(g_pEngine_import, \
        "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", \
        text, "..\\..\\Shared/TCommon.h", line)

uchar& OGLByteArray::operator()(int i) {
    try {
        ARRAY_ASSERT(i >= 0, "i>=0", 736);
        ARRAY_ASSERT(i <= count, "i<=ArrayNum", 737);
        ARRAY_ASSERT(capacity >= count, "ArrayMax>=ArrayNum", 738);
        return data[i];
    } OGL_CATCH("TUArray::operator()")
}

const uchar& OGLByteArray::operator()(int i) const {
    try {
        ARRAY_ASSERT(i >= 0, "i>=0", 745);
        ARRAY_ASSERT(i <= count, "i<=ArrayNum", 746);
        ARRAY_ASSERT(capacity >= count, "ArrayMax>=ArrayNum", 747);
        return data[i];
    } OGL_CATCH("TUArray::operator()")
}
#undef ARRAY_ASSERT

void OGLByteArray::ClearByteArrayAndReserve(int size) {
    try {
        ClearTArrayAndReserveByStride(1, size);
    } OGL_CATCH("TUArray::Empty")
}

void OGLByteStorage::ClearTArrayAndReserveByStride(int stride, int size) {
    try {
        count = 0;
        capacity = size;
        data = (uchar*)ReallocateMemory(data, stride * capacity, "TArray");
    } OGL_CATCH("CBArray::Empty")
}

void OGLByteArray::RemoveByteArrayRange(int start, int length) {
    if (length) {
        memmove(data + start, data + start + length, count - start - length);
        count -= length;
    }
}
