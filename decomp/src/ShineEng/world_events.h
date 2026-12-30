#ifndef SHINE_ENGINE_WORLD_EVENTS_H
#define SHINE_ENGINE_WORLD_EVENTS_H

#include "shine_object.h"
#include "registry.h"
#include "static_arrays.h"

struct CEntity;
struct IdealEventRecord : CShineObject {
    float rangeA, rangeB, weight;
    short poolIndex;
    unsigned char state, flags;
    ShineIntrusiveLink link;
    unsigned char type, subtype, brightnessFlags, option;
    float createdAt, paramA, paramB, center[3], size;
    CEntity* target;
    short targetType, targetNumber;
    CEntity* source;
    short sourceType, sourceNumber;
    int param;
    void* extraData;
    unsigned extra54, extra58;

    IdealEventRecord();
    virtual ~IdealEventRecord();
    virtual int ParseKeyValue(char*, char*);
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    void Reset();
    void ValidateEntities();
    void FormatName(char*);
    void SetTarget(CEntity*);
    void SetSource(CEntity*);
    void WriteMap(_iobuf*);
    void ApplyPairs(CSObjectParser*);
    int ParseField(char*, char*, ShineTypedFieldDescriptor*);
    static ShineTypedFieldDescriptor fields[];
};
typedef char CheckEventSize[sizeof(IdealEventRecord) == 0x5c ? 1 : -1];

struct CWorldEventHeap : CShineObject {
    int eventCounter;
    unsigned channels;
    ShineIntrusiveLink active;
    int highWater, capacity;
    ShineArray indices, records;
    int used;

    CWorldEventHeap();
    virtual ~CWorldEventHeap();
    virtual void Slot08(int);
    virtual int GetClassSize();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    int PruneExpired();
    void Release(IdealEventRecord*);
    int AllocateIndex();
    void Reset();
    IdealEventRecord* AllocateEventHeapRecord();
    void LinkEventHeapNodeToFreeList(int);
    void Initialize(int);
    unsigned AllocateChannel();
    void ReleaseChannel(unsigned);
    void Save(char*);
    void Load(char*);
    void SaveMap(char*);
    void ParseMap(char*);
    void RebuildCounts();
    IdealEventRecord* At(int i) { return (IdealEventRecord*)records.data + i; }
    int& Index(int i) { return ((int*)indices.data)[i]; }
};
typedef char CheckEventHeapSize[sizeof(CWorldEventHeap) == 0x38 ? 1 : -1];

void GetIdealEventTypeName(char*, int, int);

#endif
