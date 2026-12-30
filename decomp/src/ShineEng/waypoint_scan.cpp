#include "server_waypoints.h"
#include "server_trace.h"
#include "factories/server_objects.h"
#include "console_variables.h"

extern "C" {
extern CEntity** g_ppServer_entities;
extern NetworkCvar g_cvar_ai_trace_stats;
extern NetworkCvar g_cvar_sv_gravity, g_cvar_pl_AirAccelerate, g_cvar_pl_maxairspeed;
extern unsigned g_aFastSqrtMantissaTable[];
double __cdecl fabs(double);
double __cdecl sqrt(double);
void* __cdecl memset(void*, int, unsigned);
}

#define CopyPoint(dest, src) \
    do {                     \
        dest[0] = src[0];    \
        dest[1] = src[1];    \
        dest[2] = src[2];    \
    } while (0)

void RecordStringAndValueOccurrence(char*, int);

static inline unsigned WaypointRootBits(unsigned bits) {
    return g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
}

static inline float WaypointSqrt(float value) {
    if (!*(unsigned*)&value)
        return 0;
    *(unsigned*)&value = WaypointRootBits(*(unsigned*)&value);
    return value;
}

static inline void RecordWaypointTrace(int line) {
    if (g_cvar_ai_trace_stats.integerValue)
        RecordStringAndValueOccurrence(
            "F:\\prejects\\shine2\\ShineDll\\Engine\\Server\\Game\\GameObjects\\Support_"
            "classes\\ReferenceMap.cpp",
            line);
}

static inline bool WithinXY(const float* a, const float* b, float limit) {
    float x = a[0] - b[0];
    if (fabs(x) > limit)
        return false;
    float y = a[1] - b[1];
    if (fabs(y) > limit)
        return false;
    return x * x + y * y <= limit * limit;
}

union NavigationLength {
    float value;
    unsigned bits;
};

static inline void NormalizeHorizontal(float* dir, float x, float y) {
    NavigationLength length, value;
    length.value = x * x + y * y;
    value.bits = 0x5f3759df - (length.bits >> 1);
    float half = length.value * 0.5f;
    float scale = value.value * (1.5f - half * value.value * value.value);
    if (scale) {
        dir[0] = x * scale;
        dir[1] = y * scale;
    }
}

static inline void CrossHeight(float* point, float* start, float* end, float z) {
    Vector3 delta;
    delta[0] = end[0] - start[0];
    delta[1] = end[1] - start[1];
    delta[2] = end[2] - start[2];
    if (fabs(delta[2]) > 0.0001) {
        float step = (z - start[2]) / delta[2];
        point[0] = start[0] + step * delta[0];
        point[1] = start[1] + step * delta[1];
        point[2] = start[2] + step * delta[2];
    } else
        CopyPoint(point, end);
}

static inline bool InsideHorizontalSpeed(float* speed, float limit) {
    return speed[0] <= limit && speed[0] >= -limit && speed[1] <= limit && speed[1] >= -limit &&
           speed[0] * speed[0] + speed[1] * speed[1] <= limit * limit;
}

// 101036e0
void CReferenceMap::ScanNearbyNavigationTargets(float* origin, float* dir, CEntity* world) {
    if (!world)
        return;
    CWaypointNode* head = 0;
    float gravity = g_cvar_sv_gravity.numericValue;
    float maxZ, up, down;
    if (dir[2] > 0) {
        maxZ = dir[2] * dir[2] / (2 * gravity) + origin[2] + 16;
        up = sqrt(2 * (maxZ - origin[2]) / gravity);
    } else {
        maxZ = origin[2] + 16;
        up = 0;
    }
    if (maxZ > g_ppServer_entities[0]->mins[2])
        down = sqrt(2 * (maxZ - g_ppServer_entities[0]->mins[2]) / gravity);
    else
        down = 0;
    float duration = up + down;
    float dx = dir[0], dy = dir[1];
    float speed = sqrt(dx * dx + dy * dy);
    float minSpeed = g_cvar_pl_maxairspeed.numericValue;
    if (speed < minSpeed)
        speed = g_cvar_pl_maxairspeed.numericValue;
    float range = speed * duration;
    float bottom = g_ppServer_entities[0]->mins[2];
    float height = (maxZ - bottom) / 256;
    if (height < 1)
        height = 1;
    float scale = 1.0f / height;

    // Sort by descending elevation so each descent step can discard higher nodes.
    CWaypointNode* buckets[256];
    memset(buckets, 0, sizeof(buckets));
    for (int i = 0; i < nodeCount; ++i) {
        CWaypointNode* n = nodes[i];
        float z = n->origin[2];
        if (z >= maxZ)
            continue;
        if (!WithinXY(n->origin, origin, range + n->radius))
            continue;
        float elevation = n->origin[2];
        int index = (int)((elevation - bottom) * scale);
        if (index < 0)
            index = 0;
        else if (index > 255)
            index = 255;
        n->candidateNext = 0;
        if (!buckets[index]) {
            buckets[index] = n;
            continue;
        }
        CWaypointNode* prev = 0;
        CWaypointNode* cur;
        for (cur = buckets[index]; cur; cur = cur->candidateNext) {
            if (cur->origin[2] <= elevation)
                break;
            prev = cur;
        }
        if (cur && cur != n)
            n->candidateNext = cur;
        if (prev) {
            if (prev != n)
                prev->candidateNext = n;
        } else
            buckets[index] = n;
    }
    CWaypointNode* tail = 0;
    for (int bin = 255; bin >= 0; --bin) {
        CWaypointNode* n = buckets[bin];
        if (!n)
            continue;
        if (!head)
            head = n;
        if (tail)
            tail->candidateNext = n;
        tail = buckets[bin];
        while (tail->candidateNext)
            tail = tail->candidateNext;
    }

    sampleCount = 0;
    float time = 0;
    Vector3 pos, projection, velocity, accelerated, axis;
    CopyPoint(pos, origin);
    CopyPoint(projection, origin);
    CopyPoint(velocity, dir);
    bool falling = false;
    if (dir[2] < 0) {
        falling = true;
        CopyPoint(descentOrigin, origin);
    }
    Vector3 launch;
    CopyPoint(accelerated, velocity);
    float currentZ = origin[2];
    gravity *= 0.1;
    // The projected and actual steps use different precisions for half the gravity change.
    double halfGravity = gravity * 0.5;
    float projectedHalfGravity = halfGravity;
    CopyPoint(launch, velocity);
    CopyPoint(axis, launch);
    float maximum = g_cvar_pl_maxairspeed.numericValue * 0.98;
    float acceleration = g_cvar_pl_AirAccelerate.numericValue * 125 * 0.1;
    bool vertical = false;
    float radius = 0;
    if (fabs(velocity[0]) > 16 || fabs(velocity[1]) > 16)
        NormalizeHorizontal(axis, velocity[0], velocity[1]);
    else {
        axis[0] = 0;
        axis[1] = 0;
        vertical = true;
    }
    if (currentZ > world->mins[2] - 30) {
        // These increments survive a collision that clears both velocity vectors.
        float stepX = velocity[0] * 0.1f, stepY = velocity[1] * 0.1f;
        do {
            time += 0.1;
            if (InsideHorizontalSpeed(accelerated, maximum)) {
                float next =
                    InsideHorizontalSpeed(accelerated, maximum - acceleration)
                        ? WaypointSqrt(accelerated[0] * accelerated[0] + accelerated[1] * accelerated[1]) +
                              acceleration
                        : maximum + 0.001;
                if (vertical) {
                    accelerated[0] = next;
                    radius += next * 0.1;
                } else {
                    accelerated[0] = axis[0] * next;
                    accelerated[1] = axis[1] * next;
                }
            } else if (vertical) {
                radius += accelerated[0] * 0.1;
            }
            float projectedZ = accelerated[2] - projectedHalfGravity;
            accelerated[2] -= gravity;
            if (!vertical) {
                projection[0] += launch[0] * 0.1f;
                projection[1] += launch[1] * 0.1f;
                projection[2] += projectedZ * 0.1f;
            } else
                projection[2] += projectedZ * 0.1;
            Vector3 stepVelocity;
            stepVelocity[2] = velocity[2] - halfGravity;
            velocity[2] -= gravity;
            if (stepVelocity[2] < 0 && !falling) {
                CopyPoint(descentOrigin, pos);
                falling = true;
                Vector3 low = {-15.1f, -15.1f, -29.1f}, high = {15.1f, 15.1f, 29.1f};
                RecordWaypointTrace(4018);
                ServerTraceResult result;
                result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
                    origin, low, high, descentOrigin, 0, 0x2010103, 0);
                if (result.startSolid || result.fraction != 1) {
                    Vector3 hit;
                    CopyPoint(hit, result.endPosition);
                    bool stop = false;
                    if (result.plane.normal[2] > -1)
                        stop = true;
                    // Volatile keeps the observed Z subtraction. Its purpose is unknown.
                    if (fabs(origin[0] - result.endPosition[0]) <= 64.0 &&
                        fabs(origin[1] - result.endPosition[1]) <= 64.0) {
                        volatile float heightDelta = origin[2] - result.endPosition[2];
                    }
                    RecordWaypointTrace(4033);
                    result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
                        origin, low, high, descentOrigin, 0, 0x2010103, 0);
                    if (result.startSolid || result.fraction != 1) {
                        CopyPoint(descentOrigin, hit);
                        CopyPoint(pos, hit);
                        CopyPoint(projection, hit);
                        if (stop) {
                            accelerated[0] = accelerated[1] = accelerated[2] = 0;
                            velocity[0] = velocity[1] = velocity[2] = 0;
                        }
                    }
                }
            }
            Vector3 previous;
            CopyPoint(previous, pos);
            pos[0] += stepX;
            pos[1] += stepY;
            pos[2] += stepVelocity[2] * 0.1f;
            CopyPoint(trajectory[sampleCount].projectedPosition, projection);
            CopyPoint(trajectory[sampleCount].position, pos);
            CopyPoint(trajectory[sampleCount].velocity, velocity);
            trajectory[sampleCount].candidateCount = 0;
            if (velocity[2] <= 0) {
                float distance;
                if (!vertical) {
                    float x = projection[0] - origin[0], y = projection[1] - origin[1];
                    distance = sqrt(x * x + y * y);
                } else
                    distance = radius;
                float padding = (time - 0.1) * g_cvar_pl_AirAccelerate.numericValue * 120.0;
                padding *= time;
                padding *= 0.5;
                if (padding < 0)
                    padding = 0;
                if (head) {
                    // Reserve slot zero for the closest crossing inside 70% of the node radius.
                    CWaypointNode *n = head, *prev = 0;
                    float best = 1000000;
                    for (; n; n = n->candidateNext) {
                        if (n->origin[2] - 32 > previous[2]) {
                            if (n == head)
                                head = n->candidateNext;
                            if (prev)
                                prev->candidateNext = n->candidateNext;
                            continue;
                        }
                        if (pos[2] > n->origin[2])
                            break;
                        if (WithinXY(origin, n->origin, distance + n->radius)) {
                            Vector3 hit;
                            CrossHeight(hit, previous, pos, n->origin[2]);
                            if (WithinXY(hit, n->origin, padding + n->radius)) {
                                float dx = hit[0] - n->origin[0], dy = hit[1] - n->origin[1],
                                      dz = hit[2] - n->origin[2];
                                float difference = WaypointSqrt(dx * dx + dy * dy + dz * dz);
                                if (difference < best && difference < n->radius * 0.7) {
                                    trajectory[sampleCount].candidateCount = 1;
                                    trajectory[sampleCount].candidates[0] = n;
                                    best = difference;
                                }
                            }
                        }
                        prev = n;
                    }

                    // The wider pass checks slot zero even if the first pass found nothing.
                    prev = 0;
                    n = head;
                    while (n) {
                        if (n->origin[2] - 32 > previous[2]) {
                            if (n == head)
                                head = n->candidateNext;
                            if (prev)
                                prev->candidateNext = n->candidateNext;
                            n = n->candidateNext;
                            continue;
                        }
                        if (pos[2] > n->origin[2])
                            break;
                        if (n == trajectory[sampleCount].candidates[0]) {
                            n = n->candidateNext;
                            continue;
                        }
                        double r = n->radius * 0.9;
                        if (WithinXY(origin, n->origin, distance + 32 + r)) {
                            Vector3 hit;
                            CrossHeight(hit, previous, pos, n->origin[2]);
                            if (WithinXY(hit, n->origin, padding + 32 + r)) {
                                trajectory[sampleCount].candidates[trajectory[sampleCount].candidateCount] =
                                    n;
                                if (++trajectory[sampleCount].candidateCount >= 10)
                                    break;
                            }
                        }
                        prev = n;
                        n = n->candidateNext;
                    }
                }
            }
            ++sampleCount;
            currentZ = pos[2];
        } while (currentZ > world->mins[2] - 30);
    }
}
