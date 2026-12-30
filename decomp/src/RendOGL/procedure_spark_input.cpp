#include "ogl_proc.h"

extern "C" {
int __cdecl abs(int);
#pragma intrinsic(abs)
int g_nSparkPreviousX, g_nSparkPreviousY;
uint g_dwSparkPreviousLeft, g_dwSparkPreviousRight;
}

void OGLSparksProcedure::AppendSparksAlongLine(int x, int y, int end_x, int end_y, int) {
    int dx = end_x - x, dy = end_y - y;
    if (!dx && !dy) return;
    int step, error, diagonal, i;
    int sx, sy;
    if (dx < 0) sx = -1;
    else if (dx > 0) sx = 1;
    else sx = 0;
    if (dy < 0) sy = -1;
    else if (dy > 0) sy = 1;
    else sy = 0;
    if (dx < 0) dx = -dx;
    if (dy < 0) dy = -dy;
    // Both branches stop before the terminal pixel. The shallow branch uses
    // twice the initial error where the steep branch uses twice the length.
    if (dx >= dy) {
        step = 2 * dy;
        error = step - dx;
        diagonal = step - 2 * error;
        for (i = 1; i <= dx; ++i) {
            AppendSparkAtPosition(x, y);
            if (error < 0) error += step;
            else {
                error += diagonal;
                y += sy;
            }
            x += sx;
        }
    } else {
        step = 2 * dx;
        error = step - dy;
        diagonal = step - 2 * dy;
        for (i = 1; i <= dy; ++i) {
            AppendSparkAtPosition(x, y);
            if (error < 0) error += step;
            else {
                error += diagonal;
                x += sx;
            }
            y += sy;
        }
    }
}

static inline void FinishSpark(OGLSparksProcedure* proc) {
    for (int i = proc->active_count - 1; i >= 0; --i) {
        OGLSpark& spark = proc->records[i];
        if ((spark.type == 23 || spark.type == 24) && !spark.param_d) {
            spark.param_d = proc->aSpark_template_params[4];
            if (!spark.param_d) spark.param_d = 1;
            break;
        }
    }
}

void OGLSparksProcedure::HandleSparkInput(int x, int y, uint buttons) {
    uint left = buttons & 1, right = buttons & 2;
    int moved = 0;
    if (g_nSparkPreviousX != x || g_nSparkPreviousY != y) moved = 1;
    int right_changed = right != g_dwSparkPreviousRight;
    int left_changed = left != g_dwSparkPreviousLeft;
    if (left_changed) {
        if (left) {
            start_x = (uchar)x;
            start_y = (uchar)y;
        } else {
            start_x = 0;
            start_y = 0;
        }
    }
    if (!left && (left_changed || moved)) FinishSpark(this);
    if (left && (buttons || left_changed)) {
        if (!left_changed && nSpark_kind < 4)
            AppendSparksAlongLine(g_nSparkPreviousX, g_nSparkPreviousY, x, y, 1);
        if (left_changed || nSpark_kind >= 4) AppendSparkAtPosition(x, y);
    }
    if (!left_changed && !moved && left) FinishSpark(this);
    if (right && (buttons || right_changed)) {
        for (int i = 0; i < active_count; ++i) {
            // Both distances use x. The replacement is skipped on removal.
            if (abs(x - records[i].x) + abs(x - records[i].y) <= 12)
                records[i] = records[--active_count];
        }
    }
    g_dwSparkPreviousLeft = left;
    g_dwSparkPreviousRight = right;
    g_nSparkPreviousX = x;
    g_nSparkPreviousY = y;
}
