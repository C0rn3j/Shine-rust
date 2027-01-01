#include "ideal_classes.h"
#include "entity_client.h"
#include "server_waypoints.h"
#include "ai_weapon_helpers.h"

// Keep this callback in its own unit. VC6 changes the two reloads at 1008fa38
// when other combat callbacks or even bot_movement.h precede it.
extern CReferenceMap g_sBotWaypointGraph;
extern int g_nWaypoint_search_gen;
typedef CIdealCircumstance State;
typedef CIdealObjective Goal;

void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);
extern "C" {
float ScoreBotItemGoalVariantD(int, CEntity*, CIdealObject*, CEntity*);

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

// VC6/x86: use the same binary32 mantissa lookup and exponent adjustment as the engine.
static inline float Root(float square) {
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return square;
}

static inline void NormalizeFromSquare(float* v, float square) {
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    scale *= 1.5f - scale * scale * (square * 0.5f);
    if (scale) {
        v[0] *= scale;
        v[1] *= scale;
        v[2] *= scale;
    }
}

void AICallback_Gregor_FightingPros_GetTargetsFild(Goal* goal) {
    goal->ValidateEnemy();
    CEntity* enemy = (CEntity*)goal->enemy;
    CEntity* bot = goal->world->owner;
    if (!enemy) return;
    State* state = (State*)goal->GetCircumstance("C_EnemyState", enemy);
    goal->GetCircumstance("C_EnemyPredict", enemy);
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
    float initial = DistanceSq(bot->origin, pos);
    CWaypointNode* start = bot->currentWaypoint;
    if (!start) return;
    CWaypointNode *nodes[256], *other[256];
    // The DLL relies on the nearby-item list having at most 24 eligible entries.
    State* items[24];
    State* nearby = (State*)goal->GetCircumstance("C_Nearst_Items", 0);
    int itemCount = 0;
    if (nearby) {
        for (int j = 0; j < nearby->lastValue; ++j) {
            CEntity* ent = (CEntity*)nearby->ReadDword(j);
            State* item = (State*)goal->GetCircumstance("C_ItemState", ent);
            if (item && item->ReadFloat(1) <= g_flServer_game_time && item->key &&
                ((CEntity*)item->key)->currentWaypoint)
                items[itemCount++] = item;
        }
    }

    int n = start->CollectWaypointsBfs(nodes, 256, 12);
    int i;
    for (i = 0; i < n; ++i) {
        float d = DistanceSq(pos, nodes[i]->origin);
        if (d < 10000) d = 10000;
        float relative = initial / (d + 10000);
        if (relative > 20) relative = 20;
        nodes[i]->landingScore = relative * 10;
    }
    for (i = 0; i < itemCount; ++i) {
        State* item = items[i];
        CEntity* ent = (CEntity*)item->key;
        int type = ent->spawnParam;
        float score = ScoreBotItemGoalVariantD(type, bot, goal, ent);
        if (score > 0) ((CEntity*)item->key)->currentWaypoint->landingScore += score;
    }

    // The enemy search stamps nodes with the generation and hop count used below.
    target->CollectWaypointsBfs(other, 256, 12);
    if (n <= 0) return;
    float forward[3];
    AnglesToForwardRightUpVectors(enemy->playerState->viewAngles, forward, 0, 0);

    CWaypointNode* best = 0;
    float highest = -1000000;
    for (i = 0; i < n; ++i) {
        if (nodes[i]->searchGeneration == g_nWaypoint_search_gen)
            nodes[i]->landingScore += (4 - nodes[i]->hops) * 50;
        else
            nodes[i]->landingScore -= 400;
        if (bot->inWater > 0 && nodes[i]->origin[2] > bot->origin[2] + 40) {
            float lift = nodes[i]->origin[2] - (bot->origin[2] + 40);
            if (lift > 256) lift = 256;
            nodes[i]->landingScore += lift * 1.2;
        }
        if (nodes[i]->hasWater) nodes[i]->landingScore -= 450;
        if (nodes[i]->poiType == 7) nodes[i]->landingScore -= 1000; // Ladder
        float height = (nodes[i]->origin[2] - bot->origin[2]) * 0.3;
        if (height > 512)
            height = 512;
        else if (height < -512)
            height = -512;
        nodes[i]->landingScore += height;

        float delta[3];
        SUB(nodes[i]->origin, pos, delta);
        float square = DOT(delta, delta);
        float distance = Root(square);
        float value = ScoreWeaponRangeEffectiveness(GetEntityActiveWeaponIndex(bot), distance);
        nodes[i]->landingScore += value * 200;
        if (distance < 1000) nodes[i]->landingScore += (1000 - distance) * 0.1;
        nodes[i]->landingScore += delta[2] * 0.05;

        NormalizeFromSquare(delta, DOT(delta, delta));
        float dot = DOT(forward, delta);
        nodes[i]->landingScore += (1 - dot) * 200;
        float side = 1 - dot * dot;
        if (side < 0)
            side = 0;
        else {
            side *= side;
            side *= side;
        }
        nodes[i]->landingScore += side * 250;
        if (nodes[i]->landingScore > highest) {
            highest = nodes[i]->landingScore;
            best = nodes[i];
        }
    }

    float destination[3];
    COPY(best->origin, destination);
    goal->moveTo = 1; // MOVE_TO_TARG_POI
    COPY(destination, goal->point);
    goal->SetStorageDword(1, target->number);
    for (i = 0; i < itemCount; ++i) {
        if (best == ((CEntity*)items[i]->key)->currentWaypoint) {
            goal->moveTo = 6; // MOVE_TO_TARGITEM
            goal->item = (CEntity*)items[i]->key;
            break;
        }
    }
}
} // extern "C"
