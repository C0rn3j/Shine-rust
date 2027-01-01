// Compile-only July 2000 context for shineeng_ledge_july.py.
// Field names outside the direction loop are provisional. Do not link this
// against the later game: waypoint, path and trajectory layouts changed.
#include "guard.h"

extern "C" double __cdecl sqrt(double);
#pragma intrinsic(sqrt)
typedef float Point[3];

struct CWaypointNode {
    char unknown0[0x28];
    int coverOrDuel;
    char unknown2c[8];
    short distance;
    char unknown36[0x88-0x36];
    float radius;
    char unknown8c[0xac-0x8c];
    Point cargoOrigin;
    char unknownb8[0xfc-0xb8];
    void* groundObject;
    char unknown100[8];
    int searchGeneration;
    unsigned char searchHops, searchDepth;
    CWaypointNode* predecessor;
    char unknown114[0x234-0x114];
    Point envPoints[256];
    unsigned char envFlags[256];
    int envPointCount;
    Point origin;
    int CollectReachableWaypointsBFS(CWaypointNode**, int, int);
};

struct JulyTarget {
    CWaypointNode* node;
    unsigned char subIndex;
    char unknown05[15];
    unsigned char type, flags;
    Point position;
    int unknown24;
};

struct CNavPathState {
    CNavPathState();
    virtual ~CNavPathState();
    int state[10];
    JulyTarget targets[64];
    short cursor, count;
    int unknownA30;
};

struct CIdealObjective {
    char unknown0[0x8c];
    unsigned char buildCounter, inaccessibleCounter;
};

struct JulyOwner {
    char unknown0[0x1a4];
    CWaypointNode* currentWaypoint;
    char unknown1a8[0x330-0x1a8];
    short searchLimit;
};

struct JulySample {
    char unknown0[40];
    short candidateCount;
    CWaypointNode* candidates[10];
};

struct JulyGraph {
    int sampleCount;
    JulySample trajectory[256];
    void ScanNearbyNavigationTargets(float*, float*, void*);
    bool CheckWaypointLineOfSightToPoint(float*);
};

extern JulyGraph graph;
extern int generation, fastTrace;
extern float gravity;
extern void** entities;
struct CIdealWorld {
    char unknown0[0x20];
    int searchExpansions, landingGeneration;
    char unknown28[0xefc-0x28];
    Point directTarget;
    char unknownF08[0x1f98-0xf08];
    JulyOwner* owner;
    void SearchWaypointPathRecursive(CWaypointNode*, CWaypointNode**, int, int, int, CNavPathState*, int);
    void FindReachableWaypointsForTargetList(CWaypointNode*, CWaypointNode**, int, int, int, CNavPathState*, int);
    bool FindBotLedgeDropPath(CIdealObjective*, CWaypointNode**, int, CNavPathState*);
};

static inline void CopyPoint(float* out, const float* p) {
    out[0] = p[0]; out[1] = p[1]; out[2] = p[2];
}

static inline void GetEnvironmentPoint(CWaypointNode* n, int i, float* p) {
    if (n->groundObject) {
        p[0] = n->origin[0] - n->cargoOrigin[0] + n->envPoints[i][0];
        p[1] = n->origin[1] - n->cargoOrigin[1] + n->envPoints[i][1];
        p[2] = n->origin[2] - n->cargoOrigin[2] + n->envPoints[i][2];
    } else {
        p[0] = n->envPoints[i][0];
        p[1] = n->envPoints[i][1];
        p[2] = n->envPoints[i][2];
    }
}

static inline float Normalize3Len(float* v) {
    float length = (float)sqrt(v[2]*v[2] + v[1]*v[1] + v[0]*v[0]);
    if (length == 0) return 0;
    float inv = 1.0f / length;
    v[0] *= inv; v[1] *= inv; v[2] *= inv;
    return length;
}

static inline float Dot3(const float* a, const float* b) {
    return a[0]*b[0] + a[1]*b[1] + a[2]*b[2];
}

#define PROJECT() { float d = Dot3(outward, dir); alignment *= d; }
#define DIRECT() alignment *= Dot3(outward, dir)
#define TRY_DROP(dx, dy, project) \
    Point dir; dir[0] = dx; dir[1] = dy; dir[2] = 0; \
    point[0] += dx * 40; point[1] += dy * 40; \
    toGoal[2] = 0; \
    toGoal[0] = points[0][0] - point[0]; \
    toGoal[1] = points[0][1] - point[1]; \
    Normalize3Len(toGoal); \
    alignment = Dot3(toGoal, dir); \
    if (alignment >= 0.2) { \
        outward[0] = point[0] - ledge->origin[0]; \
        outward[1] = point[1] - ledge->origin[1]; \
        outward[2] = 0; \
        length = Normalize3Len(outward); \
        if (length >= 64) { \
            project; \
            if (alignment >= 0.2) { \
                if (alignment > 0.75) { best = 1; CopyPoint(chosen, point); break; } \
                if (alignment > best) { best = alignment; CopyPoint(chosen, point); } \
            } \
        } \
    }

#define SEARCH(from, list, result) \
    from->searchHops = 0; \
    from->searchGeneration = generation; \
    from->predecessor = 0; \
    from->searchDepth = 0; \
    owner->searchLimit = 64; \
    if (!fastTrace) SearchWaypointPathRecursive(from, list, 1, 0, 0, &result, 0); \
    else FindReachableWaypointsForTargetList(from, list, 1, 0, 0, &result, 0)

bool CIdealWorld::FindBotLedgeDropPath(CIdealObjective* objective, CWaypointNode** targets,
                                       int count, CNavPathState* out) {
    SHINE_GUARD("CIdeal_AI_World::mfBuildTraceWithDownwardsJumping") {
        searchExpansions = 0;
        if (count < 1) return false;
        Point points[32];
        for (int i = 0; i < count; ++i) {
            if (i >= 32 || !targets[i]) break;
            CopyPoint(points[i], targets[i]->origin);
        }
        ++objective->buildCounter;
        ++objective->inaccessibleCounter;
        CopyPoint(directTarget, points[0]);
        if (!owner || !owner->currentWaypoint) return false;
        ++generation;
        CWaypointNode* nearby[256];
        int visible = owner->currentWaypoint->CollectReachableWaypointsBFS(nearby, 256, 10);
        int initialGeneration = generation;
        landingGeneration = generation;
        ++generation;
        CWaypointNode* ledges[24];
        int n = 0;
        for (i = 0; i < visible; ++i) {
            CWaypointNode* node = nearby[i];
            if (!node || !node->coverOrDuel) continue;
            ledges[n++] = node;
            if (n >= 24) break;
        }
        CWaypointNode* ledge = 0;
        float minScore = 100000000;
        for (i = 0; i < n; ++i) {
            float x = targets[0]->origin[0] - ledges[i]->origin[0];
            float y = targets[0]->origin[1] - ledges[i]->origin[1];
            float height = -(targets[0]->origin[2] - ledges[i]->origin[2]);
            float score = (float)sqrt(y*y + x*x) - height * 0.25 - ledges[i]->radius;
            if (score < minScore) { minScore = score; ledge = ledges[i]; }
        }
        if (!ledge) return false;
        CNavPathState approach;
        ++generation;
        approach.count = 0;
        SEARCH(owner->currentWaypoint, &ledge, approach);
        if (!approach.count) return false;
        approach.targets[approach.count - 1].type = 0;
        ledge = approach.targets[approach.count - 1].node;
        float closest = 100000000;
        int index = -1;
        for (i = 0; i < ledge->envPointCount; ++i) {
            Point env;
            GetEnvironmentPoint(ledge, i, env);
            float x = env[0] - ledge->origin[0];
            float y = env[1] - ledge->origin[1];
            float z = env[2] - ledge->origin[2];
            float square = x*x + y*y + z*z;
            if (square < closest) {
                closest = square;
                index = i;
                if (square < 400) break;
            }
        }
        if (index == -1) return false;
        approach.targets[approach.count - 1].subIndex = index;
        Point point, chosen, toGoal, outward;
        float best = -2;
        for (int slot = 0; slot < ledge->envPointCount; ++slot) {
            if ((ledge->envFlags[slot] & 3) != 3) continue;
            GetEnvironmentPoint(ledge, slot, point);
            float alignment, length;
            int side = ledge->envFlags[slot] & 0xc0;
            if (!side) { TRY_DROP(1, 0, PROJECT()); }
            else if (side == 0x40) { TRY_DROP(-1, 0, PROJECT()); }
            else if (side == 0x80) { TRY_DROP(0, 1, DIRECT()); }
            else if (side == 0xc0) { TRY_DROP(0, -1, PROJECT()); }
        }
        if (best > 0) {
            CopyPoint(point, chosen);
            approach.targets[approach.count].flags |= 1;
        }
        if (best < 0) return false;
        approach.targets[approach.count].type = 4;
        approach.targets[approach.count].node = approach.targets[approach.count - 1].node;
        CopyPoint(approach.targets[approach.count].position, point);
        ++approach.count;
        ++generation;
        targets[0]->CollectReachableWaypointsBFS(nearby, 256, 10);
        landingGeneration = generation;
        Point velocity;
        CWaypointNode* prev = approach.targets[approach.count - 2].node;
        velocity[0] = point[0] - prev->origin[0];
        velocity[1] = point[1] - prev->origin[1];
        velocity[2] = 0;
        Normalize3Len(velocity);
        point[0] += velocity[0] * 32;
        point[1] += velocity[1] * 32;
        point[2] += velocity[2] * 32;
        velocity[0] *= 240;
        velocity[1] *= 240;
        velocity[2] = -gravity * 0.01;
        graph.ScanNearbyNavigationTargets(point, velocity, *entities);
        CWaypointNode* landing = 0;
        CWaypointNode* fallback = 0;
        int bestDistance = 1000;
        if (graph.sampleCount <= 0) return false;
        for (i = 0; i < graph.sampleCount; ++i) {
            if (graph.trajectory[i].candidateCount <= 0) continue;
            for (int j = 0; j < graph.trajectory[i].candidateCount; ++j) {
                if (!fallback) {
                    fallback = graph.trajectory[i].candidates[j];
                    if (fallback->searchGeneration == initialGeneration) fallback = 0;
                }
                CWaypointNode* node = graph.trajectory[i].candidates[j];
                if (node->searchGeneration == landingGeneration && node->distance < bestDistance &&
                    graph.CheckWaypointLineOfSightToPoint(node->origin)) {
                    landing = node;
                    bestDistance = node->distance;
                }
            }
        }
        if (!landing) landing = fallback;
        if (!landing) return false;
        CNavPathState finish;
        ++generation;
        SEARCH(landing, targets, finish);
        if (!finish.count) return false;
        out->count = 0;
        if (approach.count + finish.count > 63) return false;
        *out = approach;
        int offset = approach.count;
        out->count += finish.count;
        for (i = 0; i < finish.count; ++i) out->targets[offset + i] = finish.targets[i];
        out->targets[approach.count - 1].type = 4;
        out->targets[approach.count - 1].flags |= 1;
        return true;
    } SHINE_UNGUARD
}
