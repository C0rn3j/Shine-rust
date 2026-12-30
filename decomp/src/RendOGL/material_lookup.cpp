#include "ogl_material.h"

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(strcpy)

OGLLightMaterial* __cdecl FindOrAddLightMaterial(char* name) {
    try {
        if (!name || !*name)
            g_pEngine_import->methods->fatal(g_pEngine_import, "SLightMaterial::mfAdd: NULL name\n");
        int i;
        for (i = 0; i < OGLLightMaterial::materials.Count(); ++i) {
            OGLLightMaterial* material = &OGLLightMaterial::materials[i];
            if (!_stricmp(material->name, name)) return material;
        }
        OGLLightMaterial material;
        OGLLightMaterial::materials.AddOne();
        strcpy(material.name, name);
        material.index = i;
        OGLLightMaterial* dest = &OGLLightMaterial::materials[i];
        *dest = material;
        return &OGLLightMaterial::materials[i];
    } OGL_CATCH("SLightMaterial::mfAdd")
}

OGLLightMaterial* __cdecl FindLightMaterialByName(char* name) {
    try {
        if (!name || !*name)
            g_pEngine_import->methods->fatal(g_pEngine_import, "SLightMaterial::mfGet: NULL name\n");
        for (int i = 0; i < OGLLightMaterial::materials.Count(); ++i) {
            OGLLightMaterial* material = &OGLLightMaterial::materials[i];
            if (!_stricmp(material->name, name)) return material;
        }
    } OGL_CATCH("SLightMaterial::mfGet")
    g_pEngine_import->methods->log(g_pEngine_import, 3, "Can't find LightMaterial '%s'\n", name);
    return 0;
}
}
