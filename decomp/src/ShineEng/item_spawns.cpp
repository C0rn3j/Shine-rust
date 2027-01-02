#include "game_flags.h"
#include "server_services.h"
#include "server_waypoints.h"
#include "rules_profile.h"

extern int g_nWaypoint_search_gen;
extern CReferenceMap g_sBotWaypointGraph;
extern "C" {
extern ShineIntrusiveLink g_itemList;
extern int g_nCtf_blue_flag_item_index, g_nCtf_red_flag_item_index;
extern NetworkCvar g_cvar_sv_weaponstay, g_cvar_tct_healthitem_in_tactical;
extern NetworkCvar g_cvar_i_Respawn_Health, g_cvar_i_Respawn_Megalealth;
extern NetworkCvar g_cvar_i_Respawn_Sonic, g_cvar_i_Respawn_RLauncher, g_cvar_i_Respawn_Weapon;
extern int(__cdecl* g_pfnModel_load_callback)(char*);
CItemDef* __cdecl FindItemDefinitionByClassName(char*);
void __cdecl CtfInitializeTeamFlags(int);
void __cdecl SpawnItemFatality(CSBaseItemObject*);
void __cdecl SpawnItemBoomerang(CSBaseItemObject*);
void __cdecl SpawnItemProtector(CSBaseItemObject*);
}

static inline void StopItem(CSBaseItemObject* item) {
    item->velocity[0] = item->velocity[1] = item->velocity[2] = 0;
    item->angularVelocity[0] = item->angularVelocity[1] = item->angularVelocity[2] = 0;
    item->force[0] = item->force[1] = item->force[2] = 0;
    item->torque[0] = item->torque[1] = item->torque[2] = 0;
}

static inline void LoadItemViewModel(CSBaseItemObject* item) {
    if (item->itemDef->firstPersonModel)
        item->itemDef->serverViewModelIndex = g_pfnModel_load_callback(item->itemDef->firstPersonModel);
}

static __forceinline void ApplyItemModel(CSBaseItemObject* item, float xy, float z) {
    if (item->itemDef) {
        item->renderEffects = item->itemDef->renderEffects;
        item->ServerObjectSetModelByName(item->itemDef->worldModel);
        item->ServerObjectCopyModelBounds((int)item->itemDef->worldModel);
        float expand[3] = {xy, xy, z};
        item->maxs[0] += expand[0];
        item->maxs[1] += expand[1];
        item->maxs[2] += expand[2];
        item->mins[0] -= expand[0];
        item->mins[1] -= expand[1];
        item->mins[2] -= expand[2];
        LoadItemViewModel(item);
        item->tempEventType = 3;
    }
}

static __forceinline void SetupItemModel(CSBaseItemObject* item, float xy, float z) {
    item->itemDef = FindItemDefinitionByClassName(item->className);
    ApplyItemModel(item, xy, z);
}

static __forceinline void LinkItemWaypoint(CSBaseItemObject* item) {
    item->itemLink.InsertAfter(&g_itemList);
    float center[3];
    center[0] = item->maxs[0] + item->mins[0];
    center[1] = item->maxs[1] + item->mins[1];
    center[2] = item->maxs[2] + item->mins[2];
    center[0] = item->origin[0] + center[0] * 0.5f;
    center[1] = item->origin[1] + center[1] * 0.5f;
    center[2] = item->origin[2] + center[2] * 0.5f;
    center[2] += 30;
    CEntity* parent = item->ServerObjectFindAttachmentParent();
    item->currentWaypoint = g_sBotWaypointGraph.SearchIdealWaypointGraph(
        center, item->currentWaypoint, parent, &item->waypointEnvironment, 0);
}

// Inferred spawn temporaries. VC6 schedules the call arguments before
// the motion stores with this aggregate and the scoped activation.
struct PickupSpawn {
    CSBaseItemObject* item;
    char* pickupSound;
};

struct SolidPickupSpawn : PickupSpawn {
    explicit SolidPickupSpawn(CSBaseItemObject* pickup) : PickupSpawn() {
        item = pickup;
        item->mass = 0;
        item->movementType = 8;
        item->angles[0] = item->angles[1] = item->angles[2] = 0;
        StopItem(item);
    }

    ~SolidPickupSpawn() {
        item->flags |= 0x4000;
        item->solidType = 1;
    }
};

void CSPowerupItemObject::OnSpawn() {
    ++g_nWaypoint_search_gen;
    char* name = className;
    {
        SolidPickupSpawn spawn(this);
    }
    itemDef = FindItemDefinitionByClassName(name);
    ApplyItemModel(this, 10, 0);
    switch (spawnParam) {
    case 31: SpawnItemFatality(this); break;
    case 32: SpawnItemBoomerang(this); break;
    case 33: SpawnItemProtector(this); break;
    }
    LinkToWorld();
    itemLink.InsertAfter(&g_itemList);
    float center[3];
    center[0] = maxs[0] + mins[0];
    center[1] = maxs[1] + mins[1];
    center[2] = maxs[2] + mins[2];
    center[0] = center[0] * 0.5f + origin[0];
    center[1] = center[1] * 0.5f + origin[1];
    center[2] = center[2] * 0.5f + origin[2] + 30;
    currentWaypoint = g_sBotWaypointGraph.SearchIdealWaypointGraph(
        center, currentWaypoint, 0, &waypointEnvironment, 0);
}

void CSAmmoItemObject::OnSpawn() {
    ++g_nWaypoint_search_gen;
    PickupSpawn spawn = {this, "items/am_pickup.wav"};
    spawn.item->mass = 0;
    spawn.item->movementType = 8;
    StopItem(spawn.item);
    g_serverServices.ServerPrecacheSound(spawn.pickupSound);
    SetupItemModel(this, 10, 0);
    flags |= 0x4000;
    solidType = 1;
    switch (spawnParam) {
    case 6: itemCount = 10; break;
    case 8: itemCount = 6; break;
    case 7: case 10: itemCount = 5; break;
    case 5: case 9: case 11: itemCount = 50; break;
    }
    maxs[2] = 16;
    respawnDelay = 10;
    LinkToWorld();
    LinkItemWaypoint(this);
}

void CSArmorItemObject::OnSpawn() {
    ++g_nWaypoint_search_gen;
    char* name = className;
    {
        SolidPickupSpawn spawn(this);
    }
    itemDef = FindItemDefinitionByClassName(name);
    ApplyItemModel(this, 16, 16);
    LinkToWorld();
    LinkItemWaypoint(this);
}

void CSBaseItemObject::InitializeWorldPlacement() {
    ++g_nWaypoint_search_gen;
    itemDef = FindItemDefinitionByClassName(className);
    if (itemDef)
        LoadItemViewModel(this);
    LinkItemWaypoint(this);
}

void CSBaseItemObject::OnSpawn() {
    ++g_nWaypoint_search_gen;
    mins[0] = mins[1] = mins[2] = -32;
    maxs[0] = maxs[1] = maxs[2] = 32;
    mass = 0;
    movementType = 0;
    angles[0] = angles[1] = angles[2] = 0;
    StopItem(this);
    flags |= 0x4000;
    solidType = 1;
    SetupItemModel(this, 16, 16);
    respawnDelay = 10;
    LinkToWorld();
    LinkItemWaypoint(this);
}

void CSHealthItemObject::OnSpawn() {
    if (g_pServer_game_rules->settings->tactical == 1 &&
        (spawnParam == 4 || !g_cvar_tct_healthitem_in_tactical.integerValue))
        removedOrInvalid = 1;
    ++g_nWaypoint_search_gen;
    mass = 0;
    movementType = 0;
    SetupItemModel(this, 10, 0);
    StopItem(this);
    flags |= 0x4000;
    solidType = 1;
    respawnDelay = 10;
    LinkToWorld();
    LinkItemWaypoint(this);
}

void CSMedicalPackObject::OnSpawn() {
    ++g_nWaypoint_search_gen;
    if (!g_pServer_game_rules->settings->tactical) {
        removedOrInvalid = 1;
        return;
    }
    spawnParam = 0;
    className = "item_medipack";
    SetupItemModel(this, 10, 0);
    mass = 0;
    flags |= 0x4000;
    movementType = 0;
    StopItem(this);
    solidType = 1;
    LinkToWorld();
    LinkItemWaypoint(this);
}

static inline void ApplyFlagModel(CSFlagObject* flag, CItemDef* def) {
    if (!def)
        return;
    CEntity* entity = flag;
    char* model = def->worldModel;
    entity->ServerObjectSetModelByName(model);
}

CSFlagObject::~CSFlagObject() {
    // Inferred: the null definition leaves no model call after inlining.
    // VC6 retains the EH frame and the base destructor cleanup.
    ApplyFlagModel(this, 0);
}

void CSFlagObject::OnSpawn() {
    itemDef = 0;
    if (g_pServer_game_rules->gameType != RulesCTF && g_pServer_game_rules->gameType != RulesAssault) {
        removedOrInvalid = 1;
        return;
    }
    switch (spawnParam) {
    case 34:
        itemDef = FindItemDefinitionByClassName("team_CTF_redflag");
        if (g_pServer_game_rules->gameType == RulesCTF) {
            if (itemDef)
                g_nCtf_red_flag_item_index = itemDef - g_items;
            g_pCtf_red_flag_entity = this;
        } else if (g_pServer_game_rules->gameType == RulesAssault && !g_pAssault_red_flag_entity) {
            if (itemDef)
                g_nAssault_red_flag_item_index = itemDef - g_items;
            g_pAssault_red_flag_entity = this;
        }
        teamNumber = TEAM_RED;
        break;
    case 35:
        itemDef = FindItemDefinitionByClassName("team_CTF_blueflag");
        if (g_pServer_game_rules->gameType == RulesCTF) {
            g_pCtf_blue_flag_entity = this;
            if (itemDef)
                g_nCtf_blue_flag_item_index = itemDef - g_items;
        } else if (g_pServer_game_rules->gameType == RulesAssault && !g_pAssault_blue_flag_entity) {
            g_pAssault_blue_flag_entity = this;
            if (itemDef)
                g_nAssault_blue_flag_item_index = itemDef - g_items;
        }
        teamNumber = TEAM_BLUE;
        break;
    }
    ApplyFlagModel(this, itemDef);
    mins[0] = mins[1] = mins[2] = -16;
    maxs[0] = maxs[1] = maxs[2] = 16;
    mass = 0;
    movementType = 8;
    angles[0] = angles[1] = angles[2] = 0;
    StopItem(this);
    flags |= 0x4000;
    solidType = 1;
    angularVelocity[1] = -130;
    respawnDelay = 10;
    LinkToWorld();
    LinkItemWaypoint(this);
    if (g_pServer_game_rules->gameType == RulesAssault) {
        if (this != g_pAssault_red_flag_entity && this != g_pAssault_blue_flag_entity) {
            solidType = 1;
            serverFlags &= ~1;
            return;
        }
        CtfInitializeTeamFlags(teamNumber);
        if (spawnParam == 35)
            serverFlags |= 1;
    }
}

bool CSFlagObject::Pickup(CEntity* picker) {
    if (!itemDef)
        return false;
    if (picker->entityType == 42)
        return false;
    int picked = g_items[itemDef - g_items].pickup(this, picker);
    int result;
    if (picked)
        result = picked;
    else
        result = 0;
    return result != 0;
}

// Shared inline definition from entity_objects.cpp.
inline void CSBaseItemObject::NotifyPickup(CEntity* picker) {
    IdealEventRecord* event = QueueEvent(&g_Ideal_ai_event_heap, 29, 1, 0.15f, 1, 0, 0, 1024, 256);
    if (event) {
        event->source = picker;
        if (picker) {
            event->sourceNumber = picker->number;
            event->sourceType = picker->entityType;
        }
    }
}

bool CSHealthItemObject::Pickup(CEntity* picker) {
    if (g_serverServices.GameRulesGetCurrentType() == 6 && teamNumber && teamNumber != picker->teamNumber)
        return false;
    if (!itemDef)
        return false;
    if (picker->entityType == 42)
        return false;
    int picked = g_items[itemDef - g_items].pickup(this, picker);
    if (picked) {
        switch (spawnParam) {
        case 1: {
            float delay = g_cvar_i_Respawn_Health.numericValue;
            HideAndScheduleRespawn(delay);
            break;
        }
        case 3: {
            float delay = g_cvar_i_Respawn_Health.numericValue;
            HideAndScheduleRespawn(delay);
            break;
        }
        case 2: {
            float delay = g_cvar_i_Respawn_Health.numericValue;
            HideAndScheduleRespawn(delay);
            break;
        }
        case 4: {
            float delay = g_cvar_i_Respawn_Megalealth.numericValue;
            HideAndScheduleRespawn(delay);
            break;
        }
        }
        NotifyPickup(picker);
    }
    return (bool)picked;
}

bool CSWeaponItemObject::Pickup(CEntity* picker) {
    if (g_serverServices.GameRulesGetCurrentType() == 6 && teamNumber && teamNumber != picker->teamNumber)
        return false;
    if (!itemDef)
        return false;
    if (picker->entityType == 42)
        return false;
    int index = itemDef - g_items;
    if (picker->playerState && g_cvar_sv_weaponstay.integerValue) {
        if (picker->playerState->stats[7] & (1 << index))
            return false;
        return (bool)g_items[index].pickup(this, picker);
    }
    int picked = g_items[index].pickup(this, picker);
    if (picked) {
        if (!_stricmp(g_items[index].className, "weapon_supersonic")) {
            float delay = g_cvar_i_Respawn_Sonic.numericValue;
            HideAndScheduleRespawn(delay);
        } else if (!_stricmp(g_items[index].className, "weapon_rocketlauncher")) {
            float delay = g_cvar_i_Respawn_RLauncher.numericValue;
            HideAndScheduleRespawn(delay);
        } else {
            float delay = g_cvar_i_Respawn_Weapon.numericValue;
            HideAndScheduleRespawn(delay);
        }
        NotifyPickup(picker);
    }
    return (bool)picked;
}
