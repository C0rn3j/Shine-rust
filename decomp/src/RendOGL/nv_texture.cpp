#include "ogl_nv_texture.h"
#include "ogl_calls.h"

OGLTextureShaderInstruction::OGLTextureShaderInstruction(unsigned short op, float a,
        float b, float c, float d, float e, float f, float g) {
    opcode = op;
    expand = 0;
    arguments[0] = a;
    arguments[1] = b;
    arguments[2] = c;
    arguments[3] = d;
    arguments[4] = e;
    arguments[5] = f;
    arguments[6] = g;
}

OGLTextureShaderInstruction::OGLTextureShaderInstruction(unsigned short op,
        const OGLMappedTextureOperand* mapped, float b, float c, float d, float e, float f, float g) {
    opcode = op;
    expand = mapped->expand;
    arguments[0] = mapped->index;
    arguments[1] = b;
    arguments[2] = c;
    arguments[3] = d;
    arguments[4] = e;
    arguments[5] = f;
    arguments[6] = g;
}

static inline void SetShaderOperation(int operation) {
    glTexEnvi(0x86de, 0x86df, operation);
}

static inline void SetDependentOperation(int operation, const float& unit) {
    SetShaderOperation(operation);
    glTexEnvi(0x86de, 0x86e4, 0x84c0 + (int)unit);
}

static inline void SetDotOperation(int operation, int expand, const float& unit) {
    if (expand) glTexEnvi(0x86de, 0x86d9, 0x8538);
    else glTexEnvi(0x86de, 0x86d9, 0x8536);
    SetDependentOperation(operation, unit);
}

void OGLTextureShaderInstruction::ApplyNvTextureShaderInstruction() {
    switch (opcode) {
    case 0x8000: SetShaderOperation(0); break;
    case 1: SetShaderOperation(0xde0); break;
    case 2: SetShaderOperation(0xde1); break;
    case 3: SetShaderOperation(0x84f5); break;
    case 4: SetShaderOperation(0x806f); break;
    case 5: SetShaderOperation(0x8513); break;
    case 0x8006:
        SetShaderOperation(0x86e7);
        glTexEnvfv(0x86de, 0x86e0, arguments);
        break;
    case 7: SetShaderOperation(0x86e6); break;
    case 0x4008: SetDependentOperation(0x86e9, arguments[0]); break;
    case 0x400b:
        SetDependentOperation(0x86e2, arguments[0]);
        glTexEnvfv(0x86de, 0x86e1, arguments + 1);
        glTexEnvf(0x86de, 0x86e2, arguments[5]);
        glTexEnvf(0x86de, 0x86e3, arguments[6]);
        break;
    case 0x400a:
        SetDependentOperation(0x86e8, arguments[0]);
        glTexEnvfv(0x86de, 0x86e1, arguments + 1);
        break;
    case 0x400d:
        SetDependentOperation(0x864d, arguments[0]);
        glTexEnvfv(0x86de, 0x86e1, arguments + 1);
        glTexEnvf(0x86de, 0x86e2, arguments[5]);
        glTexEnvf(0x86de, 0x86e3, arguments[6]);
        break;
    case 0x400c:
        SetDependentOperation(0x864c, arguments[0]);
        glTexEnvfv(0x86de, 0x86e1, arguments + 1);
        break;
    case 0x4009: SetDependentOperation(0x86ea, arguments[0]); break;
    // Keep each stage separate: VC6 merges their tails after building the switch.
    case 0xc00e: SetDotOperation(0x86ec, expand, arguments[0]); break;
    case 0x440e: SetDotOperation(0x86ee, expand, arguments[0]); break;
    case 0xc00f: SetDotOperation(0x86ec, expand, arguments[0]); break;
    case 0x440f: SetDotOperation(0x864e, expand, arguments[0]); break;
    case 0xc010: SetDotOperation(0x86ec, expand, arguments[0]); break;
    case 0x4410: SetDotOperation(0x86ed, expand, arguments[0]); break;
    case 0xc011: SetDotOperation(0x86ec, expand, arguments[0]); break;
    case 0xc411: SetDotOperation(0x86ec, expand, arguments[0]); break;
    case 0x4811: SetDotOperation(0x86ee, expand, arguments[0]); break;
    case 0xc012: SetDotOperation(0x86ec, expand, arguments[0]); break;
    case 0xc412: SetDotOperation(0x86ec, expand, arguments[0]); break;
    case 0x4812: SetDotOperation(0x86f0, expand, arguments[0]); break;
    case 0xc013: SetDotOperation(0x86ec, expand, arguments[0]); break;
    case 0xc413: SetDotOperation(0x86ec, expand, arguments[0]); break;
    case 0x4813: SetDotOperation(0x86f2, expand, arguments[0]); break;
    case 0xc014: SetDotOperation(0x86ec, expand, arguments[0]); break;
    case 0xc414: SetDotOperation(0x86ec, expand, arguments[0]); break;
    case 0x4814:
        SetDotOperation(0x86f3, expand, arguments[0]);
        glTexEnvfv(0x86de, 0x86e5, arguments + 1);
        break;
    case 0xc015: SetDotOperation(0x86ec, expand, arguments[0]); break;
    case 0x4415: SetDotOperation(0x86f1, expand, arguments[0]); break;
    case 0x4815: SetDotOperation(0x86f2, expand, arguments[0]); break;
    case 0xc016: SetDotOperation(0x86ec, expand, arguments[0]); break;
    case 0x4416: SetDotOperation(0x86f1, expand, arguments[0]); break;
    case 0x4816:
        SetDotOperation(0x86f3, expand, arguments[0]);
        glTexEnvfv(0x86de, 0x86e5, arguments + 1);
        break;
    }
}
