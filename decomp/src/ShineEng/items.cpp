#include "startup.h"
#include "ideal_event_types.h"
#include "entity_client.h"
#include "item_defs.h"
#include "network_schedule.h"
#include "server_services.h"
#include "rules_profile.h"

extern CServer g_server;
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

extern "C" {
extern CWorldEventHeap g_Ideal_ai_event_heap;
extern ShineEngineHost* g_pEngineHost;
extern NetworkCvar g_cvar_new_game_test, g_cvar_i_Respawn_PowerUp;
extern float g_flServer_game_time;
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
int __cdecl strcmp(const char*, const char*);
char* __cdecl FormatVector3IntToRingBuffer(float*);
float* __cdecl PushDebugVector3ToRingBuffer(float, float, float);
int __cdecl CtfHandleFlagPickupOrCaptureAlternate(CEntity*, CEntity*);
int __cdecl CtfHandleFlagPickupOrCapture(CEntity*, CEntity*);
void __cdecl CtfSpawnDroppedFlag(CEntity*, CItemDef*);
void __cdecl AssaultSpawnDroppedFlag(CEntity*, CItemDef*);
void __cdecl StartCtfFlagReturnTimer(CEntity*);
void __cdecl ThinkCtfFlagStub(CEntity*);

CItemDef* __cdecl FindItemDefinitionByClassName(char* name) {
    for (CItemDef* item = g_items; item->className; ++item) {
        while (item->className) {
            if (!_stricmp(item->className, name)) return item;
            ++item;
        }
    }
    return 0;
}

void __cdecl TouchItemEntityByPlayer(CEntity* self, CEntity* other,
                                     ShineCollisionPlane*, ShineCollisionSurface*) {
    if (strcmp(other->className, "player")) return;
    if (other->health < 1) return;
    CSBaseItemObject* item = (CSBaseItemObject*)self;
    if (item->itemDef->pickup && item->itemDef->pickup(item, other))
        item->removedOrInvalid = 1;
}

void __cdecl EnableItemEntityPickupThink(CEntity* item, CEntity*, CEntity*) {
    item->use = 0;
    item->serverFlags &= ~1;
    if (item->spawnFlags & 2) {
        item->solidType = 2;
        item->touch = 0;
    } else {
        item->solidType = 1;
        item->touch = TouchItemEntityByPlayer;
    }
    item->LinkToWorld();
}

CEntity* __cdecl SpawnDroppedItemEntity(CEntity* owner, CItemDef* def) {
    CEntity* item = g_server.ServerAllocateIndexedObjectByClassName(def->className);
    item->className = def->className;
    item->currentWaypoint = owner->currentWaypoint;
    item->OnSpawn();
    item->movementType = 6;
    item->spawnFlags = 0x8000;
    item->owner = owner;
    float forward[3], right[3];
    AnglesToForwardRightUpVectors(owner->angles, forward, right, 0);
    item->origin[0] = owner->origin[0];
    item->origin[1] = owner->origin[1];
    item->origin[2] = owner->origin[2] + 40;
    float* velocity = item->velocity;
    velocity[0] = forward[0] * 80;
    velocity[1] = forward[1] * 80;
    velocity[2] = forward[2] * 80;
    item->velocity[2] = 400;
    item->velocity[0] += owner->velocity[0];
    item->velocity[1] += owner->velocity[1];
    item->velocity[2] += owner->velocity[2];
    velocity[0] *= 0.5f;
    velocity[1] *= 0.5f;
    velocity[2] *= 0.5f;
    IdealEventRecord* event = item->QueueEvent(
        &g_Ideal_ai_event_heap, AI_EVT_ITEM_ACTION, IdealEvent::ItemDrop, 0.15f, 1, 0, 0, 1024, 256);
    if (event) {
        event->source = owner;
        if (owner) {
            event->sourceNumber = owner->number;
            event->sourceType = owner->entityType;
        }
    }
    item->LinkToWorld();
    return item;
}

void __cdecl DropItemToFloorAndLink(CEntity* item) {
    float* v = PushDebugVector3ToRingBuffer(-15, -15, -15);
    item->mins[0] = v[0]; item->mins[1] = v[1]; item->mins[2] = v[2];
    v = PushDebugVector3ToRingBuffer(15, 15, 15);
    item->maxs[0] = v[0]; item->maxs[1] = v[1]; item->maxs[2] = v[2];
    if (item->model) item->ServerObjectSetModelByName(item->model);
    else item->ServerObjectSetModelByName(((CSBaseItemObject*)item)->itemDef->worldModel);
    item->solidType = 1;
    item->movementType = 6;
    item->touch = TouchItemEntityByPlayer;
    v = PushDebugVector3ToRingBuffer(0, 0, -128);
    float end[3];
    end[0] = item->origin[0] + v[0];
    end[1] = item->origin[1] + v[1];
    end[2] = item->origin[2] + v[2];
    ServerTraceResult trace;
    trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
        item->origin, item->mins, item->maxs, end, item, 0x103, 0);
    if (trace.startSolid) {
        g_pEngineHost->PrintFormatted(5, "droptofloor: %s startsolid at %s\n",
                                      item->className, FormatVector3IntToRingBuffer(item->origin));
        item->removedOrInvalid = 1;
        return;
    }
    item->origin[0] = trace.endPosition[0];
    item->origin[1] = trace.endPosition[1];
    item->origin[2] = trace.endPosition[2];
    if (item->spawnFlags & 2) {
        item->solidType = 2;
        item->touch = 0;
    }
    if (item->spawnFlags & 1) {
        item->solidType = 0;
        item->use = EnableItemEntityPickupThink;
        item->serverFlags |= 1;
    }
    item->LinkToWorld();
}

void __cdecl FinishSpawnItemEntity(CSBaseItemObject* item, CItemDef* def) {
    item->itemDef = def;
    item->nextThinkTime = g_flServer_game_time + 0.2;
    item->think = DropItemToFloorAndLink;
    item->renderEffects = def->renderEffects;
    if (item->model) item->ServerObjectSetModelByName(item->model);
}

static inline void ReportItemPickup(CEntity* player, CItemDef* def) {
    if (player->client && player->client->predictItems)
        player->RecordPlayerItemPickupEvent(0x3b, def - g_items);
    else
        player->ServerObjectAddNetworkEvent(0x3b, def - g_items);
}

int __cdecl PickupAmmoItem(CSBaseItemObject* item, CEntity* player) {
    CItemDef* def = item->itemDef;
    if (def->type != 2) return 0;
    if (player->playerState->ammo[def->ammoType] >= def->maxQuantity) return 0;
    ReportItemPickup(player, def);
    player->playerState->ammo[def->ammoType] += def->pickupAmount;
    if (player->playerState->ammo[def->ammoType] > def->maxQuantity)
        player->playerState->ammo[def->ammoType] = def->maxQuantity;
    return 1;
}

int __cdecl PickupHealthItem(CSBaseItemObject* item, CEntity* player) {
    CItemDef* def = item->itemDef;
    if (def->type != 4) return 0;
    if (player->health >= def->maxQuantity) return 0;
    ReportItemPickup(player, def);
    player->health += def->pickupAmount;
    if (player->health > def->maxQuantity) player->health = def->maxQuantity;
    return 1;
}

int __cdecl TryPickupArmorOrItemFlag(CSBaseItemObject* item, CEntity* player) {
    CPlayerState* ps = player->playerState;
    if (!ps) return 0;
    if (item->itemDef->type != 4) return 0;
    if (ps->autoHealActive) return 0;
    ps->autoHealActive = 1;
    return 1;
}

int __cdecl PickupArmorItem(CSBaseItemObject* item, CEntity* player) {
    CItemDef* def = item->itemDef;
    if (def->type != 6) return 0;
    if (g_cvar_new_game_test.integerValue != 0x1d9e2) {
        if (player->playerState->stats[4] >= 200) return 0;
    } else if (player->playerState->stats[4] >= 500) return 0;
    ReportItemPickup(player, def);
    player->playerState->stats[4] += def->pickupAmount;
    if (g_cvar_new_game_test.integerValue != 0x1d9e2) {
        if (player->playerState->stats[4] > 200) player->playerState->stats[4] = 200;
    } else if (player->playerState->stats[4] > 500) player->playerState->stats[4] = 500;
    return 1;
}

int __cdecl GameModeHandleFlagTouch(CSBaseItemObject* item, CEntity* player) {
    if (g_pServer_game_rules->gameType == RulesCTF) return CtfHandleFlagPickupOrCaptureAlternate(item, player);
    if (g_pServer_game_rules->gameType == RulesAssault) return CtfHandleFlagPickupOrCapture(item, player);
    return 0;
}

void __cdecl SpawnDroppedGameModeFlag(CEntity* player, CItemDef* def) {
    if (g_pServer_game_rules->gameType == RulesCTF) CtfSpawnDroppedFlag(player, def);
    else if (g_pServer_game_rules->gameType == RulesAssault) AssaultSpawnDroppedFlag(player, def);
}

void __cdecl GameModeFlagThink(CEntity* item) {
    if (g_pServer_game_rules->gameType == RulesCTF) ThinkCtfFlagStub(item);
    else if (g_pServer_game_rules->gameType == RulesAssault) StartCtfFlagReturnTimer(item);
}

void __cdecl SpawnItemFatality(CSBaseItemObject* item) {
    item->ServerObjectSetModelByName("level/fatality.smd");
    item->itemDef = FindItemDefinitionByClassName("item_fatality");
}

void __cdecl SpawnItemBoomerang(CSBaseItemObject* item) {
    item->ServerObjectSetModelByName("level/boomerang.smd");
    item->itemDef = FindItemDefinitionByClassName("item_boomerang");
}

void __cdecl SpawnItemProtector(CSBaseItemObject* item) {
    item->ServerObjectSetModelByName("level/protector.smd");
    item->itemDef = FindItemDefinitionByClassName("item_protector");
}

int __cdecl PickupOrActivateItemEntity(CSBaseItemObject* item, CEntity* player) {
    if (!player->playerState) return 0;
    float delay = g_cvar_i_Respawn_PowerUp.numericValue;
    item->HideAndScheduleRespawn(delay);
    if (item->itemDef->use) item->itemDef->use(player, item->itemDef);
    if (player->client && player->client->predictItems)
        player->RecordPlayerItemPickupEvent(0x3b, item->itemDef - g_items);
    else
        player->ServerObjectAddNetworkEvent(0x3b, item->itemDef - g_items);
    return 1;
}

void __cdecl UseItemFatality(CEntity* player, CItemDef*) {
    player->playerState->powerups[6] = g_flServer_game_time + 20;
    player->ServerObjectAddSoundEvent(-1, "items/fatality.wav", 0);
}

void __cdecl UseItemBoomerang(CEntity* player, CItemDef*) {
    player->playerState->powerups[7] = g_flServer_game_time + 20;
    player->ServerObjectAddSoundEvent(-1, "items/boomer.wav", 0);
}

void __cdecl UseItemProtector(CEntity* player, CItemDef*) {
    player->playerState->powerups[8] = g_flServer_game_time + 20;
    player->ServerObjectAddSoundEvent(-1, "items/protector.wav", 0);
}

void __cdecl DropPlayerWeaponItem(CEntity* player, CItemDef* def) {
    CPlayerState* ps = player->playerState;
    int index = def - g_items;
    if (index == ps->stats[2] && (ps->stats[7] & (1 << index))) {
        g_pEngineHost->PrintFormatted(5, "Can't drop - Weapon is in use\n");
        return;
    }
    CEntity* item = SpawnDroppedItemEntity(player, def);
    item->thinkFunctionId = 2;
    item->nextThinkTime = g_flServer_game_time + 45;
    ps->stats[7] &= ~(1 << index);
}
}
