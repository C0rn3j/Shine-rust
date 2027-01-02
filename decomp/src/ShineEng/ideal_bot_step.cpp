#include "ideal_classes.h"
#include "bot_movement.h"
#include "bot_obstacles.h"
#include "mover_types.h"
#include "waypoint_types.h"
#include "waypoint_environment.h"
#include "factories/server_objects.h"
#include "server_trace.h"
#include "console_variables.h"
#include "guard.h"
#include "waypoint_targets.h"
#include "waypoint_triggers.h"
#include "bot_ranges.h"
#include "bot_vectors.h"

extern "C" {
extern CEntity** g_ppServer_entities;
extern NetworkCvar g_cvar_ai_trace_stats, g_cvar_sv_gravity, g_cvar_pl_maxspeed, g_cvar_pl_maxairspeed;
extern float g_flServer_game_time;
extern unsigned char g_byFastRandIndex;
extern float g_aFastRandTable256[];
extern int g_nBotNav_debug_line;
double __cdecl sqrt(double);
}
void RecordStringAndValueOccurrence(char*, int);
void VectorToPitchYawAngles(const float*, float*);
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

using namespace BotMovement;

static inline void Delta(float* out, const float* a, const float* b) {
    out[0] = a[0] - b[0];
    out[1] = a[1] - b[1];
    out[2] = a[2] - b[2];
}

static inline void Offset(float* out, const float* a, const float* v, float s) {
    out[0] = a[0] + v[0] * s;
    out[1] = a[1] + v[1] * s;
    out[2] = a[2] + v[2] * s;
}

static inline float FastSqrt(float square) {
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    float value = *(float*)&bits;
    return value;
}
static inline float Length(const float* v) {
    return FastSqrt((v[0] * v[0] + v[1] * v[1] + v[2] * v[2]));
}
static inline float Normalize(float* v) {
    float length = Length(v);
    if (length == 0) return 0;
    float inv = 1.0f / length;
    v[0] *= inv; v[1] *= inv;
    v[2] *= inv;
    return length;
}
static inline void FastNormalizeHorizontal(float* v) {
    float square = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float inv = *(float*)&bits;
    float scale = inv * (1.5f - inv * (inv * half));
    if (scale != 0) { v[0] *= scale; v[1] *= scale; v[2] *= scale; }
}
static inline void FastNormalize(float* v) {
    float sum = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    float square = sum;
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float& inv = *(float*)&bits;
    inv *= 1.5f - inv * (inv * half);
    if (inv != 0) { v[0] *= inv; v[1] *= inv; v[2] *= inv; }
}
static inline bool InsideAngles(const float* a, const float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    if ((float)(x*x+y*y)+z*z > radius*radius) return false;
    return true;
}
#define LINE(n) g_nBotNav_debug_line = (n)
#define COUNT_TRACE(n) if (g_cvar_ai_trace_stats.integerValue) \
    RecordStringAndValueOccurrence("F:\\prejects\\shine2\\ShineDll\\Engine\\Server\\Game\\GameObjects\\Bots\\Bot_AI_Objects\\Ideal_AI_World.cpp", n)
#define TRACE(a,b) tr = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(a, mins, maxs, b, owner, traceMask, 0)
#define PROBE(n,a,b) { COUNT_TRACE((n)-1); LINE(n); TRACE(a,b); }
#define CURRENT path.targets[path.cursor]
#define NEXT path.targets[path.cursor + 1]
#define PREVIOUS path.targets[path.cursor - 1]
#define UPDATE_AIR motionFlags = (motionFlags & ~Airborne) | ((IsBotAirborneOrFalling() & 1) << 3)

int CIdealWorld::StepBotNavigationPath() {
    SHINE_GUARD("CIdeal_AI_World::mfCheckTrace") {
        Vector3 mins, maxs;
        mins[0] = -15.1f;
        mins[1] = -15.1f;
        mins[2] = 0.9f;
        maxs[0] = 15.1f;
        maxs[1] = 15.1f;
        maxs[2] = 63.1f;
        bool ladder, grounded, swimming, firstPass;
        unsigned traceMask = 0x2010103;
        char overrideMode;
        Vector3 ladderDir;
        if (owner->health <= 0) goto stop;
        if (path.creationTime < g_flServer_game_time && debugSubindex > 0) {
            if (path.stuck) return 0;
            return path.count - path.cursor;
        }
        if (path.creationTime == g_flServer_game_time) {
            if (debugSubindex > path.creationFrame + 1) { if (path.stuck) return 0;
            return path.count - path.cursor; }
        }
        if (path.stuck) goto stop;
        Vector3 origin, target;
        origin[0] = owner->origin[0];
        origin[1] = owner->origin[1];
        origin[2] = owner->origin[2];
        origin[2] += 18;
        LINE(0x110d);
        if (ApplyBotArrivalBraking()) {
            path.stuck = -1;
            LINE(0x1110);
            UPDATE_AIR;
            return 0;
        }
        ladder = false;
        grounded = (owner->flags & Grounded) != 0;
        swimming = owner->inWater > 0;
        ladderDir[0] = 0;
        ladderDir[1] = 0;
        ladderDir[2] = 0;
        ((CSBotObject*)owner)->BotUpdatePartialGroundFlag();
        ServerTraceResult tr;
        if (!path.direct && owner->currentWaypoint) {
            UpdateBotAimAndMovementVectors();
            if (path.cursor >= 0) {
                bool wasAirborne = (motionFlags & Airborne) != 0;
                if (!wasAirborne) predictedWaypoint = 0;
                LINE(0x1129);
                UPDATE_AIR;
                bool valid;
                if (motionFlags & Airborne) {
                    LINE(0x112c);
                    valid = AdvanceBotWaypointIndex();
                } else {
                    LINE(0x1132);
                    valid = FindNearestBotRecoveryWaypoint();
                }
                if (!valid) { path.stuck = -1; return 0; }
                if (path.cursor > 5 && path.count > 15) path.DropTargetDescriptorPrefix(path.cursor - 4);
            }
            if (!(motionFlags & Airborne)) {
                LINE(0x113e);
                GetTargetDescriptorPosition(target, &CURRENT);
                if (!owner->currentWaypoint) { path.stuck = -1; return 0; }
                LINE(0x1141);
                if ((owner->currentWaypoint->poiType == Ladder && !grounded && !swimming) ||
                    path.GetActiveLadderOrJumpDir(ladderDir, grounded || swimming)) {
                    if (!ladderDir[0] && !ladderDir[1] && !ladderDir[2]) {
                        ladderDir[0] = owner->currentWaypoint->ladderDir[0];
                        ladderDir[1] = owner->currentWaypoint->ladderDir[1];
                        ladderDir[2] = owner->currentWaypoint->ladderDir[2];
                    }
                    ladder = true;
                    controlFlags |= FaceLadder;
                    if (owner->currentWaypoint->poiType != Ladder && target[2] < owner->origin[2])
                        controlFlags |= Descending;
                } else if (CURRENT.type != CHANGE_BY_POINT_AND_JUMP &&
                           CURRENT.type != CHANGE_BY_POINT_AND_ROCKETJUMP && CURRENT.type != CHANGE_BY_GETTING_UP) {
                    Vector3 dir, start, end;
                    dir[0] = target[0] - origin[0];
                    dir[1] = target[1] - origin[1];
                    dir[2] = target[2] - origin[2];
                    dir[2] = 0;
                    FastNormalize(dir);
                    Offset(start, target, dir, 40);
                    start[2] += 10;
                    end[0] = start[0];
                    end[1] = start[1];
                    end[2] = start[2];
                    end[2] -= 86;
                    PROBE(0x115f, start, end);
                    if (!tr.startSolid && tr.fraction == 1) {
                        if (CURRENT.type != CHANGE_BY_POINT_AND_FLY) {
                            CWaypointNode* node = CURRENT.node;
                            if (!node) goto stuck;
                            if (CURRENT.flags & BotMovement::TriggerPoint) {
                                CURRENT.position[0] = node->origin[0];
                                CURRENT.position[1] = node->origin[1];
                                CURRENT.position[2] = node->origin[2];
                            } else if (CURRENT.type == CHANGE_BY_RPOINT) {
                                float nearest = 1000000;
                                int best = 0;
                                for (int i = 0; i < node->envPointCount; ++i) {
                                    Vector3 d;
                                    GetEnvironmentPoint(node, i, d);
                                    d[0] = d[0] - node->origin[0];
                                    d[1] = d[1] - node->origin[1];
                                    d[2] = d[2] - node->origin[2];
                                    float dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
                                    if (dist < nearest) {
                                        best = i;
                                        nearest = dist;
                                        if (nearest < 400) break;
                                    }
                                }
                                CURRENT.subIndex = best;
                                LINE(0x1180);
                                DebugDrawBotNavigationMarkers();
                            }
                        } else if (path.cursor < path.count - 1) {
                            Vector3 to, velocity;
                            LINE(0x1187);
                            GetTargetDescriptorPosition(to, &NEXT);
                            float fall = target[2] - to[2];
                            to[0] -= target[0];
                            to[1] -= target[1];
                            to[2] = 0;
                            float speed = Length(to) - 32;
                            if (speed < 32) speed = 32;
                            double gravity = g_cvar_sv_gravity.numericValue;
                            float time = sqrt((fall + fall) / gravity);
                            speed /= time;
                            double cap = g_cvar_pl_maxspeed.numericValue;
                            if (speed > cap) speed = g_cvar_pl_maxspeed.numericValue;
                            float current = Length(owner->velocity);
                            if (current > speed) {
                                current -= 120;
                                if (current < speed) current = speed;
                            } else {
                                current += 120;
                                if (current > speed) current = speed;
                            }

                            float z = owner->velocity[2], y = owner->velocity[1], x = owner->velocity[0];
                            double sum = x*x + y*y + z*z;
                            float len = sqrt((float)sum);
                            if (!len) velocity[0] = velocity[1] = velocity[2] = 0;
                            else {
                                float inv = 1.0 / len;
                                velocity[0] = owner->velocity[0] * inv;
                                velocity[1] = owner->velocity[1] * inv;
                                velocity[2] = owner->velocity[2] * inv;
                            }
                            ScaleVector(velocity, current);
                            owner->velocity[0] += velocity[0];
                            owner->velocity[1] += velocity[1];
                            owner->velocity[2] += velocity[2];
                            ScaleVector(owner->velocity, 0.5f);
                        }
                    }
                }
                LINE(0x11a8);
                GetTargetDescriptorPosition(target, &CURRENT);
            } else {
                LINE(0x11aa);
                if (path.GetActiveLadderOrJumpDir(ladderDir, grounded || swimming)) controlFlags |= FaceLadder;
            }
        } else {
            LINE(0x11b0);
            UPDATE_AIR;
            if (!(motionFlags & Airborne)) UpdateBotAimAndMovementVectors();
        }
        firstPass = true;
retry:
        overrideMode = 0;
        if (!(motionFlags & Airborne)) {
            if (path.wait && !path.direct) {
                CSMovedGeomModelObject* mover;
                mover = (CSMovedGeomModelObject*)CURRENT.node->groundObject;
                if (mover && mover->entityType == Mover::Door && mover->moveState == Mover::Bottom) {
                    Vector3 dir;
                    dir[0] = mover->maxs[0] + mover->mins[0];
                    dir[1] = mover->maxs[1] + mover->mins[1];
                    dir[2] = mover->maxs[2] + mover->mins[2];
                    ScaleVector(dir, 0.5f);
                    dir[0] += mover->origin[0];
                    dir[1] += mover->origin[1];
                    dir[2] += mover->origin[2];
                    Delta(dir, dir, owner->origin);
                    dir[2] = 0;
                    FastNormalize(dir);
                    ScaleVector(dir, 40);
                    float midSpeed = Length(owner->velocity);
                    if (midSpeed < 40) midSpeed = 40;
                    owner->velocity[0] += dir[0];
                    owner->velocity[1] += dir[1];
                    owner->velocity[2] += dir[2];
                    FastNormalize(owner->velocity);
                    ScaleVector(owner->velocity, midSpeed);
                }
                if (g_flServer_game_time - path.startWait > 3) {
stuck:
                    path.stuck = -1;
stop:
                    return 0;
                }
            } else {
                bool blocked = false;
                CEntity* obstacle = 0;
                NavigationObstacle mode = NoObstacle;
                // Direct travel can reach this test without filling the local target.
                if (!ladder && target[2] > owner->origin[2] + 18 && WithinRadiusXY(target, owner->origin, 24)) {
                    Vector3 a, b;
                    a[0] = owner->origin[0];
                    a[1] = owner->origin[1];
                    a[2] = owner->origin[2];
                    b[0] = target[0];
                    b[1] = target[1];
                    b[2] = target[2];
                    a[2] += 2; b[2] += 2;
                    COUNT_TRACE(0x11e5);
                    TRACE(a, b);
                    if (!tr.startSolid && tr.fraction != 1) {
                        blocked = true;
                        mode = JumpClearance;
                        overrideMode = 1;
                    }
                }
                target[2] += 18;
                if (!path.direct && CURRENT.type != CHANGE_BY_POINT_AND_FLY && CURRENT.type != CHANGE_BY_GETTING_UP &&
                    (!path.cursor || PREVIOUS.type != CHANGE_BY_POINT_AND_JUMP) &&
                    (!path.cursor || PREVIOUS.type != CHANGE_BY_POINT_AND_ROCKETJUMP)) {
                    PROBE(0x11f5, origin, target);
                    if (tr.startSolid) {
                        PROBE(0x11f9, owner->origin, origin);
                        if (tr.endPosition[2] > owner->origin[2] + 2) {
                            origin[2] = tr.endPosition[2] - 2;
                            target[2] -= 18 - (origin[2] - owner->origin[2]);
                        } else {
                            origin[2] = owner->origin[2];
                            target[2] -= 18;
                        }
                        if (tr.plane.normal[2] == -1) {
                            if (target[2] < origin[2]) target[2] += 18;
                            if (target[2] > origin[2]) target[2] = origin[2];
                        }
                        PROBE(0x120b, origin, target);
                    }
                    LINE(0x120d);
                    if (tr.fraction != 1) {
                        if (!path.direct && CURRENT.node && CURRENT.node->groundObject) {
                            int type = CURRENT.type;
                            if (type == CHANGE_BY_RPOINT && tr.hitObject != CURRENT.node->groundObject) {
                                CWaypointNode* old = owner->currentWaypoint;
                                owner->currentWaypoint = CURRENT.node;
                                if (CheckBotStandingOnValidWaypoint()) {
                                    owner->currentWaypoint = old;
                                    goto advance;
                                }
                                owner->currentWaypoint = old;
                            }
                        }
                        LINE(0x1225);
                        bool ignore = false;
                        if (!path.direct && CURRENT.type != CHANGE_BY_POINT_AND_JUMP &&
                            CURRENT.type != CHANGE_BY_POINT_AND_ROCKETJUMP && ladder && (owner->flags & Grounded)) {
                            Vector3 dir;
                            dir[0] = target[0] - owner->origin[0];
                            dir[1] = target[1] - owner->origin[1];
                            dir[2] = target[2] - owner->origin[2];
                            if (dir[2] - 23 < 0) {
                                dir[2] = 0;
                                FastNormalizeHorizontal(dir);
                                if ((dir[0] * ladderDir[0] + dir[1] * ladderDir[1] + dir[2] * ladderDir[2]) < 0 && fabs(tr.plane.normal[2]) >= 0.7)
                                    ignore = true;
                            }
                        }
                        if (!ignore && (grounded || swimming || !ladder || !(tr.contents & 0x20000000) ||
                                        (tr.plane.normal[0] * ladderDir[0] + tr.plane.normal[1] * ladderDir[1] + tr.plane.normal[2] * ladderDir[2]) >= -0.9) &&
                            ((!path.direct && CURRENT.type != CHANGE_BY_POINT_AND_JUMP &&
                              CURRENT.type != CHANGE_BY_POINT_AND_ROCKETJUMP) ||
                             !WithinRadiusXYZ(origin, tr.endPosition, 20))) {
                            mode = BlockedTrace;
                            obstacle = (CEntity*)tr.hitObject;
                            blocked = true;
                        }
                        if (!blocked && ladder && !grounded && fabs(tr.plane.normal[2]) > 0.7) {
                            mode = LadderBlock;
                            obstacle = (CEntity*)tr.hitObject;
                            blocked = true;
                        }
                    } else {
                        LINE(0x1253);
                        if (!ladder && !owner->inWater && (owner->currentWaypoint->contents & WP_JUMP_PAD)) {
                            Vector3 dir, start, end;
                            dir[0] = target[0] - origin[0];
                            dir[1] = target[1] - origin[1];
                            dir[2] = target[2] - origin[2];
                            float length = Normalize(dir);
                            float distance = 32;
                            if (owner->flags & PartialGround) distance = 16;
                            Offset(start, origin, dir, distance);
                            end[0] = start[0];
                            end[1] = start[1];
                            end[2] = start[2];
                            end[2] -= 54;
                            PROBE(0x1263, start, end);
                            if (tr.fraction == 1) {
                                mode = NearDrop;
                                blocked = true;
                            } else if (length > 128) {
                                Offset(start, origin, dir, length * 0.5);
                                end[0] = start[0];
                                end[1] = start[1];
                                end[2] = start[2];
                                end[2] -= 54;
                                PROBE(0x126f, start, end);
                                if (tr.fraction == 1) { blocked = true; mode = MidpointDrop; }
                            }
                        }
                    }
                }
                LINE(0x127c);
                if (blocked) {
                    if (path.direct || path.count >= 63) { path.stuck = -1; return 0; }
                    if (firstPass && (!obstacle || obstacle == *g_ppServer_entities) &&
                        CheckBotNavigationObstacleAndTrace(origin, mode, overrideMode)) goto advance;
                    CWaypointNode* here = owner->currentWaypoint;
                    CWaypointNode* node = CURRENT.node;
                    switch (mode) {
                    case BlockedTrace:
                        if (!ComputeBotAvoidanceSteering(obstacle, origin, target)) return 0;
                        break;
                    case NearDrop:
                        switch (CURRENT.type) {
                        case CHANGE_BY_RPOINT: goto advance;
                        case CHANGE_BY_ENVPOINT:
                            if (node) {
                                Vector3 delta;
                                Delta(delta, node->origin, origin);
                                if (WithinRadiusXY(node->origin, origin, fabs(delta[2] - 18)) && delta[2] > 32 &&
                                    CURRENT.type == CHANGE_BY_ENVPOINT) {
                                    path.InsertTargetDescriptorAt(path.cursor, here, 0, here->origin,
                                                                  (int)here->groundObject, CHANGE_BY_POINT,
                                                                  DetourTarget | BrakeOnArrival);
                                    CURRENT.position[2] -= 30;
                                    break;
                                }
                            }
                            // Fall through to the next-point visibility test.
                        case CHANGE_BY_POINT:
                            if (path.cursor < path.count - 1 && NEXT.node) {
                                Vector3 dest;
                                LINE(0x12bb);
                                if (NEXT.type == CHANGE_BY_ENVPOINT || NEXT.type == CHANGE_BY_RPOINT) {
                                    GetEnvironmentPoint(NEXT.node, NEXT.subIndex, dest);
                                    dest[2] -= 12;
                                } else {
                                    LINE(0x12c2);
                                    if (NEXT.type != CHANGE_BY_POINT) {
                                        path.stuck = -1;
                                        return 0;
                                    }
                                    dest[0] = NEXT.position[0];
                                    dest[1] = NEXT.position[1];
                                    dest[2] = NEXT.position[2];
                                    dest[2] += 18;
                                }
                                PROBE(0x12cb, origin, dest);
                                if (tr.startSolid) PROBE(0x12cf, owner->origin, dest);
                                if (tr.fraction != 1) { path.stuck = -1; return 0; }
                                LINE(0x12d3);
                                CURRENT.type = CHANGE_BY_RPOINT;
                            } else {
                                LINE(0x12d7);
                                CURRENT.type = CHANGE_BY_RPOINT;
                            }
                            break;
                        }
                        break;
                    case MidpointDrop: break;
                    case LadderBlock: {
                        if (obstacle != *g_ppServer_entities && node) {
                            for (int j = path.cursor; j < path.count; ++j) {
                                LINE(0x12e9);
                                node = path.targets[j].node;
                                if (node != here) break;
                            }
                            if (node == here) { path.stuck = -1; return 0; }
                            Vector3 delta;
                            delta[0] = node->origin[0] - origin[0];
                            delta[1] = node->origin[1] - origin[1];
                            delta[2] = node->origin[2] - origin[2];
                            float radius = Length(delta);
                            bool found = false;
                            for (int i = 0; i < node->envPointCount; ++i) {
                                if (!(node->envFlags[i] & WaypointEnv::SteerCandidate)) continue;
                                Vector3 dest;
                                GetEnvironmentPoint(node, i, dest);
                                if (!WithinRadiusXYZ(dest, origin, radius)) continue;
                                PROBE(0x12fd, origin, dest);
                                if (tr.startSolid) PROBE(0x1301, owner->origin, dest);
                                LINE(0x1303);
                                if (tr.fraction == 1) {
                                while (CURRENT.node != node && path.RemoveTargetDescriptorAt(path.cursor)) {}
                                LINE(0x1309);
                                CURRENT.type = CHANGE_BY_ENVPOINT;
                                CURRENT.subIndex = i;
                                CURRENT.flags &= ~BotMovement::TriggerPoint;
                                while (NEXT.node == node && path.RemoveTargetDescriptorAt(path.cursor + 1)) {}
                                found = true;
                                break;
                                }
                            }
                            if (found) break;
                        }
                        if (!ladder && !swimming) { path.stuck = -1; return 0; }
                        Vector3 dir, angles, forward, right, up, side1, side2, start, end;
                        dir[0] = target[0] - origin[0];
                        dir[1] = target[1] - origin[1];
                        dir[2] = target[2] - origin[2];
                        VectorToPitchYawAngles(dir, angles);
                        AnglesToForwardRightUpVectors(angles, forward, right, up);
                        CopyPosition(side1, right);
                        CopyPosition(side2, right);
                        float draw = g_aFastRandTable256[g_byFastRandIndex++];
                        if ((int)(draw * 10.0) > 5) {
                            side1[0] = -right[0];
                            side1[1] = -right[1];
                            side1[2] = -right[2];
                        } else {
                            side2[0] = -right[0];
                            side2[1] = -right[1];
                            side2[2] = -right[2];
                        }
                        float step = 16;
                        int retried = 0;
                        for (;;) {
                            Offset(start, origin, side1, step);
                            Offset(end, target, side1, step);
                            PROBE(0x1333, start, end);
                            if (!tr.startSolid && tr.fraction == 1) {
                                ScaleVector(owner->velocity, -45.0f / (Length(owner->velocity) + 1));
                                Offset(owner->velocity, owner->velocity, side1, 320);
                                break;
                            }
                            Offset(start, origin, side2, step);
                            Offset(end, target, side2, step);
                            PROBE(0x1340, start, end);
                            if (!tr.startSolid && tr.fraction == 1) {
                                ScaleVector(owner->velocity, -45.0f / (Length(owner->velocity) + 1));
                                Offset(owner->velocity, owner->velocity, side2, 320);
                                break;
                            }
                            if (obstacle == *g_ppServer_entities || retried) { path.stuck = -1; return 0; }
                            step = 32;
                            retried = 1;
                        }
                        break;
                    }
                    case JumpClearance: {
                        Vector3 dir, start, end;
                        Delta(dir, target, origin);
                        float speed = Length(owner->velocity);
                        FastNormalize(dir);
                        if ((dir[0] * owner->velocity[0] + dir[1] * owner->velocity[1] + dir[2] * owner->velocity[2]) <= speed * 0.2) {
                            double maxAirSpeed = g_cvar_pl_maxairspeed.numericValue;
                            if (speed >= maxAirSpeed) { path.stuck = -1; return 0; }
                        }
                        start[0] = origin[0];
                        start[1] = origin[1];
                        start[2] = origin[2];
                        start[2] += 48;
                        end[0] = target[0];
                        end[1] = target[1];
                        end[2] = target[2];
                        end[2] += 48;
                        PROBE(0x1364, start, end);
                        if (tr.startSolid || tr.fraction != 1) { path.stuck = -1; return 0; }
                        PROBE(0x1369, end, target);
                        if (tr.startSolid || tr.fraction != 1) { path.stuck = -1; return 0; }
                        actionButtons |= JumpButton;
                        break;
                    }
                    default: { path.stuck = -1; return 0; }
                    }
                }
            }
        }
advance:
        if (path.cursor >= path.count) {
            path.cursor = path.count;
            path.direct = 1;
        }
        if (path.direct) {
            Vector3 diff;
            diff[0] = mainObjective->point[0] - owner->origin[0];
            diff[1] = mainObjective->point[1] - owner->origin[1];
            diff[2] = mainObjective->point[2] - owner->origin[2];
            diff[0] = fabs(diff[0]) - 10;
            if (diff[0] < 0) diff[0] = 0;
            diff[1] = fabs(diff[1]) - 10;
            if (diff[1] < 0) diff[1] = 0;
            // The original uses the adjusted Y component again here.
            diff[2] = fabs(diff[1]) - 40;
            if (diff[2] < 0) diff[2] = 0;
            if ((diff[0] * diff[0] + diff[1] * diff[1] + diff[2] * diff[2]) < 256) { path.stuck = -1; return 0; }
            goto remaining;
        }
        if (!path.count) return 0;
        if (PrepareBotPathTransitions() > 0) DebugDrawBotNavigationMarkers();
        if (!(motionFlags & Airborne)) {
            int budget = 3, advanced = 0;
            Vector3 previous, recent, ahead, soon, pos;
            previous[0] = owner->origin[0] - owner->velocity[0] * 0.67f;
            previous[1] = owner->origin[1] - owner->velocity[1] * 0.67f;
            previous[2] = owner->origin[2] - owner->velocity[2] * 0.67f;
            recent[0] = owner->origin[0] - owner->velocity[0] * 0.33f;
            recent[1] = owner->origin[1] - owner->velocity[1] * 0.33f;
            recent[2] = owner->origin[2] - owner->velocity[2] * 0.33f;
            Offset(ahead, owner->origin, owner->velocity, 0.67f);
            Offset(soon, owner->origin, owner->velocity, 0.33f);
            for (;;) {
                const int index = path.cursor;
                float radius = 24;
                float down, up;
                if (path.cursor > 0) {
                    bool onGround = false;
                    if (owner->flags & Grounded) onGround = true;
                    bool inWater = false;
                    if (owner->inWater > 0) inWater = true;
                    bool climbing = false;
                    if (owner->flags & OnLadder) climbing = true;
                    if (!onGround && !inWater) {
                        if (climbing && CURRENT.node->poiType != Ladder && PREVIOUS.node->poiType == Ladder) break;
                        down = -64; up = 18;
                    } else {
                        if (!climbing && CURRENT.node->poiType == Ladder && PREVIOUS.node->poiType != Ladder) break;
                        down = -64; up = 18;
                    }
                } else {
                    down = -64; up = 18;
                }
                if (owner->flags & PartialGround) radius = 11;
                CWaypointNode* node = CURRENT.node;
                switch (CURRENT.type) {
                default: {
                    if (path.cursor > 0 && !(owner->flags & Grounded) && (owner->flags & OnLadder) &&
                        node->poiType != Ladder && PREVIOUS.node->poiType == Ladder &&
                        node->origin[2] > PREVIOUS.node->origin[2] && owner->origin[2] < node->origin[2]) break;
                    CWaypointNode* old = owner->currentWaypoint;
                    LINE(0x13d4);
                    owner->currentWaypoint = node;
                    if (CheckBotStandingOnValidWaypoint()) ++path.cursor;
                    else {
                        owner->currentWaypoint = old;
                        if (CURRENT.type == CHANGE_BY_GETTING_UP) actionButtons |= JumpButton;
                    }
                    break;
                }
                case CHANGE_BY_ENVPOINT:
                case CHANGE_BY_GETTING_UP: {
                    if (path.cursor > 0 && !(owner->flags & Grounded) && (owner->flags & OnLadder) &&
                        node->poiType != Ladder && PREVIOUS.node->poiType == Ladder &&
                        node->origin[2] > PREVIOUS.node->origin[2] && owner->origin[2] < node->origin[2]) break;
                    LINE(0x13ef);
                    GetEnvironmentPoint(node, CURRENT.subIndex, pos);
                    if (node->hasWater && node->poiType != Ladder && owner->origin[2] > node->origin[2]) {
                        if (owner->origin[2] < node->waterLevel) pos[2] = owner->origin[2];
                        else pos[2] = node->waterLevel;
                    }
                    pos[2] -= 30;
                    if (path.cursor < path.count - 1 && NEXT.type == CHANGE_BY_ENVPOINT &&
                        node->origin[2] < NEXT.node->origin[2]) up = 15;
                    if (grounded) down = -up;
                    if (ladder) { down = -48; up = 48; }
                    float height;
                    if (WithinRadiusXY(owner->origin, pos, radius)) height = pos[2];
                    else if (WithinRadiusXY(previous, pos, radius * 0.6)) height = previous[2];
                    else if (WithinRadiusXY(recent, pos, radius * 0.8)) height = recent[2];
                    else if ((node->envFlags[CURRENT.subIndex] & WaypointEnv::EdgeMask) &&
                             WithinRadiusXY(soon, pos, radius * 0.8)) {
                        float dz = soon[2] - owner->origin[2];
                        if (dz < up && dz > down) {
                            owner->currentWaypoint = node;
                            ++path.cursor;
                        }
                        break;
                    } else break;
                    float dz = height - owner->origin[2];
                    if (dz < up && dz > down) {
                        owner->currentWaypoint = node;
                        ++path.cursor;
                    }
                    break;
                }
                case CHANGE_BY_POINT: {
                    LINE(0x142e);
                    pos[0] = CURRENT.position[0];
                    pos[1] = CURRENT.position[1];
                    pos[2] = CURRENT.position[2];
                    if (grounded) down = -18;
                    if (ladder) down = -48;
                    float arrivalRadius = 16;
                    if (CURRENT.flags & BrakeOnArrival) arrivalRadius = 10;
                    bool reached = false;
                    if (WithinRadiusXY(owner->origin, pos, arrivalRadius)) {
                        float dz = pos[2] - owner->origin[2];
                        if (dz < up && dz > down) reached = true;
                    } else if (WithinRadiusXY(previous, pos, arrivalRadius)) {
                        float dz = previous[2] - owner->origin[2];
                        if (dz < up && dz > down) reached = true;
                    } else if (WithinRadiusXY(recent, pos, 10)) {
                        float dz = recent[2] - owner->origin[2];
                        if (dz < up && dz > down) reached = true;
                    }
                    if (reached) {
                        if (grounded && (CURRENT.flags & BrakeOnArrival)) {
                            float speed = Normalize(owner->velocity) - 100;
                            if (speed > 0) ScaleVector(owner->velocity, speed);
                        }
                        ++path.cursor;
                    }
                    break;
                }
                case CHANGE_BY_POINT_AND_FLY:
                    if (WithinRadiusXY(owner->origin, CURRENT.position, 40) && !(owner->flags & Grounded)) {
                        ++path.cursor;
                        Vector3 from, to, dir;
                        LINE(0x1464);
                        GetTargetDescriptorPosition(from, &PREVIOUS);
                        LINE(0x1465);
                        GetTargetDescriptorPosition(to, &CURRENT);
                        dir[0] = to[0] - from[0];
                        dir[1] = to[1] - from[1];
                        dir[2] = to[2] - from[2];
                        double gravity = g_cvar_sv_gravity.numericValue;
                        float time = sqrt(2 * dir[2] / gravity);
                        if (time < 0.01) time = 0.01f;
                        dir[2] = 0;
                        float speed;
                        {
                            float length = Length(dir);
                            if (length == 0) speed = 0;
                            else {
                                float inv = 1.0f / length;
                                dir[0] *= inv;
                                dir[1] *= inv;
                                speed = length;
                            }
                        }
                        speed /= time;
                        double cap = g_cvar_pl_maxspeed.numericValue;
                        if (speed > cap) speed = g_cvar_pl_maxspeed.numericValue;
                        Normalize(owner->velocity);
                        owner->velocity[0] = dir[0];
                        owner->velocity[1] = dir[1];
                        ScaleVector(owner->velocity, speed);
                    }
                    break;
                case CHANGE_BY_MGM_LINK:
                    if (path.cursor > 0) {
                        LINE(0x147a);
                        int link = -1;
                        CWaypointNode* dest = CURRENT.node;
                        CWaypointNode* source = PREVIOUS.node;
                        for (int i = 0; i < source->linkCount; ++i) {
                            if (source->links.data[i].target == dest) { link = i; break; }
                        }
                        if (link == -1 || !source->IsWaypointLinkAvailableAtTime(source->neighborCount + link,
                                g_flServer_game_time + 3.0)) { path.stuck = -1; return 0; }
                        int frame = source->links.data[link].frameIndex;
                        if (!dest->groundObject) { path.stuck = -1; return 0; }
                        path.wait = 1;
                        LINE(0x148c);
                        path.startWait = g_flServer_game_time;
                        CSMovedGeomModelObject* mover;
                        if (WithinRadiusXYZ(dest->groundObject->origin, dest->frames.data[frame].origin, 18) &&
                            InsideAngles(dest->groundObject->angles, dest->frames.data[frame].angles, 10)) path.wait = 0;
                        else if ((mover = (CSMovedGeomModelObject*)dest->groundObject) != owner->groundEntity) {
                            if (mover->entityType == Mover::Door && mover->moveState != Mover::MovingDown &&
                                mover->moveState != Mover::Bottom && mover->moveDirection[2] != 0) {
                                path.stuck = -1;
                                return 0;
                            }
                        } else ++path.cursor;
                    }
                    break;
                case CHANGE_BY_MGM_FRAME: {
                    LINE(0x14a3);
                    int frame = -1;
                    CWaypointNode* destination = CURRENT.node;
                    CWaypointNode* source = PREVIOUS.node;
                    for (int i = 0; i < source->frameCount; ++i) {
                        int count = source->frames.data[i].targetCount;
                        if (count <= 0) continue;
                        for (int j = 0; j < count; ++j) {
                            if (source->frames.data[i].targets[j] == destination) { frame = i; break; }
                        }
                    }
                    if (frame == -1) { path.stuck = -1; return 0; }
                    if (!source->groundObject) { path.stuck = -1; return 0; }
                    path.wait = 1;
                    LINE(0x14b5);
                    path.startWait = g_flServer_game_time;
                    if (WithinRadiusXYZ(source->groundObject->origin, source->frames.data[frame].origin, 18) &&
                        WithinRadiusXYZ(source->groundObject->angles, source->frames.data[frame].angles, 10))
                        path.wait = 0;
                    if (owner->groundEntity != source->groundObject) {
                        owner->currentWaypoint = CURRENT.node;
                        LINE(0x14be);
                        if (CheckBotStandingOnValidWaypoint()) { ++path.cursor; path.wait = 0; }
                        else owner->currentWaypoint = source;
                    }
                    break;
                }
                case CHANGE_BY_POINT_AND_ROCKETJUMP:
                    if (!CheckBotCanRocketJump()) { path.stuck = -1; return 0; }
                    // Fall through to normal jump positioning.
                case CHANGE_BY_POINT_AND_JUMP: {
                    LINE(0x14cd);
                    GetTargetDescriptorPosition(pos, &CURRENT);
                    float dz = pos[2] - owner->origin[2];
                    if (dz < 18 && dz > -64 &&
                        (WithinRadiusXY(owner->origin, pos, 32) || WithinRadiusXY(previous, pos, 32) ||
                         WithinRadiusXY(recent, pos, 32) || WithinRadiusXY(ahead, pos, 32) ||
                         WithinRadiusXY(soon, pos, 32))) {
                        if (CURRENT.type == CHANGE_BY_POINT_AND_ROCKETJUMP) controlFlags |= RocketJump;
                        ++path.cursor;
                        if (owner->flags & Grounded) {
                            Vector3 from, to, dir;
                            LINE(0x14dc);
                            GetTargetDescriptorPosition(from, &PREVIOUS);
                            LINE(0x14dd);
                            GetTargetDescriptorPosition(to, &CURRENT);
                            Delta(dir, to, from);
                            dir[2] = 0;
                            FastNormalize(dir);
                            ScaleVector(dir, 320);
                            owner->velocity[0] = dir[0];
                            owner->velocity[1] = dir[1];
                            actionButtons |= JumpButton;
                        }
                    }
                    break;
                }
                }
                CWaypointNode* saved = owner->currentWaypoint;
                if (saved != PREVIOUS.node && saved != CURRENT.node) {
                    owner->currentWaypoint = CURRENT.node;
                    if (!CheckBotStandingOnValidWaypoint()) {
                        if (path.cursor > 0) {
                            owner->currentWaypoint = PREVIOUS.node;
                            if (!CheckBotStandingOnValidWaypoint()) owner->currentWaypoint = saved;
                        } else owner->currentWaypoint = saved;
                    }
                }
                --budget;
                if (path.cursor >= path.count) { path.direct = 1; break; }
                if (index != path.cursor) ++advanced;
                LINE(0x1508);
                int removed = path.PruneFlaggedTargetDescriptors();
                if (budget <= 0 || index - removed == path.cursor) break;
            }
            if (advanced && firstPass) {
                int nextType = CURRENT.type;
                if (nextType == CHANGE_BY_RPOINT || nextType == CHANGE_BY_POINT || nextType == CHANGE_BY_ENVPOINT) {
                    firstPass = false;
                    goto retry;
                }
            }
            if (path.cursor > 0 && PREVIOUS.type == CHANGE_BY_GETTING_UP) actionButtons |= JumpButton;
        } else {
            CWaypointNode* node = CURRENT.node;
            if (node->triggerCount && path.cursor < path.count - 1 && node->triggers[0] &&
                node->triggers[0]->entityType == ENT_JUMP_PAD &&
                WithinRadiusXYZ(owner->origin, node->origin, 250)) {
                Vector3 delta;
                delta[0] = owner->velocity[0] - ((CSJumpPadTriggerObject*)node->triggers[0])->jumpVelocity[0];
                delta[1] = owner->velocity[1] - ((CSJumpPadTriggerObject*)node->triggers[0])->jumpVelocity[1];
                delta[2] = owner->velocity[2] - ((CSJumpPadTriggerObject*)node->triggers[0])->jumpVelocity[2];
                float distance = Length(delta);
                float limit = g_cvar_pl_maxspeed.numericValue * 0.3 + g_cvar_sv_gravity.numericValue * 0.1;
                if (distance < limit)
                    ++path.cursor;
            }
        }
        if (path.cursor >= path.count) path.direct = 1;
remaining:
        return path.count - path.cursor;
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_nBotNav_debug_line);
        throw;
    }
}
