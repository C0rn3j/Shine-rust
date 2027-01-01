#include "ideal_classes.h"
#include "bot_destinations.h"
#include "guard.h"
#include "waypoint_triggers.h"

extern CReferenceMap g_sBotWaypointGraph;
extern int g_nWaypoint_search_gen;

extern "C" {
__declspec(dllimport) int __cdecl rand();
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
double __cdecl sqrt(double);
__declspec(dllimport) double __cdecl floor(double);
}
#pragma intrinsic(sqrt)

#define RANDOM_UNIT ((rand() & 0x7fff) / 32767.0f)
#define COPY3(d,s) (d)[0]=(s)[0]; (d)[1]=(s)[1]; (d)[2]=(s)[2]
#define SUB3(d,a,b) (d)[0]=(a)[0]-(b)[0]; (d)[1]=(a)[1]-(b)[1]; (d)[2]=(a)[2]-(b)[2]

#define WATER_RISE(weight) \
    if (owner->inWater > 0 && node->origin[2] > owner->origin[2] + 40) { \
        float rise = node->origin[2] - (owner->origin[2] + 40); \
        if (rise > 256) rise = 256; \
        node->landingScore += rise * weight; \
    }

// 0x100bb610
extern "C" void AICallback_Walk_GetTargetsFild(CIdealObjective* obj) {
    SHINE_GUARD("AIF_OBJ_Walk_GetTargetsFild") {
        int history = 8;
        if (g_sBotWaypointGraph.clusterCount < 24) history = g_sBotWaypointGraph.clusterCount / 3;
        CEntity* owner = obj->world->owner;
        if (!owner->currentWaypoint) {
            float point[3];
            point[2] = owner->origin[2] + 30;
            point[0] = owner->origin[0];
            point[1] = owner->origin[1];
            owner->currentWaypoint = g_sBotWaypointGraph.FindNearestWaypointInGrid(point);
        }
        if (!owner->currentWaypoint || !owner->currentWaypoint->cluster) return;
        CWaypointCluster* start = owner->currentWaypoint->cluster;
#define CLUSTER_MARK(c) (*(int*)&(c)->field64[4])
        CLUSTER_MARK(start) = ++g_nWaypoint_search_gen;
        obj->world->RefreshBotVisibleWaypoints();
        int count = obj->world->visibleCount;
        CWaypointNode* nodes[512];
        bool distant = false;
        if (count < 10) {
            CWaypointCluster* cluster = 0;
            distant = true;
            CLUSTER_MARK(start) = ++g_nWaypoint_search_gen;
            for (int i = 0; i < start->neighborCount; ++i)
                CLUSTER_MARK(start->neighbors[i]) = g_nWaypoint_search_gen;
            for (i = 0; i < 20; ++i) {
                int index = (int)floor(RANDOM_UNIT * g_sBotWaypointGraph.clusterCount);
                if (index == g_sBotWaypointGraph.clusterCount) --index;
                if (index < 0) index = 0;
                cluster = g_sBotWaypointGraph.clusters[index];
                if (cluster && CLUSTER_MARK(cluster) != g_nWaypoint_search_gen && cluster->neighborCount > 0) break;
            }
            if (cluster) {
                int index = (int)floor(RANDOM_UNIT * cluster->pointCount);
                if (index == cluster->pointCount) index = 0;
                if (cluster->points[index]) count = cluster->points[index]->CollectWaypointsBfs(nodes, 512, 18);
                else for (i = 0; i < count; ++i) nodes[i] = obj->world->visibleNodes[i];
            } else for (i = 0; i < count; ++i) nodes[i] = obj->world->visibleNodes[i];
        } else for (int i = 0; i < count; ++i) nodes[i] = obj->world->visibleNodes[i];
#undef CLUSTER_MARK
        float scale = count / 64.0;
        if (scale > 1) scale = (scale - 1) * 0.3 + 1.0;
        if (scale > 2) scale = (scale - 2) * 0.3 + 2.0;
        for (int n = 0; n < count; ++n)
            nodes[n]->landingScore = (3 - scale) * (nodes[n]->hops * 25);
        int indices[4] = {-1,-1,-1,-1};
        float scores[4] = {-100000,-100000,-100000,-100000};
#define node nodes[n]
        for (n = 0; n < count; ++n) {
            if ((node->contents & WP_TRIGGER_HURT) && node->triggerCount && node->triggers[0]->className &&
                !_stricmp(node->triggers[0]->className, "trigger_hurt") &&
                node->triggers[0]->touchDebounceTime > 0) node->landingScore -= 1000000;
            if (node->cluster == start) node->landingScore -= 1300;
            else if (distant) {
                float delta[3];
                SUB3(delta, node->origin, owner->origin);
                node->landingScore -= sqrt(delta[0]*delta[0] + delta[1]*delta[1]) - delta[2]*delta[2]*0.1;
            }
            int j;
            if (history > 0) for (j = 0; j < history; ++j) {
                if (obj->GetStorageDword(j) && node->cluster == (CWaypointCluster*)obj->GetStorageDword(j)) {
                    node->landingScore -= 500;
                    break;
                }
            }
            node->landingScore += (3 - scale) * (node->origin[2] - (owner->origin[2] + 40));
            WATER_RISE(4);
            node->landingScore += node->neighborCount * 20;
            node->landingScore += node->envPointCount * 0.5;
            for (j = 0; j < 4; ++j) {
                if (scores[j] < node->landingScore) {
                    for (int k = 3; k > j; --k) {
                        scores[k] = scores[k-1];
                        indices[k] = indices[k-1];
                    }
                    indices[j] = n;
                    scores[j] = node->landingScore;
                    break;
                }
            }
        }
#undef node
        if (count > 0) {
            CWaypointNode* best;
            if (indices[0] != -1) {
                float firstScore = scores[0];
                int choices = 1;
                for (int j = 1; j < 4; ++j)
                    if (scores[j] > firstScore * 0.5) choices = j + 1;
                int index = (int)floor(RANDOM_UNIT * choices);
                if (index >= choices) index = 0;
                best = nodes[indices[index]];
            } else {
                n = (int)floor(RANDOM_UNIT * count);
                if (n >= count) n = 0;
                best = nodes[n];
            }
            float dest[3];
            COPY3(dest, best->origin);
            obj->moveTo = MOVE_TO_RPOINT;
            COPY3(obj->point, dest);
            obj->waypoint = best;
            for (n = history - 1; n > 0; --n)
                obj->SetStorageDword(n, obj->GetStorageDword(n-1));
            obj->SetStorageDword(0, (unsigned)best->cluster);
        } else obj->moveTo = MOVE_TO_NONE;
    } SHINE_UNGUARD
}
