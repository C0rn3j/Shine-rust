#ifndef SHINE_DECOMP_OGL_QUANTIZE_H
#define SHINE_DECOMP_OGL_QUANTIZE_H

#include "ogl_types.h"

struct OGLByteRGBA {
    uchar bR;
    uchar bG;
    uchar bB;
    uchar bA;

    OGLByteRGBA& SetRgbColorOpaque(uchar r, uchar g, uchar b);
};

typedef char OGLByteRGBA_size_check[(sizeof(OGLByteRGBA) == 4) ? 1 : -1];

struct OGLQuantizationBox {
    uchar red_min;
    uchar red_max;
    uchar green_min;
    uchar green_max;
    uchar blue_min;
    uchar blue_max;
    uchar padding[2];
    uint weighted_extent;
    uint pixel_count;
    uint occupied_bins;

    int TrimQuantizationBoxRedMinimum();
    int TrimQuantizationBoxRedMaximum();
    int TrimQuantizationBoxGreenMinimum();
    int TrimQuantizationBoxGreenMaximum();
    int TrimQuantizationBoxBlueMinimum();
    int TrimQuantizationBoxBlueMaximum();
    void ComputeQuantizationBoxAverageColor(OGLByteRGBA* pOut);
};

typedef char OGLQuantizationBox_size_check[(sizeof(OGLQuantizationBox) == 20) ? 1 : -1];

#endif
