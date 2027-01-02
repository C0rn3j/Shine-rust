#include "factories/server_objects.h"
#include "ideal_event_types.h"
#include "registration_targets.h"
#include "server_movement.h"
#include "startup.h"
#include "class_metadata.h"
#include "world_events.h"

#include "server_services.h"
#include "server_waypoints.h"
#include "waypoint_triggers.h"
#include "mover_types.h"
#include "mover_think.h"
#include "mover_spawn_flags.h"

extern CReferenceMap g_sBotWaypointGraph;

extern "C" {
extern ShineIntrusiveLink g_moverList;
extern float g_flServer_game_time;
extern int g_nMeans_of_death;
extern ShineEngineHost* g_pEngineHost;
extern CWorldEventHeap g_Ideal_ai_event_heap;
extern ShineTypedFieldDescriptor moverFields[], moverSaveFields[], platformFields[], rotationFields[];
char* __cdecl FormatVector3IntToRingBuffer(float*);
CEntity* __cdecl PickRandomEntityByTargetName(char*);
CEntity* __cdecl BuildTargetNameEntityChain(char*);
CEntity* __cdecl SpawnGenericEntity();
void __cdecl MoverBlockedObjectStub(CEntity*);
void __cdecl TriggerTargetEntitiesUse(CEntity*, CEntity*);
void __cdecl ServerQueueClientFormattedMessage14(CServer*, CClient*, char*, ...);
float __cdecl ApplyEntityDamageAndKnockback(CEntity*, CEntity*, CEntity*, float*, float*, float*,
                                           float, int, int, int, char, int);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
void* __cdecl memset(void*, int, unsigned);
double __cdecl sqrt(double);
double __cdecl fabs(double);
int __cdecl strcmp(const char*, const char*);
#pragma intrinsic(memset, sqrt, fabs, strcmp)
}
extern int g_idealWaypointCount;
extern CServer g_server;
extern float g_vectorOrigin[3];
void NormalizeThreeAngles(float*);

#define Copy3(v, out) do { (out)[0] = (v)[0]; (out)[1] = (v)[1]; (out)[2] = (v)[2]; } while (0)
#define Sub3(a, b, out) do { (out)[0] = (a)[0] - (b)[0]; (out)[1] = (a)[1] - (b)[1]; \
                            (out)[2] = (a)[2] - (b)[2]; } while (0)
#define Add3(a, b, out) do { (out)[0] = (a)[0] + (b)[0]; (out)[1] = (a)[1] + (b)[1]; \
                            (out)[2] = (a)[2] + (b)[2]; } while (0)
#define Negate3(v) do { (v)[0] = -(v)[0]; (v)[1] = -(v)[1]; (v)[2] = -(v)[2]; } while (0)
static inline void Scale3(const float* v, float scale, float* out) {
    out[0] = v[0] * scale;
    out[1] = v[1] * scale;
    out[2] = v[2] * scale;
}
static inline void AddScaled3(const float* base, float scale, const float* v, float* out) {
    out[0] = base[0] + scale * v[0];
    out[1] = base[1] + scale * v[1];
    out[2] = base[2] + scale * v[2];
}
static inline float Dot3(const float* a, const float* b) {
    return a[0]*b[0] + a[1]*b[1] + a[2]*b[2];
}
static inline float Length3(const float* v) {
    return (float)sqrt(Dot3(v, v));
}
static inline float Normalize3(float* v) {
    float length = Length3(v);
    if (!length)
        return 0;
    Scale3(v, 1.0f / length, v);
    return length;
}

CSMovedGeomModelObject::CSMovedGeomModelObject() {
    lipKey = 0;
    lastLockedSoundTime = 0;
    lockedSoundDelay = 0;
    lastMoveTime = 0;
    moveDirection[0] = moveDirection[1] = moveDirection[2] = 0;
    // The original clears the motion block through lip (0x478..0x4f7).
    memset(pos1, 0, 0x80);
    tempEventType = 8;
    moverLink.Reset();
    cargoNames[0] = 0;
    cargoNames[1] = 0;
    cargoNames[2] = 0;
    cargoNames[3] = 0;
    cargoNames[4] = 0;
    cargoNames[5] = 0;
    cargoNames[6] = 0;
    cargoNames[7] = 0;
    cargoNames[8] = 0;
    cargoNames[9] = 0;
    cargoNames[10] = 0;
    cargoNames[11] = 0;
    cargoNames[12] = 0;
    cargoNames[13] = 0;
    cargoNames[14] = 0;
    cargoNames[15] = 0;
    runSound = stopSound = startSound = idleSound = lockedSound = 0;
    thinkFunctionId = Mover::Idle;
    waypointClusters.count = 0;
    memset(&waypointClusters, 0, sizeof(waypointClusters));
}
CSMovedGeomModelObject::~CSMovedGeomModelObject() { moverLink.Unlink(); }
CSMGMPlatObject::CSMGMPlatObject() { height = 0; }
CSMGMPlatObject::~CSMGMPlatObject() {}
CSMGMRotateObject::CSMGMRotateObject() {}
CSMGMRotateObject::~CSMGMRotateObject() {}
CSMGMRotDoorObject::CSMGMRotDoorObject() { rotationDistance = 0; }
CSMGMRotDoorObject::~CSMGMRotDoorObject() {}
CSMGMTrainObject::CSMGMTrainObject() {}
CSMGMTrainObject::~CSMGMTrainObject() {}
CSMGMWallObject::CSMGMWallObject() {}
CSMGMWallObject::~CSMGMWallObject() {}

int CSMGMRotDoorObject::GetClassSize() { return sizeof(*this); }

void CSMovedGeomModelObject::WriteFields(void* file) {
    CEntity::WriteFields(file);
    WriteFieldTable((_iobuf*)file, moverSaveFields, 0);
}
int CSMovedGeomModelObject::ReadFields(char* key, char* value) {
    if (!FindCaseInsensitiveEntry(key, value, moverSaveFields, 0))
        return 0;
    return CEntity::ReadFields(key, value);
}
void CSMovedGeomModelObject::ResolveSavedFields() {
    ServerObjectResolveSavedObjectIdFields(moverSaveFields);
    CEntity::ResolveSavedFields();
}

#define MOVER_FIELDS(type, fields)                                               \
    int type::ParseKeyValue(char* key, char* value) {                            \
        if (!key || !value || !FindCaseInsensitiveEntry(key, value, fields, 0)) \
            return 0;                                                            \
        if (!FindCaseInsensitiveEntry(key, value, moverFields, 0))               \
            return 0;                                                            \
        return CEntity::ParseKeyValue(key, value);                               \
    }                                                                            \
    void type::PrintFieldDescriptors(_iobuf* file) {                             \
        if (file) {                                                              \
            PrintTypedFieldDescriptors(file, fields);                            \
            PrintTypedFieldDescriptors(file, moverFields);                       \
            CEntity::PrintFieldDescriptors(file);                                \
        }                                                                        \
    }
MOVER_FIELDS(CSMGMPlatObject, platformFields)
MOVER_FIELDS(CSMGMRotDoorObject, rotationFields)
#undef MOVER_FIELDS

void CSMGMWallObject::OnSpawn() {
    movementType = 0;
    solidType = 4;
    ServerObjectSetModelByName(model);
    LinkToWorld();
    tempEventType = 8;
    nextThinkTime = 0;
}

static inline void PrecacheMoverSound(char*& name) {
    if (name) {
        if (!_stricmp(name, "none"))
            name = 0;
        else
            g_serverServices.ServerPrecacheSound(name);
    }
}
void CSMovedGeomModelObject::PrecacheMovedGeomModelSounds() {
    PrecacheMoverSound(runSound);
    PrecacheMoverSound(stopSound);
    PrecacheMoverSound(startSound);
    PrecacheMoverSound(idleSound);
    PrecacheMoverSound(lockedSound);
    moverLink.InsertAfter(&g_moverList);
}
__forceinline void CSMovedGeomModelObject::PrecacheRawSounds() {
    if (runSound) g_serverServices.ServerPrecacheSound(runSound);
    if (stopSound) g_serverServices.ServerPrecacheSound(stopSound);
    if (startSound) g_serverServices.ServerPrecacheSound(startSound);
    if (idleSound) g_serverServices.ServerPrecacheSound(idleSound);
    if (lockedSound) g_serverServices.ServerPrecacheSound(lockedSound);
}
inline void CSMovedGeomModelObject::SetLoopSound(char* name) {
    if (name) {
        loopSound = g_serverServices.ServerFindOrPrecacheSoundIndex(name);
        lightStyle = 255;
    }
}
__forceinline void CSMovedGeomModelObject::StartSounds() {
    loopSound = 0;
    lightStyle = 0;
    SetLoopSound(runSound);
    if (startSound)
        ServerCreatePositionalSoundEvent(2, startSound, origin, 1);
}
__forceinline void CSMovedGeomModelObject::StopSounds() {
    loopSound = 0;
    lightStyle = 0;
    if (stopSound)
        ServerCreatePositionalSoundEvent(2, stopSound, origin, 1);
    SetLoopSound(idleSound);
}

void CSMovedGeomModelObject::DispatchMoverPendingState() {
    thinkFunctionId = moveDone;
    OnThink();
}
void CSMovedGeomModelObject::OnThink() {
    switch (thinkFunctionId) {
    case Mover::Idle: return;
    case Mover::ComputeDuration: ComputeMoverTravelDuration(); break;
    case Mover::StartAngularMove: StartMoverToSelectedEndpoint(); break;
    case Mover::UpdateAngularVelocity: UpdateAngularMoverVelocityPhase(); break;
    case Mover::ScheduleMotion: ComputeMoverMotionSchedule(); break;
    case Mover::FinishAngularMove: RotateMoverAndAttachedChildren(); break;
    case Mover::CheckStepThreshold: UpdateMoverStepThresholdState(); break;
    case Mover::FinishLinearMove: MoveLinearMoverAndAttachedChildren(); break;
    case Mover::UpdateVelocity: UpdateMoverTargetAndVelocity(); break;
    case Mover::Decelerate: UpdateMoverDecelerationPhase(); break;
    case Mover::Accelerate: UpdateMoverAccelerationPhase(); break;
    }
}
void CSMGMPlatObject::OnThink() {
    switch (thinkFunctionId) {
    case Mover::Idle: return;
    case Mover::ComputeDuration: ComputeMoverTravelDuration(); break;
    case Mover::ScheduleMotion: ComputeMoverMotionSchedule(); break;
    case Mover::CheckStepThreshold: UpdateMoverStepThresholdState(); break;
    case Mover::FinishLinearMove: MoveLinearMoverAndAttachedChildren(); break;
    case Mover::UpdateVelocity: UpdateMoverTargetAndVelocity(); break;
    case Mover::Decelerate: UpdateMoverDecelerationPhase(); break;
    case Mover::Accelerate: UpdateMoverAccelerationPhase(); break;
    case Mover::PlatformOpened: FinishPlatformOpening(); break;
    case Mover::PlatformClosed: FinishPlatformClosing(); break;
    case Mover::OpenPlatform: SetMoverStateOpening(); break;
    case Mover::ClosePlatform: SetMoverStateClosing(); break;
    }
}
void CSMGMTrainObject::OnThink() {
    switch (thinkFunctionId) {
    case Mover::Idle: return;
    case Mover::FindFirstCorner: FindTrainInitialPathCorner(); break;
    case Mover::ReachedCorner: FinishTrainMoveToPathCorner(); break;
    case Mover::AdvanceToCorner: AdvanceTrainToNextPathCorner(); break;
    case Mover::ComputeDuration: ComputeMoverTravelDuration(); break;
    case Mover::StartAngularMove: StartMoverToSelectedEndpoint(); break;
    case Mover::UpdateAngularVelocity: UpdateAngularMoverVelocityPhase(); break;
    case Mover::ScheduleMotion: ComputeMoverMotionSchedule(); break;
    case Mover::FinishAngularMove: RotateMoverAndAttachedChildren(); break;
    case Mover::CheckStepThreshold: UpdateMoverStepThresholdState(); break;
    case Mover::FinishLinearMove: MoveLinearMoverAndAttachedChildren(); break;
    case Mover::UpdateVelocity: UpdateMoverTargetAndVelocity(); break;
    case Mover::Decelerate: UpdateMoverDecelerationPhase(); break;
    case Mover::Accelerate: UpdateMoverAccelerationPhase(); break;
    }
}

void CSMGMPlatObject::SetMoverStateClosing() {
    moveState = Mover::MovingDown;
    StartLinearOrAngularMoverToTarget(pos2, Mover::PlatformClosed);
}
void CSMGMPlatObject::SetMoverStateOpening() {
    moveState = Mover::MovingUp;
    StartLinearOrAngularMoverToTarget(pos1, Mover::PlatformOpened);
}
void CSMGMPlatObject::FinishPlatformClosing() {
    moveState = Mover::Bottom;
    if (g_idealWaypointCount > 0)
        g_sBotWaypointGraph.BuildMoverNavigationLinks(this);
}
void CSMGMPlatObject::FinishPlatformOpening() {
    moveState = Mover::Top;
    thinkFunctionId = Mover::ClosePlatform;
    nextThinkTime = g_flServer_game_time + 3;
    if (g_idealWaypointCount > 0)
        g_sBotWaypointGraph.BuildMoverNavigationLinks(this);
}
void CSMGMPlatObject::OnUse(CEntity*, CEntity*) {
    if (!think)
        SetMoverStateClosing();
}
void CSMGMPlatObject::InvokeBlocked(void* object) {
    CEntity* other = (CEntity*)object;
    if (!(other->serverFlags & 4) && !other->client) {
        MoverBlockedObjectStub(other);
        return;
    }
    if (moveState == Mover::MovingUp)
        SetMoverStateClosing();
    else if (moveState == Mover::MovingDown)
        SetMoverStateOpening();
}
extern "C" void __cdecl TouchMoverFloorTrigger(CEntity* self, CEntity* other) {
    CSMGMPlatObject* trigger = (CSMGMPlatObject*)self;
    if (other->client && other->health > 0 && (self = self->owner)) {
        if (trigger->moveState == Mover::Bottom)
            trigger->SetMoverStateOpening();
        else if (trigger->moveState == Mover::Top)
            self->nextThinkTime = g_flServer_game_time + 1;
    }
}
extern "C" void __cdecl TouchDoorProximityTrigger(CEntity* trigger, CEntity* other) {
    if (other->health <= 0)
        return;
    if (!(other->serverFlags & 4) && !other->client && other->entityType != 41)
        return;
    if ((trigger->owner->spawnFlags & Mover::NoMonster) && (other->serverFlags & 4))
        return;
    if (g_flServer_game_time < trigger->style)
        return;
    trigger->style = g_flServer_game_time + 1.0;
    if (trigger->owner)
        trigger->owner->OnUse(other, other);
}
void CSMGMDoorObject::OnTouch(CEntity* other, ShineCollisionPlane*, ShineCollisionSurface*) {
    if (other->health <= 0 || !other->client || g_flServer_game_time < style)
        return;
    style = g_flServer_game_time + 5.0;
    if (message)
        ServerQueueClientFormattedMessage14(&g_server, other->client, message);
}

void CSMGMTrainObject::OnSpawn() {
    PrecacheRawSounds();
    SetLoopSound(idleSound);
    movementType = 7;
    tempEventType = 8;
    angles[0] = angles[1] = angles[2] = 0;
    if (spawnFlags & 4)
        touchDebounceTime = 0;
    else if (!touchDebounceTime)
        touchDebounceTime = 100;
    solidType = 4;
    ServerObjectSetModelByName(model);
    if (!speed)
        speed = 100;
    double rate = speed;
    speedUp = deceleration = acceleration = rate;
    LinkToWorld();
    if (targetName) {
        nextThinkTime = g_flServer_game_time + 0.1;
        thinkFunctionId = Mover::FindFirstCorner;
    } else {
        g_pEngineHost->PrintFormatted(5, "'func_train' without a target at %s\n",
                                     FormatVector3IntToRingBuffer(absMin));
    }
}
void CSMGMTrainObject::OnUse(CEntity*, CEntity* source) {
    activator = source;
    if (spawnFlags & Mover::TrainOn) {
        if (spawnFlags & Mover::ToggleTrain) {
            spawnFlags &= ~Mover::TrainOn;
            velocity[0] = velocity[1] = velocity[2] = 0;
            nextThinkTime = 0;
        }
    } else if (targetObject)
        StartTrainMoveToTargetCorner();
    else
        AdvanceTrainToNextPathCorner();
}
void CSMGMTrainObject::StartTrainMoveToTargetCorner() {
    float dest[3];
    Sub3(targetObject->origin, mins, dest);
    Copy3(origin, pos1);
    Copy3(dest, pos2);
    moveState = 0;
    StartLinearOrAngularMoverToTarget(dest, Mover::ReachedCorner);
    spawnFlags |= Mover::TrainOn;
}
void CSMGMTrainObject::FindTrainInitialPathCorner() {
    if (!targetName) {
        g_pEngineHost->PrintFormatted(5, "train_find: no target\n");
        return;
    }
    CEntity* corner = PickRandomEntityByTargetName(targetName);
    if (!corner) {
        g_pEngineHost->PrintFormatted(5, "train_find: target %s not found\n", targetName);
        return;
    }
    targetName = corner->targetName;
    Sub3(corner->origin, mins, origin);
    LinkToWorld();
    if (!target)
        spawnFlags |= Mover::TrainOn;
    if (spawnFlags & Mover::TrainOn) {
        nextThinkTime = g_flServer_game_time + 0.1;
        thinkFunctionId = Mover::AdvanceToCorner;
        activator = this;
    }
}
void CSMGMTrainObject::AdvanceTrainToNextPathCorner() {
    int allowTeleport = 1;
    while (targetName) {
        CEntity* corner = PickRandomEntityByTargetName(targetName);
        if (!corner) {
            g_pEngineHost->PrintFormatted(5, "train_next: bad target %s\n", targetName);
            return;
        }
        targetName = corner->targetName;
        if (corner->spawnFlags & 1) {
            if (!allowTeleport) {
                g_pEngineHost->PrintFormatted(5, "connected teleport path_corners, see %s at %s\n",
                                             corner->className, FormatVector3IntToRingBuffer(corner->origin));
                return;
            }
            allowTeleport = 0;
            Sub3(corner->origin, mins, origin);
            LinkToWorld();
            continue;
        }
        wait = corner->damage;
        targetObject = corner;
        float dest[3];
        Sub3(corner->origin, mins, dest);
        Copy3(origin, pos1);
        Copy3(dest, pos2);
        moveState = 0;
        StartLinearOrAngularMoverToTarget(dest, Mover::ReachedCorner);
        spawnFlags |= Mover::TrainOn;
        StartSounds();
        return;
    }
}
void CSMGMTrainObject::FinishTrainMoveToPathCorner() {
    moveState = Mover::TrainLinking;
    if (g_idealWaypointCount > 0)
        g_sBotWaypointGraph.BuildMoverNavigationLinks(this);
    moveState = 0;
    if (wait) {
        StopSounds();
        if (wait > 0) {
            nextThinkTime = g_flServer_game_time + wait;
            thinkFunctionId = Mover::AdvanceToCorner;
        } else if (spawnFlags & Mover::ToggleTrain) {
            AdvanceTrainToNextPathCorner();
            spawnFlags &= ~Mover::TrainOn;
            velocity[0] = velocity[1] = velocity[2] = 0;
            nextThinkTime = 0;
        }
    } else
        AdvanceTrainToNextPathCorner();
}
void CSMGMTrainObject::InvokeBlocked(void* object) {
    CEntity* other = (CEntity*)object;
    if (!(other->serverFlags & 4) && !other->client && other->entityType != 41) {
        if (other)
            MoverBlockedObjectStub(other);
        return;
    }
    nextThinkTime = g_flServer_game_time + 0.1;
    if (g_flServer_game_time < style || !touchDebounceTime)
        return;
    style = g_flServer_game_time + 0.5;
    g_nMeans_of_death = 0;
    ApplyEntityDamageAndKnockback(other, this, this, g_vectorOrigin, origin, g_vectorOrigin,
                                  touchDebounceTime, 1, 0, 0, 0, -2);
}

static inline void ExpandBounds(float* point, float* low, float* high) {
    for (int i = 0; i < 3; ++i) {
        float v = point[i];
        if (v < low[i]) low[i] = v;
        if (v > high[i]) high[i] = v;
    }
}
void CSMGMDoorObject::CreateDoorProximityTrigger() {
    if (flags & 0x1000)
        return;
    float low[3], high[3];
    Copy3(absMin, low);
    Copy3(absMax, high);
    for (CEntity* e = team; e; e = e->team) {
        ExpandBounds(e->absMin, low, high);
        ExpandBounds(e->absMax, low, high);
    }
    low[0] -= 60;
    low[1] -= 60;
    high[0] += 60;
    high[1] += 60;
    CEntity* trigger = g_server.ServerAllocateIndexedObjectByType(ENT_DOOR_TRIGGER, 0, 0);
    Copy3(low, trigger->mins);
    Copy3(high, trigger->maxs);
    trigger->owner = this;
    trigger->solidType = 1;
    trigger->movementType = 0;
    trigger->className = "door_trigger";
    trigger->touch = (void (__cdecl*)(CEntity*, CEntity*, ShineCollisionPlane*, ShineCollisionSurface*))TouchDoorProximityTrigger;
    trigger->LinkToWorld();
    ComputeMoverTravelDuration();
}

void CSMGMPlatObject::OnSpawn() {
    moverLink.InsertAfter(&g_moverList);
    angles[0] = angles[1] = angles[2] = 0;
    solidType = 4;
    movementType = 7;
    ServerObjectSetModelByName(model);
    if (!speed) speed = 20;
    else speed *= 0.1;
    if (!speedUp) speedUp = 5;
    else speedUp *= 0.1;
    if (!deceleration) deceleration = 5;
    else deceleration *= 0.1;
    if (!touchDebounceTime) touchDebounceTime = 2;
    if (!lip) lip = 8;
    Copy3(origin, pos1);
    Copy3(origin, pos2);
    if (height)
        pos2[2] -= height;
    else
        pos2[2] -= maxs[2] - mins[2] - lip;
    CreateFloorTrigger();
    if (target)
        moveState = Mover::MovingUp;
    else {
        Copy3(pos2, origin);
        moveState = Mover::Bottom;
    }
    LinkToWorld();
    acceleration = speed;
    Copy3(angles, angles1);
    Copy3(angles, angles2);
}
void CSMGMPlatObject::CreateFloorTrigger() {
    CEntity* trigger = SpawnGenericEntity();
    trigger->touch = (void (__cdecl*)(CEntity*, CEntity*, ShineCollisionPlane*, ShineCollisionSurface*))TouchMoverFloorTrigger;
    trigger->movementType = 0;
    trigger->solidType = 1;
    trigger->owner = this;
    float low[3], high[3];
    low[0] = mins[0] + 25;
    low[1] = mins[1] + 25;
    high[0] = maxs[0] - 25;
    high[1] = maxs[1] - 25;
    high[2] = maxs[2] + 8;
    low[2] = high[2] - (pos1[2] - pos2[2] + lip);
    if (spawnFlags & 1)
        high[2] = low[2] + 8;
    if (high[0] - low[0] <= 0) {
        low[0] = (mins[0] + maxs[0]) * 0.5;
        high[0] = low[0] + 1;
    }
    if (high[1] - low[1] <= 0) {
        low[1] = (mins[1] + maxs[1]) * 0.5;
        high[1] = low[1] + 1;
    }
    Copy3(low, trigger->mins);
    Copy3(high, trigger->maxs);
    trigger->LinkToWorld();
}

static inline bool IsDoor(CEntity* entity, ShineClassHierarchyNode* type) {
    if (!type || !entity)
        return false;
    for (ShineClassHierarchyNode* p = entity->GetNode(); p && p != p->parent; p = p->parent)
        if (p == type)
            return true;
    return false;
}
void CSMGMDoorObject::OnUse(CEntity*, CEntity* source) {
    if (flags & 0x1000)
        return;
    if ((spawnFlags & Mover::ToggleDoor) && (moveState == Mover::MovingUp || moveState == Mover::Top)) {
        activator = source;
        for (CEntity* e = this; e; e = e->team)
            if (IsDoor(e, &CS_MGM_Door_ObjectMetadata::node))
                ((CSMGMDoorObject*)e)->StartDoorMotionTowardFirstEndpoint();
    } else {
        activator = source;
        for (CEntity* e = this; e; e = e->team)
            if (IsDoor(e, &CS_MGM_Door_ObjectMetadata::node))
                ((CSMGMDoorObject*)e)->StartDoorMotionTowardSecondEndpoint(source);
    }
}

static __forceinline void ModelCenter(CEntity* e, float* center) {
    Add3(e->mins, e->maxs, center);
    center[0] = e->origin[0] + 0.5f * center[0];
    center[1] = e->origin[1] + 0.5f * center[1];
    center[2] = e->origin[2] + 0.5f * center[2];
}
static __forceinline void PlayDoorSound(CSMGMDoorObject* door, char* sound) {
    if (sound) {
        float center[3];
        ModelCenter(door, center);
        door->ServerCreatePositionalSoundEvent(2, sound, center, 1);
    }
}
void CSMGMDoorObject::StartDoorMotionTowardFirstEndpoint() {
    if (maxHealth) {
        takeDamage = 1;
        health = maxHealth;
    }
    moveState = Mover::MovingDown;
    loopSound = 0;
    lightStyle = 0;
    SetLoopSound(runSound);
    PlayDoorSound(this, startSound);
    if (targetName && (spawnFlags & Mover::FireOnClosing))
        TriggerTargetEntitiesUse(this, activator);
    if (!strcmp(className, "func_door"))
        StartLinearOrAngularMoverToTarget(pos1, Mover::DoorClosed);
    else if (!strcmp(className, "func_door_rotating"))
        StopMoverAndResetVelocity(angles1, Mover::DoorClosed);
    if ((spawnFlags & Mover::StartOpen) && moveState == Mover::Top &&
        GetNode() == &CS_MGM_Door_ObjectMetadata::node)
        g_sServerCollisionWorld.SetEntityAreaPortalState(this, 1);
    LinkToWorld();
}
void CSMGMDoorObject::StartDoorMotionTowardSecondEndpoint(CEntity* source) {
    if (moveState == Mover::MovingUp)
        return;
    if (moveState == Mover::Top) {
        if (wait >= 0)
            nextThinkTime = g_flServer_game_time + wait;
        return;
    }
    loopSound = 0;
    lightStyle = 0;
    SetLoopSound(runSound);
    PlayDoorSound(this, startSound);
    if (!strcmp(className, "func_door"))
        StartLinearOrAngularMoverToTarget(pos2, Mover::DoorOpened);
    else if (!strcmp(className, "func_door_rotating"))
        StopMoverAndResetVelocity(angles2, Mover::DoorOpened);
    if (targetName && (spawnFlags & Mover::FireOnOpening))
        TriggerTargetEntitiesUse(this, source);
    if (!(spawnFlags & Mover::StartOpen) && moveState == Mover::Bottom &&
        GetNode() == &CS_MGM_Door_ObjectMetadata::node)
        g_sServerCollisionWorld.SetEntityAreaPortalState(this, 1);
    moveState = Mover::MovingUp;
    LinkToWorld();
}
void CSMGMDoorObject::FinishDoorMoveToFirstEndpoint() {
    QueueEvent(&g_Ideal_ai_event_heap, AI_EVT_MGM_WORKING, IdealEvent::MoverClose, 10, 10, 0, 0, 1024, 256);
    moveState = Mover::Top;
    loopSound = 0;
    lightStyle = 0;
    PlayDoorSound(this, stopSound);
    SetLoopSound(idleSound);
    if (targetName && (spawnFlags & Mover::FireOnOpened))
        TriggerTargetEntitiesUse(this, activator);
    if ((spawnFlags & Mover::StartOpen) && GetNode() == &CS_MGM_Door_ObjectMetadata::node)
        g_sServerCollisionWorld.SetEntityAreaPortalState(this, 0);
    if ((spawnFlags & Mover::ToggleDoor) || landingObject)
        return;
    if (wait >= 0) {
        thinkFunctionId = Mover::CloseDoor;
        nextThinkTime = g_flServer_game_time + wait;
    }
    if (g_idealWaypointCount > 0)
        g_sBotWaypointGraph.BuildMoverNavigationLinks(this);
}
void CSMGMDoorObject::FinishDoorMoveToSecondEndpoint() {
    loopSound = 0;
    lightStyle = 0;
    PlayDoorSound(this, stopSound);
    SetLoopSound(idleSound);
    if (targetName && (spawnFlags & Mover::FireOnClosed))
        TriggerTargetEntitiesUse(this, activator);
    QueueEvent(&g_Ideal_ai_event_heap, AI_EVT_MGM_WORKING, IdealEvent::MoverOpen, 10, 10, 0, 0, 1024, 256);
    moveState = Mover::Bottom;
    if (!(spawnFlags & Mover::StartOpen) && GetNode() == &CS_MGM_Door_ObjectMetadata::node)
        g_sServerCollisionWorld.SetEntityAreaPortalState(this, 0);
    if (g_idealWaypointCount > 0)
        g_sBotWaypointGraph.BuildMoverNavigationLinks(this);
}

__forceinline void CSMovedGeomModelObject::NotifyBlocked(CEntity* other) {
    IdealEventRecord* event = QueueEvent(
        &g_Ideal_ai_event_heap, AI_EVT_MGM_WORKING, IdealEvent::MoverBlocked, 0.2f, 1, 0, 0, 1024, 256);
    if (event) {
        float center[3];
        ModelCenter(this, center);
        Copy3(center, event->center);
        event->source = other;
        event->sourceNumber = other->number;
        event->sourceType = other->entityType;
    }
}
static inline void DamageBlocker(CEntity* mover, CEntity* other) {
    if (mover->touchDebounceTime > 0) {
        g_nMeans_of_death = 0;
        ApplyEntityDamageAndKnockback(other, mover, mover, g_vectorOrigin, other->origin, g_vectorOrigin,
                                     mover->touchDebounceTime, 1, 0, 0, 0, -2);
    }
}
void CSMGMDoorObject::InvokeBlocked(void* object) {
    CEntity* other = (CEntity*)object;
    if (other->entityType == 55)
        other->removedOrInvalid = 1;
    else {
        if (!(other->serverFlags & 4) && !other->client && other->entityType != 41) {
            MoverBlockedObjectStub(other);
            return;
        }
        DamageBlocker(this, other);
        if (lockedSound && g_flServer_game_time - lastLockedSoundTime > lockedSoundDelay) {
            lastLockedSoundTime = g_flServer_game_time;
            float center[3];
            Add3(mins, maxs, center);
            AddScaled3(origin, 0.5f, center, center);
            ServerCreatePositionalSoundEvent(2, lockedSound, center, 1);
        }
        NotifyBlocked(other);
        if ((spawnFlags & Mover::Crusher) || wait < 0)
            return;
        if (moveState == Mover::MovingDown)
            StartDoorMotionTowardSecondEndpoint(activator);
        else
            StartDoorMotionTowardFirstEndpoint();
    }
    nextThinkTime = g_flServer_game_time + 0.1;
}
void CSMovedGeomModelObject::InvokeBlocked(void* object) {
    CEntity* other = (CEntity*)object;
    if (other->entityType == 55)
        other->removedOrInvalid = 1;
    else {
        NotifyBlocked(other);
        if (lockedSound && g_flServer_game_time - lastLockedSoundTime > lockedSoundDelay) {
            lastLockedSoundTime = g_flServer_game_time;
            ServerCreatePositionalSoundEvent(2, lockedSound, origin, 1);
        }
        if (blocked) {
            blocked(this, other);
            return;
        }
    }
    nextThinkTime = g_flServer_game_time + 0.1;
}
void CSMGMRotateObject::OnTouch(CEntity* other, ShineCollisionPlane*, ShineCollisionSurface*) {
    if ((spawnFlags & 16) && (angularVelocity[0] || angularVelocity[1] || angularVelocity[2]))
        DamageBlocker(this, other);
}
void CSMGMRotateObject::InvokeBlocked(void* object) {
    CEntity* other = (CEntity*)object;
    if (other->entityType == 55) {
        other->removedOrInvalid = 1;
        return;
    }
    DamageBlocker(this, other);
    NotifyBlocked(other);
    Copy3(angles, netAngles);
    Copy3(angularVelocity, netAngularVelocity);
    rotationTime = g_flServer_game_time;
}

void CSMGMRotateObject::OnSpawn() {
    PrecacheRawSounds();
    moverLink.InsertAfter(&g_moverList);
    solidType = 4;
    if (spawnFlags & 32) {
        SetLoopSound(idleSound);
        movementType = 12;
    } else {
        SetLoopSound(runSound);
        movementType = 7;
    }
    moveDirection[0] = moveDirection[1] = moveDirection[2] = 0;
    if (spawnFlags & Mover::Roll) moveDirection[2] = 1;
    else if (spawnFlags & Mover::Pitch) moveDirection[0] = 1;
    else moveDirection[1] = 1;
    if (spawnFlags & 2)
        Negate3(moveDirection);
    if (!speed) speed = 100;
    if (!touchDebounceTime) touchDebounceTime = 2;
    if (spawnFlags & 1)
        OnUse(0, 0);
    ServerObjectSetModelByName(model);
    LinkToWorld();
}
static inline bool Moving(const float* v) {
    return fabs(v[0] - g_vectorOrigin[0]) > 0.031 ||
           fabs(v[1] - g_vectorOrigin[1]) > 0.031 ||
           fabs(v[2] - g_vectorOrigin[2]) > 0.031;
}
void CSMGMRotateObject::OnUse(CEntity*, CEntity*) {
    if (Moving(angularVelocity)) {
        loopSound = 0;
        lightStyle = 0;
        SetLoopSound(idleSound);
        if (stopSound)
            ServerCreatePositionalSoundEvent(2, stopSound, origin, 1);
        angularVelocity[0] = angularVelocity[1] = angularVelocity[2] = 0;
        touch = 0;
    } else {
        StartSounds();
        Scale3(moveDirection, speed, angularVelocity);
        physicsMode = 1;
        Copy3(origin, netOrigin);
        rotationType = 3;
        Copy3(angles, netAngles);
        Copy3(angularVelocity, netAngularVelocity);
        rotationTime = g_flServer_game_time;
        serverFlags |= 8;
    }
}
void CSMGMRotDoorObject::OnSpawn() {
    PrecacheRawSounds();
    SetLoopSound(idleSound);
    moverLink.InsertAfter(&g_moverList);
    angles[0] = angles[1] = angles[2] = 0;
    moveDirection[0] = moveDirection[1] = moveDirection[2] = 0;
    if (spawnFlags & Mover::DoorRoll) moveDirection[2] = 1;
    else if (spawnFlags & Mover::DoorPitch) moveDirection[0] = 1;
    else moveDirection[1] = 1;
    if (spawnFlags & Mover::ReverseDoor)
        Negate3(moveDirection);
    if (!rotationDistance) rotationDistance = 90;
    Copy3(angles, pos1);
    AddScaled3(angles, rotationDistance, moveDirection, pos2);
    distance = rotationDistance;
    movementType = 7;
    solidType = 4;
    ServerObjectSetModelByName(model);
    if (!speed) speed = 100;
    if (!speedUp) speedUp = acceleration;
    if (!deceleration) deceleration = acceleration;
    if (!damage) damage = 3;
    if (!touchDebounceTime) touchDebounceTime = 2;
    if (spawnFlags & Mover::StartOpen) {
        Copy3(pos2, angles);
        Copy3(pos1, pos2);
        Copy3(angles, pos1);
        Negate3(moveDirection);
    }
    if (health) {
        takeDamage = 1;
        maxHealth = health;
    }
    acceleration = speed;
    wait = damage;
    Copy3(pos1, angles1);
    Copy3(origin, pos1);
    Copy3(pos2, angles2);
    moveState = Mover::Bottom;
    Copy3(origin, pos2);
    LinkToWorld();
    nextThinkTime = g_flServer_game_time + 0.1;
    if (!health && !target)
        thinkFunctionId = Mover::CreateDoorTrigger;
    else
        thinkFunctionId = Mover::ComputeDuration;
}

struct EntityAttachment {
    int state;
    ShineIntrusiveLink link;
    CEntity* parent;
};
#define AttachCargo(name) do {                                                   \
    if (name) {                                                                  \
        CEntity* e = BuildTargetNameEntityChain(name);                           \
        if (e) {                                                                 \
            hasAttachedChildren = 1;                                             \
            for (; e; e = e->chain) {                                            \
                EntityAttachment* child = (EntityAttachment*)&e->unknown408;      \
                if (child) {                                                     \
                    hasAttachedChildren = 1;                                     \
                    ShineIntrusiveLink* link = &child->link;                     \
                    ShineIntrusiveLink* head = &children;                        \
                    link->next = head->next;                                     \
                    link->prev = head;                                           \
                    head->next = link;                                           \
                    link->next->prev = link;                                     \
                    child->parent = this;                                        \
                }                                                                \
                e->origin[0] -= origin[0];                                       \
                e->origin[1] -= origin[1];                                       \
                e->origin[2] -= origin[2];                                       \
                e->cargoOrigin[0] = e->origin[0];                                \
                e->cargoOrigin[1] = e->origin[1];                                \
                e->cargoOrigin[2] = e->origin[2];                                \
                e->cargoAngles[0] = -e->angles[0];                               \
                e->cargoAngles[1] = -e->angles[1];                               \
                e->cargoAngles[2] = -e->angles[2];                               \
            }                                                                    \
        }                                                                        \
    }                                                                            \
} while (0)
void CSMovedGeomModelObject::ResolveTarget() {
    for (int i = 0; i < 20; ++i) {
        CWaypointClusterEntry& entry = waypointClusters.entries[i];
        if (!entry.targetName)
            continue;
        entry.target = PickRandomEntityByTargetName(entry.targetName);
        if (entry.target)
            entry.target->landingObject = this;
        waypointClusters.count = i + 1;
    }
    AttachCargo(cargoNames[0]);
    AttachCargo(cargoNames[1]);
    AttachCargo(cargoNames[2]);
    AttachCargo(cargoNames[3]);
    AttachCargo(cargoNames[4]);
    AttachCargo(cargoNames[5]);
    AttachCargo(cargoNames[6]);
    AttachCargo(cargoNames[7]);
    AttachCargo(cargoNames[8]);
    AttachCargo(cargoNames[9]);
    AttachCargo(cargoNames[10]);
    AttachCargo(cargoNames[11]);
    AttachCargo(cargoNames[12]);
    AttachCargo(cargoNames[13]);
    AttachCargo(cargoNames[14]);
    AttachCargo(cargoNames[15]);
}
#undef AttachCargo

void CSMovedGeomModelObject::ComputeMoverTravelDuration() {
    if (flags & 0x1000)
        return;
    float length = fabs(distance);
    float time = length / acceleration;
    float rate = length / time;
    float ratio = rate / acceleration;
    if (speedUp == acceleration) speedUp = rate;
    else speedUp *= ratio;
    if (deceleration == acceleration) deceleration = rate;
    else deceleration *= ratio;
    acceleration = rate;
}
void CSMovedGeomModelObject::StopMoverAndResetVelocity(float* dest, int done) {
    angularVelocity[0] = angularVelocity[1] = angularVelocity[2] = 0;
    moveDone = done;
    Copy3(dest, finalPosition);
    nextThinkTime = g_flServer_game_time + 0.1;
    thinkFunctionId = Mover::StartAngularMove;
}
void CSMovedGeomModelObject::StartLinearOrAngularMoverToTarget(float* dest, int done) {
    velocity[0] = velocity[1] = velocity[2] = 0;
    if (!unknown414)
        Sub3(dest, origin, travelDirection);
    else
        Sub3(dest, cargoOrigin, travelDirection);
    totalTravel = Normalize3(travelDirection);
    moveDone = done;
    Copy3(dest, finalPosition);
    if (acceleration == speedUp && acceleration == deceleration)
        UpdateMoverStepThresholdState();
    else {
        currentSpeed = 0;
        thinkFunctionId = Mover::UpdateVelocity;
        nextThinkTime = g_flServer_game_time + 0.1;
    }
}
__forceinline void CSMovedGeomModelObject::GetAngularDelta(float* delta) {
    if (!unknown414) {
        if (moveState == Mover::MovingUp) Sub3(angles2, angles, delta);
        else Sub3(angles1, angles, delta);
    } else {
        if (moveState == Mover::MovingUp) Sub3(angles2, cargoAngles, delta);
        else Sub3(angles1, cargoAngles, delta);
    }
}
static inline void ScaleAngular(float* v, double rate, float* out) {
    out[0] = (float)rate * v[0];
    out[1] = (float)rate * v[1];
    out[2] = (float)rate * v[2];
}
void CSMovedGeomModelObject::StartMoverToSelectedEndpoint() {
    float delta[3];
    GetAngularDelta(delta);
    float time = Length3(delta) / acceleration;
    if (time < 0.1) {
        UpdateAngularMoverVelocityPhase();
        return;
    }
    ScaleAngular(delta, 1.0 / time, angularVelocity);
    nextThinkTime = g_flServer_game_time + time;
    thinkFunctionId = Mover::UpdateAngularVelocity;
}
void CSMovedGeomModelObject::UpdateAngularMoverVelocityPhase() {
    float delta[3];
    GetAngularDelta(delta);
    if (!Moving(delta)) {
        RotateMoverAndAttachedChildren();
        return;
    }
    Scale3(delta, 10, angularVelocity);
    thinkFunctionId = Mover::FinishAngularMove;
    nextThinkTime = g_flServer_game_time + 0.1;
}
void CSMovedGeomModelObject::RotateMoverAndAttachedChildren() {
    float delta[3];
    if (!unknown414)
        Sub3(finalPosition, angles, delta);
    else
        Sub3(finalPosition, cargoAngles, delta);
    for (CEntity* e = this; e; e = e->team) {
        e->angularVelocity[0] = e->angularVelocity[1] = e->angularVelocity[2] = 0;
        if (attachment.next == &attachment) {
            Add3(e->angles, delta, e->angles);
            NormalizeThreeAngles(e->angles);
        } else {
            Add3(e->cargoAngles, delta, e->cargoAngles);
            NormalizeThreeAngles(e->cargoAngles);
        }
    }
    g_serverMovement.EntityMoveAttachedChildren(this, g_vectorOrigin, delta);
    DispatchMoverPendingState();
}
void CSMovedGeomModelObject::UpdateMoverStepThresholdState() {
    if (acceleration * 0.1 >= totalTravel) {
        ComputeMoverMotionSchedule();
        return;
    }
    Scale3(travelDirection, acceleration, velocity);
    float time = totalTravel / acceleration;
    if (!unknown414) {
        physicsMode = 4;
        Copy3(origin, netOrigin);
        Copy3(velocity, positionDelta);
        positionTime = g_flServer_game_time;
        positionDuration = time;
        serverFlags |= 8;
    }
    nextThinkTime = g_flServer_game_time + time;
    thinkFunctionId = Mover::ScheduleMotion;
}
void CSMovedGeomModelObject::MoveLinearMoverAndAttachedChildren() {
    float delta[3];
    Sub3(finalPosition, origin, delta);
    for (CEntity* e = this; e; e = e->team) {
        if (!e->unknown414) {
            Add3(e->origin, delta, e->origin);
            Copy3(origin, netOrigin);
            positionDelta[0] = positionDelta[1] = positionDelta[2] = 0;
            positionTime = g_flServer_game_time;
        } else
            Add3(e->cargoOrigin, delta, e->cargoOrigin);
        e->velocity[0] = e->velocity[1] = e->velocity[2] = 0;
        physicsMode = 0;
        serverFlags &= ~8;
    }
    g_serverMovement.EntityMoveAttachedChildren(this, delta, g_vectorOrigin);
    DispatchMoverPendingState();
}

#define RampDistance(rate, step) (((rate) / (step) + 1) * (rate) * 0.5f)
static inline float BrakeDistance(float rate, float step) {
    return RampDistance(rate, step);
}
void CSMovedGeomModelObject::UpdateMoverAccelerationPhase() {
    peakSpeed = acceleration;
    if (totalTravel < speedUp) {
        currentSpeed = totalTravel;
        return;
    }
    float rising = RampDistance(acceleration, speedUp);
    float falling = RampDistance(acceleration, deceleration);
    if (totalTravel - rising - falling < 0) {
        float factor = (speedUp + deceleration) / (speedUp * deceleration);
        peakSpeed = (sqrt(4 - 4 * (factor * (-2 * totalTravel))) - 2.0) / (2 * factor);
        falling = BrakeDistance(peakSpeed, deceleration);
    }
    decelTravel = falling;
}
#undef RampDistance
void CSMovedGeomModelObject::UpdateMoverDecelerationPhase() {
    if (totalTravel <= decelTravel) {
        if (totalTravel < decelTravel) {
            if (endSpeed) {
                currentSpeed = endSpeed;
                endSpeed = 0;
                return;
            }
            if (currentSpeed > deceleration)
                currentSpeed -= deceleration;
        }
        return;
    }
    if (currentSpeed == peakSpeed && totalTravel - currentSpeed < decelTravel) {
        float first = totalTravel - decelTravel;
        float second = peakSpeed * (1.0 - first / peakSpeed);
        currentSpeed = peakSpeed;
        endSpeed = peakSpeed - deceleration * (second / (first + second));
        return;
    }
    if (currentSpeed < acceleration) {
        float old = currentSpeed;
        currentSpeed += speedUp;
        if (currentSpeed > acceleration)
            currentSpeed = acceleration;
        if (totalTravel - currentSpeed < decelTravel) {
            float first = totalTravel - decelTravel;
            float rising = (old + peakSpeed) * 0.5;
            float second = peakSpeed * (1.0 - first / rising);
            float sum = first + second;
            float fraction = second / sum;
            currentSpeed = rising * (first / sum) + peakSpeed * fraction;
            endSpeed = peakSpeed - deceleration * fraction;
        }
    }
}
void CSMovedGeomModelObject::UpdateMoverTargetAndVelocity() {
    float delta[3], direction[3];
    if (unknown414) Sub3(finalPosition, cargoOrigin, delta);
    else Sub3(finalPosition, origin, delta);
    totalTravel = Length3(delta);
    if (!currentSpeed)
        UpdateMoverAccelerationPhase();
    UpdateMoverDecelerationPhase();
    Copy3(travelDirection, direction);
    Normalize3(direction);
    direction[0] *= currentSpeed;
    direction[1] *= currentSpeed;
    direction[2] *= currentSpeed;
    Copy3(direction, velocity);
    int reverse = Dot3(delta, direction) < 0 ? -1 : 0;
    if (totalTravel > currentSpeed * 1.25 && reverse != -1) {
        Scale3(travelDirection, currentSpeed * 10, velocity);
        nextThinkTime = g_flServer_game_time + 0.1;
        thinkFunctionId = Mover::UpdateVelocity;
    } else
        StepMoverTowardTarget();
}
void CSMovedGeomModelObject::ComputeMoverMotionSchedule() {
    float delta[3];
    if (!unknown414) Sub3(finalPosition, origin, delta);
    else Sub3(finalPosition, cargoOrigin, delta);
    float remaining = Length3(delta);
    totalTravel = remaining;
    if (!remaining) {
        MoveLinearMoverAndAttachedChildren();
        return;
    }
    float rate = Length3(velocity);
    int reverse = Dot3(delta, velocity) < 0 ? -1 : 0;
    if ((int)(remaining / (rate * 0.1)) >= 1.0 && !reverse) {
        nextThinkTime = g_flServer_game_time + 0.1;
        if (!unknown414) {
            Copy3(origin, netOrigin);
            Copy3(velocity, positionDelta);
            positionDuration = remaining / rate;
            positionTime = g_flServer_game_time;
        }
        return;
    }
    Scale3(travelDirection, remaining * 10.0, velocity);
    if (reverse == -1)
        Negate3(velocity);
    if (!unknown414) {
        Copy3(origin, netOrigin);
        Copy3(velocity, positionDelta);
        positionTime = g_flServer_game_time;
        positionDuration = totalTravel / Length3(velocity);
    }
    lastMoveTime = g_flServer_game_time;
    thinkFunctionId = Mover::FinishLinearMove;
    nextThinkTime = g_flServer_game_time + 0.1;
}
void CSMovedGeomModelObject::StepMoverTowardTarget() {
    if (!totalTravel) {
        MoveLinearMoverAndAttachedChildren();
        return;
    }
    float delta[3], direction[3];
    if (!unknown414) Sub3(finalPosition, origin, delta);
    else Sub3(finalPosition, cargoOrigin, delta);
    float remaining = Length3(delta);
    totalTravel = remaining;
    Copy3(travelDirection, direction);
    Normalize3(direction);
    direction[0] = direction[0] * currentSpeed * 10;
    direction[1] = direction[1] * currentSpeed * 10;
    direction[2] = direction[2] * currentSpeed * 10;
    Copy3(direction, velocity);
    int reverse = Dot3(delta, direction) < 0 ? -1 : 0;
    if ((int)(remaining / currentSpeed) > 1.0 && !reverse) {
        nextThinkTime = g_flServer_game_time + 0.1;
        Scale3(travelDirection, currentSpeed * 10, velocity);
        // The base mover dispatcher has no case for this ID.
        thinkFunctionId = 8;
        if (attachment.next == &attachment) {
            Copy3(origin, netOrigin);
            Copy3(velocity, positionDelta);
            positionTime = g_flServer_game_time;
            positionDuration = totalTravel / currentSpeed * 10;
        }
        return;
    }
    Scale3(travelDirection, remaining * 10.0, velocity);
    if (reverse == -1)
        Negate3(velocity);
    if (!unknown414) {
        Copy3(origin, netOrigin);
        Copy3(velocity, positionDelta);
        positionTime = g_flServer_game_time;
        positionDuration = totalTravel / Length3(velocity);
    }
    lastMoveTime = g_flServer_game_time;
    thinkFunctionId = Mover::FinishLinearMove;
    nextThinkTime = g_flServer_game_time + 0.1;
}
