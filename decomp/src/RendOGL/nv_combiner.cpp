#include "ogl_nv_combiner.h"
#include "ogl_combiner_errors.h"
#include "ogl_calls.h"

void OGLCombinerProgram::ValidateCombinerProgram() {
    if (constant_count == 2 && constants[0].reg.name == constants[1].reg.name)
        g_combinerErrors.Append("global constant set twice");
    general.ValidateGeneralCombinerProgram(constant_count, constants);
    final.ValidateAndNormalizeFinalCombiner();
}

void OGLCombinerProgram::ApplyNvCombinerProgram() {
    for (int i = 0; i < constant_count; ++i)
        glCombinerParameterfvNV(constants[i].reg.name, constants[i].value);
    general.ApplyNvGeneralCombinerStages();
    final.OpenGLApplyFinalCombinerInputs();
}

void OGLCombinerInput::InitializeCombinerInput() {
    mapping = UnsignedIdentity;
    packed = 0x70000;
}

void OGLCombinerInputQuad::InitializeFourCombinerInputs() {
    a.InitializeCombinerInput();
    b.InitializeCombinerInput();
    c.InitializeCombinerInput();
    d.InitializeCombinerInput();
}

void OGLCombinerInputPair::InitializeTwoCombinerInputs() {
    e.InitializeCombinerInput();
    f.InitializeCombinerInput();
}

static inline void SwapInputs(OGLCombinerInput& first, OGLCombinerInput& second) {
    OGLCombinerInput tmp = first;
    first = second;
    second = tmp;
}

void OGLFinalCombiner::ValidateAndNormalizeFinalCombiner() {
    if (product_used &&
        (e.reg.name == FinalProduct || e.reg.name == SparePlusSecondary || e.reg.name == Discard ||
         f.reg.name == FinalProduct || f.reg.name == SparePlusSecondary || f.reg.name == Discard))
        g_combinerErrors.Append("invalid input register for final_product");
    if (product_used && (e.reg.channel == Blue || f.reg.channel == Blue))
        g_combinerErrors.Append("blue register used in final_product");
    if (g.reg.name == FinalProduct || g.reg.name == SparePlusSecondary || g.reg.name == Discard)
        g_combinerErrors.Append("invalid input register for final alpha");
    if (g.reg.channel == Rgb) g_combinerErrors.Append("rgb register used in final alpha");

    if (a.reg.name == SparePlusSecondary && b.reg.name != SparePlusSecondary &&
        c.reg.name == 0 && c.mapping == UnsignedIdentity)
        SwapInputs(a, b);
    if (a.reg.name == SparePlusSecondary && b.reg.name == 0 && b.mapping == UnsignedInvert &&
        c.reg.name == 0 && c.mapping == UnsignedIdentity && d.reg.name != SparePlusSecondary) {
        OGLCombinerInput tmp = a;
        a = d;
        d = tmp;
    }
    if (a.reg.name == SparePlusSecondary || a.reg.name == Discard || b.reg.name == Discard ||
        c.reg.name == Discard || d.reg.name == Discard)
        g_combinerErrors.Append("invalid input register for final rgb");
    if (a.reg.channel == Blue || b.reg.channel == Blue || c.reg.channel == Blue || d.reg.channel == Blue)
        g_combinerErrors.Append("blue register used in final rgb");
    if ((a.reg.name == FinalProduct || b.reg.name == FinalProduct ||
         c.reg.name == FinalProduct || d.reg.name == FinalProduct) && !product_used)
        g_combinerErrors.Append("final_product used but not set");

    if (a.reg.channel == Unspecified) a.reg.channel = Rgb;
    if (b.reg.channel == Unspecified) b.reg.channel = Rgb;
    if (c.reg.channel == Unspecified) c.reg.channel = Rgb;
    if (d.reg.channel == Unspecified) d.reg.channel = Rgb;
    if (e.reg.channel == Unspecified) e.reg.channel = Rgb;
    if (f.reg.channel == Unspecified) f.reg.channel = Rgb;
    if (g.reg.channel == Unspecified) g.reg.channel = Alpha;
}

void OGLFinalCombiner::OpenGLApplyFinalCombinerInputs() {
    glFinalCombinerInputNV(0x8523, a.reg.name, a.mapping, OGL_COMPONENT(a.reg));
    glFinalCombinerInputNV(0x8524, b.reg.name, b.mapping, OGL_COMPONENT(b.reg));
    glFinalCombinerInputNV(0x8525, c.reg.name, c.mapping, OGL_COMPONENT(c.reg));
    glFinalCombinerInputNV(0x8526, d.reg.name, d.mapping, OGL_COMPONENT(d.reg));
    glFinalCombinerInputNV(0x8527, e.reg.name, e.mapping, OGL_COMPONENT(e.reg));
    glFinalCombinerInputNV(0x8528, f.reg.name, f.mapping, OGL_COMPONENT(f.reg));
    glFinalCombinerInputNV(0x8529, g.reg.name, g.mapping, OGL_COMPONENT(g.reg));
}
