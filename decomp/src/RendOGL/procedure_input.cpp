#include "ogl_proc.h"

extern "C" {
float DAT_200ee75c, DAT_200ee758;
int DAT_200ee780, DAT_200ee77c;
uint DAT_200ee778;
}

void OGLAnimatedProcedure::InitTextureProcedureDimensions() {
    OGLTextureProcedure::InitTextureProcedureDimensions();
}

void OGLWaterProcedure::Drag(uint buttons, float x, float y) {
    HandleWaterDropInput((int)x, (int)y, buttons);
}

static inline void RemoveDrops(OGLWaterProcedure* water, int x, int y) {
    for (int i = 0; i < water->nDrop_count; ++i) {
        OGLWaterDrop& drop = water->drops[i];
        int dx = x - drop.x_half * 2;
        if (dx < 0) dx = -dx;
        int dy = y - drop.y_half * 2;
        if (dy < 0) dy = -dy;
        if (dx + dy <= 12) drop = water->drops[--water->nDrop_count];
    }
}

void OGLWaterProcedure::ApplyWaterProcedureDropInput(uint buttons, float x, float y) {
    int ix = (int)x, iy = (int)y;
    if (buttons & 1) AppendWaterDropAtPosition(ix, iy);
    if (buttons & 2) RemoveDrops(this, ix, iy);
}

void OGLWaterProcedure::HandleWaterDropInput(int x, int y, uint buttons) {
    int left = buttons & 1, right = buttons & 2;
    int moved = 0;
    if (DAT_200ee780 != x || DAT_200ee77c != y) moved = 1;
    int changed = DAT_200ee778 != buttons;
    int allow = 1;
    if ((drop_kind >= 7 && drop_kind <= 14) || drop_kind == 16) allow = 0;
    if (left && allow && (moved || changed)) AppendWaterDropAtPosition(x, y);
    if (right) RemoveDrops(this, x, y);
}

void OGLSparksProcedure::Click(uint buttons, float x, float y) {
    int ix = (int)x, iy = (int)y;
    HandleSparkInput(ix, iy, buttons);
    pixel_data[(iy << width_shift) + ix] = 255;
}

void OGLSparksProcedure::Drag(uint buttons, float x, float y) {
    int ix = (int)x, iy = (int)y;
    HandleSparkInput(ix, iy, buttons);
    pixel_data[((iy & height_mask) << width_shift) + (ix & width_mask)] = 255;
    pixel_data[((iy & height_mask) << width_shift) + ((ix + 1) & width_mask)] = 255;
    pixel_data[((iy & height_mask) << width_shift) + ((ix - 1) & width_mask)] = 255;
}

void OGLGlassProcedure::StepTextureProcedureOnSchedule(float dt) {
    if (!time_method) OGLTextureProcedure::StepTextureProcedureOnSchedule(dt);
    else UpdateGlassPanningAndWarp(dt);
}

void OGLGlassProcedure::StepFixedTimestep(int) {
    UpdateGlassPanningAndWarp(.0083f);
}

void OGLGlassProcedure::Drag(uint flags, float x, float y) {
    if (!(flags & 1)) {
        effective_x = pan_x += DAT_200ee75c - x;
        effective_y = pan_y += DAT_200ee758 - y;
    }
    DAT_200ee75c = x;
    DAT_200ee758 = y;
}
