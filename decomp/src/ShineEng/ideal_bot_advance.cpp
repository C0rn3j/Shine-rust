#include "ideal_classes.h"
#include "bot_movement.h"
#include "waypoint_types.h"
#include "entity_client.h"
#include "waypoint_triggers.h"

extern "C" {
extern unsigned g_aFastSqrtMantissaTable[];
double __cdecl fabs(double);
}

static inline void Copy(float* out, const float* p) {
    out[0] = p[0]; out[1] = p[1]; out[2] = p[2];
}
static inline void Scale(float* out, float scale, const float* p) {
    out[0] = scale*p[0]; out[1] = scale*p[1]; out[2] = scale*p[2];
}
static inline void AddScaled(float* out, const float* a, float scale, const float* p) {
    out[0] = scale*p[0] + a[0]; out[1] = scale*p[1] + a[1]; out[2] = scale*p[2] + a[2];
}
static inline float Speed(float* v) {
    float z=v[2], y=v[1], x=v[0];
    float square = y*y+x*x+z*z;
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return *(float*)&bits;
}
static inline bool NearPoint(float* a, float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    if (x*x + y*y + z*z > radius*radius) return false;
    return true;
}

extern int g_nWaypoint_search_gen;
extern CReferenceMap g_sBotWaypointGraph;
extern "C" {
extern CEntity** g_ppServer_entities;
extern NetworkCvar g_cvar_sv_gravity, g_cvar_pl_maxspeed, g_cvar_pl_jump_speed;
double __cdecl sqrt(double);
}
static inline void AddPoints(float* out, float* a, float* b) {
    float t = b[0]; out[0] = t + a[0]; out[1] = a[1]+b[1]; out[2] = a[2]+b[2];
}
static inline void SubPoints(float* out, float* a, float* b) {
    out[0] = a[0]-b[0]; out[1] = a[1]-b[1]; out[2] = a[2]-b[2];
}
static __forceinline bool OverlapMover(CEntity* actor, float* pos, CEntity* mover, bool inlineMins = false) {
    Vector3 a, b, c, d, ab, cd;
    AddPoints(a, actor->mins, pos); AddPoints(b, actor->maxs, pos);
    // The second probe loads mins.x before origin.x at +0xef4.
    if (inlineMins) {
        c[0] = mover->origin[0] + mover->mins[0];
        c[1] = mover->origin[1] + mover->mins[1];
        c[2] = mover->origin[2] + mover->mins[2];
    } else {
        AddPoints(c, mover->mins, mover->origin);
    }
    AddPoints(d, mover->maxs, mover->origin);
    SubPoints(ab, b, a); SubPoints(cd, d, c);
    if (cd[0] > ab[0]) {
        if (!(b[0] > c[0] && b[0] < d[0]) && !(a[0] > c[0] && a[0] < d[0])) return false;
    } else {
        if (!(d[0] > a[0] && d[0] < b[0]) && !(c[0] > a[0] && c[0] < b[0])) return false;
    }
    if (cd[1] > ab[1]) {
        if (!(b[1] > c[1] && b[1] < d[1]) && !(a[1] > c[1] && a[1] < d[1])) return false;
    } else {
        if (!(d[1] > a[1] && d[1] < b[1]) && !(c[1] > a[1] && c[1] < b[1])) return false;
    }
    if (cd[2] > ab[2]) {
        if (!(b[2] > c[2] && b[2] < d[2]) && !(a[2] > c[2] && a[2] < d[2])) return false;
    } else {
        if (!(d[2] > a[2] && d[2] < b[2]) && !(c[2] > a[2] && c[2] < b[2])) return false;
    }
    return true;
}
static inline void StampPathAndNeighbors(CNavPathState& path, int primary, int secondary) {
    for (int i = 0; i < path.count; ++i) {
        path.targets[i].node->searchGeneration = primary;
        path.targets[i].node->hops = (unsigned char)i;
        CWaypointNode* node = path.targets[i].node;
        for (int j = 0; j < node->neighborCount; ++j) {
            if (node->neighbors[j]->searchGeneration != primary) {
                node->neighbors[j]->searchGeneration = secondary;
                node->neighbors[j]->hops = (unsigned char)i;
            }
        }
    }
}
static inline CWaypointNode* LatestNeighbor(CWaypointNode* node, int primary, int& bestIndex) {
    CWaypointNode* best = 0;
    bestIndex = -1;
    for (int j = 0; j < node->neighborCount; ++j) {
        CWaypointNode* link = node->neighbors[j];
        if (link->searchGeneration == primary && bestIndex < link->hops) {
            bestIndex = link->hops;
            best = link;
        }
    }
    return best;
}
bool CIdealWorld::AdvanceBotWaypointIndex() {
    Vector3 center, origin;
    if (!predictedWaypoint) {
        UpdateBotPredictedWaypoint();
        CWaypointNode* node = path.targets[path.cursor].node;
        if (!node) goto stuck;
        if (node->triggerCount > 0 && node->triggers[0]->entityType == ENT_JUMP_PAD) {
            predictedWaypoint = node;
            if (path.cursor < path.count - 1) ++path.cursor;
            node = path.targets[path.cursor].node;
            if (node && node->triggerCount > 0 && node->triggers[0]->entityType == ENT_JUMP_PAD &&
                node == predictedWaypoint && path.cursor < path.count - 1) ++path.cursor;
            return true;
        }
        if ((node->contents & WP_TELEPORT) && path.cursor < path.count - 1) {
            CWaypointNode* next = path.targets[path.cursor + 1].node;
            if (next->poiType == BotMovement::TeleportDestination && NearPoint(next->origin, owner->origin, 128)) {
                predictedWaypoint = next;
                ++path.cursor;
                return true;
            }
        }
        if ((node->contents & WP_TELEPORT) && path.cursor < path.count - 2) {
            CWaypointNode* next = path.targets[path.cursor + 2].node;
            if (next->poiType == BotMovement::TeleportDestination && NearPoint(next->origin, owner->origin, 128)) {
                predictedWaypoint = node;
                path.cursor += 2;
                return true;
            }
        }
        int i = path.count - 1;
        if (i >= 0) {
            do {
                if (path.targets[i].type != CHANGE_BY_POINT_AND_FLY && path.targets[i].type != CHANGE_BY_GETTING_UP) {
                    if (HasBotReachedPathDescriptor(&path.targets[i], owner->origin, owner->velocity)) return true;
                } else {
                    if (path.targets[i].node == predictedWaypoint) goto hitExact;
                    for (int j = 0; j < predictedWaypoint->neighborCount; ++j) {
                        if (predictedWaypoint->neighbors[j] == path.targets[i].node) {
                            // VC6 merges this return with the exact-hit tail.
                            if (i < path.count - 1) ++i;
                            path.cursor = (short)i;
                            return true;
                        }
                    }
                }
                --i;
            } while (i >= 0);
            // Keep the exhaustion test: an unconditional jump changes VC6's loop layout.
            if (i < 0) goto searchDir;
hitExact:
            if (path.targets[i].type == CHANGE_BY_POINT_AND_FLY) {
                Vector3 point, velocity;
                GetTargetDescriptorPosition(point, &path.targets[i + 1]);
                float height = owner->origin[2] - point[2];
                SubPoints(point, point, owner->origin);
                point[2] = 0;
                float distance = Speed(point) - 32;
                if (distance < 32) distance = 32;
                float time = sqrt(2 * height / g_cvar_sv_gravity.numericValue);
                float desired = distance / time;
                if (g_cvar_pl_maxspeed.numericValue < desired) desired = g_cvar_pl_maxspeed.numericValue;
                float speed = Speed(owner->velocity);
                if (speed > desired) {
                    speed -= 80;
                    if (speed < desired) speed = desired;
                } else {
                    speed += 80;
                    if (speed > desired) speed = desired;
                }
                float z=owner->velocity[2],y=owner->velocity[1],x=owner->velocity[0];
                float length = sqrt(x*x+y*y+z*z);
                if (length == 0) velocity[0] = velocity[1] = velocity[2] = 0;
                else Scale(velocity, 1.0 / length, owner->velocity);
                Scale(velocity,speed,velocity);
                owner->velocity[0] += velocity[0];
                owner->velocity[1] += velocity[1];
                owner->velocity[2] += velocity[2];
                float* v = owner->velocity;
                Scale(v, 0.5f, v);
            }
            if (i < path.count - 1) ++i;
            path.cursor = (short)i;
            return true;
        }
searchDir:
        if (owner->velocity[2] > 0 && g_cvar_pl_jump_speed.numericValue >= owner->velocity[2]) {
            int primary = ++g_nWaypoint_search_gen;
            int secondary = ++g_nWaypoint_search_gen;
            StampPathAndNeighbors(path, primary, secondary);
            Vector3 velocity;
            Copy(velocity, owner->origin);
            velocity[2] += 32;
            CWaypointNode* hit = g_sBotWaypointGraph.FindBestWaypointAlongDirection(
                velocity, owner->velocity, g_ppServer_entities[0], primary, secondary);
            if (hit) {
                if (!predictedWaypoint) predictedWaypoint = hit;
                if (hit->searchGeneration == primary) {
                    path.cursor = hit->hops;
                    return true;
                }
                if (hit->searchGeneration == secondary && hit->hops > 0) {
                    path.cursor = hit->hops;
                    int n = hit->neighborCount;
                    int bestIndex;
                    CWaypointNode* best = 0;
                    bestIndex = -1;
                    if (n > 0) for (int j = 0; j < n; ++j) {
                        CWaypointNode* link = hit->neighbors[j];
                        if (link->searchGeneration == primary && bestIndex < link->hops) {
                            bestIndex = link->hops;
                            best = link;
                        }
                    }
                    if (best) {
                        int type = path.targets[path.cursor].type;
                        if (type != CHANGE_BY_RPOINT && type != CHANGE_BY_ENVPOINT && type != CHANGE_BY_POINT) {
                            path.stuck = -1;
                            return false;
                        }
                        path.cursor = (short)bestIndex;
                        path.targets[path.cursor - 1].node = owner->currentWaypoint;
                        path.targets[path.cursor].type = CHANGE_BY_RPOINT;
                        return true;
                    }
                }
            }
        }
    } else {
        CWaypointNode* node = path.targets[path.cursor].node;
        if (!node) return true;
        if (owner->velocity[2] > 0 && (node->contents & WP_JUMP_PAD)) {
            CEntity* mover = 0;
            for (int j = 0; j < node->triggerCount; ++j) {
                if (node->triggers[j]->entityType == ENT_JUMP_PAD) {
                    mover = node->triggers[j];
                    break;
                }
            }
            if (mover) {
                Vector3 point, velocity;
                float radius = mover->speed * 0.15 + 96.0;
                center[0] = mover->maxs[0] + mover->mins[0]; center[1] = mover->maxs[1] + mover->mins[1]; center[2] = mover->maxs[2] + mover->mins[2];
                Scale(center, 0.5f, center);
                AddPoints(center, center, mover->origin);
                if (NearPoint(owner->origin, center, radius) && owner->origin[2] > center[2]) {
                    velocity[0] = owner->velocity[0];
                    velocity[1] = owner->velocity[1];
                    velocity[2] = g_cvar_sv_gravity.numericValue * 0.05 + owner->velocity[2];
                    AddScaled(point, owner->origin, 0.1f, velocity);
                    point[2] += 30;
                    if (node->CheckPointNearWaypointNode(point, 0)) {
                        predictedWaypoint = node;
                        if (path.cursor < path.count - 1) ++path.cursor;
                        if (path.targets[path.cursor].node == node && path.cursor < path.count - 1) ++path.cursor;
                        if (path.targets[path.cursor].node == node && path.cursor < path.count - 1) ++path.cursor;
                    }
                }
            }
        }
        if (!CheckBotCanLandOnWaypoint(path.targets[path.cursor].node)) {
            bool gettingUp = false;
            if (path.targets[path.cursor].type == CHANGE_BY_GETTING_UP) gettingUp = true;
            if (path.targets[path.cursor - 1].type == CHANGE_BY_GETTING_UP || gettingUp) return true;
            if (path.cursor > 0 && CheckBotCanLandOnWaypoint(path.targets[path.cursor - 1].node)) {
                --path.cursor;
                return true;
            }
            if (path.cursor < path.count - 1 && CheckBotCanLandOnWaypoint(path.targets[path.cursor + 1].node)) {
                ++path.cursor;
                return true;
            }
            if (path.cursor < path.count - 2 && CheckBotCanLandOnWaypoint(path.targets[path.cursor + 2].node)) {
                path.cursor += 2;
                return true;
            }
            int primary = ++g_nWaypoint_search_gen;
            int secondary = ++g_nWaypoint_search_gen;
            StampPathAndNeighbors(path, primary, secondary);
            Vector3 point, velocity;
            Copy(origin, owner->origin);
            origin[2] += 32;
            Copy(velocity, owner->velocity);
            if (path.cursor > 0) {
                CWaypointNode* prev = path.targets[path.cursor - 1].node;
                if (prev->triggerCount > 0 && prev->triggers[0]->entityType == ENT_JUMP_PAD) {
                    CEntity* mover = prev->triggers[0];
                    float impulse = g_cvar_sv_gravity.numericValue * 0.1;
                    if (OverlapMover(owner, owner->origin, mover)) {
                        { float t = impulse; velocity[2] = t + velocity[2]; }
                        AddScaled(point, owner->origin, 0.1f, owner->velocity);
                        if (OverlapMover(owner, point, mover, true)) {
                            { float t = impulse; velocity[2] = t + velocity[2]; }
                            AddScaled(point, owner->origin, 0.1f, owner->velocity);
                            if (OverlapMover(owner, point, mover)) { float t = impulse; velocity[2] = t + velocity[2]; }
                        }
                    }
                }
            }
            CWaypointNode* hit = g_sBotWaypointGraph.FindBestWaypointAlongDirection(
                origin, velocity, g_ppServer_entities[0], primary, secondary);
            if (hit) {
                if (hit->searchGeneration == primary) {
                    path.cursor = hit->hops;
                    return true;
                }
                if (hit->searchGeneration == secondary && hit->hops > 0) {
                    path.cursor = hit->hops;
                    int bestIndex;
                    if (!LatestNeighbor(hit, primary, bestIndex)) goto fail2;
                    {
                        unsigned char type = path.targets[path.cursor].type;
                        if (type != CHANGE_BY_RPOINT && type != CHANGE_BY_ENVPOINT && type != CHANGE_BY_POINT) {
                            path.stuck = -1;
                            return false;
                        }
                        path.cursor = (short)bestIndex;
                        path.targets[path.cursor - 1].node = owner->currentWaypoint;
                        path.targets[path.cursor - 1].type = CHANGE_BY_RPOINT;
                        path.targets[path.cursor].type = CHANGE_BY_RPOINT;
                        return true;
                    }
                }
            }
fail2:
            path.stuck = -1;
            return false;
        } else {
            if (path.cursor < path.count - 1 && CheckBotCanLandOnWaypoint(path.targets[path.cursor + 1].node))
                ++path.cursor;
        }
        return true;
    }
stuck:
    path.stuck = -1;
    return false;
}
