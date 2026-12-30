#include "ideal_classes.h"
#include "entity_client.h"
#include "guard.h"

extern "C" {
extern float g_flServer_game_time;
extern CWorldEventHeap g_Ideal_ai_event_heap;
extern unsigned char g_byFastRandIndex;
extern float g_aFastRandTable256[];
extern unsigned g_aFastSqrtMantissaTable[];
void __cdecl WriteIdealDebugLogFileFormatted(CIdealWorld*, const char*, ...);
void* __cdecl memset(void*, int, unsigned);
double __cdecl fabs(double);
}
void FormatIdealObjectLogHeader(char*, IdealEventRecord*, const char*);
void ResetIdealDebugCounter10346278();
int g_nBotThinkDebugLine;

void CIdealWorld::ThinkIdealWorldFrame() {
    SHINE_GUARD("CIdeal_AI_World::mfMainProcedure") {
        if (!owner) return;
        ++debugFrame;
        ++framesSinceHeader;
        g_nBotThinkDebugLine = 1910;
        if (framesSinceHeader > 120) WriteBotIdealDebugLogHeader();
        AllocateIdealWorldTraceBuffer();
        ResetIdealDebugCounter10346278();
        g_nBotThinkDebugLine = 1914;
        ResetBotNavigationTargets();
        g_nBotThinkDebugLine = 1915;
        ResetBotNavigationFlags();
        g_nBotThinkDebugLine = 1916;
        ProcessIdealWorldEventsAndPerception();
        g_nBotThinkDebugLine = 1917;
        markedCount = 0;
        if (traceValid || directPath) DebugDrawBotNavigationMarkers();
        memset(markedNodes, 0, sizeof(markedNodes));
        int navigationPasses = lastThinkPass / 3 + 1;
        g_nBotThinkDebugLine = 1926;
        for (debugSubindex = 0; debugSubindex <= lastThinkPass; ++debugSubindex) {
            CIdealObjective* start = mainObjective;
            g_nBotThinkDebugLine = 1929;
            ResetIdealOperationPool();
            g_nBotThinkDebugLine = 1930;
            if (mainObjective) {
                g_nBotThinkDebugLine = 1932;
                mainObjective->RunAutorun();
            } else traceValid = -1;
            if (debugSubindex < navigationPasses) {
                g_nBotThinkDebugLine = 1937;
                StepBotNavigationPath();
            }
            if (traceValid && debugSubindex < navigationPasses && mainObjective) {
                CIdealObjective* previous;
                do {
                    previous = mainObjective;
                    if (!mainObjective) break;
                    g_nBotThinkDebugLine = 1948;
                    mainObjective->RunFrameProcedure();
                } while (mainObjective != previous);
                if (traceValid) {
                    g_nBotThinkDebugLine = 1954;
                    UpdateBotIdealNavigationAndCombat(mainObjective);
                }
            }
            g_nBotThinkDebugLine = 1958;
            ProcessIdealObjectActionQueue();
            g_nBotThinkDebugLine = 1959;
            RebuildIdealEventPriorityBuckets();
            g_nBotThinkDebugLine = 1960;
            RunIdealObjectThinkBucket(0);
            g_nBotThinkDebugLine = 1963;
            DumpIdealWorldStateDebug();
            g_nBotThinkDebugLine = 1964;
            eventHeap.PruneExpired();
            g_nBotThinkDebugLine = 1965;
            RunIdealObjectThinkBucket(2);
            g_nBotThinkDebugLine = 1966;
            UpdateIdealXDataEntries();
            g_nBotThinkDebugLine = 1967;
            RunIdealObjectThinkBucket(3);
            g_nBotThinkDebugLine = 1968;
            CountActiveIdealXDataByType();
            g_nBotThinkDebugLine = 1969;
            RunIdealObjectThinkBucket(4);
            g_nBotThinkDebugLine = 1970;
            RunIdealWorldSentences();
            g_nBotThinkDebugLine = 1971;
            RunIdealObjectThinkBucket(5);
            if (start == mainObjective && debugSubindex >= navigationPasses) break;
        }
        if (traceValid) CheckBotStuckAndJump();
        g_nBotThinkDebugLine = 1978;
        (this->*methods->updateMovementAndAim)();
        g_nBotThinkDebugLine = 1979;
        FlushIdealWorldDebugLogs();
        FreeIdealWorldTraceBuffer();
        FlushIdealDebugCounterLog();
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_nBotThinkDebugLine);
        g_pEngineHost->ReportContext("%s", owner->playerState->netName);
        throw;
    }
}

static inline void InsertEvent(ShineIntrusiveLink* link, ShineIntrusiveLink* before) {
    link->next = before;
    link->prev = before->prev;
    link->prev->next = link;
    link->next->prev = link;
}

static inline void ScoreEvent(CIdealWorld* world, IdealEventRecord* event) {
    float score = world->EvaluateIdealPerceptionScore(event);
    IdealEventSlot* slot = world->AllocateIdealEventSlot(score);
    if (!slot) return;
    slot->event = event;
    slot->expires = score;
    ShineIntrusiveLink* head = &world->eventList;
    ShineIntrusiveLink* p = world->eventList.next;
    while (true) {
        if (p == head) {
            InsertEvent(&slot->link, p);
            return;
        }
        if (((IdealEventSlot*)p)->expires <= score) {
            InsertEvent(&slot->link, p);
            return;
        }
        p = p->next;
    }
}

static inline float EventDistance(float* pos, float* center) {
    float delta[3];
    delta[0] = pos[0] - center[0];
    delta[1] = pos[1] - center[1];
    delta[2] = pos[2] - center[2];
    float distance = delta[0]*delta[0] + delta[1]*delta[1] + delta[2]*delta[2];
    unsigned bits = *(unsigned*)&distance;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return *(float*)&bits;
}

void CIdealWorld::ProcessIdealWorldEventsAndPerception() {
    float pos[3];
    pos[0] = owner->origin[0];
    pos[1] = owner->origin[1];
    pos[2] = owner->origin[2];
    ResetIdealEventAndBucketState();
    float scale = (GetIndexedClampedDigitFromAIString(3) + 1) * 0.2;
    ShineIntrusiveLink* head = &eventHeap.active;
    ShineIntrusiveLink* p = head->next;
    while (p != head) {
        IdealEventRecord* event = (IdealEventRecord*)((char*)p - 0x14);
        p = p->next;
        if (event->state) continue;
        if (event->paramA + event->createdAt < g_flServer_game_time) {
            if (!(event->extra54 & eventChannel)) {
                char text[512];
                FormatIdealObjectLogHeader(text, event, 0);
                WriteIdealDebugLogFileFormatted(this, "Lost event! %s\n", text);
            }
            continue;
        }
        ScoreEvent(this, event);
    }
    head = &g_Ideal_ai_event_heap.active;
    p = head->next;
    while (p != head) {
        IdealEventRecord* event = (IdealEventRecord*)((char*)p - 0x14);
        p = p->next;
        if (event->state || event->paramA + event->createdAt < g_flServer_game_time) continue;
        float radius = scale * event->rangeA;
        float x = pos[0] - event->center[0];
        if (fabs(x) > radius) continue;
        float y = pos[1] - event->center[1];
        if (fabs(y) > radius) continue;
        float z = pos[2] - event->center[2];
        if (fabs(z) > radius || x*x + y*y + z*z > radius*radius) continue;
        float distance = EventDistance(pos, event->center);
        float inner = event->rangeB / event->rangeA * radius * scale;
        if (inner > radius) inner = radius;
        if (distance > inner) {
            float draw = g_aFastRandTable256[g_byFastRandIndex++];
            if (draw < (distance - inner) / (radius - inner)) continue;
        }
        ScoreEvent(this, event);
    }
}
