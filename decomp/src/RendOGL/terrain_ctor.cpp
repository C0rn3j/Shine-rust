#include "ogl_types.h"
#include "ogl_texture.h"

struct OGLTerrainClientBase {
    virtual ~OGLTerrainClientBase() {}
    int kind, active, is_surface;
    uint light_mask;
    int light_frame;
    OGLTerrainClientBase() {
        is_surface = 0;
        active = 2;
    }
};

struct OGLTerrain : OGLTerrainClientBase {
    uint pad_18[2];
    OGLTArray<void*> visible_sectors;
    float* pHeight_map;
    void* pDetail_texture;
    void* pDetail_or_alpha_texture;
    uchar* pSector_mask;
    int nMax_mask_value;
    char aMaterial_names[64][64];
    int nSector_columns;
    OGLTArray<void*> sectors;
    OGLTArray<void*> spatial_nodes;
    int nAligned_width;
    float flHalf_width;
    float flHalf_width_minus_32;
    float flInv_half_width_minus_32;
    float flTex_scale_8;
    int unknown_1070[2];
    int nWidth;
    int nHeight;
    int nHeightmap_stride;
    int nHeight_plus_1;
    int unknown_1088[4];
    float aBounds_min[3];
    float aBounds_max[3];
    float flHeight_scale;
    float flLod_bias;
    float flView_distance;
    float flFog_distance;
    float flView_distance_minus_64;
    float flCenter_x;
    int nCenter_y;
    int unknown_10cc[2];
    int nVisibility_empty_flags_10d4;
    float flDetail_scale;
    float flDetail_texcoord_scale;
    float flScale_x;
    float flScale_y;
    float* pSmoothed_heightmap;
    float flHeight_alpha_scale;
    OGLMapName heightmap_name;
    OGLMapName material_map_name;
    OGLMapName detail_texture_name;
    OGLMapName auxiliary_texture_name;
    OGLMapName surface_texture_name;
    int nSector_tile_size;

    OGLTerrain();
};
typedef char CheckTerrainCtorSize[sizeof(OGLTerrain) == 4400 ? 1 : -1];

inline OGLMapName::OGLMapName() {}

// 0x20023d60: OGLTerrain::OGLTerrain
OGLTerrain::OGLTerrain() {
    kind = 16;
    active |= 5;
    flHeight_scale = 0.6666667f;
    flLod_bias = 0.0055555557f;
    flView_distance = 512.0f;
    flFog_distance = 256.0f;
    flDetail_scale = 46.66f;
    flDetail_texcoord_scale = 0.25f;
    flScale_y = 1.0f;
    flScale_x = 1.0f;
}
