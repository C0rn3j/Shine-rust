#include "factories/server_objects.h"
#include "ideal_event_types.h"
#include "registration_targets.h"
#include "server_movement.h"
#include "entity_geometry.h"
#include "mover_types.h"
#include "mover_think.h"
#include "crane.h"
#include "box_stack.h"
#include "path_corner.h"
#include "movement_triggers.h"
#include "console_variables.h"
#include "eng_types.h"
#include "startup.h"

#include "server_services.h"
#include "item_defs.h"
#include "item_pickup.h"
#include "item_types.h"

extern "C" {
extern float g_flServer_game_time;
extern NetworkCvar g_cvar_w_sonicinitdamageradius, g_cvar_w_sonicmaxdamage;
extern NetworkCvar g_cvar_w_sonicpreparebuhhhtime;
extern NetworkCvar g_cvar_i_Respawn_Ammo, g_cvar_i_Respawn_Armor, g_cvar_i_Respawn_Health;
extern NetworkCvar g_cvar_i_Respawn_Megalealth, g_cvar_i_Respawn_MediPack;
extern NetworkCvar g_cvar_i_Respawn_PowerUp, g_cvar_i_Respawn_Weapon, g_cvar_i_Respawn_RLauncher;
void __cdecl TriggerTargetEntitiesUse(CEntity*, CEntity*);
void __cdecl ServerQueueClientFormattedMessage14(CServer*, CClient*, char*, ...);
extern CEntity* g_pDom_cpoint_list_head;
extern ShineEngineHost* g_pEngineHost;
char* __cdecl FormatVector3IntToRingBuffer(float*);
CEntity* __cdecl PickRandomEntityByTargetName(char*);
int __cdecl PickupOrActivateItemEntity(CSBaseItemObject*, CEntity*);
__declspec(dllimport) int __cdecl rand();
double __cdecl sqrt(double);
__declspec(dllimport) double __cdecl floor(double);
#pragma intrinsic(sqrt)
}
extern float g_vectorOrigin[3];
extern CServer g_server;

CSMovedObject::CSMovedObject() {
    collisionSpheres = 0;
    previousVelocity[0] = previousVelocity[1] = previousVelocity[2] = 0;
    previousAngularVelocity[0] = previousAngularVelocity[1] = previousAngularVelocity[2] = 0;
    linearFriction = 0;
    unknown4c4 = moverState = 0;
    unknown4c0 = unknown4bc = 0;
    linearDamping = 0;
    angularFriction = 0;
    angularDamping = 0;
    force[0] = force[1] = force[2] = 0;
    linearDampingMode = 0;
    torque[0] = torque[1] = torque[2] = 0;
    angularDampingMode = 0;
    mass = 0;
    baseAngles[0] = baseAngles[1] = baseAngles[2] = 0;
    rotationAxis[0] = rotationAxis[1] = rotationAxis[2] = 0;
    rotationAngle = 0;
    rotationSpeed = 0;
    limitSpeed = 0;
    maxSpeed = 0;
}

float* CSMovedObject::ClearEntityPhysicsVector4CC() {
    float* f = force;
    f[0] = 0;
    f[1] = 0;
    f[2] = 0;
    return f;
}

CSAnyThingObject::CSAnyThingObject() {}
CSBoxObject::CSBoxObject() {
    boxState[0] = boxState[1] = boxState[2] = 0;
    collisionSpheres = g_boxCollisionSpheres;
}

CSBuhhObject::CSBuhhObject() {}
CSVolumeBuhhObject::CSVolumeBuhhObject() {
    radiusDefaults[0] = 256;
    radiusDefaults[1] = 256;
    radiusDefaults[2] = 256;
    double radius = g_cvar_w_sonicinitdamageradius.numericValue;
    baseRadius = effectiveRadius = radius;
    damageDefaults[0] = 256;
    damageDefaults[1] = 256;
    damageDefaults[2] = 256;
    double damage = g_cvar_w_sonicmaxdamage.numericValue;
    baseDamage = effectiveDamage = damage;
    stage = 0;
}

CSBaseItemObject::CSBaseItemObject() {
    itemCount = 0;
    respawnDelay = 0;
    randomRespawnDelay = 0;
    itemLink.Reset();
}

CSBaseItemObject::~CSBaseItemObject() {
    itemLink.Unlink();
}

CSAmmoItemObject::CSAmmoItemObject() {}
CSArmorItemObject::CSArmorItemObject() {}
CSHealthItemObject::CSHealthItemObject() {}
CSWeaponItemObject::CSWeaponItemObject() {}
CSMedicalPackObject::CSMedicalPackObject() {
    if (g_pServer_game_rules->settings->tactical != 1)
        removedOrInvalid = 1;
    else
        removedOrInvalid = 0;
}

CSEntityObject::CSEntityObject() {}
CSBotObject::CSBotObject() {
    botSlot = -1;
    botLink.Reset();
    lastPartialGroundCheckTime = 0;
}
CSBotObject::~CSBotObject() {
    BotBroadcastRemovalMessages();
    botLink.Unlink();
    botLink.Reset();
}

CSServiceObject::CSServiceObject() {
    serviceSpeed = 0;
    unknown46c = 0;
}
CSPathCornerObject::CSPathCornerObject() {
    for (int i = 0; i < MaxAlternateTargets; ++i) {
        alternateTargets[i][TargetName] = 0;
        alternateTargets[i][Unknown04] = 0;
        alternateTargets[i][TargetWeight] = 0;
    }
    alternateTargetCount = 0;
}
CSAirCarPathCornerObject::CSAirCarPathCornerObject() {
    unknown4ec = 0;
    maxNormalSpeed = 0;
    occupied = 0;
    unknown4f8[1] = unknown4f8[2] = 0;
    unknown4f8[0] = unknown4f8[3] = 0;
}
CSAirCarLandingObject::CSAirCarLandingObject() {
    landingState = 0;
    landingPlatform = 0;
}
CSAirCarBirthObject::CSAirCarBirthObject() {
    modelDonor = 0;
    unknown478 = 0;
    unknown480 = 0;
    unknown484 = 0;
    unknown488 = 0;
    birthFreq2 = 0;
    birthFreq1 = 0;
    totalWeight = 0;
}
CSBoxStackObject::CSBoxStackObject() {
    boxCount = 0;
    maxBoxCount = 10;
}
CSCranPathCornerObject::CSCranPathCornerObject() {}
CSTeleporterDestObject::CSTeleporterDestObject() {}

CSTriggerObject::CSTriggerObject() {
    teamNumber = 0;
    triggerName = 0;
}
CSJumpPadTriggerObject::CSJumpPadTriggerObject() {
    jumpVelocity[0] = jumpVelocity[1] = jumpVelocity[2] = 0;
    jumpAngles[0] = jumpAngles[1] = jumpAngles[2] = 0;
}
CSTeleportTriggerObject::CSTeleportTriggerObject() {}
CSTriggerPushObject::CSTriggerPushObject() {
    pushVelocity[0] = pushVelocity[1] = pushVelocity[2] = MovementTrigger::UnsetAngle;
    gamma = 0;
}
CSMGMBreakableObject::CSMGMBreakableObject() {
    debrisCount = 10;
    respawnTime = 10;
    initialHealth = 30;
}
CSMGMButtonObject::CSMGMButtonObject() {}
CSMGMCranObject::CSMGMCranObject() {}
CSMGMDoorObject::CSMGMDoorObject() {
    modelName = 0;
    thinkFunctionId = Mover::CreateDoorTrigger;
}

CSMovedObject::~CSMovedObject() {}
CSAnyThingObject::~CSAnyThingObject() {}
CSBoxObject::~CSBoxObject() {}
CSBuhhObject::~CSBuhhObject() {}
CSVolumeBuhhObject::~CSVolumeBuhhObject() {}
CSAmmoItemObject::~CSAmmoItemObject() {}
CSArmorItemObject::~CSArmorItemObject() {}
CSHealthItemObject::~CSHealthItemObject() {}
CSMedicalPackObject::~CSMedicalPackObject() {}
CSWeaponItemObject::~CSWeaponItemObject() {}
CSEntityObject::~CSEntityObject() {}
CSServiceObject::~CSServiceObject() {}
CSPathCornerObject::~CSPathCornerObject() {}
CSAirCarPathCornerObject::~CSAirCarPathCornerObject() {}
CSAirCarLandingObject::~CSAirCarLandingObject() {}
CSAirCarBirthObject::~CSAirCarBirthObject() {}
CSBoxStackObject::~CSBoxStackObject() {}
CSCranPathCornerObject::~CSCranPathCornerObject() {}
CSTeleporterDestObject::~CSTeleporterDestObject() {}
CSTriggerObject::~CSTriggerObject() {}
CSJumpPadTriggerObject::~CSJumpPadTriggerObject() {}
CSTeleportTriggerObject::~CSTeleportTriggerObject() {}
CSTriggerPushObject::~CSTriggerPushObject() {}
CSMGMBreakableObject::~CSMGMBreakableObject() {}
CSMGMButtonObject::~CSMGMButtonObject() {}
CSMGMCranObject::~CSMGMCranObject() {}
CSMGMDoorObject::~CSMGMDoorObject() {}

int CSBoxObject::GetClassSize() { return sizeof(*this); }
int CSVolumeBuhhObject::GetClassSize() { return sizeof(*this); }
int CSBaseItemObject::GetClassSize() { return sizeof(*this); }
int CSBotObject::GetClassSize() { return sizeof(*this); }
int CSAirCarLandingObject::GetClassSize() { return sizeof(*this); }
int CSAirCarBirthObject::GetClassSize() { return sizeof(*this); }
int CSBoxStackObject::GetClassSize() { return sizeof(*this); }
int CSCranPathCornerObject::GetClassSize() { return sizeof(*this); }
int CSServiceObject::GetClassSize() { return sizeof(*this); }
int CSJumpPadTriggerObject::GetClassSize() { return sizeof(*this); }
int CSTriggerObject::GetClassSize() { return sizeof(*this); }
int CSTriggerPushObject::GetClassSize() { return sizeof(*this); }
int CSMGMBreakableObject::GetClassSize() { return sizeof(*this); }
int CSMovedGeomModelObject::GetClassSize() { return sizeof(*this); }
int CSMGMCranObject::GetClassSize() { return sizeof(*this); }

bool CSBaseItemObject::Pickup(CEntity*) { return false; }
bool CSBotObject::SlotB4() { return false; }

// Each class tries its own map fields before its parent's. VC6 inlines
// the lookup chain down to the shared CEntity parser.
extern "C" {
extern ShineTypedFieldDescriptor itemFields[], botFields[], landingFields[], airPathFields[];
extern ShineTypedFieldDescriptor pathFields[], serviceFields[], birthFields[], stackFields[];
extern ShineTypedFieldDescriptor jumpFields[], triggerFields[], moverFields[], pushFields[];
extern ShineTypedFieldDescriptor breakableFields[], craneFields[];
extern ShineTypedFieldDescriptor movedSaveFields[], botSaveFields[], pushSaveFields[];
}

#define OBJECT_FIELDS(type, parent, fields)                                  \
    __forceinline int type::ParseKeyValue(char* key, char* value) {         \
        if (!key || !value || !FindCaseInsensitiveEntry(key, value, fields, 0)) \
            return 0;                                                       \
        return parent::ParseKeyValue(key, value);                            \
    }                                                                       \
    __forceinline void type::PrintFieldDescriptors(_iobuf* file) {          \
        if (file) {                                                         \
            PrintTypedFieldDescriptors(file, fields);                       \
            parent::PrintFieldDescriptors(file);                             \
        }                                                                   \
    }

OBJECT_FIELDS(CSBaseItemObject, CEntity, itemFields)
OBJECT_FIELDS(CSBotObject, CEntity, botFields)
OBJECT_FIELDS(CSServiceObject, CEntity, serviceFields)
OBJECT_FIELDS(CSPathCornerObject, CSServiceObject, pathFields)
OBJECT_FIELDS(CSAirCarPathCornerObject, CSPathCornerObject, airPathFields)
OBJECT_FIELDS(CSAirCarLandingObject, CSAirCarPathCornerObject, landingFields)
OBJECT_FIELDS(CSAirCarBirthObject, CSServiceObject, birthFields)
OBJECT_FIELDS(CSBoxStackObject, CSServiceObject, stackFields)
OBJECT_FIELDS(CSMovedGeomModelObject, CEntity, moverFields)
OBJECT_FIELDS(CSTriggerObject, CSMovedGeomModelObject, triggerFields)
OBJECT_FIELDS(CSJumpPadTriggerObject, CSTriggerObject, jumpFields)
OBJECT_FIELDS(CSTriggerPushObject, CSTriggerObject, pushFields)
OBJECT_FIELDS(CSMGMBreakableObject, CSMovedGeomModelObject, breakableFields)
OBJECT_FIELDS(CSMGMCranObject, CSMovedGeomModelObject, craneFields)
#undef OBJECT_FIELDS

#define SAVE_FIELDS(type, parent, fields)                                  \
    void type::WriteFields(void* file) {                                   \
        parent::WriteFields(file);                                         \
        WriteFieldTable((_iobuf*)file, fields, 0);                         \
    }                                                                      \
    int type::ReadFields(char* key, char* value) {                         \
        if (!FindCaseInsensitiveEntry(key, value, fields, 0))              \
            return 0;                                                      \
        return parent::ReadFields(key, value);                             \
    }

SAVE_FIELDS(CSMovedObject, CEntity, movedSaveFields)
SAVE_FIELDS(CSBaseItemObject, CSMovedObject, itemFields)
SAVE_FIELDS(CSBotObject, CSMovedObject, botSaveFields)
SAVE_FIELDS(CSTriggerPushObject, CSMovedGeomModelObject, pushSaveFields)
#undef SAVE_FIELDS

void CSMovedObject::ResolveSavedFields() {
    ServerObjectResolveSavedObjectIdFields(movedSaveFields);
    CEntity::ResolveSavedFields();
}
void CSBotObject::ResolveSavedFields() {
    ServerObjectResolveSavedObjectIdFields(botSaveFields);
    CSMovedObject::ResolveSavedFields();
}
void CSTriggerPushObject::ResolveSavedFields() {
    ServerObjectResolveSavedObjectIdFields(pushSaveFields);
    CSMovedGeomModelObject::ResolveSavedFields();
}

void CSBoxObject::OnSpawn() {
    movementType = 15;
    if (!mass)
        mass = 75;
    float scale = speed;
    float* v = velocity;
    v[0] *= scale;
    v[1] *= scale;
    v[2] *= scale;
    flags |= 0x4000;
    serverFlags &= ~1;
    solidType = 6;
    if (!model) {
        ServerObjectSetModelByName("cube.smd");
        mins[0] = mins[1] = mins[2] = -31;
        maxs[0] = maxs[1] = maxs[2] = 31;
    } else {
        ServerObjectSetModelByName(model);
        flags &= ~0x4000;
        solidType = 4;
    }
    LinkToWorld();
}

void CSBuhhObject::OnSpawn() {
    force[0] = force[1] = force[2] = 0;
    mins[0] = mins[1] = mins[2] = -32;
    torque[0] = torque[1] = torque[2] = 0;
    angles[0] = angles[1] = angles[2] = 0;
    velocity[0] = velocity[1] = velocity[2] = 0;
    angularVelocity[0] = angularVelocity[1] = angularVelocity[2] = 0;
    maxs[0] = maxs[1] = maxs[2] = 32;
    nextThinkTime = g_flServer_game_time + 0.1;
    solidType = 0;
    movementType = 0;
    LinkToWorld();
}

void CSBuhhObject::OnThink() {
    RunBuhhEffect();
    removedOrInvalid = 1;
}

void CSVolumeBuhhObject::OnSpawn() {
    className = "VolumeBuhh";
    ServerObjectRandomizeAngularVelocity(450);
    mins[0] = mins[1] = mins[2] = -160;
    force[0] = force[1] = force[2] = 0;
    torque[0] = torque[1] = torque[2] = 0;
    angles[0] = angles[1] = angles[2] = 0;
    velocity[0] = velocity[1] = velocity[2] = 0;
    maxs[0] = maxs[1] = maxs[2] = 160;
    nextThinkTime = g_flServer_game_time + g_cvar_w_sonicpreparebuhhhtime.GetInteger();
    solidType = 0;
    movementType = 8;
    stage = 0;
    startTime = g_flServer_game_time;
    LinkToWorld();
    ServerObjectAddNetworkEvent(82, 0);
}

float CSVolumeBuhhObject::VolumeBuhhComputeTimeFactor() {
    float time = (g_flServer_game_time - startTime) * 4.0;
    float a = time * 0.2 + 0.7;
    float factor = (1.1 - time) * -0.7 / (a * a);
    if (factor > 1)
        factor = 1;
    return factor;
}

float CSVolumeBuhhObject::VolumeBuhhComputeDistanceTimeFactor(float* point) {
    float x = origin[0] - point[0], y = origin[1] - point[1], z = origin[2] - point[2];
    float distance = (float)sqrt(x*x + y*y + z*z);
    if (distance < effectiveRadius) {
        float time = g_flServer_game_time - startTime;
        if (time > 10)
            return 0;
        float scale = (10 - time) * distance * 3 / effectiveRadius;
        return scale / (scale + 1) * scale;
    }
    return 0;
}

void CSVolumeBuhhObject::VolumeBuhhScaleFromRadialTraces(ServerTraceResult* rays) {
    float scale = 0;
    for (int i = 0; i < 26; i++)
        if (!(rays[i].surface->flags & 4))
            scale += 1.0 - sqrt(rays[i].fraction);
    scale += 1;
    effectiveRadius *= sqrt(scale);
    effectiveRadiusSquared = effectiveRadius * effectiveRadius;
    effectiveDamage *= scale;
}

bool CSBaseItemObject::ItemInvokePickupCallback(CEntity* picker, int) {
    if (picker->playerState && itemDef && itemDef->pickup)
        return itemDef->pickup(this, picker) != 0;
    return false;
}

bool CSPowerupItemObject::Pickup(CEntity* picker) {
    return PickupOrActivateItemEntity(this, picker) != 0;
}

bool CSAmmoItemObject::Pickup(CEntity* picker) {
    if (WrongAssaultTeam(this, picker))
        return false;
    if (!ItemInvokePickupCallback(picker, itemCount))
        return false;
    float delay = g_cvar_i_Respawn_Ammo.numericValue;
    HideAndScheduleRespawn(delay);
    NotifyPickup(picker);
    return true;
}

bool CSArmorItemObject::Pickup(CEntity* picker) {
    if (!picker->playerState)
        return false;
    if (WrongAssaultTeam(this, picker))
        return false;
    if (!itemDef)
        return false;
    if (picker->entityType == 42)
        return false;
    int picked = g_items[itemDef - g_items].pickup(this, picker);
    if (picked) {
        float delay = g_cvar_i_Respawn_Armor.numericValue;
        switch (spawnParam) {
        case Item::CombatArmor: HideAndScheduleRespawn(delay); break;
        case Item::BodyArmor: HideAndScheduleRespawn(delay); break;
        }
        NotifyPickup(picker);
    }
    return (bool)picked;
}

bool CSMedicalPackObject::Pickup(CEntity* picker) {
    if (WrongAssaultTeam(this, picker))
        return false;
    if (!itemDef)
        return false;
    if (picker->entityType == 42)
        return false;
    int picked = g_items[itemDef - g_items].pickup(this, picker);
    if (picked) {
        float delay = g_cvar_i_Respawn_MediPack.numericValue;
        HideAndScheduleRespawn(delay);
        NotifyPickup(picker);
    }
    return (bool)picked;
}

void CSBaseItemObject::OnTouch(CEntity* other, ShineCollisionPlane* plane, ShineCollisionSurface* surface) {
    if (touch) {
        touch(this, other, plane, surface);
        return;
    }
    if ((spawnFlags & 0x8000) && surface && (surface->flags & 4) && plane->normal[2] != -1.0) {
        removedOrInvalid = 1;
        return;
    }
    if (other->health < 1 || other->entityType == 42)
        return;
    if (other->playerState && !Pickup(other))
        return;
    if (spawnFlags & 0x8000)
        removedOrInvalid = 1;
}

extern "C" float __cdecl GetItemRespawnDurationById(int item) {
    switch (item) {
    case Item::MedicalPack: return g_cvar_i_Respawn_MediPack.numericValue;
    case Item::SmallHealth: case Item::Health: case Item::LargeHealth:
        return g_cvar_i_Respawn_Health.numericValue;
    case Item::MegaHealth: return g_cvar_i_Respawn_Megalealth.numericValue;
    case Item::Bullets: case Item::Shells: case Item::Rockets: case Item::Grenades:
    case Item::Cells: case Item::Slugs: case Item::ElektraAmmo:
        return g_cvar_i_Respawn_Ammo.numericValue;
    // The release skips Elektra (16), so it gets the default 30 seconds.
    case 12: case Item::PlasmaGun: case Item::HyperBlaster: case Item::Supersonic:
    case Item::MachineGun: case Item::Shotgun: case Item::LaserCannon: case Item::GrenadeLauncher: case 21:
    case 23: case Item::SuperShotgun: case Item::Railgun: case 26: case 27: case 28:
        return g_cvar_i_Respawn_Weapon.numericValue;
    case Item::RocketLauncher: return g_cvar_i_Respawn_RLauncher.numericValue;
    case Item::CombatArmor: case Item::BodyArmor: return g_cvar_i_Respawn_Armor.numericValue;
    case Item::Fatality: case Item::Boomerang: case Item::Protector:
        return g_cvar_i_Respawn_PowerUp.numericValue;
    case Item::RedFlag: case Item::BlueFlag: case 36: return 30;
    }
    return 30;
}

float CSBaseItemObject::GetRespawnDelay(float delay) {
    if (delay > 0)
        return delay;
    float fraction = (rand() & 32767) * (1.0f / 32767);
    return respawnDelay + fraction * randomRespawnDelay;
}

void CSBaseItemObject::HideAndScheduleRespawn(float delay) {
    serverFlags |= 1;
    solidType = 0;
    nextThinkTime = GetRespawnDelay(delay) + g_flServer_game_time;
    thinkFunctionId = 1;
    LinkToWorld();
}

void CSBaseItemObject::RespawnThink() {
    ServerObjectAddSoundEvent(-1, "items/poweruprespawn.wav", 0);
    serverFlags &= ~1;
    solidType = 1;
    LinkToWorld();
    thinkFunctionId = 0;
    QueueEvent(&g_Ideal_ai_event_heap, AI_EVT_ITEM_ACTION, IdealEvent::ItemBorn, 0.15f, 1, 0, 0, 1024, 256);
}

void CSBaseItemObject::OnThink() {
    if (think)
        think(this);
    else switch (thinkFunctionId) {
    case 1: RespawnThink(); break;
    case 2: removedOrInvalid = 1; break;
    }
}

void CSBaseItemObject::ResolveTarget() {
    CEntity::ResolveTarget();
    if (!(spawnFlags & 0x1000))
        DropToWorld();
    LinkToWorld();
}

void CSBaseItemObject::DropToWorld() {
    float end[3];
    end[0] = origin[0];
    end[1] = origin[1];
    end[2] = origin[2];
    end[2] -= 2000;
    ServerTraceResult trace;
    trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
        origin, mins, maxs, end, 0, 0x103, 0);
    if (!trace.startSolid && trace.fraction != 1) {
        origin[0] = trace.endPosition[0];
        origin[1] = trace.endPosition[1];
        origin[2] = trace.endPosition[2];
    }
}

static inline float RandomAimComponent() {
    float r = (rand() & 32767) * (1.0f / 32767) - 0.5;
    return r + r;
}
extern "C" void __cdecl BotGenerateRandomAimOffset(float* offset) {
    if (offset) {
        offset[0] = RandomAimComponent() * 13.0;
        offset[1] = RandomAimComponent() * 13.0;
        offset[2] = RandomAimComponent() * 29.0;
    }
}

void CSAirCarLandingObject::OnSpawn() {
    CSAirCarPathCornerObject::OnSpawn();
    movementType = 14;
    mins[0] = mins[1] = mins[2] = -32;
    maxs[0] = maxs[1] = maxs[2] = 32;
    solidType = 1;
    serverFlags &= ~1;
}

// The attachment passed to the link helper starts at CEntity+0x408.
struct EntityAttachment {
    int state;
    ShineIntrusiveLink link;
    CEntity* parent;
};

static inline void AttachToPlatform(CEntity* parent, EntityAttachment* child) {
    if (child) {
        parent->hasAttachedChildren = 1;
        child->link.InsertAfter(&parent->children);
        child->parent = parent;
    }
}

void CSAirCarLandingObject::ResolveTarget() {
    CEntity::ResolveTarget();
    if (landingPlatform) {
        platform = PickRandomEntityByTargetName(landingPlatform);
        if (platform) {
            platform->landingObject = this;
            AttachToPlatform(platform, (EntityAttachment*)&unknown408);
            cargoOrigin[0] = origin[0] - platform->origin[0];
            cargoOrigin[1] = origin[1] - platform->origin[1];
            cargoOrigin[2] = origin[2] - platform->origin[2];
        }
    }
}

void CSAirCarBirthObject::OnThink() {
    nextThinkTime = g_flServer_game_time + birthFreq1 + 12;
    SpawnDonorLinkedEntityType2E();
    if (spawnFlags & 1)
        removedOrInvalid = 1;
}

void CSAirCarBirthObject::ResolveTarget() {
    if (modelDonor) {
        CSMGMDoorObject* donor = (CSMGMDoorObject*)PickRandomEntityByTargetName(modelDonor);
        if (!donor) {
            modelDonor = 0;
            unknown478 = 0;
            return;
        }
        if (donor->entityType != Mover::Door) {
            modelDonor = 0;
            unknown478 = 0;
            return;
        }
        if (!donor->modelName) {
            modelDonor = 0;
            unknown478 = 0;
            return;
        }
        modelName = donor->modelName;
    }
}

void CSBoxStackObject::OnSpawn() {
    movementType = 0;
    solidType = 0;
    LinkToWorld();
    if (boxCount > maxBoxCount)
        maxBoxCount = boxCount;
    stackHeight = 0;
    for (int i = 0; i < boxCount; ++i) {
        CEntity* box = g_server.ServerAllocateIndexedObjectByType(BoxStack::Box, 0, 0);
        box->origin[0] = origin[0];
        box->origin[1] = origin[1];
        box->origin[2] = origin[2];
        box->origin[2] = box->origin[2] + stackHeight + BoxStack::CenterHeight;
        if (!model)
            box->className = "box";
        else
            box->className = model;
        box->owner = this;
        box->OnSpawn();
        box->movementType = 7;
        boxes[i] = box;
        stackHeight += BoxStack::BoxHeight;
    }
}

void CSPathCornerObject::OnSpawn() {
    // Ordinary path corners clear the names and select by weight alone.
    int used[MaxAlternateTargets];
    for (int i = 0; i < MaxAlternateTargets; ++i) {
        alternateTargets[i][TargetName] = 0;
        used[i] = alternateTargets[i][TargetWeight] != 0;
    }
    alternateTargetCount = 0;
    CompactAlternateTargets(this, used);
    if (!serviceSpeed)
        serviceSpeed = 100;
    movementType = 0;
    if (!target) {
        g_pEngineHost->PrintFormatted(5, "path_corner with no targetname at %s\n",
                                      FormatVector3IntToRingBuffer(origin));
        ServerDestroyIndexedObject();
        return;
    }
    mins[0] = mins[1] = mins[2] = -8;
    maxs[0] = maxs[1] = maxs[2] = 8;
    solidType = 1;
    touch = (void (__cdecl*)(CEntity*, CEntity*, ShineCollisionPlane*, ShineCollisionSurface*))
        PathCornerCallback_10119ec0;
    serverFlags |= 1;
    LinkToWorld();
}

void CSCranPathCornerObject::OnSpawn() {
    if (!target)
        g_pEngineHost->PrintFormatted(5, "kran_path_corner with no targetname at %s\n",
                                      FormatVector3IntToRingBuffer(origin));
    solidType = 1;
    mins[0] = mins[1] = mins[2] = -8;
    maxs[0] = maxs[1] = maxs[2] = 8;
    serverFlags |= 1;
    LinkToWorld();
}
void CSCranPathCornerObject::ResolveTarget() { CEntity::ResolveTarget(); }

void CSCranPathCornerObject::OnTouch(CEntity* other, ShineCollisionPlane*, ShineCollisionSurface*) {
    if (other->enemy || !targetName)
        return;
    CEntity* dest = PickRandomEntityByTargetName(targetName);
    if (dest && (dest->spawnFlags & 1)) {
        float point[3];
        point[0] = dest->origin[0];
        point[1] = dest->origin[1];
        point[2] = dest->origin[2];
        point[2] += dest->mins[2];
        point[2] -= other->mins[2];
        other->origin[0] = point[0];
        other->origin[1] = point[1];
        other->origin[2] = point[2];
        PickRandomEntityByTargetName(dest->targetName);
    }
}

void CSTeleporterDestObject::OnSpawn() {
    movementType = 0;
    serverFlags |= 1;
    solidType = 0;
    if (!target) {
        g_pEngineHost->PrintFormatted(5, "CS_Teleporter_Dest_Object with no targetname at %s\n",
                                      FormatVector3IntToRingBuffer(origin));
        ServerDestroyIndexedObject();
        return;
    }
    if (!speed)
        speed = 100;
    LinkToWorld();
}

void CSTeleportTriggerObject::ResolveTarget() {
    if (targetName)
        targetObject = PickRandomEntityByTargetName(targetName);
}

void CSTeleportTriggerObject::OnSpawn() {
    movementType = 0;
    solidType = 1;
    ServerObjectSetModelByName(model);
    serverFlags |= 1;
    unsigned mask = spawnFlags;
    solidType = ((unsigned char)~mask >> 2) & 1;
    LinkToWorld();
}

void CSTriggerObject::OnThink() {
    g_pDom_cpoint_list_head->think(this);
}

void CSMGMBreakableObject::OnUse(CEntity* other, CEntity* source) {
    if (!(serverFlags & 1)) {
        activator = source;
        InvokeDie(0, other, source, (void*)10000, origin);
        activator = 0;
    }
}

extern "C" void __cdecl ButtonUseCallback(CSMovedGeomModelObject* button, CEntity*, CEntity* source) {
    button->activator = source;
}
extern "C" void __cdecl ButtonTouchCallback(CSMovedGeomModelObject* button, CEntity* other) {
    if (other->client && other->health > 0)
        button->activator = other;
}
extern "C" void __cdecl ButtonKilledCallback(CSMovedGeomModelObject* button, CEntity*, CEntity* attacker) {
    button->activator = attacker;
    button->health = button->maxHealth;
    button->takeDamage = 0;
    ((CSMGMButtonObject*)button)->StartDoorOrMoverOpenMotion();
}
void CSMGMButtonObject::OnUse(CEntity*, CEntity* source) {
    activator = source;
    StartDoorOrMoverOpenMotion();
}
void CSMGMButtonObject::OnTouch(CEntity* other, ShineCollisionPlane*, ShineCollisionSurface*) {
    if (other->playerState && other->health > 0) {
        activator = other;
        StartDoorOrMoverOpenMotion();
    }
}

inline void CSMGMButtonObject::PlayMoverSounds(char* loop, char*& sample) {
    loopSound = 0;
    lightStyle = 0;
    if (loop) {
        loopSound = g_serverServices.ServerFindOrPrecacheSoundIndex(loop);
        lightStyle = 255;
    }
    if (sample)
        ServerCreatePositionalSoundEvent(2, sample, origin, 1);
}

void CSMGMButtonObject::StartMovedGeomModelMotion() {
    moveState = Mover::Bottom;
    PlayMoverSounds(idleSound, stopSound);
}

void CSMGMButtonObject::StartMovedGeomModelReturn() {
    moveState = Mover::MovingDown;
    PlayMoverSounds(runSound, startSound);
    StartLinearOrAngularMoverToTarget(pos1, Mover::ButtonReturned);
    if (health)
        takeDamage = 1;
}

void CSMGMButtonObject::FinishMovedGeomModelMotion() {
    moveState = Mover::Top;
    PlayMoverSounds(idleSound, stopSound);
    if (!g_serverServices.ServerObjectHashContainsPointer(activator))
        activator = 0;
    TriggerTargetEntitiesUse(this, activator);
    if (activator && activator->client && message)
        ServerQueueClientFormattedMessage14((CServer*)&g_serverServices, activator->client, message);
    if (wait >= 0) {
        nextThinkTime = g_flServer_game_time + wait;
        thinkFunctionId = Mover::ReturnButton;
    }
}

void CSMGMButtonObject::StartDoorOrMoverOpenMotion() {
    if (moveState == Mover::MovingUp || moveState == Mover::Top)
        return;
    PlayMoverSounds(runSound, startSound);
    moveState = Mover::MovingUp;
    StartLinearOrAngularMoverToTarget(pos2, Mover::ButtonPressed);
}

void CSMGMButtonObject::OnThink() {
    switch (thinkFunctionId) {
    case Mover::Idle: return;
    case Mover::ComputeDuration: ComputeMoverTravelDuration(); break;
    case Mover::ScheduleMotion: ComputeMoverMotionSchedule(); break;
    case Mover::CheckStepThreshold: UpdateMoverStepThresholdState(); break;
    case Mover::FinishLinearMove: MoveLinearMoverAndAttachedChildren(); break;
    case Mover::UpdateVelocity: UpdateMoverTargetAndVelocity(); break;
    case Mover::Decelerate: UpdateMoverDecelerationPhase(); break;
    case Mover::Accelerate: UpdateMoverAccelerationPhase(); break;
    case Mover::ButtonReturned: StartMovedGeomModelMotion(); break;
    case Mover::ReturnButton: StartMovedGeomModelReturn(); break;
    case Mover::ButtonPressed: FinishMovedGeomModelMotion(); break;
    }
}

void CSMGMDoorObject::OnThink() {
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
    case Mover::CreateDoorTrigger: CreateDoorProximityTrigger(); break;
    case Mover::DoorOpened: FinishDoorMoveToFirstEndpoint(); break;
    case Mover::DoorClosed: FinishDoorMoveToSecondEndpoint(); break;
    case Mover::CloseDoor: StartDoorMotionTowardFirstEndpoint(); break;
    }
}

void CSMGMCranObject::OnUse(CEntity*, CEntity*) {
    if (spawnFlags & Crane::Active) {
        if (spawnFlags & Crane::Toggle) {
            spawnFlags &= ~Crane::Active;
            velocity[0] = velocity[1] = velocity[2] = 0;
            nextThinkTime = 0;
        }
    } else if (targetObject)
        ResetKranStateFlags();
}
void CSMGMCranObject::ResetKranStateFlags() {
    moveState = Crane::SelectPickup;
    spawnFlags |= Crane::Active;
}

static inline float NormalizeTravelDirection(float* dir) {
    float length = (float)sqrt(dir[0]*dir[0] + dir[1]*dir[1] + dir[2]*dir[2]);
    if (!length)
        return 0;
    float scale = 1.0f / length;
    dir[0] *= scale;
    dir[1] *= scale;
    dir[2] *= scale;
    return length;
}

void CSMGMCranObject::SetMoverDestinationDelta(float* dest) {
    velocity[0] = velocity[1] = velocity[2] = 0;
    travelDirection[0] = dest[0] - origin[0];
    travelDirection[1] = dest[1] - origin[1];
    travelDirection[2] = dest[2] - origin[2];
    totalTravel = NormalizeTravelDirection(travelDirection);
    finalPosition[0] = dest[0];
    finalPosition[1] = dest[1];
    finalPosition[2] = dest[2];
    UpdateMoverStepThresholdState();
}

void CSMGMCranObject::UpdateMoverStepThresholdState() {
    stepPending = 0;
    if (acceleration * 0.1 >= totalTravel) {
        KranMoveTowardDestination(Crane::ThroughCorner);
        return;
    }
    float rate = acceleration;
    velocity[0] = travelDirection[0] * rate;
    velocity[1] = travelDirection[1] * rate;
    velocity[2] = travelDirection[2] * rate;
    float frames = floor(totalTravel / acceleration * 9.0);
    totalTravel -= frames * acceleration * 0.1;
    nextThinkTime = g_flServer_game_time + frames * 0.1;
}
void CSMGMCranObject::KranPopPathWaypoint() {
    for (int i = 0; i < queueCount - 1; ++i)
        queue[i] = queue[i + 1];
    --queueCount;
}

void CSMGMCranObject::KranAttachCargoToHook(CEntity* cargo) {
    CEntity* last = this;
    while (last->team)
        last = last->team;
    if (cargo->entityType == BoxStack::Stack) {
        CSBoxStackObject* stack = (CSBoxStackObject*)cargo;
        --stack->boxCount;
        last->team = stack->boxes[stack->boxCount];
        last->team->team = 0;
        stack->stackHeight -= BoxStack::BoxHeight;
        stack->boxes[stack->boxCount]->flags |= 0x1000;
        stack->boxes[stack->boxCount]->groundEntity = this;
        owner = stack->boxes[stack->boxCount];
    }
}

void CSMGMCranObject::KranDetachCargoFromHook(CEntity* cargo, CEntity* hook) {
    CEntity* last = this;
    CEntity* prev = this;
    while (last->team) {
        prev = last;
        last = last->team;
    }
    if (last == hook)
        prev->team = 0;
    CSBoxStackObject* stack = (CSBoxStackObject*)cargo;
    stack->boxes[stack->boxCount] = hook;
    hook->origin[0] = stack->origin[0];
    hook->origin[1] = stack->origin[1];
    hook->origin[2] = stack->origin[2];
    hook->origin[2] += stack->stackHeight + BoxStack::CenterHeight;
    stack->stackHeight += BoxStack::BoxHeight;
    stack->boxes[stack->boxCount]->flags &= ~0x1000;
    stack->boxes[stack->boxCount]->groundEntity = 0;
    ++stack->boxCount;
}

static inline void AdvanceCraneOnArrival(CSMGMCranObject* crane, Crane::State nextState) {
    crane->nextThinkTime = g_flServer_game_time + 0.1;
    switch (crane->KranMoveTowardDestination(Crane::StopAtTarget)) {
    case Crane::Reversed: return;
    case Crane::Arrived: crane->moveState = nextState; break;
    case Crane::InTransit: return;
    case Crane::FinalStep: return;
    }
}

void CSMGMCranObject::KranAdvanceState5To6() {
    AdvanceCraneOnArrival(this, Crane::AttachBox);
}

void CSMGMCranObject::KranAdvanceState11To12() {
    AdvanceCraneOnArrival(this, Crane::SelectDelivery);
}

void CSMGMCranObject::KranAdvanceState16To17() {
    AdvanceCraneOnArrival(this, Crane::ReleaseBox);
}

void CSMGMCranObject::KranAdvanceStateToIdle() {
    AdvanceCraneOnArrival(this, Crane::SelectPickup);
}

inline void CSMGMCranObject::MoveToCargo(int nextState, int speedIndex, bool center, bool stack) {
    nextThinkTime = g_flServer_game_time + 0.1;
    switch (KranMoveTowardDestination(Crane::StopAtTarget)) {
    case Crane::Reversed: return;
    case Crane::Arrived: {
        moveState = nextState;
        float dest[3];
        CEntity* target = stack ? targetStack : targetCorner;
        dest[0] = target->origin[0] - mins[0];
        dest[1] = target->origin[1] - mins[1];
        dest[2] = target->origin[2] - mins[2];
        acceleration = stageSpeeds[speedIndex];
        pos1[0] = origin[0];
        pos1[1] = origin[1];
        pos1[2] = origin[2];
        if (center) {
            float size[3];
            size[0] = maxs[0] - mins[0];
            size[1] = maxs[1] - mins[1];
            size[2] = maxs[2] - mins[2];
            dest[0] -= size[0] * 0.5f;
            dest[1] -= size[1] * 0.5f;
            if (stack) {
                int height = targetStack->stackHeight;
                if (nextState == Crane::LowerForDelivery)
                    height += BoxStack::BoxHeight;
                dest[2] += height - hookOffset;
            }
        } else {
            dest[0] = origin[0];
            dest[1] = origin[1];
        }
        pos2[0] = dest[0];
        pos2[1] = dest[1];
        pos2[2] = dest[2];
        SetMoverDestinationDelta(dest);
        spawnFlags |= Crane::Active;
        break;
    }
    case Crane::InTransit: return;
    case Crane::FinalStep: return;
    }
}
void CSMGMCranObject::KranAdvanceState4To5() {
    MoveToCargo(Crane::LowerForPickup, Crane::TP2, true, true);
}
void CSMGMCranObject::KranAdvanceState7To8() {
    MoveToCargo(Crane::LiftLoaded, Crane::TP5, false, false);
}
void CSMGMCranObject::KranAdvanceState8To9() {
    MoveToCargo(Crane::ReturnLoadedToCorner, Crane::TP6, true, false);
}
void CSMGMCranObject::KranAdvanceState15To16() {
    MoveToCargo(Crane::LowerForDelivery, Crane::AP2, true, true);
}
void CSMGMCranObject::KranAdvanceState19To20() {
    MoveToCargo(Crane::ReturnEmptyToCorner, Crane::AP7, true, false);
}
void CSMGMCranObject::KranAdvanceState6To7() {
    KranAttachCargoToHook(targetStack);
    nextThinkTime = g_flServer_game_time + 0.1;
    moveState = Crane::BeginLoadedLift;
    velocity[0] = velocity[1] = velocity[2] = 0;
}
void CSMGMCranObject::KranAdvanceState17To18() {
    KranDetachCargoFromHook(targetStack, owner);
    nextThinkTime = g_flServer_game_time + 0.1;
    moveState = Crane::BeginEmptyLift;
    velocity[0] = velocity[1] = velocity[2] = 0;
}
void CSMGMCranObject::MoveLinearMoverAndAttachedChildren() {
    float delta[3];
    delta[0] = finalPosition[0] - origin[0];
    delta[1] = finalPosition[1] - origin[1];
    delta[2] = finalPosition[2] - origin[2];
    for (CEntity* e = this; e; e = e->team) {
        e->origin[0] += delta[0];
        e->origin[1] += delta[1];
        e->origin[2] += delta[2];
        e->velocity[0] = e->velocity[1] = e->velocity[2] = 0;
    }
    g_serverMovement.EntityMoveAttachedChildren(this, delta, g_vectorOrigin);
}
