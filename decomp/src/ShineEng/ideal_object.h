#ifndef SHINE_IDEAL_OBJECT_H
#define SHINE_IDEAL_OBJECT_H

#include "registry.h"
#include "shine_object.h"
#include "ideal_subscriptions.h"
#include "world_events.h"
#include "bot_input.h"
#include "bot_path.h"
#include "ideal_operation_types.h"

// CIdealObject::type and world bucket indices. Three named kinds have no factory case.
// The signed script category (objectType) and operation type are separate.
namespace IdealKind {
    enum Type {
        Instruction = 1, Sentence = 2, Objective = 3, Rule = 4,
        Circumstance = 5, Trick = 6, Schedule = 7, Procedure = 8,
        WorldSpawn = 9, Interrupt = 10, Count = 11
    };
}

struct CIdealObject;
struct CIdealObjective;
struct CIdealProcedure;
// Dispatch ABI: the calling object, optional argument and procedure result context.
typedef void (__cdecl *IdealCallback)(CIdealObject*, void*, CIdealProcedure*);
struct CEntity;
struct CIdealOperationEntry {
    CEntity* target;
    unsigned inactive : 1;
    unsigned unused : 1;
    unsigned type : 6;
    unsigned slotIndex : 8;
    unsigned entityIndex : 10;
    unsigned reserved : 6;
    CIdealObject* source;
    int sourceId;
    unsigned sourceIndex : 16;
    unsigned templateIndex : 16;
    CIdealObject* prototype;
    int templateId, args[3];
    void* event;
    ShineIntrusiveLink child, world;
    float score;
};
struct IdealTraceEntry;
struct IdealOperationSlot : CIdealOperationEntry {
    IdealTraceEntry* history;
};
typedef char CheckOperationEntry[sizeof(CIdealOperationEntry) == 64 ? 1 : -1];
typedef char CheckOperationSlot[sizeof(IdealOperationSlot) == 68 ? 1 : -1];
struct CIdealExtendedData : CShineObject {
    CIdealExtendedData();
    virtual ~CIdealExtendedData();
    virtual int GetClassSize();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void ResolveReferences();
    virtual void Load(char*);
    virtual void Save(char*);
    virtual int Dispatch(int);
    bool active;
    int args[4];
    float values[4];
    void* pointers[4];
    float vectors[4][3];
    union { char* name; unsigned factoryArg; };
    CIdealObject* owner;
};
typedef char CheckIdealExtendedData[sizeof(CIdealExtendedData) == 0x70 ? 1 : -1];

struct IdealObjectCacheBase;
struct CWaypointNode;
struct IdealStringPage {
    short used;
    char text[510];
};
struct IdealEventSlot {
    ShineIntrusiveLink link;
    IdealEventRecord* event;
    float expires;
    int index;
};

template<class T> struct IdealArray {
    T* data;
    int count, capacity;
    IdealArray() { data = 0; count = capacity = 0; }
    ~IdealArray() {
        if (data) {
            g_pMemoryAllocator->Free(data);
            data = 0;
        }
        count = capacity = 0;
    }
    T& operator[](int i) { return data[i]; }
};

struct CIdealWorld : CShineObject {
    int field04;
    struct StandingChecks {
        enum { Capacity = 4 };
        float time;
        CWaypointNode* nodes[Capacity];
        unsigned char results[Capacity];
        int count;
    } standingChecks;
    char field24[0x88 - 0x24];
    unsigned char eventIndices[64];
    unsigned short hashSlots[256];
    short templateHashSlots[256];
    short usedEvents, markedCount;
    CWaypointNode* markedNodes[32];
    int traceLines, tracePage;
    short debugSubindex, lastThinkPass;
    int framesSinceHeader, debugFrame;
    int searchExpansions, landingGeneration;
    float landingVelocity;
    unsigned motionFlags;
    CWaypointNode* predictedWaypoint;
    short operationTraceCount;
    struct OperationTrace { char data[0x14c]; };
    IdealArray<OperationTrace> operationTraces;
    unsigned eventChannel;
    CBotInputController input;
    CNavPathState path;
    float aimTarget[3], evasionTarget[3];
    float headRotation[3], headAngles[3];
    int field13ec;
    float maxSpeed;
    unsigned actionButtons, allowedButtons;
    float headAnglePause, nextHeadAngleTime;
    unsigned controlFlags;
    float attackDotThreshold;
    ShineIntrusiveLink buckets[IdealKind::Count];
    ShineIntrusiveLink templates[IdealKind::Count];
    CIdealObjective* mainObjective;
    ShineIntrusiveLink priorities[6];
    ShineIntrusiveLink pendingOps;
    ShineIntrusiveLink pending;
    float fovExtension;
    int awaitedEvent;
    float channelCapacity;
    int eventCount;
    IdealEventSlot eventSlots[64];
    ShineIntrusiveLink eventList;
    CWorldEventHeap eventHeap;
    CEntity* owner;
    char* aiFile;
    IdealArray<unsigned short> freeIndices;
    short freeCount;
    short objectCount;
    IdealArray<CIdealObject*> objects;
    IdealArray<unsigned short> freeTemplates;
    short freeTemplateCount;
    short secondaryCount;
    IdealArray<CIdealObject*> secondary;
    short operationCount, usedOperations;
    IdealArray<IdealOperationSlot> operations;
    IdealArray<unsigned char> operationIndices;
    CIdealWorldBuckets events;
    CIdealBucketTable sentences;
    struct VisibleWaypoints {
        enum { Capacity = 256 };
        int count, field04;
        CWaypointNode* origin;
        CWaypointNode* nodes[Capacity];
        unsigned char hops[Capacity];
    } visibleWaypoints;
    IdealStringPage* pages[64];
    int nextObjectId;
    IdealTraceEntry* trace;
    int traceCount, stringCount;
    char* strings[512];
    _iobuf *log, *log2, *outputFile;

    void InitializeBotIdealWorldSession();
    void LoadBotIdealScriptFile(char*);
    void ParseIdealScriptBlock(char*, bool);
    CIdealWorld();
    virtual ~CIdealWorld();
    virtual int GetClassSize();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void UpdateBotMovementAndAimControls();
    void SaveIdealObjectsMapFile(char*);
    void LoadIdealObjectsMapFile(char*);
    void InsertIdealObjectThinkNodeSorted(CIdealObject*);
    bool IsIdealObjectActiveInBucket(CIdealObject*, int);
    char* InternIdealStringWithEscapes(char*);
    CIdealObject* FindIdealObjectByUniqueId(int);
    IdealCallback ResolveIdealCallback(char*);
    void UnlinkDestroyedBotObjective(CIdealObjective*);
    CIdealProcedure* FindOrCreateNamedAIProcedure(char*, CIdealObject*);
    CIdealObject* AllocateIdealObjectIndexedSlot(unsigned);
    CIdealObject* AllocateIdealObjectByType(unsigned);
    CIdealObject* FindIdealObjectInHashBucket(char*, int, unsigned char, unsigned char);
    CIdealObject* FindIdealObjectInPoolByName(int, char*, int, CIdealObject*);
    bool InitializeIdealObjectFromTemplate(CIdealObject*);
    CIdealObject* FindIdealObjectByName(char*, CEntity*, int);
    CIdealOperationEntry* CreateIdealOperationEntry(void*, CIdealObject*, CIdealObject*,
                                                    IdealOp::Selection, CEntity*, int, int, int, int);
    int AcquireObjectIndex();
    int AcquireTemplateIndex();
    int PopOperationIndex();
    CIdealOperationEntry* AllocateIdealOperationSlot();
    void ResetIdealOperationPool();
    void ResetIdealWorldPools();
    void RebuildIdealEventPriorityBuckets();
    void UpdateIdealXDataEntries();
    void CountActiveIdealXDataByType();
    void RunIdealWorldSentences();
    void RunIdealObjectThinkBucket(int);
    void ProcessIdealObjectActionQueue();
    CIdealObjective* AIFindOrCreateObjective(char*, float, int, CIdealObject*);
    void SetIdealMainObjective(CIdealObjective*);
    void ResetBotNavigationTargets();
    void ResetBotNavigationFlags();
    bool MatchesBotSkillRanges(char*);
    void DeleteIdenticalTemplates();
    void ThinkIdealWorldFrame();
    void ProcessIdealWorldEventsAndPerception();
    void DebugDrawBotNavigationMarkers();
    bool HasBotReachedPathDescriptor(CWaypointTargetDescriptor*, float*, float*);
    unsigned char CheckBotStandingOnValidWaypoint();
    void SearchWaypointPathRecursive(CWaypointNode*, CWaypointNode**, int, int, int,
                                     CNavPathState*, int);
    void FindReachableWaypointsForTargetList(CWaypointNode*, CWaypointNode**, int, int, int,
                                            CNavPathState*, int);
    bool AdvanceBotWaypointIndex();
    bool FindNearestBotRecoveryWaypoint();
    bool CheckBotNavigationObstacleAndTrace(float*, int, char);
    void UpdateBotAimAndMovementVectors();
    int ComputeBotAvoidanceSteering(CEntity*, float*, float*);
    int StepBotNavigationPath();
    bool UpdateBotIdealNavigationAndCombat(CIdealObjective*);
    bool FindBotPathToTargetList(CIdealObjective*, CWaypointNode**, int, CNavPathState*);
    bool FindBotLedgeDropPath(CIdealObjective*, CWaypointNode**, int, CNavPathState*);
    bool FindBotEscapePath(CIdealObjective*, CWaypointNode**, int, CNavPathState*);
    bool FindBotJumpPathToTarget(CIdealObjective*, CWaypointNode*, CNavPathState*);
    bool FindBotRocketJumpPathToTarget(CIdealObjective*, CWaypointNode**, int, CNavPathState*);
    bool FindBotRocketJumpShortcut(CIdealObjective*, CWaypointNode*, CNavPathState*);
    int PrepareBotPathTransitions();
    void DumpIdealWorldStateDebug();
    void CheckBotStuckAndJump();
    bool IsBotAirborneOrFalling();
    void UpdateBotPredictedWaypoint();
    bool PredictBotDescentAtHeight(float*, float, float*);
    bool ApplyBotArrivalBraking();
    bool CheckBotCanLandOnWaypoint(CWaypointNode*);
    float EvaluateIdealPerceptionScore(IdealEventRecord*);
    bool ValidateOperation(CIdealOperationEntry*);
    void ValidateOperations();
    void WriteIdealTraceLogTimestamp(_iobuf*);
    CIdealObject* FindIdealObjectTemplateByName(int, char*);
    void InitializeIdealDebugLogDirectory(int);
    void DumpIdealWorldStateToLogFile(char*, int);
    CIdealObject* FindOrCreateIdealObjectByTypeName(char*);
    int SpawnIdealObjectFromKeyValues(char*, int);
    IdealEventSlot* AllocateIdealEventSlot(float);
    void ResetIdealEventAndBucketState();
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
    void FormatIdealXDataShortDebugLine(char*, CIdealOperationEntry*);
    void OpenBotIdealDebugLogFile();
    void EnsureIdealDebugLogFileOpen();
    void EnsureIdealTraceLogFileOpen();
    void CloseIdealWorldLogFiles();
    int GetIndexedClampedDigitFromAIString(int);
    bool CheckBotCanRocketJump();
    float CalculateBotJumpHeightMargin(float*, float*);
    bool CheckBotJumpArcClearance(float*, float*);
    int TraceAndSlideBotStep(float*);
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
    CIdealProcedure* thinkProcedure;
    ShineIntrusiveLink queue;
    float nextThink;
    CIdealProcedure* initProcedure;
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
    void FormatEntityDescription(char*, CEntity*);
    CIdealObject* LookupIdealObjectInBucket(char*, int, unsigned char, bool);
    CIdealObject* GetCircumstance(char*, CEntity*);
    CIdealObject* GetSentence(char*);
    CIdealObject* BuildCircumstanceChain(char*);
    void AttachEntity(CEntity*);
    float ReadFloat(int);
    unsigned ReadDword(int);
    bool WriteFloat(int, float);
    bool WriteDword(int, unsigned);
    bool DetachAndDestroy(CIdealProcedure**);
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
    bool SetStorageWord0(int, int);
    bool SetStorageWord1(int, int);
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
