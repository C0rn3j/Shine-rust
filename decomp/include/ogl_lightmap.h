#ifndef SHINE_DECOMP_OGL_LIGHTMAP_H
#define SHINE_DECOMP_OGL_LIGHTMAP_H

#include "ogl_texture.h"
#include "ogl_array.h"

struct OGLSurfaceStyle {
    int index;
    float rgb[3];
    uchar samples[36];
};
struct OGLBspSurfaceLightmap {
    int visibility_stamp, alternate_stamp;
    OGLEffector* effector;
    struct Element {
        virtual void Reserved0();
        virtual void AppendToBatch();
        virtual void Reserved2();
        virtual void Reserved3();
        virtual void AccumulateLightMask(uint);
        virtual void QueueSurface(OGLBspSurfaceLightmap*);
        virtual void QueueSurfaceWithLights(OGLBspSurfaceLightmap*, uint);
        int type, flags, is_surface;
        uint light_mask;
    } *element;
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
struct OGLBspLightmapWorld {
    virtual void Slot00();
    virtual void Slot04();
    virtual void Slot08();
    virtual void Slot0c();
    virtual void Slot10();
    virtual void Slot14();
    virtual void Slot18();
    virtual void Slot1c();
    virtual void Slot20();
    virtual void Slot24();
    virtual void Slot28();
    virtual void Slot2c();
    virtual void Slot30();
    virtual void Slot34();
    virtual void Slot38();
    virtual void Slot3c();
    virtual void Slot40();
    virtual void Slot44();
    virtual void Slot48();
    virtual void Slot4c();
    virtual void Slot50();
    virtual void Slot54();
    virtual void Slot58();
    virtual void Slot5c();
    virtual void Slot60();
    virtual void Slot64();
    virtual void Slot68();
    virtual OGLBspLeaf* LeafForPoint(float*);
    virtual uchar* ClusterPvs(int);
    uchar before_leaves[0x154];
    int leaf_count;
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
};
typedef char CheckBspWorldPrefix[sizeof(OGLBspLightmapWorld) == 0x220 ? 1 : -1];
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
}

#endif
