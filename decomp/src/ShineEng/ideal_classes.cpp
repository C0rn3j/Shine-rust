#include "ideal_classes.h"
#include "bot_destinations.h"
#include "ideal_cache.h"
#include "guard.h"
#include "ideal_trace.h"

// The VC6 build uses no CRT headers.
#define IDEAL_OFFSET(T, member) ((unsigned)&((T*)0)->member)
typedef char CheckRuleOperationOffset[IDEAL_OFFSET(CIdealRule, operation) == 0x74 ? 1 : -1];
typedef char CheckSentenceOperationOffset[IDEAL_OFFSET(CIdealSentence, operation) == 0x6c ? 1 : -1];
typedef char CheckSlotHistoryOffset[IDEAL_OFFSET(IdealOperationSlot, history) == 0x40 ? 1 : -1];
typedef char CheckTraceNextOffset[IDEAL_OFFSET(IdealTraceEntry, next) == 8 ? 1 : -1];
typedef char CheckTraceInputOffset[IDEAL_OFFSET(IdealTraceEntry, input) == 12 ? 1 : -1];
typedef char CheckTraceOutputOffset[IDEAL_OFFSET(IdealTraceEntry, output) == 16 ? 1 : -1];
typedef char CheckProcedureCallbackOffset[IDEAL_OFFSET(CIdealProcedure, callback) == 0x78 ? 1 : -1];
typedef char CheckObjectiveWaypointOffset[IDEAL_OFFSET(CIdealObjective, waypoint) == 0x90 ? 1 : -1];
typedef char CheckObjectiveCarryingOffset[IDEAL_OFFSET(CIdealObjective, carrying) == 0x94 ? 1 : -1];
typedef char CheckObjectiveEnemyOffset[IDEAL_OFFSET(CIdealObjective, enemy) == 0x98 ? 1 : -1];
typedef char CheckObjectiveDefendedOffset[IDEAL_OFFSET(CIdealObjective, defended) == 0x9c ? 1 : -1];
typedef char CheckObjectiveItemOffset[IDEAL_OFFSET(CIdealObjective, item) == 0xa0 ? 1 : -1];
typedef char CheckWorldVisibleOffset[IDEAL_OFFSET(CIdealWorld, visibleWaypoints) == 0x1c64 ? 1 : -1];
typedef char CheckVisibleWaypoints[sizeof(CIdealWorld::VisibleWaypoints) == 0x50c ? 1 : -1];
typedef char CheckVisibleOriginOffset[IDEAL_OFFSET(CIdealWorld::VisibleWaypoints, origin) == 8 ? 1 : -1];
typedef char CheckVisibleNodesOffset[IDEAL_OFFSET(CIdealWorld::VisibleWaypoints, nodes) == 0xc ? 1 : -1];
typedef char CheckVisibleHopsOffset[IDEAL_OFFSET(CIdealWorld::VisibleWaypoints, hops) == 0x40c ? 1 : -1];
typedef char CheckStandingSize[sizeof(CIdealWorld::StandingChecks) == 0x1c ? 1 : -1];
typedef char CheckStandingOffset[IDEAL_OFFSET(CIdealWorld, standingChecks) == 8 ? 1 : -1];
typedef char CheckStandingResults[IDEAL_OFFSET(CIdealWorld::StandingChecks, results) == 0x14 ? 1 : -1];
typedef char CheckStandingCount[IDEAL_OFFSET(CIdealWorld::StandingChecks, count) == 0x18 ? 1 : -1];
#undef IDEAL_OFFSET

extern "C" void* __cdecl memset(void*, int, unsigned);
#pragma intrinsic(memset)

CIdealCircumstance::CIdealCircumstance() {
    cacheSize = 5;
    extended = 0;
    calcName = 0;
    calc = 0;
    lastPoint = 0;
    pointCount = 0;
    recalcFlags = 0;
    minDistance = 0;
    minAngle = 0;
    lastAngles[0] = lastAngles[1] = lastAngles[2] = 0;
    lastPosition[0] = lastPosition[1] = lastPosition[2] = 0;
    lastValue = 0;
    lastTime = -1000;
    minPause = 0;
    memset(points, 0, sizeof(points));
}

CIdealObjective::CIdealObjective() {
    cacheSize = 5;
    eventName = 0;
    eventEntry = 0;
    buildCounter = 0;
    inaccessibleCounter = 0;
    instructionCount = 0;
    child = 0;
    childName = 0;
    getTargets = 0;
    getTargetsName = 0;
    autorunName = 0;
    check = 0;
    checkName = 0;
    prevMainGoal = 0;
    moveTo = MOVE_TO_NONE;
    enemy = defended = carrying = 0;
    waypoint = 0;
    point[0] = point[1] = point[2] = 0;
    item = 0;
    value = time = 0;
    prevGoal = parentGoal = 0;
    autorun = 0;
    for (int i = 0; i < 6; ++i) {
        instructionNames[i] = 0;
        instructions[i] = 0;
    }
    ruleCount = 0;
    for (i = 0; i < 4; ++i) {
        ruleNames[i] = 0;
        rules[i] = 0;
    }
    circumstanceCount = 0;
    for (i = 0; i < 4; ++i) {
        circumstanceNames[i] = 0;
        circumstances[i] = 0;
    }
}

CIdealProcedure::CIdealProcedure() {
    sharing = 0;
    result = 0;
    text = 0;
    procedureType = 0;
}

CIdealSentence::CIdealSentence() {
    operation = 0;
    flags = 0;
    procedureName = 0;
    procedure = 0;
    cacheSize = 5;
}

CIdealWorldSpawn::CIdealWorldSpawn() {
    model = 0;
    skin = 0;
    include = 0;
    botName = 0;
    channelCapacity = 100;
}

// Each of these three classes clears its own slot in the world's direct
// lookup table. A replacement with a different pool index survives.
static inline unsigned char ObjectHash(int key, unsigned char type, unsigned char mode) {
    unsigned char* bytes = (unsigned char*)&key;
    return bytes[0] + bytes[1] + bytes[2] + bytes[3] + type + mode;
}
#define RELEASE_HASH(T) \
    T::~T() { \
        unsigned char slot = ObjectHash(key, type, mode); \
        if (world && world->hashSlots[slot] == index) \
            world->hashSlots[slot] = 511; \
    }
RELEASE_HASH(CIdealCircumstance)
RELEASE_HASH(CIdealObjective)
RELEASE_HASH(CIdealProcedure)
#undef RELEASE_HASH

CIdealSentence::~CIdealSentence() {}
CIdealWorldSpawn::~CIdealWorldSpawn() {}

void CIdealCircumstance::CopyTo(CIdealObject* object) {
    CIdealCircumstance* dst = (CIdealCircumstance*)object;
    if (dst && dst->type == type) {
        dst->calcName = calcName;
        dst->calc = calc;
        dst->recalcFlags = recalcFlags;
        dst->minDistance = minDistance;
        dst->lastPosition[0] = lastPosition[0];
        dst->lastPosition[1] = lastPosition[1];
        dst->lastPosition[2] = lastPosition[2];
        dst->lastValue = lastValue;
        dst->lastTime = lastTime;
        dst->minPause = minPause;
    }
}

void CIdealObjective::CopyTo(CIdealObject* object) {
    CIdealObjective* dst = (CIdealObjective*)object;
    if (dst && dst->type == type) {
        for (int i = 0; i < 6; ++i)
            dst->instructionNames[i] = instructionNames[i];
        for (i = 0; i < 4; ++i)
            dst->ruleNames[i] = ruleNames[i];
        dst->getTargetsName = getTargetsName;
        dst->autorunName = autorunName;
        dst->checkName = checkName;
        dst->childName = childName;
        dst->eventName = eventName;
    }
}

void CIdealSentence::CopyTo(CIdealObject* object) {
    if (object && object->type == type)
        ((CIdealSentence*)object)->procedureName = procedureName;
}

void CIdealProcedure::Slot18(int directory) {
    CIdealObject::Slot18(directory);
    if (!isTemplate && name && world)
        callback = world->ResolveIdealCallback(name);
}

void CIdealSentence::ClearReferences(CIdealObject* other) {
    if (other) {
        if (other->type == IdealKind::Procedure && other == procedure)
            procedure = 0;
        CIdealObject::ClearReferences(other);
    }
}

void CIdealCircumstance::ClearReferences(CIdealObject* other) {
    if (other) {
        if (other->type == IdealKind::Procedure && other == calc)
            calc = 0;
        CIdealObject::ClearReferences(other);
    }
}

void CIdealObjective::ClearReferences(CIdealObject* other) {
    if (!other)
        return;
    int i;
    switch (other->type) {
    case 1:
        for (i = 0; i < 6; ++i)
            if (other == instructions[i]) instructions[i] = 0;
        break;
    case 3:
        if (other == parentGoal) parentGoal = 0;
        if (other == prevGoal) prevGoal = 0;
        if (other == prevMainGoal) prevMainGoal = 0;
        break;
    case 4:
        for (i = 0; i < 4; ++i)
            if (other == rules[i]) rules[i] = 0;
        break;
    case 5:
        for (i = 0; i < 4; ++i)
            if (other == circumstances[i]) circumstances[i] = 0;
        break;
    case 8:
        if (other == eventEntry) eventEntry = 0;
        if (other == child) child = 0;
        if (other == getTargets) getTargets = 0;
        if (other == autorun) autorun = 0;
        if (other == check) check = 0;
        break;
    }
    CIdealObject::ClearReferences(other);
}

int CIdealCircumstance::GetClassSize() {
    int bytes = StorageBytes() + CacheBytes() + sizeof(*this);
    return bytes + TemplateBytes();
}

int CIdealSentence::GetClassSize() {
    int bytes = StorageBytes() + CacheBytes() + sizeof(*this);
    return bytes + TemplateBytes();
}

int CIdealProcedure::GetClassSize() {
    int bytes = 0;
    if (storage)
        bytes = blockCount * sizeof(IdealStorageBlock);
    int extra = TemplateBytes();
    int cacheBytes = 0;
    if (cache)
        cacheBytes = cache->ClassSize();
    return bytes + extra + cacheBytes + sizeof(*this);
}

int CIdealObjective::GetClassSize() {
    int bytes = 0;
    if (storage)
        bytes = blockCount * sizeof(IdealStorageBlock);
    int extra = TemplateBytes();
    int cacheBytes = 0;
    if (cache)
        cacheBytes = cache->ClassSize();
    return bytes + extra + cacheBytes + sizeof(*this);
}

int CIdealObjective::SerializedSize() {
    int bytes = CIdealObject::SerializedSize();
    if (!eventName) bytes += 6;
    if (!childName) bytes += 6;
    if (!waypoint) bytes += 4;
    if (!carrying) bytes += 4;
    if (!enemy) bytes += 4;
    if (!defended) bytes += 4;
    if (!item) bytes += 4;
    if (!getTargetsName) bytes += 6;
    if (!autorunName) bytes += 6;
    if (!checkName) bytes += 6;
    for (int i = 0; i < 6; ++i)
        if (!instructionNames[i]) bytes += 6;
    for (i = 0; i < 4; ++i)
        if (!ruleNames[i]) bytes += 6;
    for (i = 0; i < 4; ++i)
        if (!circumstanceNames[i]) bytes += 6;
    return bytes;
}

int g_objectiveFreeLine;

void CIdealObjective::UnlinkAndDestroy() {
    SHINE_GUARD("CIdeal_Objective_Object::mfFree()") {
        deleted = 1;
        if (!calls) {
            if (world) {
                g_objectiveFreeLine = 238;
                world->UnlinkDestroyedBotObjective(this);
            }
            // A child's virtual destructor path can clear its parent's slot.
#define RELEASE_CHILDREN(array, count, line) \
            for (int i = 0; i < count; ++i) { \
                if (array[i]) { \
                    g_objectiveFreeLine = line; \
                    array[i]->UnlinkAndDestroy(); \
                    if (array[i] && array[i]->parent == this) \
                        array[i]->parent = 0; \
                    array[i] = 0; \
                } \
            }
            { RELEASE_CHILDREN(instructions, 6, 259) }
            { RELEASE_CHILDREN(rules, 4, 267) }
            { RELEASE_CHILDREN(circumstances, 4, 275) }
#undef RELEASE_CHILDREN
            g_objectiveFreeLine = 281;
            DetachAndDestroy(&getTargets);
            getTargets = 0;
            getTargetsName = 0;
            g_objectiveFreeLine = 285;
            DetachAndDestroy(&autorun);
            autorun = 0;
            autorunName = 0;
            g_objectiveFreeLine = 289;
            DetachAndDestroy(&check);
            check = 0;
            checkName = 0;
            g_objectiveFreeLine = 293;
            DetachAndDestroy(&eventEntry);
            eventEntry = 0;
            eventName = 0;
            g_objectiveFreeLine = 297;
            DetachAndDestroy(&child);
            childName = 0;
            child = 0;
            g_objectiveFreeLine = 301;
            CIdealObject::UnlinkAndDestroy();
        }
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_objectiveFreeLine);
        throw;
    }
}

extern "C" __declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);

void CIdealProcedure::Slot08(int output) {
    _iobuf* file = (_iobuf*)output;
    CIdealObject::Slot08(output);
    fprintf(file, "Procedure_Type - %i ", procedureType);
    switch (procedureType) {
    case 1: fprintf(file, "(Internal)\n"); break;
    case 2: fprintf(file, "(Script)\n"); break;
    default: fprintf(file, "\n"); break;
    }
    fprintf(file, "SharingCounter = %i\n", sharing);
    fprintf(file, "size - %i bytes (%i)\n", sizeof(*this), GetClassSize());
}

extern "C" double __cdecl fabs(double);
#pragma intrinsic(fabs)
extern float g_vectorOrigin[3];
static inline bool AtOrigin(float* v) {
    return !(fabs(g_vectorOrigin[0] - v[0]) > 0.031 ||
             fabs(g_vectorOrigin[1] - v[1]) > 0.031 ||
             fabs(g_vectorOrigin[2] - v[2]) > 0.031);
}

int CIdealCircumstance::SerializedSize() {
    int bytes = CIdealObject::SerializedSize();
    for (int i = 0; i < 8; ++i)
        if (AtOrigin(points[i])) bytes += 12;
    if (!calcName && !calc) bytes += 8;
    if (!minDistance) bytes += 4;
    if (!minAngle) bytes += 4;
    if (AtOrigin(lastAttached)) bytes += 12;
    if (AtOrigin(lastPosition)) bytes += 12;
    if (AtOrigin(lastAngles)) bytes += 12;
    if (!minPause) bytes += 4;
    return bytes;
}

extern "C" void* __cdecl AllocateAviObject(unsigned);
void CIdealObject::AllocateStorage() {
    if (blockCount > 0) {
        if (!storage)
            storage = (IdealStorageBlock*)AllocateAviObject(blockCount * sizeof(*storage));
        memset(storage, 0, blockCount * sizeof(*storage));
    }
}

float CIdealObject::ReadFloat(int i) { return GetStorageFloat(i); }
unsigned CIdealObject::ReadDword(int i) { return GetStorageDword(i); }
bool CIdealObject::WriteFloat(int i, float value) {
    SetStorageFloat(i, value);
    return true;
}
bool CIdealObject::WriteDword(int i, unsigned value) {
    SetStorageDword(i, value);
    return true;
}

void CIdealCircumstance::UnlinkAndDestroy() {
    SHINE_GUARD("CIdeal_Circumstance_Object::mfFree()") {
        deleted = 1;
        if (!calls) {
            DetachAndDestroy(&calc);
            calcName = 0;
            calc = 0;
            CIdealObject::UnlinkAndDestroy();
        }
    } SHINE_UNGUARD
}

void CIdealProcedure::UnlinkAndDestroy() {
    SHINE_GUARD("CIdeal_Procedure_Object::mfFree()") {
        if (--sharing < 0) {
            deleted = 1;
            if (!calls)
                CIdealObject::UnlinkAndDestroy();
        }
    } SHINE_UNGUARD
}

void CIdealSentence::UnlinkAndDestroy() {
    SHINE_GUARD("CIdeal_Sentence_Object::mfFree()") {
        deleted = 1;
        if (!calls) {
            DetachAndDestroy(&procedure);
            procedure = 0;
            procedureName = 0;
            CIdealObject::UnlinkAndDestroy();
        }
    } SHINE_UNGUARD
}
