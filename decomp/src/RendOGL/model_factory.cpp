#include "ogl_bsp.h"
#include "ogl_smd.h"
#include "ogl_smm.h"

extern OGLTArray<OGLModelBase*> g_modelRegistry;

inline OGLBspModel::OGLBspModel() {
    model_type = 5;
    visibility_header = 0;
    visibility = 0;
    entity_text = 0;
    static_lightmap_rgba = 0;
    light_grid_point_count = 0;
    area_count = 0;
}

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) char* __cdecl _strlwr(char*);
int __cdecl strcmp(const char*, const char*);
uint __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(strcmp, strlen, strcpy)

OGLModelBase* __cdecl FindOrCreateModelByName(char* name) {
    OGLModelBase* model;
    int i;
    try {
        if (!*name)
            g_pEngine_import->methods->fatal(g_pEngine_import, "CModel::mfFindName: NULL name\n");
        for (i = 0; i < g_modelRegistry.Count(); ++i) {
            model = g_modelRegistry[i];
            if (!_stricmp(model->name, name)) break;
        }
        if (!g_modelRegistry.Count()) {
            g_modelRegistry.Grow(1);
            model = new OGLModelBase;
            strcpy(model->name, "NULL model");
            model->needs_load = 0;
            g_modelRegistry[i] = model;
            model->registry_index = i;
            ++i;
        }
        if (i == g_modelRegistry.Count()) {
            if (*name == '*') {
                model = new OGLInlineBrushModel;
            } else {
                char extension[16];
                strcpy(extension, name + strlen(name) - 4);
                _strlwr(extension);
                if (!strcmp(extension, ".slv")) model = new OGLBspModel;
                else if (!strcmp(extension, ".smd")) model = new OGLSmdModel;
                else if (!strcmp(extension, ".smm")) model = new OGLSmmModel;
                else model = new OGLModelBase;
            }
            if (!model) return 0;
            g_modelRegistry.Grow(1);
            strcpy(model->name, name);
            model->needs_load = 1;
            g_modelRegistry[i] = model;
            model->registry_index = i;
        }
        return model;
    } OGL_CATCH("CModel::mfFindName")
}
}
