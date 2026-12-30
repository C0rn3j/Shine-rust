#ifndef SHINE_ENGINE_SOUND_A3D_H
#define SHINE_ENGINE_SOUND_A3D_H

#include "sound_interfaces.h"

struct A3DCaps;
struct IA3dSource;
struct IA3dListener;
struct IA3dMaterial;
struct IA3dList;
struct SoundEntry;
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

// Playback and geometry share these COM vtables. Slot labels are byte offsets.
// The mode, tag and reflection names are inferred from the call sites.
#define A3D_SLOT(off) virtual void __stdcall Slot##off() = 0
#define A3D_METHOD virtual long __stdcall
struct IA3d4 : IUnknown {
    A3D_SLOT(0c); A3D_SLOT(10); A3D_SLOT(14); A3D_SLOT(18);
    A3D_SLOT(1c); A3D_SLOT(20); A3D_SLOT(24); A3D_SLOT(28);
    A3D_METHOD GetCaps(A3DCaps*) = 0;
    A3D_METHOD Flush() = 0;
    A3D_METHOD FlushChannels() = 0;
    A3D_METHOD SetOption(unsigned, unsigned) = 0;
    A3D_METHOD Initialize(void*, unsigned, unsigned) = 0;
    A3D_METHOD IsFeatureAvailable(unsigned) = 0;
    A3D_METHOD NewSource(unsigned, IA3dSource**) = 0;
    A3D_SLOT(48);
    A3D_METHOD SetCooperativeLevel(void*, unsigned) = 0;
    A3D_SLOT(50); A3D_SLOT(54); A3D_SLOT(58); A3D_SLOT(5c);
    A3D_SLOT(60); A3D_SLOT(64); A3D_SLOT(68); A3D_SLOT(6c);
    A3D_SLOT(70); A3D_SLOT(74); A3D_SLOT(78); A3D_SLOT(7c);
    A3D_SLOT(80); A3D_SLOT(84);
    A3D_METHOD SetDopplerScale(float) = 0;
};

struct IA3dGeom : IUnknown {
    A3D_METHOD Enable(unsigned) = 0;
    A3D_METHOD Disable(unsigned) = 0;
    A3D_SLOT(14); A3D_SLOT(18); A3D_SLOT(1c); A3D_SLOT(20); A3D_SLOT(24);
    A3D_METHOD SetReflectionGain(float) = 0;
    A3D_SLOT(2c);
    A3D_METHOD SetReflectionDelay(float) = 0;
    A3D_SLOT(34); A3D_SLOT(38); A3D_SLOT(3c);
    A3D_METHOD LoadIdentity() = 0;
    A3D_SLOT(44); A3D_SLOT(48); A3D_SLOT(4c); A3D_SLOT(50); A3D_SLOT(54);
    A3D_METHOD Rotate3f(float, float, float, float) = 0;
    A3D_SLOT(5c);
    A3D_METHOD Scale3f(float, float, float) = 0;
    A3D_SLOT(64);
    A3D_METHOD Begin(unsigned) = 0;
    A3D_METHOD End() = 0;
    A3D_METHOD Vertex3f(float, float, float) = 0;
    A3D_SLOT(74); A3D_SLOT(78);
    A3D_METHOD SetSubTag(unsigned) = 0;
    A3D_METHOD SetTag(unsigned) = 0;
    A3D_SLOT(84); A3D_SLOT(88);
    A3D_METHOD NewMaterial(IA3dMaterial**) = 0;
    A3D_METHOD BindMaterial(IA3dMaterial*) = 0;
    A3D_METHOD NewList(IA3dList**) = 0;
    A3D_METHOD PushMatrix() = 0;
    A3D_SLOT(9c); A3D_SLOT(a0); A3D_SLOT(a4);
    A3D_METHOD SetMode(unsigned) = 0;
    A3D_SLOT(ac);
    A3D_METHOD SetBloat(float) = 0;
    A3D_SLOT(b4);
    A3D_METHOD SetReflectionLimit(int) = 0;
    A3D_SLOT(bc);
    A3D_METHOD SetReflectionMode(int) = 0;
};
#undef A3D_SLOT
#undef A3D_METHOD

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

    unsigned InitializeA3DGeometryAndChannels(); // 0x10138c00
    void ClearChannel(CA3DSoundChannel*);
    void ClearA3DSoundChannels();
    void ApplyA3DConsoleVariables();
    int SyncA3DSoundChannelWithEntity(CA3DSoundChannel*);
    int UpdateA3DListenerTransform(const float*, const float*, const float*);
    void UpdateA3DChannelVolume(CA3DSoundChannel*, float);
    void UpdateA3DSourcePlayState(CA3DSoundChannel*);
    void ShutdownDirectSoundComObjects();
    int AllocateWaveOutBufferAndDoppler(int, CA3DSoundChannel*, SoundEntry*);
    int AllocateWaveOutChannelSlot(int, SoundEntry*, int);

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
    unsigned ClearSoundSystemChannelArray();     // 0x1013ae40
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
