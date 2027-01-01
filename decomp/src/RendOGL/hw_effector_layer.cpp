#include "ogl_texture.h"
#include "ogl_effector.h"
#include "ogl_shader_eval.h"
#include "ogl_script.h"
#include "ogl_programs.h"

extern "C" {
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
OGLPixelShader* __cdecl FindOrCreatePixelShader(char* name, int existing_only);
OGLScriptKeyword DAT_200a6ed0[] = {
    { 1, "Layer" },
    { 2, "PShader" },
    { 0, 0 }
};
}

// 0x20058de0
int OGLEffectorManager::ParseHardwareEffectorLayer(OGLEffector* effect, char* line, OGLHardwarePass* pass) {
    try {
        int index = pass->entries.count;
        int old_count = pass->entries.count;
        pass->entries.capacity = index + 1;
        pass->entries.count = index + 1;
        pass->entries.Realloc();
        memset(&pass->entries[old_count], 0,
               (pass->entries.count - old_count) * sizeof(OGLEffectorHardwarePassEntry));
        OGLEffectorHardwarePassEntry* entry = &pass->entries[index];
        entry->state_flags = 0x100;
        char* name;
        char* value;
        int token;
        while ((token = ParseScriptNamedToken(&line, DAT_200a6ed0, &name, &value)) > 0) {
            switch (token) {
            case 1:
                if (EffectorCompileLayer(effect, index, value, entry) && index > 0) {
                    if (!(entry->state_flags & 0xff) && !(effect->flags & 1)) {
                        g_pEngine_import->methods->log(g_pEngine_import, 3,
                            "Effector '%s' has opaque maps defined after layer 0!!!\n", effect->name);
                    }
                    if ((entry->state_flags & 0x100) && !(effect->flags & 1)) {
                        g_pEngine_import->methods->log(g_pEngine_import, 3,
                            "Effector '%s' has depthmask enabled after layer 0!!!\n", effect->name);
                    }
                }
                break;
            case 2: {
                OGLPixelShader* shader = FindOrCreatePixelShader(value, 1);
                entry->pixel_shader = shader;
                if (shader)
                    shader->CompileAndUploadPixelShader();
                break;
            }
            }
        }
        return 1;
    } OGL_CATCH("CEffector::mfCompileHWShadeLayer")
}
