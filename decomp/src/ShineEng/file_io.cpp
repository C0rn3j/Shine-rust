#include "static_arrays.h"

struct _iobuf;

extern "C" {
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
long __cdecl FileGetLengthPreservePosition(_iobuf*);
void __cdecl FileReadExactOrLog(_iobuf*, void*, unsigned);

// 0x10124fe0: only an open failure returns early. A short read is logged
// by FileReadExactOrLog and the caller still gets the original length.
int __cdecl FileLoadAllocatedNullTerminated(char* path, void** out) {
    *out = 0;
    _iobuf* file = fopen(path, "rb");
    if (!file)
        return -1;

    unsigned length = FileGetLengthPreservePosition(file);
    unsigned size = length + 1;
    char* buffer = !size ? 0 : (char*)g_pMemoryAllocator->Allocate(size, (unsigned)"malloc");
    buffer[length] = 0;
    FileReadExactOrLog(file, buffer, length);
    fclose(file);
    *out = buffer;
    return length;
}
}
