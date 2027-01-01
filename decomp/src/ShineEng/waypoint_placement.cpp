#include "server_waypoints.h"
#include "server_trace.h"
#include "factories/entity.h"
#include "guard.h"
#include "console_variables.h"
#include "waypoint_types.h"

extern "C" const Vector3 g_waypointNeighborOffsets[9];
extern "C" const Vector3 g_waypointGridOffsets[25];
extern "C" double __cdecl sqrt(double);

#define CopyPoint(dest, src) \
    {                        \
        dest[0] = src[0];    \
        dest[1] = src[1];    \
        dest[2] = src[2];    \
    }

extern "C" {
extern NetworkCvar g_cvar_ai_trace_stats;
extern unsigned g_aFastSqrtMantissaTable[];
double __cdecl fabs(double);
}
void RecordStringAndValueOccurrence(char*, int);

static inline void RecordWaypointTrace(int line) {
    if (g_cvar_ai_trace_stats.integerValue)
        RecordStringAndValueOccurrence(
            "F:\\prejects\\shine2\\ShineDll\\Engine\\Server\\Game\\GameObjects\\Support_"
            "classes\\ReferenceMap.cpp",
            line);
}

union NavigationLength {
    float value;
    unsigned bits;
    float Root() {
        if (!bits) return 0;
        bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
               ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
        return value;
    }
};

static inline float NormalizeWaypointDirection(float* dir) {
    NavigationLength square;
    square.value = dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2];
    float length = square.Root();
    if (!length) return 0;
    float scale = 1.0f / length;
    dir[0] *= scale;
    dir[1] *= scale;
    dir[2] *= scale;
    return length;
}

float SampleWorldWaypointFloorHeight(CEntity* entity, float* pos, ServerTraceResult* out, float minimum) {
    SHINE_GUARD("FindBottom") {
        Vector3 start, end, top, offset, shifted, delta;
        int mask = 0x2010103;
        Vector3 low = {-16, -16, -30}, high = {16, 16, 30}, wideLow = {-17, -17, -30},
                wideHigh = {17, 17, 30};
        CopyPoint(end, pos);
        CopyPoint(start, pos);
        end[2] = entity->mins[2] - 10;
        ServerTraceResult result;
        if (!(g_sServerCollisionWorld.ServerWorldPointContents(pos) & 1)) {
            CopyPoint(top, start);
            top[2] += 30;
            result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, 0, 0, top, 0, mask, 0);
            if (result.startSolid == 0) {
                start[2] = result.endPosition[2] - 31;
                if (result.fraction != 1 && result.plane.normal[2] != -1) start[2] -= 10;
            }
            *out = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, low, high, end, 0, mask, 0);
        } else
            out->startSolid = 1;
        if (out->startSolid) {
            do {
                start[2] -= 30;
                for (int i = 0; i < 9; ++i) {
                    offset[0] = start[0] + g_waypointNeighborOffsets[i][0] * 14;
                    offset[1] = start[1] + g_waypointNeighborOffsets[i][1] * 14;
                    offset[2] = start[2];
                    if (g_sServerCollisionWorld.ServerWorldPointContents(offset) & 1) continue;
                    CopyPoint(top, offset);
                    top[2] += 30;
                    result =
                        g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(offset, 0, 0, top, 0, mask, 0);
                    if (result.startSolid == 0) {
                        offset[2] = result.endPosition[2] - 31;
                        if (result.fraction != 1 && result.plane.normal[2] != -1) offset[2] -= 10;
                    }
                    *out = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(offset, wideLow, wideHigh,
                                                                                 offset, 0, mask, 0);
                    if (out->startSolid || out->allSolid) continue;
                    delta[0] = offset[0] - start[0];
                    delta[1] = offset[1] - start[1];
                    delta[2] = offset[2] - start[2];
                    float bottom0 = end[0], bottom1 = end[1], bottom2 = end[2];
                    shifted[0] = bottom0 + delta[0];
                    shifted[1] = bottom1 + delta[1];
                    shifted[2] = bottom2 + delta[2];
                    *out = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(offset, low, high, shifted,
                                                                                 0, mask, 0);
                    break;
                }
            } while (out->startSolid && start[2] > minimum);
        }
        if (out->startSolid) {
            CopyPoint(out->endPosition, pos);
            goto done;
        }
        if (g_sServerCollisionWorld.ServerWorldPointContents(out->endPosition) & 1) {
            CopyPoint(out->endPosition, pos);
            out->startSolid = 1;
        } else if (out->fraction < 1) {
            if (out->plane.normal[2] < 0.6) {
                CopyPoint(out->endPosition, pos);
                out->startSolid = 1;
            } else if (out->surface->flags & 4) {
                CopyPoint(out->endPosition, pos);
                out->startSolid = 1;
            }
        }
    done:
        return out->endPosition[2];
    }
    SHINE_UNGUARD
}

bool TraceNavigationStepBetweenPoints(float* start, float* end, int mode, char startLadder, char endLadder) {
    SHINE_GUARD("StepTrace") {
        int mask = 0x2010103;
        Vector3 low = {-16, -16, -30}, high = {16, 16, 30}, dir, from, to;
        dir[0] = end[0] - start[0];
        dir[1] = end[1] - start[1];
        dir[2] = end[2] - start[2];
        float distance = NormalizeWaypointDirection(dir);
        ServerTraceResult result;
        Vector3 first, second;
        CopyPoint(first, start);
        if (!startLadder) {
            first[2] -= 32;
            RecordWaypointTrace(298);
            result =
                g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, low, high, first, 0, mask, 0);
            if (result.startSolid) {
                CopyPoint(from, start);
                first[2] += 50;
                RecordWaypointTrace(303);
                result =
                    g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(first, low, high, from, 0, mask, 0);
                if (result.startSolid) return false;
            }
            CopyPoint(first, result.endPosition);
        } else
            first[2] += 16;
        CopyPoint(second, end);
        if (!endLadder) {
            second[2] -= 32;
            RecordWaypointTrace(316);
            result =
                g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(end, low, high, second, 0, mask, 0);
            if (result.startSolid) {
                CopyPoint(to, end);
                second[2] += 50;
                RecordWaypointTrace(321);
                result =
                    g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(second, low, high, to, 0, mask, 0);
                if (result.startSolid) return false;
            }
            CopyPoint(second, result.endPosition);
        } else
            second[2] += 16;
        CopyPoint(from, first);
        CopyPoint(to, from);
        to[2] += 36;
        RecordWaypointTrace(334);
        result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(from, low, high, to, 0, mask, 0);
        float rise = result.endPosition[2];
        if (rise > from[2] + 1) rise -= 1;
        rise -= from[2];
        if (rise > 18) rise = 18;
        float lift = 18;
        from[2] += rise;
        CopyPoint(to, second);
        to[2] += rise;
        RecordWaypointTrace(346);
        result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(from, low, high, to, 0, mask, 0);
        if (result.startSolid) {
            lift = 0.5f;
            from[2] -= rise;
            to[2] -= rise;
            RecordWaypointTrace(352);
            result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(from, low, high, to, 0, mask, 0);
            if (result.startSolid) return false;
        }
        if (result.fraction != 1 && lift > 0) {
            lift = 0.5f;
            from[2] -= rise;
            to[2] -= rise;
            RecordWaypointTrace(362);
            result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(from, low, high, to, 0, mask, 0);
            if (result.fraction != 1) return false;
        }
        RecordWaypointTrace(368);
        result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(to, low, high, from, 0, mask, 0);
        if (result.fraction != 1) return false;
        int count = (int)(distance / 32 + 1);
        float last = first[2];
        bool failed = false;
        for (int i = 1; i <= count; ++i) {
            float step = i * distance / count;
            Vector3 a, b;
            a[0] = dir[0] * step;
            a[1] = dir[1] * step;
            a[2] = dir[2] * step;
            a[0] += first[0];
            a[1] += first[1];
            a[2] += first[2];
            CopyPoint(b, a);
            a[2] += lift;
            b[2] -= 256;
            RecordWaypointTrace(388);
            result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(a, low, high, b, 0, mask, 0);
            if (result.startSolid) {
                a[2] -= lift;
                RecordWaypointTrace(392);
                result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(a, low, high, b, 0, mask, 0);
                if (result.startSolid) {
                    failed = true;
                    break;
                }
            }
            float drop = first[2] - result.endPosition[2];
            if (drop > step + 18) {
                if (startLadder && i == 1 && drop > 64) {
                    failed = true;
                    break;
                }
                if (!endLadder || i != count) {
                    failed = true;
                    break;
                }
            }
            float height = result.endPosition[2];
            if (fabs(last - height) > 18) {
                if (startLadder && i == 1) {
                    if (fabs(last - height) > 64) {
                        failed = true;
                        break;
                    }
                } else if (endLadder && i == count) {
                    if (fabs(last - height) > 64) {
                        failed = true;
                        break;
                    }
                } else {
                    float half = (i - 0.5) * distance / count;
                    Vector3 c, d;
                    c[0] = dir[0] * half;
                    c[1] = dir[1] * half;
                    c[2] = dir[2] * half;
                    c[0] += first[0];
                    c[1] += first[1];
                    c[2] += first[2];
                    CopyPoint(d, c);
                    c[2] += 18;
                    d[2] -= 256;
                    RecordWaypointTrace(429);
                    result =
                        g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(c, low, high, d, 0, mask, 0);
                    if (result.startSolid) {
                        c[2] -= 18;
                        RecordWaypointTrace(433);
                        result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(c, low, high, d, 0,
                                                                                       mask, 0);
                        if (result.startSolid) {
                            failed = true;
                            break;
                        }
                    }
                    if (fabs(last - result.endPosition[2]) > 18 ||
                        fabs(height - result.endPosition[2]) > 18) {
                        failed = true;
                        break;
                    }
                }
            }
            last = height;
        }
        if (failed) return false;
        return true;
    }
    SHINE_UNGUARD
}

float SampleObjectWaypointFloorHeight(CEntity* entity, float* pos, ServerTraceResult* out, float minimum) {
    Vector3 start, end, top, offset, shifted, delta;
    int mask = 0x2010103;
    Vector3 low = {-16, -16, -30}, high = {16, 16, 30}, wideLow = {-17, -17, -30}, wideHigh = {17, 17, 30};
    CopyPoint(end, pos);
    CopyPoint(start, pos);
    end[2] = entity->origin[2] + entity->mins[2];
    ServerTraceResult result;
    if (!(g_sServerCollisionWorld.ServerTracePointObjectsReturnHit(pos) & 1)) {
        CopyPoint(top, start);
        top[2] += 30;
        result = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(start, 0, 0, top, 0, mask, 0);
        if (result.startSolid == 0) {
            start[2] = result.endPosition[2] - 31;
            if (result.fraction != 1 && result.plane.normal[2] != -1) start[2] -= 10;
        }
        *out = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(start, low, high, end, 0, mask, 0);
    } else
        out->startSolid = 1;
    if (out->startSolid) {
        do {
            start[2] -= 30;
            for (int i = 0; i < 9; ++i) {
                offset[0] = start[0] + g_waypointNeighborOffsets[i][0] * 14;
                offset[1] = start[1] + g_waypointNeighborOffsets[i][1] * 14;
                offset[2] = start[2];
                if (g_sServerCollisionWorld.ServerTracePointObjectsReturnHit(offset) & 1) continue;
                CopyPoint(top, offset);
                top[2] += 30;
                result =
                    g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(offset, 0, 0, top, 0, mask, 0);
                if (result.startSolid == 0) {
                    offset[2] = result.endPosition[2] - 31;
                    if (result.fraction != 1 && result.plane.normal[2] != -1) offset[2] -= 10;
                }
                *out = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(offset, wideLow, wideHigh,
                                                                                offset, 0, mask, 0);
                if (out->startSolid || out->allSolid) continue;
                delta[0] = offset[0] - start[0];
                delta[1] = offset[1] - start[1];
                delta[2] = offset[2] - start[2];
                float bottom0 = end[0], bottom1 = end[1], bottom2 = end[2];
                shifted[0] = bottom0 + delta[0];
                shifted[1] = bottom1 + delta[1];
                shifted[2] = bottom2 + delta[2];
                *out = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(offset, low, high, shifted, 0,
                                                                                mask, 0);
                break;
            }
        } while (out->startSolid && start[2] > minimum);
    }
    if (out->startSolid) {
        CopyPoint(out->endPosition, pos);
        goto done;
    }
    if (entity->origin[2] + entity->mins[2] > out->endPosition[2]) {
        CopyPoint(out->endPosition, pos);
        out->startSolid = 1;
    } else if (g_sServerCollisionWorld.ServerTracePointObjectsReturnHit(out->endPosition) & 1) {
        CopyPoint(out->endPosition, pos);
        out->startSolid = 1;
    }
done:
    return out->endPosition[2];
}

int CReferenceMap::EvaluateAndPlaceObjectWaypoint(CEntity* entity, float x, float y, float stepX,
                                                  float stepY) {
    Vector3 low = {-16, -16, -30}, high = {16, 16, 30}, a, b;
    unsigned contents[25];
    Vector3 samples[25];
    ServerTraceResult floor[25], result;
    CEntity* triggers[25][4];
    int i, j, k, counts[25], group[25];

    if (!entity) return -1;
    float z = entity->maxs[2] + entity->origin[2] + 64;
    for (i = 0; i < 25; ++i) {
        samples[i][0] = x + stepX * g_waypointGridOffsets[i][0];
        samples[i][1] = y + stepY * g_waypointGridOffsets[i][1];
        samples[i][2] = z;
        floor[i].startSolid = 1;
    }
    do {
        unsigned open;
        do {
            open = 0;
            z -= 31;
            for (i = 0; i < 25; ++i) {
                samples[i][2] = z;
                if (floor[i].startSolid || z - low[2] <= floor[i].endPosition[2]) {
                    floor[i].startSolid = 1;
                    contents[i] = g_sServerCollisionWorld.ServerTracePointObjectsReturnHit(samples[i]);
                    open |= ~contents[i];
                }
            }

            open = ~(open & 1);
        } while (z > (entity->mins[2] + entity->origin[2]) && (open & 1));
        float minZ = entity->mins[2];
        if (z <= minZ + entity->origin[2]) break;
        if (!(open & 1)) {
            float highest = minZ + entity->origin[2];
            bool found = false;
            float span = stepX > stepY ? stepX : stepY;
            for (i = 0; i < 25; ++i) {
                if (!floor[i].startSolid) samples[i][2] = floor[i].endPosition[2] + low[2] - 16;
                float current =
                    SampleObjectWaypointFloorHeight(entity, samples[i], floor + i, highest - span - 36);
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
                float groupMinZ = entity->mins[2];
                if (highest > (groupMinZ + entity->origin[2])) {
                    for (i = 0; i < 25; ++i) {
                        counts[i] = 0;
                        for (j = 0; j < 4; ++j)
                            triggers[i][j] = 0;
                        if (floor[i].startSolid) continue;
                        if (fabs(floor[i].endPosition[2] - highest) >= limit) {
                            continue;
                        }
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
                            if (!ent) break;
                            triggers[i][counts[i]++] = ent;
                        }
                    }
                    for (i = 0; i < 25; ++i) {
                        if (floor[i].startSolid || fabs(floor[i].endPosition[2] - highest) >= limit) continue;
                        if (group[i] == i) {
                            for (j = i + 1; j < 25; ++j) {
                                if (floor[j].startSolid || j == i ||
                                    floor[j].hitObject != floor[i].hitObject ||
                                    fabs(floor[j].endPosition[2] - highest) >= limit ||
                                    counts[i] != counts[j])
                                    continue;
                                bool mismatch = false;
                                for (k = 0; k < counts[i]; ++k)
                                    if (triggers[i][k] != triggers[j][k]) {
                                        mismatch = true;
                                        break;
                                    }
                                if (mismatch || group[j] != j) continue;
                                CopyPoint(a, floor[i].endPosition);
                                CopyPoint(b, floor[j].endPosition);
                                bool valid = TraceNavigationStepAgainstObjects(a, b);
                                if (!valid) continue;
                                for (k = 0; k < j; ++k) {
                                    if (k == i || k == j || floor[k].startSolid || group[k] != i) continue;
                                    CopyPoint(a, floor[k].endPosition);
                                    valid = TraceNavigationStepAgainstObjects(a, b);
                                    if (!valid) break;
                                }
                                if (valid) group[j] = i;
                            }
                        } else {
                            for (j = 0; j < 25; ++j) {
                                if (floor[j].startSolid || j == i ||
                                    fabs(floor[j].endPosition[2] - highest) >= limit || group[j] != group[i])
                                    continue;
                                CopyPoint(a, floor[i].endPosition);
                                CopyPoint(b, floor[j].endPosition);
                                if (!TraceNavigationStepAgainstObjects(a, b)) {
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
                            count = 1.0f / count;
                            center[0] *= count;
                            center[1] *= count;
                            center[2] *= count;
                            result = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(
                                center, low, high, center, 0, 0x2010103, 0);
                            if (!result.startSolid) {
                                center[2] += 1;
                                Vector3 down;
                                CopyPoint(down, center);
                                down[2] -= 24;
                                result = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(
                                    center, low, high, down, 0, 0x2010103, 0);
                                if (result.fraction != 1) {
                                    if (counts[i] > 0) {
                                        AddNavigationWaypointNode(center, triggers[i],
                                                                  (CEntity*)floor[i].hitObject,
                                                                  BotMovement::DefaultWaypoint, 0);
                                        continue;
                                    } else
                                        AddNavigationWaypointNode(center, 0, (CEntity*)floor[i].hitObject,
                                                                  BotMovement::DefaultWaypoint, 0);
                                    continue;
                                }
                            } else {
                                center[2] += 18;
                                result = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(
                                    center, low, high, center, 0, 0x2010103, 0);
                                if (!result.startSolid) {
                                    if (counts[i] > 0)
                                        AddNavigationWaypointNode(center, triggers[i],
                                                                  (CEntity*)floor[i].hitObject,
                                                                  BotMovement::DefaultWaypoint, 0);
                                    else
                                        AddNavigationWaypointNode(center, 0, (CEntity*)floor[i].hitObject,
                                                                  BotMovement::DefaultWaypoint, 0);
                                    continue;
                                }
                            }

                            for (j = 0; j < 25; ++j) {
                                if (group[j] != i || floor[j].startSolid ||
                                    fabs(floor[j].endPosition[2] - highest) >= limit)
                                    continue;
                                result = g_sServerCollisionWorld.ServerTraceBoxAgainstObjectsOnly(
                                    floor[j].endPosition, low, high, floor[j].endPosition, 0, 0x2010103, 0);
                                CopyPoint(center, floor[j].endPosition);
                                center[2] += 1;
                                if (result.startSolid || !floor[j].hitObject ||
                                    ((CEntity*)floor[j].hitObject)->entityType == 6)
                                    continue;
                                if (counts[i] > 0)
                                    AddNavigationWaypointNode(center, triggers[i],
                                                              (CEntity*)floor[i].hitObject,
                                                              BotMovement::DefaultWaypoint, 0);
                                else
                                    AddNavigationWaypointNode(center, 0, (CEntity*)floor[i].hitObject,
                                                              BotMovement::DefaultWaypoint, 0);
                            }
                        }
                    }
                }
                z = highest;
            }
        }
        float endMinZ = entity->mins[2];
        if (!(z > (endMinZ + entity->origin[2]))) break;
    } while (true);
    return 0;
}

void CReferenceMap::PlaceLadderWaypointColumn(float* pos, float* normal, float* basis, float width,
                                              float height) {
    Vector3 low = {-16, -16, -30}, high = {16, 16, 30}, a, b;
    Vector3 end;
    Vector3 samples[25];
    ServerTraceResult floor[25], result;
    CEntity* triggers[25][4];
    int i, j, k, counts[25], group[25];

    float length = sqrt(normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]);
    if (!length)
        a[0] = a[1] = a[2] = 0;
    else {
        float factor = 1.0 / length;
        a[0] = normal[0] * factor;
        a[1] = normal[1] * factor;
        a[2] = normal[2] * factor;
    }
    for (i = 0; i < 25; ++i) {
        float scale = g_waypointGridOffsets[i][0];
        samples[i][0] = pos[0] + basis[0] * scale;
        samples[i][1] = pos[1] + basis[1] * scale;
        samples[i][2] = pos[2] + basis[2] * scale;
        float& z = samples[i][2];
        z += height * g_waypointGridOffsets[i][1];
        floor[i].startSolid = 1;
    }
    unsigned contents = 0;
    for (i = 0; i < 25; ++i) {
        end[0] = samples[i][0] + normal[0] * 64;
        end[1] = samples[i][1] + normal[1] * 64;
        end[2] = samples[i][2] + normal[2] * 64;
        floor[i] = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(samples[i], low, high, end, 0,
                                                                         0x2010103, 0);
        if (!floor[i].startSolid && floor[i].fraction < 1) {
            if (floor[i].contents & 0x20000000)
                contents |= 0x20000000;
            else
                floor[i].startSolid = 1;
            float normalZ = a[2];
            float sum = normalZ * floor[i].plane.normal[2] + a[1] * floor[i].plane.normal[1];
            if (fabs(sum + a[0] * floor[i].plane.normal[0]) < 0.7) floor[i].startSolid = 1;
        }
    }
    if (!(contents & 0x20000000)) return;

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

    for (i = 0; i < 25; ++i) {
        counts[i] = 0;
        for (j = 0; j < 4; ++j)
            triggers[i][j] = 0;
        if (floor[i].startSolid) continue;

        a[0] = low[0] + floor[i].endPosition[0];
        a[1] = low[1] + floor[i].endPosition[1];
        a[2] = low[2] + floor[i].endPosition[2];
        b[0] = high[0] + floor[i].endPosition[0];
        b[1] = high[1] + floor[i].endPosition[1];
        b[2] = high[2] + floor[i].endPosition[2];
        CEntity* ent = QueryAreaAttachedEntitiesChain(a, b, 0);
        if (!ent) continue;
        counts[i] = 1;
        triggers[i][0] = ent;
        while (counts[i] < 4) {
            ent = ent->chain;
            if (!ent) break;
            triggers[i][counts[i]++] = ent;
        }
    }
    for (i = 0; i < 25; ++i) {
        if (floor[i].startSolid) continue;
        if (group[i] == i) {
            for (j = i + 1; j < 25; ++j) {
                if (floor[j].startSolid || j == i || counts[i] != counts[j]) continue;
                bool mismatch = false;
                for (k = 0; k < counts[i]; ++k)
                    if (triggers[i][k] != triggers[j][k]) {
                        mismatch = true;
                        break;
                    }
                if (mismatch || group[j] != j) continue;
                CopyPoint(a, floor[i].endPosition);
                CopyPoint(b, floor[j].endPosition);
                bool valid = TraceNavigationStepAndSlope(a, b, normal);
                if (!valid) continue;
                for (k = 0; k < j; ++k) {
                    if (k == i || k == j || floor[k].startSolid || group[k] != i) continue;
                    CopyPoint(a, floor[k].endPosition);
                    valid = TraceNavigationStepAndSlope(a, b, normal);
                    if (!valid) break;
                }
                if (valid) group[j] = i;
            }
        } else {
            for (j = 0; j < 25; ++j) {
                if (floor[j].startSolid || j == i || group[j] != group[i]) continue;
                CopyPoint(a, floor[i].endPosition);
                CopyPoint(b, floor[j].endPosition);
                if (!TraceNavigationStepAndSlope(a, b, normal)) {
                    group[i] = i;
                    break;
                }
            }
        }

        // The placement pass reuses i, ending the outer scan after its first usable sample.
        for (i = 0; i < 25; ++i) {
            Vector3 center;
            center[0] = 0;
            center[1] = 0;
            center[2] = 0;
            float count = 0;
            for (j = 0; j < 25; ++j) {
                if (group[j] != i || floor[j].startSolid) continue;
                center[0] += floor[j].endPosition[0];
                center[1] += floor[j].endPosition[1];
                center[2] += floor[j].endPosition[2];
                count += 1;
            }
            if (count <= 0) continue;
            float factor = 1.0f / count;
            center[0] *= factor;
            center[1] *= factor;
            center[2] *= factor;
            result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(center, low, high, center, 0,
                                                                           0x2010103, 0);
            if (!result.startSolid) {
                if (counts[i] > 0)
                    AddNavigationWaypointNode(center, triggers[i], 0, BotMovement::Ladder, normal);
                else
                    AddNavigationWaypointNode(center, 0, 0, BotMovement::Ladder, normal);
                continue;
            }

            for (j = 0; j < 25; ++j) {
                if (group[j] != i || floor[j].startSolid) continue;
                result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
                    floor[j].endPosition, low, high, floor[j].endPosition, 0, 0x2010103, 0);
                CopyPoint(center, floor[j].endPosition);
                if (result.startSolid) continue;
                if (counts[i] > 0)
                    AddNavigationWaypointNode(center, triggers[i], 0, BotMovement::Ladder, normal);
                else
                    AddNavigationWaypointNode(center, 0, 0, BotMovement::Ladder, normal);
            }
        }
    }
}
