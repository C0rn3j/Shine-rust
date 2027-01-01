#include "ideal_classes.h"
#include "bot_movement.h"
#include "server_trace.h"
#include "factories/entity.h"
#include "console_variables.h"
#include "guard.h"
#include "player_move.h"
#include "server_services.h"

extern "C" {
double __cdecl sqrt(double);
extern NetworkCvar g_cvar_cl_forwardspeed, g_cvar_cl_movespeedkey, g_cvar_pl_Accelerate;
extern NetworkCvar g_cvar_pl_maxspeed, g_cvar_sv_gravity, g_cvar_ai_trace_stats;
extern int g_nBotStuckDebugLine;
extern unsigned g_aFastSqrtMantissaTable[];
extern CEntity** g_ppServer_entities;
extern NetworkCvar g_cvar_ai_fasttrace, g_cvar_w_missile_damage;
extern NetworkCvar g_cvar_tct_buhhh_kick_factor, g_cvar_tct_self_radius_damage_factor;
float CalculateFallDamageFromSpeed(float, int);
}
extern int g_nWaypoint_search_gen;
extern CReferenceMap g_sBotWaypointGraph;

void RecordStringAndValueOccurrence(char*, int);

static inline void RecordBotTrace(int line) {
    if (g_cvar_ai_trace_stats.integerValue)
        RecordStringAndValueOccurrence(
            "F:\\prejects\\shine2\\ShineDll\\Engine\\Server\\Game\\GameObjects\\Bots\\Bot_AI_Objects\\Ideal_"
            "AI_World.cpp",
            line);
}

static inline void CopyPoint(float* out, const float* p) {
    out[0] = p[0];
    out[1] = p[1];
    out[2] = p[2];
}

static inline float InverseLength(float square) {
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    return scale * (1.5f - half * scale * scale);
}

float CIdealWorld::CalculateBotJumpHeightMargin(float* start, float* end) {
    float delta[3];
    delta[0] = end[0] - start[0];
    delta[1] = end[1] - start[1];
    delta[2] = end[2] - start[2];
    float distance = sqrt(delta[0] * delta[0] + delta[1] * delta[1]);
    float speed = owner->GetEntityJumpSpeed();
    float time = distance / g_cvar_pl_maxspeed.numericValue;
    float height = speed * time - g_cvar_sv_gravity.numericValue * time * time * 0.5;
    return height - delta[2];
}

void CIdealWorld::CheckBotStuckAndJump() {
    SHINE_GUARD("CIdeal_AI_World::mfStopAtInvalidTrace") {
        Vector3 mins = {-16, -16, 0}, maxs = {16, 16, 64};
        if (!path.stuck) return;
        g_nBotStuckDebugLine = 10646;
        ApplyBotArrivalBraking();
        g_nBotStuckDebugLine = 10647;
        motionFlags = (motionFlags & ~BotMovement::Airborne) | ((IsBotAirborneOrFalling() & 1) << 3);
        if (motionFlags & BotMovement::Airborne) return;
        if (!(owner->flags & BotMovement::Grounded) || owner->inWater) return;
        Vector3 forward, down;
        CopyPoint(forward, owner->velocity);
        forward[0] = forward[0] * 0.2f + owner->origin[0];
        forward[1] = forward[1] * 0.2f + owner->origin[1];
        forward[2] = forward[2] * 0.2f + owner->origin[2] + 32;
        RecordBotTrace(10656);
        g_nBotStuckDebugLine = 10657;
        ServerTraceResult trace;
        trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(owner->origin, mins, maxs, forward,
                                                                      owner, 0x2010103, 0);
        if (trace.fraction != 1) return;
        CopyPoint(down, forward);
        down[2] -= 128;
        RecordBotTrace(10663);
        g_nBotStuckDebugLine = 10664;
        trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(forward, mins, maxs, down, owner,
                                                                      0x2010103, 0);
        if (trace.fraction != 1.0) return;
        CEntity* ent = owner;
        float square = ent->velocity[0] * ent->velocity[0] + ent->velocity[1] * ent->velocity[1] +
                       ent->velocity[2] * ent->velocity[2];
        unsigned& bits = *(unsigned*)&square;
        if (!bits) return;
        bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
               ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
        if (square > 30) {
            float scale = 30 / square;
            ent->velocity[0] *= scale;
            ent->velocity[1] *= scale;
            ent->velocity[2] *= scale;
        }
    }
    catch (char* message) {
        throw message;
    }
    catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_nBotStuckDebugLine);
        throw;
    }
}

static inline void NormalizeJumpVector(float* v) {
    float scale = InverseLength(v[2] * v[2] + v[1] * v[1] + v[0] * v[0]);
    if (scale != 0) {
        v[0] *= scale;
        v[1] *= scale;
        v[2] *= scale;
    }
}

static inline float JumpLength(float* v) {
    float square = v[2] * v[2] + v[1] * v[1] + v[0] * v[0];
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return square;
}

static inline float NormalizeJumpStep(float* v) {
    float length = JumpLength(v);
    if (length == 0) return 0;
    float scale = 1 / length;
    v[0] *= scale;
    v[1] *= scale;
    v[2] *= scale;
    return length;
}

int CIdealWorld::TraceAndSlideBotStep(float* direction) {
    float step = g_cvar_cl_movespeedkey.numericValue * g_cvar_cl_forwardspeed.numericValue;
    if (step > 128) step = 128;
    step *= g_cvar_pl_Accelerate.numericValue * 0.1;
    Vector3 point, velocity, wish;
    CopyPoint(wish, direction);
    NormalizeJumpVector(wish);
    wish[0] *= step;
    wish[1] *= step;
    wish[2] *= step;
    float current = JumpLength(owner->velocity);
    float speed = g_cvar_pl_maxspeed.numericValue;
    // VC6 compares the x87 value while retaining the original speed on the stack.
    float top = g_cvar_pl_maxspeed.numericValue;
    if (current > top) speed = current;
    float length = NormalizeJumpStep(wish);
    if (length > speed) length = speed;
    wish[0] *= length;
    wish[1] *= length;
    wish[2] *= length;
    velocity[0] = wish[0] * 9;
    velocity[1] = wish[1] * 9;
    velocity[2] = wish[2] * 9;
    velocity[0] += owner->velocity[0];
    velocity[1] += owner->velocity[1];
    velocity[2] += owner->velocity[2];
    velocity[0] *= 0.1f;
    velocity[1] *= 0.1f;
    velocity[2] *= 0.1f;
    NormalizeJumpVector(velocity);
    velocity[0] *= speed;
    velocity[1] *= speed;
    velocity[2] *= speed;
    Vector3 mins, maxs, down;
    mins[0] = -16;
    mins[1] = -16;
    mins[2] = 0;
    maxs[0] = 16;
    maxs[1] = 16;
    maxs[2] = 64;
    CopyPoint(point, owner->origin);
    point[2] += 18;
    if (owner->flags & BotMovement::PartialGround) {
        point[0] += velocity[0] * 0.8f;
        point[1] += velocity[1] * 0.8f;
        point[2] += velocity[2] * 0.8f;
    } else {
        point[0] += velocity[0] * 0.15f;
        point[1] += velocity[1] * 0.15f;
        point[2] += velocity[2] * 0.15f;
    }
    CopyPoint(down, point);
    float limit = g_cvar_sv_gravity.numericValue * 0.05;
    float depth = limit + 36;
    down[2] -= depth;
    RecordBotTrace(0x2850);
    ServerTraceResult trace;
    trace =
        g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(point, mins, maxs, down, owner, 0x2010103, 0);
    if (!trace.startSolid && !trace.allSolid) {
        if (trace.fraction == 1) goto unsupported;
        if (point[2] - trace.endPosition[2] > limit) return 2;
    } else if ((owner->flags & BotMovement::PartialGround) && (owner->flags & BotMovement::Grounded)) {
        Vector3 start, clipped;
        CopyPoint(start, owner->origin);
        start[2] += 18;
        RecordBotTrace(0x285b);
        trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, mins, maxs, point, owner,
                                                                      0x2010103, 0);
        if (!trace.startSolid) {
            if (trace.fraction < 1) {
                g_playerMoveLocals.ClipVelocityVector(velocity, trace.plane.normal, clipped, 1.001f);
                trace.endPosition[0] += clipped[0] * 0.1f;
                trace.endPosition[1] += clipped[1] * 0.1f;
                trace.endPosition[2] += clipped[2] * 0.1f;
            }
            CopyPoint(point, trace.endPosition);
            CopyPoint(down, point);
            down[2] -= depth;
            RecordBotTrace(0x2867);
            trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(point, mins, maxs, down, owner,
                                                                          0x2010103, 0);
            if (!trace.startSolid && trace.fraction == 1) {
            unsupported:
                return 0;
            }
        }
    }
    return 1;
}

static inline void GetJumpPoint(CWaypointNode* node, int i, float* out) {
    if (node->groundObject) {
        out[0] = node->origin[0] - node->cargoOrigin[0] + node->envPoints[i][0];
        out[1] = node->origin[1] - node->cargoOrigin[1] + node->envPoints[i][1];
        out[2] = node->origin[2] - node->cargoOrigin[2] + node->envPoints[i][2];
    } else {
        out[0] = node->envPoints[i][0];
        out[1] = node->envPoints[i][1];
        out[2] = node->envPoints[i][2];
    }
}

bool CIdealWorld::FindBotRocketJumpShortcut(CIdealObjective* objective, CWaypointNode* target,
                                            CNavPathState* out) {
    SHINE_GUARD("CIdeal_AI_World::mfBuildTraceWithFinalRocketJumping") {
        if (!CheckBotCanRocketJump()) return false;
        searchExpansions = 0;
        Vector3 goal;
        CopyPoint(goal, target->origin);
        ++objective->buildCounter;
        ++objective->inaccessibleCounter;
        path.directTarget[0] = goal[0];
        path.directTarget[1] = goal[1];
        path.directTarget[2] = goal[2];
        if (!owner || !owner->currentWaypoint) return false;
        ++g_nWaypoint_search_gen;
        RefreshBotVisibleWaypoints();
        int total = visibleCount;
        float best = -1000;
        CWaypointNode* launch = 0;
        int index = -1, selected = -1;
        owner->GetEntityJumpSpeed();
        for (int i = 0; i < total; ++i) {
            CWaypointNode* node = visibleNodes[i];
            if (node->origin[2] >= goal[2] && !node->coverOrDuel) continue;
            float margin = CalculateBotRocketJumpScore(node->origin, goal);
            if (margin <= -256 || margin <= best) continue;
            // As in the DLL, a usable environment point is assumed here.
            Vector3 edge;
            float closest = 100000000;
            for (int j = 0; j < node->envPointCount; ++j) {
                if (!(node->envFlags[j] & 0xc3)) continue;
                Vector3 point;
                GetJumpPoint(node, j, point);
                float x = point[0] - goal[0], y = point[1] - goal[1], z = point[2] - goal[2];
                float distance = x * x + y * y + z * z;
                if (distance < closest) {
                    closest = distance;
                    index = j;
                    CopyPoint(edge, point);
                }
            }
            margin = CalculateBotRocketJumpScore(edge, goal);
            if (margin <= -30) continue;
            if (!CheckBotJumpArcClearance(node->origin, goal)) continue;
            best = margin;
            selected = index;
            launch = node;
        }
        if (!launch) return false;
        CNavPathState result;
        g_nWaypoint_search_gen += 2;
        owner->currentWaypoint->searchGeneration = g_nWaypoint_search_gen;
        owner->currentWaypoint->searchHops = 0;
        owner->currentWaypoint->predecessor = 0;
        owner->currentWaypoint->searchDepth = 0;
        if (!g_cvar_ai_fasttrace.integerValue)
            SearchWaypointPathRecursive(owner->currentWaypoint, &launch, 1, 0, 0, &result, 0);
        else
            FindReachableWaypointsForTargetList(owner->currentWaypoint, &launch, 1, 0, 0, &result, 0);
        if (result.count > 0) {
            result.InsertTargetDescriptorAt(result.count, result.targets[result.count - 1].node, selected, 0,
                                            0, CHANGE_BY_POINT_AND_ROCKETJUMP, 0);
            result.InsertTargetDescriptorAt(result.count, target, 0, 0, 0, CHANGE_BY_RPOINT, 0);
        }
        out->count = 0;
        *out = result;
        if (!result.count) return false;
        out->pathCost = result.pathCost + 1;
        return true;
    }
    SHINE_UNGUARD
}

bool CIdealWorld::CheckBotJumpArcClearance(float* start, float* end) {
    Vector3 velocity;
    velocity[0] = end[0] - start[0];
    velocity[1] = end[1] - start[1];
    float scale = InverseLength(velocity[0] * velocity[0] + velocity[1] * velocity[1]);
    if (scale != 0) {
        velocity[0] *= scale;
        velocity[1] *= scale;
    }
    float speed = g_cvar_pl_maxspeed.numericValue;
    velocity[0] *= speed;
    velocity[1] *= speed;
    velocity[2] = owner->GetEntityJumpSpeed();
    Vector3 position, apex, mins, maxs;
    CopyPoint(position, start);
    float verticalSpeed = velocity[2];
    float time = 0;
    float gravity = g_cvar_sv_gravity.numericValue;
    gravity *= 0.1;
    mins[0] = -16;
    mins[1] = -16;
    mins[2] = -30;
    maxs[0] = 16;
    maxs[1] = 16;
    maxs[2] = 30;
    while (position[2] > g_ppServer_entities[0]->mins[2]) {
        time += 0.1;
        float vertical = verticalSpeed - gravity * 0.5;
        verticalSpeed -= gravity;
        if (vertical < 0) {
            CopyPoint(apex, position);
            RecordBotTrace(0x25a5);
            ServerTraceResult trace;
            trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, mins, maxs, apex, 0,
                                                                          0x2010103, 0);
            if (trace.startSolid) {
                Vector3 retry;
                CopyPoint(retry, start);
                retry[2] += 18;
                RecordBotTrace(0x25ac);
                trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(retry, mins, maxs, apex, 0,
                                                                              0x2010103, 0);
                if (trace.startSolid) return false;
            }
            if (trace.fraction != 1) return false;
            RecordBotTrace(0x25b1);
            trace =
                g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(apex, mins, maxs, end, 0, 0x2010103, 0);
            if (trace.startSolid || trace.fraction != 1) {
                Vector3 retry;
                CopyPoint(retry, end);
                retry[2] += 18;
                RecordBotTrace(0x25b8);
                trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(apex, mins, maxs, retry, 0,
                                                                              0x2010103, 0);
            }
            if (trace.startSolid || trace.fraction != 1) return false;
            return true;
        }
        position[0] += velocity[0] * 0.1f;
        position[1] += velocity[1] * 0.1f;
        position[2] += vertical * 0.1f;
    }
    RecordBotTrace(0x25c2);
    ServerTraceResult trace;
    trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, mins, maxs, end, 0, 0x2010103, 0);
    if (trace.startSolid) {
        Vector3 retry;
        CopyPoint(retry, start);
        retry[2] += 18;
        RecordBotTrace(0x25c9);
        trace =
            g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(retry, mins, maxs, end, 0, 0x2010103, 0);
    }
    if (trace.fraction != 1) return false;
    // VC6 C4715: the original equal-fraction exit at 100e0e46 leaves AL from FNSTSW.
}

bool CIdealWorld::FindBotRocketJumpPathToTarget(CIdealObjective* objective, CWaypointNode** targets,
                                                int count, CNavPathState* out) {
    SHINE_GUARD("CIdeal_AI_World::mfBuildTraceWithJumping") {
        if (!CheckBotCanRocketJump()) return false;
        searchExpansions = 0;
        if (count < 1) return false;
        Vector3 goals[4];
        int i, j, k;
        for (i = 0; i < count && i < 4; ++i) {
            if (!targets[i]) break;
            goals[i][0] = targets[i]->origin[0];
            goals[i][1] = targets[i]->origin[1];
            goals[i][2] = targets[i]->origin[2];
        }
        ++objective->buildCounter;
        ++objective->inaccessibleCounter;
        path.directTarget[0] = goals[0][0];
        path.directTarget[1] = goals[0][1];
        path.directTarget[2] = goals[0][2];
        if (!owner) return false;
        CWaypointNode* reachable[256];
        landingGeneration = ++g_nWaypoint_search_gen;
        targets[0]->searchGeneration = landingGeneration;
        targets[0]->CollectReachableWaypointsBFS(reachable, 256, 10);
        ++g_nWaypoint_search_gen;
        Vector3 velocity;
        CopyPoint(velocity, owner->velocity);
        // Preserve the VC6 load order and rounding of the launch velocity and kick.
        volatile float& z = velocity[2];
        float speed = owner->GetEntityJumpSpeed();
        double vertical = z + speed;
        CEntity* ent = owner;
        z = vertical;
        const volatile float& missileDamage = g_cvar_w_missile_damage.numericValue;
        const volatile float& selfFactor = g_cvar_tct_self_radius_damage_factor.numericValue;

        float damage = missileDamage;
        float self = selfFactor;
        float kick = g_cvar_tct_buhhh_kick_factor.numericValue;
        damage *= kick * self;
        float mass = ent->mass;
        if (mass < 50) mass = 50;
        velocity[2] += damage * (1600.0 / mass);
        g_sBotWaypointGraph.ScanNearbyNavigationTargets(ent->origin, velocity, g_ppServer_entities[0]);
        CWaypointNode* landing = 0;
        float best = -1000000;
        float limit = (owner->health - 20) * 0.5;
        if (limit < 0) limit = 0;
        // The original duplicate scan keeps a zero count throughout this method.
        CWaypointNode* checked[64];
        int used = 0;
        if (g_sBotWaypointGraph.sampleCount <= 0) return false;
        for (i = 0; i < g_sBotWaypointGraph.sampleCount; ++i) {
            float fall = g_sBotWaypointGraph.trajectory[i].velocity[2];
            if (fall < 0) {
                int tactical = g_pServer_game_rules->settings->tactical;
                float loss = CalculateFallDamageFromSpeed(fall, tactical);
                const volatile float& checkedLoss = loss;
                if (checkedLoss > limit) break;
            }
            if (g_sBotWaypointGraph.trajectory[i].candidateCount <= 0) continue;
            for (j = 0; j < g_sBotWaypointGraph.trajectory[i].candidateCount; ++j) {
                bool found = false;
                for (k = 0; k < used; ++k) {
                    if (checked[k] == g_sBotWaypointGraph.trajectory[k].candidates[j]) {
                        found = true;
                        break;
                    }
                }
                if (found) continue;
                if (!g_sBotWaypointGraph.CheckWaypointLineOfSightToPoint(
                        g_sBotWaypointGraph.trajectory[i].candidates[j]->origin, 0, 0))
                    continue;
                CWaypointNode* node = g_sBotWaypointGraph.trajectory[i].candidates[j];
                node->landingScore = g_sBotWaypointGraph.trajectory[i].velocity[2];
                if (g_sBotWaypointGraph.trajectory[i].velocity[2] < landingVelocity)
                    node->landingScore -= 100;
                if (node->searchGeneration == landingGeneration) node->landingScore += 400;
                if (node->poiType == BotMovement::Ladder) node->landingScore -= 200;
                if (node == owner->currentWaypoint) node->landingScore -= 900;
                if (!node->neighborCount)
                    node->landingScore -= 2000;
                else
                    node->landingScore += node->neighborCount * 50;
                if (!node->envPointCount)
                    node->landingScore -= 1000;
                else
                    node->landingScore += node->envPointCount * 4;
                if (!node->coverOrDuel)
                    node->landingScore =
                        node->landingScore - 100 - node->radius * node->radius / (node->envPointCount + 1);
                if (node == targets[0]) node->landingScore += 1000;
                if (node->landingScore > best) {
                    landing = node;
                    best = node->landingScore;
                }
            }
        }
        if (!landing) return false;
        CNavPathState result;
        ++g_nWaypoint_search_gen;
        landing->searchHops = 0;
        landing->searchGeneration = g_nWaypoint_search_gen;
        landing->predecessor = 0;
        landing->searchDepth = 0;
        if (!g_cvar_ai_fasttrace.integerValue)
            SearchWaypointPathRecursive(landing, targets, 1, 0, 0, &result, 0);
        else
            FindReachableWaypointsForTargetList(landing, targets, 1, 0, 0, &result, 0);
        out->count = 0;
        *out = result;
        if (!result.count) return false;
        out->InsertTargetDescriptorAt(0, owner->currentWaypoint, 0, owner->origin, 0,
                                      CHANGE_BY_POINT_AND_ROCKETJUMP, 1);
        return true;
    }
    SHINE_UNGUARD
}
