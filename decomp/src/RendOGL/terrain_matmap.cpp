#include "ogl_terrain.h"

struct CrtFile {
    char* _ptr;
    int _cnt;
    char* _base;
    int _flag;
    int _file;
    int _charbuf;
    int _bufsiz;
    char* _tmpfname;
};
#define CRT_FEOF(f) (((f)->_flag) & 0x10)

extern "C" {
extern char* g_szTerrain_resource_path;
extern char DAT_2021469c[];
void* __cdecl AllocateProcedurePixelsIfNonzero(uint);
void __cdecl CopyPathWithBackslashes(char*, const char*);
void __cdecl CopyPathBeforeExtensionLikeDot(char*, const char*);
void __cdecl AppendExtensionIfMissing(char*, const char*);
__declspec(dllimport) void* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fclose(void*);
__declspec(dllimport) uint __cdecl fread(void*, uint, uint, void*);
__declspec(dllimport) char* __cdecl fgets(char*, int, void*);
__declspec(dllimport) int __cdecl sscanf(const char*, const char*, ...);
void* __cdecl memset(void*, int, uint);
char* __cdecl strcpy(char*, const char*);
#pragma intrinsic(memset, strcpy)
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

int OGLTerrain::LoadTerrainMaterialIndexMap() {
    pSector_mask = (uchar*)AllocateProcedurePixelsIfNonzero(nWidth * nHeight);
    memset(pSector_mask, 0, nWidth * nHeight);

    char path[1024];
    g_pEngine_filesystem->ResolvePath(
        CheckedStr(material_map_name),
        g_szTerrain_resource_path, path);
    CopyPathWithBackslashes(path, path);

    CrtFile* fp = (CrtFile*)fopen(path, "rb");
    if (!fp) return 0;

    fread(pSector_mask, 1, nWidth * nHeight, fp);
    fclose(fp);

    CopyPathBeforeExtensionLikeDot(path, path);
    AppendExtensionIfMissing(path, ".txt");
    fp = (CrtFile*)fopen(path, "rb");
    if (!fp) return 1;
    {
        int count = 0;
        char line[1024];
        char mat_name[64];
        float val;
        while (!CRT_FEOF(fp) && count != 64) {
            fgets(line, 1024, fp);
            sscanf(line, "%s %f", mat_name, &val);
            if (!mat_name[0] || val == 0.0f) break;
            strcpy(aMaterial_names[count], mat_name);
            ++count;
        }
        nMax_mask_value = count;
        for (int i = 0; i < nWidth * nHeight; ++i) {
            if (pSector_mask[i] >= nMax_mask_value)
                pSector_mask[i] = 0;
        }
    }
    return 1;
}
