#include "ogl_proc.h"

extern "C" {
extern uint g_dwProcedureRandomIndex;
extern uchar g_abProcedureRandomTable[512];
}

struct OGLSparkLine {
    uchar x, y, dx, dy;
};

static inline uint InlineNextProcedureRandomWord() {
    uint lag = (g_dwProcedureRandomIndex - 128) & 0xfc;
    g_dwProcedureRandomIndex = (g_dwProcedureRandomIndex + 4) & 0xfc;
    uint word = *(uint*)(g_abProcedureRandomTable + lag);
    uint* dst = (uint*)(g_abProcedureRandomTable + g_dwProcedureRandomIndex);
    *dst ^= word;
    return word;
}

struct OGLSparksLineOwner : OGLSparksProcedure {
    void DrawRandomizedSparkLine(OGLSparkLine line, uchar start_heat, uchar end_heat);
};

// 0x20007fb0: OGLSparksProcedure::DrawRandomizedSparkLine
void OGLSparksLineOwner::DrawRandomizedSparkLine(OGLSparkLine line, uchar start_heat, uchar end_heat) {
    int dy = line.dy;
    int dx = line.dx;
    if (((dy & 1) && dy * 2 >= dx) || ((dx & 1) && dy * 2 < dx)) {
        line.x += (uchar)((dx & 1) ? -line.dx : line.dx);
        line.y += (uchar)((dy & 1) ? -dy : dy);
        line.dx ^= 1;
        line.dy ^= 1;
        uchar tmp = start_heat;
        start_heat = end_heat;
        end_heat = tmp;
    }

    dx = line.dx;
    dy = line.dy;
    uchar deltas[256];
    int len = line.dx;
    if (len < line.dy) len = line.dy;
    int sum = 0;
    len |= 1;
    for (int i = 0; i < len; ++i) {
        int r = InlineNextProcedureRandomWord() & 255;
        deltas[i] = (uchar)r;
        sum += r;
    }

    int step_y, signed_dy;
    if (dy & 1) {
        step_y = -1;
        signed_dy = -dy;
    } else {
        step_y = 1;
        signed_dy = dy;
    }

    int step_x, signed_dx;
    if (dx & 1) {
        step_x = -1;
        signed_dx = -dx;
    } else {
        step_x = 1;
        signed_dx = dx;
    }

    int heat_acc = (int)start_heat << 23;
    int heat_step = (((int)end_heat - (int)start_heat) << 23) / len;

    // Replace the minor-axis unit step with its fixed-point correction.
    if (line.dx >= line.dy) {
        step_y = ((signed_dy << 6) - sum) / len;
        int y_acc = (int)line.y << 6;
        for (int i = 0; i < dx; ++i) {
            y_acc += deltas[i] + step_y;
            int off = (((y_acc >> 6) & height_mask) << width_shift) + (line.x & width_mask);
            line.x += (uchar)step_x;
            heat_acc += heat_step;
            pixel_data[off] = (uchar)(heat_acc >> 23);
        }
    } else {
        step_x = ((signed_dx << 6) - sum) / len;
        int x_acc = (int)line.x << 6;
        for (int i = 0; i < dy; ++i) {
            x_acc += deltas[i] + step_x;
            int off = ((line.y & height_mask) << width_shift) + ((x_acc >> 6) & width_mask);
            line.y += (uchar)step_y;
            heat_acc += heat_step;
            pixel_data[off] = (uchar)(heat_acc >> 23);
        }
    }
}
