#include "../ShineMap/image.h"

extern "C" {
int __cdecl strncmp(const char*, const char*, uint);

const char* g_gif87a = "GIF87a";
const char* g_gif89a = "GIF89a";

int g_gifBitOffset;
int g_gifXC;
int g_gifYC;
int g_gifPass;
int g_gifOutCount;
uchar* g_gifPalette;
uchar* g_gifRaster;
CImagePixel* g_gifRgba;
uchar* g_gifIndexed;
int g_gifWidth;
int g_gifHeight;
int g_gifHasColormap;
int g_gifBitsPerPixel;
int g_gifColorMapSize;
int g_gifColorMask;
int g_gifBackground;
int g_gifLeft;
int g_gifTop;
int g_gifImageW;
int g_gifImageH;
int g_gifInterlace;
int g_gifBytesPerScanline;
int g_gifEOICode;
int g_gifFirstFree;
int g_gifMaxCode;
int g_gifReadMask;
int g_gifInitCodeSize;
int g_gifCodeSize;
int g_gifFreeCode;
int g_gifClearCode;
int g_gifCode;
int g_gifCurCode;
int g_gifInCode;
int g_gifOldCode;
int g_gifFinChar;
uchar g_gifUsed[256];
int g_gifColorCount;
}

static inline uchar GifNextByte(uchar** cursor) {
    uchar b = **cursor;
    ++(*cursor);
    return b;
}

static inline int GifReadWord(uchar** cursor) {
    int lo = GifNextByte(cursor);
    int hi = *(*cursor)++;
    return lo + (hi << 8);
}

static inline int GifReadCode() {
    int byteOffset = g_gifBitOffset / 8;
    int raw = g_gifRaster[byteOffset] + (g_gifRaster[byteOffset + 1] << 8);
    if (g_gifCodeSize >= 8)
        raw += (g_gifRaster[byteOffset + 2] << 16);
    raw >>= (g_gifBitOffset % 8);
    g_gifBitOffset += g_gifCodeSize;
    return raw & g_gifReadMask;
}

static inline void GifAddToPixel(uchar index) {
    if (g_gifYC < g_gifImageH) {
        int dst = g_gifYC * g_gifBytesPerScanline + g_gifXC;
        ((uchar*)&g_gifRgba[dst])[0] = g_gifPalette[index * 3];
        ((uchar*)&g_gifRgba[dst])[1] = g_gifPalette[index * 3 + 1];
        ((uchar*)&g_gifRgba[dst])[2] = g_gifPalette[index * 3 + 2];
        ((uchar*)&g_gifRgba[dst])[3] = 0;
        g_gifIndexed[g_gifYC * g_gifBytesPerScanline + g_gifXC] = index;
    }
    if (!g_gifUsed[index]) {
        g_gifUsed[index] = 1;
        g_gifColorCount++;
    }
    g_gifXC++;
    if (g_gifXC == g_gifImageW) {
        g_gifXC = 0;
        if (!g_gifInterlace) {
            g_gifYC++;
        } else {
            switch (g_gifPass) {
            case 0:
                g_gifYC += 8;
                if (g_gifYC >= g_gifImageH) {
                    g_gifPass++;
                    g_gifYC = 4;
                }
                break;
            case 1:
                g_gifYC += 8;
                if (g_gifYC >= g_gifImageH) {
                    g_gifPass++;
                    g_gifYC = 2;
                }
                break;
            case 2:
                g_gifYC += 4;
                if (g_gifYC >= g_gifImageH) {
                    g_gifPass++;
                    g_gifYC = 1;
                }
                break;
            case 3:
                g_gifYC += 2;
                break;
            }
        }
    }
}

// @va name=CImageFile::CImageGif_DecodeBuffer v50=0x0043d8e0 v51=0x00443c50
CImageGif::CImageGif(uchar* data, int size) {
    if (strncmp((char*)data, "GIF87a", 6) && strncmp((char*)data, "GIF89a", 6)) {
        CImageFile_SetError(3, "not a GIF file");
        return;
    }

    format = 4;
    short transparent = -1;
    int* prefix = new int[4096];
    int* suffix = new int[4096];
    int* outCode = new int[1025];

    g_gifBitOffset = 0;
    g_gifYC = 0;
    g_gifXC = 0;
    g_gifPass = 0;
    g_gifOutCount = 0;
    g_gifPalette = 0;

    g_gifRaster = new uchar[size];

    uchar* ptr = data;
    uchar* dst;
    uchar b, count;
    int codeSize;
    if (strncmp((char*)ptr, g_gif87a, 6) && strncmp((char*)ptr, g_gif89a, 6)) {
        CImageFile_SetError(3, "not a GIF file");
        goto cleanup;
    }
    ptr += 6;

    g_gifWidth = GifReadWord(&ptr);
    g_gifHeight = GifReadWord(&ptr);
    b = GifNextByte(&ptr);
    g_gifHasColormap = (b >> 7) & 1;
    g_gifBitsPerPixel = (b & 7) + 1;
    g_gifColorMapSize = 1 << g_gifBitsPerPixel;
    g_gifColorMask = g_gifColorMapSize - 1;
    g_gifBackground = *ptr++;

    if (*ptr++ != 0) {
        CImageFile_SetError(3, "corrupt GIF file (bad screen descriptor)");
        goto cleanup;
    }

    palette_rgb = new uchar[g_gifColorMapSize * 3];
    if (g_gifHasColormap) {
        for (int i = 0; i < g_gifColorMapSize; i++) {
            palette_rgb[i * 3] = *ptr++;
            palette_rgb[i * 3 + 1] = *ptr++;
            palette_rgb[i * 3 + 2] = *ptr++;
            g_gifUsed[i] = 0;
        }
        g_gifPalette = palette_rgb;
        g_gifColorCount = 0;
    }

    for (;;) {
        uchar block = *ptr++;
        if (block == ',') {
            if (transparent >= 0) {
                transparent_index = transparent;
            }
            break;
        }
        if (block != '!') {
            CImageFile_SetError(3, "corrupt GIF89a file");
            goto cleanup;
        }
        uchar ext = *ptr++;
        switch (ext) {
        case 0xf9:
            if (ptr[1] & 1) {
                transparent = ptr[4];
            }
            ptr += *ptr + 1;
            break;
        case 0x01:
        case 0xfe:
        case 0xff:
            break;
        default:
            CImageFile_SetError(3, "invalid GIF89 extension");
            goto cleanup;
        }
        while (*ptr++) {
            ptr += ptr[-1];
        }
    }

    g_gifLeft = GifReadWord(&ptr);
    g_gifTop = GifReadWord(&ptr);
    g_gifImageW = GifReadWord(&ptr);
    g_gifImageH = GifReadWord(&ptr);
    b = *ptr++;
    g_gifInterlace = (b & 0x40) != 0;
    AllocatePixels(g_gifImageW, g_gifImageH);
    g_gifRgba = rgba_pixels;
    g_gifIndexed = indexed_pixels;

    codeSize = *ptr++;
    g_gifClearCode = 1 << codeSize;
    g_gifEOICode = g_gifClearCode + 1;
    g_gifFirstFree = g_gifClearCode + 2;
    g_gifInitCodeSize = codeSize + 1;
    g_gifCodeSize = g_gifInitCodeSize;
    g_gifMaxCode = 1 << g_gifCodeSize;
    g_gifReadMask = g_gifMaxCode - 1;
    g_gifFreeCode = g_gifFirstFree;

    dst = g_gifRaster;
    do {
        count = *ptr++;
        for (int i = 0; i < count; i++) {
            *dst++ = *ptr++;
        }
        if (dst - g_gifRaster > size) {
            CImageFile_SetError(3, "corrupt GIF file (unblock)");
            goto cleanup;
        }
    } while (count);

    g_gifBytesPerScanline = g_gifImageW;
    g_gifCode = GifReadCode();
    while (g_gifCode != g_gifEOICode) {
        if (g_gifCode == g_gifClearCode) {
            g_gifCodeSize = g_gifInitCodeSize;
            g_gifMaxCode = 1 << g_gifCodeSize;
            g_gifReadMask = g_gifMaxCode - 1;
            g_gifFreeCode = g_gifFirstFree;
            g_gifCurCode = GifReadCode();
            g_gifOldCode = g_gifCurCode;
            g_gifFinChar = g_gifCurCode & g_gifColorMask;
            GifAddToPixel((uchar)g_gifFinChar);
        } else {
            g_gifCurCode = g_gifInCode = g_gifCode;
            if (g_gifCurCode >= g_gifFreeCode) {
                g_gifCurCode = g_gifOldCode;
                outCode[g_gifOutCount++] = g_gifFinChar;
            }
            while (g_gifCurCode > g_gifColorMask) {
                if (g_gifOutCount > 1024) {
                    CImageFile_SetError(3, "Corrupt GIF file (OutCount)!");
                    goto cleanup;
                }
                outCode[g_gifOutCount++] = suffix[g_gifCurCode];
                g_gifCurCode = prefix[g_gifCurCode];
            }
            g_gifFinChar = g_gifCurCode & g_gifColorMask;
            outCode[g_gifOutCount++] = g_gifFinChar;
            for (int i = g_gifOutCount - 1; i >= 0; i--) {
                GifAddToPixel((uchar)outCode[i]);
            }
            g_gifOutCount = 0;
            prefix[g_gifFreeCode] = g_gifOldCode;
            suffix[g_gifFreeCode] = g_gifFinChar;
            g_gifOldCode = g_gifInCode;
            g_gifFreeCode++;
            if (g_gifFreeCode >= g_gifMaxCode && g_gifCodeSize < 12) {
                g_gifCodeSize++;
                g_gifMaxCode *= 2;
                g_gifReadMask = (1 << g_gifCodeSize) - 1;
            }
        }
        g_gifCode = GifReadCode();
    }

cleanup:
    if (g_gifRaster) delete[] g_gifRaster;
    if (prefix) delete[] prefix;
    if (suffix) delete[] suffix;
    if (outCode) delete[] outCode;
}

// @va name=CImageGif_Destroy v50=0x0043e4b0 v51=0x00444870
// @va sym=??_GCImageGif@@UAEPAXI@Z name=CImageFile::CImageGif_Delete v50=0x0043e490 v51=0x00444850
CImageGif::~CImageGif() {}
