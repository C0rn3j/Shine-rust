#include "server_waypoints.h"
#include "factories/server_objects.h"
#include "server_movement.h"
#include "guard.h"
#include "waypoint_types.h"
#include "waypoint_triggers.h"

extern "C" {
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl sscanf(const char*, const char*, ...);
__declspec(dllimport) int __cdecl atoi(const char*);
__declspec(dllimport) double __cdecl atof(const char*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
double __cdecl fabs(double);
double __cdecl sqrt(double);
extern unsigned g_dwWaypointDebugDumpFlags;
extern int g_nClusterFixupDebugLine;
extern unsigned g_aFastSqrtMantissaTable[];
extern float g_flServer_game_time;
}

int IdealCountLeadingScriptWhitespace(char*);
int IdealSkipScriptTokenAndWhitespace(char*);
extern int g_nWaypoint_search_gen;

float CWaypointNode::ComputeWaypointNodeCost() {
    float cost = 0;
    if (hasWater) {
        cost = waterLevel - origin[2];
        if (cost > 32) cost = 5;
        else {
            cost = (cost + 30) / 16 + 1;
            if (cost < 1) cost = 1;
        }
    }
    if (contents & WP_TRIGGER_HURT) cost += 2.5;
    switch (poiType) {
    case BotMovement::DefaultWaypoint:
        cost = cost + radius / 384.0 + 0.5;
        if (contents & WP_TELEPORT) cost *= 0.1;
        else if (contents & WP_JUMP_PAD) cost *= 0.2;
        break;
    case BotMovement::Ladder:
        cost += 4.5;
        break;
    case BotMovement::ItemPickup:
        cost += 0.2;
        break;
    default:
        cost += 1;
    }
    return cost;
}

float CWaypointNode::ComputeWaypointDirectionAlignment(const float* pos) {
    if (!pos) return 0;
    if (poiType != BotMovement::Ladder) return pos[2] - origin[2] - 30;
    Vector3 delta;
    delta[0] = pos[0] - origin[0];
    delta[1] = pos[1] - origin[1];
    delta[2] = pos[2] - origin[2];
    return delta[0] * ladderDir[0] + delta[1] * ladderDir[1] + delta[2] * ladderDir[2];
}

void CWaypointNode::UpdateWaypointSpecialTypeMask() {
    int mask = 0;
    if (triggerCount) {
        for (int i = 0; i < triggerCount; ++i) {
            CEntity* trigger = triggers[i];
            if (!trigger) continue;
            if (trigger->entityType == ENT_JUMP_PAD) mask |= WP_JUMP_PAD;
            else if (trigger->entityType == ENT_TELEPORT) mask |= WP_TELEPORT;
            else if (trigger->entityType == ENT_DOOR_TRIGGER) mask |= WP_DOOR_TRIGGER;
            else if (trigger->className && !_stricmp(trigger->className, "trigger_hurt")) mask |= WP_TRIGGER_HURT;
        }
    }
    contents = mask;
}

void CWaypointNode::FinalizeWaypointClustersAndPoints() {
    PropagateSpecialWaypointFlags();
    PartitionClusterPointsByFlag4();
}

void CWaypointNode::PropagateSpecialWaypointFlags() {
    int i;
    if (poiType != BotMovement::TeleportDestination && !(contents & (WP_JUMP_PAD | WP_TELEPORT))) {
        for (i = 0; i < neighborCount; ++i)
            if (neighbors[i]->poiType == BotMovement::TeleportDestination ||
                (neighbors[i]->contents & (WP_JUMP_PAD | WP_TELEPORT)))
                AddSpecialWaypointBacklink(neighbors[i]);
    } else {
        for (i = 0; i < neighborCount; ++i) neighbors[i]->AddSpecialWaypointBacklink(this);
    }
}

void CWaypointNode::AddSpecialWaypointBacklink(CWaypointNode* node) {
    if (!node || backlinkCount >= 8) return;
    int i;
    for (i = 0; i < neighborCount; ++i)
        if (neighbors[i] == node) return;
    for (i = 0; i < backlinkCount; ++i)
        if (backlinks[i] == node) return;
    backlinks[backlinkCount++] = node;
}

#define CopyPoint(dest, src) \
    { \
        dest[0] = src[0]; \
        dest[1] = src[1]; \
        dest[2] = src[2]; \
    }

static inline bool WithinXY(const float* a, const float* b, float limit) {
    float x = a[0] - b[0];
    if (fabs(x) > limit) return false;
    float y = a[1] - b[1];
    if (fabs(y) > limit) return false;
    return x * x + y * y <= limit * limit;
}

// The stage-one ABI uses an int for the optional sample-index pointer on Win32.
bool CWaypointNode::CheckPointNearWaypointNode(const float* pos, int output) {
    unsigned char* index = (unsigned char*)output;
    Vector3 local, d;
    float x, y, range;
    d[2] = pos[2] - origin[2];
    if (!hasWater && d[2] < -192) goto miss;
    d[0] = pos[0] - origin[0];
    d[1] = pos[1] - origin[1];
    range = radius + 48;
    x = d[0] * d[0];
    range *= range;
    if (x > range) goto miss;
    y = d[1] * d[1];
    if (y > range) goto miss;
    if (x + y > range) goto miss;
    if (hasWater) {
        if (pos[2] < waterLevel) d[2] = 0;
        else d[2] = pos[2] - waterLevel;
    }
    if (fabs(d[2]) < 18 && WithinXY(pos, origin, 36)) return true;

    if (groundObject) {
        local[0] = pos[0] - (origin[0] - cargoOrigin[0]);
        local[1] = pos[1] - (origin[1] - cargoOrigin[1]);
        local[2] = pos[2] - (origin[2] - cargoOrigin[2]);
    } else {
        CopyPoint(local, pos);
    }
    int i;
    if (poiType == BotMovement::Ladder) {
        i = 0;
        if (envPointCount <= 0) goto miss;
        while (true) {
            d[0] = local[0] - envPoints[i][0];
            d[1] = local[1] - envPoints[i][1];
            d[2] = local[2] - envPoints[i][2];
            d[2] *= 0.5;
            if (ladderDir[0] == 0) {
                if (ladderDir[1] == 1) {
                    if (d[1] < -4 || d[1] > 16) goto miss;
                    if (d[1] < 0) d[1] *= 2.2;
                } else {
                    if (d[1] > 4 || d[1] < -16) goto miss;
                    if (d[1] > 0) d[1] *= 2.2;
                }
                d[0] *= 1.1;
                d[1] *= 1.7;
            } else {
                if (ladderDir[0] == 1) {
                    if (d[0] < -4 || d[0] > 16) goto miss;
                    if (d[0] < 0) d[0] *= 2.2;
                } else {
                    if (d[0] > 4 || d[0] < -16) goto miss;
                    if (d[0] > 0) d[0] *= 2.2;
                }
                d[1] *= 1.1;
                d[0] *= 1.7;
            }
            if (d[0] > 32 || d[0] < -32) goto step;
            if (d[1] > 32 || d[1] < -32) goto step;
            if (d[2] > 32 || d[2] < -32) goto step;
            if (d[2] * d[2] + d[0] * d[0] + d[1] * d[1] <= 1024) {
                if (index) *index = i;
                return true;
            }
        step:
            if (++i >= envPointCount) goto miss;
        }
    } else if (hasWater) {
        for (i = 0; i < envPointCount; ++i) {
            if (WithinXY(local, envPoints[i], 32) && local[2] - envPoints[i][2] > -18 &&
                local[2] - envPoints[i][2] < waterLevel + 100) {
                if (index) *index = i;
                return true;
            }
        }
    } else {
        for (i = 0; i < envPointCount; ++i) {
            if (WithinXY(local, envPoints[i], 32) && local[2] - envPoints[i][2] > -18 &&
                local[2] - envPoints[i][2] < 100) {
                if (index) *index = i;
                return true;
            }
        }
    }
miss:
    return false;
}

// This variant checks the supplied sample first and uses a 32-unit fast path.
bool CWaypointNode::CheckPointInWaypointNode(const float* pos, unsigned char* index) {
    Vector3 local, d;
    float x, y, range;
    d[2] = pos[2] - origin[2];
    if (!hasWater && d[2] < -192) goto miss;
    d[0] = pos[0] - origin[0];
    d[1] = pos[1] - origin[1];
    range = radius + 48;
    x = d[0] * d[0];
    range *= range;
    if (x > range) goto miss;
    y = d[1] * d[1];
    if (y > range) goto miss;
    if (x + y > range) goto miss;
    if (hasWater) {
        if (pos[2] < waterLevel) d[2] = 0;
        else d[2] = pos[2] - waterLevel;
    }
    if (fabs(d[2]) < 18 && WithinXY(pos, origin, 32)) return true;
    if (index && *index < envPointCount && poiType != BotMovement::Ladder) {
        if (groundObject) {
            d[0] = origin[0] - cargoOrigin[0] + envPoints[*index][0];
            d[1] = origin[1] - cargoOrigin[1] + envPoints[*index][1];
            d[2] = origin[2] - cargoOrigin[2] + envPoints[*index][2];
        } else {
            CopyPoint(d, envPoints[*index]);
        }
        if (pos[2] - d[2] > -18 && pos[2] - d[2] < 100 && WithinXY(pos, d, 32)) return true;
    }
    if (groundObject) {
        local[0] = pos[0] - (origin[0] - cargoOrigin[0]);
        local[1] = pos[1] - (origin[1] - cargoOrigin[1]);
        local[2] = pos[2] - (origin[2] - cargoOrigin[2]);
    } else {
        CopyPoint(local, pos);
    }
    int i;
    if (poiType == BotMovement::Ladder) {
        i = 0;
        if (envPointCount <= 0) goto miss;
        while (true) {
            d[0] = local[0] - envPoints[i][0];
            d[1] = local[1] - envPoints[i][1];
            d[2] = local[2] - envPoints[i][2];
            d[2] *= 0.5;
            if (ladderDir[0] == 0) {
                if (ladderDir[1] == 1) {
                    if (d[1] < -4 || d[1] > 16) goto miss;
                    if (d[1] < 0) d[1] *= 2.2;
                } else {
                    if (d[1] > 4 || d[1] < -16) goto miss;
                    if (d[1] > 0) d[1] *= 2.2;
                }
                d[0] *= 1.1;
                d[1] *= 1.7;
            } else {
                if (ladderDir[0] == 1) {
                    if (d[0] < -4 || d[0] > 16) goto miss;
                    if (d[0] < 0) d[0] *= 2.2;
                } else {
                    if (d[0] > 4 || d[0] < -16) goto miss;
                    if (d[0] > 0) d[0] *= 2.2;
                }
                d[1] *= 1.1;
                d[0] *= 1.7;
            }
            if (d[0] > 32 || d[0] < -32) goto step;
            if (d[1] > 32 || d[1] < -32) goto step;
            if (d[2] > 32 || d[2] < -32) goto step;
            if (d[2] * d[2] + d[0] * d[0] + d[1] * d[1] <= 1024) {
                if (index) *index = i;
                return true;
            }
        step:
            if (++i >= envPointCount) goto miss;
        }
    } else if (hasWater) {
        for (i = 0; i < envPointCount; ++i) {
            if (WithinXY(local, envPoints[i], 32) && local[2] - envPoints[i][2] > -18 &&
                local[2] - envPoints[i][2] < waterLevel + 100) {
                if (index) *index = i;
                return true;
            }
        }
    } else {
        for (i = 0; i < envPointCount; ++i) {
            if (WithinXY(local, envPoints[i], 32) && local[2] - envPoints[i][2] > -18 &&
                local[2] - envPoints[i][2] < 100) {
                if (index) *index = i;
                return true;
            }
        }
    }
miss:
    return false;
}

static inline bool WithinDistance(const float* a, const float* b, float limit) {
    float x = a[0] - b[0];
    if (fabs(x) > limit) return false;
    float y = a[1] - b[1];
    if (fabs(y) > limit) return false;
    float z = a[2] - b[2];
    if (fabs(z) > limit) return false;
    return x * x + y * y + z * z <= limit * limit;
}

int CWaypointNode::FindMatchingMoverFrame(float* angles, float* pos, bool exact) {
    if (frameCount) {
        for (int i = 0; i < frameCount; ++i) {
            if (exact) {
                if (frames.data[i].angles[0] == angles[0] && frames.data[i].angles[1] == angles[1] &&
                    frames.data[i].angles[2] == angles[2] && frames.data[i].origin[0] == pos[0] &&
                    frames.data[i].origin[1] == pos[1] && frames.data[i].origin[2] == pos[2])
                    return i;
            } else if (fabs(frames.data[i].origin[2] - pos[2]) < 18 &&
                       WithinDistance(frames.data[i].origin, pos, 48) &&
                       fabs(frames.data[i].angles[0] - angles[0]) < 10 &&
                       fabs(frames.data[i].angles[1] - angles[1]) < 10 &&
                       fabs(frames.data[i].angles[2] - angles[2]) < 10) {
                return i;
            }
        }
    }
    return -1;
}

void CWaypointNode::PruneIsolatedLadderEnvironmentPoints(CReferenceMap*) {
    unsigned char keep[256];
    int i, j;
    for (i = 0; i < envPointCount; ++i) keep[i] = 1;
    for (int pass = 0; pass < 4; ++pass) {
        for (i = 0; i < envPointCount; ++i) {
            if (!keep[i]) continue;
            for (j = 0; j < envPointCount; ++j)
                if (i != j && keep[j] && WithinDistance(envPoints[i], envPoints[j], 24)) goto found;
            keep[i] = 0;
        found:;
        }
    }
    j = 0;
    for (i = 0; i < envPointCount; ++i)
        if (keep[i]) {
            CopyPoint(envPoints[j], envPoints[i]);
            ++j;
        }
    envPointCount = j;
}

// Reconstruct the engine approximation from the exponent and the mantissa lookup.
static inline float WaypointSqrt(float value) {
    unsigned bits = *(unsigned*)&value;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return *(float*)&bits;
}

static inline float DistanceSquared(const float* a, const float* b) {
    float x = a[0] - b[0];
    float y = a[1] - b[1];
    float z = a[2] - b[2];
    return x * x + y * y + z * z;
}

bool CWaypointNode::IsWaypointLinkAvailableAtTime(int index, float arrival) {
    if (index < 0) goto unavailable;
    {
        if (index < neighborCount) return true;
        float delta = arrival - g_flServer_game_time;
        if (delta < 0) delta = 0;
        if (index < neighborCount + linkCount) {
            CWaypointMgmLink& link = links.data[index - neighborCount];
            CWaypointNode* target = link.target;
            CSMovedGeomModelObject* mover = (CSMovedGeomModelObject*)target->groundObject;
            if (!mover) return true;
            int frame = link.frameIndex;
            if (target->frameCount <= frame) goto unavailable;
            if (mover->entityType == 0x4d) {
                float travel = WaypointSqrt(DistanceSquared(mover->pos2, mover->pos1)) / mover->acceleration;
                if (delta > travel * 2 + mover->damage) return true;
                if (target->frames.data[frame].state != 1) return true;
                if (mover->moveState == 1) return true;
                if (mover->moveState == 0) travel += mover->damage;
                else if (mover->moveState == 3)
                    travel = WaypointSqrt(DistanceSquared(mover->origin, mover->pos1)) / mover->acceleration;
                else goto unavailable;
                if (travel < delta) return true;
                goto unavailable;
            }
        }
        return true;
    }
unavailable:
    return false;
}

void CWaypointNode::RefineDenseWaypointHeight() {
    Vector3 start, end, mins, maxs;
    waterLevel = averagePoi[2];
    CopyPoint(start, averagePoi);
    start[2] += 2;
    CopyPoint(end, averagePoi);
    end[2] += 10000;
    mins[0] = -16;
    mins[1] = -16;
    mins[2] = -30;
    maxs[0] = 16;
    maxs[1] = 16;
    maxs[2] = 30;
    ServerTraceResult result;
    result = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, mins, maxs, end, 0, 0x2010103, 0);
    if (result.startSolid) return;
    CopyPoint(start, result.endPosition);
    waterLevel = result.endPosition[2] + 30;
    result =
        g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, mins, maxs, averagePoi, 0, 0x201013b, 0);
    if (result.startSolid) return;
    CopyPoint(start, result.endPosition);
    waterLevel = result.endPosition[2] - 30;
    start[2] += 25;
    if (!(g_sServerCollisionWorld.ServerWorldPointContents(start) & 0x38)) *(unsigned char*)&navFlags = 1;
}

float CWaypointNode::ComputeWeightedDistanceToWaypoint(const float* pos, float best) {
    Vector3 delta;
    delta[2] = pos[2] - origin[2];
    if (delta[2] < -192) return best;
    delta[0] = pos[0] - origin[0];
    if (fabs(delta[0]) > best) return best;
    delta[1] = pos[1] - origin[1];
    if (fabs(delta[1]) > best) return best;
    if (hasWater) {
        if (pos[2] < waterLevel) delta[2] = 0;
        else delta[2] = pos[2] - waterLevel;
    }
    if (fabs(delta[2]) > best) return best;
    if (poiType == BotMovement::Ladder) {
        if (ladderDir[0]) {
            delta[0] *= 4;
            if (delta[0] * ladderDir[0] > 0) delta[0] *= 4;
        } else delta[1] *= 4;
        if (delta[1] * ladderDir[1] > 0) delta[1] *= 4;
    } else if (delta[2] < 0) delta[2] *= 1.5;
    return WaypointSqrt(delta[2] * delta[2] + delta[0] * delta[0] + delta[1] * delta[1]);
}

// The original checks capacity after enqueueing each new node and before stamping it.
int CWaypointNode::CollectWaypointsBfs(CWaypointNode** out, int capacity, int maxDepth) {
    if (!out) return -1;
    if (capacity <= 0) return -1;
    CWaypointNode* frontier[2][300];
    out[0] = this;
    frontier[0][0] = this;
    searchGeneration = ++g_nWaypoint_search_gen;
    hops = 0;
    int total = 1, current = 0, next = 1, count = 1, added = 0;
    for (int depth = 0; depth < maxDepth; ++depth) {
        for (int i = 0; i < count; ++i) {
            CWaypointNode* node = frontier[current][i];
            int j, k;
            for (j = 0; j < node->neighborCount; ++j) {
                CWaypointNode* target = node->neighbors[j];
                if (target->searchGeneration == g_nWaypoint_search_gen) continue;
                target->hops = depth + 1;
                out[total] = target;
                frontier[next][added++] = target;
                if (++total >= capacity) return total;
                target->searchGeneration = g_nWaypoint_search_gen;
            }
            if (node->linkCount) {
                for (j = 0; j < node->linkCount; ++j) {
                    CWaypointNode* target = node->links.data[j].target;
                    if (target->searchGeneration == g_nWaypoint_search_gen) continue;
                    CSMovedObject* ground = (CSMovedObject*)target->groundObject;
                    if (ground && ground->entityType == 0x4d && ground->rotationAngle != 0 &&
                        target->frames.data[node->links.data[j].frameIndex].state != 1)
                        continue;
                    target->hops = depth + 1;
                    out[total] = target;
                    frontier[next][added++] = target;
                    if (++total >= capacity) return total;
                    target->searchGeneration = g_nWaypoint_search_gen;
                }
            }
            if (node->frameCount) {
                for (j = 0; j < node->frameCount; ++j) {
                    for (k = 0; k < node->frames.data[j].targetCount; ++k) {
                        CWaypointNode* target = node->frames.data[j].targets[k];
                        if (target->searchGeneration == g_nWaypoint_search_gen) continue;
                        target->hops = depth + 1;
                        out[total] = target;
                        frontier[next][added++] = target;
                        if (++total >= capacity) return total;
                        target->searchGeneration = g_nWaypoint_search_gen;
                    }
                }
            }
        }
        count = added;
        added = 0;
        if (next == 0) {
            next = 1;
            current = 0;
        } else {
            next = 0;
            current = 1;
        }
        if (!count) break;
    }
    return total;
}

void CWaypointNode::PartitionClusterPointsByFlag4() {
    Vector3 floor[256], other[256];
    unsigned char floorFlags[256], otherFlags[256];
    int i, n = 0, m = 0;
    for (i = 0; i < envPointCount; ++i) {

        if (envFlags[i] & 4) {
            CopyPoint(floor[n], envPoints[i]);
            floorFlags[n++] = envFlags[i];
        } else {
            CopyPoint(other[m], envPoints[i]);
            otherFlags[m++] = envFlags[i];
        }
    }
    for (i = 0; i < n; ++i) {
        CopyPoint(envPoints[i], floor[i]);
        envFlags[i] = floorFlags[i];
    }
    for (i = 0; i < m; ++i) {
        CopyPoint(envPoints[n + i], other[i]);
        envFlags[n + i] = otherFlags[i];
    }
}

CWaypointCluster::CWaypointCluster() {
    field04 = 0;
    field08[0] = field08[1] = field08[2] = 0;
    field14 = 0;
    field18 = 0;
    field1c = 0;
    groundObject = 0;
    attachment.kind = 2;
    attachment.link.Reset();
    angles[0] = angles[1] = angles[2] = 0;
    cargoOrigin[0] = cargoOrigin[1] = cargoOrigin[2] = 0;
    cargoAngles[0] = cargoAngles[1] = cargoAngles[2] = 0;
    number = pointCount = neighborCount = 0;
    origin[0] = origin[1] = origin[2] = 0;
}

CWaypointCluster::~CWaypointCluster() {
    attachment.link.Unlink();
}

// Committing a member weights each midpoint by distance and caps the radius at 256.
bool CWaypointCluster::TryAddWaypointClusterMember(CWaypointNode* candidate) {
    if (!candidate) return false;
    for (int k = 0; k < pointCount; ++k)
        if (points[k] == candidate) return true;
    if (pointCount > 0 && candidate->groundObject != points[0]->groundObject) return false;
    if (pointCount >= 16) return false;
    points[pointCount++] = candidate;
    Vector3 center;
    center[0] = 0;
    center[1] = 0;
    center[2] = 0;
    float sum = 0;
    int i, j;
    Vector3 delta;
    for (i = 0; i < pointCount; ++i) {
        for (j = 0; j < pointCount; ++j) {
            if (i == j) continue;
            delta[0] = points[i]->origin[0] - points[j]->origin[0];
            delta[1] = points[i]->origin[1] - points[j]->origin[1];
            delta[2] = points[i]->origin[2] - points[j]->origin[2];
            float weight = (float)sqrt(delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]);
            sum += weight;
            const float* p = points[i]->origin;
            const float* q = points[j]->origin;
            delta[0] = p[0] + q[0];
            delta[1] = p[1] + q[1];
            delta[2] = p[2] + q[2];
            delta[0] *= 0.5f;
            delta[1] *= 0.5f;
            delta[2] *= 0.5f;
            delta[0] *= weight;
            delta[1] *= weight;
            delta[2] *= weight;
            center[0] += delta[0];
            center[1] += delta[1];
            center[2] += delta[2];
        }
    }
    float scale = 1.0f / sum;
    center[0] *= scale;
    center[1] *= scale;
    center[2] *= scale;
    float radius = -1;
    for (i = 0; i < pointCount; ++i) {
        float x = points[i]->origin[0] - center[0];
        float y = points[i]->origin[1] - center[1];
        float z = points[i]->origin[2] - center[2];
        float distance = (float)sqrt(x * x + y * y + z * z);
        if (distance > radius) radius = distance;
    }
    if (radius > 256) {
        --pointCount;
        return false;
    }
    candidate->cluster = this;
    return true;
}

// The greedy pass uses squared distances and restores the original point count.
float CWaypointCluster::EvaluateWaypointClusterRadius(CWaypointNode* candidate) {
    if (pointCount >= 16) return 1000000;
    if (!candidate) return 1000000;
    points[pointCount++] = candidate;
    Vector3 center;
    center[0] = 0;
    center[1] = 0;
    center[2] = 0;
    float sum = 0;
    int i, j;
    Vector3 delta;
    for (i = 0; i < pointCount; ++i) {
        for (j = 0; j < pointCount; ++j) {
            if (i == j) continue;
            delta[0] = points[i]->origin[0] - points[j]->origin[0];
            delta[1] = points[i]->origin[1] - points[j]->origin[1];
            delta[2] = points[i]->origin[2] - points[j]->origin[2];
            float weight = delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2];
            sum += weight;
            delta[0] = points[i]->origin[0] + points[j]->origin[0];
            delta[1] = points[i]->origin[1] + points[j]->origin[1];
            delta[2] = points[i]->origin[2] + points[j]->origin[2];
            delta[0] *= 0.5f;
            delta[1] *= 0.5f;
            delta[2] *= 0.5f;
            delta[0] *= weight;
            delta[1] *= weight;
            delta[2] *= weight;
            center[0] += delta[0];
            center[1] += delta[1];
            center[2] += delta[2];
        }
    }
    float scale = 1.0f / sum;
    center[0] *= scale;
    center[1] *= scale;
    center[2] *= scale;
    float radius = -1;
    for (i = 0; i < pointCount; ++i) {
        float x = points[i]->origin[0] - center[0];
        float y = points[i]->origin[1] - center[1];
        float z = points[i]->origin[2] - center[2];
        float distance = x * x + y * y + z * z;
        if (distance > radius) radius = distance;
    }
    radius = (float)sqrt(radius);
    --pointCount;
    return radius;
}

static inline bool IsClusterMover(int type) {
    return type == 0x4d || type == 0x4e || type == 0x4f || type == 0x50 || type == 0x51 || type == 0x52 ||
           type == 0x53 || type == 0x55;
}

inline void CWaypointCluster::SetCargoOffset() {
    Vector3 delta;
    delta[0] = origin[0] - groundObject->origin[0];
    delta[1] = origin[1] - groundObject->origin[1];
    delta[2] = origin[2] - groundObject->origin[2];
    CopyPoint(cargoOrigin, delta);
    cargoAngles[0] = -angles[0];
    cargoAngles[1] = -angles[1];
    cargoAngles[2] = -angles[2];
}

static inline void AttachCluster(CEntity* mover, WaypointAttachment* child) {
    if (!child) return;
    mover->hasAttachedChildren = 1;
    child->link.InsertAfter(&mover->children);
    child->parent = mover;
}

void CWaypointCluster::ExpandWaypointClusterGreedy() {
    do {
        float best = 1000000;
        CWaypointNode* candidate = 0;
        for (int i = 0; i < pointCount; ++i) {
            for (int j = 0; j < points[i]->neighborCount; ++j) {
                if (points[i]->neighbors[j]->cluster) continue;
                float radius = EvaluateWaypointClusterRadius(points[i]->neighbors[j]);
                if (radius < best) {
                    candidate = points[i]->neighbors[j];
                    best = radius;
                }
            }
        }
        if (best > 256) break;
        points[pointCount] = candidate;
        candidate->cluster = this;
        ++pointCount;
    } while (pointCount < 16);
    if (pointCount > 0 && points[0]->groundObject) {
        CEntity* mover = points[0]->groundObject;
        groundObject = mover;
        if (IsClusterMover(groundObject->entityType)) {
            if (attachment.link.next == &attachment.link) AttachCluster(groundObject, &attachment);
            Vector3 delta;
            delta[0] = origin[0] - mover->origin[0];
            delta[1] = origin[1] - mover->origin[1];
            delta[2] = origin[2] - mover->origin[2];
            CopyPoint(cargoOrigin, delta);
            cargoAngles[0] = -angles[0];
            cargoAngles[1] = -angles[1];
            cargoAngles[2] = -angles[2];
        }
    }
}

#undef CopyPoint

inline void CWaypointCluster::AveragePoints() {
    origin[0] = origin[1] = origin[2] = 0;
    for (int i = 0; i < pointCount; ++i) {
        origin[0] += points[i]->averagePoi[0];
        origin[1] += points[i]->averagePoi[1];
        origin[2] += points[i]->averagePoi[2];
    }
    float scale = 1.0 / pointCount;
    float* pos = origin;
    pos[0] *= scale;
    pos[1] *= scale;
    pos[2] *= scale;
}

void CWaypointCluster::WriteWaypointClusterToFile(_iobuf* file) {
    AveragePoints();
    fprintf(file, "// cluster %i\n", number);
    fprintf(file, "{\n");
    fprintf(file, "\t\"classname\" \"refpointcluster\"\n");
    fprintf(file, "\t\"origin\" \"%.1f %.1f %.1f\"\n", origin[0], origin[1], origin[2]);
    fprintf(file, "\t\"num\" \"%i\"\n", number);
    if (groundObject) {
        if (groundObject->className) fprintf(file, "\t\"groundclass\" \"%s\"\n", groundObject->className);
        fprintf(file, "\t\"groundnum\" \"%i\"\n", groundObject->number);
        if (groundObject->target) fprintf(file, "\t\"groundtargetname\" \"%s\"\n", groundObject->target);
        fprintf(file, "\t\"cargo_origin\" \"%.1f %.1f %.1f\"\n", cargoOrigin[0], cargoOrigin[1],
                cargoOrigin[2]);
        fprintf(file, "\t\"cargo_angles\" \"%.1f %.1f %.1f\"\n", cargoAngles[0], cargoAngles[1],
                cargoAngles[2]);
    }
    fprintf(file, "\t\"nofpoints\" \"%i\"\n", pointCount);
    fprintf(file, "\t\"points\" \"");
    int i;
    for (i = 0; i < pointCount; ++i) fprintf(file, "%i ", points[i]->number);
    fprintf(file, "\"\n");
    if (g_dwWaypointDebugDumpFlags & 4) fprintf(file, "\t\"targetname\" \"cluster%i\"\n", number);
    fprintf(file, "\t\"nofneis\" \"%i\"\n", neighborCount);
    fprintf(file, "\t\"neiclusters\" \"");
    for (i = 0; i < neighborCount; ++i) fprintf(file, "%i ", neighbors[i]->number);
    fprintf(file, "\"\n");
    fprintf(file, "}\n");
    if (g_dwWaypointDebugDumpFlags & 4) {
        for (i = 0; i < pointCount; ++i) {
            fprintf(file, "// debug marker for cluster %i\n", number);
            fprintf(file, "{\n");
            fprintf(file, "\t\"classname\" \"debug_cluster_marker\"\n");
            fprintf(file, "\t\"origin\" \"%.1f %.1f %.1f\"\n", points[i]->origin[0], points[i]->origin[1],
                    points[i]->origin[2]);
            fprintf(file, "\t\"target\" \"cluster%i\"\n", number);
            fprintf(file, "}\n");
        }
    }
}

void CWaypointCluster::ResolveWaypointClusterNeighborRefs(CReferenceMap* map) {
    SHINE_GUARD("CReferenceMapPointCluster::mfSetupLinks") {
        // Until this pass, each pointer slot contains a serialized map index.
        if (neighborCount > 30) neighborCount = 30;
        int i;
        for (i = 0; i < neighborCount; ++i) {
            int index = (int)neighbors[i];
            g_nClusterFixupDebugLine = 305;
            neighbors[i] = map->clusters[index];
            if (!neighbors[i]) g_pEngineHost->PrintFormatted(5, "ERROR!!!  %i\n", i);
        }
        for (i = 0; i < pointCount; ++i) {
            int index = (int)points[i];
            g_nClusterFixupDebugLine = 312;
            points[i] = map->nodes[index];
            if (!points[i]) g_pEngineHost->PrintFormatted(5, "ERROR!!!  %i\n", i);
            else points[i]->cluster = this;
        }
    }
    catch (char* message) {
        throw message;
    }
    catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_nClusterFixupDebugLine);
        throw;
    }
}

void CWaypointCluster::ApplyWaypointClusterKeyValues(CSObjectParser* parser) {
    if (!parser) return;
    for (int i = 0; i < parser->count; ++i)
        if (ParseKeyValue(parser->pairs[i].key, parser->pairs[i].value) == -1)
            g_pEngineHost->PrintFormatted(5, "%s is not a field\n", parser->pairs[i].key);
}

ShineTypedFieldDescriptor g_waypointClusterFields[] = {
    {"classname", 0x6e, 41},   {"num", 0x6e, 18},         {"origin", 0x74, 5},
    {"groundclass", 0x20, 3},  {"groundnum", 0x24, 0},    {"groundtargetname", 0x28, 3},
    {"cargo_origin", 0x30, 5}, {"cargo_angles", 0x3c, 5}, {"points", 0x80, 12},
    {"nofpoints", 0xc0, 18},   {"neiclusters", 0xc4, 12}, {"nofneis", 0xc2, 18},
    {"targetname", 0, 41},     {"light", 0, 41},          {0, 0, 41}};

int CWaypointCluster::ParseKeyValue(char* key, char* value) {
    return ParseWaypointClusterField(key, value, g_waypointClusterFields);
}

#define FIELD(T) ((T*)((char*)this + field->offset))

int CWaypointCluster::ParseWaypointClusterField(char* key, char* value, ShineTypedFieldDescriptor* table) {
    if (!*key) return -2;
    for (ShineTypedFieldDescriptor* field = table; field->name; ++field)
        if (!_stricmp(field->name, key)) goto found;
    return -1;
found:
    char text[128];
    Vector3 vector;
    int number = 0;
    float scalar = 0, x = 0, y = 0, z = 0;
    int i, pos;
    switch (field->type) {
    case 3:
        *FIELD(char*) = g_idealFallbackPool.InternStringAndDecodeNewlines(value);
        break;
    case 5:
        sscanf(value, "%f %f %f", &vector[0], &vector[1], &vector[2]);
        FIELD(float)[0] = vector[0];
        FIELD(float)[1] = vector[1];
        FIELD(float)[2] = vector[2];
        break;
    case 0:
        *FIELD(int) = atoi(value);
        break;
    case 2:
        *FIELD(float) = (float)atof(value);
        break;
    case 8: {
        float angle = (float)atof(value);
        FIELD(float)[0] = 0;
        FIELD(float)[1] = angle;
        FIELD(float)[2] = 0;
        break;
    }
    case 12:
        number = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%i", &number) != -1) {
            FIELD(int)[i++] = number;
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    case 13:
        scalar = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%f", &scalar) != -1) {
            FIELD(float)[i++] = scalar;
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    case 14:
        text[0] = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%s", text) != -1) {
            FIELD(char*)[i++] = g_idealFallbackPool.InternStringAndDecodeNewlines(text);
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    case 15:
        x = 0;
        y = 0;
        z = 0;
        i = 0;
        pos = IdealCountLeadingScriptWhitespace(value);
        while (sscanf(value + pos, "%f %f %f", &x, &y, &z) != -1) {
            FIELD(float)[i++] = x;
            FIELD(float)[i++] = y;
            FIELD(float)[i++] = z;
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
            pos += IdealSkipScriptTokenAndWhitespace(value + pos);
        }
        break;
    case 18:
        *FIELD(short) = (short)atoi(value);
        break;
    case 19:
    case 20:
        *FIELD(char) = (char)atoi(value);
        break;
    }
    return 0;
}

#undef FIELD

void CWaypointCluster::RecomputeWaypointClusterCenter() {
    AveragePoints();
    if (groundObject && IsClusterMover(groundObject->entityType)) SetCargoOffset();
}

CWaypointClusterList::CWaypointClusterList() {
    kind = 5;
    count = 0;
    for (int i = 0; i < 20; ++i) {
        entries[i].fields[3] = 0;
        entries[i].fields[1] = 0;
        entries[i].targetName = 0;
        entries[i].target = 0;
        entries[i].fields[0] = 0;
        entries[i].fields[2] = 0;
        entries[i].active = 1;
    }
}

CWaypointClusterList::~CWaypointClusterList() {}
