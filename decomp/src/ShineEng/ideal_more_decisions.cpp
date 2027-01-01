#include "ideal_classes.h"
#include "bot_movement.h"
#include "waypoint_types.h"
#include "entity_client.h"
#include "bot_path.h"
#include "server_services.h"
#include "ai_weapon_helpers.h"

extern CReferenceMap g_sBotWaypointGraph;
extern int g_nWaypoint_search_gen;

extern "C" {
float ScoreBotItemGoalVariantA(int, CEntity*, CIdealObject*, CEntity*);
float ScoreBotItemGoalVariantB(int, CEntity*, CIdealObject*, CEntity*);
unsigned GetEntityUsableWeaponsMask(CEntity*);
float EvaluateBotCombatPower(CEntity*);
float EvaluateEnemyThreatPower(CIdealObject*, float*);
}

#define COPY3(a,b) (a)[0]=(b)[0]; (a)[1]=(b)[1]; (a)[2]=(b)[2]
#define SUB3(d,a,b) (d)[0]=(a)[0]-(b)[0]; (d)[1]=(a)[1]-(b)[1]; (d)[2]=(a)[2]-(b)[2]
#define DOT(a,b) ((a)[0]*(b)[0] + (a)[1]*(b)[1] + (a)[2]*(b)[2])

static inline float DistanceSquared(float* a, float* b) {
    float v[3];
    SUB3(v,a,b);
    return DOT(v,v);
}

#define GET_STATE(obj, name, entity) ((CIdealCircumstance*)(obj)->GetCircumstance(name, entity))

static inline float QuickLength(float* v) {
    float square = DOT(v,v);
    unsigned bits = *(unsigned*)&square;
    if (!bits) return 0;
    *(unsigned*)&square = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return square;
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

#define ITEM_WEIGHT (*(float*)&op->args[0])

extern "C" {

void AICallback_R_Baster_BaseGetItem(CIdealObject* rule, int, int, int) {
    if (!rule) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)((CIdealRule*)rule)->field74;
    if (!op) return;
    CEntity* owner = rule->world->owner;
    if (!owner) return;
    CPlayerState* ps = owner->playerState;
    switch (op->prototype->objectType) {
    case 1: {
        float position[3];
        CEntity* enemy = op->target;
        float threat = 0, power = EvaluateBotCombatPower(owner);
        float health = 75;
        if (enemy) {
            CIdealCircumstance* state = GET_STATE(rule, "C_EnemyState", enemy);
            if (state && state->key) {
                COPY3(position, state->points[0]);
                SUB3(position, position, owner->origin);
                threat = EvaluateEnemyThreatPower(state, position);
                health = state->ReadFloat(6);
            }
        }
        switch (op->prototype->subtype) {
        case 2: case 3:
            if (!ps->stats[7]) op->score -= 120;
            else if (!(ps->stats[7] & 0xe8)) op->score -= 70;
            if (ps->stats[4] < 20 && owner->health < 30) op->score -= 100;
            else if (ps->stats[4] >= 50 && owner->health >= 25) op->score += 50;
            else op->score -= 50;
            if (owner->health < 20) op->score -= 100;
            else if (owner->health < 50) op->score -= 10;
            if (!enemy) return;
            if (health < owner->health) op->score += 40;
            if (health < 75) {
                switch (op->prototype->subtype) {
                case 3: op->score += 100 - health; // fall through
                case 2: op->score += 100 - health; break;
                }
            }
            if (power > threat) op->score += (power - threat) * 0.1 + 40;
            else if (power < threat * 0.8) op->score -= (threat - power) * 0.1 + 40;
            break;
        case 4:
            op->score += (40 - owner->health) * 2 + (50 - ps->stats[4]);
            if (health > owner->health) op->score += 20;
            break;
        }
        break;
    }
    case 6:
        if (!op->target || op->target->entityType != 55) return;
        if (CheckEntityNeedsItemOrAmmo(op->target->spawnParam, owner)) {
            CIdealCircumstance* state = GET_STATE(rule, "C_ItemState", op->target);
            if (state) {
                float time = state->ReadFloat(1);
                if (time > g_flServer_game_time + 5) op->score -= 1500;
                else if (time > g_flServer_game_time) op->score -= (time + 5 - g_flServer_game_time) * 100;
            }
            float goal = ScoreBotItemGoalVariantA(op->target->spawnParam, owner, rule, op->target);
            op->score += goal * (ITEM_WEIGHT + 1);
        } else op->score -= 100;
        break;
    }
}

void AICallback_Mario_FightingEvas_GetTargetsFild(CIdealObjective* obj) {
    obj->ValidateEnemy();
    CEntity* enemy = (CEntity*)obj->enemy;
    CEntity* owner = obj->world->owner;
    if (!enemy) return;
    CIdealCircumstance* state = GET_STATE(obj, "C_EnemyState", enemy);
    if (!state || !state->key) return;
    float point[3], position[3];
    COPY3(point, state->points[0]);
    point[2] += 30;
    CWaypointNode* start;
    unsigned char env;
    if ((int)state->lastValue == 1) {
        start = enemy->currentWaypoint;
        env = enemy->waypointEnvironment;
    } else {
        start = (CWaypointNode*)state->ReadDword(15);
        env = (unsigned char)state->GetStorageWord0(14);
    }
    start = g_sBotWaypointGraph.SearchIdealWaypointGraph(
        point, start, start ? start->groundObject : g_ppServer_entities[0], &env, 0);
    state->WriteDword(15, (unsigned)start);
    state->SetStorageWord0(14, env);
    if (!start) return;
    if (!owner->currentWaypoint) {
        float origin[3];
        origin[2] = owner->origin[2] + 30;
        origin[0] = owner->origin[0];
        origin[1] = owner->origin[1];
        owner->currentWaypoint = g_sBotWaypointGraph.FindNearestWaypointInGrid(origin);
        if (!owner->currentWaypoint) return;
    }
    float base = DistanceSquared(owner->origin, point) + 1000;
    obj->world->RefreshBotVisibleWaypoints();
    int count = obj->world->visibleCount;
    for (int i = 0; i < count; ++i) {
        CWaypointNode* node = obj->world->visibleNodes[i];
        node->landingScore = node->hops * 10;
        float ratio = DistanceSquared(point, node->origin) / base - 1;
        if (ratio > 20) ratio = 20;
        else if (ratio < 0) ratio *= 20;
        node->landingScore += ratio * 10;
    }
    CWaypointNode* nearby[256];
    start->CollectWaypointsBfs(nearby, 256, 12);
    if (count <= 0) return;
    float bestScore = -1000000;
    CWaypointNode* best = 0;
    for (i = 0; i < count; ++i) {
        CWaypointNode* node = obj->world->visibleNodes[i];
        if (node->searchGeneration == g_nWaypoint_search_gen)
            node->landingScore += node->hops * 5;
        else node->landingScore += 200;
        WAYPOINT_WATER(1.2);
        WAYPOINT_HEIGHT;
        float bonus = (8 - node->neighborCount) * 10 + (float)(256 - node->envPointCount) + height;
        node->landingScore += bonus;
        if (node->groundObject) node->landingScore -= 500;
        SUB3(position, node->origin, point);
        float distance = QuickLength(position);
        node->landingScore = position[2] * 0.05 + (distance * 0.04 + node->landingScore);
        if (node->landingScore > bestScore) {
            bestScore = node->landingScore;
            best = node;
        }
    }
    COPY3(position, best->origin);
    obj->moveTo = MOVE_TO_TARG_POI;
    COPY3(obj->point, position);
    obj->SetStorageDword(1, start->number);
}

void AICallback_R_Mario_BaseGetItem(CIdealObject* rule, int, int procedure, int) {
    if (!rule) return;
    CIdealOperationEntry* op = (CIdealOperationEntry*)((CIdealRule*)rule)->field74;
    if (!op) return;
    CEntity* owner = rule->world->owner;
    if (!owner) return;
    CPlayerState* ps = owner->playerState;
    unsigned weapons = GetEntityUsableWeaponsMask(owner);
    switch (op->prototype->objectType) {
    case 6: {
        if (!op->target) return;
        switch (op->prototype->subtype) {
        case 1: case 2:
            if (!weapons) op->score -= 80;
            else if (!(weapons & 0x1f4)) op->score -= 40;
            if (ps->stats[4] < 20 && owner->health < 30) op->score -= 20;
            else if (ps->stats[4] < 50 || owner->health < 25) op->score -= 10;
            return;
        case 0: break;
        default: return;
        }
        if (op->target->entityType != 55) return;
        if (CheckEntityNeedsItemOrAmmo(op->target->spawnParam, owner)) {
            CIdealCircumstance* state = GET_STATE(rule, "C_ItemState", op->target);
            if (state) {
                float time = state->ReadFloat(1);
                if (time > g_flServer_game_time + 5) op->score -= 1500;
                else if (time > g_flServer_game_time) op->score -= (time + 5 - g_flServer_game_time) * 100;
            }
            float goal = ScoreBotItemGoalVariantB(op->target->spawnParam, owner, rule, op->target);
            op->score += goal * (ITEM_WEIGHT + 1);
        } else op->score -= 1000;
        break;
    }
    case 1: {
        float position[3];
        CEntity* enemy = op->target;
        float threat = 0, power = EvaluateBotCombatPower(owner);
        float health = 75;
        if (enemy) {
            // Invoke passes the procedure in the third slot. Mario uses it for this lookup.
            CIdealCircumstance* state = GET_STATE((CIdealProcedure*)procedure, "C_EnemyState", enemy);
            if (state && state->key) {
                COPY3(position, state->points[0]);
                SUB3(position, position, owner->origin);
                threat = EvaluateEnemyThreatPower(state, position);
                health = state->ReadFloat(6);
            }
        }
        switch (op->prototype->subtype) {
        case 2: case 3:
            if (!weapons) op->score -= 800;
            else if (!(weapons & 0x174)) op->score -= 400;
            if (ps->stats[4] < 20 && owner->health < 30) op->score -= 70;
            else if (ps->stats[4] >= 50 && owner->health >= 25) op->score += 150;
            else op->score -= 30;
            if (owner->health < 20) op->score -= 50;
            else if (owner->health < 40) op->score -= 10;
            if (!enemy) return;
            if (health < owner->health * 0.7) op->score += 240;
            if (health < 75) {
                switch (op->prototype->subtype) {
                case 3: op->score += 100 - health; // fall through
                case 2: op->score += 100 - health; break;
                }
            }
            if (power * 1.5 > threat) op->score += (power * 2 - threat) * 0.1 + 140;
            else if (power < threat * 0.5) op->score -= (threat - power) * 0.1 + 40;
            break;
        case 4:
            if (weapons) op->score -= 80;
            if (weapons & 0x174) op->score -= 180;
            op->score += (40 - owner->health) * 2 + (50 - ps->stats[4]);
            if (health > owner->health * 2) op->score += 80;
            break;
        }
        break;
    }
    }
}

} // extern "C"
