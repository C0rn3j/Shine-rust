#include "ogl_proc.h"

extern "C" {
extern uint g_dwProcedureRandomIndex;
extern uchar g_abProcedureRandomTable[512];
float DAT_200ee75c, DAT_200ee758;

uint __cdecl NextProcedureRandomWord() {
    uint lag = (g_dwProcedureRandomIndex - 128) & 0xfc;
    g_dwProcedureRandomIndex = (g_dwProcedureRandomIndex + 4) & 0xfc;
    uint word = *(uint*)(g_abProcedureRandomTable + lag);
    *(uint*)(g_abProcedureRandomTable + g_dwProcedureRandomIndex) ^= word;
    return word;
}
}

void OGLTextureProcedure::InitTextureProcedureDimensionsThunk() {
    OGLTextureProcedure::InitTextureProcedureDimensions();
}

void OGLWaterProcedure::HandleWaterDropInputFloat(uint buttons, float x, float y) {
    HandleWaterDropInput((int)x, (int)y, buttons);
}

void OGLSparksProcedure::ApplySparkProcedureSinglePixelInput(uint buttons, float x, float y) {
    int ix = (int)x, iy = (int)y;
    HandleSparkInput(ix, iy, buttons);
    ((uchar*)base.pixel_data)[(iy << base.width_shift) + ix] = 255;
}

void OGLGlassProcedure::AdvanceGlassProcedureBySchedule(float dt) {
    if (!time_method) base.OGLTextureProcedure::StepTextureProcedureOnSchedule(dt);
    else UpdateGlassPanningAndWarp(dt);
}

void OGLGlassProcedure::StepGlassProcedureFixedTimestep(float) {
    UpdateGlassPanningAndWarp(.0083f);
}

void OGLGlassProcedure::DragGlassProcedurePanOffset(uchar flags, float x, float y) {
    if (!(flags & 1)) {
        effective_x = pan_x += DAT_200ee75c - x;
        effective_y = pan_y += DAT_200ee758 - y;
    }
    DAT_200ee75c = x;
    DAT_200ee758 = y;
}
