#include "ogl_bsp_load.h"

extern "C" {
OGLResourceFileHandle* g_pBsp_resource;
OGLBspTextureInfo g_sBsp_clip_texture;
}

void OGLBspModel::LoadBspPlanes() {
    struct DiskPlane { float normal[3], distance; int type; };
    uint size = g_pBsp_resource->LoadResourceEntryByName("SPlanes");
    if (size % sizeof(DiskPlane))
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "CModelBsp::mfLoadPlanes: funny data size in resource <%s>", name);
    DiskPlane* src = (DiskPlane*)g_pBsp_resource->GetCachedResourceEntryBufferByName("SPlanes");
    int count = size / sizeof(DiskPlane);
    plane_count = count;
    AllocateBspArray(planes, count + 12);
    for (int i = 0; i < count; ++i, ++src) {
        int bits = 0;
        for (int j = 0; j < 3; ++j) {
            planes[i].normal[j] = g_pfnLittle_float(src->normal[j]);
            if (planes[i].normal[j] < 0) bits |= 1 << j;
        }
        planes[i].distance = g_pfnLittle_float(src->distance);
        planes[i].axial_type = (uchar)g_pfnLittle_long(src->type);
        planes[i].sign_bits = (uchar)bits;
        planes[i].normal_table_index = (uchar)FindBestNormalTableIndex(planes[i].normal);
    }
}

void OGLBspModel::LoadBspLeafFaces() {
    uint size = g_pBsp_resource->LoadResourceEntryByName("SLeafFaces");
    if (size % sizeof(int))
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "CModelBsp::mfLoadLeafFaces: funny data size in resource <%s>", name);
    int* src = (int*)g_pBsp_resource->GetCachedResourceEntryBufferByName("SLeafFaces");
    int count = size / sizeof(int);
    leaf_face_count = count;
    AllocateBspArray(leaf_faces, count);
    for (int i = 0; i < count; ++i) {
        int index = g_pfnLittle_long(src[i]);
        if (index >= surfaces.Count())
            g_pEngine_import->methods->fatal(g_pEngine_import,
                "CModelBsp::mfLoadLeafFaces: bad surface number");
        leaf_faces[i] = &surfaces[index];
    }
}

void OGLBspModel::LoadBspVisibility() {
    uint size = g_pBsp_resource->LoadResourceEntryByName("SVisibility");
    if (!size) {
        visibility = 0;
        return;
    }
    void* src = g_pBsp_resource->GetCachedResourceEntryBufferByName("SVisibility");
    visibility = (uchar*)g_ppMemory_allocator->allocate(size, "malloc");
    memcpy(visibility, src, size);
    OGLBspVisibilityHeader* header = (OGLBspVisibilityHeader*)visibility;
    header->cluster_count = g_pfnLittle_long(header->cluster_count);
    for (int i = 0; i < header->cluster_count; ++i) {
        header->offsets[i].pvs = g_pfnLittle_long(header->offsets[i].pvs);
        header->offsets[i].phs = g_pfnLittle_long(header->offsets[i].phs);
    }
    visibility_header = header;
}

void OGLBspModel::LoadBspBrushes() {
    struct DiskBrush { int first_side, side_count, contents; };
    uint size = g_pBsp_resource->LoadResourceEntryByName("SBrushes");
    if (size % sizeof(DiskBrush))
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "CModelBsp::mfLoadBrushes: funny data size in resource <%s>", name);
    DiskBrush* src = (DiskBrush*)g_pBsp_resource->GetCachedResourceEntryBufferByName("SBrushes");
    int count = size / sizeof(DiskBrush);
    brush_count = count;
    AllocateBspArray(brushes, count + 1);
    for (int i = 0; i < count; ++i, ++src) {
        brushes[i].first_side = g_pfnLittle_long(src->first_side);
        brushes[i].side_count = (uchar)g_pfnLittle_long(src->side_count);
        brushes[i].contents = g_pfnLittle_long(src->contents);
    }
}

void OGLBspModel::LoadBspBrushSides() {
    struct DiskSide { int plane, texture; };
    g_sBsp_clip_texture.effector = 0;
    g_sBsp_clip_texture.name = "Clip";
    g_sBsp_clip_texture.flags = 0;
    uint size = g_pBsp_resource->LoadResourceEntryByName("SBrushSides");
    if (size % sizeof(DiskSide))
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "CModelBsp::mfLoadBrushSides: funny data size in resource <%s>", name);
    DiskSide* src = (DiskSide*)g_pBsp_resource->GetCachedResourceEntryBufferByName("SBrushSides");
    int count = size / sizeof(DiskSide);
    brush_side_count = count;
    AllocateBspArray(brush_sides, count + 6);
    for (int i = 0; i < count; ++i, ++src) {
        brush_sides[i].plane = &planes[g_pfnLittle_long(src->plane)];
        int index = g_pfnLittle_long(src->texture);
        if (index >= texture_infos.Count())
            g_pEngine_import->methods->fatal(g_pEngine_import,
                "CModelBsp::mfLoadBrushSides: Bad brushside texinfo");
        if (index < 0) brush_sides[i].texture_info = &g_sBsp_clip_texture;
        else brush_sides[i].texture_info = &texture_infos[index];
    }
}
