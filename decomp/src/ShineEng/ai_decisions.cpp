#include "ideal_classes.h"
#include "entity_client.h"
#include "guard.h"
#include "bot_path.h"
#include "server_services.h"
#include "console_variables.h"
#include "ai_weapon_helpers.h"
#include "bot_movement.h"
#include "waypoint_types.h"
#include "bot_pickup_score.h"
#include "waypoint_ranges.h"
#include "item_spawn_flags.h"
#include "item_types.h"
#include "bot_inventory.h"

extern CReferenceMap g_sBotWaypointGraph;
extern int g_nWaypoint_search_gen;
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

typedef void CombatSelector(CIdealObjective*, int*, int*, int*, int*, int*, int*);

extern "C" {
extern NetworkCvar g_cvar_pl_maxspeed, g_cvar_sv_gravity, g_cvar_w_max_lead_dist;
extern NetworkCvar g_cvar_w_sonic_shot_size, g_cvar_w_pistol_hspread, g_cvar_w_pistol_vspread;
extern NetworkCvar g_cvar_w_shotgun_hspread, g_cvar_w_shotgun_vspread;
bool HasEntityActiveWeaponAmmo(CEntity*);
int __cdecl abs(int);
unsigned __cdecl strlen(const char*);
double __cdecl sqrt(double);
CombatSelector BotSelectCombatWeapons_10075d60, BotSelectCombatWeapons_1007c870;
float ScoreBotItemGoalVariantA(int, CEntity*, CIdealObject*, CEntity*);
float ScoreBotItemGoalVariantB(int, CEntity*, CIdealObject*, CEntity*);
unsigned GetEntityUsableWeaponsMask(CEntity*);
float EvaluateEnemyThreatPower(CIdealObject*, float*);
float GetEnemyEstimatedEffectiveHealth(CIdealObject*);
}
#pragma intrinsic(strlen, fabs, sqrt, abs)

#define COPY3(a,b) (a)[0]=(b)[0]; (a)[1]=(b)[1]; (a)[2]=(b)[2]
#define SUB3(d,a,b) (d)[0]=(a)[0]-(b)[0]; (d)[1]=(a)[1]-(b)[1]; (d)[2]=(a)[2]-(b)[2]
#define DOT(a,b) ((a)[0]*(b)[0] + (a)[1]*(b)[1] + (a)[2]*(b)[2])

static inline float DistanceSquared(float* a, float* b) {
    float v[3];
    SUB3(v,a,b);
    return DOT(v,v);
}

#define GET_STATE(obj, name, entity) ((CIdealCircumstance*)(obj)->GetCircumstance(name, entity))
static inline float ApproxLength(float* v) {
    float square = DOT(v,v);
    unsigned bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return *(float*)&bits;
}

static inline float QuickLength(float* v) {
    float square = DOT(v,v);
    unsigned bits = *(unsigned*)&square;
    if (!bits) return 0;
    *(unsigned*)&square = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return square;
}

static inline float NormalizeApprox(float* v) {
    float length = QuickLength(v);
    if (!length) return 0;
    float scale = 1.0f / length;
    v[0] *= scale;
    v[1] *= scale;
    v[2] *= scale;
    return length;
}

static inline void NormalizeFast(float* v) {
    float square = DOT(v,v);
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    scale *= 1.5f - half * scale * scale;
    if (scale) {
        v[0] *= scale;
        v[1] *= scale;
        v[2] *= scale;
    }
}

#define WAYPOINT_WATER(weight) \
    if (owner->inWater > 0 && node->origin[2] > owner->origin[2] + 40) { \
        float rise = node->origin[2] - (owner->origin[2] + 40); \
        if (rise > 256) rise = 256; \
        node->landingScore += rise * weight; \
    } \
    if (node->hasWater) node->landingScore -= 450; \
    if (node->poiType == BotMovement::Ladder) node->landingScore -= 1000

#define WAYPOINT_HEIGHT \
    float height = (node->origin[2] - owner->origin[2]) * 0.3; \
    if (height > 512) height = 512; \
    else if (height < -512) height = -512

static inline float UnitDirection(float* v, float* unit) {
    float length = sqrt(DOT(v,v));
    if (!length) {
        unit[0] = unit[1] = unit[2] = 0;
        return 0;
    }
    float scale = 1.0 / length;
    unit[0] = v[0] * scale;
    unit[1] = v[1] * scale;
    unit[2] = v[2] * scale;
    return length;
}

#define RULE_CONTEXT \
    if (!rule) return; \
    CIdealOperationEntry* op = (CIdealOperationEntry*)rule->field74; \
    if (!op) return; \
    CEntity* owner = rule->world->owner; \
    if (!owner) return

#define ITEM_DIRECTIONS \
    float toItem[3], toEnemy[3], itemDir[3], enemyDir[3]; \
    SUB3(toItem, op->target->origin, owner->origin); \
    SUB3(toEnemy, owner->enemy->origin, owner->origin); \
    float enemyDistance = UnitDirection(toEnemy, enemyDir); \
    distance = UnitDirection(toItem, itemDir)

#define ITEM_WEIGHT (*(float*)&op->args[0])

#define ADD_CHOICE(label, weapon, rating) \
    if (rating != -1000) { \
        CIdealObject* sentence = obj->GetSentence("S_New" label); \
        if (sentence) { \
            CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry( \
                0, sentence, obj, 2, (CEntity*)obj->enemy, 0, weapon, (int)"OB_Fighting" label, 0); \
            if (op) { \
                op->score = (float)rating; \
                op->child.InsertAfter(&group->child); \
            } \
        } \
    }

#define ADD_CHOICES \
    ADD_CHOICE("Duel", duel, duelScore) \
    ADD_CHOICE("Pros", pros, prosScore) \
    ADD_CHOICE("Evas", evas, evasScore)

extern "C" {

void AICallback_Mario_Fighting_Control_Think(CIdealObjective* obj, void* event) {
    SHINE_GUARD("AIF_OBJ_Mario_Fighting_Control_Think") {
        obj->nextThink = g_flServer_game_time + 0.3;
        CEntity* owner = obj->world->owner;
        CIdealObjective* main = obj->world->mainObjective;
        if (main && ((CIdealObjective*)main->parentGoal) == obj) return;
        if (obj->world->mainObjective && main->parentGoal &&
            ((CIdealObjective*)main->parentGoal)->parentGoal == obj) return;
        SelectBotFightingWeapon(obj, BotSelectCombatWeapons_1007c870);
        CIdealCircumstance* nearEnemies = GET_STATE(obj, "C_Nearst_Enemy", 0);
        if (!nearEnemies || nearEnemies->lastValue <= 0) return;
        CIdealObject* sentence = obj->GetSentence("S_BeginNewFighting");
        if (!sentence) return;
        CIdealOperationEntry* group = obj->world->CreateIdealOperationEntry(event, 0, 0, 5, 0, 0, 0, 0, 0);
        if (!group) return;
        group->world.InsertAfter(&obj->world->pendingOps);
        int skill = obj->world->GetIndexedClampedDigitFromAIString(1);
        for (int i = 0; i < nearEnemies->lastValue; ++i) {
            CEntity* enemy = (CEntity*)nearEnemies->ReadDword(i);
            if (!enemy) continue;
            CIdealCircumstance* state = GET_STATE(obj, "C_EnemyState", enemy);
            if (!state || !state->key) continue;
            int visible = (int)state->lastValue;
            float health = state->ReadFloat(6);
            CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                event, sentence, 0, 5, (CEntity*)nearEnemies->ReadDword(i), 0, 0, 0, 0);
            if (!op) return;
            if (health <= 0) op->score -= 300;
            else if (health <= 25) op->score += (30 - health) * 12;
            if (visible == 1 && health > 0) {
                op->score += 100;
                if (Within3D(owner->origin, state->points[0], 400)) {
                    float z = owner->origin[2] - state->points[0][2];
                    float y = owner->origin[1] - state->points[0][1];
                    float x = owner->origin[0] - state->points[0][0];
                    float falloff = (z*z + y*y + x*x) * 0.0025;
                    op->score += 400 - falloff;
                }
            }
            if (enemy->entityType != 41) op->score += skill * 29 - 100;
            else op->score -= skill * 29 - 100;
            op->child.InsertAfter(&group->child);
        }
    } SHINE_UNGUARD
}

void AICallback_Mario_FindItem_Think(CIdealObjective* obj, void* event, CIdealProcedure* proc) {
    CIdealObjective* self = obj;
    SHINE_GUARD("AIF_OBJ_Mario_FindItem_Think") {
        CIdealCircumstance* nearest = GET_STATE(proc, "C_Nearst_Items", 0);
        CEntity* owner = self->world->owner;
        CIdealObjective* main = self->world->mainObjective;
        if (main && main->parentGoal == obj) {
            proc->result = 0;
            self->nextThink = g_flServer_game_time + 3;
            return;
        }
        float elapsed = g_flServer_game_time - self->GetStorageFloat(0);
        self->SetStorageFloat(0, g_flServer_game_time);
        if (self->world && self->world->mainObjective && self->world->mainObjective->parentGoal) {
            CIdealObject* parent = ((CIdealObjective*)self->world->mainObjective->parentGoal)->parentGoal;
            if (parent && parent == obj) {
                proc->result = 0;
                self->nextThink = g_flServer_game_time + 3;
                return;
            }
        }
        if (owner->health <= 0) {
            proc->result = 0;
            self->nextThink = g_flServer_game_time + 0.1;
            return;
        }
        int count = 0;
        CWaypointNode* start = self->world->owner->currentWaypoint;
        if (nearest && nearest->lastValue >= 0) {
            if (start) {
                self->world->RefreshBotVisibleWaypoints();
                count = self->world->visibleCount;
            }
            float scale = count / 48.0;
            if (scale > 1) scale = (scale - 1) * 0.4 + 1.0;
            if (scale > 2) scale = (scale - 2) * 0.4 + 2.0;
            CIdealObject* take = proc->GetSentence("S_TakeItem");
            CIdealObject* walk = proc->GetSentence("S_Walk");
            float origin[3];
            COPY3(origin, owner->origin);
            CIdealOperationEntry* group = self->world->CreateIdealOperationEntry(event, 0, 0, 2, 0, 0, 0, 0, 0);
            if (group) {
                group->world.InsertAfter(&self->world->pendingOps);
                float strength = owner->health - 50 + (owner->playerState->stats[4] - 50) * 0.4;
                unsigned usable = GetEntityUsableWeaponsMask(owner);
                if (!usable) strength -= 50;
                if ((usable & 32) && owner->health > 40) strength += 50;
                int enemyCount = 0;
                CEntity* enemies[24];
                CIdealCircumstance* states[24];
                float ranges[24];
                CIdealCircumstance* nearby = GET_STATE(proc, "C_Nearst_Enemy", 0);
                if (nearby && nearby->lastValue > 0) {
                    enemyCount = (int)nearby->lastValue;
                    for (int i = 0; i < enemyCount; ++i) {
                        CEntity* enemy = (CEntity*)nearby->ReadDword(i);
                        enemies[i] = enemy;
                        if (!enemy) continue;
                        CIdealCircumstance* state = GET_STATE(proc, "C_EnemyState", enemy);
                        states[i] = state;
                        if (!state) continue;
                        if (!state->key) { states[i] = 0; continue; }
                        float health = state->ReadFloat(6);
                        if (health <= 0) { states[i] = 0; continue; }
                        float delta[3];
                        SUB3(delta, enemy->origin, owner->origin);
                        if (strength > 0) {
                            if (delta[2] < 0) delta[2] *= 0.7;
                        } else if (delta[2] > 0) delta[2] *= 0.7;
                        ranges[i] = QuickLength(delta);
                    }
                }
                for (int n = 0; n < nearest->lastValue; ++n) {
                    float risk = 0;
                    CEntity* item = (CEntity*)nearest->ReadDword(n);
                    CIdealCircumstance* state = GET_STATE(obj, "C_ItemState", item);
                    if (!item || !state || state->key != (int)item) continue;
                    float ready = state->ReadFloat(1);
                    float spawnTime = ready;
                    float point[3];
                    COPY3(point, item->origin);
                    float delta[3];
                    SUB3(delta, point, owner->origin);
                    float distanceToItem = QuickLength(delta);
                    double speed = g_cvar_pl_maxspeed.numericValue;
                    if (spawnTime > (float)(distanceToItem / speed) + g_flServer_game_time + 5)
                        continue;
                    for (int j = 0; j < enemyCount; ++j) {
                        if (!states[j]) continue;
                        float position[3];
                        COPY3(position, states[j]->points[0]);
                        if (!Within3D(point, position, 1024)) continue;
                        float factor = 1;
                        if (owner->enemy == enemies[j]) factor = 2;
                        if ((CEntity*)states[j]->ReadDword(8) == owner) factor += 1;
                        float separation[3];
                        SUB3(separation, point, position);
                        float distance = QuickLength(separation);

                        if (distance < ranges[j]) risk += (double)factor * (1024 - distance) * 0.1;
                        else risk += (double)factor * (1024 - distance) * 0.05;
                    }
                    risk *= strength * 0.01;
                    float weight = 1;
                    for (j = 0; j < state->pointCount; ++j)
                        if (Within3D(state->points[j], origin, 64)) { weight = 0; break; }
                    if (!weight) continue;
                    CIdealOperationEntry* op = self->world->CreateIdealOperationEntry(
                        event, take, obj, 2, (CEntity*)nearest->ReadDword(n), 0, 0, 0, 0);
                    if (!op) continue;
                    op->type = 2;
                    int attempts = (signed char)state->GetStorageByte(4, 3);
                    ITEM_WEIGHT = 0;
                    op->score = -30 * attempts + risk;
                    CWaypointNode* node = op->target->currentWaypoint;
                    if (node) {
                        weight = -(1.0 - scale * 0.4);
                        if (IsHazardousWaypoint(node, 10)) {
                            op->score = node->triggers[0]->touchDebounceTime * -800;
                        } else {
                            float last = state->ReadFloat(3);
                            float age = g_flServer_game_time - last;
                            if (age > 300) age = 300;
                            op->score += age * 2;
                        }
                        if (node->searchGeneration == g_nWaypoint_search_gen) {
                            if (node->origin[2] > owner->origin[2] + 140) {
                                float rise = node->origin[2] - (owner->origin[2] + 140);
                                if (rise > 512) rise = 512;
                                else if (rise < -200) rise = -200;
                                weight += rise * 0.005;
                            }
                            weight += (85 - node->hops) * scale * 0.02;
                        } else {
                            if (owner->origin[2] - 100 > node->origin[2]) {
                                float drop = owner->origin[2] - 100 - node->origin[2];
                                if (drop > 1000) drop = 1000;
                                else if (drop < -200) drop = -200;
                                weight += drop * 0.006;
                            }
                            weight += scale * 0.7;
                        }
                        if ((owner->flags & BotMovement::Grounded) && state->lastValue > 0) {
                            float x = item->origin[0] - owner->origin[0];
                            if (fabs(x) <= 128) {
                                float y = item->origin[1] - owner->origin[1];
                                if (fabs(y) <= 128 && x*x + y*y <= 128*128 &&
                                    abs((int)(item->origin[2] - owner->origin[2])) < 32)
                                    weight *= 5;
                            }
                        }
                        ITEM_WEIGHT = weight;
                        SUB3(delta, point, owner->origin);
                        if (ready > g_flServer_game_time) {
                            float travel = QuickLength(delta) / g_cvar_pl_maxspeed.numericValue;
                            if (ready - (travel + g_flServer_game_time) < 1) {
                                ITEM_WEIGHT += travel * 0.1;
                                op->score += travel * 3;
                            }
                        }
                    }
                    op->child.InsertAfter(&group->child);
                }
                CIdealOperationEntry* op = self->world->CreateIdealOperationEntry(
                    event, walk, obj, 2, 0, 0, 0, 0, 0);
                if (op) {
                    float score = 0;
                    if (elapsed < 0.5) score = (0.55 - elapsed) * 1000.0;
                    else if (elapsed < 6) score = (6 - elapsed) * 9;
                    op->score = score;
                    op->child.InsertAfter(&group->child);
                }
            }
        }
        self->moveTo = MOVE_TO_TARGITEM;
        proc->result = 0;
        self->nextThink = g_flServer_game_time + 4;
    } SHINE_UNGUARD
}

float ScoreBotItemGoalVariantA(int type, CEntity* owner, CIdealObject* obj, CEntity* item) {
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
        } else if (health < 75) score = 700 + (80 - health) * 15;
        else score = -100;
        break;
    case Item::SmallHealth: case Item::Health: case Item::LargeHealth:
        if (health < 25) score = 300;
        if (health < 95) score += (100 - health) * 2.5;
        else score -= 100;
        break;
    case Item::MegaHealth:
        if (health < 25) score = 600;
        if (health < 180) score += (250 - health) * 2.5;
        else score -= 100;
        break;
    case Item::Bullets:
        score = (200 - ps->ammo[Ammo::Bullets]) * 0.25;
        if (ps->stats[Stat::WeaponMask] & WeaponBit::MachineGun) {
            score *= 4;
            if (!usable) score += 100;
        }
        break;
    case Item::Shells:
        score = (50 - ps->ammo[Ammo::Shells]) * 0.5;
        if (ps->stats[Stat::WeaponMask] & WeaponBit::Shotgun) {
            score *= 2;
            if (!usable) score += 100;
        } else score *= 0.5;
        break;
    case Item::Rockets:
        if (ps->ammo[Ammo::Rockets] < 20) score = 170 - ps->ammo[Ammo::Rockets] * 3;
        else score = 60 - ps->ammo[Ammo::Rockets];
        if (ps->stats[Stat::WeaponMask] & WeaponBit::RocketLauncher) {
            score *= 2;
            if (!usable) score += 200;
        } else score *= 0.5;
        break;
    case Item::Grenades: {
        float ammo;
        if (ps->ammo[Ammo::Grenades] < 15) ammo = 170 - ps->ammo[Ammo::Grenades] * 3;
        else ammo = 54 - ps->ammo[Ammo::Grenades];
        if (ps->stats[Stat::WeaponMask] & WeaponBit::GrenadeLauncher) {
            ammo *= 2.5;
            if (!usable) score = 150;
        } else ammo *= 0.5;
        score += ammo;
        break;
    }
    case Item::Cells: {
        float ammo = 200 - ps->ammo[Ammo::Cells];
        if (ps->stats[Stat::WeaponMask] & WeaponBit::CellWeapons) {
            ammo *= 2.5;
            if (!usable) score = 100;
        } else ammo *= 0.5;
        score += ammo;
        break;
    }
    case Item::Slugs: {
        float ammo = (30 - ps->ammo[Ammo::Slugs]) * 3;
        if (ps->stats[Stat::WeaponMask] & WeaponBit::Rifle) {
            ammo *= 2;
            if (!usable) score = 50;
        } else ammo *= 0.7;
        score += ammo;
        break;
    }
    case Item::ElektraAmmo: {
        float ammo = (200 - ps->ammo[Ammo::Elektra]) * 1.4;
        if (ps->stats[Stat::WeaponMask] & WeaponBit::Elektra) {
            ammo *= 1.5;
            if (!usable) score = 100;
        }
        score += ammo;
        break;
    }
    case Item::MachineGun:
        if (!usable) score = 580;
        if (HasWeaponAndAmmo(ps, WeaponBit::HyperBlaster, Ammo::Cells, 80)) score -= 10;
        else if (HasWeaponAndAmmo(ps, WeaponBit::GrenadeLauncher, Ammo::Grenades, 10))
            score -= 20;
        else if (HasWeaponAndAmmo(ps, WeaponBit::RocketLauncher, Ammo::Rockets, 5))
            score -= 10;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::MachineGun)) score += 110;
        score += 100 - ps->ammo[Ammo::Bullets];
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::Rifle)) score += 30;
        break;
    case Item::Shotgun:
        if (!usable) score = 400;
        if (HasWeaponAndAmmo(ps, WeaponBit::HyperBlaster, Ammo::Cells, 40)) score += 10;
        else if (HasWeaponAndAmmo(ps, WeaponBit::GrenadeLauncher, Ammo::Grenades, 5))
            score += 10;
        else if (HasWeaponAndAmmo(ps, WeaponBit::RocketLauncher, Ammo::Rockets, 5))
            score += 10;
        else if (!(ps->stats[Stat::WeaponMask] & WeaponBit::Shotgun)) score += 60;
        else score += 40 - ps->ammo[Ammo::Shells];
        break;
    case Item::GrenadeLauncher:
        if (!usable) score = 2120;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::GrenadeLauncher)) {
            score += 650;
            CIdealCircumstance* enemy = GET_STATE(obj, "C_EnemyState", owner);
            float time = g_flServer_game_time;
            if (enemy) time = enemy->ReadFloat(0);
            float age = g_flServer_game_time - time;
            if (age < 0) age = 0;
            else if (age > 25) age = 25;
            score += age * 240;
        } else score += (50 - ps->ammo[Ammo::Grenades]) * 4;
        break;
    case Item::Railgun:
        if (!usable) score = 700;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::Rifle)) score += 230;
        else score += 50 - ps->ammo[Ammo::Slugs];
        break;
    case Item::RocketLauncher:
        if (!usable) score = 1400;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::RocketLauncher)) score += 180;
        else score += 60 - ps->ammo[Ammo::Rockets];
        break;
    case Item::HyperBlaster:
        if (!usable) score = 650;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::HyperBlaster)) score += 115;
        else score += 160 - ps->ammo[Ammo::Cells];
        break;
    case Item::Supersonic:
        if (!usable) score = 320;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::Supersonic)) score += 150;
        else score += 200 - ps->ammo[Ammo::Cells];
        break;
    case Item::Elektra:
        if (!usable) score = 520;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::Elektra)) score += 550;
        else score += (200 - ps->ammo[Ammo::Elektra]) * 2;
        break;
    case Item::CombatArmor: case Item::BodyArmor:
        if (owner->health < 100 && ps->stats[Stat::Armor] < 180) score = (100 - owner->health) * 3;
        if (ps->stats[Stat::Armor] < 200) score += (200 - ps->stats[Stat::Armor]) * 3;
        if (ps->stats[Stat::Armor] < 50 &&
            ((ps->stats[Stat::WeaponMask] & WeaponBit::RocketLauncher) || ps->ammo[Ammo::Rockets] > 0))
            score += 1000;
        break;
    case Item::Fatality:
        score = 1500;
        break;
    case Item::RedFlag:
        if (owner->playerState && owner->playerState->persistent[1] == 1) score = 500;
        break;
    case Item::BlueFlag:
        if (owner->playerState && owner->playerState->persistent[1] == 2) score = 500;
        break;
    case Item::Boomerang:
        score = 500;
        break;
    case Item::Protector:
        score = 500;
        break;
    case 36:
        score = 500;
        break;
    }
    if (item && (item->spawnFlags & DROPPED_ITEM)) {
        if (item->flags & BotMovement::Grounded) {
            score *= 1.6;
            if (item->spawnParam == Item::RocketLauncher && ps->ammo[Ammo::Rockets] < 50)
                score += 300;
        } else score -= 900;
    }
    AdjustPickupForWaypoint(score, obj, item, 0.9, 0.025);
    return score;
}

void AICallback_Baster_Fighting_Control_Think(CIdealObjective* obj, void* event) {
    SHINE_GUARD("AIF_OBJ_Fighting_Control_Think") {
        obj->nextThink = g_flServer_game_time + 0.5;
        CEntity* owner = obj->world->owner;
        CIdealObjective* main = obj->world->mainObjective;
        if (main && ((CIdealObjective*)main->parentGoal) == obj) return;
        if (obj->world->mainObjective && main->parentGoal &&
            ((CIdealObjective*)main->parentGoal)->parentGoal == obj) return;
        SelectBotFightingWeapon(obj, BotSelectCombatWeapons_10075d60);
        CIdealCircumstance* nearEnemies = GET_STATE(obj, "C_Nearst_Enemy", 0);
        if (!nearEnemies || nearEnemies->lastValue <= 0) return;
        CIdealObject* sentence = obj->GetSentence("S_BeginNewFighting");
        if (!sentence) return;
        CIdealOperationEntry* group = obj->world->CreateIdealOperationEntry(event, 0, 0, 5, 0, 0, 0, 0, 0);
        if (!group) return;
        group->world.InsertAfter(&obj->world->pendingOps);
        int skill = obj->world->GetIndexedClampedDigitFromAIString(1);
        for (int i = 0; i < nearEnemies->lastValue; ++i) {
            CEntity* enemy = (CEntity*)nearEnemies->ReadDword(i);
            if (!enemy) continue;
            CIdealCircumstance* state = GET_STATE(obj, "C_EnemyState", enemy);
            if (!state || !state->key) continue;
            int visible = (int)state->lastValue;
            float health = state->ReadFloat(6);
            CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                event, sentence, 0, 5, (CEntity*)nearEnemies->ReadDword(i), 0, 0, 0, 0);
            if (!op) return;
            if (health <= 0) op->score -= 200;
            else if (health <= 25) op->score += (30 - health) * 8;
            if (visible == 1 && health > 0) {
                op->score += 100;
                if (Within3D(owner->origin, state->points[0], 400)) {
                    float z = owner->origin[2] - state->points[0][2];
                    float y = owner->origin[1] - state->points[0][1];
                    float x = owner->origin[0] - state->points[0][0];
                    float falloff = (z*z + y*y + x*x) * 0.0025;
                    op->score += 400 - falloff;
                }
            }
            if (enemy->entityType != 41) op->score += skill * 19 - 100;
            else op->score -= skill * 19 - 100;
            op->child.InsertAfter(&group->child);
        }
    } SHINE_UNGUARD
}

void AICallback_Baster_Fighting_Control_event_entry(CIdealObjective* obj, IdealEventRecord* event) {
    SHINE_GUARD("AIF_OBJ_Fighting_Control_event_entry") {
        CEntity* owner = obj->world->owner;
        if (!event) return;
        switch (event->type) {
        case 27:
            if (event->subtype == 3 || event->subtype == 1 ||
                event->subtype == 4 || event->subtype == 5) {
                if (obj->nextThink - g_flServer_game_time > 0.1)
                    obj->ScheduleNextThink(g_flServer_game_time);
                else if (obj->nextThink + 1 < g_flServer_game_time)
                    obj->ScheduleNextThink(g_flServer_game_time);
            }
            break;
        case 29:
            if (event->source && event->source == owner && event->subtype == 1)
                SelectBotFightingWeapon(obj, BotSelectCombatWeapons_10075d60);
            break;
        }
    } SHINE_UNGUARD
}

void AICallback_Baster_Fighting_GetTargetsFild(CIdealObjective* obj) {
    int duel, pros, evas, duelScore, prosScore, evasScore;
    BotSelectCombatWeapons_10075d60(obj, &duel, &duelScore, &pros, &prosScore, &evas, &evasScore);
    CIdealOperationEntry* group = obj->world->CreateIdealOperationEntry(0, 0, 0, 2, 0, 0, 0, 0, 0);
    group->world.InsertAfter(&obj->world->pendingOps);
    obj->ValidateEnemy();
    ADD_CHOICES
}

void AICallback_Baster_Fighting_CheckChild(CIdealObjective* obj, IdealEventRecord* event) {
    if (!event || !event->extraData) return;
    CIdealObject* child = (CIdealObject*)event->extraData;
    if (child->type != 3) return;
    if (_stricmp(child->name, "OB_FightingEvas") &&
        _stricmp(child->name, "OB_FightingDuel") &&
        _stricmp(child->name, "OB_FightingPros")) {
        int len = strlen(child->name);
        if (len > 5) _stricmp(child->name + len - 5, "_Fire");
        return;
    }
    int duel, pros, evas, duelScore, prosScore, evasScore;
    BotSelectCombatWeapons_10075d60(obj, &duel, &duelScore, &pros, &prosScore, &evas, &evasScore);
    char* name = child->name;
    if (event->param == 1 || event->param == 2 || event->param == 6) {
        obj->deleted = 1;
        return;
    }
    if (event->param == 11) {
        obj->SetStorageDword(1, (int)(g_flServer_game_time * 4));
        return;
    }
    if (event->param == 7) {
        if (!_stricmp(name, "OB_FightingEvas")) {
            obj->deleted = 1;
            return;
        }
    } else if (event->param != 5 && event->param != 8 && event->param != 9 && name) {
        if (!_stricmp(name, "OB_FightingDuel")) {
            duel = 0;
            duelScore = -1000;
        } else if (!_stricmp(name, "OB_FightingPros")) {
            pros = 0;
            prosScore = -1000;
        } else {
            evas = 0;
            evasScore = -1000;
        }
    }
    obj->ValidateEnemy();
    if (obj->enemy) {
        CIdealCircumstance* state = GET_STATE(obj, "C_EnemyState", (CEntity*)obj->enemy);
        if (state && state->key && (int)state->lastValue == 0)
            duelScore = evasScore = -1000;
    }
    CIdealOperationEntry* group = obj->world->CreateIdealOperationEntry(0, 0, 0, 2, 0, 0, 0, 0, 0);
    if (!group) return;
    group->world.InsertAfter(&obj->world->pendingOps);
    ADD_CHOICES
}

void AICallback_R_Baster_TakeItem(CIdealRule* rule) {
    if (!rule) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)rule->field74;
    CEntity* owner = rule->world->owner;
    if (!op) return;
    CIdealObjective* obj = (CIdealObjective*)rule->parent;
    float priority = 0;
    CEntity* item = 0;
    float distance = 0;
    float goal = 0;
    if (obj && obj->type == 3) {
        obj->ValidateItem();
        item = (CEntity*)obj->item;
        if (item) {
            float delta[3];
            SUB3(delta, owner->origin, item->origin);
            float range = QuickLength(delta);
            distance = range;
            if (range < 1000) {
                goal = ScoreBotItemGoalVariantA(item->spawnParam, owner, rule, item);
                priority = (1000 - range) * (double)goal * 0.015;
                if (range < 300) priority *= 2;
                if (owner->health < 75 && item->entityType >= 0 && item->entityType <= 4)
                    priority *= (100 - owner->health) * 0.03;
            }
        }
    }
    CIdealWorld* world = rule->world;
    if (!world->path.stuck || world->path.creationTime == g_flServer_game_time)
        priority += world->path.direct ? 500.0f : (world->path.cursor - world->path.count + 64) * 10;
    switch (op->prototype->objectType) {
    case 1:
        switch (op->prototype->subtype) {
        case 2: case 3: case 4:
            op->score -= priority;
            if (item) {
                if (!GetEntityUsableWeaponsMask(owner)) {
                    if (item->spawnParam >= 13 && item->spawnParam <= 28)
                        op->score -= priority * 4;
                    if (item->spawnParam == 20) op->score -= 500;
                }
                if (item->spawnParam >= 0 && item->spawnParam <= 4 && owner->health < 75)
                    op->score -= (75 - owner->health) * priority * 0.04;
            }
            break;
        }
        break;
    case 2:
        switch (op->prototype->subtype) {
        case 0: case 1: case 2: op->score -= 400; break;
        }
        break;
    case 6:
        switch (op->prototype->subtype) {
        case 0:
            if (op->target && op->target->entityType == 55) {
                float delta[3];
                SUB3(delta, owner->origin, op->target->origin);
                float other = QuickLength(delta);
                if (other < distance) { priority = goal + 130; }
                else priority = other / (distance + 1) * goal + 130;
            }
            op->score -= priority;
            break;
        case 1: case 2:
            op->score = op->score - 100 - priority * 0.05;
            break;
        }
        break;
    }
}

void AICallback_R_Baster_Fighting_Control(CIdealRule* rule) {
    if (!rule) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)rule->field74;
    if (!op) return;
    CEntity* owner = rule->world->owner;
    if (!owner) return;
    CEntity* enemy = op->target;
    switch (op->prototype->objectType) {
    case 1:
        CIdealCircumstance* state = GET_STATE(rule, "C_EnemyState", enemy);
        if (state && state->key) {
            if ((CEntity*)state->ReadDword(8) == owner) op->score += 150;
            float position[3];
            COPY3(position, state->points[0]);
            if (Within3D(position, owner->origin, 300))
                op->score += DistanceSquared(position, owner->origin) * (1.0f / 180);
        }
        if (op->prototype->subtype == 1)
            op->score += (enemy->playerState->frags - owner->playerState->frags) * 10.0f;
        break;
    }
}

void AICallback_Mario_Fighting_Control_event_entry(CIdealObjective* obj, IdealEventRecord* event) {
    SHINE_GUARD("AIF_OBJ_Mario_Fighting_Control_event_entry") {
        CEntity* owner = obj->world->owner;
        if (!event) return;
        switch (event->type) {
        case 27:
            if (event->subtype == 3 || event->subtype == 1 ||
                event->subtype == 4 || event->subtype == 5) {
                if (obj->nextThink - g_flServer_game_time > 0.1)
                    obj->ScheduleNextThink(g_flServer_game_time);
                else if (obj->nextThink + 1 < g_flServer_game_time)
                    obj->ScheduleNextThink(g_flServer_game_time);
            }
            break;
        case 29:
            if (event->source == owner && event->subtype == 1)
                SelectBotFightingWeapon(obj, BotSelectCombatWeapons_1007c870);
            break;
        }
    } SHINE_UNGUARD
}

void AICallback_Mario_Fighting_GetTargetsFild(CIdealObjective* obj) {
    int duel, pros, evas, duelScore, prosScore, evasScore;
    BotSelectCombatWeapons_1007c870(obj, &duel, &duelScore, &pros, &prosScore, &evas, &evasScore);
    CIdealOperationEntry* group = obj->world->CreateIdealOperationEntry(0, 0, 0, 2, 0, 0, 0, 0, 0);
    if (!group) return;
    group->world.InsertAfter(&obj->world->pendingOps);
    ADD_CHOICES
}

void AICallback_Mario_Fighting_CheckChild(CIdealObjective* obj, IdealEventRecord* event) {
    if (!event || !event->extraData) return;
    CIdealObject* child = (CIdealObject*)event->extraData;
    if (child->type != 3) return;
    if (_stricmp(child->name, "OB_FightingEvas") &&
        _stricmp(child->name, "OB_FightingDuel") &&
        _stricmp(child->name, "OB_FightingPros")) {
        int len = strlen(child->name);
        if (len > 5) _stricmp(child->name + len - 5, "_Fire");
        return;
    }
    int duel, pros, evas, duelScore, prosScore, evasScore;
    BotSelectCombatWeapons_1007c870(obj, &duel, &duelScore, &pros, &prosScore, &evas, &evasScore);
    char* name = child->name;
    if (event->param == 1 || event->param == 2 || event->param == 6) {
        obj->deleted = 1;
        return;
    }
    if (event->param == 11) {
        obj->SetStorageDword(1, (int)(g_flServer_game_time * 4));
        return;
    }
    if (event->param == 7) {
        if (!_stricmp(name, "OB_FightingEvas")) {
            obj->deleted = 1;
            return;
        }
    } else if (event->param != 5 && event->param != 8 && event->param != 9 && name) {
        if (!_stricmp(name, "OB_FightingDuel")) {
            duel = 0;
            duelScore = -1000;
        } else if (!_stricmp(name, "OB_FightingPros")) {
            pros = 0;
            prosScore = -1000;
        } else {
            evas = 0;
            evasScore = -1000;
        }
    }
    obj->ValidateEnemy();
    if (obj->enemy) {
        CIdealCircumstance* state = GET_STATE(obj, "C_EnemyState", (CEntity*)obj->enemy);
        if (state && state->key && (int)state->lastValue == 0)
            duelScore = evasScore = -1000;
    }
    CIdealOperationEntry* group = obj->world->CreateIdealOperationEntry(0, 0, 0, 2, 0, 0, 0, 0, 0);
    if (!group) return;
    group->world.InsertAfter(&obj->world->pendingOps);
    ADD_CHOICES
}

void AICallback_R_Mario_TakeItem(CIdealRule* rule) {
    if (!rule) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)rule->field74;
    CEntity* owner = rule->world->owner;
    if (!op) return;
    CIdealObjective* obj = (CIdealObjective*)rule->parent;
    float priority = 0;
    CEntity* item = 0;
    float distance = 0, goal = 0;
    if (obj && obj->type == 3) {
        obj->ValidateItem();
        item = (CEntity*)obj->item;
        if (item) {
            float delta[3];
            SUB3(delta, owner->origin, item->origin);
            float range = QuickLength(delta);
            if (range < 1000) {
                // This goal shadows the zero used by the later item comparison.
                float goal = ScoreBotItemGoalVariantB(item->spawnParam, owner, rule, item);
                priority = (1000 - range) * goal * 0.01;
                if (range < 300) priority *= 2;
                if (owner->health < 75 && item->entityType >= 0 && item->entityType <= 4)
                    priority *= (100 - owner->health) * 0.03;
            }
        }
    }
    CIdealWorld* world = rule->world;
    if (!world->path.stuck || world->path.creationTime == g_flServer_game_time)
        priority += world->path.direct ? 300.0f : (world->path.cursor - world->path.count + 64) * 5;
    switch (op->prototype->objectType) {
    case 1:
        switch (op->prototype->subtype) {
        case 2: case 3: case 4:
            op->score -= priority;
            if (item) {
                if (!GetEntityUsableWeaponsMask(owner)) {
                    if (item->spawnParam >= 13 && item->spawnParam <= 28)
                        op->score -= priority;
                    if (item->spawnParam == 22) op->score -= 200;
                }
                if (item->spawnParam >= 0 && item->spawnParam <= 4 && owner->health < 40)
                    op->score -= (75 - owner->health) * priority * 0.02;
            }
            break;
        }
        break;
    case 2:
        switch (op->prototype->subtype) {
        case 0: case 1: case 2: op->score -= 400; break;
        }
        break;
    case 6:
        switch (op->prototype->subtype) {
        case 0:
            if (op->target && op->target->entityType == 55) {
                float delta[3];
                SUB3(delta, owner->origin, op->target->origin);
                float other = QuickLength(delta);
                if (other < distance) priority = goal + 130;
                else priority = other / (distance + 1) * goal + 130;
            }
            op->score -= priority;
            break;
        case 1: case 2:
            op->score = op->score - 200 - priority * 0.05;
            break;
        }
        break;
    }
}

void AICallback_Baster_FightingDuel_GetTargetsFild(CIdealObjective* obj) {
    obj->ValidateEnemy();
    CEntity* owner = obj->world->owner;
    CEntity* enemy = (CEntity*)obj->enemy;
    if (!enemy) return;
    float position[3];
    if (!owner->currentWaypoint) {
        float origin[3];
        origin[2] = owner->origin[2] + 30;
        origin[0] = owner->origin[0];
        origin[1] = owner->origin[1];
        owner->currentWaypoint = g_sBotWaypointGraph.FindNearestWaypointInGrid(origin);
    }
    CWaypointNode* start = owner->currentWaypoint;
    if (!start) return;
    CIdealCircumstance* items[24];
    CIdealCircumstance* nearest = GET_STATE(obj, "C_Nearst_Items", 0);
    int itemCount = 0;
    if (nearest) {
        for (int j = 0; j < nearest->lastValue; ++j) {
            CIdealCircumstance* item = GET_STATE(obj, "C_ItemState", (CEntity*)nearest->ReadDword(j));
            if (item && item->ReadFloat(1) <= g_flServer_game_time && item->key &&
                ((CEntity*)item->key)->currentWaypoint) items[itemCount++] = item;
        }
    }
    obj->world->RefreshBotVisibleWaypoints();
    int count = obj->world->visibleCount;
    for (int k = 0; k < itemCount; ++k) {
        CIdealCircumstance* item = items[k];
        CEntity* target = (CEntity*)item->key;
        int type = target->spawnParam;
        float score = ScoreBotItemGoalVariantA(type, owner, obj, target);
        if (score > 0) ((CEntity*)item->key)->currentWaypoint->landingScore += score;
    }
    float bestScore = -1000000;
    CWaypointNode* best = 0;
    float forward[3];
    AnglesToForwardRightUpVectors(enemy->playerState->viewAngles, forward, 0, 0);
    CIdealCircumstance* state = GET_STATE(obj, "C_EnemyState", enemy);
    CIdealCircumstance* predict = GET_STATE(obj, "C_EnemyPredict", enemy);
    // The original null branch reads address 0x30 before returning.
    if (!state && state->key) return;
    float point[3];
    point[0] = state->points[0][0];
    point[1] = state->points[0][1];
    point[2] = state->points[0][2] + 30;
    for (int i = 0; i < count; ++i) {
        CWaypointNode* node = obj->world->visibleNodes[i];
        if (node == owner->currentWaypoint) node->landingScore = -180;
        else node->landingScore = 0;
        SUB3(position, point, node->origin);
        if (position[2] < 0) {
            float height = position[2];
            if (height > 512) height = 512;
            node->landingScore += height * 0.2;
            if (node->coverOrDuel) node->landingScore += 80;
        }
        WAYPOINT_WATER(0.5);
        float direction[3], delta[3];
        SUB3(position, node->origin, point);
        double targetDistance = QuickLength(position);
        node->landingScore += ScoreWeaponRangeEffectiveness(GetEntityActiveWeaponIndex(owner), targetDistance) * 200;
        SUB3(direction, enemy->origin, owner->origin);
        float range = NormalizeApprox(direction);
        SUB3(delta, enemy->origin, node->origin);
        if (range < 400) {
            NormalizeApprox(delta);
            node->landingScore += (1 - DOT(forward,delta)) * 100;
        }
        SUB3(delta, node->origin, owner->origin);
        float distance = NormalizeApprox(delta);
        float alignment = DOT(delta,direction);
        float side = 1 - alignment * alignment;
        node->landingScore += side * 100;
        if (distance < 1000) {
            if (distance > 300) node->landingScore += (1000 - distance) * side * 0.2;
            else node->landingScore += side * distance * 0.5;
        }
        if (node->landingScore > bestScore) {
            bestScore = node->landingScore;
            best = node;
        }
    }
    float dest[3];
    COPY3(dest, best->origin);
    obj->waypoint = best;
    obj->moveTo = MOVE_TO_RPOINT;
    COPY3(obj->point, dest);
    obj->SetStorageDword(1, start->number);
    for (int m = 0; m < itemCount; ++m) {
        if (best == ((CEntity*)items[m]->key)->currentWaypoint) {
            obj->moveTo = MOVE_TO_TARGITEM;
            obj->item = (CEntity*)items[m]->key;
            break;
        }
    }
}

void AICallback_Baster_Fighting_Check(CIdealObjective* obj, void*, CIdealProcedure* proc) {
    int duel, pros, evas, duelScore, prosScore, evasScore;
    CEntity* owner = obj->world->owner;
    obj->ValidateEnemy();
    CEntity* enemy;
    if (owner->health <= 0 || !(enemy = (CEntity*)obj->enemy)) {
        proc->result = -1;
        proc->text = "BOT_DIE_OR_NULL_ENEMY";
        return;
    }
    owner->enemy = enemy;
    CIdealCircumstance* state = GET_STATE(obj, "C_EnemyState", enemy);
    GET_STATE(obj, "C_EnemyPredict", enemy);
    if (!state || !state->key) {
        proc->result = -1;
        proc->text = "NO_ENEMY_Circumstance!";
        return;
    }
    if (state->ReadFloat(6) < 1) {
        proc->result = -1;
        proc->text = "ENEMY_DIE!!!";
        return;
    }
    if (g_flServer_game_time > obj->time) {
        proc->result = 5;
        proc->text = "FIGHTING_END_TIME_OUT";
        return;
    }
    if (g_serverServices.GameRulesGetCurrentType() >= 3 && enemy->teamNumber == owner->teamNumber) {
        proc->result = -1;
        proc->text = "FIGHTING_END_ENEMY_IS_NOT_ENEMY!!!";
        return;
    }
    if (state->ReadFloat(11) + 30 < g_flServer_game_time) {
        proc->result = 15;
        proc->text = "FIGHTING_END_ENEMY_LOST";
        return;
    }
    bool dueling = false, evading = false, pursuing = false, firing = false;
    CIdealObjective* main = obj->world->mainObjective;
    if (main->parentGoal == obj) {
        if (!_stricmp(main->name, "OB_FightingEvas")) evading = true;
        else if (!_stricmp(main->name, "OB_FightingDuel")) dueling = true;
        else if (!_stricmp(main->name, "OB_FightingPros")) pursuing = true;
    }
    ShineIntrusiveLink* head = &obj->world->buckets[3];
    for (ShineIntrusiveLink* p = head->next; p != head; p = p->next) {
        CIdealObjective* goal = (CIdealObjective*)((char*)p - 0x20);
        if (goal != obj->world->mainObjective && goal->parentGoal == obj) {
            int len = strlen(goal->name);
            if (len > 5 && !_stricmp(goal->name + len - 5, "_Fire")) {
                firing = true;
                break;
            }
        }
    }
    int visible = (int)state->lastValue;
    bool choose = false, shoot = false;
    unsigned usable = GetEntityUsableWeaponsMask(owner);
    unsigned previous = obj->GetStorageDword(5);
    if (visible && usable != previous) shoot = true;
    obj->SetStorageDword(5, usable);
    if (!dueling && !evading && !pursuing && !firing) choose = true;
    else if (visible == 1 && (dueling || evading || pursuing) && !firing) shoot = true;
    else {
        float wait = (int)obj->GetStorageDword(1) + 2;
        if (g_flServer_game_time > wait && !dueling && !evading && !pursuing)
        choose = true;
    else if (visible == 1 && !firing) shoot = true;
    }
    if (choose || shoot) {
    BotSelectCombatWeapons_10075d60(obj, &duel, &duelScore, &pros, &prosScore, &evas, &evasScore);
    if (choose) {
        obj->SetStorageDword(1, (int)g_flServer_game_time);
        CIdealOperationEntry* group = obj->world->CreateIdealOperationEntry(0, 0, obj, 2, 0, 0, 0, 0, 0);
        if (!group) { proc->result = 0; return; }
        group->world.InsertAfter(&obj->world->pendingOps);
        if (duelScore != -1000) {
            CIdealObject* sentence = obj->GetSentence("S_NewDuel");
            if (sentence) {
                CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                    0, sentence, obj, 2, (CEntity*)obj->enemy, 0, duel, (int)"OB_FightingDuel", 0);
                if (!op) { proc->result = 0; return; }
                op->score = duelScore;
                op->child.InsertAfter(&group->child);
            }
        }
        if (prosScore != -1000) {
            CIdealObject* sentence = obj->GetSentence("S_NewPros");
            if (sentence) {
                CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                    0, sentence, obj, 2, (CEntity*)obj->enemy, 0, pros, (int)"OB_FightingPros", 0);
                if (!op) { proc->result = 0; return; }
                op->score = prosScore;
                op->child.InsertAfter(&group->child);
            }
        }
        if (evasScore != -1000) {
            CIdealObject* sentence = obj->GetSentence("S_NewEvas");
            if (sentence) {
                CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                    0, sentence, obj, 2, (CEntity*)obj->enemy, 0, evas, (int)"OB_FightingEvas", 0);
                if (!op) { proc->result = 0; return; }
                op->score = evasScore;
                op->child.InsertAfter(&group->child);
            }
        }
        CIdealObject* sentence = obj->GetSentence("S_DuringSooting");
        if (sentence) {
            CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                0, sentence, obj, 2, (CEntity*)obj->enemy, 0, duel, 0, 0);
            if (!op) { proc->result = 0; return; }
            op->score = 100;
            op->child.InsertAfter(&group->child);
        }
    } else if (shoot) {
        CIdealObject* sentence = obj->GetSentence("S_DuringSooting");
        if (sentence) {
            CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                0, sentence, obj, 3, (CEntity*)obj->enemy, 0, duel, 0, 0);
            if (!op) { proc->result = 0; return; }
            if (evading) op->args[1] = evas;
            else if (pursuing) op->args[1] = pros;
            op->score = 100;
            op->world.InsertAfter(&obj->world->pendingOps);
        }
    }
    }
    proc->result = 0;
}

void AICallback_Mario_Fighting_Check(CIdealObjective* obj, void*, CIdealProcedure* proc) {
    CEntity* owner = obj->world->owner;
    obj->ValidateEnemy();
    CEntity* enemy;
    if (owner->health <= 0 || !(enemy = (CEntity*)obj->enemy)) {
        proc->result = -1;
        proc->text = "BOT_DIE_OR_NULL_ENEMY";
        return;
    }
    owner->enemy = enemy;
    CIdealCircumstance* state = GET_STATE(obj, "C_EnemyState", enemy);
    if (!state || !state->key) {
        proc->result = -1;
        proc->text = "NO_ENEMY_Circumstance!";
        return;
    }
    if (state->ReadFloat(6) < 1) {
        proc->result = -1;
        proc->text = "ENEMY_DIE!!!";
        return;
    }
    if (g_flServer_game_time > obj->time) {
        proc->result = 5;
        proc->text = "FIGHTING_END_TIME_OUT";
        return;
    }
    if (g_serverServices.GameRulesGetCurrentType() >= 3 && enemy->teamNumber == owner->teamNumber) {
        proc->result = -1;
        proc->text = "FIGHTING_END_ENEMY_IS_NOT_ENEMY!!!";
        return;
    }
    if (state->ReadFloat(11) + 30 < g_flServer_game_time) {
        proc->result = 15;
        proc->text = "FIGHTING_END_ENEMY_LOST";
        return;
    }
    bool dueling = false, evading = false, pursuing = false, firing = false;
    CIdealObjective* main = obj->world->mainObjective;
    if (main->parentGoal == obj) {
        if (!_stricmp(main->name, "OB_FightingEvas")) evading = true;
        else if (!_stricmp(main->name, "OB_FightingDuel")) dueling = true;
        else if (!_stricmp(main->name, "OB_FightingPros")) pursuing = true;
    }
    ShineIntrusiveLink* head = &obj->world->buckets[3];
    for (ShineIntrusiveLink* p = head->next; p != head; p = p->next) {
        CIdealObjective* goal = (CIdealObjective*)((char*)p - 0x20);
        if (goal != obj->world->mainObjective && goal->parentGoal == obj) {
            int len = strlen(goal->name);
            if (len > 5 && !_stricmp(goal->name + len - 5, "_Fire")) {
                firing = true;
                break;
            }
        }
    }
    int visible = (int)state->lastValue;
    bool choose = false, shoot = false;
    unsigned usable = GetEntityUsableWeaponsMask(owner);
    unsigned previous = obj->GetStorageDword(5);
    if (visible && usable != previous) shoot = true;
    obj->SetStorageDword(5, usable);
    if (!dueling && !evading && !pursuing && !firing) choose = true;
    else if (visible == 1 && (dueling || evading || pursuing) && !firing) shoot = true;
    else {
        double wait = (int)obj->GetStorageDword(1) + 2;
        if ((double)g_flServer_game_time > wait && !dueling && !evading && !pursuing)
        choose = true;
    else if (visible == 1) {
        if (!firing) shoot = true;
    } else if (!visible) {
        float seen = state->ReadFloat(11);
        int skill = obj->world->GetIndexedClampedDigitFromAIString(1);
        if (g_flServer_game_time - seen < skill * 0.2) shoot = true;
    }
    }
    int duel, pros, evas, duelScore, prosScore, evasScore;
    BotSelectCombatWeapons_1007c870(obj, &duel, &duelScore, &pros, &prosScore, &evas, &evasScore);
    if (!shoot && !firing && !choose) {
        // VC6: keep the original mask in a local. Elektra and the default
        // take the local return; the other cases jump to the shared exit.
        using namespace BotMovement;
        unsigned buttons = obj->world->actionButtons;
        switch (pros) {
        case WEAPON_MACHINEGUN:       obj->world->actionButtons = buttons | MachinegunButton; goto done;
        case WEAPON_SHOTGUN:          obj->world->actionButtons = buttons | ShotgunButton; goto done;
        case WEAPON_RIFLE:            obj->world->actionButtons = buttons | RifleButton; goto done;
        case WEAPON_HYPERBLASTER:     obj->world->actionButtons = buttons | HyperblasterButton; goto done;
        case WEAPON_GRENADE_LAUNCHER: obj->world->actionButtons = buttons | GrenadeLauncherButton; goto done;
        case WEAPON_ROCKET_LAUNCHER:  obj->world->actionButtons = buttons | RocketLauncherButton; goto done;
        case WEAPON_SUPERSONIC:       obj->world->actionButtons = buttons | SupersonicButton; goto done;
        case WEAPON_ELEKTRA:          buttons |= ElektraButton; break;
        }
        obj->world->actionButtons = buttons;
        proc->result = 0;
        return;
    }
    if (choose) {
        obj->SetStorageDword(1, (int)g_flServer_game_time);
        CIdealOperationEntry* group = obj->world->CreateIdealOperationEntry(0, 0, 0, 2, 0, 0, 0, 0, 0);
        if (!group) goto done;
        group->world.InsertAfter(&obj->world->pendingOps);
        if (duelScore != -1000) {
            CIdealObject* sentence = obj->GetSentence("S_NewDuel");
            if (sentence) {
                CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                    0, sentence, obj, 2, (CEntity*)obj->enemy, 0, duel, (int)"OB_FightingDuel", 0);
                if (op) {
                    op->score = duelScore;
                    op->child.InsertAfter(&group->child);
                }
            }
        }
        if (prosScore != -1000) {
            float time = (int)obj->GetStorageDword(2);
            if (time < g_flServer_game_time - 40) time = g_flServer_game_time - 40;
            CIdealObject* sentence = obj->GetSentence("S_NewPros");
            if (sentence) {
                CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                    0, sentence, obj, 2, (CEntity*)obj->enemy, 0, pros, (int)"OB_FightingPros", 0);
                if (op) {
                    op->score = prosScore + (g_flServer_game_time - time) * 5;
                    op->child.InsertAfter(&group->child);
                }
            }
        }
        if (evasScore != -1000) {
            CIdealObject* sentence = obj->GetSentence("S_NewEvas");
            if (sentence) {
                CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                    0, sentence, obj, 2, (CEntity*)obj->enemy, 0, evas, (int)"OB_FightingEvas", 0);
                if (op) {
                    op->score = evasScore;
                    op->child.InsertAfter(&group->child);
                }
            }
        }
        CIdealObject* sentence = obj->GetSentence("S_DuringSooting");
        if (sentence) {
            CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                0, sentence, obj, 2, (CEntity*)obj->enemy, 0, duel, 0, 0);
            if (!op) goto done;
            op->score = 100;
            op->child.InsertAfter(&group->child);
        }
    } else if (shoot) {
        CIdealObject* sentence = obj->GetSentence("S_DuringSooting");
        if (sentence) {
            CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                0, sentence, obj, 3, (CEntity*)obj->enemy, 0, duel, 0, 0);
            if (!op) goto done;
            op->score = 100;
            op->world.InsertAfter(&obj->world->pendingOps);
            if (evading) op->args[1] = evas;
            else if (pursuing) op->args[1] = pros;
        }
    }
done:
    proc->result = 0;
}

void AICallback_R_Baster_Fighting(CIdealRule* rule) {
    RULE_CONTEXT;
    CEntity* enemy = owner->enemy;
    CPlayerState* ps = owner->playerState;
    CIdealCircumstance* current = 0;
    if (enemy) current = GET_STATE(rule, "C_EnemyState", enemy);
    float health = 75;
    if (current && current->key) health = GetEnemyEstimatedEffectiveHealth(current);
    switch (op->prototype->objectType) {
    case 6: {
        if (op->prototype->subtype != 0) return;
        if (!op->target || op->target->entityType != 55) return;
        unsigned usable = GetEntityUsableWeaponsMask(owner);
        op->score -= (80 - health) * 8;
        switch (op->target->spawnParam) {
        case 14: case 15: case 17: case 18: case 20: case 22: case 25:
            if (!usable) op->score += 850;
            else {
                unsigned weapons = ps->stats[7];
                float ammo = (int)((int)((weapons >> 3) & 1) * ps->ammo[4] * 7 +
                             (int)((weapons >> 4) & 1) * ps->ammo[5] * 8 +
                             (int)((weapons >> 5) & 1) * ps->ammo[1] * 10 +
                             (int)((weapons >> 6) & 1) * ps->ammo[2] +
                             (int)((weapons >> 1) & 1) * ps->ammo[3] +
                             (int)((weapons >> 2) & 1) * ps->ammo[0]);
                if (ammo < 120) op->score += 120 - ammo;
            }
            break;
        case 5:
            if (ps->stats[2] == 1) {
                if (ps->ammo[3] < 80) op->score += (80 - ps->ammo[3]) * 1;
                if (!usable) op->score += 180;
            }
            break;
        case 6:
            if (ps->stats[2] == 2) {
                if (ps->ammo[0] < 10) op->score += (10 - ps->ammo[0]) * 4;
                if (!usable) op->score += 100;
            }
            break;
        case 7:
            if (ps->stats[2] == 5) {
                if (ps->ammo[1] < 17) op->score += (17 - ps->ammo[1]) * 10;
                if (!usable) op->score += 380;
            }
            break;
        case 8:
            if (ps->stats[2] == 3) {
                if (ps->ammo[4] < 7) op->score += (7 - ps->ammo[4]) * 10;
                if (!usable) op->score += 480;
            }
            break;
        case 9:
            if (ps->stats[2] == 6) {
                if (ps->ammo[2] < 120) op->score += (120 - ps->ammo[2]) * 2;
                if (!usable) op->score += 180;
            }
            break;
        case 10:
            if (ps->stats[2] == 4) {
                if (ps->ammo[5] < 5) op->score += (5 - ps->ammo[5]) * 10;
                if (!usable) op->score += 180;
            }
            break;
        case 11:
            if (ps->stats[2] == 7) {
                if (ps->ammo[6] < 50) op->score += (50 - ps->ammo[6]) * 10;
                if (!usable) op->score += 480;
            }
            break;
        }
        break;
    }
    case 1: {
        if (op->prototype->subtype == 1) op->score -= 200;
        CEntity* target = op->target;
        if (!target) return;
        CIdealCircumstance* candidate = GET_STATE(rule, "C_EnemyState", target);
        if (candidate && current && candidate->key && current->key) {
            int visible = (int)current->lastValue;
            int seen = (int)candidate->lastValue;
            if (!seen && enemy != target) op->score -= 250;
            int skill = rule->world->GetIndexedClampedDigitFromAIString(1);
            if (target->entityType != 41 && enemy->entityType == 41) op->score += skill * 19 - 100;
            if (target != enemy && rule->parent && visible) {
                float age = g_flServer_game_time - (((CIdealObjective*)rule->parent)->time - 35);
                if (age > 10) age = 10;
                else if (age < 0) age = 0;
                int persistence = rule->world->GetIndexedClampedDigitFromAIString(3);
                float penalty = (13 - age - persistence) * (persistence * 12);
                if (penalty > 0) {
                    if (age < 0.3) penalty *= 3;
                    op->score -= penalty;
                }
            }
            CEntity* targetEnemy = (CEntity*)candidate->ReadDword(8);
            CEntity* currentEnemy = (CEntity*)current->ReadDword(8);
            float toTarget[3], toCurrent[3];
            toTarget[0] = candidate->points[0][0];
            toTarget[1] = candidate->points[0][1];
            toTarget[2] = candidate->points[0][2];
            COPY3(toCurrent, current->points[0]);
            toTarget[0] = toTarget[0] - owner->origin[0];
            toTarget[1] = toTarget[1] - owner->origin[1];
            toTarget[2] = toTarget[2] - owner->origin[2];
            SUB3(toCurrent, toCurrent, owner->origin);
            float currentDist = DOT(toCurrent, toCurrent);
            float candidateDist = DOT(toTarget, toTarget);
            if (currentDist > candidateDist * 1.4) op->score += currentDist * 50 / (candidateDist + 1000) + 100;
            else if (currentDist * 1.4 < candidateDist) op->score -= candidateDist * 50 / (currentDist + 1000) + 100;
            if (!visible && seen == 1) {
                op->score += 150;
                if (candidateDist < 200000) op->score += (200000 - candidateDist) * 0.003;
            }
            float ratio = candidateDist / currentDist;
            if (ratio > 10) ratio = 10;
            else if (ratio < 0.1) ratio = 0.1;
            if (targetEnemy == owner) {
                op->score += ratio * 20;
                if (currentEnemy != owner) op->score += 50;
            }
            if (currentEnemy != owner) {
                float lead = target->playerState->frags - owner->playerState->frags;
                float oldLead = enemy->playerState->frags - owner->playerState->frags;
                op->score += (lead - oldLead) * 12;
            }
            float oldPower = EvaluateEnemyThreatPower(current, toCurrent);
            float power = EvaluateEnemyThreatPower(candidate, toTarget);
            if (power > oldPower * 1.2) {
                float value = power * ratio / oldPower;
                if (value > 6) value = 6;
                op->score += value * 30;
            } else if (power * 1.2 < oldPower) {
                float value = oldPower * ratio / power;
                if (value > 6) value = 6;
                op->score -= value * 30;
            }
            op->score -= (100 - health) * 3;
            float targetHealth = GetEnemyEstimatedEffectiveHealth(candidate);
            op->score += (100 - targetHealth) * 2;
        }
        break;
    }
    }
}

void AICallback_R_Mario_Fighting(CIdealRule* rule) {
    RULE_CONTEXT;
    CEntity* enemy = owner->enemy;
    CPlayerState* ps = owner->playerState;
    CIdealCircumstance* current = 0;
    if (enemy) current = GET_STATE(rule, "C_EnemyState", enemy);
    float health = 75;
    if (current && current->key) health = GetEnemyEstimatedEffectiveHealth(current);
    unsigned usable = GetEntityUsableWeaponsMask(owner);
    float age = 0;
    if (rule->parent && rule->parent->type == 3)
        age = g_flServer_game_time - (((CIdealObjective*)rule->parent)->time - 35);
    switch (op->prototype->objectType) {
    case 6: {
        if (op->prototype->subtype != 0) return;
        CEntity* item = op->target;
        if (!item || item->entityType != 55) return;
        op->score -= (80 - health) * 8;
        if (health > 70 && item->spawnParam == 22) {
            if (!usable) op->score += 200;
            if (!(usable & 32)) op->score += 350;
        }
        switch (item->spawnParam) {
        case 14: case 15: case 16: case 17: case 18: case 20: case 22: case 25:
            if (!usable) op->score += 1250;
            else {
                unsigned weapons = ps->stats[7];
                float ammo = (int)((int)((weapons >> 3) & 1) * ps->ammo[4] * 7 +
                             (int)((weapons >> 4) & 1) * ps->ammo[5] * 8 +
                             (int)((weapons >> 5) & 1) * ps->ammo[1] * 10 +
                             (int)((weapons >> 6) & 1) * ps->ammo[2] +
                             (int)((weapons >> 1) & 1) * ps->ammo[3] +
                             (int)((weapons >> 2) & 1) * ps->ammo[0]);
                if (ammo < 120) op->score += 120 - ammo;
            }
            break;
        case 5:
            if (ps->stats[2] == 1) {
                if (ps->ammo[3] < 80) op->score += (80 - ps->ammo[3]) * 1;
                if (!usable) op->score += 100;
            }
            break;
        case 6:
            if (ps->stats[2] == 2) {
                if (ps->ammo[0] < 10) op->score += (10 - ps->ammo[0]) * 4;
                if (!usable) op->score += 100;
            }
            break;
        case 7:
            if (ps->stats[2] == 5) {
                if (ps->ammo[1] < 17) op->score += (17 - ps->ammo[1]) * 10;
                if (!usable) op->score += 100;
            }
            break;
        case 8:
            if (ps->stats[2] == 3) {
                if (ps->ammo[4] < 7) op->score += (7 - ps->ammo[4]) * 10;
                if (!usable) op->score += 100;
            }
            break;
        case 9:
            if (ps->stats[2] == 6) {
                if (ps->ammo[2] < 120) op->score += (120 - ps->ammo[2]) * 2;
                if (!usable) op->score += 100;
            }
            break;
        case 10:
            if (ps->stats[2] == 4) {
                if (ps->ammo[5] < 5) op->score += (5 - ps->ammo[5]) * 10;
                if (!usable) op->score += 100;
            }
            break;
        case 11:
            if (ps->stats[2] == 7) {
                if (ps->ammo[6] < 50) op->score += (50 - ps->ammo[6]) * 10;
                if (!usable) op->score += 100;
            }
            break;
        }
        break;
    }
    case 1: {
        CEntity* target = op->target;
        if (op->prototype->subtype == 1) {
            if (enemy == target) op->score += 200;
            else {
                op->score -= 200;
                if (age < 2) op->score -= (2 - age) * 900;
            }
        }
        CIdealCircumstance* candidate = 0;
        if (op->prototype->subtype != 1 || enemy == target) return;
        if (target) candidate = GET_STATE(rule, "C_EnemyState", target);
        if (current && candidate && current->key && candidate->key) {
        int visible = (int)current->lastValue;
        int seen = (int)candidate->lastValue;
        if (!seen) op->score -= 250;
        int skill = rule->world->GetIndexedClampedDigitFromAIString(1);
        if (target->entityType != 41 && enemy->entityType == 41) op->score += skill * 25 - 100;
        if (rule->parent) {
            age = g_flServer_game_time - (((CIdealObjective*)rule->parent)->time - 35);
            if (age > 10) age = 10;
            else if (age < 0) age = 0;
            int persistence = rule->world->GetIndexedClampedDigitFromAIString(3);
            if (visible) {
            float penalty = (13 - age - persistence) * (persistence * 12);
            if (penalty > 0) {
                if (age < 0.3) penalty *= 3;
                op->score -= penalty;
            }
            }
        }
        CEntity* targetEnemy = (CEntity*)candidate->ReadDword(8);
        CEntity* currentEnemy = (CEntity*)current->ReadDword(8);
        float toTarget[3], toCurrent[3];
        COPY3(toTarget, candidate->points[0]);
        COPY3(toCurrent, current->points[0]);
        SUB3(toTarget, toTarget, owner->origin);
        SUB3(toCurrent, toCurrent, owner->origin);
        float currentDist = DOT(toCurrent, toCurrent);
        float candidateDist = DOT(toTarget, toTarget);
        if (currentDist > candidateDist * 1.4) op->score += currentDist * 40 / (candidateDist + 1000) + 100;
        else if (currentDist * 1.4 < candidateDist) op->score -= candidateDist * 40 / (currentDist + 1000) + 100;
        if (!visible && seen == 1) {
            op->score += 550;
            if (candidateDist < 200000) op->score += (200000 - candidateDist) * 0.008;
        }
        float ratio = candidateDist / currentDist;
        if (ratio > 10) ratio = 10;
        else if (ratio < 0.1) ratio = 0.1;
        if (targetEnemy == owner) {
            op->score += ratio * 150;
            if (currentEnemy != owner) op->score += 150;
        }
        if (currentEnemy != owner) {
            float lead = target->playerState->frags - owner->playerState->frags;
            float oldLead = enemy->playerState->frags - owner->playerState->frags;
            op->score += (lead - oldLead) * 40;
        }
        float oldPower = EvaluateEnemyThreatPower(current, toCurrent);
        float power = EvaluateEnemyThreatPower(candidate, toTarget);
        if (power > oldPower * 1.2) {
            float value = power * ratio / oldPower;
            if (value > 6) value = 6;
            op->score += value * 30;
        } else if (power * 1.2 < oldPower) {
            float value = oldPower * ratio / power;
            if (value > 6) value = 6;
            op->score -= value * 30;
        }
        op->score -= (100 - health) * 3;
        }
        float targetHealth = GetEnemyEstimatedEffectiveHealth(candidate);
        op->score += (100 - targetHealth) * 2;
        break;
    }
    }
}

void AICallback_Mario_FightingPros_GetTargetsFild(CIdealObjective* obj) {
    obj->ValidateEnemy();
    CEntity* enemy = (CEntity*)obj->enemy;
    CEntity* owner = obj->world->owner;
    if (!enemy) return;
    CIdealCircumstance* state = GET_STATE(obj, "C_EnemyState", enemy);
    if (!state || !state->key) return;
    float point[3];
    COPY3(point, state->points[0]);
    point[2] += 30;
    CWaypointNode* start = g_sBotWaypointGraph.FindNearestWaypointInGrid(point);
    if (!start) return;
    float base = DistanceSquared(owner->origin, point);
    if (!owner->currentWaypoint) return;
    obj->world->RefreshBotVisibleWaypoints();
    int count = obj->world->visibleCount;
    for (int i = 0; i < count; ++i) {
        CWaypointNode* node = obj->world->visibleNodes[i];
        float square = DistanceSquared(point, node->origin);
        if (square < 10000) square = 10000;
        float ratio = base / (square + 10000);
        if (ratio > 20) ratio = 20;
        node->landingScore = ratio * 10;
    }
    CWaypointNode* nearby[256];
    start->CollectWaypointsBfs(nearby, 256, 12);
    if (count <= 0) return;
    float forward[3];
    AnglesToForwardRightUpVectors(enemy->playerState->viewAngles, forward, 0, 0);
    float bestScore = -1000000;
    CWaypointNode* best = 0;
    for (i = 0; i < count; ++i) {
        CWaypointNode* node = obj->world->visibleNodes[i];
        if (node->searchGeneration == g_nWaypoint_search_gen)
            node->landingScore += (20 - node->hops) * 10;
        else node->landingScore -= 400;
        WAYPOINT_WATER(1.2);
        WAYPOINT_HEIGHT;
        node->landingScore += height;
        float delta[3];
        SUB3(delta, node->origin, point);
        float distance = QuickLength(delta);
        if (distance < 1000) node->landingScore += (1000 - distance) * 0.1;
        node->landingScore += delta[2] * 0.05;
        NormalizeFast(delta);
        node->landingScore += (1 - DOT(forward,delta)) * 100;
        if (node->landingScore > bestScore) {
            bestScore = node->landingScore;
            best = node;
        }
    }
    float position[3];
    COPY3(position, best->origin);
    obj->moveTo = MOVE_TO_TARG_POI;
    COPY3(obj->point, position);
    obj->SetStorageDword(1, start->number);
}

void AICallback_Mario_FightingDuel_GetTargetsFild(CIdealObjective* obj) {
    obj->ValidateEnemy();
    CEntity* owner = obj->world->owner;
    CEntity* enemy = (CEntity*)obj->enemy;
    if (!enemy) return;
    float position[3];
    if (!owner->currentWaypoint) {
        float origin[3];
        origin[2] = owner->origin[2] + 30;
        origin[0] = owner->origin[0];
        origin[1] = owner->origin[1];
        owner->currentWaypoint = g_sBotWaypointGraph.FindNearestWaypointInGrid(origin);
    }
    CWaypointNode* start = owner->currentWaypoint;
    if (!start) return;
    obj->world->RefreshBotVisibleWaypoints();
    int count = obj->world->visibleCount;
    float bestScore = -1000000;
    CWaypointNode* best = 0;
    float forward[3];
    AnglesToForwardRightUpVectors(enemy->playerState->viewAngles, forward, 0, 0);
    CIdealCircumstance* state = GET_STATE(obj, "C_EnemyState", enemy);
    if (!state || !state->key) return;
    float point[3];
    COPY3(point, state->points[0]);
    point[2] += 30;
    for (int i = 0; i < count; ++i) {
        CWaypointNode* node = obj->world->visibleNodes[i];
        if (node == owner->currentWaypoint) node->landingScore = -180;
        else node->landingScore = 0;
        SUB3(position, point, node->origin);
        if (position[2] < 0) {
            float height = position[2];
            if (height > 512) height = 512;
            node->landingScore += height * 0.2;
            if (node->coverOrDuel) node->landingScore += 80;
        }
        WAYPOINT_WATER(0.5);
        float direction[3], delta[3];
        SUB3(direction, enemy->origin, owner->origin);
        float range = NormalizeApprox(direction);
        SUB3(delta, enemy->origin, node->origin);
        if (range < 400) {
            NormalizeApprox(delta);
            node->landingScore += (1 - DOT(forward,delta)) * 100;
        }
        SUB3(delta, node->origin, owner->origin);
        float distance = NormalizeApprox(delta);
        float alignment = DOT(delta,direction);
        float side = 1 - alignment * alignment;
        node->landingScore += side * 100;
        if (distance < 1000) {
            if (distance > 300) node->landingScore += (1000 - distance) * side * 0.2;
            else node->landingScore += side * distance * 0.5;
        }
        if (node->landingScore > bestScore) {
            bestScore = node->landingScore;
            best = node;
        }
    }
    float dest[3];
    COPY3(dest, best->origin);
    obj->moveTo = MOVE_TO_RPOINT;
    obj->waypoint = best;
    COPY3(obj->point, dest);
    obj->SetStorageDword(1, start->number);
}

void AICallback_R_Baster_BaseOrgCtrl(CIdealRule* rule) {
    RULE_CONTEXT;
    CEntity* target = 0;
    CEntity* source = 0;
    bool moving = false;
    if ((rule->world->motionFlags & BotMovement::Airborne) &&
        rule->world->mainObjective &&
        (rule->world->mainObjective->getTargets || rule->world->mainObjective->moveTo))
        moving = true;
    if (op->target) target = op->target;
    else if (op->event && ((IdealEventRecord*)op->event)->target) {
        source = ((IdealEventRecord*)op->event)->source;
        target = ((IdealEventRecord*)op->event)->target;
    }
    switch (op->prototype->objectType) {
    case 1:
        if (moving) {
            switch (op->prototype->subtype) {
            case 2: case 3: case 4: op->score -= 10000; break;
            }
        }
        break;
    case 2:
        if (moving && op->prototype->subtype != 3) op->score -= 10000;
        break;
    case 6:
        if (moving) op->score -= 20000;
        if (!target && !source) return;
        if (source && source->entityType == 55) target = source;
        if (target->entityType != 55 || !op->target) return;
        CIdealCircumstance* state = GET_STATE(rule, "C_ItemState", op->target);
        float delta[3];
        SUB3(delta, owner->origin, op->target->origin);
        op->score += 100 - ApproxLength(delta) * 0.03;
        if (state) {
            for (int i = 0; i < state->pointCount; ++i) {
                if (Within3D(state->points[i], rule->world->owner->origin, 64)) {
                    op->score -= 400;
                    break;
                }
            }
        }
        break;
    }
}

void AICallback_R_Baster_FightingDuel(CIdealRule* rule) {
    RULE_CONTEXT;
    switch (op->prototype->objectType) {
    case 1: case 2: case 5:
        op->score -= 1000;
        break;
    case 6:
        if (op->prototype->subtype != 0) return;
        op->score -= 500;
        if (!owner->enemy) return;
        CIdealCircumstance* state = GET_STATE(rule, "C_EnemyState", owner->enemy);
        if (!state || !state->key || !op->target) return;
        int visible = (int)state->lastValue;
        float seen = state->ReadFloat(11);
        // The recent-visibility branch leaves distance unassigned in the DLL.
        float distance;
        if (visible == 1 && g_flServer_game_time - seen <= 3) {
            op->score -= 200;
        } else {
            ITEM_DIRECTIONS;
            if (enemyDistance > distance * 2.2 && distance > 100) return;
            float alignment = DOT(enemyDir,itemDir);
            op->score += (1 - alignment * alignment) * 200;
        }
        if (distance < 250000)
            op->score += (ITEM_WEIGHT + 1) * (500 - distance * 0.002f) * 0.4;
        break;
    }
}

void AICallback_R_Baster_FightingPros(CIdealRule* rule) {
    RULE_CONTEXT;
    switch (op->prototype->objectType) {
    case 1: case 2: case 5:
        op->score -= 1000;
        break;
    case 6:
        if (op->prototype->subtype != 0) return;
        op->score -= 1000;
        if (!op->target) return;
        float goal = ScoreBotItemGoalVariantA(op->target->spawnParam, owner, rule, op->target);
        if (!owner->enemy) return;
        CIdealCircumstance* state = GET_STATE(rule, "C_EnemyState", owner->enemy);
        if (!state || !state->key || !op->target) return;
        int visible = (int)state->lastValue;
        float seen = state->ReadFloat(11);
        // The recent-visibility branch leaves distance unassigned in the DLL.
        float distance;
        if (visible == 1 && g_flServer_game_time - seen <= 3) {
            op->score -= 300;
        } else {
            ITEM_DIRECTIONS;
            if (enemyDistance > distance * 1.7) return;
            op->score += DOT(enemyDir,itemDir) * goal;
        }
        if (distance < 40000)
            op->score += (ITEM_WEIGHT + 1) * (200 - distance * 0.005f) * 0.5;
        break;
    }
}

float ScoreBotItemGoalVariantB(int type, CEntity* owner, CIdealObject* obj, CEntity* item) {
    if (!owner) return 0;
    if (!CheckEntityNeedsItemOrAmmo(type, owner)) return -2000;
    float health = owner->health;
    CPlayerState* ps = owner->playerState;
    unsigned usable = GetEntityUsableWeaponsMask(owner);
    float score = 0;
    switch (type) {
    case Item::MedicalPack:
        if (!ps->autoHealActive) {
            score = 1500;
            if (health < 75) score += (80 - health) * 15;
        } else if (health < 84) score = 700 + (85 - health) * 15;
        else score = -100;
        break;
    case Item::SmallHealth: case Item::Health: case Item::LargeHealth:
        if (health < 25) score = 200;
        if (health < 85) score += (100 - health) * 1.5;
        else score -= 100;
        break;
    case Item::MegaHealth:
        if (health < 25) score = 400;
        if (health < 180) score += (250 - health) * 1.5;
        else score -= 100;
        break;
    case Item::Bullets:
        score = (200 - ps->ammo[Ammo::Bullets]) * 0.25;
        if (ps->stats[Stat::WeaponMask] & WeaponBit::MachineGun) {
            score *= 4;
            if (!usable) score += 100;
        }
        break;
    case Item::Shells:
        score = (50 - ps->ammo[Ammo::Shells]) * 3;
        if (ps->stats[Stat::WeaponMask] & WeaponBit::Shotgun) {
            score *= 2;
            if (!usable) score += 200;
        } else score *= 0.5;
        break;
    case Item::Rockets:
        if (ps->ammo[Ammo::Rockets] < 30) score = (66 - ps->ammo[Ammo::Rockets]) * 10;
        else score = (60 - ps->ammo[Ammo::Rockets]) * 4;
        if (ps->stats[Stat::WeaponMask] & WeaponBit::RocketLauncher) {
            score *= 2;
            if (!usable) score += 300;
            if (ps->ammo[Ammo::Rockets] < 20) score += 200;
        } else score *= 0.6;
        break;
    case Item::Grenades:
        if (ps->ammo[Ammo::Grenades] < 10) score = (15 - ps->ammo[Ammo::Grenades]) * 2;
        else score = 54 - ps->ammo[Ammo::Grenades];
        if (ps->stats[Stat::WeaponMask] & WeaponBit::GrenadeLauncher) {
            score *= 1.5;
            if (!usable) score += 150;
        } else score *= 0.5;
        break;
    case Item::Cells:
        score = 200 - ps->ammo[Ammo::Cells];
        if (ps->stats[Stat::WeaponMask] & WeaponBit::CellWeapons) {
            score *= 1.2;
            if (!usable) score += 100;
        } else score *= 0.4;
        break;
    case Item::Slugs:
        score = (40 - ps->ammo[Ammo::Slugs]) * 4;
        if (ps->stats[Stat::WeaponMask] & WeaponBit::Rifle) {
            score *= 1.2;
            if (!usable) score += 50;
        } else score *= 0.25;
        break;
    case Item::ElektraAmmo:
        score = (200 - ps->ammo[Ammo::Elektra]) * 1.4;
        if (ps->stats[Stat::WeaponMask] & WeaponBit::Elektra) {
            score *= 1.5;
            if (!usable) score += 400;
        }
        break;
    case Item::MachineGun:
        if (!usable) score = 500;
        if (HasWeaponAndAmmo(ps, WeaponBit::HyperBlaster, Ammo::Cells, 40)) score -= 10;
        else if (HasWeaponAndAmmo(ps, WeaponBit::RocketLauncher, Ammo::Rockets, 5))
            score -= 10;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::MachineGun)) score += 110;
        score += 100 - ps->ammo[Ammo::Bullets];
        if (!(usable & WeaponBit::Rifle)) score += 30;
        break;
    case Item::Shotgun:
        if (!usable) score = 800;
        else if (HasWeaponAndAmmo(ps, WeaponBit::RocketLauncher, Ammo::Rockets, 5))
            score = -10;
        if (!(usable & WeaponBit::Shotgun)) score += 260;
        else score += (30 - ps->ammo[Ammo::Shells]) * 3;
        break;
    case Item::GrenadeLauncher:
        if (!usable) score = 720;
        if (!(usable & WeaponBit::GrenadeLauncher)) score += 50;
        else score += (50 - ps->ammo[Ammo::Grenades]) * 4;
        break;
    case Item::Railgun:
        if (!usable) score = 500;
        if (!(usable & WeaponBit::Rifle)) score += 230;
        else score += 50 - ps->ammo[Ammo::Slugs];
        break;
    case Item::RocketLauncher:
        if (!usable) score = 2800;
        if (!(usable & WeaponBit::RocketLauncher)) score += 200;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::RocketLauncher)) {
            score += 480;
            CIdealCircumstance* enemy = GET_STATE(obj, "C_EnemyState", owner);
            float time = g_flServer_game_time;
            if (enemy) time = enemy->ReadFloat(0);
            float age = g_flServer_game_time - time;
            if (age < 0) age = 0;
            else if (age > 70) age = 70;
            score += age * 100;
        } else if (ps->ammo[Ammo::Rockets] < 30) score += 750;
        else score += (50 - ps->ammo[Ammo::Rockets]) * 35;
        break;
    case Item::HyperBlaster:
        if (!usable) score = 650;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::HyperBlaster)) score += 115;
        else score += 160 - ps->ammo[Ammo::Cells];
        break;
    case Item::Supersonic:
        if (!usable) score = 420;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::Supersonic)) score += 150;
        else score += 200 - ps->ammo[Ammo::Cells];
        break;
    case Item::Elektra:
        if (!usable) score = 950;
        if (!(ps->stats[Stat::WeaponMask] & WeaponBit::Elektra)) score += 115;
        else score += 200 - ps->ammo[Ammo::Elektra];
        break;
    case Item::CombatArmor: case Item::BodyArmor:
        if (owner->health < 70 && ps->stats[Stat::Armor] < 100) score = (90 - owner->health) * 2.5;
        if (ps->stats[Stat::Armor] < 200) score += (200 - ps->stats[Stat::Armor]) * 1.5;
        if ((ps->stats[Stat::Armor] < 10 && (ps->stats[Stat::WeaponMask] & WeaponBit::RocketLauncher)) ||
            ps->ammo[Ammo::Rockets] > 0)
            score += 900;
        break;
    case Item::RedFlag:
        if (owner->playerState && owner->playerState->persistent[1] == 1) score = 500;
        break;
    case Item::BlueFlag:
        if (owner->playerState && owner->playerState->persistent[1] == 2) score = 500;
        break;
    case Item::Fatality:
        score = 500;
        break;
    case Item::Boomerang:
        score = 500;
        break;
    case Item::Protector:
        score = 500;
        break;
    case 36:
        score = 500;
        break;
    }
    if (item && (item->spawnFlags & DROPPED_ITEM)) {
        if (item->flags & BotMovement::Grounded) {
            score *= 2.5;
            if (item->spawnParam == Item::RocketLauncher && ps->ammo[Ammo::Rockets] < 50)
                score += 300;
        } else score -= 900;
    }
    AdjustPickupForWaypoint(score, obj, item, 0.5, 0.02);
    return score;
}

void BotSelectCombatWeapons_10075d60(CIdealObjective* obj, int* duelWeapon, int* duelScore, int* prosWeapon, int* prosScore, int* evasWeapon, int* evasScore) {
    float d, p, e;
    obj->ValidateEnemy();
    CEntity* enemy = (CEntity*)obj->enemy;
    if (!enemy) return;
    int duel = 0, pros = 0, evas = 0;
    CEntity* owner = obj->world->owner;
    int active = GetEntityActiveWeaponIndex(owner);
    int weapons = owner->playerState->stats[7];
    bool loaded = HasEntityActiveWeaponAmmo(owner);
    CIdealCircumstance* state = GET_STATE(obj, "C_EnemyState", enemy);
    CIdealCircumstance* predict = GET_STATE(obj, "C_EnemyPredict", enemy);
    float dir[3];
    bool visible = false;
    if (state && state->key) {
        if (state->lastValue) {
            visible = true;
            COPY3(dir, enemy->origin);
        } else {
            COPY3(dir, state->points[0]);
            visible = false;
        }
    }
    if (!visible && predict && predict->extended) {
        CIdealExtendedData* data = predict->extended;
        data->values[0] = g_flServer_game_time;
        data->Dispatch(0);
        COPY3(dir, data->vectors[0]);
    }
    SUB3(dir, owner->origin, dir);
    float range = NormalizeApprox(dir);
    if (range < 300) {
        pros = 100;
        if (owner->health > 50) pros += 800;
        else evas = 25;
    } else if (range < 1024) {
        duel = 10;
        if (owner->health < 20) evas = 35;
    } else {
        if (owner->health < 20) evas = 45;
        else duel = 20;
    }
    int wPros = 0, wDuel = 0, wEvas = 0;
    float pistol;
    if (g_cvar_w_max_lead_dist.numericValue < range) pistol = -10000;
    else {
        float chance = 2048.0 / ((float)((g_cvar_w_pistol_vspread.numericValue * g_cvar_w_pistol_hspread.numericValue) *
                                (range * 4) * (1.0 / 8192)) + 1);
        if (chance > 1) chance = 1;
        float maximum = g_cvar_w_max_lead_dist.numericValue;
        float falloff = 1 - range / maximum;
        pistol = falloff * falloff * chance * -2000;
    }
    float bestDuel, bestPros, bestEvas;
    bestDuel = bestPros = bestEvas = pistol - 300;
    if (dir[2] > 0) duel += 10;
    if (dir[2] > 0.5) duel += 10;
    if (dir[2] > 0.7) duel += 10;
    if ((weapons & 16) && owner->playerState->ammo[5] > 0) {
        d = 20; p = 15; e = 10;
        if (owner->playerState->ammo[5] > 5) { d = 30; p = 20; e = 20; }
        if (range > 512) { d += 10; p += 5; e += 10; }
        if (range > 1024) d += 20;
        if (range > 2048) d += 40;
        if (visible) {
            if (active == 4) { d += 100; p += 100; e += 100; }
            else if (loaded && active != 0) { d -= 100; p -= 100; e -= 100; }
        }
        if (d + duel > bestDuel) { wDuel = 4; bestDuel = d + duel; }
        if (p + pros > bestPros) { wPros = 4; bestPros = p + pros; }
        if (e + evas > bestEvas) { wEvas = 4; bestEvas = e + evas; }
    }
    if ((weapons & 4) && owner->playerState->ammo[0] > 0) {
        float shotgun;
        if (g_cvar_w_max_lead_dist.numericValue < range) shotgun = -10000;
        else {
            float chance = 2048.0 / ((float)((g_cvar_w_shotgun_vspread.numericValue * g_cvar_w_shotgun_hspread.numericValue) *
                                    (range * 4) * (1.0 / 8192)) + 1);
            if (chance > 1) chance = 1;
            float maximum = g_cvar_w_max_lead_dist.numericValue;
            float falloff = 1 - range / maximum;
            shotgun = 75 - (1 - falloff * falloff * chance) * 180;
        }
        e = shotgun + 2; d = shotgun + 5;
        if (owner->playerState->ammo[0] > 10) p = shotgun * 0.5 + 10.0;
        else p = shotgun + 10;
        if (range < 512) p += 10;
        if (owner->playerState->ammo[0] > 10) p += 10;
        if (range < 256) { p += 30; e += 20; d += 15; }
        if (range < 160) p += 30;
        if (visible) {
            if (active == 2 && shotgun > 0) { d += 100; p += 100; e += 100; }
            else if (loaded && active != 0) { d -= 100; p -= 100; e -= 100; }
        }
        if (p + pros > bestPros) { wPros = 2; bestPros = p + pros; }
        if (d + duel > bestDuel) { wDuel = 2; bestDuel = d + duel; }
        if (e + evas > bestEvas) { wEvas = 2; bestEvas = e + evas; }
    }
    if ((weapons & 256) && g_cvar_w_sonic_shot_size.numericValue < (float)owner->playerState->ammo[2]) {
        d = 20;
        if (owner->playerState->ammo[2] > g_cvar_w_sonic_shot_size.numericValue * 3) d = 30;
        if (range < 512) d -= 30;
        if (range > 512) d += 40;
        if (range > 1024) d += 50;
        if (range > 2048) d += 20;
        e = 25;
        if (g_cvar_w_sonic_shot_size.numericValue * 2 < (float)owner->playerState->ammo[2]) e = 35;
        if (owner->playerState->ammo[2] > g_cvar_w_sonic_shot_size.numericValue * 3) e += 15;
        if (range < 256) e -= 20;
        if (range > 256) e += 40;
        if (range > 512) e += 50;
        if (range > 1024) e += 30;
        if (visible) {
            if (active == 8) { d += 100; e += 100; }
            else if (loaded && active != 0) { d -= 100; e -= 100; }
        }
        if (d + duel > bestDuel) { wDuel = 8; bestDuel = d + duel; }
        if (e + evas > bestEvas) { wEvas = 8; bestEvas = e + evas; }
    }
    if ((weapons & 32) && owner->playerState->ammo[1] > 0) {
        d = 15; p = 20; e = 25;
        if (!visible) { d = 30; e = 50; p = 40; }
        float angle = 0;
        if (dir[2] > 0) angle = dir[2] * 50;
        else if (dir[2] < -0.4) angle = -150;
        d += angle; p += angle; e += angle;
        if (owner->playerState->ammo[1] > 5) { d += 15; p = 10; e += 10; }
        if (range < 150) { d -= 30; p -= 30; e += 5; }
        else {
            float time = range * 0.0025f;
            float gravity = g_cvar_sv_gravity.numericValue;
            float offset = time * 400 - (gravity * time * time) * 0.5;
            offset -= range * dir[2];
            if (range < 512) {
                d += offset + 15;
                if (offset > 0) p += 20;
                else p += offset + 20;
                e += offset + 50;
            } else if (range < 1024) {
                if (offset > 0) { d += 10; e += 20; }
            } else { d -= 100; p -= 100; e -= 100; }
        }
        if (visible) {
            if (active == 5) { d += 300; p += 300; e += 300; }
            else if (loaded && active != 0) { d -= 30; p -= 30; e -= 30; }
        }
        if (d + duel > bestDuel) { wDuel = 5; bestDuel = d + duel; }
        if (p + pros > bestPros) { wPros = 5; bestPros = p + pros; }
        if (e + evas > bestEvas) { wEvas = 5; bestEvas = e + evas; }
    }
    if ((weapons & 8) && owner->playerState->ammo[4] > 0 && range < 1024) {
        d = 35; p = 10; e = 95;
        if (!visible) { d = 75; e = 185; p = 20; }
        float angle = 0;
        if (dir[2] < 0) {
            angle = dir[2] * 0.5 - 10.0;
            if (range > 150) angle -= range * 50 * 0.3;
        }
        if (dir[2] > 0) angle += 30;
        if (dir[2] > 0.5) angle += 45;
        if (dir[2] > 0.7) angle += 40;
        d += angle; p += angle; e += angle;
        if (owner->playerState->ammo[4] > 5) { d += 10; e += 20; }
        if (range < 256) { d += 10; e += 75; }
        else if (range < 512) e += 15;
        else d -= 10;
        if (visible) {
            if (active == 3) { d += 300; p += 300; e += 300; }
            else if (loaded && active != 0) { d -= 100; p -= 100; e -= 100; }
        }
        if (d + duel > bestDuel) { wDuel = 3; bestDuel = d + duel; }
        if (p + pros > bestPros) { wPros = 3; bestPros = p + pros; }
        if (e + evas > bestEvas) { wEvas = 3; bestEvas = e + evas; }
    }
    if ((weapons & 2) && owner->playerState->ammo[3] > 0) {
        d = 15; p = 40; e = 5;
        if (owner->playerState->ammo[3] > 15) { d = 20; p = 50; }
        if (owner->playerState->ammo[3] > 50) { d += 15; p += 20; }
        if (range < 256) { d += 20; p += 20; }
        else if (range < 512) { d += 10; p += 10; }
        if (visible) {
            if (active == 1) { d += 200; p += 200; e += 200; }
            else if (loaded && active != 0) { d -= 80; p -= 80; e -= 80; }
        }
        if (d + duel > bestDuel) { wDuel = 1; bestDuel = d + duel; }
        if (p + pros > bestPros) { wPros = 1; bestPros = p + pros; }
        if (e + evas > bestEvas) { wEvas = 1; bestEvas = e + evas; }
    }
    if ((weapons & 64) && owner->playerState->ammo[2] > 0) {
        d = 15; p = 10; e = 5;
        if (owner->playerState->ammo[2] > 5) { d = 30; p = 20; e = 10; }
        if (owner->playerState->ammo[2] > 50) { d += 10; p += 5; e += 25; }
        if (owner->playerState->ammo[2] > 100) { d += 10; p += 5; }
        if (range < 256) { d += 20; p += 10; e += 15; }
        else if (range < 512) { d -= 10; p += 10; e += 25; }
        if (visible) {
            if (active == 6) { d += 200; p += 200; e += 200; }
            else if (loaded && active != 0) { d -= 200; p -= 200; e -= 200; }
        }
        if (d + duel > bestDuel) { wDuel = 6; bestDuel = d + duel; }
        if (p + pros > bestPros) { wPros = 6; bestPros = p + pros; }
        if (e + evas > bestEvas) { wEvas = 6; bestEvas = e + evas; }
    }
    if ((weapons & 128) && owner->playerState->ammo[6] > 0) {
        d = 25; p = 60; e = 15;
        if (owner->playerState->ammo[6] > 15) { d = 40; p = 80; }
        if (owner->playerState->ammo[6] > 50) { d += 15; p += 30; }
        if (range < 256) { d += 20; p += 20; }
        else if (range < 512) { d += 10; p += 10; }
        if (visible) {
            if (active == 7) { d += 200; p += 200; e += 200; }
            else if (loaded && active != 0) { d -= 50; p -= 50; e -= 50; }
        }
        if (d + duel > bestDuel) { wDuel = 7; bestDuel = d + duel; }
        if (p + pros > bestPros) { wPros = 7; bestPros = p + pros; }
        if (e + evas > bestEvas) { wEvas = 7; bestEvas = e + evas; }
    }
    if (duelWeapon) *duelWeapon = wDuel;
    if (duelScore) *duelScore = duel;
    if (prosWeapon) *prosWeapon = wPros;
    if (prosScore) *prosScore = pros;
    if (evasWeapon) *evasWeapon = wEvas;
    if (evasScore) *evasScore = evas;
}

void BotSelectCombatWeapons_1007c870(CIdealObjective* obj, int* duelWeapon, int* duelScore, int* prosWeapon, int* prosScore, int* evasWeapon, int* evasScore) {
    float d, p, e;
    obj->ValidateEnemy();
    CEntity* enemy = (CEntity*)obj->enemy;
    if (!enemy) return;
    int duel = 0, pros = 0, evas = 0;
    CEntity* owner = obj->world->owner;
    int weapons = owner->playerState->stats[7];
    int active = GetEntityActiveWeaponIndex(owner);
    bool loaded = HasEntityActiveWeaponAmmo(owner);
    CIdealCircumstance* state = GET_STATE(obj, "C_EnemyState", enemy);
    CIdealCircumstance* predict = GET_STATE(obj, "C_EnemyPredict", enemy);
    float dir[3];
    bool visible = false;
    if (state && state->key) {
        if (state->lastValue) {
            visible = true;
            COPY3(dir, enemy->origin);
        } else {
            COPY3(dir, state->points[0]);
            visible = false;
        }
    }
    if (!visible && predict && predict->extended) {
        CIdealExtendedData* data = predict->extended;
        data->values[0] = g_flServer_game_time;
        data->Dispatch(0);
        COPY3(dir, data->vectors[0]);
    }
    SUB3(dir, owner->origin, dir);
    if (!dir[0] && !dir[1] && !dir[2]) dir[2] = 256;
    float range = NormalizeApprox(dir);
    if (range < 512) {
        pros = 180;
        if (owner->health > 30) pros += 1000;
        else evas = 25;
    } else if (range < 1024) {
        pros = 80;
        duel = 10;
        if (owner->health < 20) evas = 35;
    } else {
        if (owner->health < 20) evas = 45;
        else duel = 20;
    }
    int wPros = 0, wDuel = 0, wEvas = 0;
    float pistol;
    if (g_cvar_w_max_lead_dist.numericValue < range) pistol = -10000;
    else {
        float chance = 2048.0 / ((float)((g_cvar_w_pistol_vspread.numericValue * g_cvar_w_pistol_hspread.numericValue) *
                                (range * 4) * (1.0 / 8192)) + 1);
        if (chance > 1) chance = 1;
        float maximum = g_cvar_w_max_lead_dist.numericValue;
        float falloff = 1 - range / maximum;
        pistol = falloff * falloff * chance * -2000;
    }
    float bestDuel, bestPros, bestEvas;
    bestDuel = bestPros = bestEvas = pistol - 300;
    if (dir[2] > 0) { duel += 10; pros += 40; }
    if (dir[2] > 0.5) { duel += 10; pros += 35; }
    if (dir[2] > 0.7) { duel += 10; pros += 25; }
    if ((weapons & 16) && owner->playerState->ammo[5] > 0) {
        d = 20; p = 15; e = 10;
        if (owner->playerState->ammo[5] > 5) { d = 30; p = 20; e = 20; }
        if (range > 512) { d += 10; p += 5; e += 10; }
        if (range > 1024) d += 20;
        if (range > 2048) d += 40;
        if (visible) {
            if (active == 4) { d += 100; p += 100; e += 100; }
            else if (loaded && active != 0) { d -= 100; p -= 100; e -= 100; }
        }
        if (d + duel > bestDuel) { wDuel = 4; bestDuel = d + duel; }
        if (p + pros > bestPros) { wPros = 4; bestPros = p + pros; }
        if (e + evas > bestEvas) { wEvas = 4; bestEvas = e + evas; }
    }
    if ((weapons & 4) && owner->playerState->ammo[0] > 0) {
        float shotgun;
        if (g_cvar_w_max_lead_dist.numericValue < range) shotgun = -10000;
        else {
            float chance = 2048.0 / ((float)((g_cvar_w_shotgun_vspread.numericValue * g_cvar_w_shotgun_hspread.numericValue) *
                                    (range * 4) * (1.0 / 8192)) + 1);
            if (chance > 1) chance = 1;
            float maximum = g_cvar_w_max_lead_dist.numericValue;
            float falloff = 1 - range / maximum;
            shotgun = 80 - (1 - falloff * falloff * chance) * 100;
        }
        e = shotgun + 12; d = shotgun + 15;
        if (owner->playerState->ammo[0] > 8) p = shotgun * 0.5 + 25.0;
        else p = shotgun + 25;
        if (range < 512) p += 25;
        if (owner->playerState->ammo[0] > 10) p += 10;
        if (range < 256) { p += 90; e += 20; d += 15; }
        if (range < 160) p += 130;
        if (range < 100) p += 50;
        if (visible) {
            if (active == 2 && shotgun > 0) { d += 180; p += 180; e += 180; }
            else if (loaded && active != 0) { d -= 100; p -= 100; e -= 100; }
        }
        if (p + pros > bestPros) { wPros = 2; bestPros = p + pros; }
        if (d + duel > bestDuel) { wDuel = 2; bestDuel = d + duel; }
        if (e + evas > bestEvas) { wEvas = 2; bestEvas = e + evas; }
    }
    if ((weapons & 256) && g_cvar_w_sonic_shot_size.numericValue < (float)owner->playerState->ammo[2]) {
        d = 20;
        if (owner->playerState->ammo[2] > g_cvar_w_sonic_shot_size.numericValue * 3) d = 30;
        if (range < 512) d -= 30;
        if (range > 512) d += 40;
        if (range > 1024) d += 50;
        if (range > 2048) d += 20;
        e = 25;
        if (g_cvar_w_sonic_shot_size.numericValue * 2 < (float)owner->playerState->ammo[2]) e = 35;
        if (owner->playerState->ammo[2] > g_cvar_w_sonic_shot_size.numericValue * 3) e += 15;
        if (range < 256) e -= 20;
        if (range > 256) e += 40;
        if (range > 512) e += 50;
        if (range > 1024) e += 30;
        if (visible) {
            if (active == 8) { d += 100; e += 100; }
            else if (loaded && active != 0) { d -= 100; e -= 100; }
        }
        if (d + duel > bestDuel) { wDuel = 8; bestDuel = d + duel; }
        if (e + evas > bestEvas) { wEvas = 8; bestEvas = e + evas; }
    }
    if ((weapons & 32) && owner->playerState->ammo[1] > 0) {
        d = 15; p = 70; e = 15;
        float angle = 0;
        if (dir[2] > 0) angle = dir[2] * 70;
        else if (dir[2] < -0.4) angle = -100;
        d += angle; p += angle; e += angle;
        if (owner->playerState->ammo[1] > 5) { d += 15; p += 45; e += 10; }
        if (range < 150) { d -= 30; p -= 40; e += 5; }
        else {
            float time = range * 0.0025f;
            float gravity = g_cvar_sv_gravity.numericValue;
            float offset = time * 400 - (gravity * time * time) * 0.5;
            offset -= range * dir[2];
            if (range < 512) {
                d += offset + 15;
                if (offset > 0) p += 80;
                else p += offset + 30;
                e += offset + 50;
            } else if (range < 1024) {
                if (offset > 0) { d += 10; e += 20; }
            } else { d -= 100; p -= 60; e -= 100; }
        }
        if (visible) {
            if (active == 5) { d += 300; p += 300; e += 300; }
            else if (loaded && active != 0) { d -= 70; p -= 70; e -= 70; }
        }
        if (d + duel > bestDuel) { wDuel = 5; bestDuel = d + duel; }
        if (p + pros > bestPros) { wPros = 5; bestPros = p + pros; }
        if (e + evas > bestEvas) { wEvas = 5; bestEvas = e + evas; }
    }
    if ((weapons & 8) && owner->playerState->ammo[4] > 0) {
        d = 15; p = 0; e = 45;
        float angle = 0;
        if (dir[2] < 0) {
            angle = -10;
            if (range > 200) angle -= 50;
        }
        if (dir[2] > 0) angle += 30;
        if (dir[2] > 0.5) angle += 45;
        if (dir[2] > 0.7) angle += 40;
        d += angle; p += angle; e += angle;
        if (owner->playerState->ammo[4] > 5) { d += 10; e += 20; }
        if (range < 256) { d += 10; e += 75; }
        else if (range < 512) e += 15;
        else if (range < 1024) d -= 10;
        else { d -= 20; e -= 15; }
        if (visible) {
            if (active == 3) { d += 100; p += 100; e += 100; }
            else if (loaded && active != 0) { d -= 200; p -= 200; e -= 200; }
        }
        if (d + duel > bestDuel) { wDuel = 3; bestDuel = d + duel; }
        if (p + pros > bestPros) { wPros = 3; bestPros = p + pros; }
        if (e + evas > bestEvas) { wEvas = 3; bestEvas = e + evas; }
    }
    if ((weapons & 2) && owner->playerState->ammo[3] > 0) {
        d = 15; p = 90; e = 5;
        if (owner->playerState->ammo[3] > 15) { d = 20; p = 110; }
        if (owner->playerState->ammo[3] > 50) { d += 15; p += 40; }
        if (range < 256) { d += 20; p += 70; }
        else if (range < 512) { d += 10; p += 40; }
        if (visible) {
            if (active == 1) { d += 200; p += 200; e += 200; }
            else if (loaded && active != 0) { d -= 200; p -= 200; e -= 200; }
        }
        if (d + duel > bestDuel) { wDuel = 1; bestDuel = d + duel; }
        if (p + pros > bestPros) { wPros = 1; bestPros = p + pros; }
        if (e + evas > bestEvas) { wEvas = 1; bestEvas = e + evas; }
    }
    if ((weapons & 64) && owner->playerState->ammo[2] > 0) {
        d = 15; p = 80; e = 5;
        if (owner->playerState->ammo[2] > 15) { d = 30; p = 110; e = 10; }
        if (owner->playerState->ammo[2] > 50) { d += 10; p += 50; e += 25; }
        if (owner->playerState->ammo[2] > 100) { d += 10; p += 25; }
        if (range < 256) { d += 20; p += 100; e += 15; }
        else if (range < 512) { d -= 10; p += 70; e += 25; }
        if (visible) {
            if (active == 6) { d += 200; p += 200; e += 200; }
            else if (loaded && active != 0) { d -= 100; p -= 100; e -= 100; }
        }
        if (d + duel > bestDuel) { wDuel = 6; bestDuel = d + duel; }
        if (p + pros > bestPros) { wPros = 6; bestPros = p + pros; }
        if (e + evas > bestEvas) { wEvas = 6; bestEvas = e + evas; }
    }
    if ((weapons & 128) && owner->playerState->ammo[6] > 0) {
        d = 25; p = 90; e = 15;
        if (owner->playerState->ammo[6] > 15) { d = 50; p = 120; }
        if (owner->playerState->ammo[6] > 50) { d += 75; p += 50; }
        if (range < 256) { d += 80; p += 120; }
        else if (range < 512) { d += 40; p += 40; }
        if (visible) {
            if (active == 7) { d += 350; p += 350; e += 350; }
            else if (loaded && active != 0) { d -= 40; p -= 40; e -= 40; }
        }
        if (d + duel > bestDuel) { wDuel = 7; bestDuel = d + duel; }
        if (p + pros > bestPros) { wPros = 7; bestPros = p + pros; }
        if (e + evas > bestEvas) { wEvas = 7; bestEvas = e + evas; }
    }
    if (duelWeapon) *duelWeapon = wDuel;
    if (duelScore) *duelScore = duel;
    if (prosWeapon) *prosWeapon = wPros;
    if (prosScore) *prosScore = pros;
    if (evasWeapon) *evasWeapon = wEvas;
    if (evasScore) *evasScore = evas;
}

} // extern "C"
