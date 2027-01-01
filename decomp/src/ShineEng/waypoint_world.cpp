#include "server_waypoints.h"
#include "server_trace.h"
#include "factories/entity.h"
#include "guard.h"
#include "waypoint_types.h"

extern "C" const Vector3 g_waypointGridOffsets[25];
extern "C" double __cdecl fabs(double);
bool TraceNavigationStepBetweenPoints(float*, float*, int, char, char);
float SampleWorldWaypointFloorHeight(CEntity*, float*, ServerTraceResult*, float);

#define CopyPoint(dest, src) \
    {                        \
        dest[0] = src[0];    \
        dest[1] = src[1];    \
        dest[2] = src[2];    \
    }

int CReferenceMap::EvaluateAndPlaceWorldWaypoint(CEntity* entity, float x, float y, float stepX, float stepY,
                                                 int flags) {
    SHINE_GUARD("CReferenceMap::mfTraceVert") {
        int mask = 0x2010103;
        Vector3 low = {-16, -16, -30}, high = {16, 16, 30}, a, b;
        Vector3 samples[25];
        ServerTraceResult floor[25], result;
        CEntity* triggers[25][4];
        int i, j, k, counts[25], group[25];

        if (!entity) return -1;
        float z = entity->maxs[2] + 10;
        for (i = 0; i < 25; ++i) {
            samples[i][0] = x + stepX * g_waypointGridOffsets[i][0];
            samples[i][1] = y + stepY * g_waypointGridOffsets[i][1];
            samples[i][2] = z;
            floor[i].startSolid = 1;
        }
        do {
            unsigned open, contents[25], inside;
            do {
                inside = open = 0;
                z -= 31;
                for (i = 0; i < 25; ++i) {
                    samples[i][2] = z;
                    if (floor[i].startSolid || z - low[2] <= floor[i].endPosition[2]) {
                        floor[i].startSolid = 1;
                        contents[i] = g_sServerCollisionWorld.ServerWorldPointContents(samples[i]);
                        inside |= ~(contents[i] & 0x40000000);
                        open |= ~contents[i];
                    }
                }
                if (!(inside & 0x40000000)) return -3;
                open = ~(open & 1);
            } while (entity->mins[2] < z && (open & 1));

            if (!(open & 1)) {
                float highest = entity->mins[2] - 8;
                bool found = false;
                float span = stepX > stepY ? stepX : stepY;
                for (i = 0; i < 25; ++i) {
                    if (!floor[i].startSolid) samples[i][2] = floor[i].endPosition[2] + low[2] - 16;
                    float current =
                        SampleWorldWaypointFloorHeight(entity, samples[i], floor + i, highest - span - 36);
                    if (!floor[i].startSolid && current > highest) {
                        found = true;
                        highest = current;
                    }
                }
                if (found) {
                    float limit = stepY > stepX ? stepY : stepX;

                    group[0] = 0;
                    group[1] = 1;
                    group[2] = 2;
                    group[3] = 3;
                    group[4] = 4;
                    group[5] = 5;
                    group[6] = 6;
                    group[7] = 7;
                    group[8] = 8;
                    group[9] = 9;
                    group[10] = 10;
                    group[11] = 11;
                    group[12] = 12;
                    group[13] = 13;
                    group[14] = 14;
                    group[15] = 15;
                    group[16] = 16;
                    group[17] = 17;
                    group[18] = 18;
                    group[19] = 19;
                    group[20] = 20;
                    group[21] = 21;
                    group[22] = 22;
                    group[23] = 23;
                    group[24] = 24;
                    if (highest > entity->mins[2]) {

                        for (i = 0; i < 25; ++i) {
                            counts[i] = 0;
                            for (j = 0; j < 4; ++j)
                                triggers[i][j] = 0;
                            if (floor[i].startSolid) continue;
                            if (fabs(floor[i].endPosition[2] - highest) < limit) {
                                Vector3 mins, maxs;
                                mins[0] = low[0] + floor[i].endPosition[0];
                                mins[1] = low[1] + floor[i].endPosition[1];
                                mins[2] = low[2] + floor[i].endPosition[2];
                                maxs[0] = high[0] + floor[i].endPosition[0];
                                maxs[1] = high[1] + floor[i].endPosition[1];
                                maxs[2] = high[2] + floor[i].endPosition[2];
                                CEntity* ent = QueryAreaAttachedEntitiesChain(mins, maxs, 0);
                                if (!ent) continue;
                                counts[i] = 1;
                                triggers[i][0] = ent;
                                while (counts[i] < 4) {
                                    ent = ent->chain;

                                    triggers[i][counts[i]++] = ent;
                                    if (!ent) break;
                                }
                            } else
                                floor[i].startSolid = 1;
                        }
                        for (i = 0; i < 25; ++i) {
                            if (floor[i].startSolid || fabs(floor[i].endPosition[2] - highest) >= limit)
                                continue;
                            if (group[i] == i) {
                                for (j = i + 1; j < 25; ++j) {
                                    if (floor[j].startSolid || j == i ||
                                        fabs(floor[j].endPosition[2] - highest) >= limit ||
                                        counts[i] != counts[j])
                                        continue;
                                    // Separate indices keep VC6's trigger loads in the original order.
                                    int candidateRow = j;
                                    int sourceRow = i;
                                    bool mismatch = false;
                                    for (k = 0; k < counts[i]; ++k)
                                        if (triggers[sourceRow][k] != triggers[candidateRow][k]) {
                                            mismatch = true;
                                            break;
                                        }
                                    if (mismatch || group[j] != j) continue;
                                    CopyPoint(a, floor[i].endPosition);
                                    CopyPoint(b, floor[j].endPosition);
                                    bool valid = TraceNavigationStepBetweenPoints(a, b, 0, 0, 0);
                                    if (!valid) continue;
                                    for (k = 0; k < j; ++k) {
                                        if (k == i || k == j || floor[k].startSolid || group[k] != i)
                                            continue;
                                        CopyPoint(a, floor[k].endPosition);
                                        valid = TraceNavigationStepBetweenPoints(a, b, 0, 0, 0);
                                        if (!valid) break;
                                    }
                                    if (valid) group[j] = i;
                                }
                            } else {
                                for (j = 0; j < 25; ++j) {
                                    if (floor[j].startSolid || j == i ||
                                        fabs(floor[j].endPosition[2] - highest) >= limit ||
                                        group[j] != group[i])
                                        continue;
                                    CopyPoint(a, floor[i].endPosition);
                                    CopyPoint(b, floor[j].endPosition);
                                    if (!TraceNavigationStepBetweenPoints(a, b, 0, 0, 0)) {
                                        group[i] = i;
                                        break;
                                    }
                                }
                            }
                        }
                        for (i = 0; i < 25; ++i) {
                            Vector3 center;
                            center[0] = 0;
                            center[1] = 0;
                            center[2] = 0;
                            float count = 0;
                            for (j = 0; j < 25; ++j) {
                                if (group[j] != i || floor[j].startSolid ||
                                    fabs(floor[j].endPosition[2] - highest) >= limit)
                                    continue;
                                center[0] += floor[j].endPosition[0];
                                center[1] += floor[j].endPosition[1];
                                center[2] += floor[j].endPosition[2];
                                count += 1;
                            }
                            if (count > 0) {
                                float factor = 1.0f / count;
                                center[0] *= factor;
                                center[1] *= factor;
                                center[2] *= factor;
                                result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
                                    center, low, high, center, 0, mask, 0);
                                if (!result.startSolid) {
                                    if (ShouldRejectWaypointBoxPlacement(center, entity, low, high))
                                        goto fallback;
                                    center[2] += 1;
                                    Vector3 down;
                                    CopyPoint(down, center);
                                    down[2] -= 24;
                                    result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
                                        center, low, high, down, 0, mask, 0);
                                    if (result.fraction == 1) goto fallback;

                                    if (counts[i] > 0)
                                        AddNavigationWaypointNode(center, triggers[i], 0,
                                                                  BotMovement::DefaultWaypoint, 0);
                                    else
                                        AddNavigationWaypointNode(center, 0, 0,
                                                                  BotMovement::DefaultWaypoint, 0);
                                    continue;
                                }

                                center[2] += 18;
                                if (!ShouldRejectWaypointBoxPlacement(center, entity, low, high)) {
                                    if (counts[i] > 0)
                                        AddNavigationWaypointNode(center, triggers[i], 0,
                                                                  BotMovement::DefaultWaypoint, 0);
                                    else
                                        AddNavigationWaypointNode(center, 0, 0,
                                                                  BotMovement::DefaultWaypoint, 0);
                                    continue;
                                }
                            fallback:

                                for (j = 0; j < 25; ++j) {
                                    if (group[j] != i || floor[j].startSolid ||
                                        fabs(floor[j].endPosition[2] - highest) >= limit)
                                        continue;
                                    bool reject = ShouldRejectWaypointBoxPlacement(floor[j].endPosition,
                                                                                   entity, low, high);
                                    CopyPoint(center, floor[j].endPosition);
                                    center[2] += 1;
                                    if (reject) continue;
                                    if (counts[i] > 0)
                                        AddNavigationWaypointNode(center, triggers[i], 0,
                                                                  BotMovement::DefaultWaypoint, 0);
                                    else
                                        AddNavigationWaypointNode(center, 0, 0,
                                                                  BotMovement::DefaultWaypoint, 0);
                                }
                            }
                        }
                    }
                    z = highest;
                }
            }
        } while (z > entity->mins[2]);
        return 0;
    }
    SHINE_UNGUARD
}
