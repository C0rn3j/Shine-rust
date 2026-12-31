#include "ogl_texture.h"
#include "ogl_effector.h"
#include "ogl_shader_eval.h"
#include "ogl_script.h"
#include "ogl_programs.h"

extern "C" {
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
OGLPixelShader* __cdecl FindOrCreatePixelShader(char* name, int existing_only);
OGLVertexProgram* __cdecl FindOrCreateVertexProgram(char* name, int existing_only);
extern OGLRenderer* g_pRenderer;
}

static OGLScriptKeyword g_hwLayerKeywords[] = {
    { 1, "Layer" },
    { 2, "PShader" },
    { 0, 0 }
};

static OGLScriptKeyword g_hwSectionKeywords[] = {
    { 1, "VProgram" },
    { 2, "DeclareVProgram" },
    { 3, "ShadeLayer" },
    { 4, "DeclarePShader" },
    { 0, 0 }
};

struct OGLHwLayerRaw {
    uchar pad_00[0x0c];
    void* alpha_gen_wave;
    uchar pad_10[0x04];
    void* rgb_gen_wave;
    OGLTArray<OGLTextureLayer*> texture_layers;
};

struct OGLHwRawArray {
    void* data;
    int count;
    int capacity;
    void FreeRendererDynamicArray();
};

struct OGLHwPassInline {
    OGLTArray<OGLEffectorHardwarePassEntry> entries;
    OGLVertexProgramInterface* hardware_program;
    OGLHwPassInline() : hardware_program(0) {}
    ~OGLHwPassInline() {
        if (hardware_program) {
            delete hardware_program;
            hardware_program = 0;
        }
        for (int i = 0; i < entries.count; ++i) {
            OGLEffectorLayer& layer = entries[i];
            if (layer.alpha_gen_wave) {
                delete (char*)layer.alpha_gen_wave;
                layer.alpha_gen_wave = 0;
            }
            if (layer.rgb_gen_wave) {
                delete (char*)layer.rgb_gen_wave;
                layer.rgb_gen_wave = 0;
            }
            for (int j = 0; j < layer.texture_layers.count; ++j) {
                if (layer.texture_layers[j])
                    layer.texture_layers[j]->DeleteTextureLayer(1);
            }
            ((OGLHwRawArray*)&layer.texture_layers)->FreeRendererDynamicArray();
        }
        ((OGLHwRawArray*)&entries)->FreeRendererDynamicArray();
    }
};

struct OGLEffMgrHw : OGLEffectorManager {
    int ParseHardwareEffectorLayer(OGLEffector* effect, char* line, OGLHwPassInline* pass);
    OGLHwPassInline* ParseHardwareEffectorSection(OGLEffector* effect, char* line);
};

// 0x20058de0: ParseHardwareEffectorLayer
int OGLEffMgrHw::ParseHardwareEffectorLayer(OGLEffector* effect, char* line, OGLHwPassInline* pass) {
    try {
        int index = pass->entries.count;
        pass->entries.capacity = index + 1;
        pass->entries.count = index + 1;
        pass->entries.Realloc();
        memset(&pass->entries[index], 0, (pass->entries.count - index) * sizeof(OGLEffectorHardwarePassEntry));
        OGLEffectorHardwarePassEntry* entry = &pass->entries[index];
        entry->state_flags = 0x100;
        char* name;
        char* value;
        int token;
        while ((token = ParseScriptNamedToken(&line, g_hwLayerKeywords, &name, &value)) > 0) {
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
    } OGL_CATCH("CRender3DOpenGL::mfParseHardwareLayer")
}

// 0x20058f80: ParseHardwareEffectorSection
OGLHwPassInline* OGLEffMgrHw::ParseHardwareEffectorSection(OGLEffector* effect, char* line) {
    try {
        if (!g_nEffector_script_bank) {
            g_pEngine_import->methods->log(g_pEngine_import, 3,
                "Hardware section not allowed for Effector '%s'\n", effect->name);
            return 0;
        }
        OGLHwPassInline* pass = new OGLHwPassInline();
        effect->draw_routine = g_pRenderer->GetEffectorDrawRoutineByMode(6);
        char* name;
        char* value;
        int token;
        while ((token = ParseScriptNamedToken(&line, g_hwSectionKeywords, &name, &value)) > 0) {
            switch (token) {
            case 2: {
                OGLVertexProgram* vp = FindOrCreateVertexProgram(name, 0);
                if (vp && !vp->ParseVertexProgramScript(value, effect))
                    delete vp;
                delete pass;
                pass = 0;
                break;
            }
            case 4: {
                OGLPixelShader* ps = FindOrCreatePixelShader(name, 0);
                if (ps && !ps->ParsePixelShaderScripts(value, effect))
                    delete ps;
                delete pass;
                pass = 0;
                break;
            }
            case 1: {
                OGLVertexProgram* vp = FindOrCreateVertexProgram(value, 1);
                pass->hardware_program = vp;
                if (vp)
                    vp->CompileAndUploadVertexProgram();
                break;
            }
            case 3:
                ParseHardwareEffectorLayer(effect, value, pass);
                break;
            }
        }
        return pass;
    } OGL_CATCH("CRender3DOpenGL::mfParseHardware")
}
