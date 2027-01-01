#include "ogl_types.h"

extern "C" {
extern int g_blue_step_squared, g_palette_color_index;
extern int g_blue_center, g_blue_levels, g_blue_initial_delta;
extern uint g_blue_distance;
extern uint* g_blue_grid;
extern uchar* g_blue_map;
static int g_blue_min, g_blue_max, g_blue_start, g_blue_start_delta;

// 0x2008b420: restart is reused as the hit flag across both scans.
int __cdecl UpdateNearestPaletteLookupBlueAxis(int restart) {
    int cindex = g_palette_color_index;
    int bxx_step = g_blue_step_squared * 2;
    int bound;

    if (restart) {
        g_blue_start = g_blue_center;
        g_blue_min = 0;
        g_blue_max = g_blue_levels - 1;
        g_blue_start_delta = g_blue_initial_delta;
    }

    restart = 0;
    int i = g_blue_start;
    uint dist = g_blue_distance;
    int xx = g_blue_start_delta;
    uint* dp = g_blue_grid;
    uchar* rgb = g_blue_map;
    bound = g_blue_max;
    while (i <= bound) {
        if (*dp > dist) {
            if (i > g_blue_start) {
                g_blue_start = i;
                g_blue_grid = dp;
                g_blue_map = rgb;
                g_blue_distance = dist;
                g_blue_start_delta = xx;
            }
            restart = 1;
            break;
        }
        ++i;
        ++dp;
        dist += xx;
        ++rgb;
        xx += bxx_step;
    }

    if (restart) {
        while (i <= bound) {
            if (*dp <= dist) break;
            *dp = dist;
            *rgb = (uchar)cindex;
            ++i;
            ++dp;
            dist += xx;
            ++rgb;
            xx += bxx_step;
        }
    }

    bound = g_blue_min;
    i = g_blue_start - 1;
    xx = g_blue_start_delta - bxx_step;
    rgb = g_blue_map;
    dist = g_blue_distance - xx;
    dp = g_blue_grid - 1;
    --rgb;
    if (!restart) {
        while (i >= bound) {
            if (*dp > dist) {
                restart = 1;
                g_blue_start = i;
                g_blue_grid = dp;
                g_blue_map = rgb;
                g_blue_distance = dist;
                g_blue_start_delta = xx;
                break;
            }
            xx -= bxx_step;
            --i;
            --dp;
            --rgb;
            dist -= xx;
        }
    }

    if (restart) {
        while (i >= bound) {
            if (*dp <= dist) break;
            *dp = dist;
            *rgb = (uchar)cindex;
            xx -= bxx_step;
            --i;
            --dp;
            --rgb;
            dist -= xx;
        }
    }
    return restart;
}
}
