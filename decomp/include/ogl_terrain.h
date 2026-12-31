#ifndef SHINE_DECOMP_OGL_TERRAIN_H
#define SHINE_DECOMP_OGL_TERRAIN_H

#include "ogl_surface_elements.h"
#include "ogl_texture.h"

struct OGLTerrainCollisionFace {
    int plane_index;
    int edge_count;
    int edge_plane_indices[4];
};
typedef char CheckTerrainCollisionFace[sizeof(OGLTerrainCollisionFace) == 24 ? 1 : -1];

struct OGLTerrainCollisionMesh {
    float bounds_min[3];
    float bounds_max[3];
    OGLTArray<OGLTerrainCollisionPlane> planes;
    OGLTArray<OGLTerrainCollisionFace> faces;

    ~OGLTerrainCollisionMesh() {
        planes.Free();
        faces.Free();
    }
};
typedef char CheckTerrainCollisionMesh[sizeof(OGLTerrainCollisionMesh) == 48 ? 1 : -1];

struct OGLTerrainSectorSampleAux {
    uchar data[16];
};
typedef char CheckTerrainSectorSampleAux[sizeof(OGLTerrainSectorSampleAux) == 16 ? 1 : -1];

struct OGLTerrain;
struct OGLTraceResult;

struct OGLTerrainTraceWork {
    float mins[3];
    float maxs[3];
    float pad_18[2];
    float offsets[8][3];
};

struct OGLTerrainSpatialNode {
    float bounds_min[3];
    float bounds_max[3];
    int split_axis;
    float split_distance;
    OGLTerrainSpatialNode* child[2];
    void* sector_list_next;
    void* sector_list_prev;
};
typedef char CheckTerrainSpatialNode[sizeof(OGLTerrainSpatialNode) == 48 ? 1 : -1];

struct OGLTerrainSector {
    OGLTerrain* terrain;                         // +0x00
    OGLTerrainCollisionMesh* collision;          // +0x04
    float bounds_min[3];                         // +0x08
    float bounds_max[3];                         // +0x14
    float center[3];                             // +0x20
    void* spatial_next;                          // +0x2c
    void* spatial_prev;                          // +0x30
    OGLTArray<OGLTerrainSectorSampleAux> samples_aux; // +0x34
    float flBounding_sphere_radius;              // +0x40
    float* heights_33x33;                        // +0x44
    float distance;                              // +0x48
    float lod_error[4];                          // +0x4c
    int texture_tile;                            // +0x5c
    int grid_row;                                // +0x60
    int grid_column;                             // +0x64
    uint display_list[2];                        // +0x68
    uint frame_stamp;                            // +0x70
    uchar visibility_stamp;                      // +0x74
    uchar lod;                                   // +0x75
    uchar previous_lod;                          // +0x76
    uchar pad_77;                                // +0x77

    ~OGLTerrainSector();
    void DeleteTerrainSectorDisplayLists();
    void LinkTerrainSectorToSpatialNode();
    void BuildTerrainSectorTextureTile();
    void PropagateTerrainNeighborLod(uchar neighbor_lod);
    void InitializeTerrainSectorFromHeightMap(int x, int y, OGLTerrain* terrain);
    int ClipTraceIntervalAgainstPlane(float* plane, float* start, float* end,
                                      float* enter_fraction, float* exit_fraction, int* enter_updated);
    int TraceTerrainSectorPlanesCached(OGLTerrainTraceWork* tw, float* start, float* end, OGLTraceResult* trace);
    int TraceTerrainSectorCollision(OGLTerrainTraceWork* tw, float* start, float* end, OGLTraceResult* trace, int use_cache);
};
typedef char CheckTerrainSectorSize[sizeof(OGLTerrainSector) == 120 ? 1 : -1];

struct OGLTerrain : OGLClientEffect {
    uint pad_18[2];                              // +0x18 (base OGLRenderElementBase is 0x18, OGLClientEffect is 0x18?)
    OGLTArray<OGLTerrainSector*> visible_sectors;// +0x20
    float* pHeight_map;                          // +0x2c
    OGLTextureInfo* pDetail_texture;             // +0x30
    OGLTextureInfo* pDetail_or_alpha_texture;    // +0x34
    uchar* pSector_mask;                         // +0x38
    int nMax_mask_value;                         // +0x3c
    char aMaterial_names[64][64];                // +0x40
    int nSector_columns;                         // +0x1040
    OGLTArray<OGLTerrainSector*> sectors;        // +0x1044
    OGLTArray<OGLTerrainSpatialNode*> spatial_nodes; // +0x1050
    int nAligned_width;                          // +0x105c
    float flHalf_width;                          // +0x1060
    float flHalf_width_minus_32;                 // +0x1064
    float flInv_half_width_minus_32;             // +0x1068
    float flTex_scale_8;                         // +0x106c
    int unknown_1070[2];                         // +0x1070
    int nWidth;                                  // +0x1078
    int nHeight;                                 // +0x107c
    int nHeightmap_stride;                       // +0x1080
    int nHeight_plus_1;                          // +0x1084
    int unknown_1088[4];                         // +0x1088
    float aBounds_min[3];                        // +0x1098
    float aBounds_max[3];                        // +0x10a4
    float flHeight_scale;                        // +0x10b0
    float flLod_bias;                            // +0x10b4
    float flView_distance;                       // +0x10b8
    float flFog_distance;                        // +0x10bc
    float flView_distance_minus_64;              // +0x10c0
    int nCenter_x;                               // +0x10c4
    int nCenter_y;                               // +0x10c8
    int unknown_10cc[2];                         // +0x10cc
    int nVisibility_empty_flags_10d4;            // +0x10d4
    float flDetail_scale;                        // +0x10d8
    float flDetail_texcoord_scale;               // +0x10dc
    float flScale_x;                             // +0x10e0
    float flScale_y;                             // +0x10e4
    float* pSmoothed_heightmap;                  // +0x10e8
    float flHeight_alpha_scale;                  // +0x10ec
    OGLMapName heightmap_name;                   // +0x10f0
    OGLMapName material_map_name;                // +0x10fc
    OGLMapName detail_texture_name;              // +0x1108
    OGLMapName auxiliary_texture_name;           // +0x1114
    OGLMapName surface_texture_name;             // +0x1120
    int nSector_tile_size;                       // +0x112c

    OGLTerrain();
    virtual ~OGLTerrain();
    virtual void Slot04();                       // RenderVisibleTerrain (0x20026c70)
    virtual int Slot08(uint, uint);              // CullAndQueueTerrainElement (0x20023f60)
    virtual void InvokeSlot8WithZeroFlag(void*); // 0x20023f50
    virtual void QueueSurface(OGLBspSurfaceLightmap*); // SharedNoOpPop4
    virtual void InvokeSlot8WithOffset2cAnd8(void*);   // 0x20023f30
    virtual void QueueSurfaceWithLights(OGLBspSurfaceLightmap*, uint);
    virtual void* AllocateRenderObjectWithEffector(OGLEffector*, OGLBspSurfaceLightmap*, void*);
    virtual OGLClientEffect* CloneRenderElementBase();
    virtual void WriteDefaultFiveWords(uint*);
    virtual void ZeroThreeWords(uint*);
    virtual int ReturnZeroPop20(uint, uint, uint, uint, uint);
    virtual int ReturnOnePop12(uint, uint, uint);
    virtual void DrawWithLayer(void*, OGLEffectorLayer*);
    virtual void RebuildAllTerrainSectorTextures();
    virtual int ParseTerrainParameters(void*, int);
    virtual void TraceLineAgainstTerrain(void*, float*, float*, void*, int);
    virtual int TestAgainstTerrainSectors(void*, float*, void**, float*);
    virtual int LoadAndBuildTerrain();

    int LoadTerrainHeightField();
    int LoadTerrainMaterialIndexMap();
    int LoadAndSmoothTerrainMaps();
    void LoadTerrainAuxiliaryTextures();
    int BuildTerrainSectors();
    int BuildTerrainSpatialNodesRecursive(int depth, float* mins, float* maxs);
    void BuildTerrainSpatialTree();
    void TraverseTerrainSpatialTreeVisible(OGLTerrainSpatialNode* node, uint mask);
    void AdjustVisibleTerrainNeighborLods();
    void CollectVisibleTerrainNodeSectors(OGLTerrainSpatialNode* node);
    void RenderVisibleTerrainChunks();
};
typedef char CheckTerrainSize[sizeof(OGLTerrain) == 4400 ? 1 : -1];

#endif
