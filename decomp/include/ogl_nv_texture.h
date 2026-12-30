#ifndef SHINE_DECOMP_OGL_NV_TEXTURE_H
#define SHINE_DECOMP_OGL_NV_TEXTURE_H

#include "ogl_types.h"

struct OGLMappedTextureOperand {
    float index;
    int expand;
};

struct OGLTextureShaderInstruction {
    union {
        unsigned short opcode;
        struct {
            uint operation : 10;
            uint stage : 4;
            uint dependent : 1;
            uint no_output : 1;
        } flags;
    };
    float arguments[7];
    int expand;

    OGLTextureShaderInstruction(unsigned short op, float a = 0, float b = 0, float c = 0,
                                float d = 0, float e = 0, float f = 0, float g = 0);
    OGLTextureShaderInstruction(unsigned short op, const OGLMappedTextureOperand* mapped,
                                float b, float c, float d, float e, float f, float g);
    void ApplyNvTextureShaderInstruction();
};

struct OGLTextureShaderInstructionArray {
    OGLTextureShaderInstruction* items;
    int count, capacity;

    OGLTextureShaderInstructionArray();
    ~OGLTextureShaderInstructionArray();
    OGLTextureShaderInstructionArray& AppendTextureShaderInstruction(
        const OGLTextureShaderInstruction* instruction);
    void ApplyTextureShaderInstructions();
    void ValidateAndPadTextureShaderInstructions();
};

typedef char CheckTextureInstruction[sizeof(OGLTextureShaderInstruction) == 36 ? 1 : -1];
typedef char CheckTextureInstructionArray[sizeof(OGLTextureShaderInstructionArray) == 12 ? 1 : -1];
#endif
