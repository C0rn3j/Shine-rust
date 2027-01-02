#include "game_flags.h"
#include "server_services.h"
#include "server_movement.h"
#include "server_waypoints.h"
#include "mover_types.h"
#include "mover_think.h"
#include "crane.h"
#include "mover_spawn_flags.h"

extern CReferenceMap g_sBotWaypointGraph;
extern "C" {
extern ShineIntrusiveLink g_moverList;
extern double g_dEngine_frame_delta_sec;
extern NetworkCvar g_cvar_usedefaultMGMsounds, g_cvar_DefaultDoorRunSound;
extern NetworkCvar g_cvar_DefaultDoorStopSound, g_cvar_DefaultDoorStartSound;
extern NetworkCvar g_cvar_DefaultDoorStaiSound, g_cvar_DefaultDoorBlockSound;
void __cdecl TeamControlPointThink(CEntity*);
void __cdecl FastAnglesToForwardVector(float*, float*);
int __cdecl KillEntitiesInTeleporterBox(CEntity*);
char* __cdecl FormatVector3IntToRingBuffer(float*);
CEntity* __cdecl PickRandomEntityByTargetName(char*);
void __cdecl TriggerTargetEntitiesUse(CEntity*, CEntity*);
void __cdecl ServerQueueClientFormattedMessage14(CServer*, CClient*, char*, ...);
__declspec(dllimport) int __cdecl rand();
int __cdecl strcmp(const char*, const char*);
__declspec(dllimport) char* __cdecl strstr(const char*, const char*);
double __cdecl sqrt(double);
double __cdecl log(double);
double __cdecl fabs(double);
#pragma intrinsic(sqrt, log, fabs)
}
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);
void NormalizeThreeAngles(float*);

static inline float DotMover(const float* a, const float* b) {
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

static inline void MoverVelocity(const float* dir, float rate, float* v) {
    v[0] = dir[0] * rate;
    v[1] = dir[1] * rate;
    v[2] = dir[2] * rate;
}

static inline void ReverseMover(float* v) {
    v[0] = -v[0];
    v[1] = -v[1];
    v[2] = -v[2];
}

int CSMGMCranObject::KranMoveTowardDestination(int mode) {
    float delta[3];
    delta[0] = finalPosition[0] - origin[0];
    delta[1] = finalPosition[1] - origin[1];
    delta[2] = finalPosition[2] - origin[2];
    float length = (float)sqrt(DotMover(delta, delta));
    totalTravel = length;
    if (!length || stepPending) {
        MoveLinearMoverAndAttachedChildren();
        nextThinkTime = g_flServer_game_time + 0.1;
        stepPending = 0;
        return 0;
    }
    float rate =
        (float)sqrt(velocity[0] * velocity[0] + velocity[1] * velocity[1] + velocity[2] * velocity[2]);
    int direction = DotMover(delta, velocity) < 0 ? -1 : 0;
    int steps = (int)(length / (rate * 0.1));
    if (steps >= 1.0 && !direction) {
        nextThinkTime = g_flServer_game_time + 0.1;
        return 1;
    }
    if (!mode) {
        MoverVelocity(travelDirection, acceleration, velocity);
        nextThinkTime = g_flServer_game_time + totalTravel / acceleration;
        if (direction == -1) {
            ReverseMover(velocity);
            return -1;
        }
    } else {
        stepPending = 1;
        MoverVelocity(travelDirection, length * 10.0, velocity);
        if (direction == -1) {
            ReverseMover(velocity);
            nextThinkTime = g_flServer_game_time + 0.1;
            return -1;
        }
        nextThinkTime = g_flServer_game_time + 0.1;
    }
    return 2;
}

static inline void SetEndpoint(float* start, float travel, float* dir, float* end) {
    end[0] = start[0] + travel * dir[0];
    end[1] = start[1] + travel * dir[1];
    end[2] = start[2] + travel * dir[2];
}

void CSMGMButtonObject::OnSpawn() {
    if (runSound)
        g_serverServices.ServerPrecacheSound(runSound);
    if (stopSound)
        g_serverServices.ServerPrecacheSound(stopSound);
    if (startSound)
        g_serverServices.ServerPrecacheSound(startSound);
    if (idleSound)
        g_serverServices.ServerPrecacheSound(idleSound);
    if (lockedSound)
        g_serverServices.ServerPrecacheSound(lockedSound);
    if (idleSound) {
        loopSound = g_serverServices.ServerFindOrPrecacheSoundIndex(idleSound);
        lightStyle = 255;
    }
    moverLink.InsertAfter(&g_moverList);
    FastAnglesToForwardVector(angles, moveDirection);
    movementType = 12;
    solidType = 4;
    ServerObjectSetModelByName(model);
    if (!speed)
        speed = 40;
    if (!speedUp)
        speedUp = speed;
    if (!deceleration)
        deceleration = speed;
    if (!damage)
        damage = 3;
    if (!lipKey)
        lipKey = 4;
    pos1[0] = origin[0];
    pos1[1] = origin[1];
    pos1[2] = origin[2];
    float axis[3], span[3];
    axis[0] = fabs(moveDirection[0]);
    axis[1] = fabs(moveDirection[1]);
    axis[2] = fabs(moveDirection[2]);
    span[0] = maxs[0] - mins[0];
    span[1] = maxs[1] - mins[1];
    span[2] = maxs[2] - mins[2];
    float travel = DotMover(axis, span) - lipKey;
    SetEndpoint(pos1, travel, moveDirection, pos2);
    if (health) {
        die = (void(__cdecl*)(void*, void*, void*, void*, void*))ButtonKilledCallback;
        maxHealth = health;
        takeDamage = 1;
    }
    moveState = Mover::Bottom;
    acceleration = speed;
    wait = damage;
    angles1[0] = angles[0];
    angles1[1] = angles[1];
    angles1[2] = angles[2];
    angles2[0] = angles[0];
    angles2[1] = angles[1];
    angles2[2] = angles[2];
    LinkToWorld();
}

void CSMGMDoorObject::OnSpawn() {
    if (runSound) {
        if (!_stricmp(runSound, "none"))
            runSound = 0;
        else
            g_serverServices.ServerPrecacheSound(runSound);
    } else if (g_cvar_usedefaultMGMsounds.integerValue) {
        char* fallback = g_cvar_DefaultDoorRunSound.stringValue;
        runSound = fallback;
        if (fallback && *fallback)
            g_serverServices.ServerPrecacheSound(fallback);
        else
            runSound = 0;
    }
    if (stopSound) {
        if (!_stricmp(stopSound, "none"))
            stopSound = 0;
        else
            g_serverServices.ServerPrecacheSound(stopSound);
    } else if (g_cvar_usedefaultMGMsounds.integerValue) {
        char* fallback = g_cvar_DefaultDoorStopSound.stringValue;
        stopSound = fallback;
        if (fallback && *fallback)
            g_serverServices.ServerPrecacheSound(fallback);
        else
            stopSound = 0;
    }
    if (startSound) {
        if (!_stricmp(startSound, "none"))
            startSound = 0;
        else
            g_serverServices.ServerPrecacheSound(startSound);
    } else if (g_cvar_usedefaultMGMsounds.integerValue) {
        char* fallback = g_cvar_DefaultDoorStartSound.stringValue;
        startSound = fallback;
        if (fallback && *fallback)
            g_serverServices.ServerPrecacheSound(fallback);
        else
            startSound = 0;
    }
    if (idleSound) {
        if (!_stricmp(idleSound, "none"))
            idleSound = 0;
        else
            g_serverServices.ServerPrecacheSound(idleSound);
    } else if (g_cvar_usedefaultMGMsounds.integerValue) {
        char* fallback = g_cvar_DefaultDoorStaiSound.stringValue;
        idleSound = fallback;
        if (fallback && *fallback)
            g_serverServices.ServerPrecacheSound(fallback);
        else
            idleSound = 0;
    }
    if (lockedSound) {
        if (!_stricmp(lockedSound, "none"))
            lockedSound = 0;
        else
            g_serverServices.ServerPrecacheSound(lockedSound);
    } else if (g_cvar_usedefaultMGMsounds.integerValue) {
        char* fallback = g_cvar_DefaultDoorBlockSound.stringValue;
        lockedSound = fallback;
        if (fallback && *fallback)
            g_serverServices.ServerPrecacheSound(fallback);
        else
            lockedSound = 0;
    }
    if (lockedSound) {
        if (lockedSoundDelay < 0.1)
            lockedSoundDelay = 0.1;
        if (lockedSoundDelay > 10.0)
            lockedSoundDelay = 10;
    }
    if (idleSound) {
        loopSound = g_serverServices.ServerFindOrPrecacheSoundIndex(idleSound);
        lightStyle = 255;
    }
    moverLink.InsertAfter(&g_moverList);
    tempEventType = 8;
    FastAnglesToForwardVector(angles, moveDirection);
    movementType = 7;
    solidType = 4;
    modelName = model;
    ServerObjectSetModelByName(model);
    if (!speed)
        speed = 100;
    if (!speedUp)
        speedUp = speed;
    if (!deceleration)
        deceleration = speed;
    if (!damage)
        damage = 3;
    lip = lipKey;
    if (!lipKey)
        lipKey = lip = 8;
    if (!touchDebounceTime)
        touchDebounceTime = 2;
    pos1[0] = origin[0];
    pos1[1] = origin[1];
    pos1[2] = origin[2];
    float axis[3], span[3];
    axis[0] = fabs(moveDirection[0]);
    axis[1] = fabs(moveDirection[1]);
    axis[2] = fabs(moveDirection[2]);
    span[0] = maxs[0] - mins[0];
    span[1] = maxs[1] - mins[1];
    span[2] = maxs[2] - mins[2];
    distance = DotMover(axis, span) - lip;
    SetEndpoint(pos1, distance, moveDirection, pos2);
    LinkToWorld();
    if (spawnFlags & Mover::StartOpen) {
        g_sServerCollisionWorld.SetEntityAreaPortalState(this, 1);
        origin[0] = pos2[0];
        origin[1] = pos2[1];
        origin[2] = pos2[2];
        pos2[0] = pos1[0];
        pos2[1] = pos1[1];
        pos2[2] = pos1[2];
        pos1[0] = origin[0];
        pos1[1] = origin[1];
        pos1[2] = origin[2];
        LinkToWorld();
    }
    moveState = Mover::Bottom;
    if (health)
        takeDamage = 1;
    acceleration = speed;
    wait = damage;
    angles1[0] = angles[0];
    angles1[1] = angles[1];
    angles1[2] = angles[2];
    angles2[0] = angles[0];
    angles2[1] = angles[1];
    angles2[2] = angles[2];
    nextThinkTime = g_flServer_game_time + 0.1;
    if (!health && !target)
        thinkFunctionId = Mover::CreateDoorTrigger;
    else
        thinkFunctionId = Mover::ComputeDuration;
}

void CSAirCarPathCornerObject::OnSpawn() {
    int used[10];
    for (int i = 0; i < 10; ++i)
        if (pathData[i][0] && pathData[i][2])
            used[i] = 1;
        else
            used[i] = 0;
    int count = 0;
    for (i = 0; i < 10; ++i) {
        if (used[i] == 1) {
            pathData[count][0] = pathData[i][0];
            pathData[count][2] = pathData[i][2];
            targetId = ++count;
        }
    }
    if (!serviceSpeed)
        serviceSpeed = 200;
    if (!turnSpeed)
        turnSpeed = 300;
    if (!target) {
        g_pEngineHost->PrintFormatted(5, "AirCar_path_corner with no targetname at %s\n",
                                      FormatVector3IntToRingBuffer(origin));
        ServerDestroyIndexedObject();
        return;
    }
    solidType = 1;
    mins[0] = mins[1] = mins[2] = -8;
    maxs[0] = maxs[1] = maxs[2] = 8;
    serverFlags |= 1;
    LinkToWorld();
    movementType = 0;
}

CEntity* CSAirCarBirthObject::SpawnDonorLinkedEntityType2E() {
    if (!targetName)
        return 0;
    if (!targetObject) {
        targetObject = PickRandomEntityByTargetName(targetName);
        if (!targetObject)
            return 0;
    }
    if (((CSAirCarPathCornerObject*)targetObject)->occupied)
        return 0;
    ((CSAirCarPathCornerObject*)targetObject)->occupied = 1;
    CEntity* car = g_server.ServerAllocateIndexedObjectByType(46, 0, 0);
    car->origin[0] = targetObject->origin[0];
    car->origin[1] = targetObject->origin[1];
    car->origin[2] = targetObject->origin[2];
    car->owner = this;
    car->targetName = targetName;
    car->targetObject = targetObject;
    car->className = "acar";
    if (modelName)
        car->model = modelName;
    car->OnSpawn();
    return car;
}

void CSAirCarBirthObject::OnSpawn() {
    int used[10];
    for (int i = 0; i < 10; ++i)
        if (cars[i].type && cars[i].weight)
            used[i] = 1;
        else
            used[i] = 0;
    int count = 0;
    for (i = 0; i < 10; ++i) {
        if (used[i] == 1) {
            cars[count].type = cars[i].type;
            cars[count].weight = cars[i].weight;
            ++count;
        }
    }
    totalWeight = count;
    if (!birthFreq1)
        birthFreq1 = 10;
    if (!birthFreq2)
        birthFreq2 = 10;
    if (targetName)
        nextThinkTime = g_flServer_game_time + 0.1;
    else
        g_pEngineHost->PrintFormatted(5, "'CS_AirCarBirth_Object' without a target at %s\n",
                                      FormatVector3IntToRingBuffer(absMin));
}

void CSBoxStackObject::ResolveTarget() {
    if (!targetName)
        return;
    targetObject = PickRandomEntityByTargetName(targetName);
    if (!targetObject)
        return;
    if (!strcmp(className, targetObject->className)) {
        targetObject->backTargetObject = this;
        return;
    }
    if (!strcmp(targetObject->className, "kran_path_corner") ||
        !strcmp(targetObject->className, "cran_path_corner")) {
        CSCranPathCornerObject* path = (CSCranPathCornerObject*)targetObject;
        path->linkedTargets[path->linkCount] = this;
        ++path->linkCount;
    }
}

void CSMGMBreakableObject::OnSpawn() {
    if (startSound)
        g_serverServices.ServerPrecacheSound(startSound);
    if (idleSound)
        g_serverServices.ServerPrecacheSound(idleSound);
    if (idleSound) {
        loopSound = g_serverServices.ServerFindOrPrecacheSoundIndex(idleSound);
        lightStyle = 255;
    }
    movementType = 0;
    if (model) {
        if (strstr(model, ".smd"))
            solidType = 2;
        else
            solidType = 4;
    }
    takeDamage = 1;
    savedSolidType = solidType;
    if (initialHealth <= 0)
        initialHealth = 30;
    health = initialHealth;
    ServerObjectSetModelByName(model);
    LinkToWorld();
    activator = 0;
    nextThinkTime = 0;
}

void CSMGMBreakableObject::InvokeDie(void*, void*, void* attacker, void*, void*) {
    if (target && !activator)
        return;
    solidType = 0;
    takeDamage = 0;
    serverFlags |= 1;
    if (startSound)
        ServerCreatePositionalSoundEvent(2, startSound, origin, 1);
    if (respawnTime <= 0)
        removedOrInvalid = 1;
    else
        nextThinkTime = g_flServer_game_time + respawnTime;
    float center[3];
    center[0] = maxs[0] + mins[0];
    center[1] = maxs[1] + mins[1];
    center[2] = maxs[2] + mins[2];
    center[0] = origin[0] + center[0] * 0.5f;
    center[1] = origin[1] + center[1] * 0.5f;
    center[2] = origin[2] + center[2] * 0.5f;
    ServerSpawnTemporaryEventWithParameter(41, center, debrisCount);
    CEntity* source = (CEntity*)attacker;
    TriggerTargetEntitiesUse(this, source);
    if (source && source->client && message)
        ServerQueueClientFormattedMessage14(&g_server, source->client, message);
}

void CSMGMBreakableObject::OnThink() {
    ServerTraceResult trace;
    trace =
        g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(origin, mins, maxs, origin, this, 0x2000000, 0);
    if (trace.startSolid) {
        nextThinkTime = g_flServer_game_time + 1;
        return;
    }
    serverFlags &= ~1;
    solidType = savedSolidType;
    movementType = 0;
    takeDamage = 1;
    health = initialHealth;
    LinkToWorld();
    nextThinkTime = 0;
}

void CSMGMCranObject::OnSpawn() {
    moverLink.InsertAfter(&g_moverList);
    movementType = 7;
    moveState = Crane::SelectPickup;
    angles[0] = angles[1] = angles[2] = 0;
    if (spawnFlags & 4)
        touchDebounceTime = 0;
    else if (!touchDebounceTime)
        touchDebounceTime = 100;
    solidType = 4;
    ServerObjectSetModelByName(model);
    if (!hookOffset)
        hookOffset = 12;
    if (!speed)
        speed = 600;
    for (int i = 0; i < 20; ++i)
        if (!stageSpeeds[i])
            stageSpeeds[i] = speed;
    speedUp = deceleration = acceleration = speed;
    LinkToWorld();
    if (targetName)
        nextThinkTime = g_flServer_game_time + 0.1;
    else
        g_pEngineHost->PrintFormatted(5, "'func_kran' without a target at %s\n",
                                      FormatVector3IntToRingBuffer(absMin));
}

void CSMGMCranObject::OnThink() {
    switch (moveState) {
    case Crane::SelectPickup:
    case 1:
        KranStartNextMoveOrWait();
        break;
    case Crane::FollowPickupPath:
        KranAdvanceAlongPath();
        break;
    case Crane::StartPickupApproach:
        KranStartReturnToTarget();
        break;
    case Crane::ApproachPickup:
        KranAdvanceState4To5();
        break;
    case Crane::LowerForPickup:
        KranAdvanceState5To6();
        break;
    case Crane::AttachBox:
        KranAdvanceState6To7();
        break;
    case Crane::BeginLoadedLift:
        KranAdvanceState7To8();
        break;
    case Crane::LiftLoaded:
        KranAdvanceState8To9();
        break;
    case Crane::ReturnLoadedToCorner:
        KranAdvanceState11To12();
        break;
    case 10:
        moveState = 11;
        nextThinkTime = g_flServer_game_time + 0.1;
        break;
    case 11:
        moveState = Crane::SelectDelivery;
        nextThinkTime = g_flServer_game_time + 0.1;
        break;
    case Crane::SelectDelivery:
        KranStartState13Move();
        break;
    case Crane::FollowDeliveryPath:
        KranAdvancePathWaypoint();
        break;
    case Crane::StartDeliveryApproach:
        KranStartState15Move();
        break;
    case Crane::ApproachDelivery:
        KranAdvanceState15To16();
        break;
    case Crane::LowerForDelivery:
        KranAdvanceState16To17();
        break;
    case Crane::ReleaseBox:
        KranAdvanceState17To18();
        break;
    case Crane::BeginEmptyLift:
        KranAdvanceState18To19();
        break;
    case Crane::LiftEmpty:
        KranAdvanceState19To20();
        break;
    case Crane::ReturnEmptyToCorner:
        KranAdvanceStateToIdle();
        break;
    case 21:
        moveState = 22;
        nextThinkTime = g_flServer_game_time + 0.1;
        break;
    case 22:
        moveState = 23;
        nextThinkTime = g_flServer_game_time + 0.1;
        break;
    case 23:
        moveState = Crane::SelectPickup;
        nextThinkTime = g_flServer_game_time + 0.1;
        break;
    case 24:
        KranAdvanceAlongPath();
        break;
    }
    LinkToWorld();
}

int CSMGMCranObject::KranStartNextMoveOrWait() {
    if (!KranSelectPathToOccupiedTarget() && queueCount > 0) {
        moveState = Crane::FollowPickupPath;
        acceleration = stageSpeeds[Crane::Free];
        float dest[3];
        dest[0] = queue[0]->origin[0] - mins[0];
        dest[1] = queue[0]->origin[1] - mins[1];
        dest[2] = queue[0]->origin[2] - mins[2];
        pos1[0] = origin[0];
        pos1[1] = origin[1];
        pos1[2] = origin[2];
        float size[3];
        size[0] = maxs[0] - mins[0];
        size[1] = maxs[1] - mins[1];
        size[2] = maxs[2] - mins[2];
        dest[0] -= size[0] * 0.5f;
        dest[1] -= size[1] * 0.5f;
        pos2[0] = dest[0];
        pos2[1] = dest[1];
        pos2[2] = dest[2];
        SetMoverDestinationDelta(dest);
        spawnFlags |= Crane::Active;
        return 0;
    }
    nextThinkTime = g_flServer_game_time + (damage + 1) * 0.1;
    return 1;
}

int CSMGMCranObject::KranStartState13Move() {
    if (!KranSelectPathToAvailableTarget() && queueCount > 0) {
        moveState = Crane::FollowDeliveryPath;
        float dest[3];
        dest[0] = queue[0]->origin[0] - mins[0];
        dest[1] = queue[0]->origin[1] - mins[1];
        dest[2] = queue[0]->origin[2] - mins[2];
        acceleration = stageSpeeds[Crane::Full];
        pos1[0] = origin[0];
        pos1[1] = origin[1];
        pos1[2] = origin[2];
        float size[3];
        size[0] = maxs[0] - mins[0];
        size[1] = maxs[1] - mins[1];
        size[2] = maxs[2] - mins[2];
        dest[0] -= size[0] * 0.5f;
        dest[1] -= size[1] * 0.5f;
        pos2[0] = dest[0];
        pos2[1] = dest[1];
        pos2[2] = dest[2];
        SetMoverDestinationDelta(dest);
        spawnFlags |= Crane::Active;
        return 0;
    }
    nextThinkTime = g_flServer_game_time + (damage + 1) * 0.1;
    return 1;
}

void CSMGMCranObject::KranStartReturnToTarget() {
    nextThinkTime = g_flServer_game_time + 0.1;
    moveState = Crane::ApproachPickup;
    float dest[3];
    dest[0] = targetStack->origin[0] - mins[0];
    dest[1] = targetStack->origin[1] - mins[1];
    dest[2] = targetStack->origin[2] - mins[2];
    pos1[0] = origin[0];
    pos1[1] = origin[1];
    pos1[2] = origin[2];
    float size[3];
    size[0] = maxs[0] - mins[0];
    size[1] = maxs[1] - mins[1];
    size[2] = maxs[2] - mins[2];
    dest[0] -= size[0] * 0.5f;
    dest[1] -= size[1] * 0.5f;
    dest[2] = origin[2];
    acceleration = stageSpeeds[Crane::TP1];
    pos2[0] = dest[0];
    pos2[1] = dest[1];
    pos2[2] = dest[2];
    SetMoverDestinationDelta(dest);
    spawnFlags |= Crane::Active;
}

void CSMGMCranObject::KranStartState15Move() {
    nextThinkTime = g_flServer_game_time + 0.1;
    moveState = Crane::ApproachDelivery;
    float dest[3];
    dest[0] = targetStack->origin[0] - mins[0];
    dest[1] = targetStack->origin[1] - mins[1];
    dest[2] = targetStack->origin[2] - mins[2];
    pos1[0] = origin[0];
    pos1[1] = origin[1];
    pos1[2] = origin[2];
    acceleration = stageSpeeds[Crane::AP1];
    float size[3];
    size[0] = maxs[0] - mins[0];
    size[1] = maxs[1] - mins[1];
    size[2] = maxs[2] - mins[2];
    dest[0] -= size[0] * 0.5;
    dest[1] -= size[1] * 0.5;
    dest[2] = origin[2];
    pos2[0] = dest[0];
    pos2[1] = dest[1];
    pos2[2] = dest[2];
    SetMoverDestinationDelta(dest);
    spawnFlags |= Crane::Active;
}

static __forceinline void AdvancePath(CSMGMCranObject* crane, int state, double delay) {
    int status;
    if (crane->queueCount > 1)
        status = crane->KranMoveTowardDestination(0);
    else
        status = crane->KranMoveTowardDestination(1);
    switch (status) {
    case 2:
        if (crane->queueCount > 1)
            return;
        // A final step also consumes the last waypoint.
    case -1:
    case 0:
        crane->KranPopPathWaypoint();
        if (!crane->queueCount) {
            crane->MoveLinearMoverAndAttachedChildren();
            crane->velocity[0] = crane->velocity[1] = crane->velocity[2] = 0;
            crane->moveState = state;
            crane->nextThinkTime = g_flServer_game_time + delay;
            return;
        }
        crane->targetObject = crane->queue[0];
        float dest[3];
        dest[0] = crane->targetObject->origin[0] - crane->mins[0];
        dest[1] = crane->targetObject->origin[1] - crane->mins[1];
        dest[2] = crane->targetObject->origin[2] - crane->mins[2];
        crane->pos1[0] = crane->origin[0];
        crane->pos1[1] = crane->origin[1];
        crane->pos1[2] = crane->origin[2];
        float size[3];
        size[0] = crane->maxs[0] - crane->mins[0];
        size[1] = crane->maxs[1] - crane->mins[1];
        size[2] = crane->maxs[2] - crane->mins[2];
        dest[0] -= size[0] * 0.5f;
        dest[1] -= size[1] * 0.5f;
        crane->pos2[0] = dest[0];
        crane->pos2[1] = dest[1];
        crane->pos2[2] = dest[2];
        crane->SetMoverDestinationDelta(dest);
        crane->spawnFlags |= Crane::Active;
        break;
    case 1:
        return;
    }
}

void CSMGMCranObject::KranAdvanceAlongPath() {
    AdvancePath(this, Crane::StartPickupApproach, 0.5);
}
void CSMGMCranObject::KranAdvancePathWaypoint() {
    AdvancePath(this, Crane::StartDeliveryApproach, 0.2);
}

void CSMGMCranObject::KranAdvanceState18To19() {
    nextThinkTime = g_flServer_game_time + 0.1;
    switch (KranMoveTowardDestination(1)) {
    case -1:
        return;
    case 0: {
        moveState = Crane::LiftEmpty;
        float dest[3];
        dest[0] = targetCorner->origin[0] - mins[0];
        dest[1] = targetCorner->origin[1] - mins[1];
        dest[2] = targetCorner->origin[2] - mins[2];
        pos1[0] = origin[0];
        pos1[1] = origin[1];
        pos1[2] = origin[2];
        acceleration = stageSpeeds[Crane::AP6];
        dest[0] = origin[0];
        dest[1] = origin[1];
        pos2[0] = dest[0];
        pos2[1] = dest[1];
        pos2[2] = dest[2];
        SetMoverDestinationDelta(dest);
        spawnFlags |= Crane::Active;
        break;
    }
    case 1:
        return;
    case 2:
        return;
    }
}

void CSTriggerObject::OnSpawn() {
    if (spawnParam != 666)
        return;
    if (g_pServer_game_rules->gameType != 5) {
        removedOrInvalid = 1;
        return;
    }
    movementType = 0;
    solidType = 1;
    renderEffects |= 0x1000000;
    ServerObjectSetModelByName("level/whitemark.smd");
    if (g_pDom_cpoint_list_head)
        g_pDom_cpoint_list_head->nextThinkTime = 0;
    think = TeamControlPointThink;
    nextThinkTime = g_flServer_game_time + 5;
    targetObject = g_pDom_cpoint_list_head;
    g_pDom_cpoint_list_head = this;
    g_cvar_sv_DomPoints.ConsoleVariableSetFloatValue(g_cvar_sv_DomPoints.integerValue + 1);
    float center[3];
    center[0] = maxs[0] + mins[0];
    center[1] = maxs[1] + mins[1];
    center[2] = maxs[2] + mins[2];
    center[0] = origin[0] + center[0] * 0.5f;
    center[1] = origin[1] + center[1] * 0.5f;
    center[2] = origin[2] + center[2] * 0.5f;
    center[2] += 30;
    CEntity* parent = ServerObjectFindAttachmentParent();
    currentWaypoint = g_sBotWaypointGraph.SearchIdealWaypointGraph(center, currentWaypoint, parent,
                                                                   &waypointEnvironment, 0);
}

void CSTriggerObject::OnTouch(CEntity* other, ShineCollisionPlane*, ShineCollisionSurface*) {
    if (spawnParam != 666 || !other->playerState)
        return;
    int oldTeam = teamNumber;
    teamNumber = other->teamNumber;
    if (other->teamNumber == TEAM_BLUE) {
        IdealEventRecord* event = QueueEvent(&g_Ideal_ai_event_heap, 37, 0, 0.15f, 1, 0, 0, 1024, 256);
        if (event) {
            event->param = TEAM_BLUE;
            event->SetSource(other);
        }
        ServerObjectSetModelByName("level/bluemark.smd");
        renderEffects |= 0x800000;
        color = 0xff1010;
    } else if (other->teamNumber == TEAM_RED) {
        IdealEventRecord* event = QueueEvent(&g_Ideal_ai_event_heap, 37, 0, 0.15f, 1, 0, 0, 1024, 256);
        if (event) {
            event->param = TEAM_RED;
            event->SetSource(other);
        }
        ServerObjectSetModelByName("level/redmark.smd");
        renderEffects |= 0x800000;
        color = 0x1010ff;
    }
    int bits = g_cvar_sv_DomStat.integerValue;
    int index = 0;
    for (CEntity* point = g_pDom_cpoint_list_head; point && point != this; point = point->targetObject)
        ++index;
    bits &= ~(3 << (index * 2));
    bits |= teamNumber << (index * 2);
    g_cvar_sv_DomStat.ConsoleVariableSetFloatValue(bits);
    if (oldTeam != teamNumber)
        ServerCreateGlobalSoundEvent(-1, "teamplay/flagcapture.wav", 0.8f);
}

static inline bool IgnorePush(unsigned char type) {
    return type == 0 || type == 1 || type == 2 || type == 7 || type == 9 || type == 11 || type == 12 ||
           type == 13 || type == 14;
}

static inline float NormalizePush(float* v) {
    float length = (float)sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    if (length) {
        float scale = 1.0f / length;
        v[0] *= scale;
        v[1] *= scale;
        v[2] *= scale;
    }
    return length;
}

static inline void ScalePush(float* v, float scale) {
    v[0] *= scale;
    v[1] *= scale;
    v[2] *= scale;
}

void CSTeleportTriggerObject::OnTouch(CEntity* other, ShineCollisionPlane*, ShineCollisionSurface*) {
    if (IgnorePush(other->movementType) || !targetName || !targetObject)
        return;
    ServerCreatePositionalSoundEvent(-1, "misc/tele_out.wav", targetObject->origin, 0);
    ServerCreatePositionalSoundEvent(-1, "misc/tele_in.wav", other->origin, 0);
    other->origin[0] = targetObject->origin[0];
    other->origin[1] = targetObject->origin[1];
    other->origin[2] = targetObject->origin[2];
    if (other->playerState) {
        other->playerState->viewAngles[0] = targetObject->angles[0];
        other->playerState->viewAngles[1] = targetObject->angles[1];
        other->playerState->viewAngles[2] = targetObject->angles[2];
        if (other->playerState)
            KillEntitiesInTeleporterBox(other);
        other->QueueEvent(&g_Ideal_ai_event_heap, 24, 6, 0.15f, 1, 0, 0, 1024, 256);
    }
    other->angles[0] = targetObject->angles[0];
    other->angles[1] = targetObject->angles[1];
    other->angles[2] = targetObject->angles[2];
    if (targetObject->speed > 0) {
        float length =
            (float)sqrt(other->velocity[0] * other->velocity[0] + other->velocity[1] * other->velocity[1] +
                        other->velocity[2] * other->velocity[2]);
        float rate = length > targetObject->speed ? targetObject->speed : length;
        float right[3], up[3], forward[3];
        AnglesToForwardRightUpVectors(other->angles, forward, right, up);
        forward[2] = 0;
        NormalizePush(forward);
        ScalePush(forward, rate);
        other->velocity[0] = forward[0];
        other->velocity[1] = forward[1];
        other->velocity[2] = forward[2];
    } else
        other->velocity[0] = other->velocity[1] = other->velocity[2] = 0;
    other->flags |= 0x2000000;
    other->lastTeleportTime = g_flServer_game_time;
    other->renderEffects ^= 0x40000;
    if (other->playerState)
        other->playerState->renderFlags = other->renderEffects;
}

void CSJumpPadTriggerObject::OnSpawn() {
    float right[3], up[3], forward[3];
    movementType = 0;
    solidType = 1;
    ServerObjectSetModelByName(model);
    if (!speed)
        speed = 1000;
    if (!jumpVelocity[0] && !jumpVelocity[1] && !jumpVelocity[2]) {
        jumpAngles[0] = 90;
        jumpVelocity[0] = jumpVelocity[1] = 0;
        jumpVelocity[2] = speed;
    } else {
        jumpAngles[0] = jumpVelocity[0];
        jumpAngles[1] = jumpVelocity[1];
        jumpAngles[2] = jumpVelocity[2];
        AnglesToForwardRightUpVectors(jumpVelocity, forward, right, up);
        forward[2] = -forward[2];
        jumpVelocity[0] = forward[0];
        jumpVelocity[1] = forward[1];
        jumpVelocity[2] = forward[2];
    }
    NormalizePush(jumpVelocity);
    ScalePush(jumpVelocity, speed);
    LinkToWorld();
}

void CSJumpPadTriggerObject::OnTouch(CEntity* other, ShineCollisionPlane*, ShineCollisionSurface*) {
    if (IgnorePush(other->movementType))
        return;
    float dir[3];
    dir[0] = jumpAngles[0] + angles[0];
    dir[1] = jumpAngles[1] + angles[1];
    dir[2] = jumpAngles[2] + angles[2];
    NormalizeThreeAngles(dir);
    float right[3], up[3], forward[3];
    AnglesToForwardRightUpVectors(dir, forward, right, up);
    forward[2] = -forward[2];
    jumpVelocity[0] = forward[0];
    jumpVelocity[1] = forward[1];
    jumpVelocity[2] = forward[2];
    NormalizePush(jumpVelocity);
    ScalePush(jumpVelocity, speed);
    other->velocity[0] = jumpVelocity[0];
    other->velocity[1] = jumpVelocity[1];
    other->velocity[2] = jumpVelocity[2];
    other->flags &= ~0x200;
    other->flags |= 0x2000000;
    other->lastTeleportTime = g_flServer_game_time;
    g_idealFallbackPool.ServerBroadcastSoundMessage("misc/jumppad_1.wav", 0, 1, other, other->origin, 0, 0, 0,
                                                    0);
}

void CSTriggerPushObject::OnTouch(CEntity* other, ShineCollisionPlane*, ShineCollisionSurface*) {
    if (IgnorePush(other->movementType))
        return;
    float dot = DotMover(pushDirection, other->velocity);
    float change[3];
    change[0] = dot * pushDirection[0];
    change[1] = dot * pushDirection[1];
    change[2] = dot * pushDirection[2];
    change[0] = pushVelocity[0] - change[0];
    change[1] = pushVelocity[1] - change[1];
    change[2] = pushVelocity[2] - change[2];
    float t = pushSpeed * g_dEngine_frame_delta_sec;
    float cube = t * t * t;
    float scale = 1 - 1 / (cube + t + 1);
    if (scale > 1)
        scale = 1;
    change[0] *= scale;
    change[1] *= scale;
    change[2] *= scale;
    other->flags |= 0x2000000;
    other->velocity[0] += change[0];
    other->velocity[1] += change[1];
    other->velocity[2] += change[2];
}

static inline void GetPushDirection(float* in, float* out) {
    float length = (float)sqrt(DotMover(in, in));
    if (!length)
        out[0] = out[1] = out[2] = 0;
    else {
        float scale = 1.0 / length;
        out[0] = in[0] * scale;
        out[1] = in[1] * scale;
        out[2] = in[2] * scale;
    }
}

void CSTriggerPushObject::OnSpawn() {
    float right[3], up[3], forward[3];
    solidType = 1;
    movementType = 0;
    serverFlags |= 1;
    ServerObjectSetModelByName(model);
    if (!speed)
        speed = 1000;
    if (pushVelocity[0] != -1313 && pushVelocity[1] != -1313 && pushVelocity[2] != -1313) {
        AnglesToForwardRightUpVectors(pushVelocity, forward, right, up);
        forward[2] = -forward[2];
        pushVelocity[0] = forward[0];
        pushVelocity[1] = forward[1];
        pushVelocity[2] = forward[2];
    } else {
        pushVelocity[0] = pushVelocity[1] = 0;
        pushVelocity[2] = speed;
    }
    if (gamma < 0 || gamma > 10)
        g_pEngineHost->ErrorFormatted("CS_Trigger_Push_Object: bad gamma - %d!", gamma);
    if (!gamma)
        gamma = 0.5f;
    NormalizePush(pushVelocity);
    ScalePush(pushVelocity, speed);
    GetPushDirection(pushVelocity, pushDirection);
    pushSpeed = -log(1 - gamma);
    LinkToWorld();
}

// The available-stack search in the DLL assumes the map fits 64 corners per direction
// and 256 choices. Its random index uses RAND_MAX as the divisor, including the endpoint.
struct CraneDestination {
    int backward;
    CEntity* corner;
    CSBoxStackObject* stack;
    int length;
    int link;
};

static __forceinline int SelectCranePath(CSMGMCranObject* crane, bool occupied) {
    CraneDestination choices[256];
    CEntity* forward[64];
    CEntity* backward[64];
    int nf = 0, nb = 0, count = 0;
    if (!crane->targetObject)
        crane->targetObject = PickRandomEntityByTargetName(crane->targetName);
    CEntity* cursor = crane->targetObject;
    crane->queueCount = 0;
    while (cursor) {
        forward[nf] = cursor;
        if (!strcmp(cursor->className, "kran_path_corner") ||
            !strcmp(cursor->className, "cran_path_corner")) {
            CSCranPathCornerObject* path = (CSCranPathCornerObject*)cursor;
            if (path->linkCount > 0) {
                for (int i = 0; i < path->linkCount; ++i) {
                    CSBoxStackObject* stack = (CSBoxStackObject*)path->linkedTargets[i];
                    if (occupied ? stack->boxCount > 0 : stack->boxCount < stack->maxBoxCount) {
                        choices[count].link = i;
                        choices[count].length = nf + 1;
                        choices[count].corner = cursor;
                        choices[count].stack = stack;
                        choices[count].backward = 0;
                        ++count;
                        if (occupied && count >= 256)
                            break;
                    }
                }
                if (occupied && count >= 256)
                    break;
            }
        }
        cursor->targetObject = PickRandomEntityByTargetName(cursor->targetName);
        cursor = cursor->targetObject;
        ++nf;
        if (occupied && nf >= 64)
            break;
    }
    if (!crane->targetObject)
        crane->targetObject = PickRandomEntityByTargetName(crane->targetName);
    cursor = crane->targetObject->backTargetObject;
    while (cursor) {
        backward[nb] = cursor;
        if (!strcmp(cursor->className, "kran_path_corner") ||
            !strcmp(cursor->className, "cran_path_corner")) {
            CSCranPathCornerObject* path = (CSCranPathCornerObject*)cursor;
            if (path->linkCount > 0) {
                for (int i = 0; i < path->linkCount; ++i) {
                    CSBoxStackObject* stack = (CSBoxStackObject*)path->linkedTargets[i];
                    if (occupied ? stack->boxCount > 0 : stack->boxCount < stack->maxBoxCount) {
                        choices[count].link = i;
                        choices[count].length = nb + 1;
                        choices[count].corner = cursor;
                        choices[count].stack = stack;
                        choices[count].backward = 1;
                        ++count;
                        if (occupied && count >= 256)
                            break;
                    }
                }
                if (occupied && count >= 256)
                    break;
            }
        }
        cursor = cursor->backTargetObject;
        ++nb;
        if (occupied && nb >= 64)
            break;
    }
    if (!count)
        return -1;
    int index = rand() * count / 32767;
    if (occupied && choices[index].stack == crane->lastStack)
        index = rand() * count / 32767;
    if (occupied && choices[index].stack == crane->lastStack)
        index = rand() * count / 32767;
    crane->stackLinkIndex = choices[index].link;
    crane->queueCount = choices[index].length;
    crane->targetCorner = choices[index].corner;
    crane->targetStack = choices[index].stack;
    int length = crane->queueCount;
    if (!choices[index].backward) {
        for (int i = 0; i < length; ++i)
            crane->queue[i] = forward[i];
    } else {
        for (int i = 0; i < length; ++i)
            crane->queue[i] = backward[i];
    }
    if (!crane->queueCount)
        return -1;
    crane->lastStack = crane->targetStack;
    return 0;
}

int CSMGMCranObject::KranSelectPathToOccupiedTarget() {
    return SelectCranePath(this, true);
}
int CSMGMCranObject::KranSelectPathToAvailableTarget() {
    return SelectCranePath(this, false);
}
