#ifndef SHINE_CLIENT_MODELS_H
#define SHINE_CLIENT_MODELS_H

#include "client_animation.h"
#include "client_effects.h"
#include "animation_defs.h"
#include "player_move.h"
#include "item_defs.h"

struct ModelSnapshotEntity {
    int number;
    unsigned char fields04[0xac];
};
struct ModelSnapshot {
    int field00;
    float serverTime;
    int fields08[17];
    CPlayerState ps;
    int count;
    ModelSnapshotEntity entities[256];
};

// Client game fields used by prediction and damage feedback.
struct ClientModels {
    unsigned char fields00[0x2b450];
    CCObject** objects;
    unsigned char fields2b454[0x2b548 - 0x2b454];
    float responseRoll, responsePitch, damageRoll, damagePitch;
    float damageAmount, damageEndTime, damageTime, damageClientTime;
    float lastFire, field2b56c, time, predictedStartTime, oldTime;
    int fields2b57c[3];
    ModelSnapshot *snapshot, *nextSnapshot;
    unsigned char fields2b590[0x42338 - 0x2b590];
    int validPrediction;
    float physicsTime;
    int teleported, nextTeleported;
    float errorOrigin[3], errorTime, landChange, landTime;
    CPlayerState player;
    int skipWorldObjects;
    CCObject* predicted;

    CCObject* ClientGetOrCreateObjectByNumber(int);
    void ClientDispatchSnapshotEvent(CCObject*, float*);
    CItemDef* ClientFindWeaponByCachedMedia(int);
    void ClientEvaluateTrajectory(int*, float, float*);
    void ClientPlayThresholdedPainSound(CCObject*, int);
    void ClientComputeDirectionalViewResponse(int, int, int);
    void ClientEmitScreenBloodEffect();
    void ClientBuildSnapshotCollisionObjectLists();
    void ClientTraceSnapshotCollisionObjects(ServerMoveClipWorkspace*);
    void ClientAdjustPositionForObjectMotion(float*, int, float, float, float*);
    void ClientPredictItemPickup(CCObject*);
    void ClientCheckPredictedPlayerOverlaps();
    void ClientPlayPainOnStateDecrease(CPlayerState*, CPlayerState*);
    void ClientDispatchPlayerStateSnapshotEvents(CPlayerState*, CPlayerState*);
    void ClientHandlePlayerStateTransition(CPlayerState*, CPlayerState*);
    void ClientTransitionHook();
    void ClientInterpolatePlayerSnapshotState(int);
    void ClientPredictPlayerStateFromCommands();
};
typedef char CheckModelSnapshotEntity[sizeof(ModelSnapshotEntity) == 0xb0 ? 1 : -1];
typedef char CheckModelGameFields[sizeof(ClientModels) == 0x429e4 ? 1 : -1];

struct ClientCommandInput {
    void ClientInputGetUserCommand(int, CUserCmd*);
};
// The pickup test shares the stdcall body in player_move.cpp. This call also
// supplies the movement context in ECX.
struct ClientPickupMove : CPlayerMoveLocals {
    int CheckClientPickupTrajectoryOverlap(CPlayerState*, void*, float);
};
struct RibbonVertex {
    float position[3];
    EffectRGBA color;
    float u, v;
};
typedef char CheckRibbonVertex[sizeof(RibbonVertex) == 24 ? 1 : -1];
struct RibbonDisplay : EffectDisplay {
    virtual void Slotf8() = 0;
    virtual void Slotfc() = 0;
    virtual void Slot100() = 0;
    virtual void Slot104() = 0;
    virtual void QueueIndexedEffectorTriangleFan(int, int, RibbonVertex*) = 0;
};

extern "C" {
extern ClientModels g_ClientGame;
extern int g_nClient_third_person, g_nClient_frame_count, g_nClient_player_entity_num;
extern float g_afClient_death_camera_angles[3], g_flClient_game_time, g_lastFire;
extern CPlayerState g_Temp_weapon_predict_ps, g_sClient_predicted_ps;
extern CClientAnimDescriptor g_aClient_corpse_death_anim_descriptors[];
int ClientDispatchModelAnimationDescriptor(CClientAnimDescriptor*, void*, CSmdModelAnimState*, int);
int ClearModelAnimationSlotsByMask(CSmdModelAnimState*, int, int);
void UpdateClientModelAnimationFrame(CCObject*, CSmdModelAnimState*, int);
extern NetworkCvar g_cvar_cg_Blood, g_cvar_cg_Gibs, g_cvar_cg_NoPredictItems;
extern NetworkCvar g_cvar_cg_NoPredict, g_cvar_cg_NoFootSteps, g_cvar_cg_ErrorDecay;
extern int g_aClient_gib_media_ids[2][8];
extern CCObject *g_apSnapshotSolidObjects[256], *g_apSnapshotTriggerObjects[256];
extern int g_nNumSnapshotSolidObjects, g_nNumSnapshotTriggerObjects, g_nTotalTraceCount;
extern int g_nClient_max_object_num;
extern CCObject** g_ppClientMoveObjects;
extern EngineInlineModel*** g_hudModels;
extern ClientCommandInput g_hudInput;
extern int g_hudCommandNumber;
extern CPlayerMove g_clientPredictionMove;
extern int g_clientPredictedGrounded;
extern double g_dEngine_frame_delta_sec;
extern int g_nCurved_ribbon_has_prev_edge;
extern float g_aCurved_ribbon_prev_pos_edge[3], g_aCurved_ribbon_prev_neg_edge[3];
void ConsoleVariableClearModifiedFlags(unsigned);
CItemDef* FindItemDefinitionByClassName(char*);
ServerTraceResult TracePlayerMoveBox(float*, float*, float*, float*, int, unsigned, int);
double __cdecl sin(double);
}
float InterpolateWrappedAngle(float, float, float);
unsigned ClientPointContentsWithLeaf(float*, int);
int ClientCurvedSpriteHasPointInFrontOfView(EffectSprite*);
void ClientDrawCurvedSpriteSegments(EffectSprite*);
void ClientDrawViewFacingSpriteSegment(EffectSprite*, float*, float*, float, float);

#endif
