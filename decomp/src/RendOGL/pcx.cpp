#include "ogl_image.h"

struct OGLPcxHeader {
    uchar manufacturer, version, encoding, bits_per_pixel;
    short xmin, ymin, xmax, ymax;
    uchar rest[116];
};
typedef char CheckPcxHeader[sizeof(OGLPcxHeader) == 128 ? 1 : -1];

extern "C" {
OGLImagePixel* g_pcxPixels;
uchar* g_pcxPalette;
uchar* g_pcxIndices;
uchar g_pcxUsed[256];
int g_pcxColorCount;
}

OGLPcxImage::OGLPcxImage(uchar* data, int length) {
    OGLPcxHeader* header = (OGLPcxHeader*)data;
    uchar* src = data + sizeof(OGLPcxHeader);
    if (header->manufacturer != 10 || header->version != 5 ||
        header->encoding != 1 || header->bits_per_pixel != 8 ||
        header->xmax >= 640 || header->ymax >= 480) {
        SetImageLoaderStatus(3, "not a PCX file");
        return;
    }

    int w = header->xmax + 1;
    int h = header->ymax + 1;
    format = 1;
    g_pcxPalette = palette_rgb = new uchar[768];
    uchar* palette = data + length - 768;
    for (int index = 0; index < 256; ++index) {
        int i = index * 3;
        g_pcxPalette[i] = palette[0];
        g_pcxPalette[i + 1] = palette[1];
        g_pcxPalette[i + 2] = palette[2];
        palette += 3;
        g_pcxUsed[index] = 0;
    }
    g_pcxColorCount = 0;
    AllocateImagePixelBuffers(w, h);
    g_pcxPixels = rgba_pixels;
    g_pcxIndices = indexed_pixels;
    uchar* row = g_pcxIndices;
    int pos = 0;
    for (int y = 0; y <= header->ymax; ++y, row += header->xmax + 1) {
        for (int x = 0; x <= header->xmax;) {
            uchar value = *src++;
            int run;
            if ((value & 0xc0) == 0xc0) {
                run = value & 63;
                value = *src++;
            } else {
                run = 1;
            }
            while (run-- > 0) {
                row[x++] = value;
                ((uchar*)&g_pcxPixels[pos])[0] = g_pcxPalette[value * 3];
                ((uchar*)&g_pcxPixels[pos])[1] = g_pcxPalette[value * 3 + 1];
                ((uchar*)&g_pcxPixels[pos])[2] = g_pcxPalette[value * 3 + 2];
                ((uchar*)&g_pcxPixels[pos])[3] = 0;
                ++pos;
                if (!g_pcxUsed[value]) {
                    g_pcxUsed[value] = 1;
                    ++g_pcxColorCount;
                }
            }
        }
    }
}
