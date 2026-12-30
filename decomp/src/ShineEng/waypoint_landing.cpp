#include "server_waypoints.h"

extern "C" {
extern CEntity** g_ppServer_entities;
extern unsigned g_aFastSqrtMantissaTable[];
}
extern float g_vectorOrigin[];

static inline unsigned WaypointRootBits(unsigned bits) {
    return g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
}

void CReferenceMap::RebuildSpecialWaypointNeighbors(CWaypointNode* node) {
    if (!node)
        return;
    node->envPointCount = 1;
    node->envPoints[0][0] = node->origin[0];
    node->envPoints[0][1] = node->origin[1];
    node->envPoints[0][2] = node->origin[2];
    node->envFlags[0] = 0;
    node->neighborCount = 0;

    CWaypointNode* candidates[256];
    int i, j, count = 0;
    ScanNearbyNavigationTargets(node->origin, g_vectorOrigin, g_ppServer_entities[0]);
    if (sampleCount <= 0)
        return;
    for (i = 0; i < sampleCount; ++i) {
        if (trajectory[i].candidateCount <= 0)
            continue;
        for (j = 0; j < trajectory[i].candidateCount; ++j) {
            if (!CheckWaypointLineOfSightToPoint(trajectory[i].candidates[j]->origin, 0, 0))
                continue;
            CWaypointNode* other = trajectory[i].candidates[j];
            // The original limit check breaks only the current sample, after inserting.
            candidates[count++] = other;
            if (count >= 256)
                break;

            other->landingScore = trajectory[i].velocity[2];
            if (trajectory[i].velocity[2] < -1000)
                other->landingScore -= 10000;

            float x = trajectory[i].position[0] - other->origin[0];
            float y = trajectory[i].position[1] - other->origin[1];
            float z = trajectory[i].position[2] - other->origin[2];
            float square = x * x + y * y + z * z;
            float distance;
            if (!*(unsigned*)&square)
                distance = 0;
            else {
                *(unsigned*)&square = WaypointRootBits(*(unsigned*)&square);
                distance = square;
            }
            // The sample index is zero-based, including in the divisor.
            other->landingScore -= distance / i * 5;
            if (!j)
                other->landingScore += 100;
            if (!other->neighborCount)
                other->landingScore -= 2000;
            else
                other->landingScore += other->neighborCount * 80;
            if (!other->envPointCount)
                other->landingScore -= 1000;
            else
                other->landingScore += other->envPointCount * 8;
            if (!other->coverOrDuel)
                other->landingScore =
                    other->landingScore - 400 - other->radius * other->radius / (other->envPointCount + 1);
        }
    }

    if (count <= 0)
        return;
    int total = count;
    for (i = 0; i < total; ++i) {
        int best = 0;
        CWaypointNode* other = candidates[0];
        if (!other)
            break;
        for (j = 1; j < count; ++j) {
            if (!candidates[j])
                break;
            if (other->landingScore < candidates[j]->landingScore) {
                other = candidates[j];
                best = j;
            }
        }
        node->neighbors[node->neighborCount++] = other;
        if (node->neighborCount >= 30)
            break;
        --count;
        candidates[best] = candidates[count];
        candidates[count] = 0;
        if (count <= 0)
            break;
    }
}
