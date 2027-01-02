#ifndef SHINE_DECOMP_FACTORY_SERVER_OBJECTS_H
#define SHINE_DECOMP_FACTORY_SERVER_OBJECTS_H

#include "entity.h"
#include "../world_collision.h"
#include "../ideal_object.h"

// Class parents follow the hierarchy nodes. The allocation size at each
// creator constrains the complete object, including embedded state whose
// contents are private to the constructor and later methods.
struct CSMovedObject : CEntity {
    CSMovedObject();
    virtual int GetClassSize();
    virtual int ReadFields(char*, char*);
    virtual void WriteFields(void*);
    virtual ~CSMovedObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void ResolveSavedFields();
    virtual void Slot9c(int);
    float* ClearEntityPhysicsVector4CC();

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
    CSBaseSellObject();
    virtual int GetClassSize();
    virtual ~CSBaseSellObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual int ReadFields(char*, char*);
    virtual void WriteFields(void*);
    virtual void ResolveSavedFields();
    virtual void OnTouch(CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);
    virtual void OnSpawn();
    virtual void Detonate();
    float spawnTime;
    short reflectionCount;
};
struct CSBlasterSellObject : CSBaseSellObject {
    CSBlasterSellObject();
    virtual int GetClassSize();
    virtual ~CSBlasterSellObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnTouch(CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);
    virtual void OnSpawn();
    virtual void OnThink();
    virtual void Detonate();
    int impactNormalIndex;
};
struct CSSSonicSellObject : CSBlasterSellObject {
    CSSSonicSellObject();
    virtual ~CSSSonicSellObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnSpawn();
    virtual void Detonate();
};
struct CSMissileObject : CSBaseSellObject {
    CSMissileObject();
    virtual int GetClassSize();
    virtual ~CSMissileObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnTouch(CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);
    virtual void OnSpawn();
    virtual void OnThink();
    virtual void Detonate();
    virtual void SlotA4();
    int impactNormalIndex;
};
struct CSGrenadeObject : CSMissileObject {
    CSGrenadeObject();
    virtual int GetClassSize();
    virtual ~CSGrenadeObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnTouch(CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);
    virtual void OnSpawn();
    virtual void OnThink();
    virtual void Detonate();
    unsigned char state;
};

struct CSAnyThingObject : CSMovedObject {
    CSAnyThingObject();
    virtual ~CSAnyThingObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
};
struct CSTorchObject : CSAnyThingObject {
    CSTorchObject();
    virtual ~CSTorchObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnSpawn();
    void OrientDecorTorchToWall();
};
struct CSBoxObject : CSAnyThingObject {
    CSBoxObject();
    virtual int GetClassSize();
    virtual ~CSBoxObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnTouch(CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);
    virtual void OnSpawn();
    virtual void OnThink();

    unsigned boxState[3];
};
struct CSBuhhObject : CSMovedObject {
    CSBuhhObject();
    virtual int GetClassSize();
    virtual ~CSBuhhObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnSpawn();
    virtual void OnThink();
    virtual void RunBuhhEffect();
    virtual void ConfigureBuhhPolyAnim(int, int, float, char**, float*, float*, int);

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
    virtual int GetClassSize();
    virtual ~CSVolumeBuhhObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnSpawn();
    virtual void OnThink();
    virtual void RunBuhhEffect();
    float VolumeBuhhComputeTimeFactor();
    float VolumeBuhhComputeDistanceTimeFactor(float*);
    void VolumeBuhhScaleFromRadialTraces(ServerTraceResult*);
    void VolumeBuhhTraceRadialSamples(ServerTraceResult*, float);
    void VolumeBuhhBuildTraceContributions(ServerTraceResult*, VolumeBuhhRayContribution*);
    float VolumeBuhhEvaluateEffectAtPoint(float*, VolumeBuhhRayContribution*);
    void VolumeBuhhWriteDebugSliceImage(VolumeBuhhRayContribution*);
    void VolumeBuhhApplyNearbyImpulse();
    void VolumeBuhhApplyDamageToObjects();
    void VolumeBuhhUpdateObjectForces();
    void VolumeBuhhEvaluateForceAtPoint(float*, VolumeBuhhRayContribution*, float*);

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
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int GetClassSize();
    virtual int ReadFields(char*, char*);
    virtual void WriteFields(void*);
    virtual int ParseKeyValue(char*, char*);
    virtual ~CSBaseItemObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void ResolveTarget();
    virtual void OnTouch(CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);
    virtual void OnSpawn();
    virtual void OnThink();
    virtual void InitializeWorldPlacement();
    virtual void DropToWorld();
    virtual float GetRespawnDelay(float);
    virtual void RespawnThink();
    virtual void HideAndScheduleRespawn(float);
    virtual bool Pickup(CEntity*);
    bool ItemInvokePickupCallback(CEntity*, int);
    void NotifyPickup(CEntity*);

    ShineIntrusiveLink itemLink;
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
struct CSAmmoItemObject : CSBaseItemObject {
    CSAmmoItemObject();
    virtual ~CSAmmoItemObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnSpawn();
    virtual bool Pickup(CEntity*);
};
struct CSArmorItemObject : CSBaseItemObject {
    CSArmorItemObject();
    virtual ~CSArmorItemObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnSpawn();
    virtual bool Pickup(CEntity*);
};
struct CSHealthItemObject : CSBaseItemObject {
    CSHealthItemObject();
    virtual ~CSHealthItemObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnSpawn();
    virtual bool Pickup(CEntity*);
};
struct CSMedicalPackObject : CSHealthItemObject {
    CSMedicalPackObject();
    virtual ~CSMedicalPackObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnSpawn();
    virtual bool Pickup(CEntity*);
};
struct CSWeaponItemObject : CSBaseItemObject {
    CSWeaponItemObject();
    virtual ~CSWeaponItemObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual bool Pickup(CEntity*);
};

struct CSEntityObject : CSMovedObject {
    CSEntityObject();
    virtual ~CSEntityObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
};
struct CSBotObject : CSEntityObject {
    CSBotObject();
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int GetClassSize();
    virtual int ReadFields(char*, char*);
    virtual void WriteFields(void*);
    virtual int ParseKeyValue(char*, char*);
    virtual ~CSBotObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void ResolveSavedFields();
    virtual void OnSpawn();
    virtual void OnThink();
    virtual void BotBroadcastRemovalMessages();
    virtual void BotBroadcastPlayerInfo();
    virtual char* BotChooseRandomUnusedName();
    virtual void SlotAc();
    virtual bool SlotB0(int);
    virtual bool SlotB4();
    virtual int SlotB8(int);
    virtual bool TraceBotWeaponAimAndRecordHit(CEntity*, int);
    virtual void UpdateEntityTimedThink();
    void BotUpdatePartialGroundFlag();

    float lastPartialGroundCheckTime;
    int botSlot;
    ShineIntrusiveLink botLink;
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
    virtual ~CSVPIdealBotObject();
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int GetClassSize();
    virtual void Slot18(int);
    virtual int ReadFields(char*, char*);
    virtual unsigned char Slot20(int);
    virtual void WriteFields(void*);
    virtual int ParseKeyValue(char*, char*);
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual int Slot60(int, int, int, int, int, int);
    virtual void ResolveSavedFields();
    virtual void OnSpawn();
    virtual void OnThink();
    virtual void SlotAc();
    virtual void UpdateEntityTimedThink();
    int hullRadius, hullMinZ;
    char* skillDigits;
    CUserCmd command;
    CIdealWorld world;
    char* aiFile;
};
typedef char CheckIdealBotSize[sizeof(CSVPIdealBotObject) == 0x2fb4 ? 1 : -1];

struct CSServiceObject : CEntity {
    CSServiceObject();
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int GetClassSize();
    virtual int ParseKeyValue(char*, char*);
    virtual ~CSServiceObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);

    float serviceSpeed;
    unsigned unknown46c;
};
struct CSPathCornerObject : CSServiceObject {
    CSPathCornerObject();
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int GetClassSize();
    virtual int ParseKeyValue(char*, char*);
    virtual ~CSPathCornerObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnSpawn();

    // See path_corner.h for the atarget/aweight columns of each 12-byte entry.
    unsigned alternateTargets[10][3];
    int alternateTargetCount;
};
struct CSAirCarPathCornerObject : CSPathCornerObject {
    CSAirCarPathCornerObject();
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int GetClassSize();
    virtual int ParseKeyValue(char*, char*);
    virtual ~CSAirCarPathCornerObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnSpawn();

    int unknown4ec;
    float maxNormalSpeed;
    unsigned char occupied;
    int unknown4f8[4];
};
struct CSAirCarLandingObject : CSAirCarPathCornerObject {
    CSAirCarLandingObject();
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int GetClassSize();
    virtual int ParseKeyValue(char*, char*);
    virtual ~CSAirCarLandingObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void ResolveTarget();
    virtual void OnSpawn();

    char* landingPlatform;
    CEntity* platform;
    int landingState;
};
struct CSAirCarBirthObject : CSServiceObject {
    CSAirCarBirthObject();
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int GetClassSize();
    virtual int ParseKeyValue(char*, char*);
    virtual ~CSAirCarBirthObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void ResolveTarget();
    virtual void OnSpawn();
    virtual void OnThink();
    CEntity* SpawnDonorLinkedEntityType2E();

    char *modelName, *modelDonor;
    unsigned unknown478, unknown47c, unknown480, unknown484, unknown488;
    float birthFreq2, birthFreq1;
    int totalWeight;
    struct { int type, weight; } cars[10];
};
struct CSBoxStackObject : CSServiceObject {
    CSBoxStackObject();
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int GetClassSize();
    virtual int ParseKeyValue(char*, char*);
    virtual ~CSBoxStackObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void ResolveTarget();
    virtual void OnSpawn();

    int boxCount, maxBoxCount, stackHeight;
    CEntity* boxes[10];
};
struct CSCranPathCornerObject : CSPathCornerObject {
    CSCranPathCornerObject();
    virtual int GetClassSize();
    virtual ~CSCranPathCornerObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void ResolveTarget();
    virtual void OnTouch(CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);
    virtual void OnSpawn();

    int linkCount;
    CSBoxStackObject* linkedTargets[10];
};
struct CSTeleporterDestObject : CSServiceObject {
    CSTeleporterDestObject();
    virtual ~CSTeleporterDestObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnSpawn();
};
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
    virtual ~CWorldspawn();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual int GetClassSize();
    virtual int ParseKeyValue(char*, char*);
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual void OnSpawn();
    virtual void OnThink();
    void PrecacheWorldspawnResources();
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
    char* targetName;
    CEntity* target;
    int fields[4];
    unsigned char active;
};
struct CWaypointClusterList {
    CWaypointClusterList();
    virtual ~CWaypointClusterList();
    int kind, count;
    CWaypointClusterEntry entries[20];
};
typedef char CheckWaypointClusterList[sizeof(CWaypointClusterList) == 0x23c ? 1 : -1];
struct CSMovedGeomModelObject : CEntity {
    CSMovedGeomModelObject();
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int GetClassSize();
    virtual int ReadFields(char*, char*);
    virtual void WriteFields(void*);
    virtual int ParseKeyValue(char*, char*);
    virtual ~CSMovedGeomModelObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void InvokeBlocked(void*);
    virtual void ResolveSavedFields();
    virtual void ResolveTarget();
    virtual void OnThink();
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

    float lastMoveTime;
    float moveDirection[3], pos1[3], angles1[3], pos2[3], angles2[3], finalPosition[3];
    float speedUp, acceleration, deceleration, distance, wait;
    int moveState;
    float travelDirection[3], currentSpeed, peakSpeed, endSpeed, totalTravel, decelTravel;
    unsigned unknown4ec;
    int moveDone;
    float lip, lipKey;
    unsigned char stepPending, unknown4fd[3];
    ShineIntrusiveLink moverLink;
    char* cargoNames[16];
    char *runSound, *stopSound, *startSound, *idleSound, *lockedSound;
    float lastLockedSoundTime, lockedSoundDelay;
    CWaypointClusterList waypointClusters;
    void PrecacheRawSounds();
    void SetLoopSound(char*);
    void StartSounds();
    void StopSounds();
    void NotifyBlocked(CEntity*);
    void GetAngularDelta(float*);
};
struct CSTriggerObject : CSMovedGeomModelObject {
    CSTriggerObject();
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int GetClassSize();
    virtual int ParseKeyValue(char*, char*);
    virtual ~CSTriggerObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnTouch(CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);
    virtual void OnSpawn();
    virtual void OnThink();

    char* triggerName;
};
struct CSJumpPadTriggerObject : CSTriggerObject {
    CSJumpPadTriggerObject();
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int GetClassSize();
    virtual int ParseKeyValue(char*, char*);
    virtual ~CSJumpPadTriggerObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnTouch(CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);
    virtual void OnSpawn();

    // OnSpawn saves mangle in jumpAngles before converting jumpVelocity in place.
    float jumpAngles[3], jumpVelocity[3];
};
struct CSTeleportTriggerObject : CSTriggerObject {
    CSTeleportTriggerObject();
    virtual ~CSTeleportTriggerObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void ResolveTarget();
    virtual void OnTouch(CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);
    virtual void OnSpawn();
};
struct CSTriggerPushObject : CSTriggerObject {
    CSTriggerPushObject();
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int GetClassSize();
    virtual int ReadFields(char*, char*);
    virtual void WriteFields(void*);
    virtual int ParseKeyValue(char*, char*);
    virtual ~CSTriggerPushObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void ResolveSavedFields();
    virtual void OnTouch(CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);
    virtual void OnSpawn();

    // Save fields: gamma, exp_factor, push_vector and push_vector_n.
    float gamma, expFactor, pushVelocity[3], pushDirection[3];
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
struct CSMGMWallObject : CSMovedGeomModelObject {
    CSMGMWallObject();
    virtual ~CSMGMWallObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnSpawn();
};
struct CSMGMBreakableObject : CSMGMWallObject {
    CSMGMBreakableObject();
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int GetClassSize();
    virtual int ParseKeyValue(char*, char*);
    virtual ~CSMGMBreakableObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void InvokeDie(void*, void*, void*, void*, void*);
    virtual void OnUse(CEntity*, CEntity*);
    virtual void OnSpawn();
    virtual void OnThink();

    float initialHealth, respawnTime;
    unsigned savedSolidType;
    int debrisCount;
};
struct CSMGMButtonObject : CSMovedGeomModelObject {
    CSMGMButtonObject();
    virtual ~CSMGMButtonObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnUse(CEntity*, CEntity*);
    virtual void OnTouch(CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);
    virtual void OnSpawn();
    virtual void OnThink();
    void StartDoorOrMoverOpenMotion();
    void StartMovedGeomModelMotion();
    void StartMovedGeomModelReturn();
    void FinishMovedGeomModelMotion();
    void PlayMoverSounds(char*, char*&);
};
struct CSMGMCranObject : CSMovedGeomModelObject {
    CSMGMCranObject();
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int GetClassSize();
    virtual int ParseKeyValue(char*, char*);
    virtual ~CSMGMCranObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void OnUse(CEntity*, CEntity*);
    virtual void OnSpawn();
    virtual void OnThink();
    virtual void UpdateMoverStepThresholdState();
    virtual void MoveLinearMoverAndAttachedChildren();
    virtual void SetMoverDestinationDelta(float*);
    void ResetKranStateFlags();
    void KranPopPathWaypoint();
    void KranAttachCargoToHook(CEntity*);
    void KranDetachCargoFromHook(CEntity*, CEntity*);
    void KranAdvanceState6To7();
    void KranAdvanceState17To18();
    int KranMoveTowardDestination(int);
    int KranSelectPathToOccupiedTarget();
    int KranSelectPathToAvailableTarget();
    int KranStartNextMoveOrWait();
    void KranAdvanceAlongPath();
    void KranStartReturnToTarget();
    int KranStartState13Move();
    void KranAdvancePathWaypoint();
    void KranStartState15Move();
    void KranAdvanceState18To19();
    void KranAdvanceState5To6();
    void KranAdvanceState11To12();
    void KranAdvanceState16To17();
    void KranAdvanceStateToIdle();
    void MoveToCargo(int, int, bool, bool);
    void KranAdvanceState4To5();
    void KranAdvanceState15To16();
    void KranAdvanceState7To8();
    void KranAdvanceState8To9();
    void KranAdvanceState19To20();

    CSBoxStackObject* lastStack;
    float hookOffset, stageSpeeds[20];
    int queueCount;
    CEntity* queue[64];
    int stackLinkIndex;
    CEntity* targetCorner;
    CSBoxStackObject* targetStack;
};
struct CSMGMDoorObject : CSMovedGeomModelObject {
    CSMGMDoorObject();
    virtual int GetClassSize();
    virtual ~CSMGMDoorObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void InvokeBlocked(void*);
    virtual void OnUse(CEntity*, CEntity*);
    virtual void OnTouch(CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);
    virtual void OnSpawn();
    virtual void OnThink();
    virtual void CreateDoorProximityTrigger();
    void FinishDoorMoveToFirstEndpoint();
    void FinishDoorMoveToSecondEndpoint();
    void StartDoorMotionTowardFirstEndpoint();
    void StartDoorMotionTowardSecondEndpoint(CEntity*);

    char* modelName;
};
struct CSMGMPlatObject : CSMovedGeomModelObject {
    CSMGMPlatObject();
    virtual int GetClassSize();
    virtual ~CSMGMPlatObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual int ParseKeyValue(char*, char*);
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual void InvokeBlocked(void*);
    virtual void OnUse(CEntity*, CEntity*);
    virtual void OnSpawn();
    virtual void OnThink();
    void CreateFloorTrigger();
    void SetMoverStateClosing();
    void SetMoverStateOpening();
    void FinishPlatformClosing();
    void FinishPlatformOpening();
    float height;
};
struct CSMGMRotateObject : CSMovedGeomModelObject {
    CSMGMRotateObject();
    virtual ~CSMGMRotateObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void InvokeBlocked(void*);
    virtual void OnTouch(CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);
    virtual void OnUse(CEntity*, CEntity*);
    virtual void OnSpawn();
};
struct CSMGMRotDoorObject : CSMGMDoorObject {
    CSMGMRotDoorObject();
    virtual ~CSMGMRotDoorObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual int GetClassSize();
    virtual int ParseKeyValue(char*, char*);
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual void OnSpawn();
    float rotationDistance;
};
struct CSMGMTrainObject : CSMovedGeomModelObject {
    CSMGMTrainObject();
    virtual ~CSMGMTrainObject();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void InvokeBlocked(void*);
    virtual void OnUse(CEntity*, CEntity*);
    virtual void OnSpawn();
    virtual void OnThink();
    void StartTrainMoveToTargetCorner();
    void AdvanceTrainToNextPathCorner();
    void FinishTrainMoveToPathCorner();
    void FindTrainInitialPathCorner();
};

typedef char CheckMovedObjectSize[sizeof(CSMovedObject) == 0x4ec ? 1 : -1];
typedef char CheckBoxObjectSize[sizeof(CSBoxObject) == 0x4f8 ? 1 : -1];
typedef char CheckVolumeBuhhSize[sizeof(CSVolumeBuhhObject) == 0xfb8 ? 1 : -1];
typedef char CheckItemSize[sizeof(CSBaseItemObject) == 0x504 ? 1 : -1];
typedef char CheckBotObjectSize[sizeof(CSBotObject) == 0x508 ? 1 : -1];
typedef char CheckServiceObjectSize[sizeof(CSServiceObject) == 0x470 ? 1 : -1];
typedef char CheckAirCarLandingSize[sizeof(CSAirCarLandingObject) == 0x514 ? 1 : -1];
typedef char CheckAirCarBirthSize[sizeof(CSAirCarBirthObject) == 0x4e8 ? 1 : -1];
typedef char CheckBoxStackSize[sizeof(CSBoxStackObject) == 0x4a4 ? 1 : -1];
typedef char CheckCranPathCornerSize[sizeof(CSCranPathCornerObject) == 0x518 ? 1 : -1];
typedef char CheckMoverSize[sizeof(CSMovedGeomModelObject) == 0x7a0 ? 1 : -1];
typedef char CheckTriggerSize[sizeof(CSTriggerObject) == 0x7a4 ? 1 : -1];
typedef char CheckJumpPadSize[sizeof(CSJumpPadTriggerObject) == 0x7bc ? 1 : -1];
typedef char CheckTriggerPushSize[sizeof(CSTriggerPushObject) == 0x7c4 ? 1 : -1];
typedef char CheckBreakableSize[sizeof(CSMGMBreakableObject) == 0x7b0 ? 1 : -1];
typedef char CheckCranSize[sizeof(CSMGMCranObject) == 0x908 ? 1 : -1];

#endif
