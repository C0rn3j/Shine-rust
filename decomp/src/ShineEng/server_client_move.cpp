#include "startup.h"
#include "server_movement.h"
#include "player_move.h"
#include "network_schedule.h"
#include "item_defs.h"

struct AppStringPool {
    void InitializeGlobalBuffer();
};

struct PhysicsMover : CSMovedObject {
    void ServerPhysicsIntegrateVelocityAndDamping(float);
    void ComputeRotatedEntityVectorsAndAngles(void*, Vector3*, Vector3*, float*, float*, float);
    void ComputeRotatedBasisAndWrapAngles(void*, float*, float*, float*, float*, float, int);
    void ServerObjectBakeRotationIntoBaseAngles();
    void ServerObjectUpdateAnglesFromAxisRotation();
};

struct IdealRuleSettings {
    char field00[0x50];
    int tactical;
};
struct IdealServerRules {
    int gameType;
    char field04[0x48 - 4];
    IdealRuleSettings* settings;
};
extern IdealServerRules* g_pServer_game_rules;

static inline int IsTactical(const IdealServerRules* rules) {
    return rules->settings->tactical;
}

struct PlayerSnapshotWriter {
    void PlayerStateToClientEntityState(CPlayerState*, void*, int);
};

struct EntityDeltaState;
struct PlayerDeltaState;
struct NetworkDelta : CNet {
    void NetworkMessageParseDeltaObject(ShineSizeBuffer*, EntityDeltaState*, EntityDeltaState*, int);
    void NetworkMessageWriteDeltaObject(ShineSizeBuffer*, EntityDeltaState*, EntityDeltaState*, int);
    void NetworkWritePlayerStateDelta(ShineSizeBuffer*, PlayerDeltaState*, PlayerDeltaState*);
    void NetworkReadPlayerStateDelta(ShineSizeBuffer*, PlayerDeltaState*, PlayerDeltaState*);
    void NetworkWriteCompactRecordDelta(ShineSizeBuffer*, CUserCmd*, CUserCmd*);
    void NetworkReadCompactRecordDelta(ShineSizeBuffer*, CUserCmd*, CUserCmd*);
};

extern CNet g_networkMessages;
extern CServer g_server;
extern float g_vectorOrigin[3];
float WrapAngle360(float);

extern "C" {
extern ShineSizeBuffer g_entityStrings;
extern ShineEngineHost* g_pEngineHost;
extern CEntity **g_ppServer_entities, *g_pServerCurrentClientEntity, *g_activeMonsterThinkTarget;
extern int g_nNum_server_entities, g_nItem_def_count, g_nLevel_freeze_players, g_nMeans_of_death;
extern double g_dEngine_frame_delta_sec;
extern float g_flServer_game_time, g_flServer_sim_time, g_flIntermission_time;
extern NetworkCvar g_cvar_sv_gravity, g_cvar_sv_Speed, g_cvar_sv_Inactivity, g_cvar_g_forceRespawn;
extern CWorldEventHeap g_Ideal_ai_event_heap;
extern PlayerSnapshotWriter g_snapshotWriter;
extern void (__cdecl* g_pfnClient_init_callback)(CEntity*);
extern int (__cdecl* g_pfnBot_spawn_callback)(CEntity*, int);
extern void (__cdecl* g_pfnClient_disconnect_callback)(CEntity*);
extern void (__cdecl* g_pfnClient_end_server_frame)(CEntity*);
extern void (__cdecl* g_pfnClientDisconnect)(CEntity*);
void __cdecl SPI_jnmInit();
int __cdecl RespawnClientEntity(CEntity*, int);
void __cdecl DisconnectAndCleanupClientEntity(CEntity*);
void __cdecl UpdatePlayerTimersAndPowerups(CEntity*);
void __cdecl DropAndHolsterPlayerWeapon(CEntity*);
void __cdecl SizeBufferInitialize(ShineSizeBuffer*, int);
void __cdecl SizeBufferClear(ShineSizeBuffer*);
void __cdecl ServerQueueClientFormattedPrint(CClient*, int, int, const char*, ...);
float __cdecl CalculateFallDamageFromSpeed(float, int);
float __cdecl ApplyEntityDamageAndKnockback(CEntity*, CEntity*, CEntity*, float*, float*, float*,
                                           float, int, int, int, char, int);
void __cdecl PlayPlayerJumpingLegsAnim(CEntity*);
ServerTraceResult __cdecl TracePlayerMoveBox(float*, float*, float*, float*, int, unsigned, int);
void __cdecl TriggerEntityAreaTouches(CEntity*);
void __cdecl InitializePlayerModelAndRespawnState(CEntity*);
void __cdecl DispatchPlayerWeaponAction(CEntity*);
void __cdecl UpdatePlayerLegsAnimation(CEntity*);
void __cdecl UpdatePlayerTorsoAndWaistAim(CEntity*);
void __cdecl UpdateServerModelAnimationFrame(CEntity*, void*, int);
char* __cdecl InfoStringValueForKey(char*, char*);
void __cdecl PathCopyWithoutExtensionUnbounded(const char*, char*);
void __cdecl PathAppendDefaultExtensionUnbounded(char*, const char*);
void* __cdecl memset(void*, int, unsigned);
char* __cdecl strcpy(char*, const char*);
__declspec(dllimport) int __cdecl atoi(const char*);
}

void AppStringPool::InitializeGlobalBuffer() {
    SizeBufferInitialize(&g_entityStrings, 100000);
    g_entityStrings.allow_overflow = 0;
    SizeBufferClear(&g_entityStrings);
}

void IdealStringPool::ServerInitializeGameImportsAndItemCount() {
    g_activeMonsterThinkTarget = 0;
    g_pfnClient_init_callback = (void (__cdecl*)(CEntity*))SPI_jnmInit;
    g_pfnBot_spawn_callback = RespawnClientEntity;
    g_pfnClient_disconnect_callback = DisconnectAndCleanupClientEntity;
    g_pfnClient_end_server_frame = UpdatePlayerTimersAndPowerups;
    g_pfnClientDisconnect = DropAndHolsterPlayerWeapon;
    SizeBufferClear(&g_entityStrings);
    int count = 0;
    while (g_items[count].className)
        ++count;
    g_nItem_def_count = count;
}

void IdealStringPool::ServerCallActiveObjectVirtual74() {
    for (int i = 0; i < g_nNum_server_entities; ++i) {
        CEntity* ent = g_ppServer_entities[i];
        if (ent && !ent->removedOrInvalid)
            ent->ResolveTarget();
    }
}

void ServerMovement::EntityRunRotatingMovement(CSMovedObject* ent) {
    if (!EntityRunScheduledThinkIfDue(ent))
        return;
    PhysicsMover* mover = (PhysicsMover*)ent;
    mover->ServerObjectUpdateAnglesFromAxisRotation();
    ent->rotationAngle += ent->rotationSpeed * g_dEngine_frame_delta_sec;
    ent->rotationAngle = WrapAngle360(ent->rotationAngle);
    mover->ServerObjectUpdateAnglesFromAxisRotation();
    g_sServerCollisionWorld.ServerWorldLinkObject(ent);
}

void ServerMovement::EntityApplyScaledGravityToPhysicsVelocity(CSMovedObject* ent, float scale) {
    ent->force[2] -= g_cvar_sv_gravity.numericValue * ent->mass * scale;
}

void ClientMovementProcessor::ServerUpdateClientButtonState(CEntity* ent, CUserCmd* cmd) {
    CPlayerState* ps = ent->playerState;
    if (!ps)
        return;
    ps->renderFlags &= ~(0x8000 | 4);
    ps->oldWeaponButtons = ps->weaponButtons;
    ps->weaponButtons = (short)cmd->buttons;
    if ((ps->oldWeaponButtons ^ ps->weaponButtons) & ps->weaponButtons & 1)
        ps->intermissionReady ^= 1;
}

void ClientMovementProcessor::ServerProcessRecentPlayerEvents(CEntity* ent, int first) {
    CPlayerState* ps = ent->playerState;
    if (!ps)
        return;
    if (first < ps->eventSequence - 2)
        first = ps->eventSequence - 2;
    for (int i = first; i < ps->eventSequence; ++i) {
        int index = i & 1;
        switch (ps->events[index]) {
        case 52:
        case 53:
            if (ent->tempEventType == 2) {
                float speed = ps->eventParams[index] * 10.0;
                float range = speed + 250;
                ent->QueueEvent(&g_Ideal_ai_event_heap, 24, 4, 0.18f, 1, 0, 0, range, range * 0.5);
                float damage = CalculateFallDamageFromSpeed(speed, IsTactical(g_pServer_game_rules));
                if (damage > 1) {
                    float dir[3];
                    dir[0] = 0;
                    dir[1] = 0;
                    dir[2] = 1;
                    if (ent->playerState)
                        ent->playerState->painDebounceTime = g_flServer_game_time + 0.2;
                    g_nMeans_of_death = 18;
                    if (ent->entityType == 41)
                        damage *= 0.5;
                    ApplyEntityDamageAndKnockback(ent, 0, 0, dir, ent->origin, g_vectorOrigin,
                                                  damage, 1, 2, 2, 0, -2);
                }
            }
            break;
        case 68:
            PlayPlayerJumpingLegsAnim(ent);
            break;
        }
    }
}

void ClientMovementProcessor::ServerDispatchUniqueMovementTouches(CEntity* ent, CPlayerMove* pm) {
    if (!ent->playerState)
        return;
    ShineCollisionPlane plane;
    ShineCollisionSurface surface;
    memset(&plane, 0, sizeof(plane));
    memset(&surface, 0, sizeof(surface));
    for (int i = 0; i < pm->touchCount; ++i) {
        for (int j = 0; j < i; ++j)
            if (pm->touchedEntities[j] == pm->touchedEntities[i])
                break;
        if (j != i)
            continue;
        CEntity* other = g_ppServer_entities[pm->touchedEntities[i]];
        if (!ent->client && ent->touch)
            ent->OnTouch(other, &plane, &surface);
        other->OnTouch(ent, &plane, &surface);
    }
}

static inline float Value(const NetworkCvar& var) { return var.numericValue; }

int ClientMovementProcessor::ServerCheckClientInactivity(CEntity* ent, CUserCmd* cmd) {
    CPlayerState* ps = ent->playerState;
    if (!Value(g_cvar_sv_Inactivity)) {
        ps->inactivityTime = g_flServer_game_time + 60;
        ps->inactivityWarning = 0;
    } else if (cmd->forward || cmd->right || cmd->up || (cmd->buttons & 1)) {
        ps->inactivityTime = g_flServer_game_time + Value(g_cvar_sv_Inactivity);
        ps->inactivityWarning = 0;
    } else {
        if (g_flServer_game_time > ps->inactivityTime) {
            g_server.ServerDropCurrentClient(0, "Dropped due to inactivity");
            return 0;
        }
        if (g_flServer_game_time > ps->inactivityTime - 10 && !ps->inactivityWarning) {
            ps->inactivityWarning = 1;
            ServerQueueClientFormattedPrint(ent->client, 0, 5, "Ten seconds until inactivity drop!\n");
        }
    }
    return 1;
}

extern "C" unsigned __cdecl QueryServerMovePointContents(float* pos) {
    return g_sServerCollisionWorld.ServerWorldPointContents(pos);
}

static inline void Copy3(float* out, const float* in) {
    out[0] = in[0];
    out[1] = in[1];
    out[2] = in[2];
}

void ClientMovementProcessor::ServerProcessClientMoveCommand(CEntity* ent, CUserCmd* cmd) {
    CPlayerState* ps = ent->playerState;
    if (!ps)
        return;
    Copy3(ps->velocity, ent->velocity);
    Copy3(ps->origin, ent->origin);
    if (cmd->serverTime > g_flServer_sim_time + 0.2f)
        cmd->serverTime = g_flServer_sim_time + 0.2f;
    if (cmd->serverTime < g_flServer_sim_time - 1)
        cmd->serverTime = g_flServer_sim_time - 1;
    if (cmd->serverTime - ps->commandTime < 0.001)
        return;
    if (g_flIntermission_time) {
        ps->commandTime = cmd->serverTime;
        ServerUpdateClientButtonState(ent, cmd);
        return;
    }
    if (!ServerCheckClientInactivity(ent, cmd))
        return;
    if (g_flServer_sim_time > ps->groundFlagExpireTime)
        ps->renderFlags &= ~0x700;
    if (ent->movementType == 8)
        ps->movementType = 1;
    else if (ps->stats[0] <= 0)
        ps->movementType = 3;
    else if (g_nLevel_freeze_players)
        ps->movementType = 2;
    else
        ps->movementType = 0;
    ps->gravity = Value(g_cvar_sv_gravity);
    ps->speed = Value(g_cvar_sv_Speed);
    if (ps->powerups[1])
        ps->speed *= 1.3;
    int firstEvent = ps->eventSequence;
    CPlayerMove pm;
    pm.ps = ps;
    pm.traceMask = 0x2010103;
    pm.trace = TracePlayerMoveBox;
    pm.pointContents = QueryServerMovePointContents;
    pm.cmd = *cmd;
    pm.noFootsteps = 1;
    pm.debugLevel = 0;
    pm.isClient = 0;
    g_playerMoveLocals.StepPlayerMovementSimulation(&pm);
    if (ps->eventSequence != firstEvent)
        ent->eventTime = g_flServer_sim_time;
    g_snapshotWriter.PlayerStateToClientEntityState(ps, &ent->number, 1);
    if (!(ps->renderFlags & 0x8000))
        ps->field440 = 0;
    Copy3(ent->origin, ps->origin);
    Copy3(ent->velocity, ps->velocity);
    ent->angles[1] = (int)ps->viewAngles[1];
    ent->angles[0] = (int)ps->viewAngles[0];
    ent->angles[2] = 0;
    // Keep these assignments together for VC6's scheduling after the angle conversions.
    ent->mins[0] = pm.mins[0];
    ent->mins[1] = pm.mins[1];
    ent->mins[2] = pm.mins[2];
    ent->maxs[0] = pm.maxs[0];
    ent->maxs[1] = pm.maxs[1];
    ent->maxs[2] = pm.maxs[2];
    ent->inWater = pm.waterLevel;
    ent->waterContents = pm.waterType;
    ServerProcessRecentPlayerEvents(ent, firstEvent);
    if (pm.ps->groundObject != 1023) {
        ent->flags |= 0x200;
        ent->groundEntity = g_ppServer_entities[pm.ps->groundObject];
    } else {
        ent->flags &= ~0x200;
        ent->groundEntity = 0;
    }
    if (pm.ps->onLadder)
        ent->flags |= 0x100000;
    else
        ent->flags &= ~0x100000;
    ent->LinkToWorld();
    if (!ps->movementType) {
        if (ent->movementType != 8)
            TriggerEntityAreaTouches(ent);
        ServerDispatchUniqueMovementTouches(ent, &pm);
    }
    ps->oldWeaponButtons = ps->weaponButtons;
    ps->weaponButtons = (short)cmd->buttons;
    ps->latchedWeaponButtons |= ~ps->oldWeaponButtons & ps->weaponButtons;
    if (ps->stats[0] <= 0) {
        if (g_flServer_sim_time > ps->respawnTime) {
            if (Value(g_cvar_g_forceRespawn) > 0 &&
                g_flServer_sim_time - ps->respawnTime > Value(g_cvar_g_forceRespawn)) {
                InitializePlayerModelAndRespawnState(ent);
                return;
            }
            if (cmd->buttons & 1) {
                InitializePlayerModelAndRespawnState(ent);
                cmd->buttons = 0;
                ps->weaponButtons = 0;
                ps->latchedWeaponButtons = 0;
                ps->oldWeaponButtons = 0;
            }
        }
        return;
    }
    DispatchPlayerWeaponAction(ent);
    if (ent->playerState && ent->playerState->muzzleEvent) {
        EmitPlayerFootstepOrActionEvent(ent->playerState->muzzleEvent);
        ent->playerState->muzzleEvent = 0;
    }
    UpdatePlayerLegsAnimation(ent);
    UpdatePlayerTorsoAndWaistAim(ent);
    UpdateServerModelAnimationFrame(ent, &ent->model, ent->modelIndex);
}

void ClientMovementProcessor::ServerReadDeltaMoveCommands(CClient* client, int delta) {
    ShineSizeBuffer* msg = &client->connection->channel.incoming;
    if (delta)
        client->deltaSequence = client->lastServerMessage;
    else
        client->deltaSequence = -1;
    int cmdCount = g_networkMessages.NetworkMessageReadUnsignedByte(msg);
    if (cmdCount < 1)
        g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "cmdCount >= 1", "F:\\prejects\\shine2\\ShineDll\\Engine\\Server\\SerPlayer.cpp", 471);
    if (cmdCount >= 64)
        g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "cmdCount < MAX_SNAPUCMDS", "F:\\prejects\\shine2\\ShineDll\\Engine\\Server\\SerPlayer.cpp", 472);
    // The first delta is relative to a zero command; each subsequent one uses its predecessor.
    CUserCmd baseline, commands[63];
    memset(&baseline, 0, sizeof(baseline));
    CUserCmd* from = &baseline;
    CUserCmd* cmd = commands;
    for (int i = 0; i < cmdCount; ++i) {
        ((NetworkDelta&)g_networkMessages).NetworkReadCompactRecordDelta(msg, from, cmd);
        from = cmd++;
    }
    client->frames[client->lastServerMessage & 31].ackTime = g_flServer_sim_time;
    if (!client->active) {
        client->deltaSequence = -1;
        return;
    }
    CUserCmd* last = &commands[cmdCount - 1];
    cmd = commands;
    for (i = 0; i < cmdCount; ++i, ++cmd) {
        if (cmd->serverTime > last->serverTime)
            continue;
        g_pServerCurrentClientEntity->playerState->command = *cmd;
        ServerProcessClientMoveCommand(g_pServerCurrentClientEntity, cmd);
    }
}

void ClientMovementProcessor::ServerApplyClientUserInfo(CClient* client, char* info) {
    char* value = InfoStringValueForKey(info, "cg_nopredictItems");
    if (*value) {
        if (atoi(value))
            client->predictItems = 0;
        else
            client->predictItems = 1;
    }
    value = InfoStringValueForKey(info, "cl_model");
    if (*value) {
        char path[1024];
        PathCopyWithoutExtensionUnbounded(value, path);
        PathAppendDefaultExtensionUnbounded(path, ".smd");
        strcpy(client->playerState->modelName, path);
        if (!g_ppServer_entities[client->playerState->clientEntityIndex]->ServerObjectSetModelByName(
                client->playerState->modelName)) {
            g_ppServer_entities[client->playerState->clientEntityIndex]->ServerObjectSetModelByName(
                "players/soldier.smd");
            ServerQueueClientFormattedPrint(client, 0, 5, "Can't set model '%s' (use default) \n", value);
        }
    }
    value = InfoStringValueForKey(info, "cl_menu");
    if (*value) {
        if (atoi(value))
            client->playerState->renderFlags |= 2;
        else
            client->playerState->renderFlags &= ~2;
    }
    value = InfoStringValueForKey(info, "rate");
    if (*value) {
        if (client->connection->channel.loopback == 1)
            client->maxMessageSize = 99999;
        else {
            client->maxMessageSize = atoi(value);
            if (client->maxMessageSize < 1000)
                client->maxMessageSize = 1000;
            if (client->maxMessageSize > 90000)
                client->maxMessageSize = 90000;
        }
    }
    value = InfoStringValueForKey(info, "snaps");
    if (*value) {
        int snaps = atoi(value);
        if (snaps < 1)
            snaps = 1;
        else if (snaps > 30)
            snaps = 30;
        client->snapshotMsec = 1000 / snaps;
    }
    value = InfoStringValueForKey(info, "net_crypt");
    if (*value) {
        client->connection->channel.obfuscationConfigured = 1;
        client->connection->channel.peerSetting = atoi(value);
    }
    value = InfoStringValueForKey(info, "cl_console");
    if (*value) {
        if (atoi(value))
            client->playerState->renderFlags |= 1;
        else
            client->playerState->renderFlags &= ~1;
    }
    value = InfoStringValueForKey(info, "cl_autoswitch");
    if (*value) {
        if (atoi(value))
            client->playerState->autoSwitch = 1;
        else
            client->playerState->autoSwitch = 0;
    }
}
