#ifndef SHINE_DECOMP_OGL_CVARS_H
#define SHINE_DECOMP_OGL_CVARS_H

#include "ogl_types.h"

struct ShineConsoleVariable {
    char *name, *default_value;
    uint flags;
    float numeric_value;
    int integer_value;
    char* string_value;
    ShineConsoleVariable *next, *prev, *modified_next, *modified_prev;

    int GetInt() const { return integer_value; }
    const char* GetString() const { return string_value; }
};
typedef char CheckCvarSize[sizeof(ShineConsoleVariable) == 40 ? 1 : -1];
typedef void (__cdecl *OGLCvarCallback)(ShineConsoleVariable*);

extern "C" {
extern OGLCvarCallback g_pfnRegister_cvar, g_pfnUnregister_cvar;
#define CVAR(name, value, flags) extern ShineConsoleVariable g_cvar_##name;
#include "ogl_cvars.inc"
#undef CVAR
}

#endif
