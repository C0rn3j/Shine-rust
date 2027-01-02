#include "ideal_classes.h"
#include "entity_client.h"
#include "server_waypoints.h"
#include "ai_weapon_helpers.h"
#include "bot_combat_math.h"
#include "bot_combat_waypoints.h"

// Keep this callback in its own unit. VC6 changes the two reloads at 1008fa38
// when other combat callbacks or even bot_movement.h precede it.
extern int g_nWaypoint_search_gen;
typedef CIdealCircumstance State;
typedef CIdealObjective Goal;

void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);
extern "C" {

void AICallback_Gregor_FightingPros_GetTargetsFild(Goal* goal) {
    goal->ValidateEnemy();
    CEntity* enemy = (CEntity*)goal->enemy;
    CEntity* bot = goal->world->owner;
    if (!enemy) return;
    State* state = (State*)goal->GetCircumstance("C_EnemyState", enemy);
    goal->GetCircumstance("C_EnemyPredict", enemy);
    if (!state || !state->key) return;
    float pos[3];
    CWaypointNode* target = UpdateEnemyWaypoint(state, enemy, pos);

    if (!target) return;
    float initial = DistanceSq(bot->origin, pos);
    CWaypointNode* start = bot->currentWaypoint;
    if (!start) return;
    CWaypointNode *nodes[256], *other[256];
    // The DLL relies on the nearby-item list having at most 24 eligible entries.
    State* items[24];
    int itemCount = CollectCombatItems(goal, items);

    int n = start->CollectWaypointsBfs(nodes, 256, 12);
    int i;
    for (i = 0; i < n; ++i) {
        float d = DistanceSq(pos, nodes[i]->origin);
        if (d < 10000) d = 10000;
        float relative = initial / (d + 10000);
        if (relative > 20) relative = 20;
        nodes[i]->landingScore = relative * 10;
    }
    ScoreCombatItems(goal, bot, items, itemCount);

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
    goal->moveTo = MOVE_TO_TARG_POI;
    COPY(destination, goal->point);
    goal->SetStorageDword(1, target->number);
    SelectWaypointItem(goal, best, items, itemCount);
}
} // extern "C"
