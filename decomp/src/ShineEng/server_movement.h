#ifndef SHINE_ENGINE_SERVER_MOVEMENT_H
#define SHINE_ENGINE_SERVER_MOVEMENT_H

#include "server_trace.h"

struct CClient;
struct CSMovedObject;

struct IdealStringPool {
    void ServerInitializeGameImportsAndItemCount();
    void ServerCallActiveObjectVirtual74();
    char* InternStringAndDecodeNewlines(char*);
    int ServerBroadcastSoundMessage(char*, int, unsigned, CEntity*, float*, float*, float*, int, int);
    int ServerQueueClientOpcode13String(CClient*, char*, unsigned, int);
    int EntityLoadAndSpawnMapEntities(char*);
};

struct CUserCmd;
struct CPlayerMove;
struct ClientMovementProcessor {
    void ServerUpdateClientButtonState(CEntity*, CUserCmd*);
    void ServerProcessRecentPlayerEvents(CEntity*, int);
    void ServerDispatchUniqueMovementTouches(CEntity*, CPlayerMove*);
    int ServerCheckClientInactivity(CEntity*, CUserCmd*);
    void ServerProcessClientMoveCommand(CEntity*, CUserCmd*);
    void ServerReadDeltaMoveCommands(CClient*, int);
    void ServerApplyClientUserInfo(CClient*, char*);
    int ServerReadClientMessages();
    void ServerPollClientMessages();
    void EmitPlayerFootstepOrActionEvent(int);
};

struct ServerMovement {
    void RegisterGameVariableBatch_1004a740();
    void EntitySanitizeOriginAndClampVelocity(CEntity*);
    int EntityRunScheduledThinkIfDue(CEntity*);
    void EntityDispatchCollisionTouchCallbacks(CEntity*, ServerTraceResult*, int);
    void EntityMoveClientLinked(CEntity*);
    void ApplyEntityVerticalGravityStep(CEntity*, float);
    void ApplyEntityVerticalBuoyancyStep(CEntity*, float);
    ServerTraceResult EntityTraceMoveAndDispatchTouches(CEntity*, float*);
    int EntityTryPushMoveWithRollback(CEntity*, float*, float*);
    void EntityMovePusherChain(CEntity*);
    void EntityMoveThinkOnly(CEntity*);
    void EntityMoveIntegrateWithoutCollision(CEntity*);
    void EntityUpdateWaterContentsAndTransitionSound(CEntity*);
    void EntityMoveWithGravityAndCollision(CEntity*);
    bool EntityMoveAttachedChildren(CEntity*, float*, float*);
    void EntityApplyScaledGravityToPhysicsVelocity(CSMovedObject*, float);
    float EntityStepPushAndRotatePhysics(CSMovedObject*, float*, float*, float, float);
    void EntityMovePhysicsIterative(CSMovedObject*);
    void EntityRunRotatingMovement(CSMovedObject*);
};

extern ServerMovement g_serverMovement;
extern IdealStringPool g_idealFallbackPool;

#endif
