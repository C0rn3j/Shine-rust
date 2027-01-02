#include "../ShineMap/image.h"

struct CPcxHeader {
    uchar manufacturer;
    uchar version;
    uchar encoding;
    uchar bits_per_pixel;
    short xmin;
    short ymin;
    short xmax;
    short ymax;
    uchar rest[116];
};
typedef char CheckCPcxHeader[sizeof(CPcxHeader) == 128 ? 1 : -1];

extern "C" {
CImagePixel* g_pcxPixels;
uchar* g_pcxPalette;
uchar* g_pcxIndices;
uchar g_pcxUsed[256];
int g_pcxColorCount;
}

// @va name=CImageFile::CImagePcx_DecodeBuffer v50=0x0043ec70 v51=0x00445040
CImagePcx::CImagePcx(uchar* data, int length) {
    CPcxHeader* header = (CPcxHeader*)data;
    uchar* src = data + sizeof(CPcxHeader);
    if (header->manufacturer != 10 || header->version != 5 ||
        header->encoding != 1 || header->bits_per_pixel != 8 ||
        header->xmax >= 640 || header->ymax >= 480) {
        CImageFile_SetError(3, "not a PCX file");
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
    AllocatePixels(w, h);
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

// @va name=CImagePcx_Destroy v50=0x0043ec40 v51=0x00445010
// @va sym=??_GCImagePcx@@UAEPAXI@Z name=CImageFile::CImagePcx_Delete v50=0x0043ec50 v51=0x00445020
CImagePcx::~CImagePcx() {}
