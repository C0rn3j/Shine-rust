#include "entity_client.h"
#include "item_defs.h"
#include "startup.h"
#include "server_trace.h"
#include "network_schedule.h"
#include "server_services.h"
#include "world_events.h"
#include "guard.h"

// Some descriptor tables interleave a 4-byte value between records.
// The six death descriptors at 10189798 are contiguous.
struct CClientAnimDescriptor {
    char* action;
    int start, end, loopStart, loopEnd;
    CSmdActionFrameEvent* events;
    unsigned flags;
    void* completion;
    int slot;
};
typedef char CheckAnimDescriptor[sizeof(CClientAnimDescriptor) == 36 ? 1 : -1];

struct PlayerModel {
    virtual void Slot00();
    virtual void Slot04();
    virtual void Slot08();
    virtual void Slot0c();
    virtual int Dispatch(void*, char*, unsigned, int, int, int, int, CSmdActionFrameEvent*, void*, float, int);
    virtual void Update(void*, void*, float);
    virtual void UpdateServer(void*, void*, float);
    virtual int Clear(void*, int);
    virtual void Slot20();
    virtual void Slot24();
    virtual void Slot28();
    virtual void Slot2c();
    virtual void Slot30();
    virtual void Slot34();
    virtual void Slot38();
    virtual void Slot3c();
    virtual void Slot40();
    virtual void Slot44();
    virtual int BoneGroup(int);
    virtual void Slot4c();
    virtual void Slot50();
    virtual void Slot54();
    virtual void Slot58();
    virtual int FindBone(char*);
};

struct IntermissionTask {
    char* GetIntermissionTitle();
    int GetIntermissionFlags();
};
struct IntermissionRules : IdealServerRules {
    IntermissionTask* currentTask;
};
struct ClientMovementProcessor {
    void ServerProcessClientMoveCommand(CEntity*, CUserCmd*);
};
extern ClientMovementProcessor g_clientMovementProcessor;
struct PlayerLocalizer {
    char* Token(char*);
};
struct PlayerSnapshotWriter {
    void PlayerStateToClientEntityState(CPlayerState*, void*, int);
};
struct CSBodyQueObject : CSMovedObject {
    CSBodyQueObject* nextBody;
};
typedef char CheckBodyQue[sizeof(CSBodyQueObject) == 0x4f0 ? 1 : -1];

extern CServer g_server;
extern CNet g_networkMessages;
extern float g_vectorOrigin[3];
float UnpackAngle16BitToDegrees(float);
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);
void ComputeAxisAngleBetweenVectors(const float*, const float*, float*);

extern "C" {
__declspec(dllimport) int __cdecl rand();
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
#pragma intrinsic(strcpy, strcat)
__declspec(dllimport) int __cdecl _strnicmp(const char*, const char*, unsigned);
double __cdecl sqrt(double);
double __cdecl fabs(double);
void* __cdecl memset(void*, int, unsigned);
void* __cdecl memcpy(void*, const void*, unsigned);
#pragma intrinsic(sqrt, fabs, memset, memcpy)

extern char*** g_modelTable;
extern char g_szEmptyString[];
extern float g_flServer_game_time, g_flClient_game_time, g_flServer_sim_time;
extern float g_spawnMins[3], g_spawnMaxs[3], g_intermissionOrigin[3], g_intermissionAngles[3];
extern int g_nServerTimeLimitHit, g_nServerScoreLimitHit;
extern CEntity** g_ppServer_entities;
extern NetworkCvar g_cvar_new_game_test, g_cvar_bodyque_time;
extern int g_nServer_steparound_anim_slot, g_nMeans_of_death;
extern float g_afServer_waist_fire_rotation_angles[3];
extern CWorldEventHeap g_Ideal_ai_event_heap;
extern PlayerSnapshotWriter g_snapshotWriter;
extern CSBodyQueObject* g_pBodyque_cursor;
extern CClientAnimDescriptor g_aPlayer_death_anim_descriptors[6];
extern int g_nLevel_freeze_players;
extern int (*g_pfnBot_spawn_callback)(CEntity*, int);
extern PlayerLocalizer g_localizer;
extern unsigned g_nLocalizationTokenCursor;
extern char g_szLocalizationTokenRing[16][64];
extern double g_dEngine_frame_delta_sec;
extern float g_flIntermission_time;
extern NetworkCvar g_cvar_fov, g_cvar_sv_Inactivity;
extern char g_szBot_classname[];
void ServerBroadcastFormattedPrint(CServer*, int, int, const char*, ...);
void FormatAndApplyClientDamageReport(CEntity*, CEntity*, float);
CEntity* CtfSelectTeamSpawnPoint(CEntity*);
void PlayerThink(CEntity*);
void OnPlayerRespawn(CEntity*);
void KillEntitiesInTeleporterBox(CEntity*);
void UpdatePlayerTimersAndPowerups(CEntity*);

CEntity* FindNextEntityByStringField(CEntity*, int, char*);
CEntity* PickRandomEntityByTargetName(char*);
void VectorToEulerAngles(float*, float*);
CEntity* ServerSpawnTemporaryEventWithParameter(int, float*, int);
CEntity* SpawnDroppedItemEntity(CEntity*, CItemDef*);
CItemDef* FindItemDefinitionByClassName(char*);
void SpawnDroppedGameModeFlag(CEntity*, CItemDef*);
void DropPlayerActiveWeaponOnDeath(CEntity*);
void OnPlayerHolster(CEntity*);
void UpdatePlayerLegsAnimation(CEntity*);
void UpdatePlayerUpperBodyWeaponAnim(CEntity*, int);
void PlayPlayerStepAroundRightLegsAnim(CEntity*);
void PlayPlayerStepAroundLeftLegsAnim(CEntity*);
void PlayPlayerStandingLegsAnim(CEntity*);
void PlayPlayerSwim45LegsAnim(CEntity*);
void SetPlayerIdleLegsAnimation(CEntity*);
void PlayPlayerRunningWeaponAnimResetWaist(CEntity*);
void CorpseThink(CEntity*);
void DropCarriedCtfFlag(CEntity*);
void FormatAndBroadcastPlayerDeathMessage(CEntity*, CEntity*, CEntity*);
float ApplyEntityDamageAndKnockback(CEntity*, CEntity*, CEntity*, float*, float*, float*,
                                    float, int, int, int, char, int);

#define MODEL(i) ((PlayerModel*)(*g_modelTable)[i])
#define COPY3(dst, src) do { (dst)[0] = (src)[0]; (dst)[1] = (src)[1]; (dst)[2] = (src)[2]; } while (0)
#define CLEAR(mask) ClearModelAnimationSlotsByMask((CSmdModelAnimState*)&ent->model, mask, ent->modelIndex)
#define PLAY(name) ServerDispatchModelAnimationDescriptor(&g_sAnimDesc_SV3P_##name, ent, \
                        (CSmdModelAnimState*)&ent->model, ent->modelIndex)
#define EVENT(id, param) ent->ServerObjectAddNetworkEvent(id, param)

float CalculateFallDamageFromSpeed(float speed, int quadratic) {
    if (!quadratic) {
        if (speed > 600)
            return (speed - 550) * 0.04f;
    } else {
        speed *= speed;
        if (speed > 330000)
            return (speed - 330000) * 0.00025;
    }
    return 0;
}

int ClientDispatchModelAnimationDescriptor(CClientAnimDescriptor* d, void*, CSmdModelAnimState* state, int index) {
    return MODEL(index)->Dispatch(state, d->action, d->flags, d->start, d->end, d->loopStart,
                                  d->loopEnd, d->events, d->completion, g_flClient_game_time, d->slot);
}

int ServerDispatchModelAnimationDescriptor(CClientAnimDescriptor* d, CEntity*, CSmdModelAnimState* state, int index) {
    return MODEL(index)->Dispatch(state, d->action, d->flags, d->start, d->end, d->loopStart,
                                  d->loopEnd, d->events, d->completion, g_flServer_sim_time, d->slot);
}

void UpdateClientModelAnimationFrame(void* obj, void* state, int index) {
    if (index > 0)
        MODEL(index)->Update(state, obj, g_flClient_game_time);
}

void UpdateServerModelAnimationFrame(CEntity* ent, void* state, int index) {
    if (index > 0)
        MODEL(index)->UpdateServer(state, ent, g_flServer_sim_time);
}

int ClearModelAnimationSlotsByMask(CSmdModelAnimState* state, int mask, int index) {
    return MODEL(index)->Clear(state, mask);
}

int CheckSpawnPointOccupied(CEntity* spot) {
    CEntity* objects[1024];
    float mins[3], maxs[3];
    mins[0] = g_spawnMins[0] + spot->origin[0];
    mins[1] = g_spawnMins[1] + spot->origin[1];
    mins[2] = g_spawnMins[2] + spot->origin[2];
    maxs[0] = g_spawnMaxs[0] + spot->origin[0];
    maxs[1] = g_spawnMaxs[1] + spot->origin[1];
    maxs[2] = g_spawnMaxs[2] + spot->origin[2];
    int count = g_sServerCollisionWorld.ServerWorldQueryAreaObjects(mins, maxs, objects, 1024, 1);
    for (int i = 0; i < count; ++i) {
        CEntity* ent = objects[i];
        if (ent->playerState && ent->playerState->stats[0] > 0)
            return 1;
    }
    return 0;
}

CEntity* PickRandomSpawnPointByClassName(char* name, int preferFree) {
    CEntity* choices[128];
    int count = 0, total = 0;
    CEntity* spot = 0;
    while ((spot = FindNextEntityByStringField(spot, 0x8c, name)) != 0 && count < 128) {
        ++total;
        if (!preferFree || !CheckSpawnPointOccupied(spot))
            choices[count++] = spot;
    }
    if (count)
        return choices[rand() % count];
    if (total)
        return FindNextEntityByStringField(0, 0x8c, name);
    return 0;
}

CEntity* SelectFallbackPlayerSpawnPoint(int preferFree) {
    CEntity* spot = PickRandomSpawnPointByClassName("testplayerstart", preferFree);
    if (!spot) spot = PickRandomSpawnPointByClassName("info_player_deathmatch", preferFree);
    if (!spot) spot = PickRandomSpawnPointByClassName("info_player_start", preferFree);
    if (!spot) spot = PickRandomSpawnPointByClassName("player_start", preferFree);
    if (!spot) spot = PickRandomSpawnPointByClassName("info_player_team1", preferFree);
    if (!spot) spot = PickRandomSpawnPointByClassName("info_player_team2", preferFree);
    if (!spot) {
        g_pEngineHost->ErrorFormatted("SelectRandomDMSpawnPoint(): couldn't find spawn point\n");
        return 0;
    }
    return spot;
}

CEntity* SelectRandomIntermissionCamera() {
    CEntity* choices[128];
    int count = 0;
    CEntity* spot = 0;
    while ((spot = FindNextEntityByStringField(spot, 0x8c, "info_player_intermission")) != 0 && count < 128)
        choices[count++] = spot;
    if (count)
        return choices[rand() % count];
    return 0;
}

void SetupIntermissionCameraView() {
    CEntity* spot = SelectRandomIntermissionCamera();
    if (!spot)
        spot = SelectFallbackPlayerSpawnPoint(0);
    COPY3(g_intermissionOrigin, spot->origin);
    COPY3(g_intermissionAngles, spot->angles);
    if (spot->targetName) {
        CEntity* target = PickRandomEntityByTargetName(spot->targetName);
        if (target) {
            float dir[3];
            dir[0] = target->origin[0] - g_intermissionOrigin[0];
            dir[1] = target->origin[1] - g_intermissionOrigin[1];
            dir[2] = target->origin[2] - g_intermissionOrigin[2];
            VectorToEulerAngles(dir, g_intermissionAngles);
        }
    }
}

void RespawnPlayerAtIntermissionCamera(CClient* client) {
    CEntity* ent = g_ppServer_entities[client->playerState->clientEntityIndex];
    if (!ent) return;
    COPY3(ent->origin, g_intermissionOrigin);
    COPY3(ent->playerState->origin, g_intermissionOrigin);
    COPY3(ent->playerState->viewAngles, g_intermissionAngles);
    ent->playerState->movementType = 5;
    memset(ent->playerState->powerups, 0, sizeof(ent->playerState->powerups));
    ent->playerState->renderFlags = 0;
    ent->renderEffects = 0;
    ent->tempEventType = 0;
    ent->modelIndex = 0;
    ent->loopSound = 0;
    ent->eventId = 32;
    if (!g_pServer_game_rules) return;
    IntermissionTask* task = ((IntermissionRules*)g_pServer_game_rules)->currentTask;
    ShineSizeBuffer* msg = &client->connection->channel.outgoing;
    g_networkMessages.NetworkMessageWriteByte(msg, 22);
    char* title;
    if (task && (title = task->GetIntermissionTitle()))
        g_networkMessages.NetworkMessageWriteString(msg, title);
    else
        g_networkMessages.NetworkMessageWriteString(msg, g_szEmptyString);
    int flags;
    if (!task || !(flags = task->GetIntermissionFlags())) {
        flags = 1;
        if (g_nServerTimeLimitHit) flags |= 64;
        if (g_nServerScoreLimitHit) flags |= 128;
    }
    g_networkMessages.NetworkMessageWrite16Bits(msg, flags);
}

void DropAndHolsterPlayerWeapon(CEntity* ent) {
    if (ent->client) {
        if (ent->client->state) {
            ServerSpawnTemporaryEventWithParameter(0x42, ent->playerState->origin, 0);
            DropPlayerActiveWeaponOnDeath(ent);
        }
        ent->UnlinkFromWorld();
        ent->modelIndex = 0;
        ent->removedOrInvalid = 1;
        ent->className = "disconnected";
        ent->client->state = 0;
        ent->client->active = 0;
    }
}

void ResetPlayerStateOnRespawn(CPlayerState* ps) {
    if (!ps) return;
    ps->protectorRegenTime = 0;
    ps->painDebounceTime = 0;
    memset(ps->stats, 0, sizeof(ps->stats));
    memset(ps->powerups, 0, sizeof(ps->powerups));
    memset(ps->ammo, 0, sizeof(ps->ammo));
    memset(ps->modelGroupEffects, 0, sizeof(ps->modelGroupEffects));
    memset(&ps->viewModel, 0, sizeof(ps->viewModel) + sizeof(ps->viewModelBoneOverrides));
    ps->stats[2] = 0;
    ps->stats[1] = -1;
    ps->stats[7] = 1;
    ps->organState = -1;
    if (g_cvar_new_game_test.integerValue != 0x1d9e2) {
        ps->stats[0] = 100;
        ps->stats[5] = 100;
    } else {
        ps->stats[0] = 500;
        ps->stats[5] = 500;
        ps->stats[4] = 500;
    }
    ps->ammo[g_items[0].ammoType] = 50;
    ps->weaponModelIndex = -1;
    ps->pendingWeapon = -1;
    ps->deltaAngles[0] = ps->deltaAngles[1] = ps->deltaAngles[2] = 0;
    ps->damageCount = 0;
    ps->movementType = 0;
    ps->inactivityWarning = 0;
    ps->inactivityTime = g_flServer_game_time + 60;
    ps->field440 = 0;
    ps->bobCycle = 0;
    ps->weaponButtons = 0;
    ps->oldWeaponButtons = 0;
    ps->latchedWeaponButtons = 0;
    ps->weaponState = 0;
    ps->oldWeaponState = 0;
    ps->intermissionReady = 0;
    ps->field424 = 0;
    ps->velocity[0] = ps->velocity[1] = ps->velocity[2] = 0;
    ps->movementFlags = 0;
    ps->movementTime = 0;
    memset(&ps->smoothMoveCursor, 0, sizeof(*ps) - 0x498);
}

void SyncEntityHealthFromPlayerStats(CEntity* ent) {
    if (ent->playerState) {
        ent->health = ent->playerState->stats[0];
        ent->maxHealth = ent->playerState->stats[5];
    }
}

void SetPlayerViewAngles(CEntity* ent, float* angles) {
    if (!ent->playerState) return;
    for (int i = 0; i < 3; ++i)
        ent->playerState->deltaAngles[i] = ((int)(angles[i] * (65536.0f / 360)) & 65535)
                                          - ent->playerState->command.angles[i];
    COPY3(ent->angles, angles);
    COPY3(ent->playerState->viewAngles, ent->angles);
}

#define WEAPON_ANIMS(weapon) \
    extern CClientAnimDescriptor g_sAnimDesc_SV3P_Switch_##weapon##_Holster; \
    extern CClientAnimDescriptor g_sAnimDesc_SV3P_Switch_##weapon##_Draw; \
    extern CClientAnimDescriptor g_sAnimDesc_SV3P_Staying_##weapon##_Loop; \
    extern CClientAnimDescriptor g_sAnimDesc_SV3P_Running_##weapon##_Transition; \
    extern CClientAnimDescriptor g_sAnimDesc_SV3P_Running_##weapon##_Loop; \
    extern CClientAnimDescriptor g_sAnimDesc_SV3P_Firing_##weapon##_Transition; \
    extern CClientAnimDescriptor g_sAnimDesc_SV3P_Firing_##weapon##_Loop
WEAPON_ANIMS(Pistol);
WEAPON_ANIMS(MachineGun);
WEAPON_ANIMS(Shotgun);
WEAPON_ANIMS(GLauncher);
WEAPON_ANIMS(Rifle);
WEAPON_ANIMS(RLauncher);
WEAPON_ANIMS(Hyperblaster);
WEAPON_ANIMS(Sonic);
#undef WEAPON_ANIMS

extern CClientAnimDescriptor g_sAnimDesc_SV3P_StepAroundRight_Legs, g_sAnimDesc_SV3P_StepAroundLeft_Legs;
extern CClientAnimDescriptor g_sAnimDesc_SV3P_Running_Legs_Transition, g_sAnimDesc_SV3P_Running_Legs_Loop;
extern CClientAnimDescriptor g_sAnimDesc_SV3P_Walking_Legs_Loop;
extern CClientAnimDescriptor g_sAnimDesc_SV3P_WalkBack_Legs_Transition, g_sAnimDesc_SV3P_WalkBack_Legs_Loop;
extern CClientAnimDescriptor g_sAnimDesc_SV3P_Staying_Legs_Transition, g_sAnimDesc_SV3P_Staying_Legs_Loop;
extern CClientAnimDescriptor g_sAnimDesc_SV3P_Jumping_Legs_Transition, g_sAnimDesc_SV3P_Jumping_Legs_Main;
extern CClientAnimDescriptor g_sAnimDesc_SV3P_Swimming_Legs;

// Weapon IDs outside 1..7 fall through to the pistol descriptor.
#define WEAPON_CASES(action, phase, result) \
    case 1: result PLAY(action##_MachineGun_##phase); break; \
    case 2: result PLAY(action##_Shotgun_##phase); break; \
    case 3: result PLAY(action##_GLauncher_##phase); break; \
    case 4: result PLAY(action##_Rifle_##phase); break; \
    case 5: result PLAY(action##_RLauncher_##phase); break; \
    case 6: result PLAY(action##_Hyperblaster_##phase); break; \
    case 7: result PLAY(action##_Sonic_##phase); break; \
    default: result PLAY(action##_Pistol_##phase); break

#define BONE(name, id, group) \
    int id = MODEL(ent->modelIndex)->FindBone(name); \
    int group = MODEL(ent->modelIndex)->BoneGroup(id)

void ResetPlayerTorsoAndWaistAim(CEntity* ent) {
    BONE("Neck", neck, n);
    BONE("Waist", waist, w);
    ent->boneOverrides[w].bone = waist;
    ent->boneOverrides[n].bone = neck;
    ent->boneOverrides[w].angles[0] = 0;
    ent->boneOverrides[n].angles[0] = 0;
    ent->boneOverrides[w].angles[1] = 0;
    ent->boneOverrides[n].angles[2] = 0;
}

int GetEntityActiveWeaponIndex(CEntity* ent) {
    return ent->playerState->stats[2];
}

int GetEntityPendingWeaponIdClamped(CEntity* ent) {
    CPlayerState* ps = ent->playerState;
    return ps->pendingWeapon < 0 ? 0 : ps->pendingWeapon;
}

void StartPlayerWeaponSwitchHolsterAnim(CEntity* ent) {
    CLEAR(-1);
    UpdatePlayerLegsAnimation(ent);
    switch (GetEntityActiveWeaponIndex(ent)) {
        WEAPON_CASES(Switch, Holster, (void));
    }
}

void StartPlayerWeaponSwitchDrawAnim(CEntity* ent) {
    CLEAR(-1);
    UpdatePlayerLegsAnimation(ent);
    switch (GetEntityPendingWeaponIdClamped(ent)) {
        WEAPON_CASES(Switch, Draw, (void));
    }
}

void OnPlayerWeaponHolsterAnimComplete(CEntity* ent) {
    OnPlayerHolster(ent);
    StartPlayerWeaponSwitchDrawAnim(ent);
}

void OnPlayerWeaponSwitchAnimComplete(CEntity* ent) {
    CPlayerState* ps = ent->playerState;
    if (ps->pendingWeapon >= 0) {
        ps->stats[2] = ps->pendingWeapon;
        ps->pendingWeapon = -1;
    }
    UpdatePlayerUpperBodyWeaponAnim(ent, ent->actions[0].flags & 0x200);
}

float ComputePlayerTorsoYawDelta(CEntity* ent) {
    float view = ent->playerState->viewAngles[1];
    float legs = ent->playerState->legsAngles[1];
    // Only the opposite heading is truncated. The delta retains fractional degrees.
    float opposite = ((int)legs + 180) % 360;
    if (legs < 180) {
        if (view > legs) {
            if (view < opposite) return view - legs;
            return -((360 - view) + legs);
        }
        goto direct;
    } else {
        if (view >= legs) goto direct;
        if (view > opposite) goto direct;
        return (360 - legs) + view;
    }
direct:
    return view - legs;
}

void UpdatePlayerTorsoAndWaistAim(CEntity* ent) {
    CPlayerState* ps = ent->playerState;
    BONE("Neck", neck, n);
    BONE("Waist", waist, w);
    ent->boneOverrides[w].bone = waist;
    ent->boneOverrides[n].bone = neck;
    float delta = ComputePlayerTorsoYawDelta(ent);
    if (fabs(delta) >= 45.0) {
        if (delta < 0)
            PlayPlayerStepAroundRightLegsAnim(ent);
        else
            PlayPlayerStepAroundLeftLegsAnim(ent);
    } else {
        ent->boneOverrides[w].angles[0] = -delta * 0.75;
        ent->boneOverrides[n].angles[0] = -delta * 0.75;
    }
    ent->boneOverrides[w].angles[1] = -ps->viewAngles[0] * 0.75;
    ent->boneOverrides[n].angles[2] = -ps->viewAngles[0] * 0.75;
}

void UpdatePlayerTorsoYawAndBoneHooks(CEntity* ent) {
    CPlayerState* ps = ent->playerState;
    float delta = ComputePlayerTorsoYawDelta(ent);
    ps->legsAngles[1] += delta / (ent->actions[g_nServer_steparound_anim_slot - 1].rangeEnd -
                                  ent->actions[g_nServer_steparound_anim_slot - 1].currentFrame);
    BONE("Neck", neck, n);
    BONE("Waist", waist, w);
}

void PlayPlayerStepAroundRightLegsAnim(CEntity* ent) {
    int slot = PLAY(StepAroundRight_Legs);
    if (slot) {
        ent->actions[slot - 1].frameTime *= 0.5;
        g_nServer_steparound_anim_slot = slot;
    }
}

void PlayPlayerStepAroundLeftLegsAnim(CEntity* ent) {
    int slot = PLAY(StepAroundLeft_Legs);
    if (slot) {
        ent->actions[slot - 1].frameTime *= 0.5;
        g_nServer_steparound_anim_slot = slot;
    }
}

void OnServerStepAroundLegsAnimComplete(CEntity* ent) {
    CPlayerState* ps = ent->playerState;
    COPY3(ps->legsAngles, ps->viewAngles);
    PlayPlayerStandingLegsAnim(ent);
}

void PlayPlayerRunningLegsAnim(CEntity* ent) {
    int slot = PLAY(Running_Legs_Transition);
    if (slot)
        ent->actions[slot - 1].frameTime *= 0.5;
}

void OnServerRunningLegsStartComplete(CEntity* ent) {
    if (!ent->playerState->pendingWeapon)
        CLEAR(-1);
    int slot = PLAY(Running_Legs_Loop);
    if (slot) {
        ent->actions[slot - 1].frameTime *= 0.75;
        UpdatePlayerUpperBodyWeaponAnim(ent, 1);
    }
}

static inline float Speed(float* v) {
    return sqrt(v[0]*v[0] + v[1]*v[1] + v[2]*v[2]);
}

void CheckServerStopRunningLegsAnim(CEntity* ent) {
    if (Speed(ent->velocity) < 30.0)
        SetPlayerIdleLegsAnimation(ent);
}

void OnServerWalkingLegsStartComplete(CEntity* ent) {
    if (!ent->playerState->pendingWeapon)
        CLEAR(-1);
    PLAY(Walking_Legs_Loop);
    UpdatePlayerUpperBodyWeaponAnim(ent, 0);
}

void CheckServerStopWalkingLegsAnim(CEntity* ent) {
    if (Speed(ent->velocity) < 5.0)
        SetPlayerIdleLegsAnimation(ent);
}

void PlayPlayerWalkBackLegsAnim(CEntity* ent) {
    PLAY(WalkBack_Legs_Transition);
}

void OnServerWalkBackLegsStartComplete(CEntity* ent) {
    if (!ent->playerState->pendingWeapon)
        CLEAR(-1);
    PLAY(WalkBack_Legs_Loop);
    UpdatePlayerUpperBodyWeaponAnim(ent, 0);
}

void ResetPlayerWaistBoneTransform(CEntity* ent) {
    BONE("Waist", waist, w);
    ent->boneOverrides[w].bone = waist;
    ent->boneOverrides[w].angles[0] = 0;
    ent->boneOverrides[w].angles[1] = 0;
    ent->boneOverrides[w].angles[2] = 0;
}

void ResetPlayerHipBoneTransforms(CEntity* ent) {
    BONE("RightHip", right, r);
    ent->boneOverrides[r].bone = right;
    ent->boneOverrides[r].angles[1] = 0;
    BONE("LeftHip", left, l);
    ent->boneOverrides[l].bone = left;
    // The reset uses the bone number for this last write.
    ent->boneOverrides[left].angles[1] = 0;
}

void ApplyPlayerHipStrafeYawNegative30(CEntity* ent) {
    BONE("RightHip", right, r);
    ent->boneOverrides[r].bone = right;
    ent->boneOverrides[r].angles[1] = -30;
    BONE("LeftHip", left, l);
    ent->boneOverrides[l].bone = left;
    ent->boneOverrides[l].angles[1] = -30;
    PlayPlayerRunningLegsAnim(ent);
}

void ApplyPlayerHipStrafeYawPositive30(CEntity* ent) {
    BONE("RightHip", right, r);
    ent->boneOverrides[r].bone = right;
    ent->boneOverrides[r].angles[1] = 30;
    BONE("LeftHip", left, l);
    ent->boneOverrides[l].bone = left;
    ent->boneOverrides[l].angles[1] = 30;
    PlayPlayerRunningLegsAnim(ent);
}

void UpdatePlayerLegsAnimation(CEntity* ent) {
    CPlayerState* ps = ent->playerState;
    COPY3(ps->legsAngles, ent->playerState->viewAngles);
    ps->legsAngles[0] = 0;
    ps->legsAngles[2] = 0;
    if (ent->inWater > 2) {
        PlayPlayerSwim45LegsAnim(ent);
        return;
    }
    float* v = ent->velocity;
    float x = v[0], y = v[1];
    float speed = sqrt(x*x + y*y);
    if (speed <= 5.0) {
        SetPlayerIdleLegsAnimation(ent);
        return;
    }
    int dir = ps->moveDirection;
    if (!dir)
        PlayPlayerRunningLegsAnim(ent);
    else if (dir == 4)
        PlayPlayerWalkBackLegsAnim(ent);
    else if (dir >= 1 && dir <= 3)
        ApplyPlayerHipStrafeYawPositive30(ent);
    else if (dir >= 5 && dir <= 7)
        ApplyPlayerHipStrafeYawNegative30(ent);
    else
        SetPlayerIdleLegsAnimation(ent);
}

void SetPlayerIdleLegsAnimation(CEntity* ent) {
    ResetPlayerHipBoneTransforms(ent);
    int slot = PLAY(Staying_Legs_Transition);
    if (slot)
        ent->actions[slot - 1].frameTime *= 0.5;
}

void PlayPlayerStandingLegsAnim(CEntity* ent) {
    if (!(ent->modelActionFlags & 0x1000)) {
        int slot = PLAY(Staying_Legs_Loop);
        if (slot) {
            ent->actions[slot - 1].frameTime *= 2;
            UpdatePlayerUpperBodyWeaponAnim(ent, 0);
        }
    }
}

void PlayPlayerJumpingLegsAnim(CEntity* ent) {
    int slot = PLAY(Jumping_Legs_Transition);
    if (slot)
        ent->actions[slot - 1].frameTime *= 0.5;
}

void OnServerJumpingLegsStartComplete(CEntity* ent) {
    if (ent->playerState && !ent->playerState->pendingWeapon)
        CLEAR(-1);
    int slot = PLAY(Jumping_Legs_Main);
    if (slot) {
        ent->actions[slot - 1].frameTime *= 0.8;
        UpdatePlayerUpperBodyWeaponAnim(ent, 0);
    }
}

void PlayPlayerSwim45LegsAnim(CEntity* ent) {
    PLAY(Swimming_Legs);
}

void PlayPlayerStandingWeaponAnim(CEntity* ent) {
    ResetPlayerWaistBoneTransform(ent);
    CLEAR(2);
    switch (GetEntityActiveWeaponIndex(ent)) {
        WEAPON_CASES(Staying, Loop, (void));
    }
}

void PlayPlayerRunningWeaponAnim(CEntity* ent) {
    if (!ent->actions[1].action) {
        PlayPlayerRunningWeaponAnimResetWaist(ent);
        return;
    }
    ent->actions[1].events = 0;
    ent->actions[1].frameTime = 0;
    int slot;
    switch (GetEntityActiveWeaponIndex(ent)) {
        WEAPON_CASES(Running, Transition, slot =);
    }
    if (slot)
        ent->actions[slot - 1].frameTime *= 0.5;
}

void PlayPlayerRunningWeaponAnimResetWaist(CEntity* ent) {
    CLEAR(2);
    ResetPlayerWaistBoneTransform(ent);
    int slot;
    switch (GetEntityActiveWeaponIndex(ent)) {
        WEAPON_CASES(Running, Loop, slot =);
    }
    if (slot)
        ent->actions[slot - 1].frameTime *= 0.75;
}

static inline void SetFiringWaist(CEntity* ent) {
    BONE("Waist", waist, w);
    ent->boneOverrides[w].bone = waist;
    COPY3(ent->boneOverrides[w].angles, g_afServer_waist_fire_rotation_angles);
}

void PlayThirdPersonWeaponFiringAnimation(CEntity* ent) {
    EVENT(0x48, 0);
    int slot;
    switch (GetEntityActiveWeaponIndex(ent)) {
        WEAPON_CASES(Firing, Transition, slot =);
    }
    if (slot) {
        ent->actions[slot - 1].frameTime *= 0.8;
        if (ent->actions[0].flags & 0x200)
            SetFiringWaist(ent);
    }
}

void HandleServerFiringFrameEvent(CEntity* ent) {
    CPlayerState* ps = ent->playerState;
    if (!ps || !(ps->weaponButtons & 1) || !ps->ammo[g_items[ps->stats[2]].ammoType])
        UpdatePlayerUpperBodyWeaponAnim(ent, ent->actions[0].flags & 0x200);
}

void PlayPlayerWeaponFireAnimation(CEntity* ent) {
    CLEAR(2);
    int slot;
    switch (GetEntityActiveWeaponIndex(ent)) {
        WEAPON_CASES(Firing, Loop, slot =);
    }
    if (slot)
        ent->actions[slot - 1].frameTime *= 0.8;
}

void UpdatePlayerUpperBodyWeaponAnim(CEntity* ent, int moving) {
    CPlayerState* ps = ent->playerState;
    if (!ps || ps->pendingWeapon) return;
    CLEAR(2);
    if ((ps->weaponButtons & 1) && ps->ammo[g_items[ps->stats[2]].ammoType]) {
        if (moving)
            SetFiringWaist(ent);
        else
            ResetPlayerWaistBoneTransform(ent);
        PlayPlayerWeaponFireAnimation(ent);
    } else if (moving)
        PlayPlayerRunningWeaponAnim(ent);
    else
        PlayPlayerStandingWeaponAnim(ent);
}

// The DLL expands the ring writes through MOD16, then calls the token helper.
static __forceinline char* DeathToken(char* name) {
    unsigned index = g_nLocalizationTokenCursor & 15;
    char* token = g_szLocalizationTokenRing[index];
    g_szLocalizationTokenRing[index][0] = '$';
    strcpy(g_szLocalizationTokenRing[index] + 1, name);
    strcat(g_szLocalizationTokenRing[index], "$");
    ++g_nLocalizationTokenCursor;
    return token;
}

void FormatAndBroadcastPlayerDeathMessage(CEntity* victim, CEntity*, CEntity* attacker) {
    char text[256];
    char* reason = DeathToken("MOD1");
    if (victim == attacker)
        g_nMeans_of_death = 19;
    switch (g_nMeans_of_death) {
    case 2: reason = DeathToken("NMODC1"); break;
    case 3: reason = DeathToken("NMODC2"); break;
    case 4: reason = DeathToken("NMODC3"); break;
    case 5: case 6: reason = DeathToken("NMODC4"); break;
    case 7: case 8: reason = DeathToken("NMODC5"); break;
    case 9: reason = DeathToken("NMODC6"); break;
    case 10: reason = DeathToken("NMODC7"); break;
    case 11: reason = DeathToken("NMODC8"); break;
    case 12: reason = DeathToken("NMODC9"); break;
    case 13: reason = DeathToken("MOD13"); break;
    case 14: reason = DeathToken("MOD14"); break;
    case 15: reason = DeathToken("MOD15"); break;
    case 16: reason = DeathToken("MOD16"); break;
    case 17: reason = g_localizer.Token("MOD17"); break;
    case 18: reason = g_localizer.Token("MOD18"); break;
    case 19: reason = g_localizer.Token("MOD19"); break;
    case 20: reason = g_localizer.Token("MOD20"); break;
    case 21: reason = g_localizer.Token("MOD21"); break;
    }
    if (attacker && attacker->playerState && attacker != victim)
        sprintf(text, "%s %s   %s %s   %s %s\n", g_localizer.Token("NMOD2"), victim->playerState->netName,
                g_localizer.Token("NMOD3"), attacker->playerState->netName, g_localizer.Token("NMOD4"), reason);
    else
        sprintf(text, "%s %s\n", victim->playerState->netName, reason);
    ServerBroadcastFormattedPrint(&g_server, 1, 5, text);
    g_nMeans_of_death = 0;
}

void SetEntityDeadFlagCompleted(CEntity* ent) {
    ent->deadFlag = 2;
}

void DropPlayerActiveWeaponOnDeath(CEntity* ent) {
    int weapon = ent->weapon;
    CItemDef* item = &g_items[weapon];
    if (item && weapon > 0 && weapon <= 16 && item->type == 1 && ent->playerState->ammo[item->ammoType]) {
        CEntity* drop = SpawnDroppedItemEntity(ent, item);
        drop->thinkFunctionId = 2;
        drop->nextThinkTime = g_flServer_game_time + 45;
    }
}

void SpawnPlayerGibVoiceEvent(CEntity* ent) {
    if (!_strnicmp((*g_modelTable)[ent->modelIndex] + 4, "players/lr300", 13))
        ServerSpawnTemporaryEventWithParameter(0x2f, ent->origin, 1);
    else
        ServerSpawnTemporaryEventWithParameter(0x2f, ent->origin, 0);
}

void CommitPlayerEntityRespawnState(CEntity* ent) {
    SpawnPlayerGibVoiceEvent(ent);
    g_snapshotWriter.PlayerStateToClientEntityState(ent->playerState, &ent->number, 1);
    ent->deadFlag = 2;
    ent->modelIndex = 0;
    ent->takeDamage = 0;
}

static inline void DetachChildren(CEntity* ent) {
    while (ent->children.next != &ent->children) {
        ShineIntrusiveLink* link = ent->children.next;
        link->Unlink();
        link->Reset();
    }
}

typedef void (*DieCallback)(void*, void*, void*, void*, void*);

void PlayerDie(CEntity* ent, CEntity* inflictor, CEntity* attacker) {
    DetachChildren(ent);
    ent->renderEffects &= ~0x4000;
    if (ent->deadFlag == 2) return;
    ent->loopSound = 0;
    ent->playerState->movementType = 3;
    ent->renderEffects |= 0x20000;
    ent->playerState->respawnTime = g_flServer_game_time + 2;
    if (g_serverServices.GameRulesGetCurrentType() >= 3 && attacker &&
        ent->teamNumber == attacker->teamNumber && ent != attacker)
        FormatAndApplyClientDamageReport(ent, attacker, -1);
    else
        FormatAndApplyClientDamageReport(ent, attacker, 1);
    DropPlayerActiveWeaponOnDeath(ent);
    if (ent->health <= ent->gibHealth) {
        SpawnPlayerGibVoiceEvent(ent);
        CPlayerState* ps = ent->playerState;
        g_snapshotWriter.PlayerStateToClientEntityState(ps, &ent->number, 1);
        ps->latchedWeaponButtons = 0;
        ps->weaponButtons = 0;
        CLEAR(-1);
        ent->modelIndex = 0;
        ent->solidType = 0;
        ent->deadFlag = 2;
        if (ent->entityType != 41) ent->movementType = 6;
        else ent->movementType = 18;
        DropCarriedCtfFlag(ent);
        IdealEventRecord* event = ent->QueueEvent(&g_Ideal_ai_event_heap, 6, 1, 0.15f, 1, 0, 0, 1500, 1000);
        if (event) {
            event->SetSource(attacker);
            event->param = g_nMeans_of_death;
        }
    } else {
        ent->deadFlag = 1;
        ent->takeDamage = 2;
        if (ent->entityType != 41) ent->movementType = 6;
        else ent->movementType = 18;
        ent->solidType = 2;
        ent->die = (DieCallback)CommitPlayerEntityRespawnState;
        CPlayerState* ps = ent->playerState;
        ps->stats[0] = (short)ent->health;
        CLEAR(-1);
        ResetPlayerHipBoneTransforms(ent);
        ResetPlayerTorsoAndWaistAim(ent);
        int death = rand() % 6;
        ps->deathType = death;
        ServerDispatchModelAnimationDescriptor(&g_aPlayer_death_anim_descriptors[death], ent,
                                               (CSmdModelAnimState*)&ent->model, ent->modelIndex);
        EVENT(0x43, death);
        IdealEventRecord* event = ent->QueueEvent(&g_Ideal_ai_event_heap, 6, 0, 0.15f, 1, 0, 0, 1500, 1000);
        if (event) {
            event->SetSource(attacker);
            event->param = g_nMeans_of_death;
        }
    }
    DropCarriedCtfFlag(ent);
    FormatAndBroadcastPlayerDeathMessage(ent, inflictor, attacker);
}

void InitializeBodyQuePool() {
    g_pBodyque_cursor = (CSBodyQueObject*)g_server.ServerAllocateIndexedObjectByType(42, 0, 0);
    g_pBodyque_cursor->nextBody = (CSBodyQueObject*)g_server.ServerAllocateIndexedObjectByType(42, 0, 0);
    g_pBodyque_cursor->nextBody->nextBody = (CSBodyQueObject*)g_server.ServerAllocateIndexedObjectByType(42, 0, 0);
    g_pBodyque_cursor->nextBody->nextBody->nextBody = (CSBodyQueObject*)g_server.ServerAllocateIndexedObjectByType(42, 0, 0);
    g_pBodyque_cursor->nextBody->nextBody->nextBody->nextBody = g_pBodyque_cursor;
}

void ResetPlayerAnimationAndModelState(CEntity* ent) {
    CLEAR(-1);
    ent->modelIndex = 0;
    ent->takeDamage = 0;
    ent->die = 0;
    ent->touch = 0;
    ent->solidType = 0;
    ent->deadFlag = 2;
    ent->movementType = 0;
    ent->health = 0;
    ent->owner = 0;
}

void CorpseTouch(CEntity* ent, CEntity* other, ShineCollisionPlane* plane, ShineCollisionSurface* surface) {
    if (surface->flags & 4)
        ResetPlayerAnimationAndModelState(ent);
    if (other->entityType == 6 && other->solidType == 4) {
        float speed = Speed(ent->velocity);
        if (speed && speed < 100)
            EVENT(0x2e, plane->directionIndex);
    }
}

static inline void ApproachCorpseAngles(float* current, const float* target, float frameTime) {
    for (int i = 0; i < 3; ++i) {
        float delta = target[i] - current[i];
        if (delta > 180) {
            delta -= 360;
            if (delta > 180) delta -= 360;
        } else if (delta < -180) {
            delta += 360;
            if (delta < -180) delta += 360;
        }
        if (delta > 0) {
            current[i] += frameTime * 1760;
            if (current[i] > 180) current[i] -= 360;
            if (current[i] > target[i]) current[i] = target[i];
        } else if (delta < 0) {
            current[i] -= frameTime * 1760;
            if (current[i] < -180) current[i] += 360;
            if (current[i] < target[i]) current[i] = target[i];
        }
    }
}

void CorpseThink(CEntity* ent) {
    ent->serverFlags &= ~0x20;
    if (ent->flags & 0x200) {
        float end[3];
        COPY3(end, ent->origin);
        end[2] -= 20;
        ServerTraceResult trace;
        trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(ent->origin, g_vectorOrigin,
                    g_vectorOrigin, end, ent, 0x2020103, 0);
        if (!trace.startSolid && trace.fraction != 1) {
            float normal[3], forward[3], right[3], up[3], angles[3];
            COPY3(normal, trace.plane.normal);
            AnglesToForwardRightUpVectors(ent->angles, forward, right, up);
            float scale = -(forward[0]*normal[0] + forward[1]*normal[1] + forward[2]*normal[2]);
            forward[0] += scale * normal[0];
            forward[1] += scale * normal[1];
            forward[2] += scale * normal[2];
            ComputeAxisAngleBetweenVectors(forward, normal, angles);
            ApproachCorpseAngles(ent->angles, angles, g_dEngine_frame_delta_sec);
        }
        if (!(ent->flags & 0x200000)) {
            ent->flags |= 0x200000;
            if (!trace.startSolid && trace.fraction != 1 && trace.hitObject &&
                ((CEntity*)trace.hitObject)->entityType == 6)
                EVENT(0x2e, trace.plane.directionIndex);
        }
    } else
        ent->flags &= ~0x200000;
    if (ent->damage <= g_flServer_game_time)
        ResetPlayerAnimationAndModelState(ent);
    else
        ent->nextThinkTime = g_flServer_game_time + 0.1;
}

// BodyQueDie reads the third argument at 1011759d for the AI event source.
void SpawnPlayerCorpseAndResetModel(CEntity* ent, CEntity*, CEntity* attacker) {
    SpawnPlayerGibVoiceEvent(ent);
    IdealEventRecord* event = ent->QueueEvent(&g_Ideal_ai_event_heap, 6, 1, 0.15f, 1, 0, 0, 600, 300);
    if (event) {
        event->SetSource(attacker);
        event->param = (int)ent->owner;
    }
    ResetPlayerAnimationAndModelState(ent);
}

void CopyPlayerToBodyQue(CEntity* ent) {
    CSBodyQueObject* body = g_pBodyque_cursor;
    body->className = "bodyque";
    ent->movementType = 6;
    body->health = ent->health + 60;
    int number = body->number;
    memcpy(&body->number, &ent->number, 0xb0);
    body->number = number;
    body->tempEventType = 0;
    ent->actions[0].completionCallback = 0;
    ent->actions[1].completionCallback = 0;
    ent->actions[2].completionCallback = 0;
    ent->actions[3].completionCallback = 0;
    memcpy(&body->model, &ent->model, sizeof(CSmdModelAnimState) + sizeof(ent->boneOverrides));
    int death = 0;
    if (ent->playerState) death = (char)ent->playerState->deathType;
    body->ServerObjectAddNetworkEvent(0x41, death);
    body->serverFlags |= 0x20;
    body->flags = ent->flags;
    body->deadFlag = ent->deadFlag;
    body->solidType = 2;
    body->takeDamage = 2;
    body->die = (DieCallback)SpawnPlayerCorpseAndResetModel;
    body->touch = CorpseTouch;
    body->think = CorpseThink;
    body->nextThinkTime = g_flServer_game_time + 0.1;
    ent->damage = g_flServer_game_time + 10.0;
    ent->modelIndex = 0;
    body->owner = ent;
    COPY3(body->absMin, ent->absMin);
    COPY3(body->absMax, ent->absMax);
    COPY3(body->origin, ent->origin);
    COPY3(body->angles, ent->angles);
    ent->angles[0] = 0;
    ent->angles[2] = 0;
    COPY3(body->velocity, ent->velocity);
    COPY3(body->angularVelocity, ent->angularVelocity);
    body->LinkToWorld();
    body->serverFlags &= ~1;
    body->damage = g_cvar_bodyque_time.numericValue + g_flServer_game_time;
    g_pBodyque_cursor = g_pBodyque_cursor->nextBody;
}

void InitializePlayerModelAndRespawnState(CEntity* ent) {
    if (!g_nLevel_freeze_players && g_cvar_new_game_test.integerValue == 0x1d9e2) return;
    CClient* client = ent->client;
    if (ent->modelIndex) {
        CopyPlayerToBodyQue(ent);
        CLEAR(-1);
    } else if (!ent->playerState->modelName[0] || !ent->ServerObjectSetModelByName(ent->playerState->modelName))
        ent->ServerObjectSetModelByName("players/soldier.smd");
    ResetPlayerStateOnRespawn(ent->playerState);
    for (int i = 0; i < 4; ++i) {
        ent->hitDamage[i] = 0;
        ent->hitTimer[i] = 0;
        ent->hitBleed[i] = 0;
    }
    float nextThink = ent->nextThinkTime;
    int frags = ent->playerState->frags;
    ent->nextThinkTime = nextThink;
    ent->playerState->frags = frags;
    ent->clipMask = 0x2010103;
    ent->damage = g_flServer_game_time + 2;
    if (client) {
        g_flServer_game_time = g_flServer_sim_time;
        if (g_pfnBot_spawn_callback && !g_pfnBot_spawn_callback(ent, 1)) {
            client->rateOrProtocol = 0;
            return;
        }
    } else {
        if (g_pfnBot_spawn_callback) g_pfnBot_spawn_callback(ent, 1);
        ent->nextThinkTime = g_flServer_game_time + 0.1;
    }
    memcpy(ent->modelGroupEffects, ent->playerState->modelGroupEffects, sizeof(ent->modelGroupEffects));
}

void DisconnectAndCleanupClientEntity(CEntity* ent) {
    DetachChildren(ent);
    ent->playerState->frags -= 1.0f;
    ent->playerState->movementType = 3;
    g_nMeans_of_death = 19;
    FormatAndBroadcastPlayerDeathMessage(ent, ent, ent);
    ent->deadFlag = 1;
    ent->takeDamage = 1;
    ent->movementType = 6;
    ent->solidType = 0;
    ent->health = 0;
    ent->playerState->stats[0] = 0;
    CLEAR(-1);
    ResetPlayerHipBoneTransforms(ent);
    ResetPlayerTorsoAndWaistAim(ent);
    // Disconnect advances the RNG but always selects death animation 1.
    rand();
    ServerDispatchModelAnimationDescriptor(&g_aPlayer_death_anim_descriptors[1], ent,
                                           (CSmdModelAnimState*)&ent->model, ent->modelIndex);
    EVENT(0x43, 1);
    DropCarriedCtfFlag(ent);
}

void DropCarriedCtfFlag(CEntity* ent) {
    CPlayerState* ps = ent->playerState;
    if (g_serverServices.GameRulesGetCurrentType() == 3 || g_serverServices.GameRulesGetCurrentType() == 6) {
        CItemDef* flag;
        if (ent->playerState->persistent[1] == 1) {
            flag = FindItemDefinitionByClassName("team_CTF_redflag");
            if (!flag) return;
        } else if (ent->playerState->persistent[1] == 2) {
            flag = FindItemDefinitionByClassName("team_CTF_blueflag");
            if (!flag) return;
        } else
            return;
        if (ps->powerups[flag->ammoType])
            SpawnDroppedGameModeFlag(ent, flag);
    }
}

int RespawnClientEntity(CEntity* ent, int clientData) {
    CPlayerState* ps = ent->playerState;
    ResetPlayerStateOnRespawn(ps);
    float fov = g_cvar_fov.numericValue;
    ps->weaponStateTime = fov;
    ps->autoHealActive = 0;
    SyncEntityHealthFromPlayerStats(ent);
    int type = ent->entityType;
    ent->takeDamage = 2;
    ent->gibHealth = -50;
    if (type == 41) {
        ent->className = g_szBot_classname;
        ent->movementType = 17;
    } else {
        ent->className = "player";
        ent->movementType = 3;
    }
    if (!g_pServer_game_rules->settings->tactical) {
        ent->flags = 8;
        ent->clipMask = 0x2010103;
        ent->solidType = 2;
    } else if (g_pServer_game_rules->settings->tactical == 1) {
        ent->solidType = 3;
        ent->clipMask = 0x2010103;
        ent->flags |= 0x4000;
    }
    memset(&ent->model, 0, sizeof(CSmdModelAnimState) + sizeof(ent->boneOverrides));
    if (!ps->modelName[0] || !ent->ServerObjectSetModelByName(ps->modelName))
        ent->ServerObjectSetModelByName("players/soldier.smd");
    if (ent->entityType == 41) {
        int effects;
        switch (ent->playerState->persistent[1]) {
        case 1: effects = 3; break;
        case 2: effects = 6; break;
        default: effects = 0; break;
        }
        ent->boneEffectCount = effects;
    } else
        ent->boneEffectCount = ent->playerState->persistent[2] * 3;
    ps->viewHeight = 55;
    ent->mass = 100;
    ent->health = ps->stats[0] = ps->stats[5];
    ++ent->spawnCount;
    ++ps->persistent[5];
    ent->deadFlag = 0;
    ent->inWater = 0;
    ent->waterContents = 0;
    ent->mins[0] = -16;
    ent->mins[1] = -16;
    ent->mins[2] = 0;
    ent->maxs[0] = 16;
    ent->maxs[1] = 16;
    ent->maxs[2] = 64;
    ent->velocity[0] = ent->velocity[1] = ent->velocity[2] = 0;
    CEntity* spot;
    if (g_serverServices.GameRulesGetCurrentType() == 3)
        spot = CtfSelectTeamSpawnPoint(ent);
    else if (g_serverServices.GameRulesGetCurrentType() == 5)
        spot = CtfSelectTeamSpawnPoint(ent);
    else if (g_serverServices.GameRulesGetCurrentType() == 6)
        spot = CtfSelectTeamSpawnPoint(ent);
    else
        spot = SelectFallbackPlayerSpawnPoint(1);
    if (!spot) return 0;
    ent->SetOriginAndResetTrajectory(spot->origin);
    ent->origin[2] += 1;
    COPY3(ps->origin, ent->origin);
    COPY3(ps->savedOrigin, ent->origin);
    SetPlayerViewAngles(ent, spot->angles);
    ps->movementTime = 0.1f;
    ps->movementFlags |= 0x240;
    ps->respawnTime = g_flServer_game_time;
    ps->inactivityTime = g_cvar_sv_Inactivity.numericValue + g_flServer_game_time;
    ps->latchedWeaponButtons = 0;
    ent->tempEventType = 2;
    ent->renderEffects ^= 0x40000;
    ps->airFinishedTime = g_flServer_game_time + 12;
    ent->die = (DieCallback)PlayerDie;
    ent->think = PlayerThink;
    ent->pain = 0;
    ent->takeDamage = 2;
    OnPlayerRespawn(ent);
    ent->UnlinkFromWorld();
    KillEntitiesInTeleporterBox(ent);
    PlayPlayerStandingLegsAnim(ent);
    if (!clientData) {
        ps->commandTime = g_flServer_game_time - 0.1;
        ps->command.serverTime = g_flServer_game_time;
        g_clientMovementProcessor.ServerProcessClientMoveCommand(ent, &ps->command);
    }
    g_snapshotWriter.PlayerStateToClientEntityState(ps, &ent->number, 1);
    COPY3(ent->origin, ps->origin);
    ent->LinkToWorld();
    UpdatePlayerTimersAndPowerups(ent);
    g_snapshotWriter.PlayerStateToClientEntityState(ps, &ent->number, 1);
    if (ent->client && g_flIntermission_time)
        RespawnPlayerAtIntermissionCamera(ent->client);
    return 1;
}

void UpdatePlayerDamageFeedback(CEntity* ent) {
    CPlayerState* ps = ent->playerState;
    if (ps->movementType == 3) return;
    float count = ps->damageBlood + ps->damageArmor;
    if (!count) return;
    if (count > 255) count = 255;
    if (ps->damageFromWorld) {
        ps->damageYaw = ps->damagePitch = 255;
        ps->damageFromWorld = 0;
    } else {
        float angles[3];
        VectorToEulerAngles(ps->damageFrom, angles);
        // Keep the pitch write ahead of the second angle load.
        volatile CPlayerState* feedback = ps;
        feedback->damagePitch = (int)(UnpackAngle16BitToDegrees(angles[0]) * (256.0 / 360));
        feedback->damageYaw = (int)(UnpackAngle16BitToDegrees(angles[1]) * (256.0 / 360));
    }
    if (g_flServer_game_time > ent->playerState->painDebounceTime && !(ent->flags & 0x40)) {
        ent->playerState->painDebounceTime = g_flServer_game_time + 0.7;
        EVENT(0x40, (int)ent->health);
        ++ps->damageEvent;
    }
    ps->damageCount = (int)count;
    ps->damageBlood = 0;
    ps->damageArmor = 0;
    ps->damageKnockback = 0;
}

void UpdatePlayerWaterAndHazardDamage(CEntity* ent) {
    if (ent->movementType == 8) {
        ent->playerState->airFinishedTime = g_flServer_game_time + 20;
        return;
    }
    int level = ent->inWater;
    if (level == 3) {
        if (ent->playerState->airFinishedTime < g_flServer_game_time) {
            ent->playerState->airFinishedTime += 1;
            if (ent->health > 0) {
                ent->touchDebounceTime += 2;
                if (ent->touchDebounceTime > 15) ent->touchDebounceTime = 15;
                if (ent->health <= ent->touchDebounceTime)
                    EVENT(0x56, 0);
                else
                    EVENT(0x56, 1);
                ent->playerState->painDebounceTime = g_flServer_game_time + 0.2;
                g_nMeans_of_death = 13;
                ApplyEntityDamageAndKnockback(ent, 0, 0, g_vectorOrigin, 0, g_vectorOrigin,
                                              ent->touchDebounceTime, 0, 2, 0, 0, -2);
            }
        }
    } else {
        ent->playerState->airFinishedTime = g_flServer_game_time + 20;
        ent->touchDebounceTime = 2;
        if (!level) return;
    }
    if ((ent->waterContents & 0x18) && ent->health > 0) {
        if (ent->playerState && ent->playerState->painDebounceTime > g_flServer_game_time) return;
        if (ent->waterContents & 8) {
            g_nMeans_of_death = 15;
            ApplyEntityDamageAndKnockback(ent, 0, 0, 0, 0, 0, level * 30, 0, 0, 0, 0, -2);
        }
        if (ent->waterContents & 16) {
            g_nMeans_of_death = 14;
            ApplyEntityDamageAndKnockback(ent, 0, 0, 0, 0, 0, level * 10, 0, 0, 0, 0, -2);
        }
    }
}
}
