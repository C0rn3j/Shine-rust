#include "ideal_classes.h"
#include "bot_movement.h"
#include "entity_client.h"
#include "bot_path.h"
#include "server_trace.h"
#include "guard.h"
#include "server_services.h"
extern int g_nWaypoint_search_gen;
extern "C" {
extern CEntity** g_ppServer_entities;
extern NetworkCvar g_cvar_ai_fasttrace;
float __cdecl CalculateFallDamageFromSpeed(float, int);
}

extern "C" {
extern NetworkCvar g_cvar_sv_gravity, g_cvar_ai_trace_stats;
extern NetworkCvar g_cvar_pl_maxairspeed, g_cvar_pl_AirAccelerate;
extern unsigned g_aFastSqrtMantissaTable[];
double __cdecl fabs(double);
double __cdecl sqrt(double);
}
extern CReferenceMap g_sBotWaypointGraph;
extern float g_vectorOrigin[3];
void RecordStringAndValueOccurrence(char*, int);

static inline void CopyPoint(float* out, const float* p) {
    out[0] = p[0];
    out[1] = p[1];
    out[2] = p[2];
}

static inline void Subtract(float* out, const float* a, const float* b) {
    out[0] = a[0] - b[0];
    out[1] = a[1] - b[1];
    out[2] = a[2] - b[2];
}

static inline bool WithinRadius(float* a, float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    if (z*z + y*y + x*x > radius*radius) return false;
    return true;
}

static inline bool WithinRadius(float* v, float radius) {
    if (v[0] > radius || v[0] < -radius ||
        v[1] > radius || v[1] < -radius ||
        v[2] > radius || v[2] < -radius) return false;
    float square = v[2]*v[2];
    square += v[1]*v[1];
    square += v[0]*v[0];
    if (square > radius*radius) return false;
    return true;
}

static inline float FastRoot(float square) {
    unsigned bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return *(float*)&bits;
}

bool CIdealWorld::IsBotAirborneOrFalling() {
    if (owner->flags & (BotMovement::OnLadder | BotMovement::Grounded) || owner->inWater > 0) return false;
    float gravity = g_cvar_sv_gravity.numericValue;
    if ((motionFlags & BotMovement::Airborne) && owner->velocity[2] >= gravity * 0.33) return true;
    if (!path.stuck && !path.direct && path.cursor > 0) {
        unsigned char type = path.targets[path.cursor - 1].type;
        if (type == CHANGE_BY_POINT_AND_JUMP || type == CHANGE_BY_POINT_AND_FLY ||
            type == CHANGE_BY_POINT_AND_ROCKETJUMP) return true;
    }
    ServerTraceResult trace;
    float mins[3], maxs[3], end[3];
    mins[0] = -16; mins[1] = -16; mins[2] = 0;
    maxs[0] = 16; maxs[1] = 16; maxs[2] = 64;
    CopyPoint(end, owner->origin);
    end[2] -= gravity * 0.1 + 18.0;
    if (g_cvar_ai_trace_stats.integerValue)
        RecordStringAndValueOccurrence("F:\\prejects\\shine2\\ShineDll\\Engine\\Server\\Game\\GameObjects\\Bots\\Bot_AI_Objects\\Ideal_AI_World.cpp", 7275);
    trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
        owner->origin, mins, maxs, end, owner, 0x2010103, 0);
    if (trace.startSolid || trace.allSolid) return false;
    if (trace.fraction == 1) return true;
    if ((trace.fraction > 0.5 && WithinRadius(owner->velocity, g_vectorOrigin, gravity * 0.33 + 320.0)) ||
        trace.plane.normal[2] > 0.75) return true;
    return false;
}

void CIdealWorld::UpdateBotPredictedWaypoint() {
    if (!(motionFlags & BotMovement::Airborne)) predictedWaypoint = 0;
    float point[3], velocity[3];
    velocity[0] = owner->velocity[0];
    velocity[1] = owner->velocity[1];
    velocity[2] = g_cvar_sv_gravity.numericValue * 0.05 + owner->velocity[2];
    point[0] = owner->origin[0] + velocity[0] * 0.1f;
    point[1] = owner->origin[1] + velocity[1] * 0.1f;
    point[2] = owner->origin[2] + velocity[2] * 0.1f;
    point[2] += 30;
    predictedWaypoint = g_sBotWaypointGraph.SearchIdealWaypointGraph(
        point, owner->currentWaypoint, 0, &owner->waypointEnvironment, 0);
}

bool CIdealWorld::PredictBotDescentAtHeight(float* point, float z, float* seconds) {
    if (owner->velocity[2] < 0 && owner->origin[2] < z) return false;
    float time = 0;
    float vz = owner->velocity[2];
    float gravity = g_cvar_sv_gravity.numericValue;
    if (vz > 0) {
        time = vz / gravity;
        if (time < 0) time = 0;
    }
    float height = 0;
    if (time > 0) {
        float change = time;
        change *= gravity;
        height = (vz - change * 0.5) * time;
    }
    height += owner->origin[2];
    if (height < z) return false;
    height -= z;
    float fall = sqrt((height + height) / gravity);
    time += fall;
    float displacement[3];
    CopyPoint(displacement, owner->velocity);
    displacement[0] *= time;
    displacement[1] *= time;
    point[0] = owner->origin[0] + displacement[0];
    point[1] = owner->origin[1] + displacement[1];
    point[2] = z;
    if (seconds) *seconds = time;
    return true;
}

// Keep PredictBotDescentAtHeight immediately before this routine: its frame
// mode affects VC6 SP4 cross-jump size estimates in the direction loop.
static inline float Distance(float* a, float* b) {
    float v[3];
    Subtract(v, a, b);
    float square = v[0]*v[0] + v[1]*v[1] + v[2]*v[2];
    unsigned bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    *(unsigned*)&square = bits;
    return square;
}

#define COPY_POINT(dst, src) { (dst)[0] = (src)[0]; (dst)[1] = (src)[1]; (dst)[2] = (src)[2]; }

static inline int IsTactical(const IdealServerRules* rules) {
    return rules->settings->tactical;
}

extern "C" NetworkCvar g_cvar_pl_maxspeed;

static inline void GetEnvironmentPoint(CWaypointNode* node, int index, float* out) {
    if (node->groundObject) {
        out[0] = node->origin[0] - node->cargoOrigin[0] + node->envPoints[index][0];
        out[1] = node->origin[1] - node->cargoOrigin[1] + node->envPoints[index][1];
        out[2] = node->origin[2] - node->cargoOrigin[2] + node->envPoints[index][2];
    } else {
        COPY_POINT(out, node->envPoints[index]);
    }
}

static inline float InverseLength(float square) {
    float half = square * 0.5f;
    *(unsigned*)&square = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = square;
    return scale * (1.5f - half * scale * scale);
}

static inline void Normalize3(float* v) {
    float scale = InverseLength(v[2]*v[2] + v[1]*v[1] + v[0]*v[0]);
    if (scale != 0) {
        v[0] *= scale;
        v[1] *= scale;
        v[2] *= scale;
    }
}

static inline float Normalize3Len(float* v) {
    float length = FastRoot(v[2]*v[2] + v[1]*v[1] + v[0]*v[0]);
    if (length == 0) return 0;
    float inv = 1.0f / length;
    v[0] *= inv;
    v[1] *= inv;
    v[2] *= inv;
    return length;
}

static inline float Dot3(const float* a, const float* b) {
    return a[0]*b[0] + a[1]*b[1] + a[2]*b[2];
}

#define TRY_DROP_D(dx, dy, threshold) \
    float dir[3]; dir[0] = dx; dir[1] = dy; dir[2] = 0; \
    point[0] += dx * 40; point[1] += dy * 40; \
    toGoal[2] = 0; \
    toGoal[0] = points[0][0] - point[0]; \
    toGoal[1] = points[0][1] - point[1]; \
    Normalize3(toGoal); \
    alignment = Dot3(toGoal, dir); \
    if (alignment >= -0.1) { \
        outward[0] = point[0] - ledge->origin[0]; \
        outward[1] = point[1] - ledge->origin[1]; \
        outward[2] = 0; \
        length = Normalize3Len(outward); \
        if (length < 64) { \
            { float d = Dot3(outward, dir); alignment *= d; } \
            if (alignment >= -0.1) { \
                CopyPoint(nearPoint, point); \
                haveNear = true; \
            } \
        } else { \
            { float d = Dot3(outward, dir); alignment *= d; } \
            if (alignment >= threshold) { \
                if (alignment > 0.75) { \
                    CopyPoint(chosen, point); \
                    best = 1; \
                    break; \
                } \
                if (alignment > best) { best = alignment; CopyPoint(chosen, point); } \
            } \
        } \
    }

bool CIdealWorld::FindBotLedgeDropPath(CIdealObjective* objective, CWaypointNode** targets,
                                       int count, CNavPathState* out) {
    SHINE_GUARD("CIdeal_AI_World::mfBuildTraceWithDownwardsJumping") {
        searchExpansions = 0;
        if (count < 1) return false;
        float points[4][3];
        for (int i = 0; i < count; ++i) {
            if (i >= 4) { count = 4; break; }
            if (!targets[i]) { count = i; break; }
            COPY_POINT(points[i], targets[i]->origin);
        }
        ++objective->buildCounter;
        ++objective->inaccessibleCounter;
        COPY_POINT(path.directTarget, points[0]);
        if (!owner) return false;
        if (!owner->currentWaypoint) return false;
        ++g_nWaypoint_search_gen;
        RefreshBotVisibleWaypoints();
        int visible = visibleCount;
        int generation = g_nWaypoint_search_gen;
        landingGeneration = generation;
        ++g_nWaypoint_search_gen;
        CWaypointNode* ledges[24];
        int n = 0;
        for (i = 0; i < visible; ++i) {
            CWaypointNode* node = visibleNodes[i];
            if (!node) continue; if (!node->coverOrDuel) continue;
            ledges[n++] = node;
            if (n >= 24) break;
        }
        CWaypointNode* ledge = 0;
        for (i = 0; i < n; ++i) {
            float delta[3];
            delta[0] = targets[0]->origin[0] - ledges[i]->origin[0];
            delta[1] = targets[0]->origin[1] - ledges[i]->origin[1];
            delta[2] = targets[0]->origin[2] - ledges[i]->origin[2];
            float height = -delta[2];
            ledges[i]->dropScore = FastRoot(delta[1]*delta[1] + delta[0]*delta[0]) -
                                   height * 0.25 - ledges[i]->radius;
        }
        CNavPathState approach;
        float point[3], chosen[3], nearPoint[3], toGoal[3], outward[3];
        float best = -2;
        for (int attempt = 0; attempt < 10; ++attempt) {
            float minScore = 100000000;
            for (i = 0; i < n; ++i) {
                if (ledges[i]->dropScore < minScore) {
                    minScore = ledges[i]->dropScore;
                    ledge = ledges[i];
                }
            }
            if (!ledge) return false;
            float closest = 100000000;
            int index = -1;
            for (i = 0; i < ledge->envPointCount; ++i) {
                float env[3], delta[3];
                GetEnvironmentPoint(ledge, i, env);
                Subtract(delta, env, ledge->origin);
                float square = delta[0]*delta[0] + delta[1]*delta[1] + delta[2]*delta[2];
                if (square < closest) {
                    closest = square;
                    index = i;
                    if (square < 400) break;
                }
            }
            if (index == -1) {
                ledge->dropScore = 100000000;
                continue;
            }
            bool haveNear = false;
            best = -2;
            for (int slot = 0; slot < ledge->envPointCount; ++slot) {
                unsigned char flags = ledge->envFlags[slot];
                if ((flags & 3) != 3) continue;
                GetEnvironmentPoint(ledge, slot, point);
                float alignment, length;
                int side = flags & 0xc0;
                if (!side) { TRY_DROP_D(1, 0, -0.1); }
                else if (side == 0x40) { TRY_DROP_D(-1, 0, 0.2); }
                else if (side == 0x80) { TRY_DROP_D(0, 1, -0.1); }
                else if (side == 0xc0) { TRY_DROP_D(0, -1, -0.1); }
            }
            if (best < 0 && haveNear) {
                CopyPoint(chosen, nearPoint);
                best = 1;
            }
            if (best > 0) {
                ++g_nWaypoint_search_gen;
                approach.count = 0;
                owner->currentWaypoint->searchHops = 0;
                owner->currentWaypoint->searchGeneration = g_nWaypoint_search_gen;
                owner->currentWaypoint->predecessor = 0;
                owner->currentWaypoint->searchDepth = 0;
                if (!g_cvar_ai_fasttrace.integerValue)
                    SearchWaypointPathRecursive(owner->currentWaypoint, &ledge, 1, 0, 0, &approach, 0);
                else
                    FindReachableWaypointsForTargetList(owner->currentWaypoint, &ledge, 1, 0, 0, &approach, 0);
                if (!approach.count) {
                    ledge->dropScore = 100000000;
                    continue;
                }
                approach.targets[approach.count - 1].type = CHANGE_BY_RPOINT;
                approach.targets[approach.count - 1].subIndex = index;
                CopyPoint(point, chosen);
                break;
            }
            ledge->dropScore = 100000000;
            if (attempt >= n) break;
        }
        if (best < 0) return false;
        point[2] -= 16;
        if (!approach.count) return false;
        approach.targets[approach.count].type = CHANGE_BY_POINT_AND_FLY;
        approach.targets[approach.count].flags |= 1;
        approach.targets[approach.count].node = approach.targets[approach.count - 1].node;
        approach.targets[approach.count].position[0] = point[0];
        approach.targets[approach.count].position[1] = point[1];
        approach.targets[approach.count].position[2] = point[2];
        ++approach.count;
        float cost = approach.pathCost;
        CWaypointNode* visited[256];
        ++g_nWaypoint_search_gen;
        targets[0]->CollectReachableWaypointsBFS(visited, 256, 10);
        landingGeneration = g_nWaypoint_search_gen;
        float velocity[3], start[3];
        if (approach.count >= 2) {
            CWaypointNode* prev = approach.targets[approach.count - 2].node;
            velocity[0] = point[0] - prev->origin[0];
            velocity[1] = point[1] - prev->origin[1];
            velocity[2] = point[2] - prev->origin[2];
        } else if (approach.count >= 1) {
            CWaypointNode* prev = approach.targets[approach.count - 1].node;
            velocity[0] = point[0] - prev->origin[0];
            velocity[1] = point[1] - prev->origin[1];
            velocity[2] = point[2] - prev->origin[2];
        } else velocity[0] = velocity[1] = velocity[2] = 0;
        velocity[2] = 0;
        Normalize3(velocity);
        start[0] = point[0] + velocity[0] * 32;
        start[1] = point[1] + velocity[1] * 32;
        start[2] = point[2] + velocity[2] * 32;
        float speed = g_cvar_pl_maxspeed.numericValue * 0.75;
        velocity[0] *= speed;
        velocity[1] *= speed;
        bool retry = true;
        CWaypointNode* landings[4];
        int found;
retryLanding:
        {
            velocity[2] = -g_cvar_sv_gravity.numericValue * (0.1 * 0.1);
            g_sBotWaypointGraph.ScanNearbyNavigationTargets(start, velocity, *g_ppServer_entities);
            landings[0] = 0; landings[1] = 0; landings[2] = 0; landings[3] = 0;
            found = 0;
            CWaypointNode* fallback = 0;
            float limit = (owner->health - 20) * 0.5;
            if (limit < 0) limit = 0;
            if (g_sBotWaypointGraph.sampleCount <= 0) return false;
            for (int si = 0; si < g_sBotWaypointGraph.sampleCount; ++si) {
                float vz = g_sBotWaypointGraph.trajectory[si].velocity[2];
                int tactical = g_pServer_game_rules->settings->tactical;
                float damage = CalculateFallDamageFromSpeed(vz, tactical);
                if (damage > limit) break;
                if (g_sBotWaypointGraph.trajectory[si].candidateCount <= 0) continue;
                for (int j = 0; j < g_sBotWaypointGraph.trajectory[si].candidateCount; ++j) {
                    if (!g_sBotWaypointGraph.CheckWaypointLineOfSightToPoint(
                            g_sBotWaypointGraph.trajectory[si].candidates[j]->origin, 0, 0)) continue;
                    if (!fallback) {
                        fallback = g_sBotWaypointGraph.trajectory[si].candidates[j];
                        if (fallback->searchGeneration == generation) fallback = 0;
                    }
                    CWaypointNode* node = g_sBotWaypointGraph.trajectory[si].candidates[j];
                    node->landingScore = g_sBotWaypointGraph.trajectory[si].velocity[2];
                    if (g_sBotWaypointGraph.trajectory[si].velocity[2] < landingVelocity)
                        node->landingScore -= 100;
                    if (node->searchGeneration == landingGeneration) node->landingScore += 400;
                    node->landingScore -= Distance(g_sBotWaypointGraph.trajectory[si].position, node->origin) / si * 5;
                    if (node->poiType == BotMovement::Ladder) node->landingScore -= 200;
                    if (node == owner->currentWaypoint) node->landingScore -= 1900;
                    if (!node->neighborCount) node->landingScore -= 2000;
                    else node->landingScore += node->neighborCount * 80;
                    if (!node->envPointCount) node->landingScore -= 1000;
                    else node->landingScore += node->envPointCount * 5;
                    if (!node->coverOrDuel) {
                        node->landingScore -= 500;
                        node->landingScore -= node->radius * node->radius / (node->envPointCount + 1);
                    }
                    int k, m;
                    bool replace;
                    if (found >= 4) {
                        if (landings[3]->landingScore < node->landingScore) {
                            for (k = 0; k < 4; ++k)
                                if (landings[k]->landingScore < node->landingScore) break;
                            replace = true;
                        } else {
                            replace = false;
                        }
                    } else {
                        for (k = 0; k < found; ++k)
                            if (landings[k]->landingScore < node->landingScore) break;
                        for (m = found - 1; m >= k; --m) landings[m + 1] = landings[m];
                        landings[k] = node;
                        ++found;
                        replace = false;
                    }
                    if (replace) {
                        for (m = 2; m >= k; --m) landings[m + 1] = landings[m];
                        landings[k] = node;
                    }
                }
            }
            if (!found && fallback) {
                landings[0] = fallback;
                found = 1;
            }
            if (!landings[0]) {
                if (!retry) return false;
                retry = false;
                velocity[0] = velocity[1] = 0;
                goto retryLanding;
            }
        }
        CNavPathState path;
        for (i = 0; i < found; ++i) {
            CWaypointNode* node = landings[i];
            out->count = 0;
            node->searchHops = 0;
            node->searchGeneration = ++g_nWaypoint_search_gen;
            node->predecessor = 0;
            node->searchDepth = 0;
            if (!g_cvar_ai_fasttrace.integerValue)
                SearchWaypointPathRecursive(node, targets, 1, 0, 0, &path, 0);
            else
                FindReachableWaypointsForTargetList(node, targets, 1, 0, 0, &path, 0);
            if (path.count && path.count + approach.count <= 63) {
                *out = approach;
                if (out->count) break;
            }
        }
        if (!out->count) return false;
        int offset = out->count;
        out->count += path.count;
        for (i = 0; i < path.count; ++i) out->targets[offset + i] = path.targets[i];
        out->targets[approach.count - 1].type = CHANGE_BY_POINT_AND_FLY;
        out->targets[approach.count - 1].flags |= 1;
        out->pathCost = path.pathCost + cost + 1;
        return true;
    } SHINE_UNGUARD
}
#undef TRY_DROP_D
#undef COPY_POINT

bool CIdealWorld::ApplyBotArrivalBraking() {
    if (!owner) goto fail;
    if (!mainObjective) goto brake;
    {
        if (!(owner->flags & BotMovement::Grounded)) goto fail;
        float delta[3], position[3], target[3];
        CopyPoint(position, owner->origin);
        position[2] += 18;
        switch (mainObjective->moveTo) {
        case MOVE_TO_NONE:
        case MOVE_TO_TARG_POI: goto fail;
        case MOVE_TO_RPOINT:
            if (mainObjective->waypoint) {
                CopyPoint(target, ((CWaypointNode*)mainObjective->waypoint)->origin);
                if (!WithinRadius(target, position, 50)) goto fail;
            }
            break;
        case MOVE_TO_CARRYING:
            if (mainObjective->carrying) {
                CopyPoint(target, ((CEntity*)mainObjective->carrying)->origin);
                if (!WithinRadius(target, position, 50)) goto fail;
            }
            break;
        case MOVE_TO_ENEMY:
            mainObjective->ValidateEnemy();
            if (mainObjective->enemy) {
                CopyPoint(target, ((CEntity*)mainObjective->enemy)->origin);
                if (!WithinRadius(target, position, 50)) goto fail;
            }
            break;
        case MOVE_TO_DEFENDED:
            if (mainObjective->defended) {
                CopyPoint(target, ((CEntity*)mainObjective->defended)->origin);
                if (!WithinRadius(target, position, 50)) goto fail;
            }
            break;
        case MOVE_TO_TARGITEM:
            mainObjective->ValidateItem();
            if (mainObjective->item) {
                CopyPoint(target, ((CEntity*)mainObjective->item)->origin);
                Subtract(delta, target, position);
                if (delta[2] < -30) delta[2] += 30;
                else if (delta[2] > 30) delta[2] -= 30;
                else delta[2] = 0;
                if (!WithinRadius(delta, 16)) goto fail;
            }
            break;
        default: goto fail;
        }
    }
brake:
    {
        float* v = owner->velocity;
        union { unsigned bits; float speed; } length;
        length.speed = v[0]*v[0] + v[1]*v[1] + v[2]*v[2];
        if (length.bits) {
            unsigned bits = length.bits;
            length.bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
                          ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
            if (length.speed > 120) {
                float scale = (length.speed - 120) / length.speed;
                v[0] *= scale;
                v[1] *= scale;
                v[2] *= scale;
                return true;
            }
        }
        owner->velocity[0] = owner->velocity[1] = owner->velocity[2] = 0;
        return true;
    }
fail:
    return false;
}

bool CIdealWorld::CheckBotCanLandOnWaypoint(CWaypointNode* node) {
    if (!node) return false;
    float target[3], predicted[3], delta[3];
    float z = node->origin[2] - 30 - 18;
    float time = 0;
    float x = owner->velocity[0], y = owner->velocity[1];
    float speed = FastRoot(y*y + x*x);
    if (!PredictBotDescentAtHeight(predicted, z, &time)) return false;
    float travel = speed * time;
    if (speed < g_cvar_pl_maxairspeed.numericValue * 0.9)
        travel = g_cvar_pl_maxairspeed.numericValue * time * 0.9;
    float acceleration = (time - 0.1) * g_cvar_pl_AirAccelerate.numericValue * 120.0;
    float error = acceleration * time * 0.5;
    if (error < 0) error = 0;
    if (time < 2) error += (2 - time) * 50;
    error = error + node->radius + 32;
    if (!node->groundObject) CopyPoint(target, node->center);
    else CopyPoint(target, node->origin);
    Subtract(delta, target, predicted);
    delta[2] -= 30;
    if (!WithinRadius(delta, error)) return false;
    delta[0] = target[0] - owner->origin[0];
    delta[1] = target[1] - owner->origin[1];
    delta[2] = 0;
    travel = travel + node->radius + 32;
    if (!WithinRadius(delta, travel)) return false;
    return true;
}
