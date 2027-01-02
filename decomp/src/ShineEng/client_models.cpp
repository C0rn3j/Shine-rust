#include "client_models.h"
#include "player_stats.h"
#include "item_kinds.h"
#include "startup.h"

extern ClientRuntime g_clientRuntime;

#pragma intrinsic(sqrt, sin, memset, memcpy)

static inline void CopyVector(const float* in, float* out) {
    out[0] = in[0];
    out[1] = in[1];
    out[2] = in[2];
}
static inline void Subtract(const float* a, const float* b, float* out) {
    out[0] = a[0] - b[0];
    out[1] = a[1] - b[1];
    out[2] = a[2] - b[2];
}
static inline void Advance(const float* base, float distance, const float* dir, float* out) {
    out[0] = base[0] + dir[0] * distance;
    out[1] = base[1] + dir[1] * distance;
    out[2] = base[2] + dir[2] * distance;
}
static inline float Dot(const float* a, const float* b) {
    return a[0]*b[0] + a[1]*b[1] + a[2]*b[2];
}
static inline float UnitRandom() { return (float)((rand() & 32767) * (1.0f / 32767)); }
static inline float SignedRandom() { return (float)(2.0 * (UnitRandom() - 0.5)); }
static inline float Value(const NetworkCvar& var) { return var.numericValue; }
static inline float NormalizeVector(float* v) {
    float length = (float)sqrt(v[0]*v[0] + v[1]*v[1] + v[2]*v[2]);
    if (length == 0) return 0;
    float inverse = 1.0f / length;
    v[0] = v[0] * inverse;
    v[1] = v[1] * inverse;
    v[2] = v[2] * inverse;
    return length;
}

void ClientStartObjectDeathAnimation(CCObject* obj, int deathType) {
    ClearModelAnimationSlotsByMask(&obj->anim, -1, obj->modelIndex);
    ClientDispatchModelAnimationDescriptor(&g_aClient_corpse_death_anim_descriptors[deathType],
                                          obj, &obj->anim, obj->modelIndex);
    obj->animFlags = 0x800;
}

void __fastcall ClientUpdatePlayerModelAnimation(CCObject* obj) {
    int local = obj->objectId == g_nClient_player_entity_num;
    if (local) {
        obj->weapon = (unsigned char)g_sClient_predicted_ps.stats[Stat::Weapon];
        g_clientEffects.ClientUpdateLocalPlayerWeaponModel((EffectObject*)obj);
    }
    if (!obj->modelIndex || (obj->animFlags & 0x800)) {
        obj->angles[2] = 0;
        obj->angles[0] = 0;
        UpdateClientModelAnimationFrame(obj, &obj->anim, obj->modelIndex);
        if (local && !g_nClient_third_person)
            CopyVector(g_afClient_death_camera_angles, g_effectFrame.angles);
        return;
    }
    if (obj->animFlags & 0x200)
        return;
    UpdateClientModelAnimationFrame(obj, &obj->anim, obj->modelIndex);
    if (obj->animFlags & 0x100)
        return;
    if (obj->animFlags & 8) {
        obj->animFlags &= ~8;
        ClientStartJumpingLegAnimation(obj);
    }
    obj->animFlags |= 0x10;
    ClientSelectLocomotionAnimation(obj);
    if (obj->animFlags & ((g_nClient_frame_count & 1) ? 0x1000 : 0x2000))
        obj->renderFlags |= 0x4000;
    obj->animFlags &= ~0x3000;
    if (!obj->anim.slots[1].action)
        ClientSelectWeaponAnimationForMovement(obj, obj->anim.slots[0].flags & 0x200, 1);
    ClientUpdateWaistAndTorsoAim(obj);
}

void ClientModels::ClientPlayThresholdedPainSound(CCObject* obj, int health) {
    float elapsed = time - obj->painTime;
    // The DLL compares the raw word at +0x10 with the bit pattern for 511.0f.
    if (elapsed < 0.5 && *(int*)&obj->origin2[3] != 0x43ff8000)
        return;
    if (elapsed < 0.3 && *(int*)&obj->origin2[3] == 0x43ff8000)
        return;
    int sound;
    if (health < 25) sound = 55;
    else if (health < 50) sound = 56;
    else if (health < 75) sound = 57;
    else sound = 58;
    obj->ClientPlayPlayerModelSound(-1, sound, 0);
    obj->painTime = time;
    obj->painToggle ^= 1;
}

void ClientEffects::ClientSpawnVectorSpriteEffect(float* origin, float* normal, int media) {
    if (!g_cvar_cg_Blood.integerValue)
        return;
    float color[4];
    color[0] = 0.988235f;
    color[1] = 0.988235f;
    color[2] = 0.988235f;
    color[3] = 1;
    EffectSprite* s = ClientCreateSpriteEffect(origin, media, 0x2012, 1.5f, -1, 4, color);
    s->kind = 2;
    CopyVector(normal, s->base);
}

void ClientModels::ClientComputeDirectionalViewResponse(int yaw, int pitch, int damage) {
    Vector3 angles, dir;
    damageClientTime = time;
    int health = player.stats[Stat::Health];
    float scale;
    if (health < 40) scale = 1;
    else scale = 40.0 / health;
    float kick = (float)damage * scale;
    if (kick < 5) kick = 5;
    else if (kick > 10) kick = 10;
    if (yaw == 255 && pitch == 255) {
        responseRoll = 0;
        responsePitch = 0;
        damageRoll = 0;
        damagePitch = -kick;
    } else {
        // The stored double is one ULP below the rounded value of 360 / 255.
        const double degreesPerByte = 1.4117647058823528;
        angles[0] = pitch * degreesPerByte;
        angles[1] = yaw * degreesPerByte;
        angles[2] = 0;
        AnglesToForwardRightUpVectors(angles, dir, 0, 0);
        Subtract(g_vectorOrigin, dir, dir);
        float front = Dot(dir, g_effectFrame.axis[0]);
        float left = Dot(dir, g_effectFrame.axis[1]);
        float up = Dot(dir, g_effectFrame.axis[2]);
        dir[0] = front;
        dir[1] = left;
        dir[2] = 0;
        float distance = (float)sqrt(Dot(dir, dir));
        if (distance < 0.1) distance = 0.1f;
        damageRoll = kick * left;
        damagePitch = -kick * front;
        if (front <= 0.1) front = 0.1f;
        responseRoll = -left / front;
        responsePitch = up / distance;
    }
    if (kick > 10) kick = 10;
    damageAmount = kick;
    damageEndTime = time + 0.5;
    damageTime = snapshot->serverTime;
}

void ClientModels::ClientEmitScreenBloodEffect() {
    if (!damageAmount) return;
    float elapsed = time - damageTime;
    if (elapsed <= -0.1 || elapsed >= 0.5f) return;
    Vector3 pos;
    float color[4];
    Advance(g_effectFrame.origin, 8, g_effectFrame.axis[0], pos);
    Advance(pos, -8 * responseRoll, g_effectFrame.axis[1], pos);
    Advance(pos, 8 * responsePitch, g_effectFrame.axis[2], pos);
    float alpha = 0.85f - elapsed * 2;
    if (alpha < 0) alpha = 0;
    else if (alpha >= 0.85f) alpha = 0.85f;
    color[3] = alpha;
    color[0] = 1;
    color[1] = 1;
    color[2] = 1;
    ((ClientEffects*)this)->ClientCreateSpriteEffect(pos, 22, 0x1000, 1, -1, damageAmount * 1.5, color);
}

#define CLIENT_ASSERT(test, expression, file, line) \
    if (!(test)) g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d", \
        expression, "F:\\prejects\\shine2\\ShineDll\\engine\\client\\ClientGame\\" file, line)

void ClientEffects::ClientSpawnGibFragment(float* origin, float* velocity, int model, int robot) {
    EffectObject* obj = ClientAllocateOrReuseObject();
    CLIENT_ASSERT(obj, "obj", "CGPlayerDamage.cpp", 202);
    EffectMedia* media = ClientLookupMedia(model, -1, 1, 1);
    CLIENT_ASSERT(media, "Media", "CGPlayerDamage.cpp", 205);
    CLIENT_ASSERT(media->type == 3, "Media->MediaType == eMT_Model", "CGPlayerDamage.cpp", 206);
    obj->model = (unsigned char)media->handle;
    obj->kind = 6;
    obj->born = time;
    obj->expires = obj->born + UnitRandom() * 3 + 5;
    CopyVector(origin, obj->pose.origin);
    obj->pose.axis[0][0] = 1;
    obj->pose.axis[0][1] = 0;
    obj->pose.axis[0][2] = 0;
    obj->pose.axis[1][0] = 0;
    obj->pose.axis[1][1] = 1;
    obj->pose.axis[1][2] = 0;
    obj->pose.axis[2][0] = 0;
    obj->pose.axis[2][1] = 0;
    obj->pose.axis[2][2] = 1;
    obj->trajectory = 6;
    CopyVector(origin, obj->base);
    CopyVector(velocity, obj->velocity);
    obj->start = time;
    obj->gravity = Value(g_cvar_sv_gravity);
    obj->bounce = 0.3f;
    obj->sound = 33;
    if (!robot) {
        obj->mark = 19;
        obj->markSize = 16;
    } else {
        obj->mark = 88;
        obj->markSize = 16;
    }
}

int g_aClient_gib_media_ids[2][8] = {
    {24, 25, 26, 27, 26, 27, 28, 84},
    {78, 79, 80, 81, 80, 81, 82, 83}
};

void ClientEffects::ClientSpawnPlayerGibs(float* origin, int robot) {
    if (!g_cvar_cg_Blood.integerValue || !g_cvar_cg_Gibs.integerValue)
        return;
    if (robot < 0 || robot > 1) robot = 0;
    Vector3 center, velocity, position;
    center[2] = origin[2] + 8;
    center[0] = origin[0];
    center[1] = origin[1];
    for (int i = 0; i < 8; ++i) {
        if (g_aClient_gib_media_ids[robot][i] < 0) break;
        CopyVector(center, position);
        velocity[0] = SignedRandom() * 250.0;
        velocity[1] = SignedRandom() * 250.0;
        velocity[2] = (SignedRandom() + 1.0) * 250.0;
        ClientSpawnGibFragment(position, velocity, g_aClient_gib_media_ids[robot][i], robot);
    }
}

void ClientModels::ClientBuildSnapshotCollisionObjectLists() {
    g_nNumSnapshotSolidObjects = 0;
    g_nNumSnapshotTriggerObjects = 0;
    ModelSnapshot* snap;
    if (nextSnapshot && !nextTeleported && !teleported)
        snap = nextSnapshot;
    else
        snap = snapshot;
    for (int i = 0; i < snap->count; ++i) {
        CCObject* obj = ClientGetOrCreateObjectByNumber(snap->entities[i].number);
        if (obj->kind == 3 || obj->kind == 4 || obj->kind == 5)
            g_apSnapshotTriggerObjects[g_nNumSnapshotTriggerObjects++] = obj;
        else if (obj->nextPackedBounds)
            g_apSnapshotSolidObjects[g_nNumSnapshotSolidObjects++] = obj;
    }
}

void ClientModels::ClientTraceSnapshotCollisionObjects(ServerMoveClipWorkspace* clip) {
    for (int i = 0; i < g_nNumSnapshotSolidObjects; ++i) {
        CCObject* obj = g_apSnapshotSolidObjects[i];
        if (clip->passEntity && obj->objectId == ((CCObject*)clip->passEntity)->objectId)
            continue;
        Vector3 mins, maxs, origin, angles;
        int node;
        if (obj->modelIndex && (*g_hudModels)[obj->modelIndex]->type == 6) {
            node = (*g_hudModels)[obj->modelIndex]->firstNode;
            CopyVector(obj->angles, angles);
            ClientEvaluateTrajectory(&obj->trajectory, physicsTime, origin);
        } else {
            int x = obj->packedBounds & 255;
            int down = (obj->packedBounds >> 8) & 255;
            int up = ((obj->packedBounds >> 16) & 255) - 32;
            mins[0] = mins[1] = -x;
            maxs[0] = maxs[1] = x;
            mins[2] = -down;
            maxs[2] = up;
            node = g_worldCollision.WorldSetBoxHullBounds(mins, maxs);
            CopyVector(g_vectorOrigin, angles);
            CopyVector(obj->transform.origin, origin);
        }
        ServerTraceResult trace;
        trace = g_worldCollision.TraceTransformedBoxAgainstWorld(clip->start, clip->end, clip->mins,
            clip->maxs, node, clip->contentsMask, origin, angles, obj);
        if (trace.allSolid || trace.fraction < clip->trace.fraction) {
            trace.hitObject = obj;
            clip->trace = trace;
        } else if (trace.startSolid) {
            clip->trace.startSolid = 1;
        }
        if (clip->trace.allSolid) return;
    }
}

ServerTraceResult ClientTraceWorldAndSnapshotObjects(const float* start, const float* mins,
        const float* maxs, const float* end, int ignore, unsigned mask, int flags) {
    if (!mins) mins = g_vectorOrigin;
    if (!maxs) maxs = g_vectorOrigin;
    ServerWorldMoveClip& clip = g_worldCollision.moveClip;
    memset(&clip, 0, sizeof(ServerMoveClipWorkspace));
    clip.isPlayerMove = mask == 0x2010103;
    ++g_nTotalTraceCount;
    clip.trace = g_worldCollision.TraceWorldAndObjectSweep(start, end, mins, maxs, 0, mask);
    clip.trace.hitObject = g_ppClientMoveObjects[0];
    if (clip.trace.fraction == 0) return clip.trace;
    clip.passEntity = (CEntity*)ignore;
    clip.contentsMask = mask;
    CopyVector(mins, clip.mins2);
    CopyVector(maxs, clip.maxs2);
    g_worldCollision.ComputeSweptBoxBounds(start, clip.mins2, clip.maxs2, end);
    clip.start = (float*)start;
    clip.end = (float*)end;
    clip.mins = (float*)mins;
    clip.maxs = (float*)maxs;
    g_ClientGame.ClientTraceSnapshotCollisionObjects(&clip);
    return clip.trace;
}

int ClientPointContents(float* pos) {
    return ClientPointContentsWithLeaf(pos, -1);
}

unsigned ClientPointContentsWithLeaf(float* pos, int leaf) {
    unsigned contents;
    if (leaf < 0)
        contents = g_worldCollision.GetWorldPointContents(pos, g_worldCollision.bsp->submodels[0].firstNode);
    else
        contents = g_worldCollision.WorldLeafBrushPointContents(pos, leaf);
    for (int i = 0; i < g_nNumSnapshotSolidObjects; ++i) {
        CCObject* obj = g_apSnapshotSolidObjects[i];
        if (!obj->modelIndex || (*g_hudModels)[obj->modelIndex]->type != 6) continue;
        int node = (*g_hudModels)[obj->modelIndex]->firstNode;
        Vector3 origin, angles;
        CopyVector(obj->angles, angles);
        g_ClientGame.ClientEvaluateTrajectory(&obj->trajectory, g_flClient_game_time, origin);
        contents |= g_worldCollision.TransformPointToEntityLocalSpace(pos, node, origin, angles);
    }
    return contents;
}

unsigned ClientGetSoundEnvironmentAtPoint(float* pos, int leaf) {
    unsigned env;
    if (leaf < 0)
        env = g_worldCollision.GetWorldSoundEnvironmentAtPosition(pos, g_worldCollision.bsp->submodels[0].firstNode);
    else
        env = g_worldCollision.GetWorldLeafSoundEnvironment(pos, leaf);
    if (env) return env;
    for (int i = 0; i < g_nNumSnapshotSolidObjects; ++i) {
        CCObject* obj = g_apSnapshotSolidObjects[i];
        if (!obj->modelIndex || (*g_hudModels)[obj->modelIndex]->type != 6) continue;
        int node = (*g_hudModels)[obj->modelIndex]->firstNode;
        Vector3 origin, angles;
        CopyVector(obj->angles, angles);
        g_ClientGame.ClientEvaluateTrajectory(&obj->trajectory, g_flClient_game_time, origin);
        env = g_worldCollision.GetObjectSoundEnvironmentStub(pos, node, origin, angles);
        if (env) return env;
    }
    return env;
}

void ClientModels::ClientAdjustPositionForObjectMotion(float* in, int ground, float from,
                                                       float to, float* out) {
    if (ground <= 0 || ground >= g_nClient_max_object_num) {
        CopyVector(in, out);
        return;
    }
    CCObject* obj = ClientGetOrCreateObjectByNumber(ground);
    if (obj->kind != 8) {
        CopyVector(in, out);
        return;
    }
    Vector3 oldPos, newPos, oldAngles, newAngles, delta;
    ClientEvaluateTrajectory(&obj->trajectory, from, oldPos);
    ClientEvaluateTrajectory(&obj->angleTrajectory, from, oldAngles);
    ClientEvaluateTrajectory(&obj->trajectory, to, newPos);
    ClientEvaluateTrajectory(&obj->angleTrajectory, to, newAngles);
    Subtract(newPos, oldPos, delta);
    out[0] = in[0] + delta[0];
    out[1] = in[1] + delta[1];
    out[2] = in[2] + delta[2];
}

void ClientModels::ClientPredictItemPickup(CCObject* obj) {
    if (g_cvar_cg_NoPredictItems.integerValue ||
        !((ClientPickupMove&)g_playerMoveLocals).CheckClientPickupTrajectoryOverlap(&player, obj, time)) return;
    if (obj->pickupTime == time) {
        obj->renderFlags |= 0x80000;
        return;
    }
    CItemDef* item = ClientFindWeaponByCachedMedia(obj->modelIndex);
    if (!item) return;
    if (item->type == ITEM_AMMO) {
        if (player.ammo[item->ammoType] >= item->maxQuantity) return;
    } else if (item->type == ITEM_HEALTH) {
        if (player.stats[Stat::Health] >= item->maxQuantity) return;
    } else if (item->type == ITEM_ARMOR) {
        if (player.stats[Stat::Armor] >= item->maxQuantity) return;
    } else if (item->type == ITEM_WEAPON) {
        int take = 0;
        if (!(player.stats[Stat::WeaponMask] & (1 << (item - g_items)))) take = 1;
        CItemDef* ammo = FindItemDefinitionByClassName(item->ammoName);
        if (ammo && player.ammo[item->ammoType] < ammo->maxQuantity) take = 1;
        if (!take) return;
    }
    if (player.persistent[1] == 2 && item->type == ITEM_FLAG && item->ammoType == 3) return;
    if (player.persistent[1] == 1 && item->type == ITEM_FLAG && item->ammoType == 2) return;
    int index = item - g_items;
    g_playerMoveLocals.PushPlayerStateEvent(ITEM_PICKUP, index, &player);
    obj->renderFlags |= 0x80000;
    obj->pickupTime = time;
    if (item->type == ITEM_WEAPON) {
        player.stats[Stat::WeaponMask] |= 1 << index;
        if (!player.ammo[item->ammoType]) player.ammo[item->ammoType] = 1;
    }
}

static inline float NormalizeDirection(float* in, float* out) {
    float length = (float)sqrt(Dot(in, in));
    if (length == 0) {
        out[0] = out[1] = out[2] = 0;
        return 0;
    }
    float scale = 1.0 / length;
    out[0] = in[0] * scale;
    out[1] = in[1] * scale;
    out[2] = in[2] * scale;
    return length;
}

void ClientModels::ClientCheckPredictedPlayerOverlaps() {
    if (player.stats[Stat::Health] <= 0) return;
    int spectator = player.movementType == 2;
    if (player.movementType && !spectator) return;
    for (int i = 0; i < g_nNumSnapshotTriggerObjects; ++i) {
        CCObject* obj = g_apSnapshotTriggerObjects[i];
        if (obj->kind == 3 && !spectator) {
            ClientPredictItemPickup(obj);
            continue;
        }
        if (!obj->modelIndex || (*g_hudModels)[obj->modelIndex]->type != 6) continue;
        int node = (*g_hudModels)[obj->modelIndex]->firstNode;
        if (!node) continue;
        ServerTraceResult trace;
        trace = g_worldCollision.TraceWorldAndObjectSweep(player.origin, player.origin,
            g_clientPredictionMove.mins, g_clientPredictionMove.maxs, node, -1);
        if (!trace.startSolid) continue;
        if (obj->kind == 5) {
            skipWorldObjects = 1;
        } else if (!spectator && !player.powerups[0]) {
            Vector3 direction;
            NormalizeDirection(obj->origin2, direction);
            float speed = (float)(direction[0]*player.velocity[0]) +
                          direction[1]*player.velocity[1] + direction[2]*player.velocity[2];
            if (speed < 500)
                g_playerMoveLocals.PushPlayerStateEvent(61, 0, &player);
            CopyVector(obj->origin2, player.velocity);
        }
    }
}

void ClientModels::ClientPlayPainOnStateDecrease(CPlayerState* ps, CPlayerState* old) {
    if (ps->stats[Stat::Health] < old->stats[Stat::Health] - 1 && ps->stats[Stat::Health] > 0)
        ClientPlayThresholdedPainSound(predicted, ps->stats[Stat::Health]);
}

void ClientModels::ClientDispatchPlayerStateSnapshotEvents(CPlayerState* ps, CPlayerState* old) {
    if (ps->externalEvent && ps->externalEvent != old->externalEvent) {
        CCObject* obj = objects[ps->clientEntityIndex];
        obj->eventId = ps->externalEvent;
        obj->eventParam = ps->externalEventParam;
        ClientDispatchSnapshotEvent(obj, obj->transform.origin);
    }
    CCObject* obj = predicted;
    for (int i = ps->eventSequence - 2; i < ps->eventSequence; ++i) {
        int slot = i & 1;
        if (ps->events[slot] != old->events[slot] || i >= old->eventSequence) {
            obj->eventId = ps->events[slot];
            obj->eventParam = ps->eventParams[slot];
            ClientDispatchSnapshotEvent(obj, obj->transform.origin);
        }
    }
}

void ClientModels::ClientHandlePlayerStateTransition(CPlayerState* ps, CPlayerState* old) {
    if (ps->clientEntityIndex != old->clientEntityIndex) {
        teleported = 1;
        *old = *ps;
    }
    if (ps->damageEvent != old->damageEvent && ps->damageCount)
        ClientComputeDirectionalViewResponse(ps->damageYaw, ps->damagePitch, ps->damageCount);
    if (snapshot->ps.movementType != 5)
        ClientPlayPainOnStateDecrease(ps, old);
    ClientTransitionHook(); // Shared empty entry at 100041f0, called with this in ECX.
    ClientDispatchPlayerStateSnapshotEvents(ps, old);
    if ((ps->renderFlags ^ old->renderFlags) & 0x40000) {
        CCObject* obj = g_ClientGame.ClientGetOrCreateObjectByNumber(ps->clientEntityIndex);
        obj->EffectEntityAssignEffectorFromMedia(76, 1, 1);
    }
    if (ps->viewHeight != old->viewHeight) {
        landChange = ps->viewHeight - old->viewHeight;
        landTime = time;
    }
    if (ps->stats[Stat::RequestedWeapon] != old->stats[Stat::RequestedWeapon] &&
        ps->stats[Stat::RequestedWeapon] >= 0) {
        CCObject* obj = g_ClientGame.ClientGetOrCreateObjectByNumber(ps->clientEntityIndex);
        obj->pendingWeapon = ps->stats[Stat::RequestedWeapon];
        g_Temp_weapon_predict_ps.stats[Stat::RequestedWeapon] = ps->stats[Stat::RequestedWeapon];
        g_Temp_weapon_predict_ps.pendingWeapon = ps->stats[Stat::RequestedWeapon];
        ClientStartWeaponSwitchAnimation(obj);
        g_lastFire = 0;
    }
    if (ps->stats[Stat::Weapon] != old->stats[Stat::Weapon])
        g_Temp_weapon_predict_ps.stats[Stat::Weapon] = ps->stats[Stat::Weapon];
}

void ClientModels::ClientInterpolatePlayerSnapshotState(int grabAngles) {
    ModelSnapshot *prev = snapshot, *next = nextSnapshot;
    CPlayerState* ps = &player;
    *ps = prev->ps;
    if (grabAngles) {
        CUserCmd cmd;
        g_clientRuntime.effects.ClientInputGetUserCommand(g_clientRuntime.effects.commandNumber, &cmd);
        g_playerMoveLocals.ApplyPlayerDeltaViewAngles(ps, &cmd);
    }
    if (nextTeleported || !next || next->serverTime <= prev->serverTime) return;
    float f = (time - prev->serverTime) / (next->serverTime - prev->serverTime);
    int bob = next->ps.bobCycle;
    if (bob < prev->ps.bobCycle) bob += 256;
    ps->bobCycle = prev->ps.bobCycle + f * (bob - prev->ps.bobCycle);
    for (int i = 0; i < 3; ++i) {
        ps->origin[i] = prev->ps.origin[i] + f * (next->ps.origin[i] - prev->ps.origin[i]);
        if (!grabAngles)
            ps->viewAngles[i] = InterpolateWrappedAngle(prev->ps.viewAngles[i], next->ps.viewAngles[i], f);
        ps->velocity[i] = prev->ps.velocity[i] + f * (next->ps.velocity[i] - prev->ps.velocity[i]);
    }
}

void ClientModels::ClientPredictPlayerStateFromCommands() {
    skipWorldObjects = 0;
    if (!validPrediction) {
        ConsoleVariableClearModifiedFlags(-1);
        validPrediction = 1;
        player = snapshot->ps;
        predictedStartTime = time;
    }
    if (g_cvar_cg_NoPredict.integerValue || g_demoPlaying || snapshot->ps.movementFlags & 0x1000) {
        ClientInterpolatePlayerSnapshotState(0);
        g_clientPredictedGrounded = player.groundObject != 1023;
        return;
    }
    CPlayerMove& move = g_clientPredictionMove;
    move.ps = &player;
    move.trace = TracePlayerMoveBox;
    move.pointContents = (unsigned (*)(float*))ClientPointContents;
    move.traceMask = 0x2010103;
    move.noFootsteps = g_cvar_cg_NoFootSteps.integerValue;
    move.isClient = 1;
    CPlayerState old = player;
    int current = g_clientRuntime.effects.commandNumber;
    int first = current - 63;
    CUserCmd earliest, latest;
    g_clientRuntime.effects.ClientInputGetUserCommand(first, &earliest);
    if (earliest.serverTime > snapshot->ps.commandTime && earliest.serverTime < time) return;
    g_clientRuntime.effects.ClientInputGetUserCommand(current, &latest);
    if (nextSnapshot && !nextTeleported && !teleported) {
        player = nextSnapshot->ps;
        physicsTime = nextSnapshot->serverTime;
    } else {
        player = snapshot->ps;
        physicsTime = snapshot->serverTime;
    }
    // Preserve the local smoothing history when replacing the rest of the snapshot.
    memcpy(&player.smoothMoveCursor, &old.smoothMoveCursor,
           sizeof(int) + sizeof(old.smoothMoveSpeedWeights) +
           sizeof(old.smoothMoveDirections) + sizeof(old.smoothMoveTimes));
    int moved = 0;
    for (int i = first; i <= current; ++i) {
        g_clientRuntime.effects.ClientInputGetUserCommand(i, &move.cmd);
        if (move.cmd.serverTime <= player.commandTime || move.cmd.serverTime > latest.serverTime) continue;
        if (player.commandTime == old.commandTime) {
            if (teleported) {
                errorOrigin[0] = errorOrigin[1] = errorOrigin[2] = 0;
                teleported = 0;
            } else {
                Vector3 adjusted, delta;
                ClientAdjustPositionForObjectMotion(player.origin, player.groundObject, physicsTime, oldTime, adjusted);
                Subtract(old.origin, adjusted, delta);
                if (sqrt(Dot(delta, delta)) > 0.1) {
                    if (Value(g_cvar_cg_ErrorDecay)) {
                        float scale = (Value(g_cvar_cg_ErrorDecay) - (time - errorTime)) / Value(g_cvar_cg_ErrorDecay);
                        if (scale < 0) scale = 0;
                        errorOrigin[0] *= scale;
                        errorOrigin[1] *= scale;
                        errorOrigin[2] *= scale;
                    } else {
                        errorOrigin[0] = errorOrigin[1] = errorOrigin[2] = 0;
                    }
                    errorTime = oldTime;
                    errorOrigin[0] += delta[0];
                    errorOrigin[1] += delta[1];
                    errorOrigin[2] += delta[2];
                }
            }
        }
        move.field24 = 0;
        g_playerMoveLocals.StepPlayerMovementSimulation(&move);
        moved = 1;
        ClientCheckPredictedPlayerOverlaps();
    }
    if (!moved) return;
    ClientAdjustPositionForObjectMotion(player.origin, player.groundObject, physicsTime, time, player.origin);
    ClientHandlePlayerStateTransition(&player, &old);
    g_clientPredictedGrounded = player.groundObject != 1023;
}

void ClientEffects::ClientInitializeSpriteObjectPool() {
    // Free nodes use previous as the link; first/last form the active list sentinel.
    memset(sprites, 0, sizeof(sprites));
    EffectSprite* s = freeSprites = sprites;
    EffectSprite* head = (EffectSprite*)&first;
    head->next = head->previous = head;
    for (int i = 0; i < 383; ++i, ++s)
        s->previous = s + 1;
}

void ClientEffects::ClientFreeSpriteObject(EffectSprite* s) {
    if (!s->next) g_pEngineHost->ErrorFormatted("CClientGame::mfFreeSpriteObj: not active");
    s->previous->next = s->next;
    s->next->previous = s->previous;
    s->previous = freeSprites;
    freeSprites = s;
}

EffectSprite* ClientEffects::ClientAllocateSpriteObject() {
    EffectSprite* s = freeSprites;
    if (!s) {
        ClientFreeSpriteObject(last);
        s = freeSprites;
    }
    freeSprites = s->previous;
    memset(s, 0, sizeof(*s));
    s->previous = (EffectSprite*)&first;
    s->next = first;
    s->next->previous = s;
    s->previous->next = s;
    return s;
}

static inline void OptionalVector(float* in, float* out) {
    if (in) CopyVector(in, out);
    else out[0] = out[1] = out[2] = 0;
}
static inline void CopyTint(float* in, float* out) {
    out[0] = in[0];
    out[1] = in[1];
    out[2] = in[2];
    out[3] = in[3];
}

EffectSprite* ClientEffects::ClientCreateCurvedSpriteEffect(float* start, float* end,
        float* a, float* b, float* va, float* vb, float* aa, float* ab,
        float size, float rate, float startWeight, float endWeight, float duration,
        EffectTint color, EffectTint alternate, int media, int flags) {
    CLIENT_ASSERT(size > 0, "size > 0", "CGSprites.cpp", 100);
    EffectSprite* s = ClientAllocateSpriteObject();
    s->kind = 3;
    s->radius = size;
    s->born = time;
    s->expires = time + duration;
    s->inverseDuration = 1.0 / (s->expires - s->born);
    s->frameTime = -1;
    s->flags = flags;
    CopyTint(color.value, s->color);
    CopyTint(alternate.value, s->alternate);
    CopyVector(start, s->position);
    CopyVector(end, s->endPosition);
    s->count = ClientMediaCollectVariantHandles(media, s->handles, 16, 1);
    s->altCount = -1;
    s->startWeight = startWeight;
    s->endWeight = endWeight;
    s->radiusRate = rate;
    OptionalVector(a, s->controlA);
    OptionalVector(b, s->controlB);
    OptionalVector(va, s->velocityA);
    OptionalVector(vb, s->velocityB);
    OptionalVector(aa, s->accelA);
    OptionalVector(ab, s->accelB);
    return s;
}

EffectSprite* ClientEffects::ClientCreateSpriteEffect(float* pos, int media, int flags,
        float duration, float frameTime, float radius, float* color) {
    CLIENT_ASSERT(radius > 0, "radius > 0", "CGSprites.cpp", 399);
    float angle = flags & 2 ? rand() * (180.0f / 32767) : 0;
    EffectSprite* s = ClientAllocateSpriteObject();
    s->kind = 0;
    s->radius = radius;
    s->baseAngle = angle;
    s->born = time;
    s->expires = time + duration;
    s->inverseDuration = 1.0 / (s->expires - s->born);
    s->frameTime = frameTime;
    s->flags = flags;
    CopyVector(color, s->color);
    s->color[3] = color[3];
    CopyVector(pos, s->position);
    s->count = ClientMediaCollectVariantHandles(media, s->handles, 16, 1);
    s->altCount = 0;
    return s;
}

void ClientEffects::ClientUpdateCurvedSpriteEffect(EffectSprite* s) {
    float dt = (float)g_dEngine_frame_delta_sec;
    Advance(s->velocityA, dt, s->accelA, s->velocityA);
    Advance(s->velocityB, dt, s->accelB, s->velocityB);
    float step = dt + (float)(dt * dt) * 0.5f;
    Vector3 pos;
    for (int i = 0; i < 3; ++i)
        pos[i] = s->controlA[i] + step * s->velocityA[i];
    s->controlA[0] = pos[0];
    s->controlA[1] = pos[1];
    s->controlA[2] = pos[2];
    for (i = 0; i < 3; ++i)
        pos[i] = s->controlB[i] + step * s->velocityB[i];
    s->controlB[0] = pos[0];
    s->controlB[1] = pos[1];
    s->controlB[2] = pos[2];
    s->radius += dt * s->radiusRate;
    if (s->radius < 0) s->radius = 0;
    float progress = (time - s->born) * s->inverseDuration;
    if (s->flags & 16) {
        if (progress > 0.75f) {
            s->flags ^= 16;
            s->born = time;
        }
        progress = 0;
    }
    float fraction = progress;
    float remaining = 1 - fraction;
    fraction *= s->endWeight;
    remaining *= s->startWeight;
    float intensity = remaining + fraction;
    if (s->flags & 2)
        intensity += intensity * 0.5f * sin((time - s->born) * 6.283185307179586);
    if (intensity < 0) intensity = 0;
    else if (intensity > 1) intensity = 1;
    if (s->flags & 4) intensity *= UnitRandom();
    EffectRGBA packed;
    for (i = 0; i < 4; ++i) {
        float c = remaining * s->color[i] + fraction * s->alternate[i];
        if (!(s->flags & 8)) c *= intensity;
        if (c < 0) c = 0;
        else if (c > 1) c = 1;
        ((unsigned char*)&packed)[i] = (unsigned char)(c * 255);
    }
    s->packed = packed;
    int handle;
    if (s->count >= 1) {
        int frame = s->frameTime < 0 ? (int)(fraction * s->count) :
            (int)((time - s->born) / s->frameTime) % s->count;
        int last = s->count - 1;
        if (frame < 0) frame = 0;
        else if (frame >= last) frame = last;
        handle = s->handles[frame];
    } else {
        handle = s->handles[0];
    }
    s->handle = (short)handle;
    if (ClientCurvedSpriteHasPointInFrontOfView(s))
        ClientDrawCurvedSpriteSegments(s);
}

int ClientCurvedSpriteHasPointInFrontOfView(EffectSprite* s) {
    Vector3 delta;
    Subtract(s->position, g_effectFrame.origin, delta);
    if (Dot(delta, g_effectFrame.axis[0]) >= 0) return 1;
    Subtract(s->endPosition, g_effectFrame.origin, delta);
    if (Dot(delta, g_effectFrame.axis[0]) >= 0) return 1;
    Subtract(s->controlA, g_effectFrame.origin, delta);
    if (Dot(delta, g_effectFrame.axis[0]) >= 0) return 1;
    return 0;
}

void ClientDrawCurvedSpriteSegments(EffectSprite* s) {
    g_nCurved_ribbon_has_prev_edge = 0;
    float scale = 1;
    Vector3 from, to;
    CopyVector(s->position, from);
    if (s->flags & 0x1000) scale = s->baseAngle;
    for (float t = 0; t <= 1; t += 0.0625f) {
        float r = 1 - t;
        float a = r*r*r, b = t*t*t, c = r*r*t*3, d = r*t*t*3;
        for (int i = 0; i < 3; ++i)
            to[i] = a*s->position[i] + b*s->endPosition[i] + c*s->controlA[i] + d*s->controlB[i];
        float v0, v1;
        if (s->flags & 0x1000) {
            v0 = t * scale;
            v1 = (t + 0.0625f) * scale;
        } else {
            v0 = 0;
            v1 = 1;
        }
        ClientDrawViewFacingSpriteSegment(s, from, to, v0, v1);
        CopyVector(to, from);
    }
}

static inline void Cross(float* dir, float* view, float* side) {
    side[0] = dir[1]*view[2] - dir[2]*view[1];
    side[1] = dir[2]*view[0] - dir[0]*view[2];
    side[2] = dir[0]*view[1] - dir[1]*view[0];
}

void ClientDrawViewFacingSpriteSegment(EffectSprite* s, float* from, float* to, float v0, float v1) {
    RibbonVertex verts[4];
    struct { Vector3 view, segment; } directions;
    Vector3 side;
    directions.segment[0] = to[0] - from[0];
    directions.segment[1] = to[1] - from[1];
    directions.segment[2] = to[2] - from[2];
    Subtract(to, g_effectFrame.origin, directions.view);
    Cross(directions.segment, directions.view, side);
    NormalizeVector(side);
    float half = s->radius * 0.5f;
    float negative = -half;
    if (g_nCurved_ribbon_has_prev_edge)
        CopyVector(g_aCurved_ribbon_prev_neg_edge, verts[0].position);
    else
        Advance(from, negative, side, verts[0].position);
    verts[0].u = 0;
    verts[0].v = v0;
    verts[0].color = s->packed;
    verts[1].color = s->packed;
    verts[2].color = s->packed;
    verts[3].color = s->packed;
    if (g_nCurved_ribbon_has_prev_edge)
        CopyVector(g_aCurved_ribbon_prev_pos_edge, verts[1].position);
    else
        Advance(from, half, side, verts[1].position);
    verts[1].u = 1;
    verts[1].v = v0;
    Advance(to, half, side, verts[2].position);
    verts[2].u = 1;
    verts[2].v = v1;
    Advance(to, negative, side, verts[3].position);
    verts[3].u = 0;
    verts[3].v = v1;
    ((RibbonDisplay*)g_pIRender3D)->QueueIndexedEffectorTriangleFan(s->handle, 4, verts);
    CopyVector(verts[2].position, g_aCurved_ribbon_prev_pos_edge);
    CopyVector(verts[3].position, g_aCurved_ribbon_prev_neg_edge);
    g_nCurved_ribbon_has_prev_edge = 1;
}
