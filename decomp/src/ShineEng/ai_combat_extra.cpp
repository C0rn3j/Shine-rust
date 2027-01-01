#include "ideal_classes.h"
#include "bot_movement.h"
#include "waypoint_types.h"
#include "entity_client.h"
#include "server_waypoints.h"
#include "ai_weapon_helpers.h"

extern CReferenceMap g_sBotWaypointGraph;
extern int g_nWaypoint_search_gen;
typedef CIdealOperationEntry Operation;
typedef CIdealCircumstance State;
typedef CIdealObjective Goal;

extern "C" {
extern float g_flServer_game_time;
extern unsigned g_aFastSqrtMantissaTable[];
extern CEntity** g_ppServer_entities;
double __cdecl fabs(double);
#pragma intrinsic(fabs)
float EvaluateBotItemPickupScore(int, CEntity*, CIdealObject*, CEntity*);
float ScoreBotItemGoalVariantC(int, CEntity*, CIdealObject*, CEntity*);
unsigned GetEntityUsableWeaponsMask(CEntity*);
float EvaluateEnemyThreatPower(CIdealObject*, float*);
float EvaluateBotCombatPower(CEntity*);
float GetEnemyEstimatedEffectiveHealth(CIdealObject*);

#define DOT(a, b) ((a)[0] * (b)[0] + (a)[1] * (b)[1] + (a)[2] * (b)[2])
#define SUB(a, b, v)                                                                                         \
    do {                                                                                                     \
        (v)[0] = (a)[0] - (b)[0];                                                                            \
        (v)[1] = (a)[1] - (b)[1];                                                                            \
        (v)[2] = (a)[2] - (b)[2];                                                                            \
    } while (0)
#define COPY(a, v)                                                                                           \
    do {                                                                                                     \
        (v)[0] = (a)[0];                                                                                     \
        (v)[1] = (a)[1];                                                                                     \
        (v)[2] = (a)[2];                                                                                     \
    } while (0)

static inline float DistanceSq(float* a, float* b) {
    float v[3];
    SUB(a, b, v);
    return DOT(v, v);
}

static inline bool Within(float* a, float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    if (x * x + y * y + z * z > radius * radius) return false;
    return true;
}

// VC6/x86: use the same binary32 mantissa lookup and exponent adjustment as the engine.
static inline float Root(float square) {
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return square;
}

static inline State* EnemyState(CIdealObject* obj, CEntity* enemy) {
    return (State*)obj->GetCircumstance("C_EnemyState", enemy);
}

static inline void PenalizeRespawn(CIdealRule* rule, Operation* op) {
    State* item = (State*)rule->GetCircumstance("C_ItemState", op->target);
    if (item) {
        float respawn = item->ReadFloat(1);
        if (respawn > g_flServer_game_time + 5)
            op->score -= 1500;
        else if (respawn > g_flServer_game_time)
            op->score -= (respawn + 5 - g_flServer_game_time) * 100;
    }
}

static __forceinline float LengthOfDelta(float* v) {
    float square = DOT(v, v);
    return Root(square);
}

void AICallback_Lr300_FightingEvas_GetTargetsFild(Goal* goal) {
    CEntity* bot = goal->world->owner;
    goal->ValidateEnemy();
    CEntity* enemy = (CEntity*)goal->enemy;
    if (!enemy) return;
    State* state = EnemyState(goal, enemy);
    if (!state || !state->key) return;
    float pos[3];

    COPY(state->points[0], pos);
    pos[2] += 30;
    CWaypointNode* target;
    unsigned char environment;
    if ((int)state->lastValue == 1) {
        target = enemy->currentWaypoint;
        environment = enemy->waypointEnvironment;
    } else {
        target = (CWaypointNode*)state->ReadDword(15);
        environment = (unsigned char)state->GetStorageWord0(14);
    }
    target = g_sBotWaypointGraph.SearchIdealWaypointGraph(
        pos, target, target ? target->groundObject : g_ppServer_entities[0], &environment, 0);
    state->WriteDword(15, (unsigned)target);
    state->SetStorageWord0(14, environment);

    if (!target) return;

    if (!bot->currentWaypoint) {
        float where[3];
        where[2] = bot->origin[2] + 30;
        where[0] = bot->origin[0];
        where[1] = bot->origin[1];
        bot->currentWaypoint = g_sBotWaypointGraph.FindNearestWaypointInGrid(where);
        if (!bot->currentWaypoint) return;
    }
    float initial = DistanceSq(bot->origin, pos) + 1000;
    CWaypointNode* other[256];
    State* items[24];
    State* nearby = (State*)goal->GetCircumstance("C_Nearst_Items", 0);
    int itemCount = 0;
    if (nearby) {
        for (int j = 0; j < nearby->lastValue; ++j) {
            CEntity* ent = (CEntity*)nearby->ReadDword(j);
            State* item = (State*)goal->GetCircumstance("C_ItemState", ent);
            if (item && item->ReadFloat(1) <= g_flServer_game_time && item->key &&
                ((CEntity*)item->key)->currentWaypoint) {
                items[itemCount] = item;
                ((CEntity*)item->key)->currentWaypoint->dropScore = 0;
                ++itemCount;
            }
        }
    }
    goal->world->RefreshBotVisibleWaypoints();
    int n = goal->world->visibleCount;
    int i;
    for (i = 0; i < n; ++i) {
        CWaypointNode* node = goal->world->visibleNodes[i];
        node->landingScore = (float)(node->hops * 10);
        float relative = DistanceSq(pos, node->origin) / initial - 1;
        if (relative > 20)
            relative = 20;
        else if (relative < 0)
            relative *= 20;
        node->landingScore += relative * 10;
    }
    target->CollectWaypointsBfs(other, 256, 12);
    if (n <= 0) return;
    State* threats = (State*)goal->GetCircumstance("C_Nearst_Enemy", 0);
    float highest = -1000000;
    CWaypointNode* best = 0;
    for (i = 0; i < n; ++i) {
        CWaypointNode* node = goal->world->visibleNodes[i];
        node->dropScore = 0;
        if (threats && threats->lastValue > 0) {
            for (int j = 0; j < threats->lastValue; ++j) {
                float origin[3];
                COPY(node->origin, origin);
                CEntity* ent = (CEntity*)threats->ReadDword(j);
                if (!ent) continue;
                State* threat = EnemyState(goal, ent);
                if (!threat || !threat->key) continue;
                float point[3];
                COPY(threat->points[0], point);
                if (Within(origin, point, 1024)) {
                    float diff[3];
                    SUB(origin, point, diff);
                    float d = LengthOfDelta(diff);
                    float penalty = 1024.0f - d;
                    node->dropScore -= penalty;
                }
            }
        }
        node->landingScore += node->dropScore;
        if (node->searchGeneration == g_nWaypoint_search_gen)
            node->landingScore += node->hops * 5;
        else
            node->landingScore += 200;
        if (bot->inWater > 0 && node->origin[2] > bot->origin[2] + 40) {
            float lift = node->origin[2] - (bot->origin[2] + 40);
            if (lift > 256) lift = 256;
            node->landingScore += lift * 1.2;
        }
        if (node->hasWater) node->landingScore -= 450;
        if (node->poiType == BotMovement::Ladder) node->landingScore -= 1000;
        float height = (node->origin[2] - bot->origin[2]) * 0.3;
        if (height > 512)
            height = 512;
        else if (height < -512)
            height = -512;
        node->landingScore =
            height + (node->landingScore + (256 - node->envPointCount) + (8 - node->neighborCount) * 10);
        if (node->groundObject) node->landingScore += 800;
        float delta[3];
        SUB(node->origin, pos, delta);
        node->landingScore += Root(DOT(delta, delta)) * 0.04;
        node->landingScore += delta[2] * 0.05;
        if (node->landingScore > highest) {
            highest = node->landingScore;
            best = node;
        }
    }
    for (i = 0; i < itemCount; ++i) {
        State* item = items[i];
        CEntity* ent = (CEntity*)item->key;
        int type = ent->spawnParam;
        float score = EvaluateBotItemPickupScore(type, bot, goal, ent);
        if (score > 0) {
            CWaypointNode* node = ((CEntity*)item->key)->currentWaypoint;
            if (node->dropScore > -1000) node->landingScore += (node->dropScore + 1000) * score * 0.003;
        }
    }
    float destination[3];
    COPY(best->origin, destination);
    goal->moveTo = MOVE_TO_TARG_POI;
    COPY(destination, goal->point);
    goal->SetStorageDword(1, target->number);
}

void AICallback_R_Lr300_BaseGetItem(CIdealRule* rule) {
    // VC6 keeps the last coordinate on the x87 stack when the array spans both cases.
    float direction[3];
    if (!rule) return;
    Operation* op = (Operation*)rule->field74;
    if (!op) return;
    CEntity* bot = rule->world->owner;
    if (!bot) return;
    CPlayerState* ps = bot->playerState;
    unsigned weapons = GetEntityUsableWeaponsMask(bot);
    switch (op->prototype->objectType) {
    case 6: {
        if (!op->target || op->target->entityType != 55) return;
        if (CheckEntityNeedsItemOrAmmo(op->target->spawnParam, bot)) {
            PenalizeRespawn(rule, op);
            float score = EvaluateBotItemPickupScore(op->target->spawnParam, bot, rule, op->target);
            op->score += (*(float*)&op->args[0] + 1) * score;
        } else
            op->score -= 100;
        break;
    }
    case 1: {
        CEntity* enemy = op->target;
        float threat = 0;
        float power = EvaluateBotCombatPower(bot);
        float health = 75;
        if (enemy) {
            State* state = EnemyState(rule, enemy);
            if (state && state->key) {
                direction[0] = state->points[0][0];
                direction[1] = state->points[0][1];
                float height = state->points[0][2];
                direction[0] -= bot->origin[0];
                direction[1] -= bot->origin[1];
                direction[2] = height - bot->origin[2];
                threat = EvaluateEnemyThreatPower(state, direction);
                health = state->ReadFloat(6);
            }
        }
        switch (op->prototype->subtype) {
        case 4:
            op->score += (40 - bot->health) * 2 + (50 - ps->stats[4]);
            if (health > bot->health) op->score += 20;
            break;
        case 2:
        case 3:
            if (!weapons)
                op->score -= 1000;
            else if (!(weapons & 0x170))
                op->score -= 500;
            if (ps->stats[4] < 20 && bot->health < 30)
                op->score -= 100;
            else if (ps->stats[4] >= 50 && bot->health >= 25)
                op->score += 50;
            else
                op->score -= 50;
            if (bot->health < 20)
                op->score -= 100;
            else if (bot->health < 50)
                op->score -= 10;
            if (!enemy) return;
            if (health < bot->health) op->score += 40;
            if (health < 75) {
                switch (op->prototype->subtype) {
                case 3:
                    op->score += 100 - health;
                case 2:
                    op->score += 100 - health;
                }
            }
            if (power > threat)
                op->score += (power - threat) * 0.1 + 40;
            else if (power < threat * 0.8)
                op->score -= (threat - power) * 0.1 + 40;
            break;
        }
        break;
    }
    }
}

void AICallback_R_Ron_BaseGetItem(CIdealRule* rule) {
    float direction[3];
    if (!rule) return;
    Operation* op = (Operation*)rule->field74;
    if (!op) return;
    CEntity* bot = rule->world->owner;
    if (!bot) return;
    CPlayerState* ps = bot->playerState;
    unsigned weapons = GetEntityUsableWeaponsMask(bot);
    switch (op->prototype->objectType) {
    case 6: {
        if (!op->target || op->target->entityType != 55) return;
        if (CheckEntityNeedsItemOrAmmo(op->target->spawnParam, bot)) {
            PenalizeRespawn(rule, op);
            float score = ScoreBotItemGoalVariantC(op->target->spawnParam, bot, rule, op->target);
            op->score += (*(float*)&op->args[0] + 1) * score;
        } else
            op->score -= 100;
        break;
    }
    case 1: {
        CEntity* enemy = op->target;
        float threat = 0;
        float power = EvaluateBotCombatPower(bot);
        float health = 75;
        if (enemy) {
            State* state = EnemyState(rule, enemy);
            if (state && state->key) {
                direction[0] = state->points[0][0];
                direction[1] = state->points[0][1];
                float height = state->points[0][2];
                direction[0] -= bot->origin[0];
                direction[1] -= bot->origin[1];
                direction[2] = height - bot->origin[2];
                threat = EvaluateEnemyThreatPower(state, direction);
                health = state->ReadFloat(6);
            }
        }
        switch (op->prototype->subtype) {
        case 4:
            op->score += (40 - bot->health) * 2 + (50 - ps->stats[4]);
            if (health > bot->health) op->score += 20;
            if (weapons & 0x172) op->score -= 170;
            break;
        case 2:
        case 3:
            if (!weapons)
                op->score -= 720;
            else if (!(weapons & 0x172))
                op->score -= 370;
            if (ps->stats[4] < 20 && bot->health < 30)
                op->score -= 100;
            else if (ps->stats[4] >= 50 && bot->health >= 25)
                op->score += 50;
            else
                op->score -= 50;
            if (bot->health < 20)
                op->score -= 100;
            else if (bot->health < 50)
                op->score -= 10;
            if (!enemy) return;
            if (health < bot->health) op->score += 40;
            if (health < 75) {
                switch (op->prototype->subtype) {
                case 3:
                    op->score += 100 - health;
                case 2:
                    op->score += 100 - health;
                }
            }
            if (power > threat)
                op->score += (power - threat) * 0.1 + 40;
            else if (power < threat * 0.8)
                op->score -= (threat - power) * 0.1 + 40;
            break;
        }
        break;
    }
    }
}

void AICallback_R_Ron_Fighting(CIdealRule* rule) {
    if (!rule) return;
    Operation* op = (Operation*)rule->field74;
    if (!op) return;
    CEntity* bot = rule->world->owner;
    if (!bot) return;
    CPlayerState* ps = bot->playerState;
    CEntity* current = bot->enemy;
    State* previous = 0;
    if (current) previous = EnemyState(rule, current);
    float health = 75;
    if (previous && previous->key) health = GetEnemyEstimatedEffectiveHealth(previous);
    switch (op->prototype->objectType) {
    case 6: {
        if (op->prototype->subtype || !op->target || op->target->entityType != 55) return;
        unsigned weapons = GetEntityUsableWeaponsMask(bot);
        op->score -= (80 - health) * 8;
        switch (op->target->spawnParam) {
        case 14:
        case 15:
        case 16:
        case 17:
        case 18:
        case 20:
        case 22:
        case 25:
            if (!weapons)
                op->score += 1500;
            else {
                unsigned flags = ps->stats[7];
                float ammo =
                    (float)((int)((flags >> 3) & 1) * ps->ammo[4] * 7 +
                            (int)((flags >> 4) & 1) * ps->ammo[5] * 8 +
                            (int)((flags >> 5) & 1) * ps->ammo[1] * 10 +
                            (int)((flags >> 6) & 1) * ps->ammo[2] + (int)((flags >> 1) & 1) * ps->ammo[3] +
                            (int)((flags >> 2) & 1) * ps->ammo[0]);
                if (ammo < 120) op->score += 120 - ammo;
            }
            break;
        case 5:
            if (ps->stats[2] == 1 && ps->ammo[3] < 80) op->score += (80 - ps->ammo[3]) * 1;
            break;
        case 6:
            if (ps->stats[2] == 2 && ps->ammo[0] < 10) op->score += (10 - ps->ammo[0]) * 4;
            break;
        case 7:
            if (ps->stats[2] == 5 && ps->ammo[1] < 17) op->score += (17 - ps->ammo[1]) * 10;
            break;
        case 8:
            if (ps->stats[2] == 3 && ps->ammo[4] < 7) op->score += (7 - ps->ammo[4]) * 10;
            break;
        case 9:
            if (ps->stats[2] == 6 && ps->ammo[2] < 120) op->score += (120 - ps->ammo[2]) * 2;
            break;
        case 10:
            if (ps->stats[2] == 4 && ps->ammo[5] < 5) op->score += (5 - ps->ammo[5]) * 10;
            break;
        case 11:
            if (ps->stats[2] == 7 && ps->ammo[6] < 100) op->score += (100 - ps->ammo[6]) * 7;
            break;
        }
        break;
    }
    case 1: {
        if (op->prototype->subtype == 1) op->score -= 200;
        CEntity* enemy = op->target;
        if (enemy) {
            State* state = EnemyState(rule, enemy);
            if (!state || !previous || !state->key || !previous->key) return;
            int oldVisible = (int)previous->lastValue;
            int visible = (int)state->lastValue;
            if (!visible && current != enemy) op->score -= 250;
            int skill = rule->world->GetIndexedClampedDigitFromAIString(1);
            if (enemy->entityType != 41 && current->entityType == 41) op->score += skill * 22 - 120;
            if (enemy != current && rule->parent) {
                float age = g_flServer_game_time - (((Goal*)rule->parent)->time - 35);
                if (age > 10)
                    age = 10;
                else if (age < 0)
                    age = 0;
                int focus = rule->world->GetIndexedClampedDigitFromAIString(3);
                if (oldVisible) {
                    float penalty = (12 - age - focus) * (focus * 15);
                    if (penalty > 0) {
                        if (age < 0.3) penalty *= 3;
                        op->score -= penalty;
                    }
                }
            }
            // Keep the comparison vectors local to the opponent scoring block.
            {
                CEntity* attacker = (CEntity*)state->ReadDword(8);
                CEntity* oldAttacker = (CEntity*)previous->ReadDword(8);
                float delta[3], prior[3];
                COPY(state->points[0], delta);
                COPY(previous->points[0], prior);
                SUB(delta, bot->origin, delta);
                SUB(prior, bot->origin, prior);
                float oldSquare = DOT(prior, prior);
                float square = DOT(delta, delta);
                if (oldSquare > square * 1.5)
                    op->score += oldSquare * 0.2 / (square + 1000) + 100.0;
                else if (oldSquare * 1.5 < square)
                    op->score -= square * 0.2 / (oldSquare + 1000) + 100.0;
                if (!oldVisible && visible == 1) {
                    op->score += 350;
                    if (square < 200000) op->score += (200000 - square) * 0.004;
                }
                float ratio = square / oldSquare;
                if (ratio > 10)
                    ratio = 10;
                else if (ratio < 0.1)
                    ratio = 0.1f;
                if (attacker == bot) {
                    op->score += ratio * 20;
                    if (oldAttacker != bot) op->score += 50;
                }
                if (oldAttacker != bot) {
                    int frags = bot->playerState->frags;
                    float diff = (float)(enemy->playerState->frags - frags);
                    float priorDiff = (float)(current->playerState->frags - frags);
                    op->score += (diff - priorDiff) * 12;
                }
                float oldPower = EvaluateEnemyThreatPower(previous, prior);
                float power = EvaluateEnemyThreatPower(state, delta);
                if (power > oldPower * 1.2) {
                    float bonus = power * ratio / oldPower;
                    if (bonus > 6) bonus = 6;
                    op->score += bonus * 30;
                } else if (power * 1.2 < oldPower) {
                    float penalty = oldPower * ratio / power;
                    if (penalty > 6) penalty = 6;
                    op->score -= penalty * 30;
                }
            }
            op->score -= (100 - health) * 3;
            float enemyHealth = GetEnemyEstimatedEffectiveHealth(state);
            op->score += (100 - enemyHealth) * 2;
        }

        break;
    }
    }
}

} // extern "C"
