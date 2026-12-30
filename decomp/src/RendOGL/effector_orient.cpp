#include "ogl_shader_eval.h"
#include "ogl_effector.h"

extern "C" {
__declspec(dllimport) int __cdecl sscanf(const char*, const char*, ...);
}

// 0x20030b70: ParseEffectorOrientIndices
extern "C" void __stdcall ParseEffectorOrientIndices(
    OGLEffector* effector, int* count_out, OGLSpriteOrientBasis** orientations_out, char* text)
{
    try {
        int vals[16];
        if (!text || !*text) {
            g_pEngine_import->methods->log(g_pEngine_import, 5, "Can't declare orient for effector '%s'\n", effector->name);
            *count_out = 1;
            *orientations_out = &g_aEffector_orient_bases[0];
            return;
        }
        *count_out = sscanf(text, "%i %i %i %i %i %i %i %i %i %i %i %i %i %i %i %i",
            &vals[0], &vals[1], &vals[2], &vals[3],
            &vals[4], &vals[5], &vals[6], &vals[7],
            &vals[8], &vals[9], &vals[10], &vals[11],
            &vals[12], &vals[13], &vals[14], &vals[15]);
        if (*count_out == 0) {
            g_pEngine_import->methods->log(g_pEngine_import, 5, "Can't declare orient for effector '%s'\n", effector->name);
            *count_out = 1;
            *orientations_out = &g_aEffector_orient_bases[0];
        } else {
            for (int i = 0; i < *count_out; ++i) {
                if (vals[i] >= g_nEffector_orient_count) {
                    g_pEngine_import->methods->log(g_pEngine_import, 3, "Can't declare %d orient (Use Ortho mode)\n", vals[i]);
                    *count_out = 1;
                    *orientations_out = &g_aEffector_orient_bases[0];
                    return;
                }
                orientations_out[i] = &g_aEffector_orient_bases[vals[i]];
            }
        }
    } OGL_CATCH("CREPolyBlend_Base::mfCompileOrients")
}
