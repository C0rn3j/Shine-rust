#include "ideal_actor_callbacks.h"
#include "bot_inventory.h"
#include "ideal_event_types.h"
#include "item_types.h"
#include "bot_movement.h"
#include "waypoint_types.h"
#include "waypoint_environment.h"
#include "waypoint_targets.h"
#include "waypoint_hazards.h"
#include "bot_ranges.h"

void __cdecl AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

extern "C" {
extern NetworkCvar g_cvar_w_sonic_shot_size;
extern float g_hudZero[3];
__declspec(dllimport) int __cdecl rand();
void __cdecl WriteIdealTraceLogFileFormatted(CIdealWorld*, const char*, ...);
int __cdecl CountActiveBotWeaponFireActions(char*, CEntity*, CIdealObject*);
double __cdecl sqrt(double);
#pragma intrinsic(sqrt)

void AICallback_Polish1C_Check(CIdealObject* obj, void*, CIdealObject* result) {
    ((CIdealProcedure*)result)->result = 0;
    if (!obj) return;
    CIdealWorld* world = obj->world;
    if (world->path.direct || world->path.stuck) return;
    float attempts = obj->GetIndexedFloat(0);
    if (attempts < 1) attempts = 1;
    else if (attempts > 8) attempts = 8;
    int start = world->path.cursor + 1;
    int end = world->path.cursor + 5;
    if (end > world->path.count) end = world->path.count;
    for (int i = start; i < end; ++i) {
        if (i == world->path.cursor) continue;
        if (i >= 64) break;
        CWaypointTargetDescriptor* desc = &world->path.targets[i];
        if (desc->type != CHANGE_BY_RPOINT || (desc->flags & BotMovement::SkipPolish) ||
            !desc->node || desc->node->poiType == BotMovement::Ladder) continue;
        unsigned char flags = desc->node->envFlags[desc->subIndex];
        if (flags & WaypointEnv::EdgeMask) continue;
        float random = g_aFastRandTable256[g_byFastRandIndex++];
        CWaypointNode* node = desc->node;
        int n = 0;
        int index = (int)(random * node->envPointCount);
        if (index >= node->envPointCount) index = 0;
        while (!(flags & WaypointEnv::EdgeMask) && n < attempts) {
            ++n;
            if (++index >= desc->node->envPointCount) index = 0;
            flags = desc->node->envFlags[index];
        }
        if (flags & WaypointEnv::EdgeLowBit) desc->subIndex = index;
    }
}

void AICallback_SlimPolish_Think(CIdealObject* obj) {
    if (!obj) return;
    obj->nextThink = g_flServer_game_time + 0.5;
    CIdealWorld* world = obj->world;
    CEntity* bot = world->owner;
    if (world->path.stuck || !world->mainObjective) {
        world->actionButtons |= BotMovement::JumpButton;
        return;
    }
    if (HasFirstHurtTrigger(bot->currentWaypoint) &&
        bot->currentWaypoint->triggers[0]->touchDebounceTime > 0) {
        world->AddIdealObjectUniqueEntry(bot->currentWaypoint);
        world->RefreshBotVisibleWaypoints();
        int count = world->visibleCount;
        for (int i = 0; i < count; ++i) {
            CWaypointNode* node = world->visibleNodes[i];
            if (node->hops > 8) break;
            if ((node->contents & WP_TRIGGER_HURT) && IsHurtTriggerName(node->triggers[0]->className) &&
                node->triggers[0]->touchDebounceTime > 0 &&
                !world->AddIdealObjectUniqueEntry(bot->currentWaypoint)) break;
        }
        world->path.stuck = -1;
        world->UpdateBotIdealNavigationAndCombat(world->mainObjective);
    }
}

bool HasEntityActiveWeaponAmmo(CEntity* entity) {
    if (!entity || !entity->playerState) return false;
    CPlayerState* ps = entity->playerState;
    int weapon = ps->stats[Stat::Weapon];
    if (!weapon) return false;
    // The original falls through to later weapon slots when ammo is empty.
    switch (weapon) {
    case WEAPON_MACHINEGUN: if (ps->ammo[Ammo::Bullets] > 0) return true;
    case WEAPON_SHOTGUN: if (ps->ammo[Ammo::Shells] > 0) return true;
    case WEAPON_GRENADE_LAUNCHER: if (ps->ammo[Ammo::Grenades] > 0) return true;
    case WEAPON_RIFLE: if (ps->ammo[Ammo::Slugs] > 0) return true;
    case WEAPON_ROCKET_LAUNCHER: if (ps->ammo[Ammo::Rockets] > 0) return true;
    case WEAPON_HYPERBLASTER: if (ps->ammo[Ammo::Cells] > 0) return true;
    case WEAPON_ELEKTRA: if (ps->ammo[Ammo::Elektra] > 0) return true;
    case WEAPON_SUPERSONIC: {
        float shotSize = g_cvar_w_sonic_shot_size.numericValue;
        if (ps->ammo[Ammo::Cells] >= shotSize) return true;
    }
    }
    return false;
}

unsigned GetEntityUsableWeaponsMask(CEntity* entity) {
    if (!entity) return 0;
    CPlayerState* ps = entity->playerState;
    unsigned mask = ps->stats[Stat::WeaponMask] & ~WeaponBit::Pistol;
    if (!mask) return 0;
    if (ps->ammo[Ammo::Cells] <= 0) mask &= ~WeaponBit::CellWeapons;
    float shotSize = g_cvar_w_sonic_shot_size.numericValue;
    if (ps->ammo[Ammo::Cells] <= shotSize) mask &= ~WeaponBit::Supersonic;
    if (ps->ammo[Ammo::Bullets] <= 0) mask &= ~WeaponBit::MachineGun;
    if (ps->ammo[Ammo::Shells] <= 0) mask &= ~WeaponBit::Shotgun;
    if (ps->ammo[Ammo::Rockets] <= 0) mask &= ~WeaponBit::RocketLauncher;
    if (ps->ammo[Ammo::Grenades] <= 0) mask &= ~WeaponBit::GrenadeLauncher;
    if (ps->ammo[Ammo::Slugs] <= 0) mask &= ~WeaponBit::Rifle;
    if (ps->ammo[Ammo::Elektra] <= 0) mask &= ~WeaponBit::Elektra;
    return mask;
}

float EvaluateBotItemGoalScore(int itemType, CEntity* bot) {
    if (!bot) return 0;
    CPlayerState* ps = bot->playerState;
    float hp = bot->health;
    float score = 0;
    switch (itemType) {
    case Item::MedicalPack:
        if (!ps->autoHealActive) {
            score = 1500;
            if (hp < 75) score += (80 - hp) * 15;
        } else if (hp < 75) score = (80 - hp) * 15 + 700;
        else score = -300;
        break;
    case Item::SmallHealth: case Item::Health: case Item::LargeHealth: case Item::MegaHealth:
        if (hp < 25) score = 200;
        else if (hp < 50) score = 100;
        else if (hp < 75) score = 40;
        else if (hp < 100) score = 105 - hp;
        break;
    case Item::Bullets: score = 200 - ps->ammo[Ammo::Bullets]; break;
    case Item::Shells: score = 50 - ps->ammo[Ammo::Shells]; break;
    case Item::Rockets: score = 50 - ps->ammo[Ammo::Rockets]; break;
    case Item::Grenades: score = 54 - ps->ammo[Ammo::Grenades]; break;
    case Item::Cells: score = 200 - ps->ammo[Ammo::Cells]; break;
    case Item::Slugs: score = 30 - ps->ammo[Ammo::Slugs]; break;
    case Item::ElektraAmmo: score = 200 - ps->ammo[Ammo::Elektra]; break;
    case Item::MachineGun:
        if (!ps->stats[Stat::WeaponMask]) score = 170;
        if (HasWeaponAndAmmo(ps, WeaponBit::HyperBlaster, Ammo::Cells, 40)) score += 10;
        else if (HasWeaponAndAmmo(ps, WeaponBit::GrenadeLauncher, Ammo::Grenades, 5)) score += 10;
        else if (HasWeaponAndAmmo(ps, WeaponBit::RocketLauncher, Ammo::Rockets, 5)) score += 10;
        else if (!(ps->stats[Stat::WeaponMask] & WeaponBit::MachineGun)) score += 140;
        else score += 80 - ps->ammo[Ammo::Bullets];
        break;
    case Item::Shotgun:
        if (!ps->stats[Stat::WeaponMask]) score = 150;
        if (HasWeaponAndAmmo(ps, WeaponBit::HyperBlaster, Ammo::Cells, 40)) score += 10;
        else if (HasWeaponAndAmmo(ps, WeaponBit::GrenadeLauncher, Ammo::Grenades, 5)) score += 10;
        else if (HasWeaponAndAmmo(ps, WeaponBit::RocketLauncher, Ammo::Rockets, 5)) score += 10;
        else if (!(ps->stats[Stat::WeaponMask] & WeaponBit::Shotgun)) score += 160;
        else score += 50 - ps->ammo[Ammo::Shells];
        break;
    case Item::GrenadeLauncher:
        if (!ps->stats[Stat::WeaponMask]) score = 150;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::GrenadeLauncher)) score += 130;
        else score += 55 - ps->ammo[Ammo::Grenades];
        break;
    case Item::Railgun:
        if (!ps->stats[Stat::WeaponMask]) score = 200;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::Rifle)) score += 230;
        else score += 50 - ps->ammo[Ammo::Slugs];
        break;
    case Item::RocketLauncher:
        if (!ps->stats[Stat::WeaponMask]) score = 220;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::RocketLauncher)) score += 180;
        else score += 60 - ps->ammo[Ammo::Rockets];
        break;
    case Item::HyperBlaster:
        if (!ps->stats[Stat::WeaponMask]) score = 220;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::HyperBlaster)) score += 175;
        else score += 200 - ps->ammo[Ammo::Cells];
        break;
    case Item::Supersonic:
        if (!ps->stats[Stat::WeaponMask]) score = 120;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::Supersonic)) score += 150;
        else score += 200 - ps->ammo[Ammo::Cells];
        break;
    case Item::Elektra:
        if (!ps->stats[Stat::WeaponMask]) score = 120;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::Elektra)) score += 750;
        else score += 200 - ps->ammo[Ammo::Elektra];
        break;
    case Item::RedFlag:
        if (ps && ps->persistent[1] == 1) score = 500;
        break;
    case Item::BlueFlag:
        if (ps && ps->persistent[1] == 2) score = 500;
        break;
    case Item::Fatality: case Item::Boomerang: case Item::Protector: case 36:
        score = 500;
        break;
    }
    return score;
}

float EvaluateBotCombatPower(CEntity* bot) {
    if (!bot) return 0;
    CPlayerState* ps = bot->playerState;
    unsigned mask = GetEntityUsableWeaponsMask(bot);
    int bullets = ps->ammo[Ammo::Bullets];
    int shells = ps->ammo[Ammo::Shells];
    int cells = ps->ammo[Ammo::Cells];
    int grenades = ps->ammo[Ammo::Grenades];
    int slugs = ps->ammo[Ammo::Slugs];
    int rockets = ps->ammo[Ammo::Rockets];
    int elektra = ps->ammo[Ammo::Elektra];
    if (!bullets) mask &= ~WeaponBit::MachineGun;
    if (!shells) mask &= ~WeaponBit::Shotgun;
    if (!cells) mask &= ~WeaponBit::CellWeapons;
    if (!grenades) mask &= ~WeaponBit::GrenadeLauncher;
    if (!slugs) mask &= ~WeaponBit::Rifle;
    if (!rockets) mask &= ~WeaponBit::RocketLauncher;
    if (!elektra) mask &= ~WeaponBit::Elektra;
    float score = 100;
    if (mask & WeaponBit::MachineGun) {
        if (bullets < 25) score += bullets * 2;
        else score += 50;
    }
    if (mask & WeaponBit::Shotgun) {
        if (shells < 10) score += shells * 3;
        else score += 30;
    }
    if (mask & WeaponBit::HyperBlaster) {
        if (cells < 100) score += cells;
        else score += 100;
    }
    if (mask & WeaponBit::Supersonic) score += 100;
    if (mask & WeaponBit::GrenadeLauncher) {
        if (grenades < 10) score += grenades * 6;
        else score += 60;
    }
    if (mask & WeaponBit::RocketLauncher) {
        if (rockets < 12) score += rockets * 8;
        else score += 96;
    }
    if (mask & WeaponBit::Rifle) {
        if (slugs < 5) score += slugs * 20;
        else score += 100;
    }
    if (mask & WeaponBit::Elektra) {
        if (elektra < 30) score += elektra * 4;
        else score += 120;
    }
    // The release switches on a weapon index using ownership bits as case labels.
    switch (GetEntityActiveWeaponIndex(bot)) {
    case WeaponBit::MachineGun: if (mask & WeaponBit::MachineGun) score += 50; break;
    case WeaponBit::Shotgun: if (mask & WeaponBit::Shotgun) score += 50; break;
    case WeaponBit::GrenadeLauncher: if (mask & WeaponBit::GrenadeLauncher) score += 80; break;
    case WeaponBit::Rifle: if (mask & WeaponBit::Rifle) score += 120; break;
    case WeaponBit::RocketLauncher: if (mask & WeaponBit::RocketLauncher) score += 120; break;
    // The HyperBlaster case tests rocket launcher ownership.
    case WeaponBit::HyperBlaster: if (mask & WeaponBit::RocketLauncher) score += 100; break;
    case WeaponBit::Supersonic: if (mask & WeaponBit::Supersonic) score += 100; break;
    case WeaponBit::Elektra: if (mask & WeaponBit::Elektra) score += 250; break;
    default: break;
    }
    return score;
}

float GetEnemyEstimatedEffectiveHealth(CIdealObject* state) {
    if (!state) return 0;
    if (!state->key) return 0;
    float health = state->ReadFloat(6);
    float armor = state->ReadFloat(7);
    if (armor > 0) {
        if (armor > health) return health + health;
        return health + armor;
    }
    return health;
}

static inline float PointDistance(float square) {
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return square;
}

float EvaluateEnemyThreatPower(CIdealObject* state, float* delta) {
    if (!state) return 0;
    if (!state->key) return 0;
    float distance = PointDistance(delta[0]*delta[0] + delta[1]*delta[1] + delta[2]*delta[2]);
    int mask = (short)state->GetStorageWord0(1);
    int bullets = (short)state->GetStorageWord1(2);
    int shells = (short)state->GetStorageWord0(2);
    state->GetStorageWord1(3);
    int cells = (short)state->GetStorageWord0(3);
    int slugs = (short)state->GetStorageWord1(4);
    int grenades = (short)state->GetStorageWord0(4);
    int rockets = (short)state->GetStorageWord1(5);
    // The engine reads the same word for rockets and Elektra.
    int elektra = (short)state->GetStorageWord1(5);
    if (!bullets) mask &= ~WeaponBit::MachineGun;
    if (!shells) mask &= ~WeaponBit::Shotgun;
    if (!cells) mask &= ~WeaponBit::CellWeapons;
    if (!grenades) mask &= ~WeaponBit::GrenadeLauncher;
    if (!slugs) mask &= ~WeaponBit::Rifle;
    if (!rockets) mask &= ~WeaponBit::RocketLauncher;
    if (!elektra) mask &= ~WeaponBit::Elektra;
    float score = 100;
    if (mask & WeaponBit::MachineGun) {
        if (bullets < 25) score += bullets * 2;
        else score += 50;
    }
    if (mask & WeaponBit::Shotgun) {
        float factor = 128 / (distance + 128);
        score += shells < 10 ? shells * 3 * factor : 30 * factor;
    }
    if (mask & WeaponBit::HyperBlaster) {
        float factor = 512 / (distance + 512);
        score += cells < 100 ? cells * factor : 100 * factor;
    }
    if (mask & WeaponBit::Supersonic) score += 100;
    if (mask & WeaponBit::GrenadeLauncher) {
        float factor = 200 / (distance + 200);
        if (delta[2] > 0) factor *= 0.5;
        else factor *= 1.2;
        if (grenades < 10) score += grenades * 6 * factor;
        else score += 60 * factor;
    }
    if (mask & WeaponBit::RocketLauncher) {
        float factor = 512 / (distance + 512);
        score += rockets < 12 ? rockets * 8 * factor : 96 * factor;
    }
    if (mask & WeaponBit::Rifle) {
        if (slugs < 3) score += slugs * 30;
        else score += 100;
    }
    if (mask & WeaponBit::Elektra) {
        if (elektra < 30) score += elektra * 4;
        else score += 120;
    }
    switch ((short)state->GetStorageWord1(1)) {
    case WeaponBit::MachineGun: if (mask & WeaponBit::MachineGun) score += 50; break;
    case WeaponBit::Shotgun: if (mask & WeaponBit::Shotgun) score += 50; break;
    case WeaponBit::GrenadeLauncher: if (mask & WeaponBit::GrenadeLauncher) score += 80; break;
    case WeaponBit::Rifle: if (mask & WeaponBit::Rifle) score += 120; break;
    case WeaponBit::RocketLauncher: if (mask & WeaponBit::RocketLauncher) score = (float)(score + 120); break;
    // The HyperBlaster case tests rocket launcher ownership.
    case WeaponBit::HyperBlaster: if (mask & WeaponBit::RocketLauncher) score += 100; break;
    case WeaponBit::Supersonic: if (mask & WeaponBit::Supersonic) score = (float)(score + 100); break;
    case WeaponBit::Elektra: if (mask & WeaponBit::Elektra) score += 250; break;
    default: break;
    }
    return score;
}

void AICallback_R_BaseGetItem(CIdealRule* obj) {
    if (!obj) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)obj->field74;
    if (!op) return;
    CEntity* bot = obj->world->owner;
    if (!bot) return;
    CPlayerState* ps = bot->playerState;
    switch (op->prototype->objectType) {
    case 6: {
        if (!op->target || op->target->entityType != Item::Pickup) return;
        CIdealObject* state = obj->GetCircumstance("C_ItemState", op->target);
        if (state && state->key) {
            float time = state->ReadFloat(1);
            if (time > g_flServer_game_time + 5) op->score -= 1500;
            else if (time > g_flServer_game_time) op->score -= (time + 5 - g_flServer_game_time) * 100;
        }
        float score = EvaluateBotItemGoalScore(op->target->spawnParam, bot);
        op->score += score * (*(float*)&op->args[0] + 1);
        break;
    }
    case 3:
        switch (op->prototype->subtype) {
        case 3:
            if (!op->target || op->target->entityType != Item::Pickup) return;
            switch (op->target->spawnParam) {
            case Item::MachineGun:
                if (HasWeaponAndAmmo(ps, WeaponBit::HyperBlaster, Ammo::Cells, 40)) op->score += 10;
                else if (HasWeaponAndAmmo(ps, WeaponBit::GrenadeLauncher, Ammo::Grenades, 5)) op->score += 10;
                else if (HasWeaponAndAmmo(ps, WeaponBit::RocketLauncher, Ammo::Rockets, 5)) op->score += 10;
                else if (!(ps->stats[Stat::WeaponMask] & WeaponBit::MachineGun)) op->score += 40;
                else op->score += 80 - ps->ammo[Ammo::Bullets];
                break;
            case Item::Shotgun:
                if (HasWeaponAndAmmo(ps, WeaponBit::HyperBlaster, Ammo::Cells, 40)) op->score += 10;
                else if (HasWeaponAndAmmo(ps, WeaponBit::GrenadeLauncher, Ammo::Grenades, 5)) op->score += 10;
                else if (HasWeaponAndAmmo(ps, WeaponBit::RocketLauncher, Ammo::Rockets, 5)) op->score += 10;
                else if (!(ps->stats[Stat::WeaponMask] & WeaponBit::Shotgun)) op->score += 60;
                else op->score += 60 - ps->ammo[Ammo::Shells];
                break;
            case Item::GrenadeLauncher:
                if (HasWeaponAndAmmo(ps, WeaponBit::RocketLauncher, Ammo::Rockets, 5)) op->score += 10;
                else if (!(ps->stats[Stat::WeaponMask] & WeaponBit::GrenadeLauncher)) op->score += 130;
                else op->score += 55 - ps->ammo[Ammo::Grenades];
                break;
            case Item::HyperBlaster:
                if (!(ps->stats[Stat::WeaponMask] & WeaponBit::HyperBlaster)) op->score += 75;
                else op->score += 80 - ps->ammo[Ammo::Cells];
                break;
            }
            break;
        case 1:
            if (!op->target || op->target->entityType != Item::Pickup) return;
            switch (op->target->spawnParam) {
            case Item::Bullets: op->score += 200 - ps->ammo[Ammo::Bullets]; break;
            case Item::Shells: op->score += 100 - ps->ammo[Ammo::Shells]; break;
            case Item::Rockets: op->score += 60 - ps->ammo[Ammo::Rockets]; break;
            case Item::Grenades: op->score += 60 - ps->ammo[Ammo::Grenades]; break;
            case Item::Cells: op->score += (200 - ps->ammo[Ammo::Cells]) * 0.3; break;
            case Item::Slugs: op->score += 100 - ps->ammo[Ammo::Slugs]; break;
            }
            break;
        case 0: {
            if (!op->target || op->target->entityType != Item::Pickup) return;
            CIdealObject* state = obj->GetCircumstance("C_ItemState", op->target);
            if (state && state->key) {
                float time = state->ReadFloat(1);
                if (time > g_flServer_game_time) op->score -= (time - g_flServer_game_time) * 30;
            }
            float hp = bot->health;
            if (hp < 25) op->score += 200;
            else if (hp < 50) op->score += 100;
            else if (hp < 75) op->score += 40;
            else if (hp < 100) op->score += 105 - hp;
            break;
        }
        }
        break;
    case 1:
        switch (op->prototype->subtype) {
        case 2: case 3: {
            if (!ps->stats[Stat::WeaponMask]) op->score -= 120;
            else if (!(ps->stats[Stat::WeaponMask] &
                       (WeaponBit::Rifle | WeaponBit::RocketLauncher | WeaponBit::CellWeapons)))
                op->score -= 20;
            if (ps->stats[Stat::Armor] < 20 && bot->health < 25) op->score -= 100;
            else if (ps->stats[Stat::Armor] >= 50 && bot->health >= 25) op->score += 40;
            else op->score -= 50;
            if (bot->health < 20) op->score -= 100;
            else if (bot->health < 40) op->score -= 20;
            else op->score += 40;
            if (bot->health > 75) op->score += 40;
            if (!op->target) return;
            CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", op->target);
            if (!state || !state->key) return;
            float hp = state->ReadFloat(6);
            if (hp < bot->health) op->score += 40;
            if (hp < 75) {
                switch (op->prototype->subtype) {
                case 3: op->score += 100 - hp;  // Falls through: subtype 3 scores twice.
                case 2: op->score += 100 - hp; break;
                }
            }
            float power = EvaluateBotCombatPower(bot);
            float delta[3];
            // VC6 keeps X on the x87 stack while copying Y and Z as DWORDs.
            float x = state->points[0][0];
            unsigned y = *(unsigned*)&state->points[0][1];
            *(unsigned*)&delta[2] = *(unsigned*)&state->points[0][2];
            *(unsigned*)&delta[1] = y;
            delta[0] = x - bot->origin[0];
            delta[1] = delta[1] - bot->origin[1];
            delta[2] = delta[2] - bot->origin[2];
            float threat = EvaluateEnemyThreatPower(state, delta);
            if (power > threat) op->score = op->score + (power - threat) * 0.1 + 40.0;
            else if (power < threat * 0.8) op->score -= (threat - power) * 0.1 + 40.0;
            break;
        }
        }
        break;
    }
}

void AICallback_R_TakeItem(CIdealObject* obj) {
    if (!obj) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)((CIdealRule*)obj)->field74;
    CEntity* bot = obj->world->owner;
    if (!op) return;
    CIdealObjective* goal = (CIdealObjective*)obj->parent;
    float score = 0;
    CEntity* item = 0;
    if (goal && goal->type == 3) {
        goal->ValidateItem();
        item = (CEntity*)goal->item;
        if (item) {
            float x = bot->origin[0] - item->origin[0];
            float y = bot->origin[1] - item->origin[1];
            float z = bot->origin[2] - item->origin[2];
            float distance = PointDistance(z*z + y*y + x*x);
            if (distance < 1000) {
                score = (1000 - distance) * EvaluateBotItemGoalScore(item->spawnParam, bot) * 0.005;
                if (bot->health < 75 && item->entityType >= 0 && item->entityType <= 4)
                    score *= (100 - bot->health) * 0.1;
            }
        }
    }
    CIdealWorld* world = obj->world;
    if (!world->path.stuck) {
        float bonus;
        if (world->path.direct) bonus = 200;
        else bonus = (world->path.cursor - world->path.count + 64) * 10;
        score += bonus;
    }
    switch (op->prototype->objectType) {
    case 1:
        switch (op->prototype->subtype) {
        case 2: case 3: case 4:
            op->score -= score;
            if (item) {
                if (!bot->playerState->stats[Stat::WeaponMask] &&
                    item->spawnParam >= 13 && item->spawnParam <= 28)
                    op->score -= score;
                if (item->spawnParam >= 0 && item->spawnParam <= 4 && bot->health < 75)
                    op->score -= (75 - bot->health) * score * 0.01;
            }
        }
        break;
    case 2:
        switch (op->prototype->subtype) {
        case 0: case 1: case 2: break;
        default: return;
        }
        // Fall through for these subtypes.
    case 3: op->score = op->score - 200 - score; break;
    case 6: op->score = op->score - 2000 - score; break;
    }
}

static inline bool NearBadPosition(float* point, float* origin) {
    return WithinRadiusZYX(point, origin, 64);
}

// VC6 keeps a separate result for this form of the table-based square root.
static inline float FastVectorLength(float x, float y, float z) {
    float square = z*z + y*y + x*x;
    unsigned& bits = *(unsigned*)&square;
    float value;
    if (!bits) value = 0;
    else {
        bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
               ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
        value = square;
    }
    return value;
}

void AICallback_R_BaseOrgCtrl(CIdealRule* rule) {
    if (!rule) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)rule->field74;
    if (!op) return;
    CEntity* bot = rule->world->owner;
    if (!bot) return;
    CEntity* target = 0;
    CEntity* source = 0;
    if (op->target) target = op->target;
    else if (op->event) {
        IdealEventRecord* event = (IdealEventRecord*)op->event;
        if (event->target) {
            target = event->target;
            source = event->source;
        }
    }
    if (op->prototype->objectType != 6) return;
    if (!target && !source) return;
    if (source && source->entityType == Item::Pickup) target = source;
    if (target->entityType != Item::Pickup || !op->target) return;
    CIdealCircumstance* state = (CIdealCircumstance*)rule->GetCircumstance("C_ItemState", op->target);
    if (!state) return;
    CEntity* item = op->target;
    float x = bot->origin[0] - item->origin[0];
    float y = bot->origin[1] - item->origin[1];
    float z = bot->origin[2] - item->origin[2];
    float distance = FastVectorLength(x, y, z);
    op->score += 100 - distance * 0.03;
    int count = state->pointCount;
    for (int i = 0; i < count; ++i) {
        if (NearBadPosition(state->points[i], rule->world->owner->origin)) {
            op->score -= 400;
            break;
        }
    }
    CWaypointNode* node = item->currentWaypoint;
    if (node && node->hasWater) {
        op->score -= 100;
        if (!bot->inWater) op->score -= 300;
        if (!item->currentWaypoint->navFlags) op->score -= 400;
        if (item->currentWaypoint != bot->currentWaypoint) op->score -= 50;
        if (distance > 100) {
            if (distance > 500) distance = 500;
            op->score -= (distance - 100) * 10;
        }
    }
}

void AICallback_R_Fighting_Control(CIdealObject* obj) {
    if (!obj) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)((CIdealRule*)obj)->field74;
    if (!op) return;
    CEntity* bot = obj->world->owner;
    if (!bot) return;
    int type = op->prototype->objectType;
    CEntity* target = op->target;
    switch (type) {
    case 1: break;
    default: return;
    }
    if (!target) return;
    CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", target);
    if (!state || !state->key) return;
    if ((CEntity*)state->ReadDword(8) == bot) op->score += 150;
    op->score += (bot->health - state->ReadFloat(6)) * 4;
    float point[3];
    point[0] = state->points[0][0];
    point[1] = state->points[0][1];
    point[2] = state->points[0][2];
    float x = point[0] - bot->origin[0];
    float y = point[1] - bot->origin[1];
    float z = point[2] - bot->origin[2];
    if (z > 100) op->score -= 150;
    else if (z < -100) op->score += 150;
    float distance = FastVectorLength(x, y, z);
    if (distance > 1000) distance = 1000;
    op->score += (1000 - distance) * 250 * 0.001;
    if ((int)state->lastValue == 1) op->score += 400;
}

void AICallback_R_Landing(CIdealRule* rule) {
    if (!rule) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)rule->field74;
    if (!op) return;
    switch (op->prototype->objectType) {
    case 1:
        switch (op->prototype->subtype) {
        case 1: op->score -= 100; break;
        case 2: case 3: case 4: op->score -= 13000; break;
        }
        break;
    case 2: case 3: case 4: case 5: case 6: op->score -= 16000; break;
    }
}

static inline float NormalizeDirection(float* delta, float* dir) {
    float length = sqrt(delta[0]*delta[0] + delta[1]*delta[1] + delta[2]*delta[2]);
    if (!length) {
        dir[0] = dir[1] = dir[2] = 0;
        return 0;
    }
    float scale = 1.0 / length;
    dir[0] = scale * delta[0];
    dir[1] = scale * delta[1];
    dir[2] = scale * delta[2];
    return length;
}

static inline void GetCombatDirections(CEntity* bot, CEntity* item, float* toItem,
                                       float* toEnemy, float& itemDist, float& enemyDist) {
    float itemDelta[3], enemyDelta[3];
    itemDelta[0] = item->origin[0] - bot->origin[0];
    itemDelta[1] = item->origin[1] - bot->origin[1];
    itemDelta[2] = item->origin[2] - bot->origin[2];
    enemyDelta[0] = bot->enemy->origin[0] - bot->origin[0];
    enemyDelta[1] = bot->enemy->origin[1] - bot->origin[1];
    enemyDelta[2] = bot->enemy->origin[2] - bot->origin[2];
    enemyDist = NormalizeDirection(enemyDelta, toEnemy);
    itemDist = NormalizeDirection(itemDelta, toItem);
}

void AICallback_R_FightingEvas(CIdealRule* rule) {
    if (!rule) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)rule->field74;
    if (!op) return;
    CEntity* bot = rule->world->owner;
    if (!bot) return;
    CPlayerState* ps = bot->playerState;
    switch (op->prototype->objectType) {
    // VC6 folds cases 1, 3, 5 and 9. Case 2 has a separate jump target.
    case 1: op->score -= 1000; break;
    case 2: op->score = (float)(op->score - 1000); break;
    case 3: case 5: case 9: op->score -= 1000; break;
    case 6:
        op->score -= 100;
        if (bot->enemy) {
            CIdealCircumstance* state = (CIdealCircumstance*)rule->GetCircumstance("C_EnemyState", bot->enemy);
            if (state && op->target && state->key) {
                int visible = (int)state->lastValue;
                float time = state->ReadFloat(11);
                if (visible == 1 || g_flServer_game_time - time > 3) {
                    float toItem[3], toEnemy[3], itemDist, enemyDist;
                    GetCombatDirections(bot, op->target, toItem, toEnemy, itemDist, enemyDist);
                    if (enemyDist > itemDist * 0.7) return;
                    float dot = toEnemy[0]*toItem[0] + toEnemy[1]*toItem[1] + toEnemy[2]*toItem[2];
                    op->score -= dot * 100;
                }
            }
        }
        if (!op->target || op->target->entityType != Item::Pickup) return;
        switch (op->target->spawnParam) {
        case Item::HyperBlaster: case Item::Supersonic: case Item::Elektra:
        case Item::MachineGun: case Item::Shotgun: case Item::GrenadeLauncher:
        case Item::RocketLauncher: case Item::Railgun:
            if (!ps->stats[Stat::WeaponMask]) op->score += 250;
            break;
        case Item::MedicalPack:
            if (!ps->autoHealActive) {
                op->score += 100;
                if (bot->health < 50) op->score += 50;
                if (bot->health < 25) op->score += 10;
            }
            break;
        case Item::SmallHealth: case Item::Health: case Item::LargeHealth: case Item::MegaHealth:
            if (bot->health < 25) op->score += 200;
            else if (bot->health < 50) op->score += 100;
            break;
        }
    }
}

void AICallback_R_FightingPros(CIdealRule* rule) {
    if (!rule) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)rule->field74;
    if (!op) return;
    CEntity* bot = rule->world->owner;
    if (!bot) return;
    switch (op->prototype->objectType) {
    case 1: case 2: case 3: case 5: case 9:
        op->score -= 1000;
        return;
    case 6:
        op->score -= 1000;
        float score = 0;
        if (op->target) score = EvaluateBotItemGoalScore(op->target->spawnParam, bot);
        if (!bot->enemy) return;
        CIdealCircumstance* state = (CIdealCircumstance*)rule->GetCircumstance("C_EnemyState", bot->enemy);
        if (!state || !op->target || !state->key) return;
        int visible = (int)state->lastValue;
        float time = state->ReadFloat(11);
        if (visible != 1 && g_flServer_game_time - time <= 3) {
            op->score -= 300;
            return;
        }
        float toItem[3], toEnemy[3], itemDist, enemyDist;
        GetCombatDirections(bot, op->target, toItem, toEnemy, itemDist, enemyDist);
        if (enemyDist > itemDist * 1.7) return;
        float dot = toEnemy[0]*toItem[0] + toEnemy[1]*toItem[1] + toEnemy[2]*toItem[2];
        op->score += dot * score;
    }
}

void AICallback_R_FightingDuel(CIdealRule* rule) {
    if (!rule) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)rule->field74;
    if (!op) return;
    CEntity* bot = rule->world->owner;
    if (!bot) return;
    switch (op->prototype->objectType) {
    case 1: case 2: case 3: case 5: case 9:
        op->score -= 1000;
        return;
    case 6:
        op->score -= 500;
        if (!bot->enemy) return;
        CIdealCircumstance* state = (CIdealCircumstance*)rule->GetCircumstance("C_EnemyState", bot->enemy);
        if (!state || !op->target || !state->key) return;
        int visible = (int)state->lastValue;
        float time = state->ReadFloat(11);
        if (visible != 1 && g_flServer_game_time - time <= 3) {
            op->score -= 200;
            return;
        }
        float toItem[3], toEnemy[3], itemDist, enemyDist;
        GetCombatDirections(bot, op->target, toItem, toEnemy, itemDist, enemyDist);
        if (enemyDist > itemDist * 2.2 && itemDist > 100) return;
        float dot = toEnemy[0]*toItem[0] + toEnemy[1]*toItem[1] + toEnemy[2]*toItem[2];
        op->score += (1 - dot * dot) * 200;
    }
}

void AICallback_S_Respawn(CIdealObject* obj, void*) {
    ShineIntrusiveLink* head = &obj->world->buckets[3];
    for (ShineIntrusiveLink* link = head->next; link != head; ) {
        CIdealObjective* goal = (CIdealObjective*)((char*)link - 0x20);
        link = link->next;
        if ((goal->parentGoal || goal->prevGoal || goal->prevMainGoal) && !goal->deleted) {
            char description[1024];
            goal->FormatDebugDescription(description);
            WriteIdealTraceLogFileFormatted(obj->world, "Respawn: delete object %s\n", description);
            goal->UnlinkAndDestroy();
            link = head->next;
        }
    }
    obj->world->ResetIdealOperationPool();
    obj->world->actionButtons |= BotMovement::AttackButton;
}

void AICallback_S_TakeItem(CIdealObject* obj) {
    if (!obj) return;
    if (obj->key) {
        CEntity* attached = g_ppServer_entities[obj->entityIndex];
        if (!attached || attached->uniqueId != obj->attachedId || attached->removedOrInvalid)
            obj->key = 0;
    }
    CEntity* item = ((CIdealSentence*)obj)->operation->target;
    if (!item || (item->entityType != Item::Pickup && item->entityType != Item::GenericFlag)) return;
    CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_ItemState", item);
    if (!state || !state->key) return;
    float origin[3];
    CEntity* bot = obj->world->owner;
    origin[0] = bot->origin[0];
    origin[1] = bot->origin[1];
    origin[2] = bot->origin[2];
    int count = state->pointCount;
    for (int i = 0; i < count; ++i) {
        float x = state->points[i][0] - origin[0];
        float y = state->points[i][1] - origin[1];
        float z = state->points[i][2] - origin[2];
        float distance = FastVectorLength(x, y, z);
        if (distance < 64) return;
    }
    state->WriteFloat(3, g_flServer_game_time);
    CIdealObjective* goal = obj->world->AIFindOrCreateObjective("OB_TakeItem", 1, 2, 0);
    if (!goal) return;
    CIdealObject* parent = obj->LookupIdealObjectInBucket("OB_FindItem", 0, 3, true);
    goal->item = item;
    goal->moveTo = MOVE_TO_TARGITEM;
    goal->time = g_flServer_game_time + 30;
    goal->parentGoal = parent;
}

void AICallback_S_UpdateItem(CIdealObject* obj, void* data) {
    IdealEventRecord* event = (IdealEventRecord*)data;
    if (!event) return;
    CEntity* item = event->target;
    if (!item || (event->targetType != Item::Pickup && item->entityType != Item::GenericFlag)) return;
    CIdealObject* state = obj->GetCircumstance("C_ItemState", item);
    if (!state || event->type != AI_EVT_ITEM_ACTION) return;
    switch (event->subtype) {
    case IdealEvent::ItemBorn:
        state->WriteFloat(1, g_flServer_game_time);
        break;
    case IdealEvent::ItemTake:
        state->WriteFloat(0, g_flServer_game_time);
        state->WriteFloat(1, item->nextThinkTime);
        break;
    case IdealEvent::ItemDrop:
        state->WriteFloat(1, g_flServer_game_time);
        break;
    case IdealEvent::ItemDead:
        state->UnlinkAndDestroy();
        break;
    }
}

void InitializeBotIdealDefaultStorage(CIdealCircumstance* state) {
    if (!state) return;
    state->WriteFloat(0, g_flServer_game_time);
    state->SetStorageWord1(1, 1);
    state->SetStorageWord0(1, 1);
    state->SetStorageWord1(2, 0);
    state->SetStorageWord0(2, 0);
    state->SetStorageWord1(3, 0);
    state->SetStorageWord0(3, 0);
    state->SetStorageWord1(4, 0);
    state->SetStorageWord0(4, 0);
    state->SetStorageWord1(5, 0);
    state->WriteFloat(6, 100);
    state->WriteFloat(7, 0);
    state->WriteDword(8, 0);
    state->WriteDword(9, 0);
    state->WriteDword(10, 0);
    state->WriteFloat(11, g_flServer_game_time);
    state->lastValue = 0;
    state->WriteFloat(12, 0);
    state->points[1][0] = g_hudZero[0];
    state->points[1][1] = g_hudZero[1];
    state->points[1][2] = g_hudZero[2];
}

static inline void ArchiveEnemyPosition(CIdealCircumstance* state) {
    state->points[2][0] = state->points[0][0];
    state->points[2][1] = state->points[0][1];
    state->points[2][2] = state->points[0][2];
    float time = state->ReadFloat(11);
    state->WriteFloat(19, time);
}

void TryRecordEnemyEventPosition(float* center, CIdealCircumstance* state, float time) {
    int skill = state->world->GetIndexedClampedDigitFromAIString(1);
    float roll = (rand() & 0x7fff) * (1.0f / 32767);
    if (roll * 10 > 9.5 - skill * 0.8) {
        float archived = state->ReadFloat(19);
        if (g_flServer_game_time - archived >= 0.1)
            ArchiveEnemyPosition(state);
        state->points[0][0] = center[0];
        state->points[0][1] = center[1];
        state->points[0][2] = center[2];
        state->WriteFloat(11, time);
    }
}

void RecordEnemyOriginSample(float* origin, CIdealCircumstance* state) {
    float archived = state->ReadFloat(19);
    if (g_flServer_game_time - archived >= 0.2)
        ArchiveEnemyPosition(state);
    state->points[0][0] = origin[0];
    state->points[0][1] = origin[1];
    state->points[0][2] = origin[2];
    state->WriteFloat(11, g_flServer_game_time);
}

// The attack callback passes the aim dot product and a visibility flag.
// The original threshold test ignores the flag.
bool CheckDistanceWithinSkillThreshold(float distance, float dot, int) {
    if (distance < 64) return true;
    if (distance < 128 && dot > 0) return true;
    float square = distance * distance;
    if (square > 4000000) square = 4000000;
    float threshold = (square - 16384) * 0.0000002;
    if (threshold < dot) return true;
    return false;
}

static inline float NormalizeAimDirection(float* dir) {
    float length = PointDistance(dir[2]*dir[2] + dir[1]*dir[1] + dir[0]*dir[0]);
    if (!length) return 0;
    float scale = 1.0f / length;
    dir[0] *= scale;
    dir[1] *= scale;
    dir[2] *= scale;
    return length;
}

void AICallback_S_CheckAttack(CIdealObject* obj, int data) {
    IdealEventRecord* event = (IdealEventRecord*)data;
    if (!event || event->type != AI_EVT_FIRE) return;
    CEntity* attacker = event->target;
    CEntity* bot = obj->world->owner;
    if (attacker == bot || !attacker) return;
    CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", attacker);
    if (!state || !state->key) return;
    float angles[3], forward[3], right[3], up[3], dir[3];
    angles[0] = attacker->playerState->viewAngles[0];
    angles[1] = attacker->playerState->viewAngles[1];
    angles[2] = attacker->playerState->viewAngles[2];
    AnglesToForwardRightUpVectors(angles, forward, right, up);
    dir[0] = bot->origin[0] - event->center[0];
    dir[1] = bot->origin[1] - event->center[1];
    dir[2] = bot->origin[2] - event->center[2];
    float distance = NormalizeAimDirection(dir);
    float dot = dir[0]*forward[0] + dir[1]*forward[1] + dir[2]*forward[2];
    int visible = (int)state->lastValue;
    if (CheckDistanceWithinSkillThreshold(distance, dot, visible)) {
        state->WriteDword(8, (unsigned)bot);
        if (state->ReadFloat(13) < g_flServer_game_time) {
            state->WriteFloat(13, g_flServer_game_time);
            CIdealWorld* world = obj->world;
            IdealEventRecord* queued = world->owner->QueueEvent(&world->eventHeap, 27, 1, 0.2f,
                                                                0.08f, 2, 0, 1024, 256);
            if (queued) {
                queued->target = attacker;
                queued->targetNumber = attacker->number;
            }
        }
        return;
    }
    CIdealObject* head = obj->BuildCircumstanceChain("C_EnemyState");
    if (!head || !head->key) return;
    for (CIdealCircumstance* other = (CIdealCircumstance*)head; other;
         other = (CIdealCircumstance*)other->chain) {
        if (other->key) {
            CEntity* attached = g_ppServer_entities[other->entityIndex];
            if (!attached || attached->uniqueId != other->attachedId || attached->removedOrInvalid)
                other->key = 0;
        }
        CEntity* target = (CEntity*)other->key;
        if (target == bot || target == attacker) continue;
        float time = other->ReadFloat(11);
        if (g_flServer_game_time - time < 10) {
            float point[3];
            point[0] = other->points[0][0];
            point[1] = other->points[0][1];
            point[2] = other->points[0][2];
            dir[0] = point[0] - event->center[0];
            dir[1] = point[1] - event->center[1];
            dir[2] = point[2] - event->center[2];
            distance = NormalizeAimDirection(dir);
            dot = dir[0]*forward[0] + dir[1]*forward[1] + dir[2]*forward[2];
            if (CheckDistanceWithinSkillThreshold(distance, dot, visible && (int)other->lastValue)) {
                other->WriteFloat(13, g_flServer_game_time);
                other->WriteDword(8, (unsigned)attacker);
                state->WriteFloat(13, g_flServer_game_time);
                state->WriteDword(8, other->key);
            }
        }
    }
}

void AICallback_S_Landing(CIdealSentence* sentence) {
    CIdealObjective* goal = sentence->world->AIFindOrCreateObjective("OB_Landing", 1, 2, 0);
    if (!goal) return;
    goal->item = 0;
    goal->moveTo = MOVE_TO_TARG_POI;
    goal->time = g_flServer_game_time + 20;
}

void AICallback_S_Walk(CIdealSentence* sentence) {
    CIdealObjective* goal = sentence->world->AIFindOrCreateObjective("OB_Walk", 1, 2, 0);
    if (!goal) return;
    CIdealOperationEntry* op = sentence->operation;
    if (op && op->source && op->source->type == 3) goal->parentGoal = op->source;
    goal->item = 0;
    goal->moveTo = MOVE_TO_TARG_POI;
    goal->time = g_flServer_game_time + 15;
}

void AICallback_S_BeginNewFighting(CIdealObject* obj, void*) {
    CIdealSentence* sentence = (CIdealSentence*)obj;
    if (!sentence || !sentence->operation) return;
    CEntity* enemy = sentence->operation->target;
    if (!enemy) return;
    CIdealObjective* goal = (CIdealObjective*)obj->LookupIdealObjectInBucket("OB_Fighting", 0, 3, true);
    if (goal) {
        if (goal->enemy == enemy) return;
    } else {
        goal = obj->world->AIFindOrCreateObjective("OB_Fighting", 1, 0, 0);
        if (!goal) return;
    }
    CIdealOperationEntry* op = sentence->operation;
    if (op && op->source && op->source->type == 3) goal->parentGoal = op->source;
    goal->enemy = enemy;
    goal->moveTo = MOVE_TO_TARG_POI;
    goal->time = g_flServer_game_time + 35;
    goal->SetStorageDword(1, (int)(g_flServer_game_time * 10 - 2));
    goal->ScheduleNextThink(g_flServer_game_time + 0.1);
}

static inline void RequestFire(CIdealObject* obj, CEntity* enemy, CIdealObject* parent, int weapon) {
    char* name;
    switch (weapon) {
    case WEAPON_MACHINEGUN:       name = "OB_MACHINEGUN_Fire"; break;
    case WEAPON_SHOTGUN:          name = "OB_SHOTGUN_Fire"; break;
    case WEAPON_RIFLE:            name = "OB_RIFLE_Fire"; break;
    case WEAPON_HYPERBLASTER:     name = "OB_HYPERBLASTER_Fire"; break;
    case WEAPON_GRENADE_LAUNCHER: name = "OB_GLAUNCHER_Fire"; break;
    case WEAPON_ROCKET_LAUNCHER:  name = "OB_RLAUNCHER_Fire"; break;
    case WEAPON_SUPERSONIC:       name = "OB_SUPERSONIC_Fire"; break;
    case WEAPON_ELEKTRA:          name = "OB_ELEKTRA_Fire"; break;
    default: name = "OB_PISTOL_Fire"; break;
    }
    CountActiveBotWeaponFireActions(name, enemy, obj);
    CIdealObjective* goal = obj->world->AIFindOrCreateObjective(name, 1, 0, parent);
    if (goal) goal->enemy = enemy;
}

static inline void SelectWeapon(CIdealSentence* sentence) {
    sentence->world->actionButtons = BotMovement::AddCombatWeaponRequest(
        sentence->world->actionButtons, sentence->operation->args[1]);
}

void AICallback_S_DuringSooting(CIdealObject* obj) {
    CIdealSentence* sentence = (CIdealSentence*)obj;
    CIdealOperationEntry* op = sentence->operation;
    CEntity* enemy = op->target;
    if (!enemy || !op) return;
    CIdealObject* parent = op->source;
    if (parent && parent->type == 3) RequestFire(obj, enemy, parent, op->args[1]);
    SelectWeapon(sentence);
}

void AICallback_S_NewLowFighting(CIdealObject* obj) {
    CIdealSentence* sentence = (CIdealSentence*)obj;
    CIdealOperationEntry* op = sentence->operation;
    CEntity* enemy = op->target;
    if (!enemy || !op || !op->args[2]) return;
    CIdealObject* parent = op->source;
    CIdealObjective* goal = obj->world->AIFindOrCreateObjective((char*)op->args[2], 1, 2, parent);
    if (!goal) return;
    if (sentence->operation->source && sentence->operation->source->type == 3) {
        goal->parentGoal = parent;
        RequestFire(obj, enemy, parent, sentence->operation->args[1]);
    }
    SelectWeapon(sentence);
    goal->enemy = enemy;
    goal->moveTo = MOVE_TO_TARG_POI;
    goal->time = g_flServer_game_time + 35;
    CEntity* bot = obj->world->owner;
    float origin[3];
    origin[0] = bot->origin[0];
    origin[1] = bot->origin[1];
    origin[2] = bot->origin[2];
    CIdealCircumstance* state = (CIdealCircumstance*)(parent
        ? parent->GetCircumstance("C_EnemyState", enemy)
        : goal->GetCircumstance("C_EnemyState", enemy));
    float distance = 700;
    if (state) {
        float point[3];
        point[0] = state->points[0][0];
        point[1] = state->points[0][1];
        point[2] = state->points[0][2];
        float x = point[0] - origin[0];
        float y = point[1] - origin[1];
        float z = point[2] - origin[2];
        distance = FastVectorLength(x, y, z);
        if (distance < 100) distance = 100;
    }
    goal->value = distance;
}

void AICallback_S_UseMedipack(CIdealObject* obj) {
    obj->world->actionButtons |= BotMovement::MedipackButton;
}
}
