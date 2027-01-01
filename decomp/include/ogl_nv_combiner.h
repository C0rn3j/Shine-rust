#ifndef SHINE_DECOMP_OGL_NV_COMBINER_H
#define SHINE_DECOMP_OGL_NV_COMBINER_H

#include "ogl_types.h"

enum OGLCombinerOperation { Multiply, Dot3, Mux, Sum };
enum OGLCombinerChannel { Rgb, Alpha, Blue, Unspecified };
enum OGLCombinerRegisterName { Discard = 0x8530, FinalProduct, SparePlusSecondary };
enum OGLCombinerMapping { UnsignedIdentity = 0x8536, UnsignedInvert };

struct OGLCombinerRegister {
    uint name : 16;
    uint channel : 2;
    uint read_only : 1;
    uint final_only : 1;

};

// Keep the channel test in the same expression as the register name.
#define OGL_COMPONENT(reg) ((reg).channel == Rgb ? 0x1907 : (reg).channel == Alpha ? 0x1906 : 0x1905)

struct OGLCombinerConstant {
    union {
        OGLCombinerRegister reg;
        uint packed;
    };
    float value[4];
};

struct OGLCombinerInput {
    uint mapping;
    union {
        OGLCombinerRegister reg;
        uint packed;
    };

    void InitializeCombinerInput();
};

struct OGLCombinerInputPair {
    OGLCombinerInput e, f;
    void InitializeTwoCombinerInputs();
};

struct OGLCombinerInputQuad {
    OGLCombinerInput a, b, c, d;
    void InitializeFourCombinerInputs();
};

struct OGLFinalCombiner {
    int product_used;
    OGLCombinerInput e, f;
    int unknown_14;
    OGLCombinerInput a, b, c, d, g;

    void ValidateAndNormalizeFinalCombiner();
    void OpenGLApplyFinalCombinerInputs();
};

struct OGLGeneralCombinerOp {
    int kind;
    OGLCombinerInput operands[3]; // Destination, then the two sources.

    void ValidateGeneralCombinerOperation(int stage, int portion);
};

struct OGLGeneralCombinerPortionBody {
    int count;
    OGLGeneralCombinerOp ops[3];
    uint scale_bias;

    void InitializeGeneralCombinerPortion();
    void ValidateGeneralCombinerPortion(int stage, int portion);
    void OpenGLApplyGeneralCombinerStage(int stage, int portion, uint flags);
};

struct OGLGeneralCombinerPortion {
    int type;
    OGLGeneralCombinerPortionBody body;
};

struct OGLGeneralCombinerStage {
    OGLGeneralCombinerPortion portions[2];
    int portion_count;
    OGLCombinerConstant constants[2];
    int constant_count;

    void ValidateGeneralCombinerStage(int stage);
};

struct OGLGeneralCombinerProgram {
    OGLGeneralCombinerStage stages[8];
    int count, local_constants;

    void ValidateGeneralCombinerProgram(int global_count, OGLCombinerConstant* globals);
    void ApplyNvGeneralCombinerStages();
};

struct OGLCombinerProgram {
    OGLGeneralCombinerProgram general;
    OGLFinalCombiner final;
    OGLCombinerConstant constants[2];
    int constant_count;

    void ValidateCombinerProgram();
    void ApplyNvCombinerProgram();
};

typedef char CheckGeneralCombinerStage[sizeof(OGLGeneralCombinerStage) == 240 ? 1 : -1];
typedef char CheckFinalCombiner[sizeof(OGLFinalCombiner) == 64 ? 1 : -1];
typedef char CheckCombinerProgram[sizeof(OGLCombinerProgram) == 2036 ? 1 : -1];
#endif
