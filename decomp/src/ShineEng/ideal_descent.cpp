#include "ideal_classes.h"
#include "entity_client.h"
#include "bot_path.h"
#include "server_trace.h"

extern "C" {
extern NetworkCvar g_cvar_sv_gravity, g_cvar_ai_trace_stats;
extern NetworkCvar g_cvar_pl_maxairspeed, g_cvar_pl_AirAccelerate;
extern unsigned g_aFastSqrtMantissaTable[];
double __cdecl fabs(double);
double __cdecl sqrt(double);
}
extern CReferenceMap g_sBotWaypointGraph;
extern float g_vectorOrigin[3];
void RecordStringAndValueOccurrence(char*, int);

static inline void CopyPoint(float* out, const float* p) {
    out[0] = p[0];
    out[1] = p[1];
    out[2] = p[2];
}

static inline void Subtract(float* out, const float* a, const float* b) {
    out[0] = a[0] - b[0];
    out[1] = a[1] - b[1];
    out[2] = a[2] - b[2];
}

static inline bool WithinRadius(float* a, float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    if (z*z + y*y + x*x > radius*radius) return false;
    return true;
}

static inline bool WithinRadius(float* v, float radius) {
    if (v[0] > radius || v[0] < -radius ||
        v[1] > radius || v[1] < -radius ||
        v[2] > radius || v[2] < -radius) return false;
    float square = v[2]*v[2];
    square += v[1]*v[1];
    square += v[0]*v[0];
    if (square > radius*radius) return false;
    return true;
}

static inline float FastRoot(float square) {
    unsigned bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return *(float*)&bits;
}

bool CIdealWorld::IsBotAirborneOrFalling() {
    if (owner->flags & 0x100200 || owner->inWater > 0) return false;
    float gravity = g_cvar_sv_gravity.numericValue;
    if ((motionFlags & 8) && owner->velocity[2] >= gravity * 0.33) return true;
    if (!path.stuck && !path.direct && path.cursor > 0) {
        unsigned char type = path.targets[path.cursor - 1].type;
        if (type == 7 || type == 4 || type == 9) return true;
    }
    ServerTraceResult trace;
    float mins[3], maxs[3], end[3];
    mins[0] = -16; mins[1] = -16; mins[2] = 0;
    maxs[0] = 16; maxs[1] = 16; maxs[2] = 64;
    CopyPoint(end, owner->origin);
    end[2] -= gravity * 0.1 + 18.0;
    if (g_cvar_ai_trace_stats.integerValue)
        RecordStringAndValueOccurrence("F:\\prejects\\shine2\\ShineDll\\Engine\\Server\\Game\\GameObjects\\Bots\\Bot_AI_Objects\\Ideal_AI_World.cpp", 7275);
    trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(
        owner->origin, mins, maxs, end, owner, 0x2010103, 0);
    if (trace.startSolid || trace.allSolid) return false;
    if (trace.fraction == 1) return true;
    if ((trace.fraction > 0.5 && WithinRadius(owner->velocity, g_vectorOrigin, gravity * 0.33 + 320.0)) ||
        trace.plane.normal[2] > 0.75) return true;
    return false;
}

void CIdealWorld::UpdateBotPredictedWaypoint() {
    if (!(motionFlags & 8)) predictedWaypoint = 0;
    float point[3], velocity[3];
    velocity[0] = owner->velocity[0];
    velocity[1] = owner->velocity[1];
    velocity[2] = g_cvar_sv_gravity.numericValue * 0.05 + owner->velocity[2];
    point[0] = owner->origin[0] + velocity[0] * 0.1f;
    point[1] = owner->origin[1] + velocity[1] * 0.1f;
    point[2] = owner->origin[2] + velocity[2] * 0.1f;
    point[2] += 30;
    predictedWaypoint = g_sBotWaypointGraph.SearchIdealWaypointGraph(
        point, owner->currentWaypoint, 0, &owner->waypointEnvironment, 0);
}

bool CIdealWorld::PredictBotDescentAtHeight(float* point, float z, float* seconds) {
    if (owner->velocity[2] < 0 && owner->origin[2] < z) return false;
    float time = 0;
    float vz = owner->velocity[2];
    float gravity = g_cvar_sv_gravity.numericValue;
    if (vz > 0) {
        time = vz / gravity;
        if (time < 0) time = 0;
    }
    float height = 0;
    if (time > 0) {
        float change = time;
        change *= gravity;
        height = (vz - change * 0.5) * time;
    }
    height += owner->origin[2];
    if (height < z) return false;
    height -= z;
    float fall = sqrt((height + height) / gravity);
    time += fall;
    float displacement[3];
    CopyPoint(displacement, owner->velocity);
    displacement[0] *= time;
    displacement[1] *= time;
    point[0] = owner->origin[0] + displacement[0];
    point[1] = owner->origin[1] + displacement[1];
    point[2] = z;
    if (seconds) *seconds = time;
    return true;
}

bool CIdealWorld::ApplyBotArrivalBraking() {
    if (!owner) goto fail;
    if (!mainObjective) goto brake;
    {
        if (!(owner->flags & 0x200)) goto fail;
        float delta[3], position[3], target[3];
        CopyPoint(position, owner->origin);
        position[2] += 18;
        switch (mainObjective->moveTo) {
        case 0:
        case 1: goto fail;
        case 2:
            if (mainObjective->waypoint) {
                CopyPoint(target, ((CWaypointNode*)mainObjective->waypoint)->origin);
                if (!WithinRadius(target, position, 50)) goto fail;
            }
            break;
        case 3:
            if (mainObjective->carrying) {
                CopyPoint(target, ((CEntity*)mainObjective->carrying)->origin);
                if (!WithinRadius(target, position, 50)) goto fail;
            }
            break;
        case 4:
            mainObjective->ValidateEnemy();
            if (mainObjective->enemy) {
                CopyPoint(target, ((CEntity*)mainObjective->enemy)->origin);
                if (!WithinRadius(target, position, 50)) goto fail;
            }
            break;
        case 5:
            if (mainObjective->defended) {
                CopyPoint(target, ((CEntity*)mainObjective->defended)->origin);
                if (!WithinRadius(target, position, 50)) goto fail;
            }
            break;
        case 6:
            mainObjective->ValidateItem();
            if (mainObjective->item) {
                CopyPoint(target, ((CEntity*)mainObjective->item)->origin);
                Subtract(delta, target, position);
                if (delta[2] < -30) delta[2] += 30;
                else if (delta[2] > 30) delta[2] -= 30;
                else delta[2] = 0;
                if (!WithinRadius(delta, 16)) goto fail;
            }
            break;
        default: goto fail;
        }
    }
brake:
    {
        float* v = owner->velocity;
        union { unsigned bits; float speed; } length;
        length.speed = v[0]*v[0] + v[1]*v[1] + v[2]*v[2];
        if (length.bits) {
            unsigned bits = length.bits;
            length.bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
                          ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
            if (length.speed > 120) {
                float scale = (length.speed - 120) / length.speed;
                v[0] *= scale;
                v[1] *= scale;
                v[2] *= scale;
                return true;
            }
        }
        owner->velocity[0] = owner->velocity[1] = owner->velocity[2] = 0;
        return true;
    }
fail:
    return false;
}

bool CIdealWorld::CheckBotCanLandOnWaypoint(CWaypointNode* node) {
    if (!node) return false;
    float target[3], predicted[3], delta[3];
    float z = node->origin[2] - 30 - 18;
    float time = 0;
    float x = owner->velocity[0], y = owner->velocity[1];
    float speed = FastRoot(y*y + x*x);
    if (!PredictBotDescentAtHeight(predicted, z, &time)) return false;
    float travel = speed * time;
    if (speed < g_cvar_pl_maxairspeed.numericValue * 0.9)
        travel = g_cvar_pl_maxairspeed.numericValue * time * 0.9;
    float acceleration = (time - 0.1) * g_cvar_pl_AirAccelerate.numericValue * 120.0;
    float error = acceleration * time * 0.5;
    if (error < 0) error = 0;
    if (time < 2) error += (2 - time) * 50;
    error = error + node->radius + 32;
    if (!node->groundObject) CopyPoint(target, node->center);
    else CopyPoint(target, node->origin);
    Subtract(delta, target, predicted);
    delta[2] -= 30;
    if (!WithinRadius(delta, error)) return false;
    delta[0] = target[0] - owner->origin[0];
    delta[1] = target[1] - owner->origin[1];
    delta[2] = 0;
    travel = travel + node->radius + 32;
    if (!WithinRadius(delta, travel)) return false;
    return true;
}
