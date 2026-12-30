#include "sound_a3d.h"
#include "sound_interfaces.h"
#include "world_collision.h"
#include "console_variables.h"
#include "eng_types.h"

extern "C" {
extern ShineEngineHost* g_pEngineHost;
extern char g_szEmptyString[];
extern int g_bspVisibilityStamp; // Frame input +0xbc, 0x101ea834.
float g_aA3D_sort_origin[3];     // 0x103db810
void* __cdecl memset(void*, int, unsigned);
unsigned __cdecl strlen(const char*);
__declspec(dllimport) void __cdecl qsort(void*, unsigned, unsigned, int (__cdecl*)(const void*, const void*));
__declspec(dllimport) long __stdcall RegCreateKeyExA(void*, const char*, unsigned, char*, unsigned,
    unsigned, void*, void**, unsigned*);
__declspec(dllimport) long __stdcall RegSetValueExA(void*, const char*, unsigned, unsigned, const void*, unsigned);
__declspec(dllimport) long __stdcall RegCloseKey(void*);
__declspec(dllimport) long __stdcall CoInitialize(void*);
}

// Only the COM slots used by this path have signatures. Names for the tag
// and mode calls are inferred from the arguments passed to IA3dGeom.
#define A3D_SLOT(offset) virtual void __stdcall Slot##offset() = 0
struct IA3d4 : IUnknown {
    A3D_SLOT(0c); A3D_SLOT(10); A3D_SLOT(14); A3D_SLOT(18); A3D_SLOT(1c);
    A3D_SLOT(20); A3D_SLOT(24); A3D_SLOT(28); A3D_SLOT(2c);
    virtual long __stdcall Flush() = 0;
};

struct IA3dList : IUnknown {
    virtual long __stdcall Begin() = 0;
    virtual long __stdcall End() = 0;
    virtual long __stdcall Call() = 0;
};

struct IA3dGeom : IUnknown {
    A3D_SLOT(0c); A3D_SLOT(10); A3D_SLOT(14); A3D_SLOT(18); A3D_SLOT(1c);
    A3D_SLOT(20); A3D_SLOT(24); A3D_SLOT(28); A3D_SLOT(2c);
    A3D_SLOT(30); A3D_SLOT(34); A3D_SLOT(38); A3D_SLOT(3c);
    virtual long __stdcall LoadIdentity() = 0;
    A3D_SLOT(44); A3D_SLOT(48); A3D_SLOT(4c); A3D_SLOT(50); A3D_SLOT(54);
    virtual long __stdcall Rotate3f(float, float, float, float) = 0;
    A3D_SLOT(5c);
    virtual long __stdcall Scale3f(float, float, float) = 0;
    A3D_SLOT(64);
    virtual long __stdcall Begin(unsigned) = 0;
    virtual long __stdcall End() = 0;
    virtual long __stdcall Vertex3f(float, float, float) = 0;
    A3D_SLOT(74); A3D_SLOT(78);
    virtual long __stdcall SetSubTag(unsigned) = 0;
    virtual long __stdcall SetTag(unsigned) = 0;
    A3D_SLOT(84); A3D_SLOT(88); A3D_SLOT(8c);
    virtual long __stdcall BindMaterial(IA3dMaterial*) = 0;
    virtual long __stdcall NewList(IA3dList**) = 0;
    A3D_SLOT(98); A3D_SLOT(9c); A3D_SLOT(a0); A3D_SLOT(a4);
    virtual long __stdcall SetMode(unsigned) = 0;
};
#undef A3D_SLOT

struct A3DVertex {
    Vector3 position;
    float attributes[5];
};

struct A3DPolygon : BspFace {
    int field2c, vertexCount, field34;
    A3DVertex* vertices;
};
typedef char CheckA3DVertex[sizeof(A3DVertex) == 32 ? 1 : -1];
typedef char CheckA3DPolygon[sizeof(A3DPolygon) == 60 ? 1 : -1];

int CA3DSoundBackend::SetA3DInterfacePointer(IA3d4* device) {
    if (!device)
        return 0;
    a3d = device;
    return 1;
}

void CA3DSoundBackend::UpdateA3DBspGeometryCache() {
    if (!CheckA3DListenerMovedSignificantly() && !geometryDirty)
        return;
    RemoveA3DCachedSoundEntry(listenerLeaf);
    previousContents = listenerContents;
    previousPosition[0] = position[0];
    previousPosition[1] = position[1];
    previousPosition[2] = position[2];
    PruneExpiredA3DGeometryCache();
    geometry->LoadIdentity();
    geometry->Rotate3f(90, 1, 0, 0);
    float scale = 1.0f / unitScale;
    geometry->Scale3f(scale, scale, scale);
    submitted = 0;
    leafCount = 0;
    listCount = 0;
    CollectA3DBspLeafNodes(g_worldCollision.bsp->nodes);
    SortA3DBspLeavesByDistance();
    RebuildA3DBspLeafList();
    a3d->Flush();
    for (int i = 0; i < listCount; ++i)
        if (lists[i])
            lists[i]->Call();
}

static inline float LengthSquared(const float* v) {
    return v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
}

int CA3DSoundBackend::CheckA3DListenerMovedSignificantly() {
    if (previousContents == listenerContents)
        return 0;
    Vector3 delta;
    delta[0] = previousPosition[0] - position[0];
    delta[1] = previousPosition[1] - position[1];
    delta[2] = previousPosition[2] - position[2];
    if (LengthSquared(delta) < movementThreshold)
        return 0;
    return 1;
}

void CA3DSoundBackend::CollectA3DBspLeafNodes(ShineBspNode* node) {
    if (leafCount >= 1000)
        return;
    if (node->kind == 1 || g_bspVisibilityStamp != node->visibilityStamp)
        return;
    if (node->kind == -1) {
        CollectA3DBspLeafNodes(node->children[0]);
        CollectA3DBspLeafNodes(node->children[1]);
    } else {
        leaves[leafCount] = (EngineCollisionLeafKeyFields*)node;
        ++leafCount;
    }
}

void CA3DSoundBackend::RebuildA3DBspLeafList() {
    RemoveA3DCachedSoundEntry(leaves[0]);
    listenerLeaf = leaves[0];
    listCount = 0;
    polySizeSq *= 0.01;
    polyReflectSizeSq *= 0.01;
    IA3dList* list = RenderA3DGeometryLeaf(leaves[0]);
    polySizeSq *= 100.0;
    polyReflectSizeSq *= 100.0;
    if (list) {
        lists[0] = list;
        ++listCount;
    }
    for (int i = 1; i < leafCount; ++i) {
        list = RenderA3DGeometryLeaf(leaves[i]);
        if (list) {
            lists[listCount] = list;
            ++listCount;
        }
        if (submitted >= maxPolys)
            break;
    }
}

IA3dList* CA3DSoundBackend::RenderA3DGeometryLeaf(EngineCollisionLeafKeyFields* leaf) {
    IA3dList* list = 0;
    if (FindA3DGeometryListCacheEntry(leaf, &list))
        return list;
    // The DLL accumulates the count even though only the list is returned.
    int total = 0;
    BspSurfaceRef** surfaces = leaf->surfaces;
    int i = 0;
    while (i < leaf->surfaceCount) {
        BspSurfaceRef* surface = surfaces[i];
        total += SubmitA3DBspLeafTriangles(surface, &list);
        if (submitted >= maxPolys)
            break;
        ++i;
    }
    if (!list)
        return 0;
    EndAndFlushA3DGeometryList(list);
    if (!InsertA3DGeometryListCacheEntry(leaf, list)) {
        list->Release();
        g_pEngineHost->PrintFormatted(3, "CA3D::RenderLeaf: failed to store in cache!\n");
        return 0;
    }
    return list;
}

int CA3DSoundBackend::SubmitA3DBspLeafTriangles(BspSurfaceRef* surface, IA3dList** list) {
    A3DPolygon* face = (A3DPolygon*)surface->face;
    int i = 1;
    int count = 0;
    if (!face || face->type != 1)
        return 0;
    // The original probes the first three vertices before checking the count.
    if (IsTriangleDegenerateSmall(face->vertices, face->vertices + 1, face->vertices + 2))
        i = 2;
    int vertices = face->vertexCount;
    int limit = vertices - 2;
    for (; i < limit; ++i) {
        A3DVertex* v = face->vertices + i;
        if (i < vertices - 3 && IsTriangleDegenerateSmall(v, v + 1, v + 2))
            continue;
        float size = ComputeTriangleAreaTwice(face->vertices, v, v + 1);
        if (CheckA3DGeometryDistanceThreshold(size, face->vertices, v, v + 1))
            continue;
        ++submitted;
        ++count;
        if (!*list)
            BeginA3DGeometryList(list);
        if (!CheckA3DPortalDistanceThreshold(size, face->vertices, v, v + 1))
            geometry->SetMode(0x42);
        else
            geometry->SetMode(0x40);
        SubmitA3DGeometryTriangle(face->vertices, v, v + 1, 0, surface);
    }
    return count;
}

int CA3DSoundBackend::CheckA3DPortalDistanceThreshold(float size, A3DVertex*, A3DVertex*, A3DVertex*) {
    if (size < polyReflectSizeSq)
        return 1;
    return 0;
}

// Both tests use |(b-a) x (c-a)| squared, with no square root.
static inline float TriangleSizeSquared(A3DVertex* a, A3DVertex* b, A3DVertex* c) {
    Vector3 u, v, cross;
    u[0] = b->position[0] - a->position[0];
    u[1] = b->position[1] - a->position[1];
    u[2] = b->position[2] - a->position[2];
    v[0] = c->position[0] - a->position[0];
    v[1] = c->position[1] - a->position[1];
    v[2] = c->position[2] - a->position[2];
    cross[0] = u[1] * v[2] - u[2] * v[1];
    cross[1] = u[2] * v[0] - u[0] * v[2];
    cross[2] = u[0] * v[1] - u[1] * v[0];
    return LengthSquared(cross);
}

float CA3DSoundBackend::ComputeTriangleAreaTwice(A3DVertex* a, A3DVertex* b, A3DVertex* c) {
    return TriangleSizeSquared(a, b, c);
}

int CA3DSoundBackend::CheckA3DGeometryDistanceThreshold(float size, A3DVertex*, A3DVertex*, A3DVertex*) {
    if (size < polySizeSq)
        return 1;
    return 0;
}

int CA3DSoundBackend::IsTriangleDegenerateSmall(A3DVertex* a, A3DVertex* b, A3DVertex* c) {
    if (TriangleSizeSquared(a, b, c) < 0.031)
        return 1;
    return 0;
}

int CA3DSoundBackend::SubmitA3DGeometryTriangle(A3DVertex* a, A3DVertex* b, A3DVertex* c,
        unsigned subTag, BspSurfaceRef* surface) {
    geometry->SetTag((unsigned)surface);
    if (subTag)
        geometry->SetSubTag(subTag);
    geometry->Vertex3f(a->position[0], a->position[1], a->position[2]);
    geometry->Vertex3f(b->position[0], b->position[1], b->position[2]);
    geometry->Vertex3f(c->position[0], c->position[1], c->position[2]);
    return 1;
}

int CA3DSoundBackend::BeginA3DGeometryList(IA3dList** list) {
    if (geometry->NewList(list) < 0) {
        g_pEngineHost->PrintFormatted(3, "CA3D::NewList: RenderLeaf critically failed to create a list!\n");
        *list = 0;
        return 0;
    }
    (*list)->Begin();
    geometry->BindMaterial(material);
    geometry->Begin(3);
    return 1;
}

void CA3DSoundBackend::EndAndFlushA3DGeometryList(IA3dList* list) {
    geometry->End();
    list->End();
}

int __cdecl CompareA3DLeaves(const void*, const void*); // 0x1013ab60

void CA3DSoundBackend::SortA3DBspLeavesByDistance() {
    g_aA3D_sort_origin[0] = previousPosition[0];
    g_aA3D_sort_origin[1] = previousPosition[1];
    g_aA3D_sort_origin[2] = previousPosition[2];
    qsort(leaves, leafCount, sizeof(leaves[0]), CompareA3DLeaves);
}

static inline float LeafDistance(const EngineCollisionLeafKeyFields* leaf) {
    Vector3 delta;
    delta[0] = leaf->mins[0] + leaf->maxs[0] * 0.5f - g_aA3D_sort_origin[0];
    delta[1] = leaf->mins[1] + leaf->maxs[1] * 0.5f - g_aA3D_sort_origin[1];
    delta[2] = leaf->mins[2] + leaf->maxs[2] * 0.5f - g_aA3D_sort_origin[2];
    return LengthSquared(delta);
}

int __cdecl CompareA3DLeaves(const void* a, const void* b) {
    // The DLL treats the qsort slot addresses themselves as leaf records.
    float first = LeafDistance((const EngineCollisionLeafKeyFields*)a);
    float second = LeafDistance((const EngineCollisionLeafKeyFields*)b);
    if (first > second)
        return 1;
    if (first < second)
        return -1;
    return 0;
}

int CA3DSoundBackend::FindA3DGeometryListCacheEntry(EngineCollisionLeafKeyFields* leaf, IA3dList** list) {
    CA3DGeomCacheEntry* entry = 0;
    int hash = HashSoundChannelHandle(leaf);
    if (!FindEntryInSoundHashBucket(&buckets[hash], leaf, &entry))
        return 0;
    *list = entry->list;
    entry->lastUsed = generation;
    return 1;
}

int CA3DSoundBackend::InsertA3DGeometryListCacheEntry(EngineCollisionLeafKeyFields* leaf, IA3dList* list) {
    CA3DGeomHashBucket* bucket = &buckets[HashSoundChannelHandle(leaf)];
    if (bucket->count > 50)
        return 0;
    CA3DGeomCacheEntry* entry = 0;
    if (!AllocateSlotInA3DHashBucket(bucket, &entry))
        return 0;
    entry->leaf = leaf;
    entry->list = list;
    entry->lastUsed = generation;
    return 1;
}

int CA3DSoundBackend::RemoveA3DCachedSoundEntry(EngineCollisionLeafKeyFields* leaf) {
    CA3DGeomCacheEntry* entry = 0;
    int hash = HashSoundChannelHandle(leaf);
    if (!FindEntryInSoundHashBucket(&buckets[hash], leaf, &entry))
        return 0;
    ReleaseSoundEntryComObject(entry);
    return 1;
}

int CA3DSoundBackend::PruneExpiredA3DGeometryCache() {
    for (int i = 0; i < 20; ++i) {
        CA3DGeomHashBucket* bucket = &buckets[i];
        int holes = 0;
        for (int j = 0; j < bucket->count; ++j) {
            CA3DGeomCacheEntry* entry = &bucket->entries[j];
            if (!entry->leaf)
                ++holes;
            else if (generation - entry->lastUsed > 1) {
                ++holes;
                ReleaseSoundEntryComObject(entry);
            } else if (holes > 0) {
                CA3DGeomCacheEntry* dest = &bucket->entries[j - holes];
                dest->list = entry->list;
                dest->leaf = entry->leaf;
                dest->lastUsed = entry->lastUsed;
            }
        }
        bucket->count -= holes;
    }
    if (++generation > 0xfffffff0)
        ClearSoundSystemChannelArray();
    return 1;
}

void CA3DSoundBackend::ClearSoundSystemChannelArray() {
    memset(buckets, 0, sizeof(buckets));
    generation = 0;
}

void CA3DSoundBackend::ClearA3DGeometryCache() {
    for (int i = 0; i < 20; ++i)
        for (int j = 0; j < buckets[i].count; ++j)
            ReleaseSoundEntryComObject(&buckets[i].entries[j]);
}

int CA3DSoundBackend::HashSoundChannelHandle(EngineCollisionLeafKeyFields* leaf) {
    int key = (int)leaf;
    // Pruning scans all 20 buckets, but the hash uses a signed remainder by 19.
    return (key + (key >> 6) + (key >> 3)) % 19;
}

int CA3DSoundBackend::FindEntryInSoundHashBucket(CA3DGeomHashBucket* bucket,
        EngineCollisionLeafKeyFields* leaf, CA3DGeomCacheEntry** result) {
    for (int i = 0; i < bucket->count; ++i) {
        CA3DGeomCacheEntry* entry = &bucket->entries[i];
        if (entry->leaf == leaf) {
            *result = entry;
            return 1;
        }
    }
    return 0;
}

int CA3DSoundBackend::AllocateSlotInA3DHashBucket(CA3DGeomHashBucket* bucket, CA3DGeomCacheEntry** result) {
    // The original accepts count == 50 even though the last valid index is 49.
    if (bucket->count > 50)
        return 0;
    *result = &bucket->entries[bucket->count];
    ++bucket->count;
    return 1;
}

int CA3DSoundBackend::ReleaseSoundEntryComObject(CA3DGeomCacheEntry* entry) {
    if (entry->list) {
        entry->list->Release();
        entry->list = 0;
    }
    entry->leaf = 0;
    entry->lastUsed = 0;
    return 1;
}

void CA3DSoundBackend::UpdateA3DListenerGeometry(const float* origin) {
    float scale = g_cvar_a3d_Distance.numericValue;
    unitScale = scale;
    if (scale != 0) {
        position[0] = origin[0];
        position[1] = origin[1];
        position[2] = origin[2];
        if (geometryDirty) {
            if (cachedWorld != g_worldCollision.bsp || geometryDirty == 1) {
                cachedWorld = g_worldCollision.bsp;
                listenerLeaf = 0;
                ClearA3DGeometryCache();
                ClearSoundSystemChannelArray();
            } else if (geometryDirty == 2) {
                ClearSoundSystemChannelArray();
            }
        }
        if (g_worldCollision.bsp)
            UpdateA3DBspGeometryCache();
    }
    geometryDirty = 0;
}

void CA3DSoundBackend::FlushA3DGeometryFrame(const float* origin) {
    if (g_cvar_a3d_Geometry.integerValue && geometry)
        UpdateA3DListenerGeometry(origin);
    else
        a3d->Flush();
}

void WriteRegistryStringValueHKCR(const char*, const char*, const char*); // 0x1013b1a0

unsigned RegisterA3DComClsidInRegistry() { // 0x1013b040
    WriteRegistryStringValueHKCR("A3d", g_szEmptyString, "A3d Object");
    WriteRegistryStringValueHKCR("A3d\\CLSID", g_szEmptyString, "{d8f1eee0-f634-11cf-8700-00a0245d918b}");
    WriteRegistryStringValueHKCR("CLSID\\{d8f1eee0-f634-11cf-8700-00a0245d918b}", g_szEmptyString, "A3d Object");
    WriteRegistryStringValueHKCR("CLSID\\{d8f1eee0-f634-11cf-8700-00a0245d918b}\\InprocServer32", g_szEmptyString, "a3d.dll");
    WriteRegistryStringValueHKCR("CLSID\\{d8f1eee0-f634-11cf-8700-00a0245d918b}\\InprocServer32", "ThreadingModel", "Apartment");
    WriteRegistryStringValueHKCR("A3dApi", g_szEmptyString, "A3dApi Object");
    WriteRegistryStringValueHKCR("A3dApi\\CLSID", g_szEmptyString, "{92FA2C24-253C-11d2-90FB-006008A1F441}");
    WriteRegistryStringValueHKCR("CLSID\\{92FA2C24-253C-11d2-90FB-006008A1F441}", g_szEmptyString, "A3dApi Object");
    WriteRegistryStringValueHKCR("CLSID\\{92FA2C24-253C-11d2-90FB-006008A1F441}", "AppID", "{92FA2C24-253C-11D2-90FB-006008A1F441}");
    WriteRegistryStringValueHKCR("CLSID\\{92FA2C24-253C-11d2-90FB-006008A1F441}\\InprocServer32", g_szEmptyString, "a3dapi.dll");
    WriteRegistryStringValueHKCR("CLSID\\{92FA2C24-253C-11d2-90FB-006008A1F441}\\InprocServer32", "ThreadingModel", "Apartment");
    WriteRegistryStringValueHKCR("A3dDAL", g_szEmptyString, "A3dDAL Object");
    WriteRegistryStringValueHKCR("A3dDAL\\CLSID", g_szEmptyString, "{442D12A1-2641-11d2-90FB-006008A1F441}");
    WriteRegistryStringValueHKCR("CLSID\\{442D12A1-2641-11d2-90FB-006008A1F441}", g_szEmptyString, "A3dDAL Object");
    WriteRegistryStringValueHKCR("CLSID\\{442D12A1-2641-11d2-90FB-006008A1F441}", "AppID", "{442D12A1-2641-11D2-90FB-006008A1F441}");
    WriteRegistryStringValueHKCR("CLSID\\{442D12A1-2641-11d2-90FB-006008A1F441}\\InprocServer32", g_szEmptyString, "a3d.dll");
    WriteRegistryStringValueHKCR("CLSID\\{442D12A1-2641-11d2-90FB-006008A1F441}\\InprocServer32", "ThreadingModel", "Apartment");
    return 0;
}

void WriteRegistryStringValueHKCR(const char* path, const char* name, const char* value) {
    void* key;
    unsigned disposition;
    RegCreateKeyExA((void*)0x80000000, path, 0, "REG_SZ", 0, 0xf003f, 0, &key, &disposition);
    // Preserve the original REG_SZ length, which excludes the terminating NUL.
    RegSetValueExA(key, name, 0, 1, value, strlen(value));
    RegCloseKey(key);
}

long InitializeComAndRegisterA3D() {
    long result = CoInitialize(0);
    RegisterA3DComClsidInRegistry();
    return result;
}
