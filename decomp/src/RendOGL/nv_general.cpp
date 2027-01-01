#include "ogl_nv_combiner.h"
#include "ogl_combiner_errors.h"
#include "ogl_calls.h"

extern "C" __declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);

static inline void InitializeStage(OGLGeneralCombinerStage& stage) {
    stage.portion_count = 2;
    stage.constant_count = 0;
    stage.portions[0].body.InitializeGeneralCombinerPortion();
    stage.portions[0].body.scale_bias = 0;
    stage.portions[0].type = Rgb;
    stage.portions[1].body.InitializeGeneralCombinerPortion();
    stage.portions[1].body.scale_bias = 0;
    stage.portions[1].type = Alpha;
}

void OGLGeneralCombinerProgram::ValidateGeneralCombinerProgram(
        int global_count, OGLCombinerConstant* globals) {
    int limit;
    glGetIntegerv(0x854d, &limit);
    if (count > limit) {
        char message[256];
        sprintf(message, "%d general combiners specified, only %d supported", count, limit);
        g_combinerErrors.Append(message);
        count = limit;
    }
    if (!count) {
        InitializeStage(stages[0]);
        count = 1;
    }
    local_constants = 0;
    int i;
    for (i = 0; i < count; ++i) local_constants += stages[i].constant_count;
    if (local_constants > 0) {
        if (!glCombinerStageParameterfvNV)
            g_combinerErrors.Append("local constant(s) specified, but not supported -- ignored");
        else {
            for (i = 0; i < count; ++i) {
                OGLGeneralCombinerStage& stage = stages[i];
                for (int j = 0; j < global_count; ++j) {
                    int n = stage.constant_count;
                    bool found = false;
                    for (int k = 0; k < n; ++k) {
                        // Compare only the low 16-bit name. Keep the local load before XOR.
                        const volatile uint& local = stage.constants[k].packed;
                        found |= ((globals[j].packed ^ local) & 0xffff) == 0;
                    }
                    if (!found) {
                        stage.constants[n] = globals[j];
                        ++stage.constant_count;
                    }
                }
            }
        }
    }
    for (i = 0; i < count; ++i) stages[i].ValidateGeneralCombinerStage(i);
    for (; i < limit; ++i) {
        OGLGeneralCombinerStage& stage = stages[i];
        OGLGeneralCombinerPortion& p0 = stage.portions[0];
        OGLGeneralCombinerPortion& p1 = stage.portions[1];
        stage.portion_count = 2;
        stage.constant_count = 0;
        p0.body.InitializeGeneralCombinerPortion();
        p0.body.scale_bias = 0;
        p0.type = Rgb;
        p1.body.InitializeGeneralCombinerPortion();
        p1.body.scale_bias = 0;
        p1.type = Alpha;
    }
}

void OGLGeneralCombinerProgram::ApplyNvGeneralCombinerStages() {
    glCombinerParameteriNV(0x854e, count);
    for (int i = 0; i < count; ++i) {
        if (glCombinerStageParameterfvNV) {
            for (int j = 0; j < stages[i].constant_count; ++j) {
                OGLCombinerConstant& constant = stages[i].constants[j];
                glCombinerStageParameterfvNV(0x8550 + i, constant.reg.name, constant.value);
            }
        }
        for (int p = 0; p < 2; ++p) {
            OGLGeneralCombinerPortion& portion = stages[i].portions[p];
            portion.body.OpenGLApplyGeneralCombinerStage(i, portion.type, portion.body.scale_bias);
        }
    }
    if (glCombinerStageParameterfvNV) {
        if (local_constants > 0) glEnable(0x8535);
        else glDisable(0x8535);
    }
}

void OGLGeneralCombinerStage::ValidateGeneralCombinerStage(int stage) {
    if (constant_count == 2 && constants[0].reg.name == constants[1].reg.name)
        g_combinerErrors.Append("local constant set twice");
    switch (portion_count) {
    case 0:
        portions[0].type = Rgb;
    case 1:
        portions[1].type = !portions[0].type;
    case 2:
        if (portions[0].type == portions[1].type) g_combinerErrors.Append("portion declared twice");
    }
    int i;
    for (i = 0; i < portion_count; ++i)
        portions[i].body.ValidateGeneralCombinerPortion(stage, portions[i].type);
    for (; i < 2; ++i) {
        portions[i].body.InitializeGeneralCombinerPortion();
        portions[i].body.scale_bias = 0;
    }
}
