#ifndef SHINE_DECOMP_FACTORY_SERVER_OBJECTS_H
#define SHINE_DECOMP_FACTORY_SERVER_OBJECTS_H

#include "entity.h"
#include "../world_collision.h"

// Class parents follow the hierarchy nodes. The allocation size at each
// creator constrains the complete object, including embedded state whose
// contents are private to the constructor and later methods.
struct CSMovedObject : CEntity {
    virtual int ReadFields(char*, char*);
    virtual void WriteFields(void*);
    virtual void ResolveSavedFields();
    float baseAngles[3], rotationAngle, rotationAxis[3], rotationSpeed;
    void* collisionSpheres;
    unsigned char limitSpeed;
    float maxSpeed, previousAngularVelocity[3], previousVelocity[3];
    float linearFriction, linearDamping, angularFriction, angularDamping;
    unsigned unknown4bc, unknown4c0, unknown4c4, moverState;
    float force[3];
    unsigned linearDampingMode;
    float torque[3];
    unsigned angularDampingMode;
};

struct CSBaseSellObject : CSMovedObject {
    virtual int ReadFields(char*, char*);
    virtual void WriteFields(void*);
    virtual void ResolveSavedFields();
    float spawnTime;
    short reflectionCount;
};
struct CSBlasterSellObject : CSBaseSellObject {
    CSBlasterSellObject();
    int impactNormalIndex;
};
struct CSSSonicSellObject : CSBlasterSellObject { CSSSonicSellObject(); };
struct CSMissileObject : CSBaseSellObject {
    CSMissileObject();
    int impactNormalIndex;
};
struct CSGrenadeObject : CSMissileObject {
    CSGrenadeObject();
    unsigned char state;
};

struct CSAnyThingObject : CSMovedObject {};
struct CSTorchObject : CSAnyThingObject { CSTorchObject(); };
struct CSBoxObject : CSAnyThingObject {
    CSBoxObject();
    unsigned boxState[3];
};
struct CSBuhhObject : CSMovedObject {
    float radiusDefaults[3], baseRadius, effectiveRadius;
    float damageDefaults[3], baseDamage, effectiveDamage;
};
struct VolumeBuhhRayContribution {
    unsigned char active;
    unsigned unknown04[3];
    float energy, radius, radiusSquared, directionToOrigin[3];
    ServerTraceResult* trace;
};
struct CSVolumeBuhhObject : CSBuhhObject {
    CSVolumeBuhhObject();
    float windTimeFactor;
    ServerTraceResult traces[26];
    VolumeBuhhRayContribution reflections[26];
    float startTime;
    int stage;
    float effectiveRadiusSquared, traceLength;
};

struct CItemDef;
struct CSBaseItemObject : CSMovedObject {
    CSBaseItemObject();
    virtual ~CSBaseItemObject();
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int GetClassSize();
    virtual int ReadFields(char*, char*);
    virtual void WriteFields(void*);
    virtual int ParseKeyValue(char*, char*);
    virtual void ResolveTarget();
    virtual void OnTouch(CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);
    virtual void OnThink();
    virtual void Slot9c(int);
    virtual void InitializeWorldPlacement();
    virtual void DropToWorld();
    virtual float GetRespawnDelay(float);
    virtual void RespawnThink();
    virtual void HideAndScheduleRespawn(unsigned);
    virtual bool Pickup(CEntity*);

    void *itemNext, *itemPrev;
    CItemDef* itemDef;
    int itemCount;
    float respawnDelay, randomRespawnDelay;
};

// Only these two item subclasses have inline construction at their creators.
struct CSPowerupItemObject : CSBaseItemObject {
    virtual ~CSPowerupItemObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnSpawn();
    virtual bool Pickup(CEntity*);
};
struct CSFlagObject : CSBaseItemObject {
    virtual ~CSFlagObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnSpawn();
    virtual bool Pickup(CEntity*);
};
struct CSAmmoItemObject : CSBaseItemObject { CSAmmoItemObject(); };
struct CSArmorItemObject : CSBaseItemObject { CSArmorItemObject(); };
struct CSHealthItemObject : CSBaseItemObject { CSHealthItemObject(); };
struct CSMedicalPackObject : CSHealthItemObject { CSMedicalPackObject(); };
struct CSWeaponItemObject : CSBaseItemObject { CSWeaponItemObject(); };

struct CSEntityObject : CSMovedObject {};
struct CSBotObject : CSEntityObject {
    CSBotObject();
    float lastPartialGroundCheckTime;
    int botSlot;
    void *botNext, *botPrev;
    float param4fc;
    int state, mode;
};
struct CUserCmd {
    float serverTime;
    short angles[3];
    char forward, right, up;
    unsigned short buttons;
};
struct CSVPIdealBotObject : CSBotObject {
    CSVPIdealBotObject();
    int hullRadius, hullMinZ;
    char* skillDigits;
    CUserCmd command;
    // Embedded CIdealWorld at +0x524; its implementation is outside the factory.
    struct { unsigned state[0x2a8c / sizeof(unsigned)]; } world;
    char* aiFile;
};

struct CSServiceObject : CEntity {
    CSServiceObject();
    virtual ~CSServiceObject();
    float serviceSpeed;
    unsigned unknown46c;
};
struct CSPathCornerObject : CSServiceObject {
    // 1006a590 clears ten 12-byte entries and the field at +0x4e8.
    unsigned pathData[10][3];
    int targetId;
};
struct CSAirCarPathCornerObject : CSPathCornerObject {
    CSAirCarPathCornerObject();
    int unknown4ec;
    float turnSpeed;
    unsigned char occupied;
    int unknown4f8[4];
};
struct CSAirCarLandingObject : CSAirCarPathCornerObject {
    CSAirCarLandingObject();
    unsigned landingState[3];
};
struct CSAirCarBirthObject : CSServiceObject {
    CSAirCarBirthObject();
    int carCount, maxCars;
    float spawnOffsetZ;
    CEntity* cars[27];
};
struct CSBoxStackObject : CSServiceObject {
    CSBoxStackObject();
    unsigned stackState[13];
};
struct CSCranPathCornerObject : CSPathCornerObject {
    CSCranPathCornerObject();
    int linkCount;
    CEntity* linkedTargets[10];
};
struct CSTeleporterDestObject : CSServiceObject { CSTeleporterDestObject(); };
struct CSSoundEmitter : CSServiceObject {
    CSSoundEmitter();
    virtual ~CSSoundEmitter();
    virtual int GetClassSize();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual int ParseKeyValue(char*, char*);
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual void OnUse(CEntity*, CEntity*);
    virtual void OnSpawn();
    virtual void OnThink();
    char* SelectWeightedSound();
    int lastSelected, soundCount;
    float randomWait, volume, attenuation;
    char* soundNames[8];
    int loopActive;
};
struct CWorldspawn : CEntity {
    CWorldspawn();
    float gravity;
    char* fogType;
    float fogColor[3], fogDensity;
};
struct CSLightObject : CEntity {
    CSLightObject();
    virtual ~CSLightObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual int ParseKeyValue(char*, char*);
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int ReadFields(char*, char*);
    virtual void WriteFields(void*);
    virtual void ResolveSavedFields();
    virtual void ResolveTarget();
    virtual void OnUse(CEntity*, CEntity*);
    virtual void OnSpawn();
    char* lightStyleName;
};
struct CSViewVoiceObject : CEntity {
    CSViewVoiceObject();
    virtual ~CSViewVoiceObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual int ParseKeyValue(char*, char*);
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int ReadFields(char*, char*);
    virtual void WriteFields(void*);
    virtual void ResolveSavedFields();
    virtual void OnTouch(CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);
    virtual void OnSpawn();
    char* voice;
};

struct CWaypointClusterEntry {
    int fields[6];
    unsigned char active;
};
struct CWaypointClusterList {
    void* vtable;
    int kind, count;
    CWaypointClusterEntry entries[20];
};
struct CSMovedGeomModelObject : CEntity {
    virtual int ReadFields(char*, char*);
    virtual void WriteFields(void*);
    virtual void ResolveSavedFields();
    virtual void InvokeBlocked(void*);
    virtual void ResolveTarget();
    virtual void PrecacheMovedGeomModelSounds();
    virtual void DispatchMoverPendingState();
    virtual void ComputeMoverTravelDuration();
    virtual void StopMoverAndResetVelocity(float*, int);
    virtual void StartLinearOrAngularMoverToTarget(float*, int);
    virtual void StartMoverToSelectedEndpoint();
    virtual void UpdateAngularMoverVelocityPhase();
    virtual void RotateMoverAndAttachedChildren();
    virtual void UpdateMoverStepThresholdState();
    virtual void StepMoverTowardTarget();
    virtual void ComputeMoverMotionSchedule();
    virtual void MoveLinearMoverAndAttachedChildren();
    virtual void UpdateMoverTargetAndVelocity();
    virtual void UpdateMoverDecelerationPhase();
    virtual void UpdateMoverAccelerationPhase();
    unsigned unknown468;
    float moveDirection[3], pos1[3], angles1[3], pos2[3], angles2[3], finalPosition[3];
    float speedUp, acceleration, deceleration, distance, wait;
    int moveState;
    float travelDirection[3], currentSpeed, peakSpeed, endSpeed, totalTravel, decelTravel;
    unsigned unknown4ec;
    void* moveDone;
    float lip, lipKey;
    unsigned unknown4fc;
    void *moverPrev, *moverNext;
    char* cargoNames[16];
    char *runSound, *stopSound, *startSound, *idleSound, *lockedSound;
    float lastLockedSoundTime, lockedSoundDelay;
    CWaypointClusterList waypointClusters;
};
struct CSTriggerObject : CSMovedGeomModelObject {
    CSTriggerObject();
    virtual ~CSTriggerObject();
    virtual int GetClassSize();
    virtual void OnThink();
    char* triggerName;
};
struct CSJumpPadTriggerObject : CSTriggerObject {
    CSJumpPadTriggerObject();
    float jumpAngles[3], jumpVelocity[3];
};
struct CSTeleportTriggerObject : CSTriggerObject { CSTeleportTriggerObject(); };
struct CSTriggerPushObject : CSTriggerObject {
    CSTriggerPushObject();
    float gamma, pushSpeed, pushVelocity[3], pushDirection[3];
};
struct CSTriggerGravityObject : CSTriggerObject {
    CSTriggerGravityObject();
    virtual ~CSTriggerGravityObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual int ParseKeyValue(char*, char*);
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int ReadFields(char*, char*);
    virtual void WriteFields(void*);
    virtual void ResolveSavedFields();
    virtual void OnTouch(CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);
    virtual void OnUse(CEntity*, CEntity*);
    virtual void OnSpawn();
    int enabled;
    float gravity;
};
struct CSMGMWallObject : CSMovedGeomModelObject { CSMGMWallObject(); };
struct CSMGMBreakableObject : CSMGMWallObject {
    CSMGMBreakableObject();
    float initialHealth, respawnTime;
    unsigned savedSolidType;
    int debrisCount;
};
struct CSMGMButtonObject : CSMovedGeomModelObject { CSMGMButtonObject(); };
struct CSMGMCranObject : CSMovedGeomModelObject {
    CSMGMCranObject();
    unsigned unknown7a0;
    float default7a4, speedAndAcceleration[20];
    int queueCount;
    CEntity* queue[64];
    int unknown8fc, targetIndex;
    CEntity* activeCargo;
};
struct CSMGMDoorObject : CSMovedGeomModelObject {
    CSMGMDoorObject();
    char* modelName;
};
struct CSMGMPlatObject : CSMovedGeomModelObject {
    CSMGMPlatObject();
    unsigned platformData;
};
struct CSMGMRotateObject : CSMovedGeomModelObject { CSMGMRotateObject(); };
struct CSMGMRotDoorObject : CSMGMDoorObject {
    CSMGMRotDoorObject();
    float rotationDistance;
};
struct CSMGMTrainObject : CSMovedGeomModelObject { CSMGMTrainObject(); };

typedef char CheckMovedObjectSize[sizeof(CSMovedObject) == 0x4ec ? 1 : -1];
typedef char CheckItemSize[sizeof(CSBaseItemObject) == 0x504 ? 1 : -1];
typedef char CheckMoverSize[sizeof(CSMovedGeomModelObject) == 0x7a0 ? 1 : -1];

#endif
