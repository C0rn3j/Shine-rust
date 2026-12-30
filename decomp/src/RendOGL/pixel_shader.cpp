#include "ogl_calls.h"
#include "ogl_programs.h"
#include "ogl_script.h"
#include "ogl_shader_eval.h"
#include "ogl_texture.h"

extern "C" {
__declspec(dllimport) char* __cdecl strstr(const char*, const char*);
void* __cdecl memcpy(void*, const void*, uint);
uint __cdecl strlen(const char*);
#pragma intrinsic(memcpy, strlen)
extern OGLRenderer* g_pRenderer;
void __cdecl ParseOrRecordNvShaderScript(char*, OGLTArray<uchar>*);
char** __cdecl GetNvShaderParserErrors();
int __cdecl ExecuteRecordedNvShaderCommands(uchar*);
OGLScriptKeyword DAT_200ab150[] = {
    {1, "TShaderStat"}, {2, "TShaderDyn"}, {3, "CombinersStat"}, {4, "CombinersDyn"}, {0, 0}
};
}

int OGLPixelShader::ParsePixelShaderScripts(char* text, OGLEffector* effect) {
    try {
        char *name, *value;
        int token;
        while ((token = ParseScriptNamedToken(&text, DAT_200ab150, &name, &value)) > 0) {
            switch (token) {
            case 1:
            case 2: {
                char* source = strstr(value, "!!TS1.0");
                if (!source) {
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "Invalid Texture Shader script in effector '%s'\n", effect->name);
                    break;
                }
                if (!(g_pRenderer->feature_flags & 0x800000)) {
                    g_pEngine_import->methods->print(g_pEngine_import,
                        "Render device doesn't support texture shaders (Effector '%s')\n", effect->name);
                    break;
                }
                int size = strlen(source) + 1;
                texture_script = new char[size];
                memcpy(texture_script, source, size);
                if (token == 2) flags |= 1;
                break;
            }
            case 3:
            case 4: {
                char* source = strstr(value, "!!RC1.0");
                if (!source) {
                    g_pEngine_import->methods->log(g_pEngine_import, 3,
                        "Invalid Register Combiners script in effector '%s'\n", effect->name);
                    break;
                }
                int size = strlen(source) + 1;
                combiner_script = new char[size];
                memcpy(combiner_script, source, size);
                if (token == 4) flags |= 2;
                break;
            }
            }
        }
        return 1;
    } OGL_CATCH("CPShader_GL::mfCompile")
}

// Both temporary arrays have their own VC6 unwind state in the caller.
#define RECORD_SHADER(source, stream) \
    OGLTArray<uchar> commands; \
    ParseOrRecordNvShaderScript(source, &commands); \
    int errors = 0; \
    for (char** p = GetNvShaderParserErrors(); *p; ++p) { \
        ++errors; \
        g_pEngine_import->methods->log(g_pEngine_import, 3, *p); \
    } \
    if (!errors && commands.count) { \
        int size = commands.count; \
        stream = new uchar[size + 1]; \
        memcpy(stream, commands.data, size); \
        stream[size] = 0; \
    }
int OGLPixelShader::CompileAndUploadPixelShader() {
    if (compiled) return 1;
    compiled = 1;
    if (texture_script && !(flags & 1)) {
        RECORD_SHADER(texture_script, texture_commands)
    }
    if (combiner_script && !(flags & 2)) {
        RECORD_SHADER(combiner_script, combiner_commands)
    }
    return 1;
}
#undef RECORD_SHADER

static inline void RunShader(char* source) {
    ParseOrRecordNvShaderScript(source, 0);
    for (char** p = GetNvShaderParserErrors(); *p; ++p)
        g_pEngine_import->methods->log(g_pEngine_import, 3, *p);
}

int OGLPixelShader::BindOrDisablePixelShader(int enable) {
    if (!compiled) return 0;
    if (!enable) {
        glDisable(0x8522);
        glDisable(0x86de);
    } else {
        if (combiner_commands || combiner_script) {
            if (combiner_commands) ExecuteRecordedNvShaderCommands(combiner_commands);
            else if (combiner_script) RunShader(combiner_script);
            glEnable(0x8522);
        }
        if (texture_commands || texture_script) {
            glEnable(0x86de);
            if (texture_commands) ExecuteRecordedNvShaderCommands(texture_commands);
            else if (texture_script) RunShader(texture_script);
        }
    }
    return 1;
}

extern "C" void __stdcall ResetMultitextureStateToBaseLayer(OGLTextureLayer* layer) {
    glDisable(0x8522);
    glActiveTextureARB(0x84c1);
    glDisable(0xde1);
    glDisable(0x8513);
    glDisableClientState(0x8078);
    glActiveTextureARB(0x84c0);
    glEnable(0xde1);
    if (layer) layer->BindTextureLayerAndApplyTexgen(0, -1);
}
