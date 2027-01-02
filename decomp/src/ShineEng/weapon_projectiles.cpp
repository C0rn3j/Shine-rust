#include "weapon_projectiles.h"
#include "ammo_slots.h"
#include "player_stats.h"
#include "ideal_event_types.h"
#include "item_reporting.h"
#include "player_powerups.h"

enum { PROJECTILE_MISSILE = 11, PROJECTILE_GRENADE = 12, PROJECTILE_BLASTER = 15, PROJECTILE_SONIC = 16 };

extern "C" {
int GetOrLoadWeaponViewModel(int id) {
    if (id < 0 || id >= 14)
        return 0;
    CItemDef* weapon = &g_items[id];
    if (g_nClient_predict_active) {
        if (!weapon->viewModelIndex && weapon->firstPersonModel)
            weapon->viewModelIndex = g_pfnModel_load_callback(weapon->firstPersonModel);
        return weapon->viewModelIndex;
    }
    if (!weapon->serverViewModelIndex && weapon->firstPersonModel)
        weapon->serverViewModelIndex = g_pfnModel_load_callback(weapon->firstPersonModel);
    return weapon->serverViewModelIndex;
}

int PickupWeaponItem(CSBaseItemObject* item, CEntity* player) {
    CPlayerState* ps = player->playerState;
    CItemDef* weapon = item->itemDef;
    int id = weapon - g_items;
    int newWeapon = 0;
    if (!(ps->stats[Stat::WeaponMask] & (1 << id)))
        newWeapon = 1;
    CItemDef* ammo = FindItemDefinitionByClassName(weapon->ammoName);
    if ((ammo && ps->ammo[weapon->ammoType] < ammo->maxQuantity) || newWeapon) {
        ReportItemPickup(player, weapon);
        ps->stats[Stat::WeaponMask] |= 1 << id;
        if (!ammo)
            return 1;
        int grant = ammo->pickupAmount;
        if (!_stricmp(weapon->className, "weapon_supersonic"))
            grant = g_cvar_w_sonic_shot_size.integerValue;
        if (ps->ammo[weapon->ammoType] < ammo->maxQuantity) {
            ps->ammo[weapon->ammoType] += grant;
            if (ps->ammo[weapon->ammoType] > ammo->maxQuantity)
                ps->ammo[weapon->ammoType] = ammo->maxQuantity;
        }
        if (ps->autoSwitch && ps->stats[Stat::Weapon] != id)
            SelectEntityNextWeapon(player, id);
        return 1;
    }
    return 0;
}

void PlayWeaponChangeSoundAndClearPending(CEntity* player) {
    CPlayerState* ps = player->playerState;
    if (ps->stats[Stat::RequestedWeapon] >= 0) {
        ps->stats[Stat::Weapon] = ps->stats[Stat::RequestedWeapon];
        ps->stats[Stat::RequestedWeapon] = -1;
    }
    if (ps->stats[Stat::Weapon] >= 0)
        player->ServerObjectAddSoundEvent(-1, "weapon/change.wav", 0);
    else
        g_pEngineHost->PrintFormatted(3, "NULL weapon\n");
    player->loopSound = 0;
}

// All three exits write the full EAX register; VC6 bool only writes AL.
int SelectEntityNextWeapon(CEntity* player, int id) {
    if (id < 0 || id > 10)
        return 0;
    CPlayerState* ps = player->playerState;
    if (g_items[id].type != ITEM_WEAPON || ps->stats[Stat::Weapon] == id)
        return 0;
    if (ps->stats[Stat::RequestedWeapon] == id && ps->pendingWeapon == id)
        return 1;
    ps->pendingWeapon = id;
    player->weaponSwitch = id;
    ps->stats[Stat::RequestedWeapon] = id;
    StartPlayerWeaponSwitchHolsterAnim(player);
    return 1;
}

void DispatchPlayerWeaponAction(CEntity* player) {
    CPlayerState* ps = player->playerState;
    if (ps->stats[Stat::Weapon] < 0)
        return;
    CItemDef* weapon = &g_items[ps->stats[Stat::Weapon]];
    if (weapon->weaponThink)
        weapon->weaponThink(player);
}

void CalculateHandedWeaponOffset(CEntity* player, float* origin, float* offset,
                                 float* forward, float* right, float* muzzle) {
    CPlayerState* ps = player->playerState;
    float hand[3];
    hand[0] = offset[0];
    hand[1] = offset[1];
    hand[2] = offset[2];
    if (ps->field3ec == 1)
        hand[1] *= -1;
    else if (ps->field3ec == 2)
        hand[1] = 0;
    ProjectWeaponOffsetToWorld(origin, hand, forward, right, muzzle);
}

int GetPlayerWeaponAmmoCount(CEntity* player, CItemDef* weapon) {
    CPlayerState* ps = player->playerState;
    if (!weapon->ammoName)
        return 9999;
    CItemDef* ammo = FindItemDefinitionByClassName(weapon->ammoName);
    if (ammo && ammo->type == ITEM_AMMO) {
        switch (ammo->ammoType) {
        case Ammo::Bullets: return ps->ammo[Ammo::Bullets];
        case Ammo::Shells: return ps->ammo[Ammo::Shells];
        case Ammo::Grenades: return ps->ammo[Ammo::Grenades];
        case Ammo::Rockets: return ps->ammo[Ammo::Rockets];
        case Ammo::Cells:
            if (!_stricmp(weapon->className, "weapon_supersonic") &&
                ps->ammo[Ammo::Cells] < g_cvar_w_sonic_shot_size.integerValue)
                return 0;
            return ps->ammo[Ammo::Cells];
        case Ammo::Slugs: return ps->ammo[Ammo::Slugs];
        case Ammo::Elektra: return ps->ammo[Ammo::Elektra];
        }
    }
    return 0;
}

void SwitchToBestAvailableWeaponOnEmpty(CEntity* player) {
    CItemDef* best = 0;
    if (g_nClient_predict_active)
        return;
    CPlayerState* ps = player->playerState;
    player->ServerObjectAddSoundEvent(-1, "weapon/noammo.wav", 0);
    int id;
    for (int i = 0; i < 256; ++i) {
        id = 255 - i;
        CItemDef* weapon = &g_items[id];
        if (weapon->type == ITEM_WEAPON && (ps->stats[Stat::WeaponMask] & (1 << id)) &&
            GetPlayerWeaponAmmoCount(player, weapon)) {
            best = weapon;
            if (ps->stats[Stat::Weapon] != id)
                break;
        }
    }
    if (best)
        SelectEntityNextWeapon(player, id);
}

void PlayMachineGunIdleAnim(CEntity* player) {
    CPlayerState* ps = player->playerState;
    ServerDispatchModelAnimationDescriptor(&g_sAnimDesc_VM_MachineGun_Idle, player,
                                           &ps->viewModel, ps->weaponModelIndex);
}

void FireWeaponMachineGunThunk(CEntity* player) {
    FireWeaponMachineGun(player);
}

void OnMachineGunReadyEvent(CEntity* player) {
    player->playerState->weaponState = 2;
    // The animation callback passes the player to the shared no-op stub.
    ((void (__cdecl*)(CEntity*))SPI_jnmInit)(player);
}

void AdjustWeaponAimForScreenPosition(CPlayerState* ps, float* aim, float* right, float* up) {
    if (!(ps->weaponButtons & 4))
        return;
    float w = g_OGLRenderFrameInput.width * 0.5f;
    float h = g_OGLRenderFrameInput.height * 0.5f;
    float yrel = ps->field400 - g_OGLRenderFrameInput.y;
    float xrel = ps->field3fc - g_OGLRenderFrameInput.x;
    float y = (yrel - h) / w;
    float x = (xrel - w) / w;
    for (int i = 0; i < 3; i++)
        aim[i] = aim[i] + x * right[i] - y * up[i];
    float length = sqrt(aim[0] * aim[0] + aim[1] * aim[1] + aim[2] * aim[2]);
    if (length) {
        float scale = 1.0f / length;
        aim[0] *= scale;
        aim[1] *= scale;
        aim[2] *= scale;
    }
}

static inline void ScaleKick(float* forward, float* kick) {
    kick[0] = forward[0] * -2;
    kick[1] = forward[1] * -2;
    kick[2] = forward[2] * -2;
}

#define RECOIL(angles) \
    AnglesToForwardRightUpVectors(angles, forward, right, up); \
    ScaleKick(forward, ps->kickOrigin); \
    ps->kickAngles[0] = -2

#define AIM() \
    CalculateHandedWeaponOffset(player, player->origin, offset, forward, right, muzzle); \
    AdjustWeaponAimForScreenPosition(ps, forward, right, up)

#define SHOT_EVENT(id) \
    player->QueueEvent(&g_Ideal_ai_event_heap, AI_EVT_FIRE, id, 0.15f, 1, 0, 0, 1024, 256)

void FireWeaponGrenadeLauncher(CEntity* player) {
    CPlayerState* ps = player->playerState;
    CItemDef* weapon = &g_items[ps->stats[Stat::Weapon]];
    if (ps->ammo[weapon->ammoType] <= 0) {
        PlayGrenadeLauncherIdleAndReady(player);
        return;
    }
    ps->muzzleEvent = 4;
    if (g_pClient_weapon_predict_ps)
        return;
    float forward[3], offset[3], right[3], up[3], muzzle[3];
    RECOIL(ps->viewAngles);
    offset[0] = 0;
    offset[1] = 0;
    offset[2] = ps->viewHeight;
    offset[0] = 2;
    offset[1] = 7;
    offset[2] -= 15;
    AIM();
    SpawnOwnedProjectileEntity(player, muzzle, forward, 120, 20, 5, 0, 0, PROJECTILE_GRENADE, 0, 0, 400);
    SHOT_EVENT(IdealEvent::FireGrenadeLauncher);
    ps->ammo[weapon->ammoType]--;
    PlayThirdPersonWeaponFiringAnimation(player);
}

void FireWeaponRocketLauncher(CEntity* player) {
    if (g_nRLauncher_last_fire_frame == g_nEngine_frame_counter)
        return;
    CPlayerState* ps = player->playerState;
    CItemDef* weapon = &g_items[ps->stats[Stat::Weapon]];
    ps->muzzleEvent = 5;
    if (g_pClient_weapon_predict_ps)
        return;
    float forward[3], offset[3], right[3], up[3], muzzle[3];
    RECOIL(ps->viewAngles);
    offset[0] = 0;
    offset[1] = 0;
    offset[2] = ps->viewHeight;
    AIM();
    float speed = g_cvar_w_missile_speed.numericValue;
    SpawnOwnedProjectileEntity(player, muzzle, forward, 95, 30, 5, 0, 0, PROJECTILE_MISSILE,
                               0, 0, speed);
    SHOT_EVENT(IdealEvent::FireRocketLauncher);
    ps->ammo[weapon->ammoType]--;
    PlayThirdPersonWeaponFiringAnimation(player);
}

void FireWeaponPistol(CEntity* player) {
    int damage = g_cvar_w_pistol_damage.integerValue;
    int kick = g_cvar_w_pistol_kick.integerValue;
    CPlayerState* ps = player->playerState;
    ps->muzzleEvent = 1;
    if (g_pClient_weapon_predict_ps)
        return;
    float forward[3], offset[3], right[3], up[3], muzzle[3];
    RECOIL(ps->viewAngles);
    offset[0] = 0;
    offset[1] = 0;
    offset[2] = player->playerState->viewHeight;
    AIM();
    g_nMeans_of_death = 2;
    ServerFireHitscanAndSpawnImpact(player, muzzle, forward, damage, kick, 5,
        g_cvar_w_pistol_hspread.integerValue, g_cvar_w_pistol_vspread.integerValue);
    SHOT_EVENT(IdealEvent::FirePistol);
    PlayThirdPersonWeaponFiringAnimation(player);
}

void FireWeaponRifle(CEntity* player) {
    int damage = g_cvar_w_rifle_damage.integerValue;
    int kick = g_cvar_w_rifle_kick.integerValue;
    CPlayerState* ps = player->playerState;
    CItemDef* weapon = &g_items[ps->stats[Stat::Weapon]];
    if (g_pClient_weapon_predict_ps)
        return;
    float forward[3], offset[3], right[3], muzzle[3], up[3];
    RECOIL(ps->viewAngles);
    offset[0] = 0;
    offset[1] = 0;
    offset[2] = ps->viewHeight;
    CalculateHandedWeaponOffset(player, player->origin, offset, forward, right, muzzle);
    ps->muzzleEvent = 6;
    g_nMeans_of_death = 10;
    ServerFireHitscanAndSpawnImpact(player, muzzle, forward, damage, kick, 24, 0, 0);
    SHOT_EVENT(IdealEvent::FireRifle);
    ps->ammo[weapon->ammoType]--;
    PlayThirdPersonWeaponFiringAnimation(player);
}

void FireWeaponMachineGun(CEntity* player) {
    CPlayerState* ps = player->playerState;
    CItemDef* weapon = &g_items[ps->stats[Stat::Weapon]];
    if (!ps->ammo[weapon->ammoType]) {
        StopMachineGunFireAnim(player);
        return;
    }
    if (g_pClient_weapon_predict_ps)
        return;
    int damage = g_cvar_w_machinegun_damage.integerValue;
    int kick = g_cvar_w_machinegun_kick.integerValue;
    player->GetClampedPlayerStatSum(0);
    rand();
    rand();
    float forward[3], offset[3], right[3], up[3], muzzle[3];
    RECOIL(ps->viewAngles);
    offset[0] = 0;
    offset[1] = 0;
    offset[2] = ps->viewHeight;
    AIM();
    ps->muzzleEvent = 2;
    g_nMeans_of_death = 4;
    ServerFireHitscanAndSpawnImpact(player, muzzle, forward, damage, kick, 15,
        g_cvar_w_machinegun_hspread.integerValue, g_cvar_w_machinegun_vspread.integerValue);
    SHOT_EVENT(IdealEvent::FireMachineGun);
    ps->ammo[weapon->ammoType]--;
    PlayThirdPersonWeaponFiringAnimation(player);
}

void FireWeaponShotgun(CEntity* player) {
    float forward[3], offset[3], right[3], up[3], muzzle[3];
    int damage = g_cvar_w_shotgun_damage.integerValue;
    int kick = g_cvar_w_shotgun_kick.integerValue;
    CPlayerState* ps = player->playerState;
    CItemDef* weapon = &g_items[ps->stats[Stat::Weapon]];
    ps->muzzleEvent = 3;
    if (!g_pClient_weapon_predict_ps) {
        RECOIL(player->playerState->viewAngles);
        offset[0] = 0;
        offset[1] = 0;
        offset[2] = player->playerState->viewHeight;
        AIM();
        g_nMeans_of_death = 3;
        int h = g_cvar_w_shotgun_hspread.integerValue;
        int v = g_cvar_w_shotgun_vspread.integerValue;
        for (int i = 0; i < g_cvar_w_shotgun_nlead.integerValue; ++i)
            ServerFireHitscanAndSpawnImpact(player, muzzle, forward, damage, kick, 5, h, v);
        SHOT_EVENT(IdealEvent::FireShotgun);
        ps->ammo[weapon->ammoType]--;
        PlayThirdPersonWeaponFiringAnimation(player);
    }
    ++g_nShotgun_shots_pending_reload;
}

#define MOVE_MUZZLE(axis, distance) \
    muzzle[0] += axis[0] * distance; \
    muzzle[1] += axis[1] * distance; \
    muzzle[2] += axis[2] * distance

void HandleHyperblasterFireFrameEvent(CEntity* player) {
    int damage = g_cvar_w_hyperblaster_damage.integerValue;
    int kick = g_cvar_w_hyperblaster_kick.integerValue;
    CPlayerState* ps = player->playerState;
    CItemDef* weapon = &g_items[ps->stats[Stat::Weapon]];
    if (ps->ammo[weapon->ammoType] <= 0) {
        StopHyperblasterFireAnimationAndSound(player);
        return;
    }
    if (g_pClient_weapon_predict_ps)
        return;
    float muzzle[3], forward[3], right[3], offset[3], up[3];
    RECOIL(ps->viewAngles);
    offset[0] = 0;
    offset[1] = 0;
    offset[2] = ps->viewHeight - 8;
    AIM();
    MOVE_MUZZLE(right, 6);
    ps->muzzleEvent = 7;
    g_nMeans_of_death = 9;
    SpawnOwnedProjectileEntity(player, muzzle, forward, damage, kick, 5, 0, 0, PROJECTILE_BLASTER, 0, 0, 400);
    SHOT_EVENT(IdealEvent::FireHyperBlaster);
    ps->ammo[weapon->ammoType]--;
    PlayThirdPersonWeaponFiringAnimation(player);
}

void FireWeaponSupersonic(CEntity* player) {
    CPlayerState* ps = player->playerState;
    CItemDef* weapon = &g_items[ps->stats[Stat::Weapon]];
    if (g_pClient_weapon_predict_ps)
        return;
    float muzzle[3], forward[3], right[3], offset[3], up[3];
    RECOIL(ps->viewAngles);
    offset[0] = 0;
    offset[1] = 0;
    offset[2] = player->playerState->viewHeight - 8;
    AIM();
    MOVE_MUZZLE(right, 7);
    ps->muzzleEvent = 8;
    g_nMeans_of_death = 11;
    SpawnOwnedProjectileEntity(player, muzzle, forward, 200, 100, 5, 0, 0, PROJECTILE_SONIC, 0, 0, 500);
    SHOT_EVENT(IdealEvent::FireSupersonic);
    ps->ammo[weapon->ammoType] -= g_cvar_w_sonic_shot_size.integerValue;
    PlayThirdPersonWeaponFiringAnimation(player);
}

void FireWeaponElektraTick(CEntity* player) {
    CPlayerState* ps = player->playerState;
    CItemDef* weapon = &g_items[ps->stats[Stat::Weapon]];
    if (ps->ammo[weapon->ammoType] <= 0) {
        StopElektraFireAnimationAndSound(player);
        return;
    }
    ps->muzzleEvent = 7;
    if (g_pClient_weapon_predict_ps)
        return;
    float muzzle[3], forward[3], right[3], offset[3], up[3];
    RECOIL(ps->viewAngles);
    offset[0] = 0;
    offset[1] = 0;
    offset[2] = ps->viewHeight - 4;
    AIM();
    MOVE_MUZZLE(right, 5);
    MOVE_MUZZLE(forward, 5);
    g_nMeans_of_death = 12;
    ServerFireHitscanAndSpawnImpact(player, muzzle, forward, 7, 0, 4, 100, 100);
    ps->ammo[weapon->ammoType]--;
    player->QueueEvent(
        &g_Ideal_ai_event_heap, AI_EVT_FIRE, IdealEvent::FireElektra, 0.105f, 1, 0, 0, 1024, 256);
    PlayThirdPersonWeaponFiringAnimation(player);
}

#undef MOVE_MUZZLE
#undef SHOT_EVENT
#undef AIM
#undef RECOIL
}

// Area damage and entity callbacks preceding the weapon functions.
static __forceinline CEntity* EntitiesInRadius(CEntity*& ent, float* origin, float radius,
                                              int type, bool checkType) {
    float radiusSquared = radius * radius;
    CEntity* first = 0;
    CEntity* last = 0;
    int i;
    if (!ent) {
        i = 0;
        ent = g_ppServer_entities[0];
    } else {
        i = ent->number + 1;
    }
    // The supplied entity is tested before advancing to the next array slot.
    for (; i < g_nNum_server_entities; ent = g_ppServer_entities[++i]) {
        if (!ent || ent->removedOrInvalid || (checkType ? ent->entityType != type : !ent->solidType))
            continue;
        float delta[3];
#define CHECK_AXIS(axis) \
        { \
            float center = (ent->maxs[axis] + ent->mins[axis]) * 0.5; \
            delta[axis] = fabs(origin[axis] - (center + ent->origin[axis])) - fabs(center - ent->mins[axis]); \
            if (delta[axis] < 0) delta[axis] = 0; \
            else if (delta[axis] > radius) continue; \
        }
        CHECK_AXIS(0)
        CHECK_AXIS(1)
        CHECK_AXIS(2)
#undef CHECK_AXIS
        if (delta[0]*delta[0] + delta[1]*delta[1] + delta[2]*delta[2] > radiusSquared)
            continue;
        if (!first)
            first = ent;
        if (last)
            last->chain = ent;
        last = ent;
        ent->chain = 0;
    }
    return first;
}

extern "C" {
CEntity* BuildEntityListIntersectingSphere(CEntity* ent, float* origin, float radius) {
    return EntitiesInRadius(ent, origin, radius, 0, false);
}

CEntity* FindNextEntityByClassIdInRadius(CEntity* ent, float* origin, float radius, int type) {
    return EntitiesInRadius(ent, origin, radius, type, true);
}

int _PtFuncCompare_10119c00(const void* a, const void* b) {
    if (*(const float*)a > *(const float*)b)
        return -1;
    if (*(const float*)a < *(const float*)b)
        return 1;
    return 0;
}

struct FragScore {
    float frags;
    int isAttacker;
};

static inline char* FragToken(const char* key) {
    unsigned cursor = g_nLocalizationTokenCursor;
    unsigned index = cursor & 15;
    g_szLocalizationTokenRing[index][0] = '$';
    strcpy(&g_szLocalizationTokenRing[index][1], key);
    strcat(g_szLocalizationTokenRing[index], "$");
    g_nLocalizationTokenCursor = cursor + 1;
    return g_szLocalizationTokenRing[index];
}

// The caller at 10116e0c supplies a third argument: -1.0f for team kills, +1.0f otherwise.
void FormatAndApplyClientDamageReport(CEntity* ent, CEntity* attacker, float points) {
    if (attacker) {
        if (attacker != ent) {
            if (ent && ent->playerState && ent->playerState->powerups[Powerup::Fatality] >= g_flServer_game_time) {
                points = -abs((int)points);
                g_nMeans_of_death = 0;
                float zero[3];
                zero[0] = zero[1] = zero[2] = 0;
                ++ent->playerState->frags;
                ApplyEntityDamageWithGlobalEventValue(attacker, 0, 0, zero, zero, 0,
                                                      100000, 0, 0x20, 0, 0, 0, -2);
            }
            if (attacker->playerState)
                attacker->playerState->frags += points;
            CClient* killer = attacker->client;
            if (killer) {
                char message[512];
                FragScore scores[128];
                int count = 0;
                CClient* client = g_pServer_clients;
                for (int i = 0; i < g_nServer_max_clients; ++i, ++client) {
                    if (client->state && client->active) {
                        scores[count].frags = client->playerState->frags;
                        scores[count].isAttacker = client == killer;
                        ++count;
                    }
                }
                for (ShineIntrusiveLink* link = g_botList.next; link != &g_botList; link = link->next) {
                    CSBotObject* bot = (CSBotObject*)((char*)link - 0x4f4);
                    scores[count].frags = bot->playerState->frags;
                    scores[count].isAttacker = 0;
                    ++count;
                }
                qsort(scores, count, sizeof(FragScore), _PtFuncCompare_10119c00);
                // The original still scans for the rank although the message omits it.
                for (i = 0; i < count; ++i)
                    if (scores[i].isAttacker)
                        break;
                if (ent->client) {
                    char* name = attacker->playerState ? attacker->playerState->netName : g_szEmptyString;
                    char* token = FragToken("YKld");
                    sprintf(message, "%s '%s'\n", token, name);
                    ServerQueueClientFormattedPrint(ent->client, 1, 5, message);
                }
            }
        } else if (ent->playerState) {
            ent->playerState->frags -= points;
        }
        if (!attacker->playerState) {
            if (ent->playerState)
                ent->playerState->frags -= points;
        }
    } else {
        if (ent->playerState)
            ent->playerState->frags -= points;
    }
}

void DispatchEntityModelDamageMethod(CEntity* ent, float damage, int bone, float low, float high) {
    EngineInlineModel* model = (EngineInlineModel*)(*g_modelTable)[ent->modelIndex];
    if (!model || model->type != 4)
        return;
    DamageModel* smd = (DamageModel*)model;
    if (bone == -2)
        smd->AddAllSmdBoneGroupValues(ent, damage, low, high);
    else if (bone >= 0)
        smd->AddSmdBoneGroupValue(ent, damage, bone, low, high);
}

int KillEntitiesInTeleporterBox(CEntity* ent) {
    float high[3], low[3], zero[3];
    CEntity* list[1024];
#define COPY3(out, in) out[0] = in[0]; out[1] = in[1]; out[2] = in[2]
#define ADD3(out, a, b) out[0] = a[0] + b[0]; out[1] = a[1] + b[1]; out[2] = a[2] + b[2]
    COPY3(low, ent->mins);
    COPY3(high, ent->maxs);
    ADD3(low, low, ent->origin);
    ADD3(high, high, ent->origin);
    zero[0] = 0;
    zero[1] = 0;
    zero[2] = 0;
    int count = g_sServerCollisionWorld.ServerWorldQueryAreaObjects(low, high, list, 1024, 1);
    for (int i = 0; i < count; ++i) {
        CEntity* target = list[i];
        if (!target || target == ent)
            continue;
        float mins[3], maxs[3];
        ADD3(mins, target->mins, target->origin);
        ADD3(maxs, target->maxs, target->origin);
        if (low[0] > maxs[0] || high[0] < mins[0] ||
            low[1] > maxs[1] || high[1] < mins[1] ||
            low[2] > maxs[2] || high[2] < mins[2])
            continue;
        g_nMeans_of_death = 17;
        ApplyEntityDamageAndKnockback(target, ent, ent, zero, ent->origin, zero, 1000, 0, 0x20, 0, 0, -2);
    }
#undef ADD3
#undef COPY3
    return 1;
}

void PathCornerCallback_10119ec0(int cornerAddress, int moverAddress) {
    CEntity* corner = (CEntity*)cornerAddress;
    CEntity* mover = (CEntity*)moverAddress;
    if (mover->enemy || !corner->targetName)
        return;
    CEntity* dest = PickRandomEntityByTargetName(corner->targetName);
    if (dest && (dest->spawnFlags & 1)) {
        float point[3];
        point[0] = dest->origin[0];
        point[1] = dest->origin[1];
        point[2] = dest->origin[2];
        point[2] += dest->mins[2];
        point[2] -= mover->mins[2];
        mover->origin[0] = point[0];
        mover->origin[1] = point[1];
        mover->origin[2] = point[2];
        PickRandomEntityByTargetName(dest->targetName);
    }
}

typedef void (__cdecl* TouchCallback)(CEntity*, CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);
typedef void (__cdecl* UseCallback)(CEntity*, CEntity*, CEntity*);

void SpawnPathCornerEntity(CEntity* ent) {
    if (!ent->target) {
        g_pEngineHost->PrintFormatted(5, "path_corner with no targetname at %s\n",
                                      FormatVector3IntToRingBuffer(ent->origin));
        ent->ServerDestroyIndexedObject();
        return;
    }
    ent->mins[0] = ent->mins[1] = ent->mins[2] = -8;
    ent->solidType = 1;
    ent->maxs[0] = ent->maxs[1] = ent->maxs[2] = 8;
    ent->serverFlags |= 1;
    ent->touch = (TouchCallback)PathCornerCallback_10119ec0;
    ent->LinkToWorld();
}

void InitializeTriggerMultipleEntity(CEntity* ent) {
    if (!ent->damage)
        ent->damage = 0.2f;
    ent->touch = (TouchCallback)TouchTriggerMultipleByPlayer;
    ent->movementType = 0;
    ent->serverFlags |= 1;
    if (ent->spawnFlags & 4) {
        ent->solidType = 0;
        ent->use = (UseCallback)EnableTriggerRelayThink;
    } else {
        ent->solidType = 1;
        ent->use = UseTriggerRelayOrMessage;
    }
    ent->ServerObjectSetModelByName(ent->model);
    ent->LinkToWorld();
}

void Spawn_trigger_once(CEntity* ent) {
    if (ent->spawnFlags & 1)
        ent->spawnFlags = (ent->spawnFlags & ~1) | 4;
    ent->damage = -1;
    InitializeTriggerMultipleEntity(ent);
}

void Spawn_trigger_relay(CEntity* ent) {
    ent->use = UseTriggerTargetEntities;
}

void SpawnTriggerHurtEntity(CEntity* ent) {
    EnableTriggerTouchAndModel(ent);
    ent->touch = (TouchCallback)TouchTriggerHurtEntity;
    if (!ent->touchDebounceTime)
        ent->touchDebounceTime = 5;
    if (ent->spawnFlags & 1)
        ent->solidType = 0;
    else
        ent->solidType = 1;
    if (ent->spawnFlags & 2)
        ent->use = (UseCallback)ToggleEntitySolidVisibility;
    ent->LinkToWorld();
}

void SpawnTriggerDelayEntity(CEntity* ent) {
    if (!ent->damage) {
        g_pEngineHost->PrintFormatted(5, "trigger_delay without wait time at %s\n",
                                      FormatVector3IntToRingBuffer(ent->origin));
        ent->damage = 5;
    }
    ent->solidType = 0;
    ent->use = (UseCallback)DelayTriggerUse;
    ent->LinkToWorld();
}
}

extern "C" {
static __forceinline float FastSpeed(float x, float y, float z) {
    float squared = x*x + y*y + z*z;
    unsigned bits = *(unsigned*)&squared;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return *(float*)&bits;
}

#define TRACE(a,b,skip,mask) g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(a, 0, 0, b, skip, mask, 0)
#define VCOPY(out,a) out[0] = a[0]; out[1] = a[1]; out[2] = a[2]
#define VADD(out,a,b) out[0] = a[0] + b[0]; out[1] = a[1] + b[1]; out[2] = a[2] + b[2]
#define VSUB(out,a,b) out[0] = a[0] - b[0]; out[1] = a[1] - b[1]; out[2] = a[2] - b[2]
#define VSCALE(out,a,k) out[0] = a[0] * (k); out[1] = a[1] * (k); out[2] = a[2] * (k)
#define VMA(out,a,k,b) out[0] = a[0] + (k)*b[0]; out[1] = a[1] + (k)*b[1]; out[2] = a[2] + (k)*b[2]
#define UNIFORM() ((rand() & 32767) * (1.0f / 32767))
#define CENTERED() ((UNIFORM() - 0.5) * 2)
#define EVENT(n) ServerSpawnTemporaryEventWithParameter(n, tr.endPosition, tr.plane.directionIndex)
#define MARK(n) { \
    CEntity* mark = EVENT(n); \
    VCOPY(mark->origin2, start); \
    for (int i = 0; i < 3; ++i) { \
        if (mark->origin2[i] < 0) mark->origin2[i] = (int)(mark->origin2[i] - 0.5f); \
        else mark->origin2[i] = (int)(mark->origin2[i] + 0.5f); \
    } \
}
#define TARGET ((CEntity*)tr.hitObject)

void ServerFireHitscanAndSpawnImpact(CEntity* shooter, float* start, float* dir, int damage,
                                     int kick, int effect, int hspread, int vspread) {
    ServerTraceResult tr, wall;
    struct { float right[3], up[3]; } basis;
    float from[3], forward[3], angles[3], water[3];
    float point[3], end[3];
    float range, scale, r, u;
    if (g_pClient_weapon_predict_ps)
        return;
    // A blocked muzzle skips the spread calculation. The original still uses
    // forward below for wall splatter and sonic impacts on this path.
    tr = TRACE(shooter->origin, start, shooter, 0x6000103);
    if (tr.fraction >= 1.0) {
        if (g_pServer_game_rules->settings->tactical == 1 && effect != 5) {
            double speed = FastSpeed(shooter->velocity[0], shooter->velocity[1], shooter->velocity[2]);
            float extra = speed;
            if (speed > g_cvar_pl_maxspeed.numericValue)
                extra = g_cvar_pl_maxspeed.numericValue;
            extra = extra * g_cvar_w_run_spread.numericValue / g_cvar_pl_maxspeed.numericValue;
            hspread += extra;
            vspread += extra;
        }
        range = 8192;
        if (effect == 5) range = g_cvar_w_max_lead_dist.numericValue;
        scale = range / 8192.0;
        VectorToPitchYawAngles(dir, angles);
        AnglesToForwardRightUpVectors(angles, forward, basis.right, basis.up);
        // The float factors preserve VC6's integer conversions and x87 multiply order.
        r = CENTERED() * (hspread * 1.0f) * scale;
        u = CENTERED() * (vspread * 1.0f) * scale;
        VMA(end, start, range, dir);
        VMA(end, end, r, basis.right);
        VMA(end, end, u, basis.up);
        tr = TRACE(start, end, shooter, 0x600013b);
        if (tr.contents & 0x38) {
            VCOPY(water, tr.endPosition);
            if (fabs(start[0] - water[0]) > 0.031 || fabs(start[1] - water[1]) > 0.031 ||
                fabs(start[2] - water[2]) > 0.031) {
                VSUB(angles, end, start);
                VectorToEulerAngles(angles, angles);
                AnglesToForwardRightUpVectors(angles, forward, basis.right, basis.up);
                r = CENTERED() * scale * hspread * 2;
                u = CENTERED() * scale * vspread * 2;
                VMA(end, water, range, forward);
                VMA(end, end, r, basis.right);
                VMA(end, end, u, basis.up);
            }
            tr = TRACE(water, end, shooter, 0x6000103);
        }
    }
    if (!tr.surface) return;
    if (!(tr.surface->flags & 4)) {
        if (tr.fraction < 1.0) {
            if (shooter->client)
                ((void (__cdecl*)(CEntity*, float*, int))SPI_jnmInit)(shooter, tr.endPosition, 2);
            if (TARGET->takeDamage) {
                int hit = ((DamageModel*)(*g_modelTable)[TARGET->modelIndex])->GetHitLocation(tr.collisionPart);
                if (effect == 5) {
                    float f = tr.fraction;
                    float factor = 1 - f;
                    int power = g_cvar_w_lead_dist_factor.numericValue;
                    if (power > 1) {
                        switch (power) {
                        case 2: factor = 1 - f*f; break;
                        case 3: factor = 1 - f*f*f; break;
                        default: factor = 1 - f*f*f*f; break;
                        }
                    }
                    damage *= factor;
                    kick *= factor;
                }
                damage = ApplyEntityDamageAndKnockback(TARGET, shooter, shooter, dir, tr.endPosition,
                                                       tr.plane.normal, damage, kick, 16, hit, 1, tr.collisionPart);
                if (TARGET->playerState) {
                    if (TARGET->model && !_stricmp(TARGET->model, "players/lr300.smd"))
                        ServerSpawnTemporaryEventWithParameter(0x58, tr.endPosition, TARGET->number > 255 ? 0 : TARGET->number);
                    else
                        ServerSpawnTemporaryEventWithParameter(0x2c, tr.endPosition, TARGET->number > 255 ? 0 : TARGET->number);
                    if (damage > 7) {
                        char* model = TARGET->model;
                        if (UNIFORM() * damage > 4) {
                            float temp[3];
                            VSCALE(temp, forward, 84);
                            VADD(temp, temp, tr.endPosition);
                            wall = TRACE(tr.endPosition, temp, TARGET, 0x6000103);
                            if (!wall.startSolid && wall.fraction < 1 && ((CEntity*)wall.hitObject)->solidType == 4 &&
                                ((CEntity*)wall.hitObject)->entityType == 6) {
                                CEntity* event;
                                if (model && !_stricmp(model, "players/lr300.smd"))
                                    event = ServerSpawnTemporaryEventWithParameter(0x59, wall.endPosition, wall.plane.directionIndex);
                                else
                                    event = ServerSpawnTemporaryEventWithParameter(0x2d, wall.endPosition, wall.plane.directionIndex);
                                if (event) event->groundEntityNumber = TARGET->number;
                            }
                        }
                    }
                }
                if (effect == 3) goto sonic;
            }
            if (TARGET->solidType == 4) {
                if (effect == 24) effect = 5;
                switch (effect) {
                case 5: MARK(0x21); break;
                case 3:
                sonic: {
                    ServerTraceResult bounce;
                    VCOPY(from, tr.endPosition);
                    VSCALE(point, tr.plane.normal, 64);
                    VADD(point, point, tr.endPosition);
                    bounce = TRACE(from, point, shooter, 0x6000103);
                    if (bounce.fraction == 1) {
                        VADD(point, point, from);
                        VSCALE(point, point, 0.5f);
                    } else {
                        if (bounce.fraction > 0.5) {
                            VADD(point, bounce.endPosition, from);
                            VSCALE(point, point, 0.5f);
                        } else {
                            VADD(point, bounce.endPosition, from);
                            VSCALE(point, point, 0.5f);
                            {
                                // The second trace uses the scaled direction as its absolute endpoint.
                                float temp[3];
                                VSCALE(temp, forward, -64);
                                bounce = TRACE(point, temp, shooter, 0x6000103);
                            }
                            if (bounce.fraction > 0.5) {
                                float delta[3];
                                VSUB(delta, bounce.endPosition, point);
                                float adjust = bounce.fraction - 0.5;
                                VSCALE(delta, delta, adjust);
                                VADD(point, point, delta);
                            }
                        }
                    }
                    CEntity* sonicEntity = g_server.ServerAllocateIndexedObjectByType(0x22, 0, 0);
                    VCOPY(sonicEntity->origin, point);
                    sonicEntity->owner = shooter;
                    sonicEntity->OnSpawn();
                    break;
                }
                case 15: MARK(0x27); break;
                case 2: MARK(0x28); break;
                case 4: MARK(0x57); break;
                }
                // This word also backs the renderer's resource reload flag.
                g_resourceReload = (int)tr.surface;
            }
        }
    } else {
        switch (effect) {
        case 3: EVENT(0x26); break;
        case 15: EVENT(0x24); break;
        case 2: EVENT(0x25); break;
        case 4: MARK(0x57); break;
        }
    }
}
#undef TARGET
#undef MARK
#undef EVENT
#undef CENTERED
#undef UNIFORM
#undef VMA
#undef VSCALE
#undef VSUB
#undef VADD
#undef VCOPY
#undef TRACE
}
