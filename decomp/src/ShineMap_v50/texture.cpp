#include "../ShineMap/image.h"

extern "C" {
void* __cdecl AllocateCompilerMemory(unsigned int size);
void __cdecl FreeCompilerMemory(void* ptr);
void __cdecl PrintCompilerDiagnostic(int level, const char* fmt, ...);
void __cdecl PrintCompilerWarning(const char* fmt, ...);
void __cdecl AbortCompiler(const char* fmt, ...);
void __cdecl AbortCompilerFormatted(const char* fmt, ...);
int __cdecl CompareStringsIgnoreCase(const char* a, const char* b);
void __cdecl ResolveCompilerDataPath(const char* rel, const char* dir, char* out);
void __cdecl StripFileExtension(const char* in, char* out);
void __cdecl SetDefaultFileExtension(char* path, const char* ext);
void __cdecl ConvertSlashesToBackslashes(const char* in, char* out);
CImageFile* __cdecl LoadImageFileFromDisk(const char* path);
int __cdecl LittleLongIdentity(int val);
float __cdecl LittleFloatIdentity(float val);
const char* __cdecl CResFile_GetErrorMessage();
char* __cdecl strtok(char* str, const char* delim);
void* __cdecl memcpy(void* dst, const void* src, unsigned int count);
char* __cdecl strcpy(char* dst, const char* src);
char* __cdecl strcat(char* dst, const char* src);
#pragma intrinsic(memcpy, strcpy, strcat)

extern char g_szBasePath[];
extern char g_szTextureDir[];
}

struct BakeTexture {
    int nActive;
    int nIndex;
    char aEntryName[48];
    char aArchiveName[16];
    int nField48;
    char aFullName[64];
    int nWidth;
    int nHeight;
    float aHeaderRgb[3];
    int nFormat;
    int nIndexPlusOne;
    unsigned char* pRgba;
};

typedef char _check_BakeTexture_size[sizeof(BakeTexture) == 0xac ? 1 : -1];

struct StxDiskHeader {
    unsigned char aPad00[0x20];
    int width;
    int height;
    int offset;
    unsigned char aPad2c[0x4c - 0x2c];
    int format;
    int nField50;
    int flags;
    unsigned char aPad58[0x60 - 0x58];
    int avgR;
    int avgG;
    int avgB;
};

typedef char _check_StxDiskHeader_size[sizeof(StxDiskHeader) == 0x6c ? 1 : -1];

struct BakeMipHeader {
#ifdef SHINEMAP_V51
    char name[64];
    int width;
    int height;
    int offset;
    float avgR;
    float avgG;
    float avgB;
    int nField58;
    int format;
    int aPad60[3];
#else
    char name[32];
    int width;
    int height;
    int offset;
    int aPad2c[8];
    int format;
    int nField50;
    int flags;
    int nField58;
    int nField5c;
    int avgR;
    int avgG;
    int avgB;
#endif
};

typedef char _check_BakeMipHeader_size[sizeof(BakeMipHeader) == 0x6c ? 1 : -1];

struct CResFile {
    char m_Pad[0x818];

    CResFile(const char* name);
    ~CResFile();
    int mfOpen(int mode);
    void* mfFileRead2(const char* name, unsigned int size);
    int mfFileRead(const char* name, void* data);
};

typedef char _check_CResFile_size[sizeof(CResFile) == 0x818 ? 1 : -1];

const char* g_apImageExtensions[] = {
    ".jpg",
    ".jpeg",
    ".png",
    ".tga",
    ".pcx",
    ".gif",
    0
};

unsigned char g_aBakePalette[256][4];
int g_nBakeTextures;
BakeTexture* g_apBakeTextures[2048];

extern "C" {
BakeTexture* __cdecl ConvertImageToBakeTexture(CImageFile* image, char* name, char* group);
unsigned char* __cdecl ResizeBakeTextureBuffer(CImageFile* image, BakeMipHeader* hdr, int* outSize);
}

// @va name=LoadTextureImageFromDisk v50=0x00446710 v51=0x004502a0
extern "C" BakeTexture* __cdecl LoadTextureImageFromDisk(char* name) {
    char base[128];
    char path[128];
    ResolveCompilerDataPath(g_szBasePath, g_szTextureDir, base);
    if (!g_apImageExtensions[0]) return 0;
    const char** ext = g_apImageExtensions;
    while (*ext) {
        strcpy(path, base);
        strcat(path, name);
        strcat(path, *ext);
        CImageFile* img = LoadImageFileFromDisk(path);
        if (img) {
            if (!g_nImageDecodeError && img->format) {
                return ConvertImageToBakeTexture(img, name, "AllImages");
            }
            delete img;
        }
        ++ext;
    }
    return 0;
}

// @va name=ResizeBakeTextureBuffer v50=0x00445fc0 v51=0x0044fb30
extern "C" unsigned char* __cdecl ResizeBakeTextureBuffer(CImageFile* image, BakeMipHeader* hdr, int* outSize) {
    int format;
    switch (image->format) {
    case 1:
    case 4:
        format = 0;
        break;
    case 2:
    case 3:
    case 5:
        format = (image->bits_or_data_size == 32) ? 3 : 2;
        break;
    default:
        return 0;
    }

    *outSize = 0;
    hdr->format = format;

    unsigned char* rgbaSrc = (unsigned char*)image->rgba_pixels;
    unsigned char* idxSrc = image->indexed_pixels;
    int transIdx = image->transparent_index;
    unsigned char* palSrc = image->palette_rgb;

    unsigned char* pal;
    if (palSrc) {
        for (int i = 0; i < 256; ++i) {
            g_aBakePalette[i][0] = palSrc[i * 3 + 0];
            g_aBakePalette[i][1] = palSrc[i * 3 + 1];
            g_aBakePalette[i][2] = palSrc[i * 3 + 2];
            if (transIdx == i)
                g_aBakePalette[i][3] = 0;
            else
                g_aBakePalette[i][3] = 255;
        }
        pal = &g_aBakePalette[0][0];
    } else {
        pal = 0;
    }

    int w = image->width;
    int h = image->height;
    int sumR = 0, sumG = 0, sumB = 0;
    unsigned char* buf;

    switch (format) {
    case 0: {
        hdr->offset = 0;
        *outSize = w * h + 1024;
        buf = (unsigned char*)AllocateCompilerMemory(*outSize);
        if (!buf) {
            PrintCompilerDiagnostic(7, "Can't allocate memory for mip texture");
            return 0;
        }
        memcpy(buf, pal, 1024);
        unsigned char* dst = buf + 1024;
        for (int y = 0; y < h; ++y) {
            for (int x = 0; x < w; ++x) {
                unsigned int idx = idxSrc[y * w + x];
                *dst++ = (unsigned char)idx;
                unsigned char* c = pal + idx * 4;
                sumR += c[0];
                sumG += c[1];
                sumB += c[2];
            }
        }
        break;
    }
    case 2: {
        hdr->offset = 0;
        *outSize = w * h * 3;
        buf = (unsigned char*)AllocateCompilerMemory(*outSize);
        if (!buf) {
            PrintCompilerDiagnostic(7, "Can't allocate memory for mip texture");
            return 0;
        }
        unsigned char* dst = buf;
        for (int y = 0; y < h; ++y) {
            unsigned char* src = rgbaSrc + y * w * 4;
            for (int x = 0; x < w; ++x) {
                unsigned char r = src[0];
                unsigned char g = src[1];
                unsigned char b = src[2];
                dst[0] = r;
                dst[1] = g;
                dst[2] = b;
                sumR += r;
                sumG += g;
                sumB += b;
                src += 4;
                dst += 3;
            }
        }
        break;
    }
    case 3: {
        hdr->offset = 0;
        *outSize = w * h * 4;
        buf = (unsigned char*)AllocateCompilerMemory(*outSize);
        if (!buf) {
            PrintCompilerDiagnostic(7, "Can't allocate memory for mip texture");
            return 0;
        }
        unsigned char* dst = buf;
        for (int y = 0; y < h; ++y) {
            unsigned char* src = rgbaSrc + y * w * 4;
            for (int x = 0; x < w; ++x) {
                unsigned char r = src[0];
                unsigned char g = src[1];
                unsigned char b = src[2];
                dst[0] = r;
                dst[1] = g;
                dst[2] = b;
                dst[3] = src[3];
                sumR += r;
                sumG += g;
                sumB += b;
                src += 4;
                dst += 4;
            }
        }
        break;
    }
    default:
        buf = (unsigned char*)outSize;
        sumR = (int)outSize;
        sumG = (int)outSize;
        sumB = (int)outSize;
        break;
    }

    int pixels = w * h;
#ifdef SHINEMAP_V51
    hdr->avgR = (float)(sumR / pixels);
    hdr->avgG = (float)(sumG / pixels);
    hdr->avgB = (float)(sumB / pixels);
#else
    hdr->avgR = sumR / pixels;
    hdr->avgG = sumG / pixels;
    hdr->avgB = sumB / pixels;
#endif
    return buf;
}

// @va name=ConvertImageToBakeTexture v50=0x00446350 v51=0x0044fee0
extern "C" BakeTexture* __cdecl ConvertImageToBakeTexture(CImageFile* image, char* name, char* group) {
    unsigned char* rgba = 0;
    int field48 = 0;
    StripFileExtension(name, name);

    int i;
    for (i = 0; i < g_nBakeTextures; ++i) {
        if (!CompareStringsIgnoreCase(name, g_apBakeTextures[i]->aFullName)) {
            if (g_apBakeTextures[i]->nActive)
                return g_apBakeTextures[i];
            break;
        }
    }
    if (i == 2048) {
        PrintCompilerDiagnostic(3, "UploadImage: too many textures");
        return 0;
    }
    if (!g_apBakeTextures[i]) {
        g_apBakeTextures[i] = (BakeTexture*)AllocateCompilerMemory(sizeof(BakeTexture));
    }
    BakeTexture* tex = g_apBakeTextures[i];
    strcpy(tex->aEntryName, name);
    strcpy(tex->aArchiveName, group);
    tex->nActive = 1;
    tex->nIndexPlusOne = i + 1;

    BakeMipHeader hdr;
    hdr.width = image->width;
    hdr.height = image->height;
    strcpy(hdr.name, name);
    hdr.offset = 0;

    int outSize = 0;
    int pal[256];
    int nReserved1 = 0, nReserved2 = 0;
    (void)nReserved1; (void)nReserved2;

    if (image->format < 1 || image->format > 5)
        return 0;
    unsigned char* buf = ResizeBakeTextureBuffer(image, &hdr, &outSize);
    if (!buf)
        return 0;

    tex->aHeaderRgb[0] = (float)hdr.avgR * (1.0f / 255.0f);
    tex->aHeaderRgb[1] = (float)hdr.avgG * (1.0f / 255.0f);
    tex->aHeaderRgb[2] = (float)hdr.avgB * (1.0f / 255.0f);
    tex->nWidth = hdr.width;
    tex->nHeight = hdr.height;
    tex->nIndex = i;
    tex->nFormat = hdr.format;

    switch (hdr.format) {
    case 0: {
        memcpy(pal, buf + hdr.offset, 1024);
        rgba = (unsigned char*)AllocateCompilerMemory(hdr.width * hdr.height * 4);
        unsigned char* palBytes = (unsigned char*)pal;
        unsigned char* dst = rgba;
#ifdef SHINEMAP_V51
        for (int j = 0; j < hdr.width * hdr.height; ++j) {
            unsigned int idx = buf[hdr.offset + 1024 + j];
            dst[0] = palBytes[idx * 4 + 0];
            dst[1] = palBytes[idx * 4 + 1];
            dst[2] = palBytes[idx * 4 + 2];
            dst[3] = palBytes[idx * 4 + 3];
            dst += 4;
        }
#else
        for (unsigned int j = 0; j < (unsigned int)(hdr.width * hdr.height); ++j) {
            unsigned int idx = buf[hdr.offset + 1024 + j];
            dst[0] = palBytes[idx * 4 + 0];
            dst[1] = palBytes[idx * 4 + 1];
            dst[2] = palBytes[idx * 4 + 2];
            dst[3] = palBytes[idx * 4 + 3];
            dst += 4;
        }
#endif
        break;
    }
    case 2: {
        rgba = (unsigned char*)AllocateCompilerMemory(hdr.width * hdr.height * 4);
        unsigned char* dst = rgba;
        unsigned char* src = buf + hdr.offset;
#ifdef SHINEMAP_V51
        for (int j = 0; j < hdr.width * hdr.height; ++j) {
            dst[0] = src[0];
            dst[1] = src[1];
            dst[2] = src[2];
            dst[3] = 255;
            src += 3;
            dst += 4;
        }
#else
        for (unsigned int j = 0; j < (unsigned int)(hdr.width * hdr.height); ++j) {
            dst[0] = src[0];
            dst[1] = src[1];
            dst[2] = src[2];
            dst[3] = 255;
            src += 3;
            dst += 4;
        }
#endif
        break;
    }
    case 3: {
        field48 = 4;
        rgba = (unsigned char*)AllocateCompilerMemory(hdr.width * hdr.height * 4);
        unsigned char* dst = rgba;
        unsigned char* src = buf + hdr.offset;
#ifdef SHINEMAP_V51
        for (int j = 0; j < hdr.width * hdr.height; ++j) {
            dst[0] = src[0];
            dst[1] = src[1];
            dst[2] = src[2];
            dst[3] = src[3];
            src += 4;
            dst += 4;
        }
#else
        for (unsigned int j = 0; j < (unsigned int)(hdr.width * hdr.height); ++j) {
            dst[0] = src[0];
            dst[1] = src[1];
            dst[2] = src[2];
            dst[3] = src[3];
            src += 4;
            dst += 4;
        }
#endif
        break;
    }
    }

    tex->nField48 = field48;
    if (rgba)
        tex->pRgba = rgba;
    FreeCompilerMemory(buf);
    ++g_nBakeTextures;
    return tex;
}

// @va name=LoadBakeTexture v50=0x00445730 v51=0x0044f310
extern "C" BakeTexture* __cdecl LoadBakeTexture(char* name) {
    if (!name || !*name) {
        PrintCompilerWarning("LoadTexture: NULL name");
        return 0;
    }

#ifdef SHINEMAP_V51
    char cleanName[128];
#endif
    char entryName[128];
    char archiveName[128];
    char archivePath[128];
    unsigned char palette[1024];

#ifdef SHINEMAP_V51
    StripFileExtension(name, cleanName);
    strcpy(archivePath, cleanName);
    char* tok = strtok(archivePath, "/\\");
#else
    strcpy(archivePath, name);
    StripFileExtension(archivePath, archivePath);
    char* tok = strtok(archivePath, "/\\");
#endif
    archiveName[0] = 0;
    if (tok) {
        strcpy(entryName, tok);
        do {
            strcpy(entryName, tok);
            tok = strtok(0, "/\\");
            if (!tok) break;
            strcat(archiveName, entryName);
        } while (tok);
    }

    if (archiveName[0] == 0) {
        archivePath[0] = 0;
    } else {
        SetDefaultFileExtension(archiveName, ".stx");
        ResolveCompilerDataPath(archiveName, g_szTextureDir, archivePath);
        ConvertSlashesToBackslashes(archivePath, archivePath);
    }
    ConvertSlashesToBackslashes(entryName, entryName);

#ifdef SHINEMAP_V51
    const char* lookupName = cleanName;
#else
    const char* lookupName = name;
#endif

    int idx = 0;
    for (int i = 0; i < g_nBakeTextures; ++i) {
        if (!g_apBakeTextures[i]) break;
        if (!CompareStringsIgnoreCase(lookupName, g_apBakeTextures[i]->aFullName)) {
            idx = i;
            if (g_apBakeTextures[i]->nActive)
                return g_apBakeTextures[i];
            goto check_full;
        }
        idx = i + 1;
    }
check_full:
    if (idx == 2048) {
        AbortCompilerFormatted("LoadTexture: too many textures");
    }
    if (!g_apBakeTextures[idx]) {
        g_apBakeTextures[idx] = (BakeTexture*)AllocateCompilerMemory(sizeof(BakeTexture));
    }
    BakeTexture* tex = g_apBakeTextures[idx];
    strcpy(tex->aEntryName, lookupName);
    strcpy(tex->aFullName, lookupName);
    strcpy(tex->aArchiveName, archiveName);
    tex->nActive = 1;
    tex->nField48 = 0;
    tex->nIndex = idx;

#ifdef SHINEMAP_V51
    BakeTexture* diskTex;
    CResFile* res = 0;
    StxDiskHeader* hdr = 0;
    if (!archivePath[0]) {
        diskTex = LoadTextureImageFromDisk(cleanName);
    } else {
        res = new CResFile(archivePath);
        res->mfOpen(1);
        if (CResFile_GetErrorMessage()) {
            if (res) delete res;
            diskTex = LoadTextureImageFromDisk(cleanName);
        } else {
            hdr = (StxDiskHeader*)res->mfFileRead2(entryName, sizeof(StxDiskHeader));
            if (CResFile_GetErrorMessage()) {
                if (res) delete res;
                diskTex = LoadTextureImageFromDisk(cleanName);
                if (diskTex) return diskTex;
                goto copy_default;
            }
            goto load_stx;
        }
    }
    if (diskTex) return diskTex;
copy_default:
    *tex = *g_apBakeTextures[0];
    strcpy(tex->aEntryName, entryName);
    strcpy(tex->aFullName, lookupName);
    strcpy(tex->aArchiveName, archiveName);
    tex->nIndex = idx;
    if (g_nBakeTextures == idx)
        ++g_nBakeTextures;
    return tex;
load_stx:
#else
    if (!archivePath[0]) {
        BakeTexture* diskTex = LoadTextureImageFromDisk(name);
        if (diskTex) return diskTex;
        *tex = *g_apBakeTextures[0];
        strcpy(tex->aEntryName, entryName);
        strcpy(tex->aFullName, name);
        strcpy(tex->aArchiveName, archiveName);
        tex->nIndex = idx;
        if (g_nBakeTextures == idx)
            ++g_nBakeTextures;
        return tex;
    }

    CResFile* res = new CResFile(archivePath);
    res->mfOpen(1);
    if (CResFile_GetErrorMessage()) {
        if (res) delete res;
        BakeTexture* diskTex = LoadTextureImageFromDisk(name);
        if (diskTex) return diskTex;
        *tex = *g_apBakeTextures[0];
        strcpy(tex->aEntryName, entryName);
        strcpy(tex->aFullName, name);
        strcpy(tex->aArchiveName, archiveName);
        tex->nIndex = idx;
        if (g_nBakeTextures == idx)
            ++g_nBakeTextures;
        return tex;
    }

    StxDiskHeader* hdr = (StxDiskHeader*)res->mfFileRead2(entryName, sizeof(StxDiskHeader));
    if (CResFile_GetErrorMessage()) {
        if (res) delete res;
        BakeTexture* diskTex = LoadTextureImageFromDisk(name);
        if (diskTex) return diskTex;
        *tex = *g_apBakeTextures[0];
        strcpy(tex->aEntryName, entryName);
        strcpy(tex->aFullName, name);
        strcpy(tex->aArchiveName, archiveName);
        tex->nIndex = idx;
        if (g_nBakeTextures == idx)
            ++g_nBakeTextures;
        return tex;
    }
#endif

    tex->nIndexPlusOne = idx + 1;
    tex->aHeaderRgb[0] = LittleFloatIdentity((float)hdr->avgR * (1.0f / 255.0f));
    tex->aHeaderRgb[1] = LittleFloatIdentity((float)hdr->avgG * (1.0f / 255.0f));
    tex->aHeaderRgb[2] = LittleFloatIdentity((float)hdr->avgB * (1.0f / 255.0f));
    tex->nWidth = LittleLongIdentity(hdr->width);
    tex->nHeight = LittleLongIdentity(hdr->height);
    tex->nFormat = hdr->format;

    void* raw = 0;
    unsigned char* rgba = 0;
    if (hdr->format == 0) {
        if (!(hdr->flags & 1)) {
            res->mfFileRead("Palette", palette);
        }
        if (CResFile_GetErrorMessage()) {
            if (res) delete res;
            AbortCompiler("Can't find palette in pak '%s'\n", archivePath);
            return 0;
        }
        unsigned int readSize = hdr->width * hdr->height;
        if (hdr->flags & 1)
            readSize += 1024;
        raw = res->mfFileRead2(entryName, readSize);
        unsigned char* src = (unsigned char*)raw + hdr->offset - sizeof(StxDiskHeader);
        if (hdr->flags & 1) {
            unsigned int* srcPal = (unsigned int*)src;
            unsigned int* dstPal = (unsigned int*)palette;
            for (int i = 0; i < 256; ++i)
                dstPal[i] = srcPal[i];
            src += 1024;
        }
        rgba = (unsigned char*)AllocateCompilerMemory(hdr->width * hdr->height * 4);
        for (unsigned int i = 0; i < (unsigned int)(hdr->width * hdr->height); ++i) {
            unsigned int ci = src[i];
            rgba[i * 4 + 0] = palette[ci * 4 + 2];
            rgba[i * 4 + 1] = palette[ci * 4 + 1];
            rgba[i * 4 + 2] = palette[ci * 4 + 0];
            rgba[i * 4 + 3] = palette[ci * 4 + 3];
        }
    } else if (hdr->format == 2) {
        raw = res->mfFileRead2(entryName, hdr->width * hdr->height * 3);
        rgba = (unsigned char*)AllocateCompilerMemory(hdr->width * hdr->height * 4);
        unsigned char* src = (unsigned char*)raw + hdr->offset - sizeof(StxDiskHeader);
        for (unsigned int i = 0; i < (unsigned int)(hdr->width * hdr->height); ++i) {
            rgba[i * 4 + 0] = src[i * 3 + 2];
            rgba[i * 4 + 1] = src[i * 3 + 1];
            rgba[i * 4 + 2] = src[i * 3 + 0];
            rgba[i * 4 + 3] = 255;
        }
    } else if (hdr->format == 3) {
        raw = res->mfFileRead2(entryName, hdr->width * hdr->height * 4);
        rgba = (unsigned char*)AllocateCompilerMemory(hdr->width * hdr->height * 4);
        unsigned char* src = (unsigned char*)raw + hdr->offset - sizeof(StxDiskHeader);
        for (unsigned int i = 0; i < (unsigned int)(hdr->width * hdr->height); ++i) {
            rgba[i * 4 + 0] = src[i * 4 + 2];
            rgba[i * 4 + 1] = src[i * 4 + 1];
            rgba[i * 4 + 2] = src[i * 4 + 0];
            rgba[i * 4 + 3] = src[i * 4 + 3];
        }
    } else {
        goto done;
    }

    if (rgba) {
        tex->pRgba = rgba;
        rgba = 0;
    }
    if (raw)
        FreeCompilerMemory(raw);
    if (rgba)
        FreeCompilerMemory(rgba);

done:
    if (g_nBakeTextures == idx)
        ++g_nBakeTextures;
    if (res)
        delete res;
    FreeCompilerMemory(hdr);
    return tex;
}
