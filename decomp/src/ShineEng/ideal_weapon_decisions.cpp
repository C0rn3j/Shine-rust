#include "ideal_classes.h"
#include "bot_movement.h"
#include "waypoint_types.h"
#include "ideal_path_controls.h"
#include "waypoint_targets.h"
#include "entity_client.h"
#include "guard.h"
#include "bot_path.h"
#include "server_services.h"
#include "ai_weapon_helpers.h"

extern "C" double __cdecl fabs(double);
#pragma intrinsic(fabs)

extern CReferenceMap g_sBotWaypointGraph;
extern int g_nWaypoint_search_gen;
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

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

#define WAYPOINT_HEIGHT \
    float height = (node->origin[2] - owner->origin[2]) * 0.3; \
    if (height > 512) height = 512; \
    else if (height < -512) height = -512

#define WATER_RISE(weight) \
    if (owner->inWater > 0 && node->origin[2] > owner->origin[2] + 40) { \
        float rise = node->origin[2] - (owner->origin[2] + 40); \
        if (rise > 256) rise = 256; \
        node->landingScore += rise * weight; \
    }

static inline bool NearPoint(float* a, float* b, double radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    return z*z + y*y + x*x <= (float)(radius*radius);
}

extern "C" {

static __forceinline void RefreshItemWaypoint(CEntity* item) {
    float center[3];
    float* origin = item->origin;
    center[0] = item->maxs[0] + item->mins[0];
    center[1] = item->maxs[1] + item->mins[1];
    center[2] = item->maxs[2] + item->mins[2];
    center[0] = center[0] * 0.5f + origin[0];
    center[1] = center[1] * 0.5f + origin[1];
    center[2] = center[2] * 0.5f + origin[2];
    center[2] += 30;
    item->currentWaypoint = g_sBotWaypointGraph.SearchIdealWaypointGraph(
        center, item->currentWaypoint, item->groundEntity, &item->waypointEnvironment, 0);
}

void AICallback_TakeNearItem_Think(CIdealObject* obj) {
    SHINE_GUARD("AIF_OBJ_TakeNearItem_Think") {
        obj->nextThink = g_flServer_game_time + 0.3;
        CIdealWorld* world = obj->world;
        CEntity* bot = world->owner;
        if (bot->health <= 0 || (!(bot->flags & BotMovement::Grounded) && !bot->inWater) ||
            !world->path.stuck || world->path.direct || world->path.count < 3 ||
            world->path.count - world->path.cursor < 2 || !bot->currentWaypoint) return;
        CIdealCircumstance* nearest = GET_STATE(obj, "C_Nearst_Items", 0);
        if (nearest && nearest->lastValue >= 0 && !world->path.stuck && !world->path.direct && world->path.count > 2) {
            ++g_nWaypoint_search_gen;
            for (int i = world->path.cursor; i < world->path.count - 1; ++i) {
                if (!world->path.targets[i].type) {
                    world->path.targets[i].node->searchGeneration = g_nWaypoint_search_gen;
                    world->path.targets[i].node->hops = i;
                }
            }
            // The original advances the generation again before checking membership.
            ++g_nWaypoint_search_gen;
            for (i = 0; i < nearest->lastValue; ++i) {
                CEntity* item = (CEntity*)nearest->ReadDword(i);
                CIdealCircumstance* state = GET_STATE(obj, "C_ItemState", item);
                if (!state || !state->key) continue;
                RefreshItemWaypoint(item);
                CWaypointNode* node = item->currentWaypoint;
                if (!node || node->searchGeneration != g_nWaypoint_search_gen ||
                    node->hops >= world->path.count || node->hops <= world->path.cursor ||
                    node != world->path.targets[node->hops].node ||
                    world->path.targets[node->hops].type != CHANGE_BY_RPOINT ||
                    (world->path.targets[node->hops].flags & BotMovement::TriggerPoint)) continue;
                if (node->groundObject) break;
                float ready = state->ReadFloat(1);
                if (ready > g_flServer_game_time + 0.2) continue;
                world->path.targets[item->currentWaypoint->hops].type = CHANGE_BY_RPOINT;
                world->path.targets[item->currentWaypoint->hops].flags |= BotMovement::TriggerPoint;
                COPY3(world->path.targets[item->currentWaypoint->hops].position, item->origin);
                obj->world->path.InsertTargetDescriptorAt(item->currentWaypoint->hops + 1,
                    item->currentWaypoint, 0, item->origin, (int)item->currentWaypoint->groundObject,
                    CHANGE_BY_POINT, 25);
                break;
            }
            int items = ++g_nWaypoint_search_gen;
            for (i = 0; i < nearest->lastValue; ++i) {
                CEntity* item = (CEntity*)nearest->ReadDword(i);
                item->currentWaypoint->searchGeneration = items;
            }
            int path = ++g_nWaypoint_search_gen;
            int adjacent = ++g_nWaypoint_search_gen;
            int count = 0;
            for (i = world->path.cursor + 1; i < world->path.count - 1; ++i) {
                CWaypointNode* node = world->path.targets[i].node;
                if (node->searchGeneration == items) continue;
                node->hops = i;
                node->searchGeneration = path;
                for (int j = 0; j < node->neighborCount; ++j) {
                    CWaypointNode* neighbor = node->neighbors[j];
                    if (neighbor->poiType != BotMovement::Ladder && neighbor->searchGeneration == items) {
                        neighbor->hops = i;
                        neighbor->searchGeneration = adjacent;
                        ++count;
                    }
                }
            }
            if (count) {
                for (i = 0; i < nearest->lastValue; ++i) {
                    CEntity* item = (CEntity*)nearest->ReadDword(i);
                    CWaypointNode* node = item->currentWaypoint;
                    if (!node || node->searchGeneration != adjacent) continue;
                    int before = -1, after = -1;
                    int index = node->hops;
                    for (int j = 0; j < node->neighborCount; ++j) {
                        CWaypointNode* neighbor = node->neighbors[j];
                        if (neighbor->searchGeneration != path) continue;
                        if (neighbor->hops == index - 1) before = node->hops;
                        else if (neighbor->hops == index + 1) after = node->hops;
                    }
                    if (before > 0 && after > 0) {
                        world->path.targets[index].type = CHANGE_BY_RPOINT;
                        world->path.targets[index].flags |= BotMovement::TriggerPoint;
                        world->path.targets[index].node = item->currentWaypoint;
                        COPY3(world->path.targets[index].position, item->origin);
                        break;
                    }
                }
            }
        }
        obj->nextThink = g_flServer_game_time + 2;
    } SHINE_UNGUARD
}

#define END_ITEM(code, reason) do { result->result = code; result->text = reason; return; } while (0)
#define STORE_BAD_POINT(index) do { \
    state->points[index][0] = obj->world->owner->origin[0]; \
    state->points[index][1] = obj->world->owner->origin[1]; \
    state->points[index][2] = obj->world->owner->origin[2]; \
} while (0)

void AICallback_TakeItem_Check(CIdealObjective* obj, int, CIdealObject* out) {
    SHINE_GUARD("AIF_OBJ_TakeItem_Check") {
        CIdealProcedure* result = (CIdealProcedure*)out;
        if (obj->world->owner->health <= 0) END_ITEM(2, "TAKEITEM_END_BOT_DIE");
        if (obj->world->mainObjective != obj) END_ITEM(11, "TAKEITEM_END_NOT_MAIN");
        obj->ValidateItem();
        CEntity* item = (CEntity*)obj->item;
        if (item) {
            CWaypointNode* node = item->currentWaypoint;
            if (node && node->origin[2] - 32 > item->origin[2]) {
                float delta[3];
                delta[0] = item->origin[0] - node->origin[0];
                delta[1] = item->origin[1] - node->origin[1];
                delta[2] = (item->origin[2] - node->origin[2]) * 2;
                if (delta[0] > 288 || delta[0] < -288 || delta[1] > 288 || delta[1] < -288 ||
                    delta[2] > 288 || delta[2] < -288 ||
                    delta[2]*delta[2] + delta[1]*delta[1] + delta[0]*delta[0] > 82944)
                    END_ITEM(10, "TAKEITEM_END_RPOINT_TOO_FAR");
            }
            CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_ItemState", item);
            if (!state || !state->key) END_ITEM(8, "TAKEITEM_END_ITEM_FREE");
            {
                CEntity* attached = g_ppServer_entities[state->entityIndex];
                if (!attached || attached->uniqueId != state->attachedId || attached->removedOrInvalid)
                    state->key = 0;
            }
            if (!state->key) END_ITEM(8, "TAKEITEM_END_ITEM_FREE");
            double respawn = state->ReadFloat(1);
            if (respawn > g_flServer_game_time + 4) END_ITEM(3, "TAKEITEM_END_ITEMRESPAWN_TOO_FAR");
            CEntity* owner = obj->world->owner;
            bool unnecessary = !CheckEntityNeedsItemOrAmmo(item->spawnParam, owner);
            if (unnecessary) END_ITEM(7, "TAKEITEM_END_ITEM_NOT_REQUIRED");
            if (g_flServer_game_time > obj->time) END_ITEM(5, "TAKEITEM_END_TIME_OUT");
            state = (CIdealCircumstance*)obj->GetCircumstance("C_ItemState", (CEntity*)obj->item);
            if (obj->world->path.stuck) {
                if (obj->inaccessibleCounter > 0) {
                    if (state) {
                        int count = (signed char)state->GetStorageByte(4, 3);
                        ++count;
                        state->SetStorageByte(4, 3, count);
                        bool found = false;
                        for (int i = 0; i < state->pointCount; ++i) {
                            if (NearPoint(obj->world->owner->origin, state->points[i], 64)) {
                                found = true;
                                break;
                            }
                        }
                        if (found) goto bad;
                        if (state->pointCount < 8) {
                            STORE_BAD_POINT(state->pointCount);
                            state->lastPoint = state->pointCount++;
                        } else {
                            if (++state->lastPoint >= 8) state->lastPoint = 0;
                            STORE_BAD_POINT(state->lastPoint);
                        }
                    }
                bad:
                    END_ITEM(6, "TAKEITEM_END_BOT_IN_BAD_POI");
                }
            } else state->SetStorageByte(4, 3, 0);
            result->result = 0;
            RequestPathFollowing(obj, true);
            obj->moveTo = MOVE_TO_TARGITEM;
        } else END_ITEM(4, "TAKEITEM_END_NULL_ITEM");
    } SHINE_UNGUARD
}
#undef END_ITEM
#undef STORE_BAD_POINT

// VC6 folds both damping expressions to a 0.75f multiply. Keeping them
// distinct preserves the separate ground and air return paths.
#define GROUND_PUSH(speed) do { \
    dir[0] *= speed; dir[1] *= speed; dir[2] *= speed; \
    bot->velocity[0] += dir[0]; bot->velocity[1] += dir[1]; bot->velocity[2] += dir[2]; \
    float* moved = bot->velocity; \
    bot->velocity[0] = moved[0] / (4.0f / 3.0f); \
    bot->velocity[1] = moved[1] / (4.0f / 3.0f); \
    bot->velocity[2] = moved[2] / (4.0f / 3.0f); \
} while (0)

#define PUSH_BOT(speed) do { \
    dir[0] *= speed; dir[1] *= speed; dir[2] *= speed; \
    bot->velocity[0] += dir[0]; bot->velocity[1] += dir[1]; bot->velocity[2] += dir[2]; \
    float* moved = bot->velocity; \
    bot->velocity[0] = moved[0] * 0.75f; \
    bot->velocity[1] = moved[1] * 0.75f; \
    bot->velocity[2] = moved[2] * 0.75f; \
} while (0)

void AICallback_OriginControl_event_entry(CIdealObject* obj, IdealEventRecord* e) {
    if (!e) return;
    switch (e->type) {
    case 2:
        if (e->subtype != 4) return;
        CEntity* bot = obj->world->owner;
        if (e->source != bot) return;
        CEntity* other = e->target;
        float dir[3];
        dir[0] = other->maxs[0] + other->mins[0];
        dir[1] = other->maxs[1] + other->mins[1];
        dir[0] *= 0.5f; dir[1] *= 0.5f;
        dir[0] += other->origin[0]; dir[1] += other->origin[1];
        dir[0] -= bot->origin[0]; dir[1] -= bot->origin[1];
        dir[2] = 0;
        float square = dir[1]*dir[1] + dir[0]*dir[0];
        float half = square * 0.5f;
        unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
        float scale = *(float*)&bits;
        scale *= 1.5f - half * scale * scale;
        if (scale != 0) {
            dir[0] *= scale; dir[1] *= scale; dir[2] *= scale;
        }
        if (bot->flags & BotMovement::Grounded) {
            if (bot->groundEntity == other && obj->world->path.wait) GROUND_PUSH(160);
        } else PUSH_BOT(60);
    }
}
#undef PUSH_BOT
#undef GROUND_PUSH

void AICallback_Fighting_Control_Think(CIdealObject* obj, void* context, CIdealObject* out) {
    SHINE_GUARD("AIF_OBJ_Fighting_Control_Think") {
        obj->nextThink = g_flServer_game_time + 0.5;
        CEntity* bot = obj->world->owner;
        CIdealObjective* main = obj->world->mainObjective;
        if (main && main->parentGoal == obj) return;
        main = obj->world->mainObjective;
        if (main) {
            main = (CIdealObjective*)main->parentGoal;
            if (main && main->parentGoal == obj) return;
        }
        if (bot->health <= 0) {
            ((CIdealProcedure*)out)->result = 0;
        } else {
            SelectBotFightingWeapon((CIdealObjective*)obj, EvaluateBotFightingWeaponScores);
            CIdealCircumstance* list = (CIdealCircumstance*)obj->GetCircumstance("C_Nearst_Enemy", 0);
            if (list && list->lastValue > 0) {
                CIdealObject* begin = obj->GetSentence("S_BeginNewFighting");
                if (begin) {
                    CIdealOperationEntry* group = obj->world->CreateIdealOperationEntry(
                        context, 0, 0, 5, 0, 0, 0, 0, 0);
                    if (group) {
                        group->world.InsertAfter(&obj->world->pendingOps);
                        int skill = obj->world->GetIndexedClampedDigitFromAIString(1);
                        for (int i = 0; i < list->lastValue; ++i) {
                            CEntity* enemy = (CEntity*)list->ReadDword(i);
                            if (!enemy) continue;
                            CIdealObject* state = obj->GetCircumstance("C_EnemyState", enemy);
                            if (!state) continue;
                            float seen = (int)state->ReadDword(11);
                            if (g_flServer_game_time - seen > 25 || !state->key) continue;
                            CIdealOperationEntry* op = obj->world->CreateIdealOperationEntry(
                                context, begin, 0, 5, (CEntity*)list->ReadDword(i), 0, 0, 0, 0);
                            if (!op) break;
                            op->child.InsertAfter(&group->child);
                            if (enemy->entityType != 41) op->score += skill * 75 - 100;
                            else op->score -= skill * 75 - 100;
                        }
                    }
                }
            }
        }
        obj->nextThink = g_flServer_game_time + 0.5;
    } SHINE_UNGUARD
}

void AICallback_FightingEvas_GetTargetsFild(CIdealObjective* obj) {
    SHINE_GUARD("AIF_OBJ_FightingEvas_GetTargetsFild") {
        obj->ValidateEnemy();
        CEntity* owner = obj->world->owner;
        if (!obj->enemy) return;
        CIdealCircumstance* state = GET_STATE(obj, "C_EnemyState", (CEntity*)obj->enemy);
        if (!state || !state->key) return;
        float point[3];
        COPY3(point, state->points[0]);
        point[2] += 30;
        CWaypointNode* target = g_sBotWaypointGraph.FindNearestWaypointInGrid(point);
        if (!target) return;
        if (!owner->currentWaypoint) {
            float origin[3];
            origin[2] = owner->origin[2] + 30;
            origin[0] = owner->origin[0];
            origin[1] = owner->origin[1];
            owner->currentWaypoint = g_sBotWaypointGraph.FindNearestWaypointInGrid(origin);
        }
        if (!owner->currentWaypoint) return;
        float range = DistanceSquared(owner->origin, point) + 1000;
        CWaypointNode *nodes[256], *nearby[256];
        int count = owner->currentWaypoint->CollectWaypointsBfs(nodes, 256, 24);
#define node nodes[i]
        for (int i = 0; i < count; ++i) {
            node->landingScore = node->hops * 10;
            float score = DistanceSquared(point, node->origin) / range - 1;
            if (score > 20) score = 20;
            else if (score < 0) score *= 20;
            node->landingScore += score * 10;
        }
        if (target) target->CollectWaypointsBfs(nearby, 256, 12);
        if (count <= 0) return;
        CWaypointNode* best = 0;
        float bestScore = -1000000;
        for (i = 0; i < count; ++i) {
            if (node->searchGeneration == g_nWaypoint_search_gen) node->landingScore += node->hops * 5;
            else node->landingScore += 200;
            WATER_RISE(1.2);
            if (node->hasWater) node->landingScore -= 450;
            WAYPOINT_HEIGHT;
            node->landingScore += height;
            node->landingScore += 256 - node->envPointCount;
            node->landingScore += (8 - node->neighborCount) * 10;
            if (node->groundObject) node->landingScore -= 500;
            float delta[3];
            SUB3(delta, node->origin, point);
            node->landingScore += QuickLength(delta) * 0.04;
            node->landingScore += delta[2] * 0.05;
            if (node->landingScore > bestScore) {
                bestScore = node->landingScore;
                best = node;
            }
        }
#undef node
        float delta[3];
        COPY3(delta, best->origin);
        obj->moveTo = MOVE_TO_TARG_POI;
        COPY3(obj->point, delta);
        obj->SetStorageDword(1, target->number);
    } SHINE_UNGUARD
}

void AICallback_FightingPros_GetTargetsFild(CIdealObjective* obj) {
    SHINE_GUARD("FightingPros_GetTargetsFild") {
        CEntity* owner = obj->world->owner;
        obj->ValidateEnemy();
        CEntity* enemy = (CEntity*)obj->enemy;
        if (!enemy) return;
        CIdealCircumstance* state = GET_STATE(obj, "C_EnemyState", enemy);
        if (!state || !state->key) return;
        float point[3];
        COPY3(point, state->points[0]);
        point[2] += 30;
        CWaypointNode* target = g_sBotWaypointGraph.FindNearestWaypointInGrid(point);
        if (!target) return;
        float range = DistanceSquared(owner->origin, point);
        CWaypointNode* start = owner->currentWaypoint;
        if (!start) return;
        CWaypointNode *nodes[256], *nearby[256];
        int count = start->CollectWaypointsBfs(nodes, 256, 12);
#define node nodes[i]
        for (int i = 0; i < count; ++i) {
            float d = DistanceSquared(point, node->origin);
            if (d < 10000) d = 10000;
            float score = range / (d + 10000);
            if (score > 20) score = 20;
            node->landingScore = score * 10;
        }
        target->CollectWaypointsBfs(nearby, 256, 12);
        if (count <= 0) return;
        float forward[3];
        AnglesToForwardRightUpVectors(enemy->playerState->viewAngles, forward, 0, 0);
        CWaypointNode* best = 0;
        float bestScore = -1000000;
        for (i = 0; i < count; ++i) {
            if (node->searchGeneration == g_nWaypoint_search_gen) node->landingScore += (32 - node->hops) * 10;
            else node->landingScore -= 400;
            WATER_RISE(1.2);
            if (node->hasWater) node->landingScore -= 450;
            WAYPOINT_HEIGHT;
            node->landingScore += height;
            float delta[3];
            SUB3(delta, node->origin, point);
            float distance = QuickLength(delta);
            if (distance < 1000) node->landingScore += (1000 - distance) * 0.1;
            node->landingScore += delta[2] * 0.05;
            NormalizeFast(delta);
            node->landingScore += (1 - DOT(forward,delta)) * 100;
            if (node == start) node->landingScore -= 200;
            if (node->landingScore > bestScore) {
                bestScore = node->landingScore;
                best = node;
            }
        }
#undef node
        float dest[3];
        COPY3(dest, best->origin);
        obj->moveTo = MOVE_TO_TARG_POI;
        COPY3(obj->point, dest);
        obj->SetStorageDword(1, target->number);
    } SHINE_UNGUARD
}

void AICallback_FightingDuel_GetTargetsFild(CIdealObjective* obj) {
    SHINE_GUARD("FightingDuel_GetTargetsFild") {
        CEntity* owner = obj->world->owner;
        obj->ValidateEnemy();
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
        CWaypointNode* nodes[256];
        int count = start->CollectWaypointsBfs(nodes, 256, 10);
        for (int i = 0; i < count; ++i) nodes[i]->landingScore = 0;
        float bestScore = -1000000;
        CWaypointNode* best = 0;
        float forward[3];
        AnglesToForwardRightUpVectors(enemy->playerState->viewAngles, forward, 0, 0);
        CIdealCircumstance* state = GET_STATE(obj, "C_EnemyState", enemy);
        if (!state || !state->key) return;
        float point[3];
        COPY3(point, state->points[0]);
        point[2] += 30;
        for (i = 0; i < count; ++i) {
#define node nodes[i]
            if (node == owner->currentWaypoint) node->landingScore -= 180;
            SUB3(position, point, node->origin);
            if (position[2] < 0) {
                float height = position[2];
                if (height > 512) height = 512;
                node->landingScore += height * 0.2;
                if (node->coverOrDuel) node->landingScore += 80;
            }
            if (node->hasWater) node->landingScore -= 450;
            WATER_RISE(0.5);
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
#undef node
        float dest[3];
        COPY3(dest, best->origin);
        obj->moveTo = MOVE_TO_RPOINT;
        obj->waypoint = best;
        COPY3(obj->point, dest);
        obj->SetStorageDword(1, start->number);
    } SHINE_UNGUARD
}

} // extern "C"
