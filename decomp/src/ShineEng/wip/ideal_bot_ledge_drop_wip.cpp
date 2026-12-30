#include "ideal_classes.h"
#include "entity_client.h"
#include "bot_path.h"

extern "C" {
extern NetworkCvar g_cvar_sv_gravity;
extern unsigned g_aFastSqrtMantissaTable[];
}
extern CReferenceMap g_sBotWaypointGraph;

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

static inline float FastRoot(float square) {
    unsigned bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return *(float*)&bits;
}

#include "guard.h"
#include "server_services.h"
extern int g_nWaypoint_search_gen;
extern "C" {
extern CEntity** g_ppServer_entities;
extern NetworkCvar g_cvar_ai_fasttrace;
float __cdecl CalculateFallDamageFromSpeed(float, int);
}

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

static inline void NormalizeHorizontal(float* v, int component) {
    float scale = InverseLength(v[0]*v[0] + v[1]*v[1] + v[2]*v[2]);
    if (scale != 0) {
    if (component != -1) *(volatile float*)&v[2] = 0;
        v[0] *= scale;
        if (component == 0) *(volatile float*)&v[1] = v[1] * scale; else v[1] *= scale;
        if (component == -1) v[2] *= scale;
    }
}

static inline float NormalizeAndGetLength(float* v, int component) {
    float length = FastRoot(v[0]*v[0] + v[1]*v[1] + v[2]*v[2]);
    if (length == 0) return 0;
    float inv = 1.0f / length;
    if (component != -1) *(volatile float*)&v[2] = 0;
    v[0] *= inv;
    if (component == 0) *(volatile float*)&v[1] = v[1] * inv; else v[1] *= inv;
    
    return length;
}

#define TRY_DROP(axis, sign, threshold) \
    point[axis] += sign * 40; \
    *(volatile float*)&toGoal[2] = 0; \
    toGoal[0] = points[0][0] - point[0]; \
    toGoal[1] = points[0][1] - point[1]; \
    NormalizeHorizontal(toGoal, axis); \
    alignment = toGoal[axis] * sign; \
    if (alignment < -0.1) continue; \
    Subtract(outward, point, ledge->origin); \
    *(volatile float*)&outward[2] = 0; \
    length = NormalizeAndGetLength(outward, axis); \
    if (length < 64) { \
        alignment *= outward[axis] * sign; \
        if (alignment < -0.1) continue; \
        CopyPoint(nearPoint, point); \
        haveNear = true; \
        continue; \
    } \
    alignment *= outward[axis] * sign; \
    if (alignment < threshold) continue; \
    if (alignment > 0.75) { \
        CopyPoint(chosen, point); \
        best = 1; \
        break; \
    } \
    if (alignment > best) { best = alignment; CopyPoint(chosen, point); }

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
            if (index < 0) {
                ledge->dropScore = 100000000;
                continue;
            }
            bool haveNear = false;
            best = -2;
            for (i = 0; i < ledge->envPointCount; ++i) {
                unsigned char flags = ledge->envFlags[i];
                if ((flags & 3) != 3) continue;
                GetEnvironmentPoint(ledge, i, point);
                float alignment, length;
                int side = flags & 0xc0;
                if (!side) { TRY_DROP(0, 1, -0.1); }
                else if (side == 0x40) { TRY_DROP(0, -1, 0.2); }
                else if (side == 0x80) { TRY_DROP(1, 1, -0.1); }
                else if (side == 0xc0) { TRY_DROP(1, -1, -0.1); }
                else continue;
            }
            if (best < 0 && haveNear) {
                CopyPoint(chosen, nearPoint);
                best = 1;
            }
            else if (best <= 0) {
                ledge->dropScore = 100000000;
                if (attempt >= n) break;
                continue;
            }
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
            approach.targets[approach.count - 1].type = 0;
            approach.targets[approach.count - 1].subIndex = index;
            CopyPoint(point, chosen);
            break;
        }
        if (best < 0) return false;
        point[2] -= 16;
        if (!approach.count) return false;
        approach.targets[approach.count].type = 4;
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
        if (approach.count >= 2)
            Subtract(velocity, point, approach.targets[approach.count - 2].node->origin);
        else if (approach.count >= 1)
            Subtract(velocity, point, approach.targets[approach.count - 1].node->origin);
        else velocity[0] = velocity[1] = velocity[2] = 0;
        velocity[2] = 0;
        NormalizeHorizontal(velocity, -1);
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
            for (i = 0; i < g_sBotWaypointGraph.sampleCount; ++i) {
                float vz = g_sBotWaypointGraph.trajectory[i].velocity[2];
                int tactical = g_pServer_game_rules->settings->tactical;
                float damage = CalculateFallDamageFromSpeed(vz, tactical);
                const volatile float& loss = damage;
                if (loss > limit) break;
                if (g_sBotWaypointGraph.trajectory[i].candidateCount <= 0) continue;
                for (int j = 0; j < g_sBotWaypointGraph.trajectory[i].candidateCount; ++j) {
                    if (!g_sBotWaypointGraph.CheckWaypointLineOfSightToPoint(
                            g_sBotWaypointGraph.trajectory[i].candidates[j]->origin, 0, 0)) continue;
                    if (!fallback) {
                        fallback = g_sBotWaypointGraph.trajectory[i].candidates[j];
                        if (fallback->searchGeneration == generation) fallback = 0;
                    }
                    CWaypointNode* node = g_sBotWaypointGraph.trajectory[i].candidates[j];
                    node->landingScore = g_sBotWaypointGraph.trajectory[i].velocity[2];
                    if (g_sBotWaypointGraph.trajectory[i].velocity[2] < landingVelocity)
                        node->landingScore -= 100;
                    if (node->searchGeneration == landingGeneration) node->landingScore += 400;
                    node->landingScore -= Distance(g_sBotWaypointGraph.trajectory[i].position, node->origin) / i * 5;
                    if (node->poiType == 7) node->landingScore -= 200;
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
                    if (found >= 4) {
                        if (landings[3]->landingScore < node->landingScore) {
                        for (k = 0; k < 4; ++k)
                            if (landings[k]->landingScore < node->landingScore) break;
                        for (m = 2; m >= k; --m) landings[m + 1] = landings[m];
                        landings[k] = node;
                        }
                    } else {
                        for (k = 0; k < found; ++k)
                            if (landings[k]->landingScore < node->landingScore) break;
                        for (m = found - 1; m >= k; --m) landings[m + 1] = landings[m];
                        landings[k] = node;
                        ++found;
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
        out->targets[approach.count - 1].type = 4;
        out->targets[approach.count - 1].flags |= 1;
        out->pathCost = path.pathCost + cost + 1;
        return true;
    } SHINE_UNGUARD
}
#undef TRY_DROP
