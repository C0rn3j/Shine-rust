#include "server_waypoints.h"
#include "factories/entity.h"
#include "console_variables.h"

extern "C" {
extern CEntity** g_ppServer_entities;
extern unsigned g_aFastSqrtMantissaTable[];
double __cdecl fabs(double);
double __cdecl sqrt(double);
extern CWaypointNode *g_pPrimaryWaypointCandidates, *g_pSecondaryWaypointCandidates;
extern CWaypointNode* g_apWaypointHeightBuckets[];
extern char g_bFoundGenerationMatch;
extern float g_flWaypointMaxCandidateZ, g_flWaypointBucketScale, g_flWaypointBucketBase;
extern NetworkCvar g_cvar_sv_gravity, g_cvar_pl_AirAccelerate, g_cvar_pl_maxairspeed;
extern CWaypointNode* g_pFallbackWaypointCandidate;
extern float g_flWaypointBucketHeight, g_flWaypointBucketMaxZ;
void* __cdecl memset(void*, int, unsigned);
}

void InsertSortedWaypointSearchCandidate(CWaypointNode*, int, int, float*, float);

#define CopyPoint(dest, src)                                                                                 \
    do {                                                                                                     \
        dest[0] = src[0];                                                                                    \
        dest[1] = src[1];                                                                                    \
        dest[2] = src[2];                                                                                    \
    } while (0)

static inline unsigned WaypointRootBits(unsigned bits) {
    return g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
}

union NavigationLength {
    float value;
    unsigned bits;
};

static inline bool WithinXY(const float* a, const float* b, float limit) {
    float x = a[0] - b[0];
    if (fabs(x) > limit)
        return false;
    float y = a[1] - b[1];
    if (fabs(y) > limit)
        return false;
    return x * x + y * y <= limit * limit;
}

static inline CWaypointNode* WaypointCell(CReferenceMap* map, float x, float y) {
    int col = (int)x;
    if (col >= map->gridWidth)
        col = map->gridWidth - 1;
    if (col < 0)
        col = 0;
    int row = (int)y;
    if (row >= map->gridHeight)
        row = map->gridHeight - 1;
    if (row < 0)
        row = 0;
    return map->gridHeads[row * map->gridWidth + col];
}

static inline float InverseLength(float square) {
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    return scale * (1.5f - half * scale * scale);
}

static inline void NormalizeHorizontal(float* dir, float x, float y) {
    dir[0] = x;
    dir[1] = y;
    if (!x && !y)
        return;
    float scale = InverseLength(x * x + y * y);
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
        point[2] = z;
    } else
        CopyPoint(point, end);
}

static inline void JoinWaypointBuckets(CWaypointNode** buckets) {
    CWaypointNode* tail = 0;
    for (int i = 255; i >= 0; --i) {
        CWaypointNode* n = buckets[i];
        if (!n)
            continue;
        if (!g_pFallbackWaypointCandidate)
            g_pFallbackWaypointCandidate = n;
        if (tail)
            tail->candidateNext = n;
        tail = buckets[i];
        while (tail->candidateNext)
            tail = tail->candidateNext;
    }
}

static inline bool InsideHorizontalSpeed(float* speed, float limit) {
    return speed[0] <= limit && speed[0] >= -limit && speed[1] <= limit && speed[1] >= -limit &&
           speed[2] <= limit && speed[2] >= -limit &&
           speed[0] * speed[0] + speed[1] * speed[1] + speed[2] * speed[2] <= limit * limit;
}

CWaypointNode* CReferenceMap::FindBestWaypointAlongDirection(float* origin, float* velocity, CEntity* world,
                                                             int primary, int secondary) {
    if (!world)
        return 0;
    g_pPrimaryWaypointCandidates = 0;
    g_pSecondaryWaypointCandidates = 0;
    g_pFallbackWaypointCandidate = 0;
    g_bFoundGenerationMatch = 0;
    float gravity = g_cvar_sv_gravity.numericValue;
    float up, down;
    if (velocity[2] > 0) {
        g_flWaypointMaxCandidateZ = velocity[2] * velocity[2] / (gravity * 2) + origin[2] + 16;
        up = sqrt(2 * (g_flWaypointMaxCandidateZ - origin[2]) / gravity);
    } else {
        g_flWaypointMaxCandidateZ = origin[2] + 16;
        up = 0;
    }
    if (g_flWaypointMaxCandidateZ > g_ppServer_entities[0]->mins[2])
        down = sqrt(2 * (g_flWaypointMaxCandidateZ - g_ppServer_entities[0]->mins[2]) / gravity);
    else
        down = 0;
    float flight = up + down;
    float vx = velocity[0], vy = velocity[1];
    NavigationLength sq;
    sq.value = vx * vx + vy * vy;
    float speed;
    if (!sq.bits)
        speed = 0;
    else {
        sq.bits = WaypointRootBits(sq.bits);
        speed = sq.value;
    }
    float airSpeed = g_cvar_pl_maxairspeed.numericValue;
    float horizontal = speed;
    if (horizontal < airSpeed)
        horizontal = g_cvar_pl_maxairspeed.numericValue;
    float range = horizontal * flight;
    g_flWaypointBucketMaxZ = g_flWaypointMaxCandidateZ;
    g_flWaypointBucketBase = g_ppServer_entities[0]->mins[2];
    g_flWaypointBucketHeight = (g_flWaypointBucketMaxZ - g_flWaypointBucketBase) / 256;
    if (g_flWaypointBucketHeight < 1)
        g_flWaypointBucketHeight = 1;
    g_flWaypointBucketScale = 1.0f / g_flWaypointBucketHeight;
    memset(g_apWaypointHeightBuckets, 0, 256 * sizeof(CWaypointNode*));
    gravity *= 0.1;
    Vector3 lo, hi;
    WorldPosToWaypointGridCoords(origin, lo);
    lo[0] -= 1;
    lo[1] -= 1;
    if (lo[0] < 0)
        lo[0] = 0;
    if (lo[1] < 0)
        lo[1] = 0;
    WorldPosToWaypointGridCoords(origin, hi);
    hi[0] += 1;
    hi[1] += 1;
    if (hi[0] >= gridWidth)
        hi[0] = gridWidth - 1;
    if (hi[1] >= gridHeight)
        hi[1] = gridHeight - 1;
    CWaypointNode* n;
    for (int i = (int)lo[0]; i <= hi[0]; ++i)
        for (int j = (int)lo[1]; j <= hi[1]; ++j)
            for (n = WaypointCell(this, i, j); n; n = n->gridNext)
                InsertSortedWaypointSearchCandidate(n, primary, secondary, origin, range);
    for (n = movingNodes; n; n = n->gridNext)
        InsertSortedWaypointSearchCandidate(n, primary, secondary, origin, range);
    JoinWaypointBuckets(g_apWaypointHeightBuckets);
    // The trajectory starts 18 units above the supplied origin and mutates it in place.
    float time = 0;
    origin[2] += 18;
    Vector3 end, pos, projection, vel, air, axis;
    CopyPoint(end, origin);
    CopyPoint(vel, velocity);
    CopyPoint(projection, origin);
    char falling = 0;
    if (velocity[2] < 0)
        falling = true;
    vel[2] += gravity;
    CopyPoint(air, vel);
    air[2] = 0;
    CWaypointNode* best = 0;
    float maximum = g_cvar_pl_maxairspeed.numericValue * 0.9;
    float acceleration = g_cvar_pl_AirAccelerate.numericValue * 120 * 0.1;
    Vector3 airVel;
    CopyPoint(airVel, vel);
    float vertical = airVel[2];
    NormalizeHorizontal(axis, air[0], air[1]);
    float axisX = axis[0], axisY = axis[1];
    CopyPoint(pos, end);
    // The loop tests the previous position. Both horizontal steps retain the original velocity.
    while (pos[2] > world->mins[2]) {
        time += 0.1;
        if (InsideHorizontalSpeed(air, maximum)) {
            float next = InsideHorizontalSpeed(air, maximum - acceleration)
                             ? sqrt(air[0] * air[0] + air[1] * air[1] + air[2] * air[2]) + acceleration
                             : maximum + 0.001;
            air[0] = next * axisX;
            air[1] = next * axisY;
        }
        float step = vertical - gravity * 0.5;
        vertical -= gravity;
        projection[0] += airVel[0] * 0.1f;
        projection[1] += airVel[1] * 0.1f;
        projection[2] += step * 0.1f;
        step = vel[2] - gravity * 0.5;
        vel[2] -= gravity;
        if (step < 0 && !falling)
            falling = true;
        CopyPoint(pos, end);
        end[0] += vel[0] * 0.1f;
        end[1] += vel[1] * 0.1f;
        end[2] += step * 0.1f;
        if (vel[2] <= 0) {
            float x = projection[0] - origin[0], y = projection[1] - origin[1], z = projection[2] - origin[2];
            float distance = sqrt(x * x + y * y + z * z);
            float gain = (time - 0.05) * g_cvar_pl_AirAccelerate.numericValue * 120;
            float padding = gain * time * 0.5;
            if (padding < 0)
                padding = 0;
            for (n = g_pPrimaryWaypointCandidates; n; n = n->candidateNext) {
                if (pos[2] <= n->origin[2] || end[2] >= n->origin[2])
                    continue;
                Vector3 hit;
                CrossHeight(hit, pos, end, n->origin[2]);
                float r = n->radius * 0.7 + 32;
                if (WithinXY(origin, n->origin, distance + r) && WithinXY(hit, n->origin, padding + r))
                    return n;
            }
            for (n = g_pSecondaryWaypointCandidates; n; n = n->candidateNext) {
                if (pos[2] <= n->origin[2] || end[2] >= n->origin[2])
                    continue;
                Vector3 hit;
                CrossHeight(hit, pos, end, n->origin[2]);
                if (WithinXY(origin, n->origin, (distance + 32) + n->radius * 0.7) &&
                    WithinXY(hit, n->origin, (padding + 32) + n->radius * 0.7))
                    return n;
            }
            if (g_pFallbackWaypointCandidate && !best) {
                float limit = 1000000;
                CWaypointNode *prev = 0, *nearest = 0;
                for (n = g_pFallbackWaypointCandidate; n; n = n->candidateNext) {
                    // Keep the selection live across the height checks and list removals.
                    CWaypointNode* pick = nearest;
                    if (pos[2] < n->origin[2]) {
                        if (n == g_pFallbackWaypointCandidate)
                            g_pFallbackWaypointCandidate = n->candidateNext;
                        if (prev)
                            prev->candidateNext = n->candidateNext;
                        continue;
                    }
                    if (end[2] >= n->origin[2])
                        break;
                    Vector3 hit;
                    CrossHeight(hit, pos, end, n->origin[2]);
                    if (WithinXY(origin, n->origin, (distance + 32) + n->radius * 0.9) &&
                        WithinXY(hit, n->origin, (padding + 32) + n->radius * 0.9)) {
                        float dx = end[0] - n->origin[0], dy = end[1] - n->origin[1],
                              dz = end[2] - n->origin[2];
                        float d = dx * dx + dy * dy + dz * dz;
                        if (limit > d) {
                            pick = n;
                            limit = d;
                        }
                        nearest = pick;
                    }
                    prev = n;
                }
                if (nearest) {
                    if (!g_bFoundGenerationMatch)
                        return nearest;
                    best = nearest;
                }
            }
        }
    }
    return best;
}
