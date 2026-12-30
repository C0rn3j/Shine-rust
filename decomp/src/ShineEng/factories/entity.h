#ifndef SHINE_DECOMP_FACTORY_ENTITY_H
#define SHINE_DECOMP_FACTORY_ENTITY_H

#include "../registry.h"
#include "../shine_object.h"

struct CWaypointNode;
struct CPlayerState;
struct CClient;
struct CSmdActionFrameEvent;
struct IdealEventRecord;
struct CWorldEventHeap;
struct ShineCollisionPlane;
struct ShineCollisionSurface;

struct CSmdActionSlot {
    int action, currentFrame, nextFrame;
    unsigned flags;
    int rangeStart, rangeEnd, loopStart, loopEnd;
    float frameTime, startTime, currentKeyTime, nextKeyTime, blendTime;
    CSmdActionFrameEvent* events;
    void* completionCallback;
    int blendMode;
};

struct CSmdBoneRotationOverride {
    float damage;
    int bone;
    float angles[3];
};

// CSObject in the class registry. New virtuals begin at +0x5c.
struct CEntity : CShineObject {
    CEntity();
    void ServerDestroyIndexedObject();
    void ServerObjectDispatchSpawnByClassName();
    int ServerObjectSetModelByName(char*);
    void ServerObjectSetBoundsAndRadius(float*, float*);
    void ApplyMapKeyValuePairs(CSObjectParser*);
    void ServerObjectRandomizeAngularVelocity(float);
    float GetClampedPlayerStatSum(CPlayerState*);
    unsigned GetEntityOrganStateFlags();
    CEntity* ServerObjectFindAttachmentParent();
    float GetEntityJumpSpeed();
    void ServerObjectCopyModelBounds(int);
    void ServerObjectWriteSaveRecord(_iobuf*, char*);
    void RecordPlayerItemPickupEvent(int, int);
    void ServerObjectAddNetworkEvent(int, int);
    bool BotTraceVisibilityToObject(CEntity*);
    void ServerCreatePositionalSoundEvent(unsigned, char*, float*, float);
    void ServerObjectAddSoundEvent(int, char*, float);
    void SetOriginAndResetTrajectory(float*);
    int ServerObjectResolveSavedObjectIdFields(ShineTypedFieldDescriptor*);

    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int GetClassSize();
    virtual void ApplyFields(void*);
    virtual int ReadFields(char*, char*);
    virtual void WriteFields(void*);
    virtual int ParseKeyValue(char*, char*);
    virtual void ReadTypedFieldFromString(void*, ShineTypedFieldDescriptor*, char*);
    virtual void WriteNonDefaultFields(_iobuf*, void*, ShineTypedFieldDescriptor*);
    virtual void* GetFieldBase(ShineTypedFieldDescriptor*, void*);
    virtual ~CEntity();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void InvokeSlot34(void*);
    virtual int Slot60(int, int, int, int, int, int);
    virtual IdealEventRecord* QueueEvent(CWorldEventHeap*, unsigned char, unsigned char, float, float,
                                         unsigned char, unsigned char, float, float);
    virtual void InvokeBlocked(void*);
    virtual void InvokeDie(void*, void*, void*, void*, void*);
    virtual void ResolveSavedFields();
    virtual void ResolveTarget();
    virtual void OnUse(CEntity*, CEntity*);
    virtual void OnTouch(CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);
    virtual void OnSpawn();
    virtual void OnThink();
    virtual void UnlinkFromWorld();
    virtual void RunMovement();
    virtual int Slot90(int);
    virtual CEntity* SpawnDebrisOrProjectile(char*, int, int, float*);
    virtual void LinkToWorld();

    ShineIntrusiveLink list;
    CEntity* team;
    float style;
    CEntity* enemy;
    float touchDebounceTime, origin[3], velocity[3], nextThinkTime;
    char* targetName;
    CEntity *targetObject, *backTargetObject;
    unsigned spawnFlags, flags;
    float health, angularVelocity[3], angles[3];
    CEntity* owner;
    float mins[3], maxs[3];
    short inWater;
    unsigned char movementType, solidType;
    float speed;
    char* className;                         // +0x08c
    char* target;
    float takeDamage, maxHealth;
    unsigned clipMask;
    float absMin[3], absMax[3], mass;
    CEntity* groundEntity;
    float gibHealth;
    char* clefName;
    CEntity* activator;
    char* message;
    float radius;
    void (__cdecl* touch)(CEntity*, CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);
    void (__cdecl* use)(CEntity*, CEntity*, CEntity*);
    void (__cdecl* think)(CEntity*);
    void (__cdecl* blocked)(CEntity*, void*);
    void* pain;
    void (__cdecl* die)(void*, void*, void*, void*, void*);
    float damage;
    unsigned waterContents;
    char* model;
    unsigned modelActionFlags;
    float modelPosition[3];
    CSmdActionSlot actions[4];
    CSmdBoneRotationOverride boneOverrides[8];

    int number;
    float origin2[3];
    union { float aiDistanceLimit; float portalAngles[3]; };
    int clefIndex, renderEffects, color;
    unsigned packedBounds, unknown2d4, unknown2d8;
    int tempEventType;
    unsigned modelFlags;
    int physicsMode;
    float positionTime, positionDuration, netOrigin[3], positionDelta[3], positionGravity;
    int rotationType;
    float rotationTime, rotationDuration, netAngles[3], netAngularVelocity[3], rotationGravity;
    unsigned char modelGroupEffects[8], modelIndex, modelIndex2, effectCount, boneEffectCount;
    unsigned char spawnCount, weapon, weaponSwitch, loopSound, lightStyle;
    int eventId, tempEventParam, groundEntityNumber;
    unsigned powerups;
    CPlayerState* playerState;
    CClient* client;
    unsigned serverFlags;
    int snapshotFrame;
    float eventTime;
    int freeOnEventExpire;
    float bleedDropTimer;
    short hitDamage[4];
    float hitTimer[4];
    char hitBleed[4];
    float projectileTimeOffset;
    int teamNumber, uniqueId;
    int removedOrInvalid;                   // +0x39c
    int linkCount;
    ShineIntrusiveLink area;
    int clusterCount, clusters[16], headNode, areaNumber, areaNumber2;
    float freeTime;
    ShineIntrusiveLink children;
    int unknown408;
    ShineIntrusiveLink attachment;
    int unknown414;
    unsigned char hasAttachedChildren, deadFlag, waypointEnvironment;
    CWaypointNode* currentWaypoint;
    CEntity* chain;
    float cargoOrigin[3], cargoAngles[3], savedOrigin[3], savedAngles[3];
    union { unsigned unknown454; CEntity* landingObject; };
    float lastTeleportTime;
    int thinkFunctionId;
    int spawnParam, entityType;             // +0x460, +0x464
};

typedef char CheckEntitySize[sizeof(CEntity) == 0x468 ? 1 : -1];

#endif
