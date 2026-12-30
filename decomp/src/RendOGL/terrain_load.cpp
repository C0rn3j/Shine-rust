#include "ogl_terrain.h"

extern "C" {
extern char* g_szAlt_textures_resource_path;
extern char* g_szTerrain_resource_path;
extern OGLRenderer* g_pRenderer;
extern char DAT_2021469c[];
void* __cdecl AllocateProcedurePixelsIfNonzero(uint);
void __cdecl FreeProcedurePixelsIfNonNull(void*);
void __cdecl CopyPathWithBackslashes(char*, const char*);
__declspec(dllimport) void* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fclose(void*);
__declspec(dllimport) uint __cdecl fread(void*, uint, uint, void*);
void* __cdecl memset(void*, int, uint);
#pragma intrinsic(memset)
}

static inline int CheckedLength(const OGLByteArray& str) {
    if (str.count < 0)
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "ArrayNum>=0", "..\\..\\Shared/TCommon.h", 595);
    if (str.capacity < str.count)
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "ArrayMax>=ArrayNum", "..\\..\\Shared/TCommon.h", 596);
    return str.count;
}

static inline const char* CheckedStr(const OGLByteArray& str) {
    return CheckedLength(str) ? (const char*)&str(0) : DAT_2021469c;
}

int OGLTerrain::LoadTerrainHeightField() {
    char path[1024];
    float* tmp = (float*)AllocateProcedurePixelsIfNonzero(nWidth * nHeight * 4);
    pHeight_map = (float*)AllocateProcedurePixelsIfNonzero(nHeightmap_stride * nHeight_plus_1 * 4);
    g_pEngine_filesystem->ResolvePath(
        CheckedStr(heightmap_name),
        g_szTerrain_resource_path, path);
    CopyPathWithBackslashes(path, path);
    void* fp = fopen(path, "rb");
    if (!fp) {
        FreeProcedurePixelsIfNonNull(tmp);
        FreeProcedurePixelsIfNonNull(pHeight_map);
        pHeight_map = 0;
        return 0;
    }
    int w, h;
    fread(&w, 4, 1, fp);
    fread(&h, 4, 1, fp);
    if (w != nWidth || h != nHeight) {
        fclose(fp);
        FreeProcedurePixelsIfNonNull(tmp);
        return 0;
    }
    fread(tmp, 4, nWidth * nHeight, fp);
    fclose(fp);
    memset(pHeight_map, 0, nHeightmap_stride * nHeight_plus_1 * 4);
    float* src = tmp;
    for (int y = 0; y < nHeight; ++y) {
        for (int x = 0; x < nWidth; ++x) {
            pHeight_map[y * nHeightmap_stride + x] = *src++ * flHeight_scale;
        }
    }
    FreeProcedurePixelsIfNonNull(tmp);
    return 1;
}

void OGLTerrain::LoadTerrainAuxiliaryTextures() {
    try {
        if (!CheckedLength(detail_texture_name)) {
            pDetail_texture = 0;
        } else {
            char* saved = g_szAlt_textures_resource_path;
            g_szAlt_textures_resource_path = g_szTerrain_resource_path;
            pDetail_texture = g_pRenderer->LoadTextureArchiveOrImageVirtual(
                (char*)CheckedStr(detail_texture_name), 0, 0, 0);
            g_szAlt_textures_resource_path = saved;
            if (pDetail_texture->flags & 0x4000)
                pDetail_texture = 0;
        }
        char* saved = g_szAlt_textures_resource_path;
        g_szAlt_textures_resource_path = g_szTerrain_resource_path;
        pDetail_or_alpha_texture = g_pRenderer->LoadTextureArchiveOrImageVirtual(
            (char*)CheckedStr(auxiliary_texture_name), 0x300, 0, 0);
        g_szAlt_textures_resource_path = saved;
    } OGL_CATCH("CRETerrain::mfLoadTextures")
}
