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

bool CIdealWorld::FindBotPathToTargetList(CIdealObjective* objective, CWaypointNode** targets,
                                          int count, CNavPathState* out) {
    SHINE_GUARD("CIdeal_AI_World::mfBuildFlyTrace") {
        searchExpansions = 0;
        float points[4][3];
        for (int i = 0; i < count; ++i) {
            if (i >= 4) { count = 4; break; }
            if (!targets[i]) { count = i; break; }
            COPY_POINT(points[i], targets[i]->origin);
        }
        ++objective->buildCounter;
        ++objective->inaccessibleCounter;
        COPY_POINT(path.directTarget, points[0]);
        if (!owner || !owner->currentWaypoint) return false;
        if (count > 1) count = 1;
        CWaypointNode* frontier[2][300];
        CWaypointNode* checked[64];
        int checkedCount = 0;
        int generation = ++g_nWaypoint_search_gen;
        landingGeneration = generation;
        if (count > 0) {
            int current = 0, added = 0, depth = 0;
            targets[0]->searchGeneration = generation;
            frontier[0][0] = targets[0];
            targets[0]->hops = 0;
            int next = 1, n = 1;
            for (; depth < 10; ++depth) {
                for (int p = 0; p < n; ++p) {
                    int idx = *(volatile int*)&current * 300 + p;
                    CWaypointNode* node = (&frontier[0][0])[idx];
                    for (int j = 0; j < node->neighborCount; ++j) {
                        CWaypointNode* other = node->neighbors[j];
                        if (other->searchGeneration == g_nWaypoint_search_gen) continue;
                        other->hops = depth + 1;
                        frontier[next][added++] = other;
                        other->searchGeneration = g_nWaypoint_search_gen;
                    }
                }
                n = added;
                added = 0;
                if (!next) { next = 1; current = 0; }
                else { next = 0; current = 1; }
                if (!n) break;
            }
        }
        ++g_nWaypoint_search_gen;
        g_sBotWaypointGraph.ScanNearbyNavigationTargets(owner->origin, owner->velocity, *g_ppServer_entities);
        CWaypointNode* best = 0;
        float bestScore = -1000000;
        if (g_sBotWaypointGraph.sampleCount <= 0) return false;
        for (i = 0; i < g_sBotWaypointGraph.sampleCount && checkedCount < 64; ++i) {
            if (g_sBotWaypointGraph.trajectory[i].candidateCount <= 0) continue;
            for (int j = 0; j < g_sBotWaypointGraph.trajectory[i].candidateCount; ++j) {
                bool found = false;
                for (int k = 0; k < checkedCount; ++k)
                    if (checked[k] == g_sBotWaypointGraph.trajectory[k].candidates[j]) {
                        found = true;
                        break;
                    }
                if (found) continue;
                if (!g_sBotWaypointGraph.CheckWaypointLineOfSightToPoint(
                        g_sBotWaypointGraph.trajectory[i].candidates[j]->origin, 0, 0)) continue;
                CWaypointNode* node = g_sBotWaypointGraph.trajectory[i].candidates[j];
                checked[checkedCount++] = node;
                if (checkedCount >= 64) break;
                node->landingScore = g_sBotWaypointGraph.trajectory[i].velocity[2];
                if (g_sBotWaypointGraph.trajectory[i].velocity[2] < landingVelocity)
                    node->landingScore -= 100;
                node->landingScore -= Distance(g_sBotWaypointGraph.trajectory[i].position, node->origin) / i * 5;
                if (!j) node->landingScore += 100;
                if (node->searchGeneration == landingGeneration)
                    node->landingScore += (15 - node->hops) * 40;
                if (node == targets[0]) node->landingScore += 4000;
                if (!node->neighborCount) node->landingScore -= 2000;
                else node->landingScore += node->neighborCount * 80;
                if (!node->envPointCount) node->landingScore -= 1000;
                else node->landingScore += node->envPointCount * 8;
                if (!node->coverOrDuel) {
                    node->landingScore -= 400;
                    node->landingScore -= node->radius * node->radius / (node->envPointCount + 1);
                }
                if (node->landingScore > bestScore) {
                    best = node;
                    bestScore = node->landingScore;
                }
            }
        }
        if (!best) return false;
        CNavPathState path;
        ++g_nWaypoint_search_gen;
        best->searchHops = 0;
        best->searchGeneration = g_nWaypoint_search_gen;
        best->predecessor = 0;
        best->searchDepth = 0;
        if (!g_cvar_ai_fasttrace.integerValue)
            SearchWaypointPathRecursive(best, targets, 1, 0, 0, &path, 0);
        else
            FindReachableWaypointsForTargetList(best, targets, 1, 0, 0, &path, 0);
        out->count = 0;
        *out = path;
        out->direct = 0;
        if (out->count > 0) return true;
        return false;
    } SHINE_UNGUARD
}

