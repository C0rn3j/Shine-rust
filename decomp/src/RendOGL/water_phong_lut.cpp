#include "ogl_proc.h"

extern "C" double __cdecl cos(double);
#pragma intrinsic(cos)

// 0x20005b60
void OGLWaterPhongProcedure::BuildWaterPhongLookupTable() {
    double light = bump_map_light * 0.0123199711905;
    double angle = bump_map_angle * 0.0123199711905;

    for (int i = 0; i < 1024; ++i) {
        double raw = (512.0f - i) * (bWave_amplitude * (1.0f / 255.0f)) * (1.0f / 196.0f);
        float slope = raw;
        float abs_s = raw;
        if (slope < 0.0f) abs_s = -slope;
        float numerator = slope * 1.5707963267948966;
        double theta = numerator / (abs_s + 1.0f) + 1.5707963267948966;
        int val = (int)(cos(theta - light) * (256 - (phong_range >> 1)));
        float ps = phong_size * (1.0f / 512.0f);
        float diff = theta + theta - light - angle;
        if (ps * ps > diff * diff) {
            if (diff < 0.0f) diff = -diff;
            val = (int)(val + (ps - diff) * (phong_size * 2) / ps);
        }
        if (val < 0) val = 0;
        else if (val > 255) val = 255;
        aWave_lookup[i] = (uchar)val;
    }
}
