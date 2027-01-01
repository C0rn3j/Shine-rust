#include "ogl_types.h"

extern "C" {
extern int g_red_step_squared, g_red_levels, g_red_center, g_red_stride;
extern int g_red_initial_delta, g_red_delta;
extern uint g_palette_center_distance, g_red_distance;
extern uint *g_palette_center_grid, *g_red_grid;
extern uchar *g_palette_center_map, *g_red_map;
int __cdecl UpdateNearestPaletteLookupGreenAxis(int restart);

// 0x2008af80
int __cdecl UpdateNearestPaletteLookupRedAxis(void) {
    int i = g_red_center;
    int rxx_step = g_red_step_squared * 2;
    int detect = 0;

    g_red_distance = g_palette_center_distance;
    g_red_delta = g_red_initial_delta;
    g_red_grid = g_palette_center_grid;
    g_red_map = g_palette_center_map;

    int first = 1;
    while (i < g_red_levels) {
        if (UpdateNearestPaletteLookupGreenAxis(first)) {
            detect = 1;
        } else if (detect) {
            break;
        }
        ++i;
        g_red_grid += g_red_stride;
        g_red_map += g_red_stride;
        first = 0;
        g_red_distance += g_red_delta;
        g_red_delta += rxx_step;
    }

    i = g_red_center - 1;
    g_red_delta = g_red_initial_delta - rxx_step;
    g_red_map = g_palette_center_map - g_red_stride;
    g_red_distance = g_palette_center_distance - g_red_delta;
    g_red_grid = g_palette_center_grid - g_red_stride;

    for (first = 1; i >= 0; ) {
        if (UpdateNearestPaletteLookupGreenAxis(first)) {
            detect = 1;
        } else if (detect) {
            break;
        }
        --i;
        g_red_grid -= g_red_stride;
        g_red_map -= g_red_stride;
        g_red_delta -= rxx_step;
        g_red_distance -= g_red_delta;
        first = 0;
    }

    return detect;
}
}
