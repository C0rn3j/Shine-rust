#include "ideal_object.h"
#include "bot_movement.h"
#include "console_variables.h"

extern "C" {
extern NetworkCvar g_cvar_pl_maxspeed;
extern CWorldEventHeap g_Ideal_ai_event_heap;
void* __cdecl memset(void*, int, unsigned);
}
#pragma intrinsic(memset)

CIdealWorld::CIdealWorld() {
    log = 0;
    log2 = 0;
    outputFile = 0;
    stringCount = 1;
    strings[0] = 0;
    field04 = 0;
    traceCount = 0;
    trace = 0;
    motionFlags &= ~BotMovement::AirLatch;
    memset(pages, 0, sizeof(pages));
    markedCount = 0;
    for (int k = 0; k < 32; ++k) markedNodes[k] = 0;
    visibleWaypoints.origin = 0;
    visibleWaypoints.count = visibleWaypoints.field04 = 0;
    standingChecks.nodes[0] = standingChecks.nodes[1] = standingChecks.nodes[2] = standingChecks.nodes[3] = 0;
    standingChecks.results[0] = standingChecks.results[1] = standingChecks.results[2] = standingChecks.results[3] = 0;
    standingChecks.count = 0;
    standingChecks.time = 0;
    tracePage = 1;
    traceLines = 0;
    debugSubindex = 0;
    lastThinkPass = 0;
    debugFrame = 0;
    searchExpansions = 0;
    landingGeneration = -212;
    motionFlags &= ~7;
    landingVelocity = 0;
    predictedWaypoint = 0;
    motionFlags &= ~BotMovement::Airborne;
    operationTraceCount = 0;
    eventChannel = 0;
    controlFlags = (controlFlags & ~0x20) | 0xe;
    field13ec = 0;
    actionButtons = 0;
    allowedButtons = ~0u;
    maxSpeed = (float)g_cvar_pl_maxspeed.integerValue;
    controlFlags = (controlFlags & 0xff0ffe3e) | 0x210;
    headRotation[0] = headRotation[1] = headRotation[2] = 0;
    headAngles[0] = headAngles[1] = headAngles[2] = 0;
    headAnglePause = 1;
    nextHeadAngleTime = 0;
    aimTarget[0] = aimTarget[1] = aimTarget[2] = 0;
    evasionTarget[0] = evasionTarget[1] = evasionTarget[2] = 0;
    for (int i = 0; i < 64; ++i) {
        eventSlots[i].link.Reset();
        eventSlots[i].event = 0;
    }
    eventList.Reset();
    eventHeap.Initialize(32);
    input.InitializeClientVariableBatchAndRecords();
    mainObjective = 0;
    owner = 0;
    aiFile = 0;
    fovExtension = 0;
    awaitedEvent = 0;
    channelCapacity = 100;
    nextObjectId = 100;
    freeCount = 0;
    objectCount = 0;
    freeTemplateCount = 0;
    secondaryCount = 0;
    usedOperations = 0;
    pending.Reset();
    for (i = 0; i < IdealKind::Count; ++i) {
        buckets[i].Reset();
        templates[i].Reset();
    }
    for (i = 0; i < 6; ++i) priorities[i].Reset();
    path.stuck = -1;
    for (i = 0; i < 256; ++i) {
        hashSlots[i] = 511;
        templateHashSlots[i] = 511;
    }
}

CIdealWorld::~CIdealWorld() {
    CloseIdealWorldLogFiles();
    for (int i = 0; i < objectCount; ++i) {
        if (objects[i]) {
            delete objects[i];
            objects[i] = 0;
        }
    }
    for (i = 0; i < secondaryCount; ++i) {
        if (secondary[i]) {
            delete secondary[i];
            secondary[i] = 0;
        }
    }
    if (eventChannel) g_Ideal_ai_event_heap.ReleaseChannel(eventChannel);
    for (i = 0; i < 64; ++i) {
        if (pages[i]) {
            delete pages[i];
            pages[i] = 0;
        }
    }
}
