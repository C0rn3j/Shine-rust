#ifndef SHINE_IDEAL_OBJECT_H
#define SHINE_IDEAL_OBJECT_H

#include "registry.h"
#include "shine_object.h"
#include "ideal_subscriptions.h"
#include "world_events.h"

struct CIdealObject;
struct CIdealObjective;
struct CEntity;
struct CIdealOperationEntry;
struct CIdealExtendedData : CShineObject {
    virtual void ResolveReferences();
    virtual void Load(char*);
    virtual void Save(char*);
    virtual int ResetActiveFlag();
    int active;
    int args[4];
    char field18[16];
    void* pointers[4];
    char field38[48];
    char* name;
    CIdealObject* owner;
};
typedef char CheckIdealExtendedData[sizeof(CIdealExtendedData) == 0x70 ? 1 : -1];

struct IdealObjectCacheBase;
struct CWaypointNode;
struct IdealStringPage;
struct IdealTraceEntry;
struct IdealEventSlot {
    ShineIntrusiveLink link;
    IdealEventRecord* event;
    float expires;
    int index;
};

struct CIdealWorld {
    char prefix[0x88];
    unsigned char eventIndices[64];
    unsigned short hashSlots[256];
    short templateHashSlots[256];
    short usedEvents, markedCount;
    CWaypointNode* markedNodes[32];
    char field54c[0x140c - 0x54c];
    ShineIntrusiveLink buckets[11];
    ShineIntrusiveLink templates[11];
    CIdealObjective* mainObjective;
    char field14c0[0x14f0 - 0x14c0];
    ShineIntrusiveLink pendingOps;
    ShineIntrusiveLink pending;
    char field1500[12];
    int eventCount;
    IdealEventSlot eventSlots[64];
    ShineIntrusiveLink eventList;
    CWorldEventHeap eventHeap;
    CEntity* owner;
    char* aiFile;
    unsigned short* freeIndices;
    char field1a5c[8];
    short freeCount;
    short objectCount;
    CIdealObject** objects;
    char field1a6c[8];
    unsigned short* freeTemplates;
    char field1a78[8];
    short freeTemplateCount;
    short secondaryCount;
    CIdealObject** secondary;
    char field1a88[0x1aac - 0x1a88];
    CIdealWorldBuckets events;
    CIdealBucketTable sentences;
    int visibleCount, field1c68;
    CWaypointNode* visibleOrigin;
    CWaypointNode* visibleNodes[256];
    unsigned char visibleHops[256];
    IdealStringPage* pages[64];
    int nextObjectId;
    IdealTraceEntry* trace;
    int traceCount, stringCount;
    char* strings[512];
    _iobuf *log, *log2, *outputFile;

    void InsertIdealObjectThinkNodeSorted(CIdealObject*);
    bool IsIdealObjectActiveInBucket(CIdealObject*, int);
    char* InternIdealStringWithEscapes(char*);
    CIdealObject* FindIdealObjectByUniqueId(int);
    CIdealObject* ResolveIdealObjectClassOrTemplate(char*);
    void UnlinkDestroyedBotObjective(CIdealObjective*);
    CIdealObject* FindOrCreateNamedAIProcedure(char*, CIdealObject*);
    CIdealObject* AllocateIdealObjectIndexedSlot(unsigned);
    bool InitializeIdealObjectFromTemplate(CIdealObject*);
    CIdealObject* FindIdealObjectByName(char*, CEntity*, int);
    CIdealOperationEntry* CreateIdealOperationEntry(void*, CIdealObject*, CIdealObject*,
                                                   unsigned, CEntity*, int, int, int, int);
    CIdealObject* FindIdealObjectTemplateByName(int, char*);
    void InitializeIdealDebugLogDirectory(int);
    void DumpIdealWorldStateToLogFile(char*, int);
    CIdealObject* FindOrCreateIdealObjectByTypeName(char*);
    int SpawnIdealObjectFromKeyValues(char*, int);
    IdealEventSlot* AllocateIdealEventSlot(float);
    void ResetIdealEventAndBucketState();
    int GetIdealWorldMemorySize();
    void RefreshBotVisibleWaypoints();
    CIdealObject* FindIdealOperationByNameAndType(char*, int, unsigned char);
    bool AddIdealObjectUniqueEntry(CWaypointNode*);
    void StampMarkedWaypointGeneration();
    void ForwardToFunc100f8020(char*, int);
    char* AllocateIdealStringPage(int);
    char* FindIdealInternedString(char*);
    short RegisterIdealStringPagePointer(char*);
    int InternIdealString(char*);
    void AllocateIdealWorldTraceBuffer();
    void FreeIdealWorldTraceBuffer();
    IdealTraceEntry* AllocateIdealScratchEntry();
    void CountActiveIdealObjects();
    int FlushIdealWorldDebugLogs();
    void FlushIdealDebugCounterLog();
    void GetBotLogPath(char*);
    void WriteBotIdealDebugLogHeader();
    void OpenBotIdealDebugLogFile();
    void EnsureIdealDebugLogFileOpen();
    void EnsureIdealTraceLogFileOpen();
    void CloseIdealWorldLogFiles();
    int GetIndexedClampedDigitFromAIString(int);
    bool CheckBotCanRocketJump();
    float CalculateBotRocketJumpScore(float*, float*);
};

struct IdealNamedFloatEntry {
    short flags, index;
    float value;
    char* name;
    IdealNamedFloatEntry* next;
    IdealNamedFloatEntry();
};

struct IdealFloatSpec {
    char* name;
    float value;
    int index;
};

union IdealStorage {
    unsigned number;
    float real;
    unsigned char bytes[4];
    unsigned short words[2];
};
struct IdealStorageBlock {
    IdealStorage slots[4];
};

struct CIdealObject : CShineObject {
    CIdealWorld* world;
    IdealObjectCacheBase* cache;
    unsigned char floatCount, mode, cacheSize, options;
    float* indexed;
    IdealNamedFloatEntry* named;
    CIdealObject *parent, *prototype;
    ShineIntrusiveLink bucketLink;
    char* name;
    int attachedId, key;
    unsigned deleted : 1;
    unsigned isTemplate : 1;
    unsigned type : 4;
    unsigned entityIndex : 10;
    unsigned useCount : 4;
    unsigned index : 10;
    unsigned reserved : 2;
    unsigned calls : 5;
    signed priority : 4;
    signed subtype : 8;
    signed objectType : 8;
    unsigned thinkInterval : 4;
    unsigned reserved38 : 3;
    int id;
    unsigned skill : 9;
    unsigned thinkName : 9;
    unsigned initName : 9;
    unsigned blockCount : 5;
    CIdealObject* chain;
    IdealStorageBlock* storage;
    ShineIntrusiveLink thinkList;
    CIdealObject* thinkProcedure;
    ShineIntrusiveLink queue;
    float nextThink;
    CIdealObject* initProcedure;
    CIdealExtendedData* extended;

    CIdealObject();
    virtual ~CIdealObject();
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int Slot04();
    virtual void Slot08(int);
    virtual int Slot0c();
    virtual int GetClassSize();
    virtual void ApplyFields(void*);
    virtual void Slot18(int);
    virtual int ReadFields(char*, char*);
    virtual unsigned char Slot20(int);
    virtual void Slot24();
    virtual int Slot28();
    virtual int Slot2c();
    virtual int Slot30();
    virtual void WriteFields(void*);
    virtual int ParseKeyValue(char*, char*);
    virtual void ReadTypedFieldFromString(void*, ShineTypedFieldDescriptor*, char*);
    virtual void WriteNonDefaultFields(_iobuf*, void*, ShineTypedFieldDescriptor*);
    virtual void* GetFieldBase(ShineTypedFieldDescriptor*, void*);
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void ResolveSerializedFields();
    virtual void WriteIfPresent(void*);
    virtual void ClearReferences(CIdealObject*);
    virtual void CopyTo(CIdealObject*);
    virtual void Slot6c(int);
    virtual void Slot70();
    virtual void ApplyNamedFloats(void*);
    virtual void LinkToTypeBucket();
    virtual void UnlinkAndDestroy();
    virtual int SerializedSize();

    void ScheduleNextThink(float);
    void AllocateStorage();
    void Init();
    void RunThink();
    void __cdecl DebugMessage(const char*, ...);
    float ReadFloat(int);
    unsigned ReadDword(int);
    bool WriteFloat(int, float);
    bool WriteDword(int, unsigned);
    bool DetachAndDestroy(CIdealObject**);
    bool FormatDebugDescription(char*);
    float GetIndexedFloat(int);
    void SetIndexedFloat(int, float);
    IdealNamedFloatEntry* FindNamedFloat(char*);
    IdealNamedFloatEntry* FindFloatByIndex(int);
    IdealNamedFloatEntry* AddIndexedNamedFloat(IdealFloatSpec*);
    void BuildIndexedFloatTable(IdealFloatSpec*);
    int SetNamedFloatFromText(char*, char*);
    unsigned GetStorageDword(int);
    void SetStorageDword(int, unsigned);
    float GetStorageFloat(int);
    void SetStorageFloat(int, float);
    unsigned char GetStorageByte(int, int);
    void SetStorageByte(int, int, unsigned char);
    unsigned short GetStorageWord(int, int);
    void SetStorageWord(int, int, unsigned short);
    unsigned short GetStorageWord0(int);
    unsigned short GetStorageWord1(int);
    bool SetStorageWord0(int, unsigned short);
    bool SetStorageWord1(int, unsigned short);
    int ResolveReferences(ShineTypedFieldDescriptor*);
    int TemplateBytes();
    int StorageBytes();
    int CacheBytes();
};

typedef char CheckIdealObject[sizeof(CIdealObject) == 0x6c ? 1 : -1];
typedef char CheckIdealWorld[sizeof(CIdealWorld) == 0x2a8c ? 1 : -1];
typedef char CheckIdealStorageBlock[sizeof(IdealStorageBlock) == 16 ? 1 : -1];
typedef char CheckIdealNamedFloat[sizeof(IdealNamedFloatEntry) == 16 ? 1 : -1];

#endif
