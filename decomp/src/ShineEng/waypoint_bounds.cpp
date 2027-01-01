#include "server_waypoints.h"
#include "waypoint_types.h"

extern "C" {
double __cdecl sqrt(double);
extern unsigned g_aFastSqrtMantissaTable[];
}

#define CopyPoint(dest, src) \
    {                        \
        dest[0] = src[0];    \
        dest[1] = src[1];    \
        dest[2] = src[2];    \
    }

union WaypointBoundsLength {
    float value;
    unsigned bits;
    float Root() {
        if (!bits) return 0;
        bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
               ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
        return value;
    }
};

static inline float WaypointBoundsDistance(const float* a, const float* b) {
    WaypointBoundsLength len;
    Vector3 delta;
    delta[0] = a[0] - b[0];
    delta[1] = a[1] - b[1];
    delta[2] = a[2] - b[2];
    len.value = delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2];
    return len.Root();
}

void CWaypointNode::ComputeWaypointEnvironmentBounds() {
    CopyPoint(center, origin);
    radius = 0;
    if (!envPointCount) return;

    // Both passes need a distinct pair in the projected plane. The original
    // leaves the indices at -1 if no pair has positive squared distance.
    float radiusSq;
    if (poiType != BotMovement::Ladder) {
        int first = -1, second = -1;
        int i, j;
        float best = 0;
        Vector3 mid, d;
        for (i = 0; i < envPointCount; ++i) {
            for (j = i + 1; j < envPointCount; ++j) {
                d[0] = envPoints[i][0] - envPoints[j][0];
                d[1] = envPoints[i][1] - envPoints[j][1];
                d[2] = 0;
                float dist = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                if (dist > best) {
                    best = dist;
                    first = i;
                    second = j;
                }
            }
        }

        radius = (float)(sqrt(best) * 0.5);
        radiusSq = radius * radius;
        mid[0] = envPoints[first][0] + envPoints[second][0];
        mid[1] = envPoints[first][1] + envPoints[second][1];
        mid[2] = envPoints[first][2] + envPoints[second][2];
        mid[0] *= 0.5f;
        mid[1] *= 0.5f;
        mid[2] *= 0.5f;

        float deltaX = envPoints[first][0] - envPoints[second][0];
        float deltaY = envPoints[first][1] - envPoints[second][1];
        int farthest = -1;
        best = 0;
        for (i = 0; i < envPointCount; ++i) {
            Vector3 offsetVec;
            offsetVec[0] = envPoints[i][0] - mid[0];
            offsetVec[1] = envPoints[i][1] - mid[1];
            offsetVec[2] = 0;
            float dist =
                offsetVec[0] * offsetVec[0] + offsetVec[1] * offsetVec[1] + offsetVec[2] * offsetVec[2];
            if (dist > radiusSq && dist > best) {
                best = dist;
                farthest = i;
            }
        }

        // The game compares both trial points to the midpoint, using the
        // farthest point only for the size of the adjustment.
        if (best > 0 && farthest != -1) {
            best = sqrt(best);
            float dx = deltaY;
            float dy = -deltaX;
            Vector3 plus, minus;
            plus[0] = mid[0] + dx / radius;
            plus[1] = mid[1] + dy / radius;
            plus[2] = mid[2];
            minus[0] = mid[0] - dx / radius;
            minus[1] = mid[1] - dy / radius;
            minus[2] = mid[2];
            double plusDistance = WaypointBoundsDistance(mid, plus);
            double minusDistance = WaypointBoundsDistance(mid, minus);
            if (plusDistance > minusDistance) {
                dx = -dx;
                dy = -dy;
            }
            float length = sqrt(dx * dx + dy * dy);
            float offset = best - radius;
            mid[0] -= dx / length * offset;
            mid[1] -= dy / length * offset;
        }
        CopyPoint(center, mid);
    } else {
        // A ladder uses its horizontal tangent and Z for distance tests.
        int other = 0, axis = 1;
        if (ladderDir[0] != 0) {
            other = 1;
            axis = 0;
        }
        int first = -1, second = -1;
        int i, j;
        float best = 0;
        Vector3 mid, d;
        for (i = 0; i < envPointCount; ++i) {
            for (j = i + 1; j < envPointCount; ++j) {
                d[0] = envPoints[i][0] - envPoints[j][0];
                d[1] = envPoints[i][1] - envPoints[j][1];
                d[2] = envPoints[i][2] - envPoints[j][2];
                d[axis] = 0;
                float dist = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                if (dist > best) {
                    best = dist;
                    first = i;
                    second = j;
                }
            }
        }

        radius = (float)(sqrt(best) * 0.5);
        // The explicit cast preserves VC6's operand order for the midpoint.
        radiusSq = (float)(radius * radius);
        mid[0] = envPoints[first][0] + envPoints[second][0];
        mid[1] = envPoints[first][1] + envPoints[second][1];
        mid[2] = envPoints[first][2] + envPoints[second][2];
        mid[0] *= 0.5f;
        mid[1] *= 0.5f;
        mid[2] *= 0.5f;

        // The center adjustment below still acts on X and Y.
        float deltaX = envPoints[first][other] - envPoints[second][other];
        float deltaY = envPoints[first][2] - envPoints[second][2];
        int farthest = -1;
        best = 0;
        for (i = 0; i < envPointCount; ++i) {
            Vector3 offsetVec;
            offsetVec[0] = envPoints[i][0] - mid[0];
            offsetVec[1] = envPoints[i][1] - mid[1];
            offsetVec[2] = envPoints[i][2] - mid[2];
            offsetVec[axis] = 0;
            float dist =
                offsetVec[0] * offsetVec[0] + offsetVec[1] * offsetVec[1] + offsetVec[2] * offsetVec[2];
            if (dist > radiusSq && dist > best) {
                best = dist;
                farthest = i;
            }
        }

        if (best > 0 && farthest != -1) {
            best = sqrt(best);
            float dx = deltaY;
            float dy = -deltaX;
            Vector3 plus, minus;
            plus[0] = mid[0] + dx / radius;
            plus[1] = mid[1] + dy / radius;
            plus[2] = mid[2];
            minus[0] = mid[0] - dx / radius;
            minus[1] = mid[1] - dy / radius;
            minus[2] = mid[2];
            double plusDistance = WaypointBoundsDistance(mid, plus);
            double minusDistance = WaypointBoundsDistance(mid, minus);
            if (plusDistance > minusDistance) {
                dx = -dx;
                dy = -dy;
            }
            float length = sqrt(dx * dx + dy * dy);
            float offset = best - radius;
            mid[0] -= dx / length * offset;
            mid[1] -= dy / length * offset;
        }
        CopyPoint(center, mid);
        if (groundObject) {
            center[0] = center[0] + origin[0] - cargoOrigin[0];
            center[1] = center[1] + origin[1] - cargoOrigin[1];
            center[2] = center[2] + origin[2] - cargoOrigin[2];
        }
    }

    float high = -1000000, low = 1000000;
    for (int i = 0; i < envPointCount; ++i) {
        float z;
        if (groundObject)
            z = origin[2] - cargoOrigin[2] + envPoints[i][2];
        else
            z = envPoints[i][2];
        if (z > high) high = z;
        if (z < low) low = z;
    }
    maxZOffset = high - origin[2];
    minZOffset = low - origin[2];
}
