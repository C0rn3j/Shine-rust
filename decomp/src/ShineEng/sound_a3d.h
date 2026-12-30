#ifndef SHINE_ENGINE_SOUND_A3D_H
#define SHINE_ENGINE_SOUND_A3D_H

#include "sound_mixer.h"

struct IA3d4;
struct IA3dListener;
struct IA3dGeom;
struct IA3dMaterial;
struct IA3dList;
struct CA3DSoundChannel;
struct EngineSlvBspCollisionFields;
struct ShineBspNode;
struct EngineCollisionLeafKeyFields;
struct BspSurfaceRef;
struct A3DVertex;
struct NetworkCvar;

extern "C" {
extern NetworkCvar g_cvar_a3d_Distance;  // 0x101963c0
extern NetworkCvar g_cvar_a3d_Geometry;  // 0x101963e8
}

struct CA3DGeomCacheEntry {
    IA3dList* list;
    EngineCollisionLeafKeyFields* leaf;
    unsigned lastUsed;
};

struct CA3DGeomHashBucket {
    int count;
    CA3DGeomCacheEntry entries[50];
};

// Vtable 0x1015c778. The constructor at 0x10138a60 is also used by CSound.
struct CA3DSoundBackend : CSoundBackend {
    CA3DSoundChannel* channels;
    IA3d4* a3d;
    IA3dListener* listener;
    IA3dGeom* geometry;
    IA3dMaterial* material;
    float inverseDistanceFactor;
    EngineCollisionLeafKeyFields* leaves[1000];
    int leafCount;
    EngineCollisionLeafKeyFields* listenerLeaf;
    int submitted;
    CA3DGeomHashBucket buckets[20];
    int listCount;
    IA3dList* lists[1000];
    EngineSlvBspCollisionFields* cachedWorld;
    unsigned generation;
    float position[3], previousPosition[3];
    int listenerContents, previousContents, geometryDirty;
    float unitScale, movementThreshold, bloat;
    int maxPolys;
    float polySizeSq, polyKeepSq, polyReflectSizeSq, occlusionFactor, occlusionEq;
    int useOcclusions, useReflections;

    CA3DSoundBackend();                          // 0x10138a60
    virtual ~CA3DSoundBackend();                 // 0x10138ba0; deleting destructor 0x10138b80
    virtual int InitializeWaveOutMapperAudioDevice(); // 0x10138d50
    virtual int SoftwareSoundMixerPlay(int, int, int, unsigned, const float*, float, float, unsigned, int); // 0x10139e00
    virtual int ClearSoundChannelsByEntityAndChannel(int, int, int, unsigned); // 0x10139d10
    virtual void SoftwareSoundMixerUpdate();      // 0x10139850
    virtual void SoftwareSoundMixerSetListener(const float*, const float*, const float*); // 0x10139810

    int SetA3DInterfacePointer(IA3d4*);          // 0x1013a330
    void UpdateA3DBspGeometryCache();            // 0x1013a350
    int CheckA3DListenerMovedSignificantly();    // 0x1013a470
    void CollectA3DBspLeafNodes(ShineBspNode*);  // 0x1013a4e0
    void RebuildA3DBspLeafList();                // 0x1013a550
    IA3dList* RenderA3DGeometryLeaf(EngineCollisionLeafKeyFields*); // 0x1013a640
    int SubmitA3DBspLeafTriangles(BspSurfaceRef*, IA3dList**); // 0x1013a710
    int CheckA3DPortalDistanceThreshold(float, A3DVertex*, A3DVertex*, A3DVertex*); // 0x1013a890
    float ComputeTriangleAreaTwice(A3DVertex*, A3DVertex*, A3DVertex*); // 0x1013a8b0
    int CheckA3DGeometryDistanceThreshold(float, A3DVertex*, A3DVertex*, A3DVertex*); // 0x1013a940
    int IsTriangleDegenerateSmall(A3DVertex*, A3DVertex*, A3DVertex*); // 0x1013a960
    int SubmitA3DGeometryTriangle(A3DVertex*, A3DVertex*, A3DVertex*, unsigned, BspSurfaceRef*); // 0x1013aa10
    int BeginA3DGeometryList(IA3dList**);        // 0x1013aa90
    void EndAndFlushA3DGeometryList(IA3dList*);  // 0x1013ab00
    void SortA3DBspLeavesByDistance();           // 0x1013ab20
    int FindA3DGeometryListCacheEntry(EngineCollisionLeafKeyFields*, IA3dList**); // 0x1013ac30
    int InsertA3DGeometryListCacheEntry(EngineCollisionLeafKeyFields*, IA3dList*); // 0x1013aca0
    int RemoveA3DCachedSoundEntry(EngineCollisionLeafKeyFields*); // 0x1013ad20
    int PruneExpiredA3DGeometryCache();          // 0x1013ad80
    void ClearSoundSystemChannelArray();         // 0x1013ae40
    void ClearA3DGeometryCache();                // 0x1013ae60
    int HashSoundChannelHandle(EngineCollisionLeafKeyFields*); // 0x1013aeb0
    int FindEntryInSoundHashBucket(CA3DGeomHashBucket*, EngineCollisionLeafKeyFields*,
        CA3DGeomCacheEntry**);                   // 0x1013aed0
    int AllocateSlotInA3DHashBucket(CA3DGeomHashBucket*, CA3DGeomCacheEntry**); // 0x1013af10
    int ReleaseSoundEntryComObject(CA3DGeomCacheEntry*); // 0x1013af40
    void UpdateA3DListenerGeometry(const float*); // 0x1013af70
    void FlushA3DGeometryFrame(const float*);    // 0x1013b010
};

typedef char CheckA3DBucket[sizeof(CA3DGeomHashBucket) == 0x25c ? 1 : -1];
typedef char CheckA3DBackend[sizeof(CA3DSoundBackend) == 0x4ef8 ? 1 : -1];

long InitializeComAndRegisterA3D();              // 0x1013b200

#endif
