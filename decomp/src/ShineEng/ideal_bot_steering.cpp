#include "ideal_classes.h"
#include "bot_movement.h"
#include "entity_client.h"
#include "guard.h"
#include "server_trace.h"
#include "player_move.h"

extern "C" {
extern NetworkCvar g_cvar_ai_trace_stats;
extern int g_nBotAimDebugLine;
extern unsigned g_aFastSqrtMantissaTable[];
double __cdecl fabs(double);
}
void VectorToPitchYawAngles(const float*, float*);
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);
void RecordStringAndValueOccurrence(char*, int);

extern int g_nWaypoint_search_gen;
extern CReferenceMap g_sBotWaypointGraph;

using namespace BotMovement;

static inline void StampPathNodes(CNavPathState& path) {
    ++g_nWaypoint_search_gen;
    for (int i = 0; i < path.count; ++i) {
        if (path.targets[i].node) {
            path.targets[i].node->searchGeneration = g_nWaypoint_search_gen;
            path.targets[i].node->hops = (unsigned char)i;
        }
    }
}

bool CIdealWorld::FindNearestBotRecoveryWaypoint() {
    Vector3 feet, probe;
    feet[0] = owner->origin[0];
    feet[1] = owner->origin[1];
    feet[2] = owner->origin[2];
    feet[2] += 18;
    probe[0] = feet[0];
    probe[1] = feet[1];
    probe[2] = feet[2];
    probe[2] += 12;
    CEntity* ground = owner->groundEntity;
    if (ground && (ground->entityType == 0x57 || ground->entityType == 6))
        ground = 0;
    StampPathNodes(path);
    char ladder = 0;
    if (owner->flags & OnLadder) ladder = 1;
    owner->currentWaypoint = g_sBotWaypointGraph.SearchIdealWaypointGraph(
        probe, owner->currentWaypoint, ground, &owner->waypointEnvironment, ladder);
    if (!owner->currentWaypoint) {
        path.stuck = -1;
        return false;
    }
    bool linked = false;
    CWaypointNode* current = path.targets[path.cursor].node;
    CWaypointNode* previous = path.targets[path.cursor].node;
    if (path.cursor > 0) previous = path.targets[path.cursor - 1].node;
    if (previous == current && path.cursor > 1) previous = path.targets[path.cursor - 2].node;
    if (previous == current && path.cursor > 2) previous = path.targets[path.cursor - 3].node;
    if (owner->currentWaypoint != previous && owner->currentWaypoint != current) {
        for (int i = path.count - 1; i >= 0; --i) {
            if (owner->currentWaypoint == path.targets[i].node &&
                HasBotReachedPathDescriptor(&path.targets[i], owner->origin, owner->velocity)) {
                if (i < path.count - 1) ++i;
                path.cursor = (short)i;
                return true;
            }
        }
        StampPathNodes(path);
        for (i = 0; i < path.count; ++i) {
            CWaypointNode* node = path.targets[i].node;
            if (node) {
                node->hops = (unsigned char)i;
                for (int j = 0; j < node->neighborCount; ++j)
                    if (owner->currentWaypoint == node->neighbors[j]) linked = true;
            }
        }
        if (!linked) {
            path.stuck = -1;
            return false;
        }
        CWaypointNode* best = 0;
        for (i = 0; i < owner->currentWaypoint->neighborCount; ++i) {
            CWaypointNode* node = owner->currentWaypoint->neighbors[i];
            if (node->searchGeneration != g_nWaypoint_search_gen) continue;
            if (!best) best = node;
            else if (best->hops < node->hops) best = node;
        }
        if (best == 0) {
            path.stuck = -1;
            return false;
        }
        if (!best->hops) {
            path.stuck = -1;
            return false;
        }
        path.cursor = best->hops;
        if (path.targets[path.cursor].type != CHANGE_BY_RPOINT &&
            path.targets[path.cursor].type != CHANGE_BY_ENVPOINT &&
            path.targets[path.cursor].type != CHANGE_BY_POINT) {
            path.stuck = -1;
            return false;
        }
        path.targets[path.cursor - 1].node = owner->currentWaypoint;
        path.targets[path.cursor - 1].type = CHANGE_BY_RPOINT;
    }
    return true;
}

static inline void CountNavigationTrace(int line) {
    if (g_cvar_ai_trace_stats.integerValue)
        RecordStringAndValueOccurrence("F:\\prejects\\shine2\\ShineDll\\Engine\\Server\\Game\\GameObjects\\Bots\\Bot_AI_Objects\\Ideal_AI_World.cpp", line);
}

static inline void CountAimTrace(int line) {
    CountNavigationTrace(line);
    g_nBotAimDebugLine = line + 1;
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

static inline void SubScaled(float* out, const float* a, float scale, const float* p) {
    out[0] = a[0] - scale*p[0]; out[1] = a[1] - scale*p[1]; out[2] = a[2] - scale*p[2];
}

static inline float Dot(const float* a, const float* b) {
    return a[2]*b[2] + a[1]*b[1] + a[0]*b[0];
}

static inline float FastSquareRoot(float square) {
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return *(float*)&bits;
}

static inline float Speed(float* v) {
    return FastSquareRoot(v[0]*v[0] + v[1]*v[1] + v[2]*v[2]);
}

static inline void Normalize(float* dir) {
    float square = dir[2]*dir[2] + dir[1]*dir[1] + dir[0]*dir[0];
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    scale *= 1.5f - scale * (scale * half);
    if (scale != 0) Scale(dir, scale, dir);
}

static inline bool NearXY(float* a, float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    if (y*y + x*x > radius*radius) return false;
    return true;
}

void CIdealWorld::UpdateBotAimAndMovementVectors() {
    try {
        if (path.stuck) return;
        if (!path.direct) {
            int type = path.targets[path.cursor].type;
            if (type == CHANGE_BY_POINT_AND_FLY || type == CHANGE_BY_POINT_AND_JUMP ||
                type == CHANGE_BY_POINT_AND_ROCKETJUMP || type == CHANGE_BY_GETTING_UP) return;
            CWaypointNode* node = owner->currentWaypoint;
            if (node && (node->poiType == Ladder || (node->contents & 1) ||
                         path.GetActiveLadderOrJumpDir(0, 0))) return;
        }
        if (!(owner->flags & Grounded) || owner->inWater) return;
        Vector3 mins, maxs, start, end, clip, velocity, bottom;
        Vector3 normal, down, direction, angles, forward, right, up;
        ServerTraceResult trace;
        mins[0] = -15.5f; mins[1] = -15.5f; mins[2] = 0.5f;
        maxs[0] = 15.5f; maxs[1] = 15.5f; maxs[2] = 63.5f;
        if ((owner->flags & PartialGround) && !owner->inWater && (owner->flags & Grounded)) {
            float speed = Speed(owner->velocity);
            if (speed > 90) Scale(owner->velocity, 90 / speed, owner->velocity);
        }
        if (!(owner->flags & Grounded) || (owner->flags & OnLadder) || owner->inWater) return;
        velocity[0] = owner->velocity[0];
        velocity[1] = owner->velocity[1];
        velocity[2] = owner->velocity[2];
        float speed = Speed(velocity);
        if (speed < 100) {
            Vector3 point;
            GetTargetDescriptorPosition(point, &path.targets[path.cursor]);
            point[0] -= owner->origin[0];
            point[1] -= owner->origin[1];
            point[2] = 0;
            Normalize(point);
            Scale(point, 100 - speed, point);
            velocity[0] = point[0] + velocity[0];
            velocity[1] = point[1] + velocity[1];
            velocity[2] = point[2] + velocity[2];
        }
        end[0] = velocity[0];
        end[1] = velocity[1];
        end[2] = velocity[2];
        AddScaled(end, owner->origin, 0.12f, end);
        end[2] += 18;
        start[0] = owner->origin[0];
        start[1] = owner->origin[1];
        start[2] = owner->origin[2];
        start[2] += 18;
        CountAimTrace(0x2e16);
        trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, mins, maxs, end, owner, 0x2010103, 0);
        if (trace.startSolid) {
            CountAimTrace(0x2e1a);
            trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(owner->origin, mins, maxs, end, owner, 0x2010103, 0);
        }
        bool clipped = false;
        if (trace.fraction < 1 && NearXY(trace.endPosition, owner->origin, 10)) {
            g_playerMoveLocals.ClipVelocityVector(velocity, trace.plane.normal, clip, 1.001f);
            normal[0] = trace.plane.normal[0];
            normal[1] = trace.plane.normal[1];
            normal[2] = trace.plane.normal[2];
            AddScaled(trace.endPosition, trace.endPosition, 0.12f, clip);
            clipped = true;
        }
        if (trace.startSolid) return;
        if (trace.fraction != 1 && NearXY(trace.endPosition, owner->origin, 8) && !(owner->flags & PartialGround))
            return;
        end[0] = trace.endPosition[0];
        end[1] = trace.endPosition[1];
        end[2] = trace.endPosition[2];
        down[0] = end[0];
        down[1] = end[1];
        down[2] = end[2];
        down[2] -= 50;
        CountAimTrace(0x2e2f);
        trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(end, mins, maxs, down, owner, 0x2010103, 0);
        if (trace.fraction == 1.0) {
            Vector3 point;
            direction[0] = velocity[0];
            direction[1] = velocity[1];
            direction[2] = velocity[2];
            VectorToPitchYawAngles(direction, angles);
            AnglesToForwardRightUpVectors(angles, forward, right, up);
            bool rightHole = false, leftHole = false;
            if (clipped && Dot(right, normal) < 0) {
                SubScaled(point, end, 0.2f, clip);
                SubScaled(bottom, down, 0.2f, clip);
            } else {
                AddScaled(point, end, 32, right);
                AddScaled(bottom, down, 32, right);
            }
            CountAimTrace(0x2e44);
            trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(point, mins, maxs, bottom, owner, 0x2010103, 0);
            if (!trace.startSolid && trace.fraction > 0.9) rightHole = true;
            if (clipped && Dot(right, normal) > 0) {
                SubScaled(point, end, 0.2f, clip);
                SubScaled(bottom, down, 0.2f, clip);
            } else {
                SubScaled(point, end, 32, right);
                SubScaled(bottom, down, 32, right);
            }
            CountAimTrace(0x2e50);
            trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(point, mins, maxs, bottom, owner, 0x2010103, 0);
            if (!trace.startSolid && trace.fraction > 0.9) leftHole = true;
            float currentSpeed = Speed(velocity);
            speed = currentSpeed;
            if (currentSpeed > 60) speed = 60;
            else if (currentSpeed < 20) speed = 20;
            if (leftHole && rightHole) {
                if (speed > 30) {
                    float scale = 30 / speed;
                    float* v = owner->velocity;
                    Scale(v, scale, v);
                }
            } else if (rightHole) {
                if (clipped && Dot(right, normal) > 0) SubScaled(owner->velocity, owner->velocity, 2, clip);
                SubScaled(owner->velocity, owner->velocity, 45, right);
                Normalize(owner->velocity);
                Scale(owner->velocity, speed, owner->velocity);
            } else if (leftHole) {
                if (clipped && Dot(right, normal) < 0) SubScaled(owner->velocity, owner->velocity, 2, clip);
                AddScaled(owner->velocity, owner->velocity, 45, right);
                Normalize(owner->velocity);
                Scale(owner->velocity, speed, owner->velocity);
            }
        }
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", "CIdeal_AI_World::mfStayIfAheadHole", g_nBotAimDebugLine);
        throw;
    }
}

static inline void GetEnvironmentPoint(CWaypointNode* node, int index, float* out) {
    if (node->groundObject) {
        out[0] = node->origin[0] - node->cargoOrigin[0] + node->envPoints[index][0];
        out[1] = node->origin[1] - node->cargoOrigin[1] + node->envPoints[index][1];
        out[2] = node->origin[2] - node->cargoOrigin[2] + node->envPoints[index][2];
    } else {
        out[0] = node->envPoints[index][0];
        out[1] = node->envPoints[index][1];
        out[2] = node->envPoints[index][2];
    }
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

extern "C" {
extern CEntity** g_ppServer_entities;
extern NetworkCvar g_cvar_pl_maxairspeed;
extern unsigned char g_byFastRandIndex;
extern float g_aFastRandTable256[];
}

static inline float Distance(float* a, float* b) {
    float x = a[0] - b[0], y = a[1] - b[1], z = a[2] - b[2];
    return FastSquareRoot(z*z + y*y + x*x);
}

#define TRACE_NAV(line, a, b) \
    CountNavigationTrace(line); \
    trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(a, mins, maxs, b, owner, 0x2010103, 0)

#define TRY_SIDE(dir, horizontal, vertical) \
    AddScaled(a, start, distance, dir); \
    AddScaled(b, end, distance, dir); \
    TRACE_NAV(horizontal, a, b); \
    if (!trace.startSolid && trace.fraction == 1) { \
        Copy(down, a); \
        down[2] -= 40; \
        TRACE_NAV(vertical, a, down); \
        if (trace.fraction < 1) { \
            float scale = -45 / (Speed(owner->velocity) + 1); \
            Scale(owner->velocity, scale, owner->velocity); \
            AddScaled(owner->velocity, owner->velocity, 320, dir); \
            return 1; \
        } \
    }

int CIdealWorld::ComputeBotAvoidanceSteering(CEntity* obstacle, float* start, float* end) {
    bool grounded = false;
    CWaypointNode* from = owner->currentWaypoint;
    CWaypointNode* to = path.targets[path.cursor].node;
    Vector3 mins, maxs, otherSide, direction, a, b, offset, angles, forward, right, up, side;
    ServerTraceResult trace;
    mins[0] = -15.5f; mins[1] = -15.5f; mins[2] = 0.5f;
    maxs[0] = 15.5f; maxs[1] = 15.5f; maxs[2] = 63.5f;
    if (owner->flags & Grounded) grounded = true;
    bool ladder = false;
    if (owner->flags & OnLadder) ladder = true;
    bool water = false;
    if (owner->inWater) water = true;
    if (obstacle != g_ppServer_entities[0]) {
        Vector3 envPoint;
        for (int i = path.cursor; i < path.count; ++i) {
            to = path.targets[i].node;
            if (to != from) break;
        }
        if (to == from) goto stuck;
        float radius = Distance(to->origin, start);
        bool changed = false;
        for (i = 0; i < to->envPointCount; ++i) {
            unsigned char flags = to->envFlags[i];
            if (!(flags & 4)) break;
            GetEnvironmentPoint(to, i, envPoint);
            if (!NearPoint(envPoint, start, radius)) continue;
            if (!(owner->flags & PartialGround) || (flags & 3) || !(envPoint[2] - start[2] < 18))
                continue;
            TRACE_NAV(0x2eac, start, envPoint);
            if (trace.startSolid) {
                TRACE_NAV(0x2eb0, owner->origin, envPoint);
            }
            if (trace.fraction == 1) {
                while (path.targets[path.cursor].node != to)
                    if (!path.RemoveTargetDescriptorAt(path.cursor)) break;
                path.targets[path.cursor].type = CHANGE_BY_ENVPOINT;
                path.targets[path.cursor].subIndex = (unsigned char)i;
                path.targets[path.cursor].flags &= ~1;
                path.targets[path.cursor].flags |= 8;
                while (path.targets[path.cursor + 1].node == to)
                    if (!path.RemoveTargetDescriptorAt(path.cursor + 1)) break;
                changed = true;
            }
        }
        if (changed) return 1;
    }
    if (!grounded) {
        if (!water) goto replan;
    } else if (!water && !ladder) {
        offset[2] = to->origin[2] - start[2];
        if (NearXY(to->origin, start, offset[2] - 18) && offset[2] > 32 &&
            path.targets[path.cursor].type == CHANGE_BY_ENVPOINT) {
            path.InsertTargetDescriptorAt(path.cursor, from, 0, from->origin, (int)from->groundObject, 2, 0x38);
            path.targets[path.cursor].position[2] -= 30;
            return 1;
        }
    }
    {
        direction[0] = end[0] - start[0];
        direction[1] = end[1] - start[1];
        direction[2] = end[2] - start[2];
        float speed = Speed(owner->velocity);
        if (speed < 200 && start[2] > owner->origin[2] + 17) {
            Normalize(direction);
            float maxair = g_cvar_pl_maxairspeed.numericValue;
            if (Dot(direction, owner->velocity) > speed * 0.2 || speed < maxair) {
                Copy(a, start);
                Copy(b, end);
                a[2] += 48;
                b[2] += 48;
                TRACE_NAV(0x2eed, a, b);
                if (!trace.startSolid && trace.fraction == 1) {
                    TRACE_NAV(0x2ef2, b, end);
                    if (!trace.startSolid && trace.fraction == 1) {
                        actionButtons |= JumpButton;
                        return 1;
                    }
                }
            }
        }
        VectorToPitchYawAngles(direction, angles);
        AnglesToForwardRightUpVectors(angles, forward, right, up);
        side[0] = right[0]; side[1] = right[1]; side[2] = right[2];
        otherSide[0] = right[0]; otherSide[1] = right[1]; otherSide[2] = right[2];
        float random = g_aFastRandTable256[g_byFastRandIndex++];
        if ((int)(random * 10.0) > 5) {
            side[0] = -right[0]; side[1] = -right[1]; side[2] = -right[2];
        } else {
            otherSide[0] = -right[0]; otherSide[1] = -right[1]; otherSide[2] = -right[2];
        }
        Vector3 down;
        float distance = 32;
        int retry = 0;
        for (;;) {
            TRY_SIDE(side, 0x2f11, 0x2f17)
            TRY_SIDE(otherSide, 0x2f23, 0x2f28)
            if (obstacle == g_ppServer_entities[0] || retry) break;
            distance = 48;
            retry = 1;
        }
    }
replan:
    if (AddIdealObjectUniqueEntry(from) && AddIdealObjectUniqueEntry(to) && AddIdealObjectUniqueEntry(0)) {
        StampMarkedWaypointGeneration();
        if (UpdateBotIdealNavigationAndCombat(mainObjective)) return path.count;
    }
stuck:
    path.stuck = -1;
    return 0;
}
#undef TRY_SIDE
#undef TRACE_NAV
