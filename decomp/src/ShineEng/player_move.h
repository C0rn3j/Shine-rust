#ifndef SHINE_ENGINE_PLAYER_MOVE_H
#define SHINE_ENGINE_PLAYER_MOVE_H

#include "entity_client.h"
#include "world_collision.h"

struct CPlayerMove {
    CPlayerState* ps;
    int isClient;
    CUserCmd cmd;
    unsigned traceMask;
    int debugLevel, noFootsteps, field24, touchCount, touchedEntities[32];
    Vector3 mins, maxs;
    unsigned waterType;
    int waterLevel;
    float xySpeed;
    ServerTraceResult (__cdecl* trace)(float*, float*, float*, float*, int, unsigned, int);
    unsigned (__cdecl* pointContents)(float*);
};

struct CPlayerMoveLocals {
    void RegisterVariablesOnce_1011e730();
    void PlayerStateToClientEntityState(CPlayerState*, void*, int);
    int variablesRegistered;
    CPlayerMove* pm;
    Vector3 forward, right, up;
    float frameTime, dt;
    int walking, groundPlane, onLadder;
    ServerTraceResult groundTrace;
    float impactSpeed;
    Vector3 previousOrigin, previousVelocity;
    int previousWaterLevel;

    int PlayerSlideMoveWithGravity(int);
    void PlayerStepSlideMove(int);
    void PushPlayerStateEvent(int, int, CPlayerState*);
    void AddPlayerMoveEvent(int, int);
    void AddPlayerMoveTouchedEntity(int);
    void ClipVelocityVector(float*, float*, float*, float);
    void PlayerApplyMovementFriction();
    void PlayerAccelerateWishVelocity(float*, float, float);
    float PlayerCalculateCommandScale(CUserCmd*);
    void UpdatePlayerLegAnimDirection();

    int PlayerTryGroundJump();
    int CheckPlayerJumpInput();
    void StepPlayerSlideAndGravityDecay();
    void PlayerFlyOrWaterMove();
    void PlayerSpectatorOrNoclipMove();
    void PlayerAirMove();
    void UpdatePlayerAirTurnAndStep();
    void PlayerWalkMoveCandidate();
    void ApplyPlayerGroundFriction();
    void UpdatePlayerWalkMove();
    void ComputePlayerCrashLandDamage();
    void SetPlayerAllSolidGroundState();
    void CheckPlayerLiftGroundState();
    void PlayerCategorizeGroundTrace();
    void CheckPlayerWaterLevel();
    void SetPlayerMovementBounds();
    void UpdatePlayerSpeedAndBobCycle();
    void UpdatePlayerCrouchAndStandEvents();
    void UpdatePlayerMoveTimerFlags();
    void ApplyPlayerDeltaViewAngles(CPlayerState*, CUserCmd*);
    void FinishPlayerMoveStub();
    void ExecutePlayerMoveStep(CPlayerMove*);
    void StepPlayerMovementSimulation(CPlayerMove*);
    void UpdatePlayerWishMovementVectors();
    bool TryStepUpPlayerMove(bool);
    bool CheckBotCanStandAtPos();
    void PlayerAccelerateAirVelocity(float*, float);
};

typedef char CheckPlayerMove[sizeof(CPlayerMove) == 0xd8 ? 1 : -1];
typedef char CheckPlayerMoveLocals[sizeof(CPlayerMoveLocals) == 0x9c ? 1 : -1];
extern CPlayerMoveLocals g_playerMoveLocals;
int __stdcall CheckClientPickupTrajectoryOverlap(CPlayerState*, void*, float);

#endif
