#ifndef SHINE_DECOMP_OGL_LIGHTMAP_H
#define SHINE_DECOMP_OGL_LIGHTMAP_H

#include "ogl_texture.h"
#include "ogl_array.h"
#include "ogl_model.h"
#include "ogl_shader_eval.h"

struct OGLSurfaceStyle {
    int index;
    float rgb[3];
    uchar samples[36];
};
struct OGLBspSurfaceLightmap {
    int visibility_stamp, alternate_stamp;
    OGLEffector* effector;
    OGLClientEffect* element;
    int fog;
    uint flags;
    OGLTextureInfo* texture;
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
struct OGLBspModel : OGLModelBase {
    virtual void DecompressBspVisibilitySet(uchar*, uchar*);
    virtual OGLBspLeaf* FindBspLeafContainingPoint(float*);
    virtual uchar* GetBspClusterPvs(int);
    virtual uchar* GetBspClusterPhs(int);
    void SetBspNodeParents(struct OGLBspTraversalNode*, OGLBspTraversalNode*);
    void ResolveBspSurfaceMaterials();
    void AllocateBspFaceVertexAuxiliaryArrays();
    void PrepareBspSurfaceMaterials();
    uchar before_leaves[0x20];
    int visibility_cluster_count, leaf_count;
    OGLBspLeaf* leaves;
    uchar before_nodes[8];
    int node_count;
    OGLBspNode* nodes;
    uchar before_surfaces[0x18];
    int surface_count;
    OGLBspSurfaceLightmap* surfaces;
    uchar before_fog[0x48];
    int fog_volume_count;
    OGLTArray<OGLBspFogVolume> fog_volumes;
    uchar before_visibility[0x34];
    uchar* visibility;
    OGLBspVisibilityHeader* visibility_header;
};
typedef char CheckBspWorldPrefix[sizeof(OGLBspModel) == 0x224 ? 1 : -1];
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
