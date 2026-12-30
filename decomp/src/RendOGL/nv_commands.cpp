#include "ogl_array.h"
#include "ogl_calls.h"
#include "ogl_combiner_errors.h"
#include "ogl_texture.h"

typedef unsigned short Word;
enum NvCommand {
    End, TexEnvi, TexEnvf, TexEnvfv, ActiveTexture, CombinerInput, CombinerOutput,
    CombinerParameterfv, CombinerParameteri, FinalCombinerInput, CombinerStageParameterfv,
    Disable, Enable
};

extern "C" {
static OGLTArray<uchar>* DAT_204bdeb0;

int __cdecl ExecuteRecordedNvShaderCommands(uchar* stream) {
    uchar op;
    while ((op = *stream++) != End) {
        Word* args = (Word*)stream;
        switch (op) {
        case Enable:
            glEnable(args[0]);
            stream += 2;
            break;
        case Disable:
            glDisable(args[0]);
            stream += 2;
            break;
        case TexEnvi:
            glTexEnvi(args[0], args[1], args[2]);
            stream += 6;
            break;
        case TexEnvf:
            glTexEnvf(args[0], args[1], *(float*)(stream + 4));
            stream += 8;
            break;
        case TexEnvfv:
            glTexEnvfv(args[0], args[1], (float*)(stream + 4));
            stream += 20;
            break;
        case ActiveTexture:
            glActiveTextureARB(args[0]);
            stream += 2;
            break;
        case CombinerInput:
            glCombinerInputNV(args[0], args[1], args[2], args[3], args[4], args[5]);
            stream += 12;
            break;
        case CombinerOutput:
            glCombinerOutputNV(args[0], args[1], args[2], args[3], args[4], args[5],
                               args[6], stream[14], stream[15], stream[16]);
            stream += 17;
            break;
        case CombinerParameterfv:
            glCombinerParameterfvNV(args[0], (float*)(stream + 2));
            stream += 18;
            break;
        case CombinerParameteri:
            glCombinerParameteriNV(args[0], *(int*)(stream + 2));
            stream += 6;
            break;
        case FinalCombinerInput:
            glFinalCombinerInputNV(args[0], args[1], args[2], args[3]);
            stream += 8;
            break;
        case CombinerStageParameterfv:
            glCombinerStageParameterfvNV(args[0], args[1], (float*)(stream + 4));
            stream += 20;
            break;
        default:
            return 0;
        }
    }
    return 1;
}

static inline uchar* ReserveCommand(int size) {
    int start = DAT_204bdeb0->count;
    DAT_204bdeb0->Grow(size);
    return &(*DAT_204bdeb0)[start];
}

static inline void WriteVector(uchar* dest, const float* values) {
    for (int i = 0; i < 4; ++i) ((float*)dest)[i] = values[i];
}

void __stdcall RecordGlTexEnvi(uint target, uint name, int value) {
    uchar* p = ReserveCommand(7);
    *p = TexEnvi;
    *(Word*)(p + 1) = (Word)target;
    *(Word*)(p + 3) = (Word)name;
    *(Word*)(p + 5) = (Word)value;
}

void __stdcall RecordGlTexEnvf(uint target, uint name, float value) {
    uchar* p = ReserveCommand(9);
    *p = TexEnvf;
    *(Word*)(p + 1) = (Word)target;
    *(Word*)(p + 3) = (Word)name;
    *(float*)(p + 5) = value;
}

void __stdcall RecordGlTexEnvfv(uint target, uint name, const float* values) {
    uchar* p = ReserveCommand(21);
    *p = TexEnvfv;
    *(Word*)(p + 1) = (Word)target;
    *(Word*)(p + 3) = (Word)name;
    WriteVector(p + 5, values);
}

void __stdcall RecordGlActiveTextureARB(uint unit) {
    uchar* p = ReserveCommand(3);
    *p = ActiveTexture;
    *(Word*)(p + 1) = (Word)unit;
}

void __stdcall RecordGlCombinerInputNV(uint stage, uint portion, uint variable, uint input,
                                      uint mapping, uint component) {
    uchar* p = ReserveCommand(13);
    *p = CombinerInput;
    *(Word*)(p + 1) = (Word)stage;
    *(Word*)(p + 3) = (Word)portion;
    *(Word*)(p + 5) = (Word)variable;
    *(Word*)(p + 7) = (Word)input;
    *(Word*)(p + 9) = (Word)mapping;
    *(Word*)(p + 11) = (Word)component;
}

void __stdcall RecordGlCombinerOutputNV(uint stage, uint portion, uint ab, uint cd, uint sum,
                                       uint scale, uint bias, uchar dot_ab, uchar dot_cd, uchar mux) {
    uchar* p = ReserveCommand(18);
    *p = CombinerOutput;
    *(Word*)(p + 1) = (Word)stage;
    *(Word*)(p + 3) = (Word)portion;
    *(Word*)(p + 5) = (Word)ab;
    *(Word*)(p + 7) = (Word)cd;
    *(Word*)(p + 9) = (Word)sum;
    *(Word*)(p + 11) = (Word)scale;
    *(Word*)(p + 13) = (Word)bias;
    p[15] = dot_ab;
    p[16] = dot_cd;
    p[17] = mux;
}

void __stdcall RecordGlCombinerParameterfvNV(uint name, const float* values) {
    uchar* p = ReserveCommand(19);
    *p = CombinerParameterfv;
    *(Word*)(p + 1) = (Word)name;
    WriteVector(p + 3, values);
}

void __stdcall RecordGlCombinerParameteriNV(uint name, int value) {
    uchar* p = ReserveCommand(7);
    *p = CombinerParameteri;
    *(Word*)(p + 1) = (Word)name;
    *(int*)(p + 3) = value;
}

void __stdcall RecordGlFinalCombinerInputNV(uint variable, uint input, uint mapping, uint component) {
    uchar* p = ReserveCommand(9);
    *p = FinalCombinerInput;
    *(Word*)(p + 1) = (Word)variable;
    *(Word*)(p + 3) = (Word)input;
    *(Word*)(p + 5) = (Word)mapping;
    *(Word*)(p + 7) = (Word)component;
}

void __stdcall RecordGlCombinerStageParameterfvNV(uint stage, uint name, const float* values) {
    uchar* p = ReserveCommand(21);
    *p = CombinerStageParameterfv;
    *(Word*)(p + 1) = (Word)stage;
    *(Word*)(p + 3) = (Word)name;
    // The writer at 0x2005383d overwrites the name; replay still reads floats at +5.
    WriteVector(p + 3, values);
}

void __stdcall RecordGlDisable(uint cap) {
    uchar* p = ReserveCommand(3);
    *p = Disable;
    *(Word*)(p + 1) = (Word)cap;
}

void __stdcall RecordGlEnable(uint cap) {
    uchar* p = ReserveCommand(3);
    *p = Enable;
    *(Word*)(p + 1) = (Word)cap;
}

__declspec(dllimport) char* __cdecl _strdup(const char*);
__declspec(dllimport) void __cdecl free(void*);
__declspec(dllimport) int __cdecl strncmp(const char*, const char*, uint);
void __cdecl SetTextureShaderLexerInput(char*);
int __cdecl ParseNvRegisterCombinerScript();
int __cdecl ParseNvTextureShaderScript();
int DAT_204bdeb4, DAT_204bdec4;

#define NV_SLOT(name, saved) void* saved;
#include "ogl_nv_commands.inc"
#undef NV_SLOT

static __forceinline void SaveAndRedirectShaderCalls() {
#define NV_SLOT(name, saved) saved = g_pfnActive_LogGl##name; \
                             g_pfnActive_LogGl##name = (void*)RecordGl##name;
#include "ogl_nv_commands.inc"
#undef NV_SLOT
}

void __cdecl ParseOrRecordNvShaderScript(char* script, OGLTArray<uchar>* commands) {
    char* text = _strdup(script);
    DAT_204bdeb0 = commands;
    if (!strncmp(text, "!!RC1.0", 7)) {
        if (!g_pfnActive_LogGlCombinerParameterfvNV && !(g_pActive_renderer->feature_flags & 0x200000)) {
            g_combinerErrors.Append("Unable to initialize GL_NV_register_combiners");
            free(text);
            return;
        }
        if (!g_pfnActive_LogGlCombinerStageParameterfvNV && !(g_pActive_renderer->feature_flags & 0x400000)) {
            g_combinerErrors.Append("Unable to initialize GL_NV_register_combiners2");
            free(text);
            return;
        }
        if (DAT_204bdeb0) SaveAndRedirectShaderCalls();
        g_combinerErrors.Clear();
        DAT_204bdeb4 = 1;
        SetTextureShaderLexerInput(text + 7);
        ParseNvRegisterCombinerScript();
    } else if (!strncmp(text, "!!TS1.0", 7)) {
        if (!DAT_204bdec4) {
            if (!(g_pActive_renderer->feature_flags & 0x800000)) {
                g_combinerErrors.Append("Unable to initialize GL_NV_texture_shader");
                free(text);
                return;
            }
            DAT_204bdec4 = 1;
        }
        if (DAT_204bdeb0) SaveAndRedirectShaderCalls();
        g_combinerErrors.Clear();
        DAT_204bdeb4 = 1;
        SetTextureShaderLexerInput(text + 7);
        ParseNvTextureShaderScript();
    } else {
        g_combinerErrors.Append("Invalid string. First 7 characters must be: !!RC1.0 or !!TS1.0");
        free(text);
        return;
    }
    if (DAT_204bdeb0) {
#define NV_SLOT(name, saved) g_pfnActive_LogGl##name = saved;
#include "ogl_nv_commands.inc"
#undef NV_SLOT
    }
    free(text);
}

char** __cdecl GetNvShaderParserErrors() {
    return g_combinerErrors.Storage();
}
}
