#include "ogl_proc.h"

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, uint);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(strcpy)

OGLTextureProcedureType DAT_2009cdb8[] = {
    TEXPROC_WATER, TEXPROC_WATER_PHONG, TEXPROC_WATER_BASE, TEXPROC_SPARKS,
    TEXPROC_GLASS, TEXPROC_UNKNOWN, TEXPROC_END
};

OGLTextureProcedure* FindOrCreateNamedTextureProcedure(char* name, OGLTextureProcedureType type) {
    try {
        char buffer[128];
        strcpy(buffer, name);
        OGLTextureProcedure** items = OGLProcedureRegistry::procedures.data;
        for (int i = 0; i < OGLProcedureRegistry::procedures.count; ++i) {
            OGLTextureProcedure* item = items[i];
            if (!_stricmp(buffer, item->name)) return item;
        }
        OGLTextureProcedure* created = AllocTextureProcedureByType(type);
        if (!created) return 0;
        strncpy(created->name, buffer, 63);
        return created;
    } OGL_CATCH("CTexProcedure::mfForName")
}

OGLTextureProcedure* FindOrCreateTextureProcedureByTypeName(char* type_name, char* name) {
    try {
        for (int i = 0; DAT_2009cdb8[i]; ++i) {
            const char* label;
            switch (DAT_2009cdb8[i]) {
            case TEXPROC_WATER_BASE: label = "WaterBase"; break;
            case TEXPROC_WATER: label = "Water"; break;
            case TEXPROC_SPARKS: label = "Sparks"; break;
            case TEXPROC_WATER_PHONG: label = "WaterPhong"; break;
            case TEXPROC_GLASS: label = "Glass"; break;
            default: label = "Unknown"; break;
            }
            if (!_stricmp(type_name, label))
                return FindOrCreateNamedTextureProcedure(name, DAT_2009cdb8[i]);
        }
        return 0;
    } OGL_CATCH("CTexProcedure::mfCreate")
}
}
