#include "ogl_script.h"
#include "ogl_shader_eval.h"
#include "ogl_effector.h"

extern "C" {
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
float __cdecl ParseScriptFloat(const char*);
OGLScriptKeyword DAT_200a0c38[] = {
    {1, "Type"}, {2, "Level"}, {3, "Amp"}, {4, "Phase"}, {5, "Freq"}, {6, "Clamp"}, {0, 0}
};
}

void OGLEffectorManager::ParseEffectorWaveform(OGLEffectorWaveform* wave, char* text) {
    wave->clamp_mode = 0;
    char *name, *value;
    int token;
    while ((token = ParseScriptNamedToken(&text, DAT_200a0c38, &name, &value)) > 0) {
        switch (token) {
        case 1:
            if (!_stricmp(value, "Sin")) wave->kind = OGL_WAVE_SIN;
            else if (!_stricmp(value, "Square")) wave->kind = OGL_WAVE_SQUARE;
            else if (!_stricmp(value, "Triangle")) wave->kind = OGL_WAVE_TRIANGLE;
            else if (!_stricmp(value, "SawTooth")) wave->kind = OGL_WAVE_SAWTOOTH;
            else if (!_stricmp(value, "InverseSawTooth") || !_stricmp(value, "InvSawTooth"))
                wave->kind = OGL_WAVE_INVERSE_SAWTOOTH;
            else if (!_stricmp(value, "Hill")) wave->kind = OGL_WAVE_HILL;
            else if (!_stricmp(value, "InverseHill") || !_stricmp(value, "InvHill"))
                wave->kind = OGL_WAVE_INVERSE_HILL;
            else wave->kind = OGL_WAVE_INVALID;
            break;
        case 2: wave->base = ParseScriptFloat(value); break;
        case 3: wave->amplitude = ParseScriptFloat(value); break;
        case 4: wave->phase = ParseScriptFloat(value); break;
        case 5: wave->frequency = ParseScriptFloat(value); break;
        case 6: wave->clamp_mode = 1; break;
        }
    }
}
