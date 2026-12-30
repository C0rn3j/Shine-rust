#include "bot_path.h"

extern "C" {
extern unsigned char g_byFastRandIndex;
extern float g_aFastRandTable256[];
}

bool CWaypointNode::ReconstructReachableWaypointPath(CNavPathState* path) {
    if (!path) return false;
    if (!hops) {
        path->count = 1;
        path->cursor = 0;
        // A one-node path still consumes a draw for every descriptor.
        for (int i = 0; i < 64; ++i) {
            float draw = g_aFastRandTable256[g_byFastRandIndex++];
            float pointCount = (float)envPointCount;
            float env = draw;
            env *= pointCount;
            path->targets[i].subIndex = (unsigned char)env;
            path->targets[i].node = this;
            path->targets[i].type = 0;
            path->targets[i].flags = 0;
        }
    } else {
        int count = 0;
        path->count = hops + 1;
        path->pathCost = pathCost;
        CWaypointNode* node = this;
        while (node) {
            int i = node->hops;
            path->targets[i].node = node;
            int r = g_byFastRandIndex;
            ++g_byFastRandIndex;
            path->targets[i].subIndex = (unsigned char)(node->envPointCount * g_aFastRandTable256[r]);
            path->targets[i].type = 0;
            path->targets[i].flags = 0;
            if (!node->predecessor && node->hops) return false;
            int previous = node->hops;
            node = node->predecessor;
            if (++count > 65) return false;
            if (node && previous <= node->hops) return false;
        }
    }
    path->startWait = 0;
    path->wait = 0;
    return true;
}
