#include "ai_weapon_helpers.h"
#include "game_flags.h"
#include "bot_pickup_score.h"
#include "entity_motion_flags.h"
#include "item_types.h"
#include "bot_inventory.h"

extern "C" {
unsigned __cdecl GetEntityUsableWeaponsMask(CEntity*);
extern NetworkCvar g_cvar_w_sonic_shot_size;

static inline float TimeWithoutWeapon(CIdealObject* obj, CEntity* owner, float maximum) {
    CIdealObject* state = obj->GetCircumstance("C_EnemyState", owner);
    float time = g_flServer_game_time;
    if (state) time = state->ReadFloat(0);
    time = g_flServer_game_time - time;
    if (time < 0) time = 0;
    else if (time > maximum) time = maximum;
    return time;
}

float ScoreBotItemGoalVariantD(int type, CEntity* owner, CIdealObject* obj, CEntity* item) {
    if (!owner) return 0;
    if (!CheckEntityNeedsItemOrAmmo(type, owner)) return -2000;
    float health = owner->health;
    CPlayerState* ps = owner->playerState;
    float score = 0;
    unsigned usable = GetEntityUsableWeaponsMask(owner);
    switch (type) {
    case Item::MedicalPack:
        if (!ps->autoHealActive) {
            score = 1500;
            if (health < 75) score += (80 - health) * 15;
        } else if (health < 75) score = (80 - health) * 15 + 700;
        else score = -100;
        break;
    case Item::SmallHealth: case Item::Health: case Item::LargeHealth:
        if (health < 25) score += 200;
        if (health < 100) score = score + (100 - health) * 2.5 + 100;
        else score -= 100;
        break;
    case Item::MegaHealth:
        if (health < 25) score += 400;
        if (health < 200) score += (250 - health) * 2.5;
        else score -= 100;
        break;
    // The local bonuses in cases 7 and 10 keep VC6 from merging those paths
    // with the shared ammunition adjustment for cases 6 and 8.
    case Item::Bullets:
        score = (200 - ps->ammo[Ammo::Bullets]) * 0.25;
        if (ps->stats[Stat::WeaponMask] & WeaponBit::MachineGun) {
            score *= 4;
            if (!usable) score += 320;
        }
        break;
    case Item::Shells:
        score = 50 - ps->ammo[Ammo::Shells];
        if (ps->stats[Stat::WeaponMask] & WeaponBit::Shotgun) {
            score *= 1.5;
            if (!usable) score += 120;
        } else score *= 0.4;
        break;
    case Item::Rockets:
        if (ps->ammo[Ammo::Rockets] < 20) score = (71 - ps->ammo[Ammo::Rockets]) * 10;
        else score = (50 - ps->ammo[Ammo::Rockets]) * 5;
        if (ps->stats[Stat::WeaponMask] & WeaponBit::RocketLauncher) {
            score *= 1.5;
            if (!usable) {
                float adjusted = score + 320;
                score = adjusted;
            }
            break;
        }
        score *= 0.4;
        break;
    case Item::Grenades:
        if (ps->ammo[Ammo::Grenades] < 20) score = 170 - ps->ammo[Ammo::Grenades] * 3;
        else score = 54 - ps->ammo[Ammo::Grenades];
        if (ps->stats[Stat::WeaponMask] & WeaponBit::GrenadeLauncher) {
            score *= 1.5;
            if (!usable) score += 120;
            break;
        }
        score *= 0.4;
        break;
    case Item::Cells:
        if (ps->ammo[Ammo::Cells] < (double)g_cvar_w_sonic_shot_size.numericValue)
            score = 500;
        else score = (200 - ps->ammo[Ammo::Cells]) * 6;
        if (ps->stats[Stat::WeaponMask] & WeaponBit::CellWeapons) {
            score *= 5.2;
            if (!usable) score += 720;
        } else score *= 0.65;
        break;
    case Item::Slugs:
        score = (40 - ps->ammo[Ammo::Slugs]) * 4;
        if (ps->stats[Stat::WeaponMask] & WeaponBit::Rifle) {
            score *= 1.5;
            if (!usable) {
                float adjusted = score + 120;
                score = adjusted;
            }
            break;
        }
        score *= 0.3;
        break;
    case Item::ElektraAmmo:
        score = (200 - ps->ammo[Ammo::Elektra]) * 1.4;
        if (ps->stats[Stat::WeaponMask] & WeaponBit::Elektra) {
            score *= 1.5;
            if (!usable) score += 300;
        }
        break;
    case Item::MachineGun:
        if (!usable) score += 480;
        if (HasWeaponAndAmmo(ps, WeaponBit::HyperBlaster, Ammo::Cells, 40)) score -= 10;
        else if (HasWeaponAndAmmo(ps, WeaponBit::GrenadeLauncher, Ammo::Grenades, 10))
            score -= 20;
        else if (HasWeaponAndAmmo(ps, WeaponBit::RocketLauncher, Ammo::Rockets, 5))
            score -= 10;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::MachineGun)) score += 110;
        score += 100 - ps->ammo[Ammo::Bullets];
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::Rifle)) score += 30;
        break;
    case Item::Shotgun:
        if (!usable) score += 300;
        if (HasWeaponAndAmmo(ps, WeaponBit::HyperBlaster, Ammo::Cells, 40)) score += 10;
        else if (HasWeaponAndAmmo(ps, WeaponBit::GrenadeLauncher, Ammo::Grenades, 5))
            score += 10;
        else if (HasWeaponAndAmmo(ps, WeaponBit::RocketLauncher, Ammo::Rockets, 5))
            score += 10;
        else if (!(ps->stats[Stat::WeaponMask] & WeaponBit::Shotgun)) score += 60;
        else score += 40 - ps->ammo[Ammo::Shells];
        break;
    case Item::GrenadeLauncher:
        if (!usable) score += 220;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::GrenadeLauncher)) {
            score += 150;
            score += TimeWithoutWeapon(obj, owner, 25) * 40;
        } else score += (50 - ps->ammo[Ammo::Grenades]) * 4;
        break;
    case Item::Railgun:
        if (!usable) score += 700;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::Rifle)) score += 230;
        else score += 50 - ps->ammo[Ammo::Slugs];
        break;
    case Item::RocketLauncher:
        if (!usable) score += 1200;
        if (usable & WeaponBit::RocketLauncher) score += 200;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::RocketLauncher)) {
            score += 480;
            score += TimeWithoutWeapon(obj, owner, 70) * 100;
        } else score += (50 - ps->ammo[Ammo::Rockets]) * 4;
        break;
    case Item::HyperBlaster:
        if (!usable) score += 2000;
        if (usable & WeaponBit::HyperBlaster) score += 400;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::HyperBlaster)) {
            score += 580;
            score += TimeWithoutWeapon(obj, owner, 70) * 100;
        } else score += (200 - ps->ammo[Ammo::Cells]) * 2;
        break;
    case Item::Supersonic:
        if (!usable) score += 2600;
        if (usable & WeaponBit::Supersonic) score += 400;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::Supersonic)) {
            score += 780;
            score += TimeWithoutWeapon(obj, owner, 70) * 100;
        } else if (ps->ammo[Ammo::Cells] < (double)g_cvar_w_sonic_shot_size.numericValue) score += 800;
        else score += (200 - ps->ammo[Ammo::Cells]) * 2;
        break;
    case Item::Elektra:
        if (!usable) score += 900;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::Elektra)) score += 230;
        else score += (200 - ps->ammo[Ammo::Elektra]) * 1.4;
        break;
    case Item::CombatArmor: case Item::BodyArmor:
        if (owner->health < 100 && ps->stats[Stat::Armor] < 180) score += (100 - owner->health) * 10;
        if (ps->stats[Stat::Armor] < 200) score += (200 - ps->stats[Stat::Armor]) * 10;
        if (ps->stats[Stat::Armor] < 200 &&
            ((ps->stats[Stat::WeaponMask] & WeaponBit::RocketLauncher) || ps->ammo[Ammo::Rockets] > 0))
            score += (200 - ps->stats[Stat::Armor]) * 10;
        break;
    case Item::RedFlag:
        if (owner->playerState && owner->playerState->persistent[1] == 1) score += 500;
        break;
    case Item::BlueFlag:
        if (owner->playerState && owner->playerState->persistent[1] == 2) score += 500;
        break;
    case Item::Fatality:
        score += 500;
        break;
    case Item::Boomerang:
        score += 500;
        break;
    case Item::Protector:
        score += 500;
        break;
    case 36:
        score += 500;
        break;
    }

    if (item && (item->spawnFlags & DROPPED_ITEM)) {
        if (item->flags & EntityMotion::Grounded) {
            score *= 1.7;
            if ((item->spawnParam == Item::HyperBlaster || item->spawnParam == Item::Supersonic) &&
                ps->ammo[Ammo::Cells] < 150)
                score += 300;
        } else score -= 2900;
    }
    AdjustPickupForWaypoint(score, obj, item, 0.9, 0.025);
    return score;
}

__declspec(dllimport) int __cdecl rand();
__declspec(dllimport) double __cdecl ceil(double);
void __cdecl WriteIdealTraceLogFileFormatted(CIdealWorld*, const char*, ...);
void* __cdecl memcpy(void*, const void*, unsigned);
#pragma intrinsic(memcpy)

// CEntity::Slot60 passes the lifetime and weight as two 32-bit words.
static inline IdealEventRecord* TeamOrder(CEntity* soldier, int subtype) {
    const int duration = 0x3e4ccccd;  // 0.2f
    const int weight = 0x3f800000;    // 1.0f
    return (IdealEventRecord*)soldier->Slot60(19, subtype, duration, weight, 2, 0);
}

static inline IdealEventRecord* QueueDomCommand(CEntity* bot, int subtype) {
    return bot->QueueEvent(&((CSVPIdealBotObject*)bot)->world.eventHeap,
                           19, subtype, 0.2f, 1, 2, 0, 1024, 256);
}

#define DOM_ASSIGN(role, event) { \
    data->args[0] = role; \
    data->Dispatch(3); \
    IdealEventRecord* command = event; \
    if (command) { command->param = role; command->SetTarget(owner); } \
}
#define DOM_TARGET(target, event) { \
    IdealEventRecord* command = event; \
    if (command) { command->SetTarget(owner); command->SetSource(target); } \
}
#define DOM_REMOVE(member) \
    for (int k = 0; k < count; ++k) { \
        if (members[k] == member) { members[k] = 0; --available; break; } \
    }
#define DOM_COPY_MEMBERS \
    CEntity* soldiers[4]; \
    memcpy(soldiers, data->pointers, sizeof(soldiers))

void AICallback_DOM_Commander_Think(CIdealObjective* obj, void*, CIdealProcedure* result) {
    obj->nextThink = g_flServer_game_time + 0.2;
    if (obj->parentGoal->GetStorageDword(1) != 1) return;
    CEntity* owner = obj->world->owner;
    CIdealCircumstance* team = (CIdealCircumstance*)obj->GetCircumstance("C_MyTeam", 0);
    if (team) {
        for (int talk = 0; talk < team->lastValue; ++talk) {
            CEntity* bot = (CEntity*)team->ReadDword(talk);
            if (!bot) continue;
            CIdealObject* state = obj->GetCircumstance("C_EnemyState", bot);
            if (!state || !state->key) continue;
            IdealEventRecord* order = TeamOrder(bot, 20);
            if (order) {
                order->param = owner->number;
                if (obj->parentGoal) order->weight = (int)obj->parentGoal->GetStorageDword(4);
                order->SetTarget(owner);
            }
        }
    }

    CIdealObject* state = obj->GetCircumstance("DOM_C_TeamState", 0);
    if (!state) return;
    CIdealExtendedData* data = state->extended;
    if (!data || !team) return;
    int count = (int)team->lastValue;
    int available = 0;
    CEntity* members[24];
    for (int i = 0; i < count; ++i) {
        CEntity* bot = members[i] = (CEntity*)team->ReadDword(i);
        if (bot) {
            if (bot->entityType != 41) members[i] = 0;
            else ++available;
        }
    }

    {
        // The DLL runs the CTF rounding loop without loading any role weights.
        // DOM never uses the rounded values.
        float quotas[5];
        for (i = 0; i < 5; ++i) quotas[i] = (float)ceil(available * quotas[i]);
    }

    // Keep every point for random patrols and count those outside our control.
    CEntity* points[64];
    CEntity* enemies[64];
    int numPoints = 0;
    int numEnemies = 0;
    CEntity* point = g_pDom_cpoint_list_head;
    int teamNumber = owner->teamNumber;
    for (; point; point = point->targetObject) {
        if (point->teamNumber != teamNumber) enemies[numEnemies++] = point;
        points[numPoints++] = point;
    }
    points[numPoints] = 0;

    // First reuse a soldier already assigned to attack.
    CEntity* attacker = 0;
    data->args[0] = 4;
    data->Dispatch(7);
    if (data->pointers[0]) attacker = (CEntity*)data->pointers[0];
    if (attacker) {
        DOM_REMOVE(attacker);
        data->Dispatch(1);
        if (numEnemies) {
            DOM_ASSIGN(4, TeamOrder(attacker, 32));
        } else {
            DOM_ASSIGN(0, TeamOrder(attacker, 32));
        }
    }

    if (!attacker) {
        if (available <= 0) goto report;
        if (numEnemies) {
            int priority[4] = {2, 0, 1, 3};
            data->args[0] = 4;
            data->Dispatch(2);
            if (data->pointers[0]) {
                attacker = (CEntity*)data->pointers[0];
                CIdealObject* enemy = obj->GetCircumstance("C_EnemyState", attacker);
                if (enemy && enemy->key) {
                    if (enemy->ReadFloat(6) > 0) {
                        DOM_REMOVE(attacker);
                        DOM_ASSIGN(4, QueueDomCommand(attacker, 32));
                        goto attackerReady;
                    } else {
                        DOM_REMOVE(attacker);
                        DOM_ASSIGN(0, QueueDomCommand(attacker, 32));
                    }
                }
            }
            // Pick at most one available soldier per role. The last pick becomes
            // the target for the supporting defenders.
            for (i = 0; i < 4; ++i) {
                data->args[0] = priority[i];
                data->Dispatch(2);
                if (data->pointers[0]) {
                    DOM_COPY_MEMBERS;
                    for (int j = 0; j < 4; ++j) {
                        CEntity* bot = soldiers[j];
                        data->pointers[0] = bot;
                        data->Dispatch(1);
                        if (data->args[2]) continue;
                        CIdealObject* enemy = obj->GetCircumstance("C_EnemyState", bot);
                        if (!enemy || !enemy->key || !enemy->ReadFloat(6)) continue;
                        DOM_REMOVE(bot);
                        DOM_ASSIGN(4, QueueDomCommand(bot, 32));
                        attacker = bot;
                        break;
                    }
                }
            }
attackerReady:;
        } else {
            data->args[0] = 4;
            data->Dispatch(2);
            if (data->pointers[0]) {
                DOM_COPY_MEMBERS;
                for (i = 0; i < 4; ++i) {
                    CEntity* bot = soldiers[i];
                    if (!bot) continue;
                    CIdealObject* enemy = obj->GetCircumstance("C_EnemyState", bot);
                    if (!enemy || !enemy->key) continue;
                    for (int j = 0; j < count; ++j) {
                        if (members[j] != bot) continue;
                        members[j] = 0;
                        --available;
                        DOM_ASSIGN(0, QueueDomCommand(bot, 32));
                        goto nextMember;
                    }
nextMember:;
                }
            }
        }
    }

    // Keep existing defenders with valid targets, then assign support.
    if (attacker) {
        data->args[0] = 2;
        data->Dispatch(7);
        if (data->pointers[0]) {
            DOM_COPY_MEMBERS;
            for (i = 0; i < 4; ++i) {
                CEntity* bot = soldiers[i];
                data->pointers[0] = bot;
                data->Dispatch(1);
                CEntity* target = (CEntity*)data->args[3];
                if (!target) continue;
                CIdealObject* enemy = obj->GetCircumstance("C_EnemyState", target);
                if (!enemy || !enemy->key || target->entityType == 41) continue;
                for (int j = 0; j < count; ++j) {
                    if (members[j] != bot) continue;
                    members[j] = 0;
                    --available;
                    data->pointers[0] = attacker;
                    data->Dispatch(1);
                    DOM_ASSIGN(2, TeamOrder(bot, 32));
                    DOM_TARGET(target, TeamOrder(bot, 36));
                    break;
                }
            }
        }
        data->args[0] = 2;
        data->Dispatch(2);
        if (data->pointers[0]) {
            DOM_COPY_MEMBERS;
            for (i = 0; i < 4; ++i) {
                CEntity* bot = soldiers[i];
                if (!bot) continue;
                for (int j = 0; j < count; ++j) {
                    if (members[j] != bot) continue;
                    members[j] = 0;
                    --available;
                    CIdealObject* enemy = obj->GetCircumstance("C_EnemyState", bot);
                    if (enemy && enemy->key) DOM_TARGET(attacker, QueueDomCommand(bot, 36));
                    break;
                }
            }
        }
    }

    // Reassign patrol destinations before issuing the role order.
    if (available <= 0) goto report;
    data->args[0] = 1;
    data->Dispatch(7);
    if (data->pointers[0]) {
        DOM_COPY_MEMBERS;
        for (i = 0; i < 4; ++i) {
            CEntity* bot = soldiers[i];
            CIdealObject* enemy = obj->GetCircumstance("C_EnemyState", bot);
            if (!enemy || !enemy->key) continue;
            data->pointers[0] = bot;
            data->Dispatch(1);
            if (data->pointers[2] || data->pointers[3]) {
                float fraction = (rand() & 32767) * (1.0f / 32767);
                int index = (int)(fraction * numPoints);
                if (index >= numPoints) index = 0;
                CEntity* dest = points[index];
                if (dest) DOM_TARGET(dest, TeamOrder(bot, 34));
            }
            DOM_ASSIGN(1, TeamOrder(bot, 32));
            DOM_REMOVE(bot);
        }
    }
    data->args[0] = 1;
    data->Dispatch(2);
    if (data->pointers[0]) {
        DOM_COPY_MEMBERS;
        for (i = 0; i < 4; ++i) {
            CEntity* bot = soldiers[i];
            if (!bot) continue;
            for (int j = 0; j < count; ++j) {
                if (members[j] != bot) continue;
                members[j] = 0;
                --available;
                CIdealObject* enemy = obj->GetCircumstance("C_EnemyState", bot);
                if (enemy && enemy->key) {
                    if (enemy->ReadFloat(6) > 0) {
                        DOM_REMOVE(bot);
                        DOM_ASSIGN(1, QueueDomCommand(bot, 32));
                    } else {
                        DOM_REMOVE(bot);
                        DOM_ASSIGN(0, QueueDomCommand(bot, 32));
                    }
                }
                break;
            }
        }
    }

    // Check unassigned soldiers for enough health and strength to defend.
    if (available <= 0) goto report;
    data->args[0] = 0;
    data->Dispatch(2);
    if (data->pointers[0]) {
        DOM_COPY_MEMBERS;
        for (i = 0; i < 4; ++i) {
            CEntity* bot = soldiers[i];
            if (!bot) continue;
            for (int j = 0; j < count; ++j) {
                if (members[j] != bot) continue;
                members[j] = 0;
                --available;
                CIdealObject* enemy = obj->GetCircumstance("C_EnemyState", bot);
                if (enemy && enemy->key) {
                    float health = enemy->ReadFloat(6);
                    float strength = health + enemy->ReadFloat(7);
                    short weapons = enemy->GetStorageWord0(1);
                    weapons &= ~1;
                    if (weapons) strength += 40;
                    if (health > 25 && strength > 70) {
                        DOM_REMOVE(bot);
                        DOM_ASSIGN(2, QueueDomCommand(bot, 32));
                        DOM_TARGET(attacker, QueueDomCommand(bot, 36));
                    }
                }
                break;
            }
        }
    }
    if (available > 0) {
        for (i = 0; i < count; ++i) {
            CEntity* bot = members[i];
            if (!bot) continue;
            data->pointers[0] = bot;
            data->Dispatch(1);
            if (data->args[0] == 1 || data->args[0] == 0) continue;
            CIdealObject* enemy = obj->GetCircumstance("C_EnemyState", bot);
            if (!enemy || !enemy->key || enemy->ReadFloat(6) > 0) continue;
            members[i] = 0;
            DOM_ASSIGN(0, QueueDomCommand(bot, 32));
        }
    }

report:
    result->result = 0;
    int counts[6];
    for (i = 0; i <= 4; ++i) {
        data->args[0] = i;
        data->Dispatch(2);
        int n = 0;
        for (int c = 0; c < 4; ++c) if (data->pointers[c]) ++n;
        counts[i] = n;
    }
    WriteIdealTraceLogFileFormatted(obj->world, "DOM_COMMAND: %i %i %i %i %i\n",
                                    counts[0], counts[1], counts[2], counts[3], counts[4]);
}

#undef DOM_REMOVE
#undef DOM_ASSIGN
#undef DOM_TARGET
#undef DOM_COPY_MEMBERS

} // extern "C"
