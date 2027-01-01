#include "ogl_texture.h"
#include "ogl_effector.h"
#include "ogl_shader_eval.h"
#include "ogl_script.h"
#include "ogl_programs.h"

extern "C" {
OGLPixelShader* __cdecl FindOrCreatePixelShader(char* name, int existing_only);
OGLVertexProgram* __cdecl FindOrCreateVertexProgram(char* name, int existing_only);
extern OGLRenderer* g_pRenderer;
void __fastcall FreeRendererDynamicArray(void*);

OGLScriptKeyword DAT_200a6ee8[] = {
    { 1, "VProgram" },
    { 2, "DeclareVProgram" },
    { 3, "ShadeLayer" },
    { 4, "DeclarePShader" },
    { 0, 0 }
};

}

// Local view of OGLHardwarePass with the inlined cleanup used by this parser.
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
                delete layer.alpha_gen_wave;
                layer.alpha_gen_wave = 0;
            }
            if (layer.rgb_gen_wave) {
                delete layer.rgb_gen_wave;
                layer.rgb_gen_wave = 0;
            }
            for (int j = 0; j < layer.texture_layers.count; ++j) {
                if (layer.texture_layers[j])
                    layer.texture_layers[j]->DeleteTextureLayer(1);
            }
            FreeRendererDynamicArray(&layer.texture_layers);
        }
        entries.Free();
    }
};

typedef char CheckPassLayout[sizeof(OGLHwPassInline) == sizeof(OGLHardwarePass) ? 1 : -1];

static inline void ReleasePass(OGLHwPassInline*& pass) {
    delete pass;
    pass = 0;
}

// 0x20058f80: ParseHardwareEffectorSection
OGLHardwarePass* OGLEffectorManager::ParseHardwareEffectorSection(OGLEffector* effect, char* line) {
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
        while ((token = ParseScriptNamedToken(&line, DAT_200a6ee8, &name, &value)) > 0) {
            switch (token) {
            case 2: {
                OGLVertexProgram* vp = FindOrCreateVertexProgram(name, 0);
                if (vp && !vp->ParseVertexProgramScript(value, effect))
                    delete vp;
                ReleasePass(pass);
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
                ParseHardwareEffectorLayer(effect, value, (OGLHardwarePass*)pass);
                break;
            }
        }
        return (OGLHardwarePass*)pass;
    }
#ifdef RENDD3D8
    OGL_CATCH("CEffector::mfCompileHW")
#else
    OGL_CATCH("CEffector::mfCompile")
#endif
}
