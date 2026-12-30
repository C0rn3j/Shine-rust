#include "ogl_programs.h"
#include "ogl_shader_eval.h"
#include "ogl_effector.h"

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
float __cdecl ParseScriptFloat(const char*);
float __cdecl EvaluateEffectorWaveformAtGlobalTime(OGLEffectorWaveform*);
}

struct OGLConstantComponent : OGLProgramComponent {
    float constant;
    virtual float Value() { return constant; }
};
struct OGLWaveComponent : OGLProgramComponent {
    OGLEffectorWaveform wave;
    virtual float Value() { return EvaluateEffectorWaveformAtGlobalTime(&wave); }
};

int OGLVertexProgram::ParseVertexProgramParameterComponent(int index, OGLProgramParameter* param,
                                                           char* type, char* text, OGLEffector* effect) {
    if (index >= 4 || index < 0 || !param) return 0;
    if (type && *type) {
        if (!_stricmp(type, "Wave")) {
            OGLWaveComponent* item = new OGLWaveComponent;
            param->component[index] = item;
            g_Effector_manager.ParseEffectorWaveform(&item->wave, text);
            return 1;
        }
        g_pEngine_import->methods->log(g_pEngine_import, 3,
            "Unknown component type '%s' for params section in Effector '%s'\n", type, effect->name);
        return 0;
    }
    OGLConstantComponent* item = new OGLConstantComponent;
    item->constant = ParseScriptFloat(text);
    param->component[index] = item;
    return 1;
}
