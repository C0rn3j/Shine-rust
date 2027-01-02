#include "ideal_classes.h"
#include "bot_movement.h"
#include "waypoint_types.h"
#include "entity_client.h"
#include "bot_path.h"
#include "server_services.h"
#include "ai_weapon_helpers.h"

extern CReferenceMap g_sBotWaypointGraph;
extern int g_nWaypoint_search_gen;
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

extern "C" float ScoreBotItemGoalVariantA(int, CEntity*, CIdealObject*, CEntity*);

#define COPY3(a,b) (a)[0]=(b)[0]; (a)[1]=(b)[1]; (a)[2]=(b)[2]
#define SUB3(d,a,b) (d)[0]=(a)[0]-(b)[0]; (d)[1]=(a)[1]-(b)[1]; (d)[2]=(a)[2]-(b)[2]
#define DOT(a,b) ((a)[0]*(b)[0] + (a)[1]*(b)[1] + (a)[2]*(b)[2])

static inline float DistanceSquared(float* a, float* b) {
    Vector3 v;
    SUB3(v, a, b);
    return DOT(v, v);
}

static inline float QuickLength(float* v) {
    float square = DOT(v, v);
    unsigned bits = *(unsigned*)&square;
    if (!bits) return 0;
    *(unsigned*)&square = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return square;
}

static inline void NormalizeFast(float* v) {
    float square = DOT(v, v);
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

static inline void ScoreWater(CEntity* owner, CWaypointNode* node) {
    if (owner->inWater > 0 && node->origin[2] > owner->origin[2] + 40) {
        float rise = node->origin[2] - (owner->origin[2] + 40);
        if (rise > 256) rise = 256;
        node->landingScore += rise * 1.2;
    }
    if (node->hasWater) node->landingScore -= 450;
    if (node->poiType == BotMovement::Ladder) node->landingScore -= 1000;
}

static inline CIdealCircumstance* GetState(CIdealObject* obj, char* name, CEntity* entity) {
    return (CIdealCircumstance*)obj->GetCircumstance(name, entity);
}

static inline int CollectItems(CIdealObject* obj, CIdealCircumstance** items) {
    CIdealCircumstance* nearest = GetState(obj, "C_Nearst_Items", 0);
    int itemCount = 0;
    if (nearest) {
        for (int j = 0; j < nearest->lastValue; ++j) {
            CEntity* pickup = (CEntity*)nearest->ReadDword(j);
            CIdealCircumstance* item = GetState(obj, "C_ItemState", pickup);
            if (item && item->ReadFloat(1) <= g_flServer_game_time && item->key &&
                ((CEntity*)item->key)->currentWaypoint) items[itemCount++] = item;
        }
    }
    return itemCount;
}

static inline void ScoreItems(CIdealObject* obj, CEntity* owner,
                              CIdealCircumstance** items, int itemCount) {
    for (int k = 0; k < itemCount; ++k) {
        CIdealCircumstance* item = items[k];
        CEntity* target = (CEntity*)item->key;
        int type = target->spawnParam;
        float score = ScoreBotItemGoalVariantA(type, owner, obj, target);
        if (score > 0) ((CEntity*)item->key)->currentWaypoint->landingScore += score;
    }
}

static inline void ChooseItem(CIdealObjective* obj, CWaypointNode* best,
                              CIdealCircumstance** items, int itemCount) {
    for (int m = 0; m < itemCount; ++m) {
        if (best == ((CEntity*)items[m]->key)->currentWaypoint) {
            obj->moveTo = MOVE_TO_TARGITEM;
            obj->item = (CEntity*)items[m]->key;
            break;
        }
    }
}

// Both callbacks reload the world pointer in each waypoint loop. Using the
// objective and base object views below preserves VC6's base/index order.
extern "C" {

void AICallback_Baster_FightingEvas_GetTargetsFild(CIdealObjective* obj) {
    obj->ValidateEnemy();
    CIdealObject* self = obj;
    CEntity* enemy = obj->enemy;
    CEntity* owner = self->world->owner;
    if (!enemy) return;
    CIdealCircumstance* state = GetState(self, "C_EnemyState", enemy);
    GetState(self, "C_EnemyPredict", enemy);
    if (!state || !state->key) return;
    Vector3 point, position;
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
        Vector3 origin;
        origin[2] = owner->origin[2] + 30;
        origin[0] = owner->origin[0];
        origin[1] = owner->origin[1];
        owner->currentWaypoint = g_sBotWaypointGraph.FindNearestWaypointInGrid(origin);
        if (!owner->currentWaypoint) return;
    }

    float base = DistanceSquared(owner->origin, point) + 1000;
    CIdealCircumstance* items[24];
    int itemCount = CollectItems(self, items);

    self->world->RefreshBotVisibleWaypoints();
    int count = self->world->visibleWaypoints.count;
    int i;
    for (i = 0; i < count; ++i) {
        CWaypointNode* node = self->world->visibleWaypoints.nodes[i];
        node->landingScore = node->hops * 10;
        float ratio = DistanceSquared(point, node->origin) / base - 1;
        if (ratio > 20) ratio = 20;
        else if (ratio < 0) ratio *= 20;
        node->landingScore += ratio * 10;
    }
    ScoreItems(self, owner, items, itemCount);

    CWaypointNode* nearby[256];
    start->CollectWaypointsBfs(nearby, 256, 12);
    if (count <= 0) return;
    float bestScore = -1000000;
    CWaypointNode* best = 0;
    for (i = 0; i < count; ++i) {
        CWaypointNode* node = self->world->visibleWaypoints.nodes[i];
        if (node->searchGeneration == g_nWaypoint_search_gen)
            node->landingScore += node->hops * 5;
        else node->landingScore += 200;
        ScoreWater(owner, node);
        float height = (node->origin[2] - owner->origin[2]) * 0.3;
        if (height > 512) height = 512;
        else if (height < -512) height = -512;
        float bonus = (8 - node->neighborCount) * 10 + (float)(256 - node->envPointCount);
        node->landingScore = height + (node->landingScore + bonus);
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
    self->SetStorageDword(1, start->number);
    ChooseItem(obj, best, items, itemCount);
}

void AICallback_Baster_FightingPros_GetTargetsFild(CIdealObjective* obj) {
    obj->ValidateEnemy();
    CIdealObject* self = obj;
    CEntity* enemy = obj->enemy;
    CEntity* owner = self->world->owner;
    if (!enemy) return;
    CIdealCircumstance* state = GetState(self, "C_EnemyState", enemy);
    CIdealCircumstance* predict = GetState(self, "C_EnemyPredict", enemy);
    if (!state || !state->key) return;
    Vector3 point;
    COPY3(point, state->points[0]);
    point[2] += 30;
    // Keep VC6's __ftol before the enemy waypoint load.
    const volatile float& lastValue = state->lastValue;
    int visible = (int)lastValue;
    CWaypointNode* start = enemy->currentWaypoint;
    // Slot 14 receives an uninitialized byte when the enemy is out of sight.
    unsigned char env;
    if (visible == 1) {
        env = enemy->waypointEnvironment;
        start = g_sBotWaypointGraph.SearchIdealWaypointGraph(
            point, start, start ? start->groundObject : g_ppServer_entities[0], &env, 0);
    } else if (predict) {
        CIdealExtendedData* data = predict->extended;
        state->ReadFloat(11);
        data->values[0] = g_flServer_game_time + 5;
        data->Dispatch(0);
        Vector3 predicted;
        COPY3(predicted, data->vectors[0]);
        predicted[2] += 32;
        start = g_sBotWaypointGraph.SearchIdealWaypointGraph(predicted, 0, 0, 0, 0);
    }
    state->WriteDword(15, (unsigned)start);
    state->SetStorageWord0(14, env);
    if (!start) return;

    float base = DistanceSquared(owner->origin, point);
    if (!owner->currentWaypoint) return;

    CIdealCircumstance* items[24];
    int itemCount = CollectItems(self, items);

    self->world->RefreshBotVisibleWaypoints();
    int count = self->world->visibleWaypoints.count;
    int i;
    for (i = 0; i < count; ++i) {
        CWaypointNode* node = obj->world->visibleWaypoints.nodes[i];
        float square = DistanceSquared(point, node->origin);
        if (square < 10000) square = 10000;
        float ratio = base / (square + 10000);
        if (ratio > 20) ratio = 20;
        node->landingScore = ratio * 10;
    }
    ScoreItems(self, owner, items, itemCount);

    CWaypointNode* nearby[256];
    start->CollectWaypointsBfs(nearby, 256, 12);
    if (count <= 0) return;
    Vector3 forward;
    AnglesToForwardRightUpVectors(enemy->playerState->viewAngles, forward, 0, 0);
    float bestScore = -1000000;
    CWaypointNode* best = 0;
    for (i = 0; i < count; ++i) {
        CWaypointNode* node = obj->world->visibleWaypoints.nodes[i];
        if (node->searchGeneration == g_nWaypoint_search_gen)
            node->landingScore += (4 - node->hops) * 50;
        else node->landingScore -= 400;
        ScoreWater(owner, node);
        float height = (node->origin[2] - owner->origin[2]) * 0.3;
        if (height > 512) height = 512;
        else if (height < -512) height = -512;
        node->landingScore += height;
        Vector3 delta;
        SUB3(delta, node->origin, point);
        float distance = QuickLength(delta);
        node->landingScore +=
            ScoreWeaponRangeEffectiveness(GetEntityActiveWeaponIndex(owner), distance) * 200;
        if (distance < 1000) node->landingScore += (1000 - distance) * 0.1;
        node->landingScore += delta[2] * 0.05;
        NormalizeFast(delta);
        float facing = DOT(forward, delta);
        node->landingScore += (1 - facing) * 200;
        float side = 1 - facing * facing;
        if (side < 0) side = 0;
        else { side *= side; side *= side; }
        node->landingScore += side * 250;
        if (node->landingScore > bestScore) {
            bestScore = node->landingScore;
            best = node;
        }
    }

    Vector3 position;
    COPY3(position, best->origin);
    obj->moveTo = MOVE_TO_TARG_POI;
    COPY3(obj->point, position);
    self->SetStorageDword(1, start->number);
    ChooseItem(obj, best, items, itemCount);
}

}
