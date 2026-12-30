#ifndef SHINE_DECOMP_FACTORY_ENTITY_H
#define SHINE_DECOMP_FACTORY_ENTITY_H

struct _iobuf;
struct ShineClassHierarchyNode;
struct CWaypointNode;
struct CPlayerState;
struct CClient;
struct CSmdActionFrameEvent;
struct IdealEventRecord;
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

// CSObject in the class registry. The factories call only the deleting
// destructor (+0x50); the item constructors also emit complete vtables.
// Slot names and signatures for the shared stubs remain provisional.
struct CEntity {
    CEntity();
    int ServerObjectSetModelByName(char*);
    virtual void PrintFieldDescriptors(_iobuf*);
    virtual int Slot04();
    virtual void Slot08(int);
    virtual int Slot0c();
    virtual int GetClassSize();
    virtual void ApplyFields(void*);
    virtual void Slot18(int);
    virtual void ReadFields(void*, void*);
    virtual unsigned char Slot20(int);
    virtual void Slot24();
    virtual int Slot28();
    virtual int Slot2c();
    virtual int Slot30();
    virtual void WriteFields(void*);
    virtual int ParseKeyValue(unsigned, unsigned);
    virtual void ReadTypedFieldFromString(int, void*, char*);
    virtual int FindCaseInsensitiveEntry(char*, void*, void**, void*);
    virtual void WriteNonDefaultFields(_iobuf*, void*, void**);
    virtual void* AppendRefNode(void*, unsigned);
    virtual void IterateRefList(void*, void**, void*);
    virtual ~CEntity();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    virtual void InvokeSlot34(void*);
    virtual int Slot60(int, int, int, int, int, int);
    virtual IdealEventRecord* QueueEvent(void*, unsigned char, unsigned char, float, float,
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

    void *listNext, *listPrev;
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
    void (__cdecl* touch)(CEntity*, CEntity*);
    void (__cdecl* use)(CEntity*, CEntity*, CEntity*);
    void (__cdecl* think)(CEntity*);
    void *blocked, *pain, *die;
    float damage;
    unsigned waterContents;
    char* model;
    unsigned modelActionFlags;
    float modelPosition[3];
    CSmdActionSlot actions[4];
    CSmdBoneRotationOverride boneOverrides[8];

    int number;
    float origin2[3], aiDistanceLimit;
    unsigned unknown2bc, unknown2c0;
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
    void *areaNext, *areaPrev;
    int clusterCount, clusters[16], headNode, areaNumber, areaNumber2;
    float freeTime;
    void *childrenNext, *childrenPrev;
    int unknown408;
    void *attachmentNext, *attachmentPrev;
    int unknown414;
    unsigned char hasAttachedChildren, deadFlag, waypointEnvironment;
    CWaypointNode* currentWaypoint;
    CEntity* chain;
    float cargoOrigin[3], cargoAngles[3], savedOrigin[3], savedAngles[3];
    unsigned unknown454;
    float lastTeleportTime;
    int thinkFunctionId;
    int spawnParam, entityType;             // +0x460, +0x464
};

typedef char CheckEntitySize[sizeof(CEntity) == 0x468 ? 1 : -1];

#endif
