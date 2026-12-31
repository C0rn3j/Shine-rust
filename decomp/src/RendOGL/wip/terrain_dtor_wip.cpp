#include "ogl_types.h"
#include "ogl_texture.h"

extern "C" void __cdecl FreeProcedurePixelsIfNonNull(void*);

struct OGLTerrainSectorDtor {
    ~OGLTerrainSectorDtor();
};

struct OGLTerrainClientBase {
    virtual ~OGLTerrainClientBase() {}
    int kind, active, is_surface;
    uint light_mask;
    int light_frame;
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
    OGLTArray<OGLTerrainSectorDtor*> sectors;
    OGLTArray<void*> spatial_nodes;
    uchar pad_105c[0x8c];
    float* pSmoothed_heightmap;
    float flHeight_alpha_scale;
    OGLMapName heightmap_name;
    OGLMapName material_map_name;
    OGLMapName detail_texture_name;
    OGLMapName auxiliary_texture_name;
    OGLMapName surface_texture_name;
    int nSector_tile_size;

    virtual ~OGLTerrain();
};
typedef char CheckTerrainDtorSize[sizeof(OGLTerrain) == 4400 ? 1 : -1];

// 0x20023ae0: OGLTerrain::~OGLTerrain
OGLTerrain::~OGLTerrain() {
    if (pHeight_map) {
        FreeProcedurePixelsIfNonNull(pHeight_map);
        pHeight_map = 0;
    }
    if (pSector_mask) {
        FreeProcedurePixelsIfNonNull(pSector_mask);
        pSector_mask = 0;
    }
    if (pSmoothed_heightmap) {
        FreeProcedurePixelsIfNonNull(pSmoothed_heightmap);
        pSmoothed_heightmap = 0;
    }
    visible_sectors.Free();
    for (int i = 0; i < sectors.count; ++i) {
        if (sectors[i]) delete sectors[i];
    }
    sectors.Free();
    spatial_nodes.Free();
}
