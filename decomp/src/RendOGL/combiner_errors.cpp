#include "ogl_types.h"
#include "ogl_combiner_errors.h"

extern "C" {
__declspec(dllimport) void* __cdecl malloc(uint size);
__declspec(dllimport) void __cdecl free(void* ptr);
__declspec(dllimport) char* __cdecl _strdup(const char* str);
__declspec(dllimport) int __cdecl sprintf(char* dst, const char* format, ...);
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
}

OGLCombinerErrorList::OGLCombinerErrorList() {
    messages = (char**)malloc(32 * sizeof(char*));
    memset(messages, 0, 32 * sizeof(char*));
    count = 0;
}

OGLCombinerErrorList::~OGLCombinerErrorList() {
    Clear();
    if (messages) {
        free(messages);
        messages = 0;
    }
}

void OGLCombinerErrorList::Clear() {
    for (int i = 0; i < count; ++i) {
        if (messages[i]) {
            free(messages[i]);
            messages[i] = 0;
        }
    }
    count = 0;
}

void OGLCombinerErrorList::Append(const char* message) {
    if (count < 32) {
        messages[count] = _strdup(message);
        ++count;
    }
}

void OGLCombinerErrorList::AppendLine(const char* message, int line) {
    char buffer[256];
    // At 0x20053e1d only the line number is pushed, despite the %s.
    sprintf(buffer, "error on line %d: %s", line);
    Append(buffer);
}

char** OGLCombinerErrorList::Storage() {
    return messages;
}
