#include "ogl_bsp_load.h"

extern "C" {
int g_nBsp_texture_info_version;
OGLBspModel* g_pLoading_bsp_model;
OGLBspModel* g_pBsp_world;
}

inline void OGLBspModel::LoadBspLeafBrushes() {
    uint size = g_pModel_resource->LoadResourceEntryByName("SLeafBrushes");
    // The size test uses shorts even though the indices are 32-bit.
    if (size % sizeof(short))
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "CModelBsp::mfLoadLeafBrushes: funny data size in resource <%s>", name);
    int* src = (int*)g_pModel_resource->GetCachedResourceEntryBufferByName("SLeafBrushes");
    int count = size / sizeof(int);
    leaf_brush_count = count;
    AllocateBspArray(leaf_brushes, count + 1);
    for (int i = 0; i < count; ++i, ++src)
        leaf_brushes[i] = g_pfnLittle_long(*src);
}

inline void OGLBspModel::LoadBspObjects() {
    uint size = g_pModel_resource->LoadResourceEntryByName("SObjects");
    void* src = g_pModel_resource->GetCachedResourceEntryBufferByName("SObjects");
    if (!size) {
        entity_text = 0;
        return;
    }
    entity_text = (char*)g_ppMemory_allocator->allocate(size, "malloc");
    memcpy(entity_text, src, size);
}

void OGLBspModel::LoadModel() {
    try {
        struct Header { int magic, version; } header;
        if (g_pModel_resource->ReadResourceEntryByNameIntoBuffer("SHeader", &header) != sizeof(header)) {
            g_pEngine_import->methods->log(g_pEngine_import, 3, "<%s> is not a SLV file\n", name);
            return;
        }
        for (uint i = 0; i < sizeof(header) / sizeof(int); ++i)
            ((int*)&header)[i] = g_pfnLittle_long(((int*)&header)[i]);
        if (header.magic != 0x50534253) {
            g_pEngine_import->methods->log(g_pEngine_import, 3, "LoadBSPModel: <%s> is not a SLV file\n", name);
            return;
        }
        if (header.version == 50) g_nBsp_texture_info_version = 0;
        else if (header.version == 51) g_nBsp_texture_info_version = 1;
        else {
            g_pEngine_import->methods->log(g_pEngine_import, 3,
                "LoadBSPModel: <%s> has wrong version number (%i should be %i)\n", name, header.version, 50);
            return;
        }
        g_pLoading_bsp_model = this;
        g_pBsp_world = this;
        LoadBspTextureInfo();
        if (!g_nSpecial_non_gl_mode) {
            LoadAndConvertBspStaticLightmaps();
            LoadBspLightStyles();
        }
        LoadBspPlanes();
        LoadBspBrushSides();
        LoadBspBrushes();
        if (!g_nSpecial_non_gl_mode) LoadBspFogVolumes();
        LoadBspSurfaces();
        LoadBspLeafFaces();
        LoadBspSubmodels();
        LoadBspLeafBrushes();
        LoadBspLeaves();
        LoadBspNodes();
        LoadBspVisibility();
        if (!g_nSpecial_non_gl_mode) LoadBspLightGrid();
        LoadBspObjects();
        PrepareBspSurfaceMaterials();
        loaded = 1;
    } OGL_CATCH("CModelBsp::mfLoadModel")
}
