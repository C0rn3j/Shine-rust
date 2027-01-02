#include "ideal_classes.h"
#include "ideal_operation_types.h"
#include "ideal_trace.h"
#include "bot_movement.h"
#include "class_metadata.h"
#include "entity_client.h"
#include "guard.h"

extern "C" {
extern NetworkCvar g_cvar_ai_write_bot_log, g_cvar_ai_sentence_logout, g_cvar_ai_ophistory;
extern NetworkCvar g_cvar_ai_objective_logout;
extern NetworkCvar g_cvar_ai_event_logout;
extern float g_flServer_game_time;
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl isdigit(int);
__declspec(dllimport) double __cdecl ceil(double);
unsigned __cdecl strlen(const char*);
void* __cdecl memset(void*, int, unsigned);
void __cdecl WriteIdealDebugLogFormatted(CIdealWorld*, const char*, ...);
void __cdecl WriteFormattedAIDebugLog(CIdealWorld*, const char*, ...);
}
void FormatIdealXDataDebugLine(char*, CIdealOperationEntry*);
void FormatIdealObjectLogHeader(char*, IdealEventRecord*, const char*);

// The overflow path in these traversals reverses sprintf's destination
// and format arguments, then deliberately faults before reporting the error.
#define PROTECT(obj) \
    if (++(obj)->calls > 30) { \
        char text[256]; \
        sprintf("CIdealObject %s(%i) CallCounter overflow", text, (obj)->name, (obj)->type); \
        ShineEngineHost* host = g_pEngineHost; \
        *(int*)0 = 100; \
        host->ErrorFormatted("CIdealObject CallCounter overflow!"); \
    }

#define UNPROTECT(obj) \
    if ((obj)->calls) --(obj)->calls; \
    if (!(obj)->calls && (obj)->deleted) { \
        if (g_cvar_ai_write_bot_log.integerValue) \
            (obj)->DebugMessage("mfUnProtect used at: %s\n", (obj)->name); \
        (obj)->UnlinkAndDestroy(); \
    }

static inline CIdealRule* RuleFromLink(ShineIntrusiveLink* link) {
    IdealBucketEntry* entry = (IdealBucketEntry*)((char*)link - 8);
    return (CIdealRule*)entry->subscription->owner;
}

static inline CIdealInstructionObject* InstructionFromLink(ShineIntrusiveLink* link) {
    IdealBucketEntry* entry = (IdealBucketEntry*)((char*)link - 8);
    return (CIdealInstructionObject*)entry->subscription->owner;
}

int g_idealEventLine;

// 0x100ccdf0: mfTreatEvents dispatches each record once per world channel.
void CIdealWorld::DumpIdealWorldStateDebug() {
    SHINE_GUARD("CIdeal_AI_World::mfTreatEvents") {
        for (int i = 0; i < eventCount; ++i) {
            if (!eventSlots[i].event || (eventSlots[i].event->extra54 & eventChannel)) continue;
            g_idealEventLine = 1787;
            eventSlots[i].event->extra54 |= eventChannel;
            g_idealEventLine = 1788;
            int type = eventSlots[i].event->type;
            g_idealEventLine = 1789;
            int subtype = eventSlots[i].event->subtype;
            g_idealEventLine = 1790;
            ShineIntrusiveLink* representative = events.Find(type, subtype);
            if (!representative) continue;
            if (g_cvar_ai_write_bot_log.integerValue && g_cvar_ai_event_logout.integerValue) {
                char text[2048];
                FormatIdealObjectLogHeader(text, eventSlots[i].event, 0);
                WriteIdealDebugLogFormatted(this, "Processing event: %s\n", text);
            }
            g_idealEventLine = 1799;
            eventSlots[i].event->ValidateEntities();
            CIdealInstructionObject* first = InstructionFromLink(representative);
            PROTECT(first)
            g_idealEventLine = 1803;
            first->Dispatch(eventSlots[i].event);
            IdealBucketEntry* entry = (IdealBucketEntry*)((char*)representative - 8);
            ShineIntrusiveLink* head = &entry->equal;
            ShineIntrusiveLink* link = head->next;
            if (link != head) {
                CIdealInstructionObject* next = InstructionFromLink(link);
                PROTECT(next)
            }
            int count = 0;
            while (link != head) {
                if (++count > 256) {
                    CIdealInstructionObject* obj = InstructionFromLink(link);
                    if (obj) { UNPROTECT(obj) }
                    break;
                }
                CIdealSubscriptionList*& subscription = ((IdealBucketEntry*)((char*)link - 8))->subscription;
                CIdealInstructionObject* current = (CIdealInstructionObject*)subscription->owner;
                if (!current->deleted) current->Dispatch(eventSlots[i].event);
                if (link->next != link) link = link->next;
                else link = head->next;
                if (link != head) {
                    CIdealInstructionObject* next = InstructionFromLink(link);
                    if (next) { PROTECT(next) }
                }
                CIdealInstructionObject* obj = (CIdealInstructionObject*)subscription->owner;
                UNPROTECT(obj)
            }
            UNPROTECT(first)
        }
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_idealEventLine);
        throw;
    }
}

#define RECORD_RULE(link) \
    history->input = operations[i].score; \
    history->rule = RuleFromLink(link)->name; \
    if (RuleFromLink(link)->parent) history->parent = RuleFromLink(link)->parent->name; \
    else history->parent = 0

#define PROTECT_NEXT_RULE \
    if (link != head) { \
        CIdealRule* next = RuleFromLink(link); \
        if (next) { PROTECT(next) } \
    }

void CIdealWorld::UpdateIdealXDataEntries() {
    ValidateOperations();
    for (int i = 0; i < operationCount; ++i) {
        if (operations[i].unused) continue;
        if (!operations[i].prototype) continue;
        ValidateOperation(&operations[i]);
        if (!operations[i].prototype) continue;
        int type = operations[i].prototype->objectType;
        int subtype = operations[i].prototype->subtype;
        ShineIntrusiveLink* firstLink = sentences.Find(type, subtype);
        if (!firstLink) continue;
        IdealBucketEntry* entry = (IdealBucketEntry*)((char*)firstLink - 8);
        if (!operations[i].target && operations[i].event) {
            ((IdealEventRecord*)operations[i].event)->ValidateEntities();
            operations[i].target = ((IdealEventRecord*)operations[i].event)->target;
            if (operations[i].target)
                operations[i].entityIndex = ((IdealEventRecord*)operations[i].event)->target->number;
        }
        IdealTraceEntry* history = 0;
        if (g_cvar_ai_ophistory.numericValue != 0) {
            IdealOperationSlot* slot = &operations[i];
            slot->history = AllocateIdealScratchEntry();
            history = operations[i].history;
            RECORD_RULE(firstLink);
        } else {
            operations[i].history = 0;
        }
        CIdealRule* first = RuleFromLink(firstLink);
        PROTECT(first)
        if (!first->deleted) first->Evaluate(&operations[i]);
        if (history) history->output = operations[i].score;

        ShineIntrusiveLink* head = &entry->equal;
        ShineIntrusiveLink* link = head->next;
        PROTECT_NEXT_RULE
        unsigned count = 0;
        while (link != head) {
            if (++count > 256) {
                CIdealRule* rule = RuleFromLink(link);
                if (rule) { UNPROTECT(rule) }
                break;
            }
            ValidateOperation(&operations[i]);
            if (!operations[i].prototype) {
                CIdealRule* rule = RuleFromLink(link);
                if (rule) { UNPROTECT(rule) }
                break;
            }
            if (g_cvar_ai_ophistory.numericValue != 0 && history) {
                history->next = AllocateIdealScratchEntry();
                history = history->next;
                if (history) { RECORD_RULE(link); }
            }
            CIdealRule* rule = RuleFromLink(link);
            if (!rule->deleted) rule->Evaluate(&operations[i]);
            if (history) history->output = operations[i].score;
            link = link->next;
            if (link == link->next || operations[i].inactive) {
                UNPROTECT(rule)
                break;
            }
            PROTECT_NEXT_RULE
            UNPROTECT(rule)
        }
        UNPROTECT(first)
    }
}
#undef RECORD_RULE
#undef PROTECT_NEXT_RULE

static inline IdealOperationSlot* ChildOperation(ShineIntrusiveLink* link) {
    return (IdealOperationSlot*)((char*)link - 0x2c);
}

void CIdealWorld::CountActiveIdealXDataByType() {
    struct Selection {
        IdealOperationSlot* op;
        bool found;
    } best[CIdealBucketTable::BucketCount];
    memset(best, 0, sizeof(best));
    int i;
    for (i = 0; i < operationCount; ++i) {
        if (operations[i].unused || !operations[i].prototype) continue;
        if (!(((CIdealSentence*)operations[i].prototype)->flags & CIdealSentence::AllowNegativeScore) &&
            operations[i].type != IdealOp::BestAnyScore && operations[i].score < 0)
            operations[i].inactive = 1;
        if (operations[i].inactive) continue;
        int type = operations[i].prototype->objectType;
        if (!best[type].found) {
            best[type].found = true;
            best[type].op = &operations[i];
        } else {
            float value = operations[i].score;
            float previous = best[type].op->score;
            if (value > previous) best[type].op = &operations[i];
        }
    }
    for (i = 0; i < operationCount; ++i) {
        if (operations[i].unused || !operations[i].prototype || operations[i].inactive) continue;
        if ((((CIdealSentence*)operations[i].prototype)->flags & CIdealSentence::RequireBestInCategory) &&
            best[operations[i].prototype->objectType].op != &operations[i])
            operations[i].inactive = 1;
    }
    for (i = 0; i < operationCount; ++i) {
        if (operations[i].unused || !operations[i].prototype || !operations[i].inactive) continue;
        if (operations[i].type == IdealOp::CascadeInactive) {
            ShineIntrusiveLink* head = &operations[i].child;
            // The original repeatedly reads head->next here.
            for (ShineIntrusiveLink* p = head->next; p != head; p = head->next)
                ChildOperation(p)->inactive = 1;
        }
    }
    for (i = 0; i < operationCount; ++i) {
        if (operations[i].unused || !operations[i].prototype || operations[i].inactive) continue;
        if (operations[i].type != IdealOp::BestNonnegative &&
            operations[i].type != IdealOp::BestAnyScore) continue;
        IdealOperationSlot* winner = &operations[i];
        float score = operations[i].score;
        ShineIntrusiveLink* head = &operations[i].child;
        ShineIntrusiveLink* p;
        for (p = operations[i].child.next; p != head; p = p->next) {
            IdealOperationSlot* child = ChildOperation(p);
            if (child->inactive) continue;
            float value = child->score;
            if (value > score) {
                score = value;
                winner = child;
            }
        }
        for (p = head->next; p != head; p = p->next)
            ChildOperation(p)->inactive = 1;
        if (operations[i].type == IdealOp::BestNonnegative && score < 0) continue;
        winner->inactive = 0;
    }
}

#define LOG_HISTORY(owner, slot) \
    if (g_cvar_ai_ophistory.numericValue != 0) { \
        IdealTraceEntry* h = (slot)->history; \
        if (h) \
            WriteFormattedAIDebugLog(owner, "  \xc8\xf1\xf2\xee\xf0\xe8\xff \xee\xf6\xe5\xed\xe8\xe2\xe0\xed\xe8\xff:\n"); \
        for (IdealTraceEntry* item = h; item; item = item->next) { \
            WriteFormattedAIDebugLog(owner, "In:%7.1f; Out:%7.1f; d:%7.1f; Rule: %s; Rule->Parent: %s\n", \
                                     item->input, item->output, item->output - item->input, item->rule, item->parent); \
        } \
    }

void CIdealWorld::RunIdealWorldSentences() {
    int i;
    for (i = 0; i < operationCount; ++i) {
        if (operations[i].unused) continue;
        ValidateOperation(&operations[i]);
        if (!operations[i].prototype || operations[i].inactive) continue;
        ((CIdealSentence*)operations[i].prototype)->operation = &operations[i];
        ((CIdealSentence*)operations[i].prototype)->RunSentence();
    }
    if (!g_cvar_ai_write_bot_log.integerValue || !g_cvar_ai_sentence_logout.integerValue ||
        g_cvar_ai_ophistory.numericValue == 0) return;
    char text[16000] = { g_szEmptyString[0] };
    for (i = 0; i < operationCount; ++i) {
        if (operations[i].unused && operations[i].prototype &&
            operations[i].child.next == &operations[i].child) {
            FormatIdealXDataDebugLine(text, &operations[i]);
            WriteIdealDebugLogFormatted(this,
                "\xce\xf2\xe1\xf0\xee\xf8\xe5\xed\xee \xe5\xe4\xe8\xed\xe8\xf7\xed\xee\xe5 "
                "\xef\xf0\xe5\xe4\xeb\xee\xe6\xe5\xed\xe8\xe5 :%s; Ty=%i; ST=%i; %s\n",
                operations[i].prototype->name, operations[i].prototype->objectType,
                operations[i].prototype->subtype, text);
            LOG_HISTORY(this, &operations[i])
        }
        if (operations[i].prototype || operations[i].world.next == &operations[i].world) continue;
        ShineIntrusiveLink* head = &operations[i].child;
        ShineIntrusiveLink* p;
        for (p = head->next; p != head; p = p->next) {
            IdealOperationSlot* child = ChildOperation(p);
            if (child->prototype && !child->inactive) goto nextOperation;
        }
        WriteFormattedAIDebugLog(this, "  ----------- \xee\xf2\xe1\xf0\xee\xf8\xe5\xed "
            "\xef\xe0\xea\xe5\xf2 \xef\xf0\xe5\xe4\xeb\xee\xe6\xe5\xed\xe8\xe9 -----------\n");
        {
            head = &operations[i].child;
            p = head->next;
            char shortText[2048] = { g_szEmptyString[0] };
            for (; p != head; p = p->next) {
                IdealOperationSlot* child = ChildOperation(p);
                if (!child->prototype) continue;
                FormatIdealXDataShortDebugLine(shortText, child);
                WriteFormattedAIDebugLog(this, " %10s: %s\n", child->prototype->name, shortText);
                LOG_HISTORY(this, child)
            }
        }
    nextOperation:;
    }
}

void CIdealSentence::RunSentence() {
    SHINE_GUARD("CIdeal_Sentence_Object::mfRunSentence") {
        if (++calls > 30) g_pEngineHost->ErrorFormatted("CIdealObject CallCounter overflow!");
        if (procedureName && procedure) {
            void* event = 0;
            if (operation) event = operation->event;
            if (g_cvar_ai_write_bot_log.integerValue && g_cvar_ai_sentence_logout.integerValue) {
                char text[16000] = { g_szEmptyString[0] };
                FormatIdealXDataDebugLine(text, operation);
                if (operation->type == IdealOp::BestNonnegative && operation->child.next != &operation->child) {
                    WriteIdealDebugLogFormatted(world, "Run sentence :%s; Ty=%i; ST=%i; %s\n",
                                                name, objectType, subtype, text);
                    LOG_HISTORY(world, (IdealOperationSlot*)operation)
                    WriteFormattedAIDebugLog(world, "  ----------- \xee\xf2\xe1\xf0\xee\xf8\xe5\xed\xed\xfb\xe5 "
                        "\xe0\xeb\xfc\xf2\xe5\xf0\xed\xe0\xf2\xe8\xe2\xfb -----------\n");
                    ShineIntrusiveLink* head = &operation->child;
                    ShineIntrusiveLink* p = head->next;
                    char shortText[2048] = { g_szEmptyString[0] };
                    int count = 0;
                    for (; p != head; p = p->next) {
                        IdealOperationSlot* child = ChildOperation(p);
                        if (!child->prototype) continue;
                        world->FormatIdealXDataShortDebugLine(shortText, child);
                        WriteFormattedAIDebugLog(world, " %10s: %s\n", child->prototype->name, shortText);
                        if (++count > 32) break;
                        LOG_HISTORY(world, child)
                    }
                    WriteFormattedAIDebugLog(world, "  ------------------------------------------------\n");
                } else {
                    WriteIdealDebugLogFormatted(world, "Run sentence :%s; Ty=%i; ST=%i; %s\n",
                                                name, objectType, subtype, text);
                    LOG_HISTORY(world, (IdealOperationSlot*)operation)
                }
            }
            procedure->Invoke(this, event);
            operation = 0;
        }
        if (calls) --calls;
        if (!calls && deleted) {
            if (g_cvar_ai_write_bot_log.integerValue)
                DebugMessage("mfUnProtect used at: %s (%s line %i)\n", name, functionName, 257);
            UnlinkAndDestroy();
        }
    } SHINE_UNGUARD
}
#undef LOG_HISTORY

int g_idealCheckLine;
int CIdealObjective::CheckCompletion() {
    SHINE_GUARD("CIdeal_Objective_Object::mfCheck") {
        PROTECT(this)
        int result = 0;
        if (check) {
            { CIdealObject* proc = check; PROTECT(proc) }
            g_idealCheckLine = 641;
            check->Invoke(this, 0);
            g_idealCheckLine = 642;
            result = check->result;
            if (result) {
                if (g_cvar_ai_write_bot_log.integerValue && g_cvar_ai_objective_logout.integerValue) {
                    if (check->text)
                        WriteIdealDebugLogFormatted(world, "Completion of the objective %s, result = %i (%s)\n",
                                                    name, result, check->text);
                    else
                        WriteIdealDebugLogFormatted(world, "Completion of the objective %s, result = %i\n", name, result);
                }
                CIdealObjective* goal = (CIdealObjective*)parentGoal;
                if (goal) {
                    g_idealCheckLine = 658;
                    ShineIntrusiveLink* head = &world->buckets[IdealKind::Objective];
                    g_idealCheckLine = 659;
                    CIdealObject* found = 0;
                    for (ShineIntrusiveLink* p = head->next; p != head;) {
                        found = (CIdealObject*)((char*)p - 0x20);
                        p = p->next;
                        if (found->deleted) continue;
                        if (found == goal) break;
                    }
                    if (found == goal && !goal->deleted) {
                        g_idealCheckLine = 673;
                        goal->RunActionStep(result, this);
                    }
                }
                deleted = 1;
                g_idealCheckLine = 677;
                UnlinkAndDestroy();
            }
            { CIdealObject* proc = check; UNPROTECT(proc) }
        }
        UNPROTECT(this)
        return result;
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_idealCheckLine);
        g_pEngineHost->ReportContext("%s", name);
        throw;
    }
}

static inline CIdealObject* ThinkObject(ShineIntrusiveLink* link) {
    return (CIdealObject*)((char*)link - 0x4c);
}

#define ADVANCE_THINK \
    if (link->next != link) link = link->next; \
    else link = head->next; \
    if (link != head) { PROTECT(ThinkObject(link)) }
#define RELEASE_THINK \
    obj->thinkList.Unlink(); \
    obj->thinkList.Reset(); \
    UNPROTECT(obj)

void CIdealWorld::RunIdealObjectThinkBucket(int type) {
    ShineIntrusiveLink* head = &priorities[type];
    ShineIntrusiveLink* link = head->next;
    if (link != head) { PROTECT(ThinkObject(link)) }
    int count = 0;
    while (link != head) {
        CIdealObject* obj = ThinkObject(link);
        if (++count > 512) {
            if (obj) { RELEASE_THINK }
            break;
        }
        if (obj->deleted) {
            ADVANCE_THINK
            RELEASE_THINK
            continue;
        }
        if (obj->nextThink <= g_flServer_game_time) obj->RunThink();
        ADVANCE_THINK
        RELEASE_THINK
    }
}

static inline CIdealObjective* ObjectiveFromLink(ShineIntrusiveLink* link) {
    return (CIdealObjective*)((char*)link - 0x20);
}

void CIdealWorld::SetIdealMainObjective(CIdealObjective* obj) {
    if (obj) {
        WriteIdealDebugLogFormatted(this, "Set As Main Objective %s\n", obj->name);
        obj->prevMainGoal = mainObjective;
    }
    mainObjective = obj;
    path.stuck = -1;
}

void CIdealWorld::UnlinkDestroyedBotObjective(CIdealObjective* removed) {
    if (removed == mainObjective) {
        path.stuck = -1;
#define INVALID_GOAL (!mainObjective || !IsIdealObjectActiveInBucket(mainObjective, 3) || \
                      mainObjective->deleted || mainObjective == removed || mainObjective->type != IdealKind::Objective)
        mainObjective = (CIdealObjective*)removed->prevMainGoal;
        if (INVALID_GOAL) {
            removed->prevMainGoal = 0;
            mainObjective = (CIdealObjective*)removed->prevGoal;
            if (INVALID_GOAL) {
                removed->prevGoal = 0;
                mainObjective = (CIdealObjective*)removed->parentGoal;
                if (INVALID_GOAL) {
                    removed->parentGoal = 0;
                    if (removed->bucketLink.prev != &buckets[IdealKind::Objective])
                        mainObjective = ObjectiveFromLink(removed->bucketLink.prev);
                    else if (removed->bucketLink.next != &buckets[IdealKind::Objective])
                        mainObjective = ObjectiveFromLink(removed->bucketLink.next);
                    if (mainObjective->deleted || !IsIdealObjectActiveInBucket(mainObjective, 3) ||
                        mainObjective == removed || mainObjective->type != IdealKind::Objective)
                        mainObjective = 0;
                }
            }
        }
#undef INVALID_GOAL
        if (mainObjective && (mainObjective->type != IdealKind::Objective || mainObjective->deleted)) {
            InitializeIdealDebugLogDirectory((int)"\xce\xf8\xe8\xe1\xea\xe0! \xc3\xeb\xe0\xe2\xed\xe0\xff \xf6\xe5\xeb\xfc - \xe2\xee\xee\xe1\xf9\xe5 \xed\xe5 \xf6\xe5\xeb\xfc!!!");
            mainObjective = 0;
        }
    } else if (mainObjective) {
        if (removed == mainObjective->prevMainGoal) mainObjective->prevMainGoal = 0;
        if (removed == mainObjective->prevGoal) mainObjective->prevGoal = 0;
    }
    ShineIntrusiveLink* head = &buckets[IdealKind::Objective];
    for (ShineIntrusiveLink* p = head->next; p != head;) {
        CIdealObjective* obj = ObjectiveFromLink(p);
        p = p->next;
        if (obj == removed) continue;
        if (obj->parentGoal == removed) obj->parentGoal = 0;
        if (obj->parent == removed) obj->parent = 0;
        if (obj->prevMainGoal == removed) obj->prevMainGoal = 0;
        if (obj->prevGoal == removed) obj->prevGoal = 0;
    }
}

void CIdealWorld::ProcessIdealObjectActionQueue() {
    ShineIntrusiveLink* head = &buckets[IdealKind::Objective];
    ShineIntrusiveLink* link = head->next;
    if (link != head) { PROTECT(ObjectiveFromLink(link)) }
    int count = 0;
    while (link != head) {
        CIdealObjective* obj = ObjectiveFromLink(link);
        if (++count > 256) {
            UNPROTECT(obj)
            break;
        }
        if (!obj->deleted) obj->CheckCompletion();
        link = link->next;
        if (link == link->next) {
            UNPROTECT(obj)
            break;
        }
        if (link != head) { PROTECT(ObjectiveFromLink(link)) }
        UNPROTECT(obj)
    }
}

static inline void AppendObjective(ShineIntrusiveLink* link, ShineIntrusiveLink* head) {
    link->next = head;
    link->prev = head->prev;
    link->prev->next = link;
    link->next->prev = link;
}

// Copy the main objective pointer by value so VC6 loads it before
// extracting the two signed priority fields.
struct IdealObjectiveRef {
    CIdealObjective* objective;
};

static inline IdealObjectiveRef ReadMainObjective(const CIdealWorld* world) {
    IdealObjectiveRef current = { world->mainObjective };
    return current;
}

CIdealObjective* CIdealWorld::AIFindOrCreateObjective(char* name, float priority, int mode, CIdealObject* parent) {
    ShineIntrusiveLink* head = &buckets[IdealKind::Objective];
    CIdealObjective* obj = 0;
    for (ShineIntrusiveLink* p = head->next; p != head; p = p->next) {
        CIdealObjective* candidate = ObjectiveFromLink(p);
        if (!_stricmp(candidate->name, name)) {
            obj = candidate;
            break;
        }
    }
    if (!obj) {
        obj = (CIdealObjective*)AllocateIdealObjectIndexedSlot(IdealKind::Objective);
        if (!obj) return 0;
        obj->name = name;
        if (!InitializeIdealObjectFromTemplate(obj)) {
            obj->UnlinkAndDestroy();
            WriteIdealDebugLogFormatted(this, "No template for objective %s\n", name);
            return 0;
        }
        PROTECT(obj)
        obj->LinkToTypeBucket();
        if (obj->deleted) {
            UNPROTECT(obj)
            return 0;
        }
        UNPROTECT(obj)
    }
    if (priority > 0) obj->priority = (int)priority;
    obj->deleted = 0;
    obj->bucketLink.Unlink();
    WriteIdealDebugLogFormatted(this, "Create objective %s (%i)\n", name, mode);
    obj->buildCounter = obj->inaccessibleCounter = 0;
    switch (mode) {
    case 0:
        AppendObjective(&obj->bucketLink, head);
        break;
    case 1:
        AppendObjective(&obj->bucketLink, head);
        if (obj->priority >= ReadMainObjective(this).objective->priority) {
            path.stuck = -1;
            mainObjective = obj;
            if (!parent) obj->prevMainGoal = mainObjective;
            else {
                obj->prevMainGoal = 0;
                obj->prevGoal = parent;
            }
        }
        break;
    case 2:
        AppendObjective(&obj->bucketLink, head);
        path.stuck = -1;
        if (!parent) obj->prevMainGoal = mainObjective;
        else {
            obj->prevMainGoal = 0;
            obj->prevGoal = parent;
        }
        mainObjective = obj;
        break;
    default:
        obj->bucketLink.InsertAfter(head);
        break;
    }
    if (parent) obj->parentGoal = parent;
    if (!IsIdealObjectActiveInBucket(obj->parentGoal, 3)) obj->parentGoal = 0;
    if (!IsIdealObjectActiveInBucket(obj->prevGoal, 3)) obj->prevGoal = 0;
    if (!IsIdealObjectActiveInBucket(obj->prevMainGoal, 3)) obj->prevMainGoal = 0;
    return obj;
}

#undef ADVANCE_THINK
#undef RELEASE_THINK
#undef PROTECT
#undef UNPROTECT

void CIdealWorld::ResetBotNavigationTargets() {
    allowedButtons = ~0u;
    aimTarget[0] = aimTarget[1] = aimTarget[2] = 0;
    evasionTarget[0] = evasionTarget[1] = evasionTarget[2] = 0;
    actionButtons = 0;
}

void CIdealWorld::ResetBotNavigationFlags() {
    using namespace BotMovement;
    field13ec = 0;
    // Advance the rocket-jump history before clearing this frame's request.
    controlFlags &= 0xff000001 | RocketJump | PreviousRocketJump | RocketJumpTwoFramesAgo;
    controlFlags = (controlFlags & ~RocketJumpTwoFramesAgo) | ((controlFlags & PreviousRocketJump) << 1);
    controlFlags = (controlFlags & ~(RocketJump | PreviousRocketJump)) | ((controlFlags & RocketJump) << 1);
}

bool CIdealWorld::MatchesBotSkillRanges(char* ranges) {
    if (!owner) return false;
    if (!ranges) return true;
    int length = strlen(ranges);
    int count = (int)ceil(length / 3.0);
    if (!count) return true;
    for (int i = 0; i < count; ++i) {
        int skill = GetIndexedClampedDigitFromAIString(i);
        int pos = 3 * i;
        if (pos > length - 1) return true;
        int low = isdigit(ranges[pos]) ? ranges[pos] - '0' : 0;
        int high = pos <= length - 2 && isdigit(ranges[pos+1]) ? ranges[pos+1] - '0' : 9;
        if (skill < low || skill > high) return false;
    }
    return true;
}

void CIdealWorld::DeleteIdenticalTemplates() {
    SHINE_GUARD("CIdeal_AI_World::mfDeleteIdenticalTemplates") {
        int i;
        for (i = 0; i < secondaryCount; ++i) {
            if (!secondary[i] || secondary[i]->deleted) continue;
            for (int j = i + 1; j < secondaryCount; ++j) {
                if (secondary[i]->type == secondary[j]->type &&
                    !_stricmp(secondary[i]->name, secondary[j]->name))
                    secondary[j]->deleted = 1;
            }
        }
        int removed = 0;
        for (i = 0; i < secondaryCount; ++i) {
            if (secondary[i] && secondary[i]->deleted) {
                secondary[i]->UnlinkAndDestroy();
                ++removed;
            }
        }
    } SHINE_UNGUARD
}
