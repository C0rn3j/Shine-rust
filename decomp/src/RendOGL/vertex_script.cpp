#include "ogl_programs.h"
#include "ogl_script.h"
#include "ogl_shader_eval.h"

extern "C" {
__declspec(dllimport) int __cdecl sscanf(const char*, const char*, ...);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) char* __cdecl strstr(const char*, const char*);
void* __cdecl memcpy(void*, const void*, uint);
uint __cdecl strlen(const char*);
#pragma intrinsic(memcpy, strlen)
int __cdecl ParseScriptInteger(const char*);
OGLScriptKeyword DAT_200acb60[] = {
    {1, "Reg"}, {2, "All"}, {3, "Comp"}, {0, 0}
};
OGLScriptKeyword DAT_200acb80[] = {
    {1, "TrackMatrix"}, {2, "Script"}, {3, "StatParam"}, {4, "DynParam"}, {0, 0}
};
}

int OGLVertexProgram::ParseVertexProgramParameterVector(char* text, OGLEffector* effect, int dynamic) {
    char *name, *value;
    int token;
    int next = 0;
    try {
        OGLProgramParameter param;
        param.component[0] = param.component[1] = param.component[2] = param.component[3] = 0;
        while ((token = ParseScriptNamedToken(&text, DAT_200acb60, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
            switch (token) {
            case 1:
                if (arg && *arg) param.index = ParseScriptInteger(arg);
                else g_pEngine_import->methods->log(g_pEngine_import, 3,
                    "Missing Reg parameter for Params section in Effector '%s'\n", effect->name);
                break;
            case 2: {
                // The original All loop repeatedly passes component zero.
                for (int i = next; i < 4; ++i)
                    ParseVertexProgramParameterComponent(0, &param, name, value, effect);
                break;
            }
            case 3:
                if (next < 4) {
                    ParseVertexProgramParameterComponent(next, &param, name, value, effect);
                    ++next;
                }
                break;
            }
        }
        if (dynamic) dynamic_params.Append(param);
        else static_params.Append(param);
        return 1;
    } OGL_CATCH("CVProgram_GL::mfCompile")
}

int OGLVertexProgram::ParseVertexProgramScript(char* text, OGLEffector* effect) {
    char *name, *value;
    int token;
    try {
        while ((token = ParseScriptNamedToken(&text, DAT_200acb80, &name, &value)) > 0) {
            char* arg = 0;
            if (name) arg = name;
            else if (value) arg = value;
            switch (token) {
            case 1:
                if (arg && *arg) {
                    int reg;
                    char transform[64], matrix[64];
                    if (sscanf(value, "%i %s %s", &reg, matrix, transform) != 3) {
                        g_pEngine_import->methods->log(g_pEngine_import, 3,
                            "Invalid parameters for TrackMatrix int Effector '%s'\n", effect->name);
                        break;
                    }
                    OGLMatrixTrack track;
                    track.address = reg;
                    if (!_stricmp(matrix, "GL_MODELVIEW_PROJECTION_NV")) track.matrix = 0x8629;
                    else if (!_stricmp(matrix, "GL_MODELVIEW")) track.matrix = 0x1700;
                    else if (!_stricmp(matrix, "GL_MATRIX0_NV")) track.matrix = 0x8630;
                    else if (!_stricmp(matrix, "GL_MATRIX1_NV")) track.matrix = 0x8631;
                    else if (!_stricmp(matrix, "GL_MATRIX2_NV")) track.matrix = 0x8632;
                    else if (!_stricmp(matrix, "GL_MATRIX3_NV")) track.matrix = 0x8633;
                    else if (!_stricmp(matrix, "GL_MATRIX4_NV")) track.matrix = 0x8634;
                    else if (!_stricmp(matrix, "GL_MATRIX5_NV")) track.matrix = 0x8635;
                    else if (!_stricmp(matrix, "GL_MATRIX6_NV")) track.matrix = 0x8636;
                    else if (!_stricmp(matrix, "GL_MATRIX7_NV")) track.matrix = 0x8637;
                    if (!_stricmp(transform, "GL_IDENTITY_NV")) track.transform = 0x862a;
                    else if (!_stricmp(transform, "GL_INVERSE_NV")) track.transform = 0x862b;
                    else if (!_stricmp(transform, "GL_TRANSPOSE_NV")) track.transform = 0x862c;
                    else if (!_stricmp(transform, "GL_INVERSE_TRANSPOSE_NV")) track.transform = 0x862d;
                    matrix_tracks.Append(track);
                } else g_pEngine_import->methods->log(g_pEngine_import, 3,
                    "Missing parameters for TrackMatrix int Effector '%s'\n", effect->name);
                break;
            case 3: ParseVertexProgramParameterVector(value, effect, 0); break;
            case 4: ParseVertexProgramParameterVector(value, effect, 1); break;
            case 2: {
                char* source = strstr(value, "!!VP1.0");
                if (!source) {
                    g_pEngine_import->methods->log(g_pEngine_import, 3, "Invalid script\n");
                    return 0;
                }
                int size = strlen(source) + 1;
                script = new char[size];
                memcpy(script, source, size);
                break;
            }
            }
        }
        return 1;
    } OGL_CATCH("CVProgram_GL::mfCompile")
}
