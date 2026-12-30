#include "ogl_quantize.h"
#include "ogl_runtime.h"

extern "C" {

extern void __cdecl BuildPaletteByHistogramBoxSplitting(int* a, int* b, int c);
extern void __cdecl DitherPixelsToQuantizedPalette(
    uint* pixels, int count, int colors, int w, int h, uchar* out_idx, uint* trans
);

extern int DAT_2056f298;
extern int DAT_2056f29c;
extern unsigned short* DAT_2056f2a0;
extern OGLQuantizationBox* DAT_2056f2a4;
extern uchar* DAT_2056f2a8;
extern int DAT_2056f2ac;

extern void* __cdecl memset(void* dst, int val, unsigned int count);
#pragma intrinsic(memset)

void __cdecl FreeColorQuantizationBuffers(void);
void __cdecl MapPixelsToQuantizedPalette(uint* pixels, uint pixel_count, uchar** indices_out, uint* transparent_color);

void __cdecl InitializePaletteDistanceGrid(int* distances, int width, int height, int depth) {
    int count = width * height * depth;
    for (int i = 0; i < count; ++i) distances[i] = -1;
}

// 0x200869f0: InitializeColorQuantizationHistogram
void __cdecl InitializeColorQuantizationHistogram(void) {
    FreeColorQuantizationBuffers();
    DAT_2056f2a0 = new unsigned short[65536];
    memset(DAT_2056f2a0, 0, 0x20000);
    DAT_2056f29c = 0;
    DAT_2056f2ac = 1;
}

// 0x20086a30: FreeColorQuantizationBuffers
void __cdecl FreeColorQuantizationBuffers(void) {
    delete[] DAT_2056f2a8;
    DAT_2056f2a8 = 0;
    delete[] DAT_2056f2a4;
    DAT_2056f2a4 = 0;
    delete[] DAT_2056f2a0;
    DAT_2056f2a0 = 0;
}

// 0x20086a80: AccumulateRgb565ColorHistogram
void __cdecl AccumulateRgb565ColorHistogram(uint* src, int nCount, uint* pTransparentColor) {
    if (nCount == 0 || DAT_2056f2ac != 1)
        return;

    uint* pPixels = src;
    DAT_2056f29c += nCount;
    if (pTransparentColor != 0) {
        uint trans = *pTransparentColor & 0xffffff;
        while (nCount--) {
            uint px = *pPixels++;
            if (trans != (px & 0xffffff)) {
                int idx = ((px >> 8) & 0xf800) + ((px >> 5) & 0x7e0) + ((px >> 3) & 0x1f);
                unsigned short* entry = &DAT_2056f2a0[idx];
                (*entry)++;
                if (*entry == 0)
                    *entry = 0xffff;
            }
        }
        return;
    }

    while (nCount--) {
        uint px = *pPixels++;
        int idx = ((px >> 8) & 0xf800) + ((px >> 5) & 0x7e0) + ((px >> 3) & 0x1f);
        unsigned short* entry = &DAT_2056f2a0[idx];
        (*entry)++;
        if (*entry == 0)
            *entry = 0xffff;
    }
}

// 0x20087840: ComputeQuantizationBoxWeightedExtent
void __fastcall ComputeQuantizationBoxWeightedExtent(OGLQuantizationBox* pBox) {
    int dr = pBox->red_max - pBox->red_min;
    int dg = pBox->green_max - pBox->green_min;
    int db = pBox->blue_max - pBox->blue_min;
    pBox->weighted_extent = dg * dg * 0x24b + dr * dr * 0x256 + db * db * 0xe4;
}

// 0x200878b0: CountQuantizationBoxHistogram
void __fastcall CountQuantizationBoxHistogram(OGLQuantizationBox* pBox) {
    pBox->occupied_bins = 0;
    pBox->pixel_count = 0;
    for (int b = pBox->blue_min; b <= pBox->blue_max; b++) {
        for (int g = pBox->green_min; g <= pBox->green_max; g++) {
            unsigned short* p = &DAT_2056f2a0[(b << 11) + (g << 5) + pBox->red_min];
            for (int r = pBox->red_max - pBox->red_min; r >= 0; r--, p++) {
                if (*p != 0) {
                    pBox->pixel_count += *p;
                    pBox->occupied_bins++;
                }
            }
        }
    }
}

// 0x20088040: CompareByteEntryWeightDesc
int __cdecl CompareByteEntryWeightDesc(uchar* lhs, uchar* rhs) {
    int a = (int)DAT_2056f2a4[*lhs].pixel_count;
    int b = (int)DAT_2056f2a4[*rhs].pixel_count;
    if (a > b)
        return -1;
    return a != b;
}

// 0x20088080: MapPixelsToQuantizedPalette
void __cdecl MapPixelsToQuantizedPalette(uint* src, uint pixel_count, uchar** indices_out, uint* transparent_color) {
    if (DAT_2056f2ac != 1 && DAT_2056f2ac != 2)
        return;

    uchar* hist8 = (uchar*)DAT_2056f2a0;
    int offset = (transparent_color != 0) ? 1 : 0;
    if (DAT_2056f2ac == 1) {
        for (int i = 0; i < DAT_2056f298; i++) {
            OGLQuantizationBox* box = &DAT_2056f2a4[DAT_2056f2a8[i + offset] - offset];
            int width = (box->red_max - box->red_min) + 1;
            for (int b = box->blue_min; b <= box->blue_max; b++) {
                for (int g = box->green_min; g <= box->green_max; g++) {
                    memset(&hist8[(b << 11) + (g << 5) + box->red_min], (uchar)(i + offset), width);
                }
            }
        }
        DAT_2056f2ac = 2;
    }

    if (*indices_out == 0)
        *indices_out = new uchar[pixel_count];

    uint* pixels = src;
    uchar* dst = *indices_out;
    uint n = pixel_count;
    if (transparent_color != 0) {
        uint trans = *transparent_color & 0xffffff;
        if (n) {
            while (n--) {
                uint px = *pixels++;
                if (trans == (px & 0xffffff))
                    *dst++ = 0;
                else
                    *dst++ = hist8[((px >> 8) & 0xf800) + ((px >> 5) & 0x7e0) + (px >> 3 & 0x1f)];
            }
        }
    } else {
        if (n) {
            while (n--) {
                uint px = *pixels++;
                *dst++ = hist8[((px >> 8) & 0xf800) + ((px >> 5) & 0x7e0) + (px >> 3 & 0x1f)];
            }
        }
    }
}

// 0x20088630: QuantizeImagePixels
void __cdecl QuantizeImagePixels(
    uint* pPixels_rgba,
    int nPixelCount,
    int nMax_colors,
    uchar** pOut_indices,
    int* pOut_width,
    int* pOut_height,
    int nDither
) {
    InitializeColorQuantizationHistogram();
    AccumulateRgb565ColorHistogram(pPixels_rgba, nPixelCount, 0);
    BuildPaletteByHistogramBoxSplitting(pOut_width, pOut_height, 0);
    if (nDither != 0) {
        DitherPixelsToQuantizedPalette(pPixels_rgba, nPixelCount, nMax_colors, *pOut_width, *pOut_height, (uchar*)pOut_indices, 0);
        FreeColorQuantizationBuffers();
    } else {
        MapPixelsToQuantizedPalette(pPixels_rgba, nPixelCount, pOut_indices, 0);
        FreeColorQuantizationBuffers();
    }
}

} // extern "C"

// 0x20087970: OGLQuantizationBox::TrimQuantizationBoxRedMinimum
int OGLQuantizationBox::TrimQuantizationBoxRedMinimum() {
    uchar orig = red_min;
    while (red_min <= red_max) {
        for (uchar b = blue_min; b <= blue_max; b++) {
            unsigned short* p = &DAT_2056f2a0[(b << 11) + (green_min << 5) + red_min];
            for (int g = green_max - green_min; g >= 0; g--, p += 32) {
                if (*p != 0)
                    return red_min != orig;
            }
        }
        red_min++;
    }
    return red_min != orig;
}

// 0x20087a40: OGLQuantizationBox::TrimQuantizationBoxRedMaximum
int OGLQuantizationBox::TrimQuantizationBoxRedMaximum() {
    uchar orig = red_max;
    while (red_max >= red_min) {
        for (uchar b = blue_min; b <= blue_max; b++) {
            unsigned short* p = &DAT_2056f2a0[(b << 11) + (green_min << 5) + red_max];
            for (int g = green_max - green_min; g >= 0; g--, p += 32) {
                if (*p != 0)
                    return red_max != orig;
            }
        }
        red_max--;
    }
    return red_max != orig;
}

// 0x20087b20: OGLQuantizationBox::TrimQuantizationBoxGreenMinimum
int OGLQuantizationBox::TrimQuantizationBoxGreenMinimum() {
    uchar orig = green_min;
    while (green_min <= green_max) {
        for (uchar b = blue_min; b <= blue_max; b++) {
            unsigned short* p = &DAT_2056f2a0[(b << 11) + (green_min << 5) + red_min];
            for (int r = red_max - red_min; r >= 0; r--, p++) {
                if (*p != 0)
                    return green_min != orig;
            }
        }
        green_min++;
    }
    return green_min != orig;
}

// 0x20087c00: OGLQuantizationBox::TrimQuantizationBoxGreenMaximum
int OGLQuantizationBox::TrimQuantizationBoxGreenMaximum() {
    uchar orig = green_max;
    while (green_max >= green_min) {
        for (uchar b = blue_min; b <= blue_max; b++) {
            unsigned short* p = &DAT_2056f2a0[(b << 11) + (green_max << 5) + red_min];
            for (int r = red_max - red_min; r >= 0; r--, p++) {
                if (*p != 0)
                    return green_max != orig;
            }
        }
        green_max--;
    }
    return green_max != orig;
}

// 0x20087ce0: OGLQuantizationBox::TrimQuantizationBoxBlueMinimum
int OGLQuantizationBox::TrimQuantizationBoxBlueMinimum() {
    uchar orig = blue_min;
    while (blue_min <= blue_max) {
        for (uchar g = green_min; g <= green_max; g++) {
            unsigned short* p = &DAT_2056f2a0[(blue_min << 11) + (g << 5) + red_min];
            for (int r = red_max - red_min; r >= 0; r--, p++) {
                if (*p != 0)
                    return blue_min != orig;
            }
        }
        blue_min++;
    }
    return blue_min != orig;
}

// 0x20087dc0: OGLQuantizationBox::TrimQuantizationBoxBlueMaximum
int OGLQuantizationBox::TrimQuantizationBoxBlueMaximum() {
    uchar orig = blue_max;
    while (blue_max >= blue_min) {
        for (uchar g = green_min; g <= green_max; g++) {
            unsigned short* p = &DAT_2056f2a0[(blue_max << 11) + (g << 5) + red_min];
            for (int r = red_max - red_min; r >= 0; r--, p++) {
                if (*p != 0)
                    return blue_max != orig;
            }
        }
        blue_max--;
    }
    return blue_max != orig;
}

// 0x20087ea0: OGLQuantizationBox::ComputeQuantizationBoxAverageColor
void OGLQuantizationBox::ComputeQuantizationBoxAverageColor(OGLByteRGBA* pOut) {
    uint total = 0;
    uint sumR = 0;
    uint sumG = 0;
    uint sumB = 0;

    for (int b = blue_min; b <= blue_max; b++) {
        for (int g = green_min; g <= green_max; g++) {
            unsigned short* p = &DAT_2056f2a0[(b << 11) + (g << 5) + red_min];
            for (int r = red_min; r <= red_max; r++, p++) {
                if (*p != 0) {
                    uint w = *p;
                    total += w;
                    sumR += w * r;
                    sumG += w * g;
                    sumB += w * b;
                }
            }
        }
    }

    if (!total) {
        OGLByteRGBA fallback;
        fallback.bR = 0;
        fallback.bG = 0;
        fallback.bB = 0;
        fallback.bA = 255;
        *pOut = fallback;
        return;
    }

    pOut->bR = (uchar)(((sumR + (total >> 1)) << 3) / total);
    pOut->bG = (uchar)(((sumG + (total >> 1)) << 2) / total);
    pOut->bB = (uchar)(((sumB + (total >> 1)) << 3) / total);
}

// 0x200886c0: OGLByteRGBA::SetRgbColorOpaque
OGLByteRGBA& OGLByteRGBA::SetRgbColorOpaque(uchar r, uchar g, uchar b) {
    bR = r;
    bG = g;
    bB = b;
    bA = 0xff;
    return *this;
}
