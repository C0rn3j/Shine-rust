#include "ideal_classes.h"
#include "console_variables.h"
#include "guard.h"
#include "entity_client.h"
#include "world_events.h"
#include "startup.h"

extern "C" float g_flServer_game_time;
extern "C" NetworkCvar g_cvar_ai_write_bot_log;

// Keep the receiver expression live across callback and logging calls:
// sentence slots can be cleared or replaced during dispatch.
#define PROTECT(obj) \
    if (++(obj)->calls > 30) \
        g_pEngineHost->ErrorFormatted("CIdealObject CallCounter overflow!")
#define UNPROTECT(obj, context, line) \
    if ((obj)->calls) --(obj)->calls; \
    if (!(obj)->calls && (obj)->deleted) { \
        if (g_cvar_ai_write_bot_log.integerValue) \
            (obj)->DebugMessage("mfUnProtect used at: %s (%s line %i)\n", (obj)->name, context, line); \
        (obj)->UnlinkAndDestroy(); \
    }

static const char circumstanceContext[] = "unguarded";
static const char instructionContext[] = "unguarded";
static const char objectiveContext[] = "unguarded";
static const char procedureContext[] = "unguarded";
static const char ruleContext[] = "unguarded";

typedef void (__cdecl *IdealCallback)(CIdealObject*, void*, CIdealProcedure*);
void CIdealProcedure::Invoke(CIdealObject* caller, void* argument) {
    PROTECT(this);
    result = 0;
    text = 0;
    switch (procedureType) {
    case 1:
        if (resolved) ((IdealCallback)resolved)(caller, argument, this);
        break;
    }
    UNPROTECT(this, procedureContext, 49)
}

void CIdealCircumstance::Calculate() {
    PROTECT(this);
    if (calc) ((CIdealProcedure*)calc)->Invoke(this, 0);
    UNPROTECT(this, circumstanceContext, 172)
}

#define OBJECT_UNGUARD(detail) \
    catch (char* message) { throw message; } \
    catch (...) { \
        g_pEngineHost->ReportContext("%s", functionName); \
        g_pEngineHost->ReportContext("%s.%s", name, detail); \
        throw; \
    }

void CIdealObject::Init() {
    SHINE_GUARD("CIdealObject::mfInit") {
        PROTECT(this);
        if (initProcedure) ((CIdealProcedure*)initProcedure)->Invoke(this, 0);
        UNPROTECT(this, functionName, 985)
    } OBJECT_UNGUARD(world->strings[initName])
}

void CIdealObjective::RunFrameProcedure() {
    SHINE_GUARD("CIdeal_Objective_Object::mfGetTargetsFild") {
        PROTECT(this);
        if (getTargets) ((CIdealProcedure*)getTargets)->Invoke(this, 0);
        UNPROTECT(this, functionName, 322)
    } OBJECT_UNGUARD(getTargetsName)
}

void CIdealObjective::RunAutorun() {
    if (autorun) ((CIdealProcedure*)autorun)->Invoke(this, 0);
}

void CIdealObjective::RunActionStep(int command, void* data) {
    PROTECT(this);
    IdealEventRecord event;
    event.type = 27;
    event.subtype = 0;
    event.param = command;
    event.extraData = data;
    if (child) ((CIdealProcedure*)child)->Invoke(this, &event);
    event.extraData = 0; // The action borrows this buffer.
    UNPROTECT(this, objectiveContext, 390)
}

extern CServer g_server;
unsigned char __fastcall HashDwordByteSum(unsigned value);
static inline bool InServerBucket(CEntity* entity) {
    ShineIntrusiveLink* head = &g_server.objectBuckets[HashDwordByteSum((unsigned)entity)];
    for (ShineIntrusiveLink* p = head->next; p != head; p = p->next)
        if (entity == (CEntity*)((char*)p - 4)) return true;
    return false;
}

void CIdealObjective::ValidateEnemy() {
    CEntity* e = (CEntity*)enemy;
    if (e && (!InServerBucket(e) || e->number == -1 || !((CEntity*)enemy)->playerState))
        enemy = 0;
}

void CIdealObjective::ValidateItem() {
    CEntity* e = (CEntity*)item;
    if (e && (!InServerBucket(e) || e->number == -1))
        item = 0;
}

void CIdealObjective::RunEvent(void* event, CIdealInstructionObject*) {
    SHINE_GUARD("CIdeal_Objective_Object::mfProcessingEvent") {
        PROTECT(this);
        if (event) {
            if (eventEntry) ((CIdealProcedure*)eventEntry)->Invoke(this, event);
            UNPROTECT(this, functionName, 401)
        }
    } OBJECT_UNGUARD(eventName)
}

void CIdealRule::Evaluate(CIdealOperationEntry* candidate) {
    SHINE_GUARD("CIdeal_Rule_Object::mfProcessingSentence") {
        PROTECT(this);
        if (candidate) {
            operation = candidate;
            if (evaluation) ((CIdealProcedure*)evaluation)->Invoke(this, 0);
            UNPROTECT(this, functionName, 62)
        }
    } OBJECT_UNGUARD(evaluationName)
}

int g_idealThinkLine;
void CIdealObject::RunThink() {
    SHINE_GUARD("CIdealObject::mfRunThink") {
        PROTECT(this);
        g_idealThinkLine = 590;
        queue.Unlink();
        g_idealThinkLine = 591;
        queue.Reset();
        if (nextThink <= 0 || !thinkProcedure || deleted) {
            UNPROTECT(this, functionName, 596)
            return;
        }
        if (nextThink > g_flServer_game_time) {
            g_idealThinkLine = 601;
            world->InsertIdealObjectThinkNodeSorted(this);
            UNPROTECT(this, functionName, 602)
            return;
        }
        nextThink = 0;
        g_idealThinkLine = 606;
        ((CIdealProcedure*)thinkProcedure)->Invoke(this, 0);
        if (!deleted && nextThink > 0) {
            g_idealThinkLine = 609;
            world->InsertIdealObjectThinkNodeSorted(this);
        }
        UNPROTECT(this, functionName, 611)
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_idealThinkLine);
        g_pEngineHost->ReportContext("%s.%s", name, world->strings[thinkName]);
        throw;
    }
}

void CIdealInstructionObject::Dispatch(void* event) {
    PROTECT(this);
    if (parent && parent->type == IdealKind::Objective)
        ((CIdealObjective*)parent)->RunEvent(event, this);
    for (int i = 0; i < 4; ++i)
        if (sentenceNames[i] && sentences[i])
            ((CIdealSentence*)sentences[i])->QueueOperation(event, this, &world->pendingOps);
    UNPROTECT(this, instructionContext, 98)
}

void CIdealInstructionObject::Slot70() {
    for (int i = 0; i < 4; ++i) {
        if (sentenceNames[i]) {
            sentences[i] = world->AllocateIdealObjectIndexedSlot(2);
            if (sentences[i]) {
                sentences[i]->name = world->strings[sentenceNames[i]];
                world->InitializeIdealObjectFromTemplate(sentences[i]);
                PROTECT(sentences[i]);
                sentences[i]->LinkToTypeBucket();
                if (sentences[i] && sentences[i]->deleted) {
                    UNPROTECT(sentences[i], instructionContext, 180)
                    sentences[i] = 0;
                } else if (sentences[i]) {
                    UNPROTECT(sentences[i], instructionContext, 185)
                    sentences[i]->parent = this;
                }
            }
        }
    }
}

void CIdealObjective::Slot70() {
    for (int i = 0; i < 6; ++i) {
        if (instructionNames[i]) {
            instructions[i] = world->AllocateIdealObjectIndexedSlot(1);
            if (instructions[i]) {
                instructions[i]->name = world->strings[instructionNames[i]];
                world->InitializeIdealObjectFromTemplate(instructions[i]);
                instructions[i]->parent = this;
                PROTECT(instructions[i]);
                instructions[i]->LinkToTypeBucket();
                if (instructions[i] && instructions[i]->deleted) {
                    UNPROTECT(instructions[i], objectiveContext, 154)
                    instructions[i] = 0;
                } else if (instructions[i]) {
                    instructions[i]->parent = this;
                    UNPROTECT(instructions[i], objectiveContext, 160)
                }
                instructionCount = i + 1;
            }
        }
    }
    for (i = 0; i < 4; ++i) {
        if (ruleNames[i]) {
            rules[i] = world->AllocateIdealObjectIndexedSlot(4);
            if (rules[i]) {
                rules[i]->name = world->strings[ruleNames[i]];
                world->InitializeIdealObjectFromTemplate(rules[i]);
                PROTECT(rules[i]);
                rules[i]->LinkToTypeBucket();
                if (rules[i] && rules[i]->deleted) {
                    UNPROTECT(rules[i], objectiveContext, 181)
                    rules[i] = 0;
                } else if (rules[i]) {
                    rules[i]->parent = this;
                    UNPROTECT(rules[i], objectiveContext, 187)
                    ruleCount = i + 1;
                }
            }
        }
    }
    for (i = 0; i < 4; ++i) {
        if (circumstanceNames[i]) {
            CIdealObject* obj = world->FindIdealObjectByName(world->strings[circumstanceNames[i]], 0, 5);
            if (!obj) {
                circumstances[i] = world->AllocateIdealObjectIndexedSlot(5);
                if (!circumstances[i]) continue;
                circumstances[i]->name = world->strings[circumstanceNames[i]];
                world->InitializeIdealObjectFromTemplate(circumstances[i]);
                PROTECT(circumstances[i]);
                circumstances[i]->LinkToTypeBucket();
                if (circumstances[i] && circumstances[i]->deleted) {
                    UNPROTECT(circumstances[i], objectiveContext, 211)
                    circumstances[i] = 0;
                } else if (circumstances[i]) {
                    UNPROTECT(circumstances[i], objectiveContext, 216)
                    circumstances[i]->parent = this;
                }
            } else {
                circumstances[i] = obj;
            }
            circumstanceCount = i + 1;
        }
    }
}

extern "C" CEntity** g_ppServer_entities;

void CIdealSentence::QueueOperation(void* event, CIdealInstructionObject*, ShineIntrusiveLink* head) {
    SHINE_GUARD("CIdeal_Sentence_Object::mfPutChildsPossibleOperation") {
        operation = 0;
        CIdealOperationEntry* op = world->CreateIdealOperationEntry(event, this, 0, 3, 0, 0, 0, 0, 0);
        if (op) {
            op->child.InsertAfter(head);
            IdealEventRecord* record = (IdealEventRecord*)event;
            if (record->target) {
                CEntity* entity = g_ppServer_entities[record->targetNumber];
                if (entity == record->target && !entity->removedOrInvalid &&
                    entity->entityType == record->targetType) {
                    op->target = record->target;
                    op->entityIndex = record->target->number;
                }
            }
        }
    } SHINE_UNGUARD
}

#define REGISTER_EVENTS(table) \
    PrepareSubscriptions(); \
    for (int i = 0; i < 6; ++i) world->table.Insert(&subscriptions[i])

void CIdealInstructionObject::Slot18(int directory) {
    PROTECT(this);
    CIdealObject::Slot18(directory);
    if (!isTemplate) {
        REGISTER_EVENTS(events);
    }
    UNPROTECT(this, instructionContext, 377)
}

void CIdealRule::Slot18(int directory) {
    PROTECT(this);
    CIdealObject::Slot18(directory);
    if (!isTemplate) {
        REGISTER_EVENTS(sentences);
    }
    UNPROTECT(this, ruleContext, 272)
}

#define FIND_CALLBACKS() \
    initProcedure = world->FindOrCreateNamedAIProcedure(world->strings[initName], this); \
    thinkProcedure = world->FindOrCreateNamedAIProcedure(world->strings[thinkName], this)
#define START_THINKING() \
    if (thinkProcedure && thinkName) { \
        queue.InsertAfter(&world->pending); \
        nextThink = g_flServer_game_time + 0.1; \
    }

void CIdealInstructionObject::LinkToTypeBucket() {
    PROTECT(this);
    REGISTER_EVENTS(events);
    FIND_CALLBACKS();
    START_THINKING()
    Slot70();
    bucketLink.InsertAfter(&world->buckets[IdealKind::Instruction]);
    Init();
    UNPROTECT(this, instructionContext, 221)
}

void CIdealRule::LinkToTypeBucket() {
    PROTECT(this);
    evaluation = world->FindOrCreateNamedAIProcedure(evaluationName, this);
    REGISTER_EVENTS(sentences);
    FIND_CALLBACKS();
    START_THINKING()
    Slot70();
    bucketLink.InsertAfter(&world->buckets[IdealKind::Rule]);
    Init();
    UNPROTECT(this, ruleContext, 133)
}

void CIdealSentence::LinkToTypeBucket() {
    SHINE_GUARD("CIdeal_Sentence_Object::mfSetup") {
        PROTECT(this);
        procedure = world->FindOrCreateNamedAIProcedure(procedureName, this);
        FIND_CALLBACKS();
        START_THINKING()
        Slot70();
        bucketLink.InsertAfter(&world->buckets[IdealKind::Sentence]);
        Init();
        UNPROTECT(this, functionName, 133)
    } SHINE_UNGUARD
}

#define REGISTER_HASH() \
    int hashKey = key; \
    unsigned char* bytes = (unsigned char*)&hashKey; \
    if (!(options & 1)) { \
        unsigned char slot = type + mode + bytes[0] + bytes[1] + bytes[2] + bytes[3]; \
        world->hashSlots[slot] = index; \
    }

void CIdealProcedure::LinkToTypeBucket() {
    PROTECT(this);
    if (type < IdealKind::Count)
        bucketLink.InsertAfter(&world->buckets[type]);
    FIND_CALLBACKS();
    START_THINKING()
    Init();
    REGISTER_HASH()
    UNPROTECT(this, procedureContext, 125)
}

void CIdealCircumstance::LinkToTypeBucket() {
    PROTECT(this);
    if (!blockCount) blockCount = 6;
    else if (blockCount == 31) blockCount = 0;
    initProcedure = world->FindOrCreateNamedAIProcedure(world->strings[initName], this);
    calc = world->FindOrCreateNamedAIProcedure(calcName, this);
    thinkProcedure = world->FindOrCreateNamedAIProcedure(world->strings[thinkName], this);
    START_THINKING()
    lastTime = g_flServer_game_time - minPause - 1;
    bucketLink.InsertAfter(&world->buckets[IdealKind::Circumstance]);
    Init();
    REGISTER_HASH()
    UNPROTECT(this, circumstanceContext, 198)
}

void CIdealObjective::LinkToTypeBucket() {
    PROTECT(this);
    if (!blockCount) blockCount = 2;
    else if (blockCount == 31) blockCount = 0;
    Slot70();
    initProcedure = world->FindOrCreateNamedAIProcedure(world->strings[initName], this);
    getTargets = world->FindOrCreateNamedAIProcedure(world->strings[getTargetsName], this);
    autorun = world->FindOrCreateNamedAIProcedure(world->strings[autorunName], this);
    check = world->FindOrCreateNamedAIProcedure(checkName, this);
    thinkProcedure = world->FindOrCreateNamedAIProcedure(world->strings[thinkName], this);
    child = world->FindOrCreateNamedAIProcedure(world->strings[childName], this);
    eventEntry = world->FindOrCreateNamedAIProcedure(world->strings[eventName], this);
    START_THINKING()
    if (!world->mainObjective) world->mainObjective = this;
    bucketLink.InsertAfter(&world->buckets[IdealKind::Objective]);
    Init();
    REGISTER_HASH()
    UNPROTECT(this, objectiveContext, 362)
}

static const char objectContext[] = "unguarded";
extern "C" {
extern NetworkCvar g_cvar_ai_write_bot_errors;
void __cdecl WriteIdealDebugLogFormatted(CIdealWorld*, const char*, ...);
void __cdecl WriteIdealDebugLogFileFormatted(CIdealWorld*, const char*, ...);
}

void CIdealObject::AttachEntity(CEntity* entity) {
    key = (int)entity;
    if (entity && (!InServerBucket(entity) || entity->number == -1)) {
        key = 0;
        return;
    }
    if (entity) {
        attachedId = entity->uniqueId;
        entityIndex = entity->number;
    }
}

CIdealObject* CIdealObject::BuildCircumstanceChain(char* name) {
    CIdealObject* first = world->FindIdealOperationByNameAndType(name, 0, 5);
    if (!first) return 0;
    first->chain = 0;
    CIdealObject* p = first;
    while (p) {
        p->chain = world->FindIdealObjectInPoolByName(5, name, 0, p);
        p = p->chain;
    }
    return first;
}

CIdealObject* CIdealObject::GetSentence(char* name) {
    CIdealObject* obj = LookupIdealObjectInBucket(name, 0, 2, true);
    if (!obj) {
        obj = world->AllocateIdealObjectIndexedSlot(2);
        if (!obj) return 0;
        obj->name = name;
        if (!world->InitializeIdealObjectFromTemplate(obj)) {
            obj->UnlinkAndDestroy();
            return 0;
        }
        PROTECT(obj);
        obj->LinkToTypeBucket();
        if (obj->deleted) {
            UNPROTECT(obj, objectContext, 752)
            return 0;
        }
        UNPROTECT(obj, objectContext, 755)
    }
    return obj->deleted ? 0 : obj;
}

CIdealObject* CIdealObject::GetCircumstance(char* name, CEntity* entity) {
    CIdealObject* obj = LookupIdealObjectInBucket(name, (int)entity, 5, true);
    if (!obj) {
        obj = world->AllocateIdealObjectIndexedSlot(5);
        if (!obj) return 0;
        obj->name = name;
        if (!world->InitializeIdealObjectFromTemplate(obj)) {
            obj->UnlinkAndDestroy();
            return 0;
        }
        obj->AttachEntity(entity);
        PROTECT(obj);
        obj->LinkToTypeBucket();
        if (obj->deleted) {
            UNPROTECT(obj, objectContext, 680)
            return 0;
        }
        UNPROTECT(obj, objectContext, 683)
    }
    PROTECT(obj);
    ((CIdealCircumstance*)obj)->UpdateIdealObjectCachedScore();
    if (obj->deleted) {
        if (g_cvar_ai_write_bot_log.integerValue || g_cvar_ai_write_bot_errors.integerValue) {
            char subject[256], caller[256];
            obj->FormatDebugDescription(subject);
            FormatDebugDescription(caller);
            const char* message = "Deleting of circumstance in the mfGetCircumstance function: Circumstance=%s, obj=0x%p; called from %s\n";
            WriteIdealDebugLogFormatted(world, message, subject, entity, caller);
            WriteIdealDebugLogFileFormatted(world, message, subject, entity, caller);
        }
        UNPROTECT(obj, objectContext, 698)
        return 0;
    }
    UNPROTECT(obj, objectContext, 701)
    if (entity && (int)entity != obj->key) return 0;
    return obj;
}

extern "C" double __cdecl fabs(double);
#pragma intrinsic(fabs)

static inline bool MovedBeyond(float* prev, float* now, float threshold) {
    float x = prev[0] - now[0];
    if (fabs(x) > threshold) return true;
    float y = prev[1] - now[1];
    if (fabs(y) > threshold) return true;
    float z = prev[2] - now[2];
    if (fabs(z) > threshold) return true;
    return x*x + y*y + z*z > threshold * threshold;
}

float CIdealCircumstance::UpdateIdealObjectCachedScore() {
    if (lastTime == g_flServer_game_time) return lastValue;
    if (key) {
        CEntity* e = g_ppServer_entities[entityIndex];
        if (!e || e->uniqueId != attachedId || e->removedOrInvalid) key = 0;
    }
    if (recalcFlags & 0x20) {
        float* pos = world->owner->origin;
        if (fabs(lastPosition[0] - pos[0]) > 0.031 || fabs(lastPosition[1] - pos[1]) > 0.031 ||
            fabs(lastPosition[2] - pos[2]) > 0.031) goto recalculate;
    }
    if ((recalcFlags & 1) && g_flServer_game_time - lastTime > minPause) goto recalculate;
    if ((recalcFlags & 2) && MovedBeyond(lastPosition, world->owner->origin, minDistance)) goto recalculate;
    if (recalcFlags & 0x1800) {
        float delta[3];
        delta[0] = lastAngles[0] - world->owner->playerState->viewAngles[0];
        delta[1] = lastAngles[1] - world->owner->playerState->viewAngles[1];
        delta[2] = lastAngles[2] - world->owner->playerState->viewAngles[2];
        for (int i = 0; i < 3; ++i) {
            if (delta[i] < -180) delta[i] += 360;
            else if (delta[i] > 180) delta[i] -= 360;
        }
        float change = delta[0]*delta[0] + delta[1]*delta[1] + delta[2]*delta[2];
        if (change > minAngle * minAngle || ((recalcFlags & 0x1000) && change > 0)) goto recalculate;
    }
    if ((recalcFlags & 0x2000) && key && MovedBeyond(lastAttached, ((CEntity*)key)->origin, minDistance))
        goto recalculate;
    return lastValue;
recalculate:
    PROTECT(this);
    Calculate();
    lastPosition[0] = world->owner->origin[0];
    lastPosition[1] = world->owner->origin[1];
    lastPosition[2] = world->owner->origin[2];
    lastAngles[0] = world->owner->playerState->viewAngles[0];
    lastAngles[1] = world->owner->playerState->viewAngles[1];
    lastAngles[2] = world->owner->playerState->viewAngles[2];
    if (key) {
        lastAttached[0] = ((CEntity*)key)->origin[0];
        lastAttached[1] = ((CEntity*)key)->origin[1];
        lastAttached[2] = ((CEntity*)key)->origin[2];
    }
    lastTime = g_flServer_game_time;
    UNPROTECT(this, circumstanceContext, 115)
    return lastValue;
}

extern "C" {
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
__declspec(dllimport) char* __cdecl strstr(const char*, const char*);
__declspec(dllimport) char* __cdecl _strlwr(char*);
}

static const char worldSpawnContext[] = "unguarded";

static inline void LoadWorldSpawnInclude(CIdealWorld* world, char* filename) {
    for (int i = 0; i < world->objectCount; ++i) {
        CIdealObject* obj = world->objects[i];
        if (obj && !obj->deleted && obj->type == IdealKind::WorldSpawn) return;
    }
    for (i = 0; i < world->secondaryCount; ++i) {
        CIdealObject* obj = world->secondary[i];
        if (obj && !obj->deleted && obj->type == IdealKind::WorldSpawn) return;
    }
    world->LoadBotIdealScriptFile(filename);
}

void CIdealWorldSpawn::LinkToTypeBucket() {
    PROTECT(this);
    if (botName) strcpy(world->owner->playerState->netName, botName);
    if (channelCapacity > 0) world->channelCapacity = channelCapacity;
    if (model && !world->owner->playerState->modelName[0]) {
        _strlwr(model);
        if (!strstr(model, "players/") && !strstr(model, "players\\")) {
            strcpy(world->owner->playerState->modelName, "players/");
            strcat(world->owner->playerState->modelName, model);
        } else {
            strncpy(world->owner->playerState->modelName, model, 63);
        }
        if (!strstr(world->owner->playerState->modelName, ".smd"))
            strcat(world->owner->playerState->modelName, ".smd");
    }
    if (include) LoadWorldSpawnInclude(world, include);
    UnlinkAndDestroy();
    UNPROTECT(this, worldSpawnContext, 96)
}
