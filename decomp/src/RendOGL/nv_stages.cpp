#include "ogl_runtime.h"
#include "ogl_calls.h"
#include "ogl_combiner_errors.h"
#include "ogl_nv_texture.h"

extern "C" {
__declspec(dllimport) void* __cdecl malloc(uint);
__declspec(dllimport) void* __cdecl realloc(void*, uint);
__declspec(dllimport) void __cdecl free(void*);
}

OGLTextureShaderInstructionArray::OGLTextureShaderInstructionArray() {
    count = 0;
    capacity = 4;
    items = (OGLTextureShaderInstruction*)malloc(capacity * sizeof(*items));
}

OGLTextureShaderInstructionArray::~OGLTextureShaderInstructionArray() {
    free(items);
}

OGLTextureShaderInstructionArray& OGLTextureShaderInstructionArray::AppendTextureShaderInstruction(
        const OGLTextureShaderInstruction* instruction) {
    if (count == capacity) {
        capacity += 4;
        items = (OGLTextureShaderInstruction*)realloc(items, capacity * sizeof(*items));
    }
    items[count] = *instruction;
    ++count;
    return *this;
}

void OGLTextureShaderInstructionArray::ApplyTextureShaderInstructions() {
    for (int i = 0; i < count; ++i) {
        glActiveTextureARB(0x84c0 + i);
        items[i].ApplyNvTextureShaderInstruction();
    }
    glActiveTextureARB(0x84c0);
}

void OGLTextureShaderInstructionArray::ValidateAndPadTextureShaderInstructions() {
    if (count > 4) g_combinerErrors.Append("too many instructions");
    int i;
    for (i = 0; i < count; ++i) {
        int stage = items[i].flags.stage;
        if (stage > i) g_combinerErrors.Append("prior stage missing");
        if (items[i - stage].flags.operation != items[i].flags.operation)
            g_combinerErrors.Append("stage mismatch");
        if (items[i].flags.dependent) {
            int ref = (int)items[i].arguments[0];
            if (ref >= i - stage) g_combinerErrors.Append("invalid texture reference");
            if (items[ref].flags.no_output) g_combinerErrors.Append("no output on referenced texture");
        }
    }
    for (; i < 4; ++i) {
        OGLTextureShaderInstruction* nop = new OGLTextureShaderInstruction(0x8000);
        AppendTextureShaderInstruction(nop);
        delete nop;
    }
}
