#include "ogl_types.h"

extern "C" {
extern uint g_red_distance, g_blue_distance, g_green_distance;
extern uint *g_red_grid, *g_blue_grid, *g_green_grid;
extern uchar *g_red_map, *g_blue_map, *g_green_map;
extern int g_green_step_squared, g_green_levels, g_green_center;
extern int g_green_initial_delta, g_green_max, g_green_start, g_green_min;
extern int g_green_start_delta, g_green_delta, g_green_stride;
int __cdecl UpdateNearestPaletteLookupBlueAxis(int restart);

// 0x2008b150
int __cdecl UpdateNearestPaletteLookupGreenAxis(int restart) {
    int ginc = g_green_step_squared;
    int gxx_step = ginc * 2;
    int detect = 0;

    if (restart) {
        g_green_start = g_green_center;
        g_green_min = 0;
        g_green_max = g_green_levels - 1;
        g_green_start_delta = g_green_initial_delta;
    }

    int i = g_green_start;
    g_green_delta = g_green_start_delta;
    g_green_distance = g_blue_distance = g_red_distance;
    g_green_grid = g_blue_grid = g_red_grid;
    g_green_map = g_blue_map = g_red_map;
    int first = 1;
    while (i <= g_green_max) {
        if (UpdateNearestPaletteLookupBlueAxis(first)) {
            if (!detect) {
                if (i > g_green_start) {
                    g_red_grid = g_green_grid;
                    g_green_start = i;
                    g_red_map = g_green_map;
                    g_red_distance = g_green_distance;
                    g_green_start_delta = g_green_delta;
                }
                detect = 1;
            }
        } else if (detect) {
            break;
        }
        i++;
        g_blue_grid += g_green_stride;
        g_green_grid += g_green_stride;
        g_blue_map += g_green_stride;
        g_green_map += g_green_stride;
        g_blue_distance += g_green_delta;
        g_green_distance += g_green_delta;
        g_green_delta += gxx_step;
        first = 0;
    }

    i = g_green_start - 1;
    g_green_delta = g_green_start_delta - gxx_step;
    g_green_distance = g_blue_distance = g_red_distance - g_green_delta;
    g_green_grid = g_blue_grid = g_red_grid - g_green_stride;
    g_green_map = g_blue_map = g_red_map - g_green_stride;
    first = 1;
    while (i >= g_green_min) {
        if (UpdateNearestPaletteLookupBlueAxis(first)) {
            if (!detect) {
                g_red_grid = g_green_grid;
                g_green_start = i;
                g_red_map = g_green_map;
                g_red_distance = g_green_distance;
                g_green_start_delta = g_green_delta;
                detect = 1;
            }
        } else if (detect) {
            break;
        }
        g_green_delta -= gxx_step;
        i--;
        g_blue_grid -= g_green_stride;
        g_green_grid -= g_green_stride;
        g_blue_map -= g_green_stride;
        g_green_map -= g_green_stride;
        g_blue_distance -= g_green_delta;
        g_green_distance -= g_green_delta;
        first = 0;
    }
    return detect;
}
}
