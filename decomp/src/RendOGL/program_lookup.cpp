#include "ogl_programs.h"

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(strcpy)
}

template<class T>
static inline T* FindProgram(char* name, int existing_only, const char* diagnostic) {
    if (!name || !*name) return 0;
    int i;
    for (i = 0; i < T::registry.count; ++i) {
        T* item = T::registry[i];
        if (item && !_stricmp(name, item->name)) return T::registry[i];
    }
    if (existing_only) {
        g_pEngine_import->methods->log(g_pEngine_import, 3, diagnostic, name);
        return 0;
    }
    T* item = new T;
    strcpy(item->name, name);
    item->registry_index = i;
    T::registry.Append(item);
    return item;
}

extern "C" OGLPixelShader* __cdecl FindOrCreatePixelShader(char* name, int existing_only) {
    return FindProgram<OGLPixelShader>(name, existing_only, "Couldn't find Pixel Shader '%s'\n");
}

extern "C" OGLVertexProgram* __cdecl FindOrCreateVertexProgram(char* name, int existing_only) {
    return FindProgram<OGLVertexProgram>(name, existing_only, "Couldn't find VertexProgram '%s'\n");
}
