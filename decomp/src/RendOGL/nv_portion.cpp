#include "ogl_nv_combiner.h"
#include "ogl_combiner_errors.h"
#include "ogl_calls.h"

void OGLGeneralCombinerPortionBody::InitializeGeneralCombinerPortion() {
    OGLCombinerInput zero, discard;
    zero.mapping = UnsignedIdentity;
    zero.packed = 0x70000;
    discard.mapping = UnsignedIdentity;
    discard.packed = 0x38530;
    count = 3;
    ops[0].kind = Multiply;
    ops[0].operands[0] = discard;
    ops[0].operands[1] = zero;
    ops[0].operands[2] = zero;
    ops[1].kind = Multiply;
    ops[1].operands[0] = discard;
    ops[1].operands[1] = zero;
    ops[1].operands[2] = zero;
    ops[2].kind = Sum;
    ops[2].operands[0] = discard;
}

void OGLGeneralCombinerPortionBody::ValidateGeneralCombinerPortion(int stage, int portion) {
    for (int i = 0; i < count; ++i) ops[i].ValidateGeneralCombinerOperation(stage, portion);
    if (count > 1 && ops[0].operands[0].reg.name == ops[1].operands[0].reg.name &&
        ops[0].operands[0].reg.name != Discard)
        g_combinerErrors.Append("writing to same register twice");
    if (count > 2 && (ops[2].operands[0].reg.name == ops[0].operands[0].reg.name ||
                      ops[2].operands[0].reg.name == ops[1].operands[0].reg.name) &&
        ops[2].operands[0].reg.name != Discard)
        g_combinerErrors.Append("writing to same register twice");
    if (count < 2) {
        ops[1].operands[1].mapping = UnsignedIdentity;
        ops[1].operands[1].reg.name = 0;
        ops[1].operands[1].reg.channel = portion;
        ops[1].operands[2].mapping = UnsignedIdentity;
        ops[1].operands[2].reg.name = 0;
        ops[1].operands[2].reg.channel = portion;
        ops[1].kind = Multiply;
        ops[1].operands[0].reg.name = Discard;
    }
    if (count < 3) {
        ops[2].kind = Sum;
        ops[2].operands[0].reg.name = Discard;
    }
}

static inline void SetInput(int stage, int portion, uint variable, const OGLCombinerInput& input) {
    glCombinerInputNV(stage, portion, variable, input.reg.name, input.mapping, OGL_COMPONENT(input.reg));
}

void OGLGeneralCombinerPortionBody::OpenGLApplyGeneralCombinerStage(int stage, int portion, uint flags) {
    int target = portion ? 0x1906 : 0x1907;
    SetInput(0x8550 + stage, target, 0x8523, ops[0].operands[1]);
    SetInput(0x8550 + stage, target, 0x8524, ops[0].operands[2]);
    SetInput(0x8550 + stage, target, 0x8525, ops[1].operands[1]);
    SetInput(0x8550 + stage, target, 0x8526, ops[1].operands[2]);
    glCombinerOutputNV(0x8550 + stage, target, ops[0].operands[0].reg.name,
                       ops[1].operands[0].reg.name, ops[2].operands[0].reg.name,
                       flags >> 16, flags & 0xffff, (uchar)ops[0].kind, (uchar)ops[1].kind,
                       ops[2].kind == Mux);
}

void OGLGeneralCombinerOp::ValidateGeneralCombinerOperation(int stage, int portion) {
    int n = (kind == Dot3 || kind == Multiply) ? 3 : 1;
    if (operands[0].reg.read_only) g_combinerErrors.Append("writing to a read-only register");
    if (portion == Alpha && kind == Dot3) g_combinerErrors.Append("dot used in alpha portion");
    for (int i = 0; i < n; ++i) {
        OGLCombinerRegister& reg = operands[i].reg;
        if (reg.channel == Unspecified) {
            reg.channel = portion;
            if (reg.name == 0xb60 && portion == Alpha) reg.final_only = 1;
        }
        if (reg.final_only) g_combinerErrors.Append("final register used in general combiner");
        if (portion == Rgb) {
            if (reg.channel == Blue) g_combinerErrors.Append("blue register usedin rgb portion");
        } else if (portion == Alpha && reg.channel == Rgb)
            g_combinerErrors.Append("rgb register used in alpha portion");
        if (i > 0 && reg.name == Discard) g_combinerErrors.Append("reading from discard");
    }
}
