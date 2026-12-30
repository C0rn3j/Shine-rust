#ifndef SHINE_DECOMP_OGL_LIGHTMAP_H
#define SHINE_DECOMP_OGL_LIGHTMAP_H

#include "ogl_texture.h"
#include "ogl_array.h"
#include "ogl_model.h"
#include "ogl_shader_eval.h"

struct OGLSurfaceStyle {
    int index;
    float rgb[3];
    int destination[2], size[2];
    uchar* samples;
    int unknown_24;
    OGLTextureInfo* atlas;
    int atlas_x, atlas_y;
};
struct OGLBspTextureInfo {
    uint reserved;
    float vectors[2][4];
    uint flags;
    char* name;
    OGLEffector* effector;
};
struct OGLBspBrush {
    uint contents;
    int first_side;
    uchar side_count;
    int sound_environment;
};
struct OGLBspBrushSide {
    OGLPlane* plane;
    OGLBspTextureInfo* texture_info;
};
typedef char CheckBspTextureInfo[sizeof(OGLBspTextureInfo) == 48 ? 1 : -1];
typedef char CheckBspBrush[sizeof(OGLBspBrush) == 16 ? 1 : -1];
typedef char CheckBspBrushSide[sizeof(OGLBspBrushSide) == 8 ? 1 : -1];
struct OGLBspSurfaceLightmap {
    int visibility_stamp, alternate_stamp;
    OGLEffector* effector;
    OGLClientEffect* element;
    int fog;
    uint flags;
    OGLBspTextureInfo* texture;
    int lightmap_index, style_count;
    OGLSurfaceStyle* styles;
    OGLPlane* plane;
    void* client;
    OGLBspSurfaceLightmap* queued_next;
};
struct OGLBspFogVolume;
struct OGLBspNode;
struct OGLBspLeaf;
struct OGLBspVisibilityHeader {
    int cluster_count;
    struct Offsets { int pvs, phs; } offsets[1];
};
struct OGLBspSubmodel {
    float mins[3], maxs[3], origin[3], radius;
    int head_node, reserved, first_surface, surface_count;
};
struct OGLBspArea {
    int flood_number, flood_stamp;
};
struct OGLWorldLightGridSample {
    uchar ambient[3], direct[3], direction[2];
};
typedef char CheckLightGridPoint[sizeof(OGLWorldLightGridSample) == 8 ? 1 : -1];
typedef char CheckBspSubmodel[sizeof(OGLBspSubmodel) == 56 ? 1 : -1];
struct OGLBspModel : OGLModelBase {
    OGLBspModel();
    virtual ~OGLBspModel();
    virtual void LoadModel();
    virtual void DecompressBspVisibilitySet(uchar*, uchar*);
    virtual OGLBspLeaf* FindBspLeafContainingPoint(float*);
    virtual uchar* GetBspClusterPvs(int);
    virtual uchar* GetBspClusterPhs(int);
    void SetBspNodeParents(struct OGLBspTraversalNode*, OGLBspTraversalNode*);
    void ResolveBspSurfaceMaterials();
    void AllocateBspFaceVertexAuxiliaryArrays();
    void PrepareBspSurfaceMaterials();
    void LoadBspPlanes();
    void LoadBspBrushes();
    void LoadBspBrushSides();
    void LoadBspLeafFaces();
    void LoadBspVisibility();
    void LoadBspNodes();
    void LoadBspLeaves();
    void LoadBspSubmodels();
    void UploadBspStaticLightmaps();
    void LoadBspTextureInfo();
    void LoadAndConvertBspStaticLightmaps();
    void LoadBspLightStyles();
    void LoadBspFogVolumes();
    void LoadBspSurfaces();
    void LoadBspLightGrid();
    void LoadBspLeafBrushes();
    void LoadBspObjects();
    int submodel_count;
    OGLTArray<OGLBspSubmodel> submodels;
    int plane_count;
    OGLTArray<OGLPlane> planes;
    int visibility_cluster_count, leaf_count;
    OGLTArray<OGLBspLeaf> leaves;
    int node_count;
    OGLTArray<OGLBspNode> nodes;
    int texture_info_count;
    OGLTArray<OGLBspTextureInfo> texture_infos;
    int surface_count;
    OGLTArray<OGLBspSurfaceLightmap> surfaces;
    int leaf_face_count;
    OGLTArray<OGLBspSurfaceLightmap*> leaf_faces;
    int leaf_brush_count;
    OGLTArray<int> leaf_brushes;
    int brush_count;
    OGLTArray<OGLBspBrush> brushes;
    int brush_side_count;
    OGLTArray<OGLBspBrushSide> brush_sides;
    int fog_volume_count;
    OGLTArray<OGLBspFogVolume> fog_volumes;
    OGLTArray<OGLSurfaceStyle> light_styles;
    OGLTArray<uchar> light_style_data;
    int area_count;
    OGLTArray<OGLBspArea> areas;
    OGLTArray<int> area_connections;
    uchar* visibility;
    OGLBspVisibilityHeader* visibility_header;
    int static_lightmap_rgb_size, static_lightmap_count;
    uchar* static_lightmap_rgba;
    char* entity_text;
    float light_grid_step[3], light_grid_inv_step[3], light_grid_origin[3];
    int light_grid_bounds[3], light_grid_point_count;
    OGLTArray<OGLWorldLightGridSample> light_grid_points;
};
typedef char CheckBspWorld[sizeof(OGLBspModel) == 0x274 ? 1 : -1];
struct OGLSceneRenderEntry;
struct OGLDynamicLight;
struct OGLRenderFrameInput {
    int viewport_x, viewport_y, viewport_width, viewport_height, unknown_10;
    float fov_x, fov_y, origin[3], angles[3], forward[3], right[3], up[3];
    int leaf, area, cluster, contents, sound_environment;
    uchar* cluster_pvs;
    int frame_count;
    float frame_delta, scene_time;
    uint flags;
    uchar* area_mask;
    float (*lightstyle_colors)[4];
    int unknown_88, scene_entity_count;
    OGLSceneRenderEntry** scene_entities;
    int sprite_count;
    void** sprites;
    int light_count;
    OGLDynamicLight* lights;
    uchar unknown_a4[24];
    int result;
};
typedef char CheckLightmapStyle[sizeof(OGLSurfaceStyle) == 52 ? 1 : -1];
typedef char CheckLightmapSurface[sizeof(OGLBspSurfaceLightmap) == 52 ? 1 : -1];
typedef char CheckRenderFrame[sizeof(OGLRenderFrameInput) == 192 ? 1 : -1];

extern "C" {
extern OGLRenderFrameInput g_OGLRenderFrameInput;
extern int g_nLightmap_build_mode;
extern OGLBspSurfaceLightmap* g_aDirty_lightmap_surface_heads[512];
extern OGLTextureInfo* g_aLightmap_texture_records[512];
extern int g_nLightmap_texture_count;
int __cdecl IsBoundsOutsideViewFrustum(float*, float*);
int __cdecl ClassifySphereAgainstViewFrustum(float*, float);
int __cdecl ClassifyTransformedBoundsAgainstFrustum(float*);
}

static inline int FindFogVolume(float* bounds) {
    OGLBspModel* world = g_pBsp_world;
    int result = 0;
    if (world->fog_volumes.count < 1) return 0;
    OGLBspFogVolume* fog = world->fog_volumes.data + 1;
    for (int i = 1; i < world->fog_volume_count; ++i, ++fog) {
        for (int j = 0; j < 3; ++j)
            if (bounds[j] > fog->bounds_max[j] || bounds[j + 3] < fog->bounds_min[j]) break;
        if (j == 3) {
            result = i;
            break;
        }
    }
    return result;
}

#endif
