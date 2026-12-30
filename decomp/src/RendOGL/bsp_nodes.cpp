#include "ogl_bsp_load.h"

extern "C" {
double __cdecl fabs(double);
double __cdecl sqrt(double);
#pragma intrinsic(fabs, sqrt)
}

void OGLBspModel::LoadBspLeaves() {
    struct DiskLeaf {
        int cluster, area, mins[3], maxs[3], first_face, face_count;
        short first_brush, brush_count;
        int contents;
    };
    uint size = g_pModel_resource->LoadResourceEntryByName("SLeafs");
    if (size % sizeof(DiskLeaf))
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "CModelBsp::mfLoadLeafs: funny data size in resource <%s>", name);
    DiskLeaf* src = (DiskLeaf*)g_pModel_resource->GetCachedResourceEntryBufferByName("SLeafs");
    int count = size / sizeof(DiskLeaf);
    visibility_cluster_count = 0;
    area_count = 0;
    leaf_count = count;
    AllocateBspArray(leaves, count + 7);
    for (int i = 0; i < count; ++i, ++src) {
        for (int j = 0; j < 3; ++j) {
            leaves[i].mins[j] = (float)g_pfnLittle_long(src->mins[j]);
            leaves[i].maxs[j] = (float)g_pfnLittle_long(src->maxs[j]);
        }
        leaves[i].cluster = g_pfnLittle_long(src->cluster);
        leaves[i].area = g_pfnLittle_long(src->area);
        leaves[i].contents = g_pfnLittle_long(src->contents);
        leaves[i].surfaces = &leaf_faces[g_pfnLittle_long(src->first_face)];
        leaves[i].surface_count = g_pfnLittle_long(src->face_count);
        leaves[i].first_brush = g_pfnLittle_short(src->first_brush);
        leaves[i].brush_count = g_pfnLittle_short(src->brush_count);
        if (visibility_cluster_count <= leaves[i].cluster)
            visibility_cluster_count = leaves[i].cluster + 1;
        if (area_count <= leaves[i].area)
            area_count = leaves[i].area + 1;
    }
    AllocateBspArray(areas, area_count);
    AllocateBspArray(area_connections, area_count * area_count);
}

void OGLBspModel::SetBspNodeParents(OGLBspTraversalNode* node, OGLBspTraversalNode* parent) {
    while (1) {
        node->parent = parent;
        if (node->contents != -1) return;
        SetBspNodeParents(node->front, node);
        parent = node;
        node = node->back;
    }
}

void OGLBspModel::LoadBspNodes() {
    struct DiskNode { int plane, children[2], mins[3], maxs[3]; };
    uint size = g_pModel_resource->LoadResourceEntryByName("SNodes");
    if (size % sizeof(DiskNode))
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "CModelBsp::mfLoadNodes: funny data size in resource <%s>", name);
    DiskNode* src = (DiskNode*)g_pModel_resource->GetCachedResourceEntryBufferByName("SNodes");
    int count = size / sizeof(DiskNode);
    node_count = count;
    AllocateBspArray(nodes, count + 6);
    for (int i = 0; i < count; ++i, ++src) {
        for (int j = 0; j < 3; ++j) {
            nodes[i].mins[j] = (float)g_pfnLittle_long(src->mins[j]);
            nodes[i].maxs[j] = (float)g_pfnLittle_long(src->maxs[j]);
        }
        nodes[i].plane = &planes[g_pfnLittle_long(src->plane)];
        nodes[i].contents = -1;
        for (j = 0; j < 2; ++j) {
            int child = g_pfnLittle_long(src->children[j]);
            nodes[i].child_indices[j] = child;
            if (child >= 0) nodes[i].children[j] = &nodes[child];
            else nodes[i].children[j] = &leaves[-1 - child];
        }
    }
    SetBspNodeParents(nodes.data, 0);
}

static inline float RadiusFromBounds(float* mins, float* maxs) {
    float x = fabs(mins[0]) > fabs(maxs[0]) ? mins[0] : maxs[0];
    float y = fabs(mins[1]) > fabs(maxs[1]) ? mins[1] : maxs[1];
    float z = fabs(mins[2]) > fabs(maxs[2]) ? mins[2] : maxs[2];
    return (float)sqrt(z*z + y*y + x*x);
}

void OGLBspModel::LoadBspSubmodels() {
    struct DiskSubmodel {
        float mins[3], maxs[3], origin[3];
        int head_node, first_surface, surface_count, first_brush, brush_count;
    };
    uint size = g_pModel_resource->LoadResourceEntryByName("SModels");
    if (size % sizeof(DiskSubmodel))
        g_pEngine_import->methods->fatal(g_pEngine_import,
            "CModelBsp::mfLoadBModels: funny data size in resource <%s>", name);
    DiskSubmodel* src = (DiskSubmodel*)g_pModel_resource->GetCachedResourceEntryBufferByName("SModels");
    int count = size / sizeof(DiskSubmodel);
    submodel_count = count;
    AllocateBspArray(submodels, count);
    for (int i = 0; i < count; ++i, ++src) {
        for (int j = 0; j < 3; ++j) {
            submodels[i].mins[j] = g_pfnLittle_float(src->mins[j]) - 1;
            submodels[i].maxs[j] = g_pfnLittle_float(src->maxs[j]) + 1;
            submodels[i].origin[j] = g_pfnLittle_float(src->origin[j]);
        }
        submodels[i].radius = RadiusFromBounds(submodels[i].mins, submodels[i].maxs);
        submodels[i].head_node = g_pfnLittle_long(src->head_node);
        submodels[i].first_surface = g_pfnLittle_long(src->first_surface);
        submodels[i].surface_count = g_pfnLittle_long(src->surface_count);
    }
}
