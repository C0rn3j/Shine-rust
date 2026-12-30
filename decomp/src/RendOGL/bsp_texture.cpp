#include "ogl_bsp_load.h"

extern "C" {
char* __cdecl strcpy(char*, const char*);
uint __cdecl strlen(const char*);
#pragma intrinsic(strcpy, strlen)
}

struct DiskTextureFields {
    float vectors[2][4];
    int flags, unknown;
};
struct DiskTexture50 : DiskTextureFields { char name[36]; };
struct DiskTexture51 : DiskTextureFields { char name[64]; };
typedef char CheckTexture50[sizeof(DiskTexture50) == 76 ? 1 : -1];
typedef char CheckTexture51[sizeof(DiskTexture51) == 104 ? 1 : -1];

void OGLBspModel::LoadBspTextureInfo() {
    int converted = 0;
    DiskTexture51* records;
    int count;
    uint size = g_pModel_resource->LoadResourceEntryByName("STexInfo");
    if (!g_nBsp_texture_info_version) {
        if (size % sizeof(DiskTexture50))
            g_pEngine_import->methods->fatal(g_pEngine_import,
                "CModelBsp::mfLoadTexinfo: funny data size in resource <%s>", name);
        count = size / sizeof(DiskTexture50);
        converted = 1;
        DiskTexture50* old = (DiskTexture50*)g_pModel_resource->GetCachedResourceEntryBufferByName("STexInfo");
        records = new DiskTexture51[count];
        for (int i = 0; i < count; ++i) {
            records[i].vectors[0][0] = old[i].vectors[0][0];
            records[i].vectors[0][1] = old[i].vectors[0][1];
            records[i].vectors[0][2] = old[i].vectors[0][2];
            records[i].vectors[0][3] = old[i].vectors[0][3];
            records[i].vectors[1][0] = old[i].vectors[1][0];
            records[i].vectors[1][1] = old[i].vectors[1][1];
            records[i].vectors[1][2] = old[i].vectors[1][2];
            records[i].vectors[1][3] = old[i].vectors[1][3];
            records[i].flags = old[i].flags;
            records[i].unknown = old[i].unknown;
            strcpy(records[i].name, old[i].name);
        }
    } else {
        records = (DiskTexture51*)g_pModel_resource->GetCachedResourceEntryBufferByName("STexInfo");
        count = size / sizeof(DiskTexture51);
    }
    texture_info_count = count;
    AllocateBspArray(texture_infos, count);
    OGLBspTextureInfo* dst = texture_infos.data;
    for (int i = 0; i < count; ++i, ++dst) {
        for (int j = 0; j < 8; ++j)
            ((float*)dst->vectors)[j] = g_pfnLittle_float(((float*)records[i].vectors)[j]);
        dst->flags = g_pfnLittle_long(records[i].flags);
        dst->name = new char[strlen(records[i].name) + 1];
        strcpy(dst->name, records[i].name);
    }
    if (converted) delete[] records;
}
