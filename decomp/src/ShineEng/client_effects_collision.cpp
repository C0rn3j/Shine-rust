#include "client_entity_media.h"

static inline ServerTraceResult TraceEffect(float* start, float* mins, float* maxs, float* end) {
    return ClientTraceWorldAndSnapshotObjects(start, mins, maxs, end,
                                             (int)g_ppClientMoveObjects[0], 0x103u, 0);
}

static inline void Difference(const float* end, const float* start, float* delta) {
    delta[0] = end[0] - start[0];
    delta[1] = end[1] - start[1];
    delta[2] = end[2] - start[2];
}

void EffectObject::UpdateBouncingModelObject() {
    float pos[3], mins[3], maxs[3];
    ServerTraceResult trace;
    mins[0] = mins[1] = mins[2] = -2;
    maxs[0] = maxs[1] = maxs[2] = 2;
    if (trajectory == 1) {
        float remaining = expires - g_clientEffects.time;
        if (remaining < 1)
            pose.origin[2] = base[2] - (1.0 - remaining) * 16;
        ClientQueueObjectUpTo1024(this);
        return;
    }
    g_clientEffects.ClientEvaluateTrajectory(&trajectory, g_clientEffects.time, pos);
    EffectPose* transform = &pose;
    trace = TraceEffect(transform->origin, mins, maxs, pos);
    if (trace.fraction == 1.0) {
        pose.origin[0] = pos[0];
        pose.origin[1] = pos[1];
        pose.origin[2] = pos[2];
        if (effects & 0x8000) {
            float right[3];
            g_clientEffects.ClientEvaluateTrajectory(&angleKind, g_clientEffects.time, renderAngles);
            AnglesToForwardRightUpVectors(renderAngles, transform->axis[0], right, transform->axis[2]);
            transform->axis[1][0] = g_vectorOrigin[0] - right[0];
            transform->axis[1][1] = g_vectorOrigin[1] - right[1];
            transform->axis[1][2] = g_vectorOrigin[2] - right[2];
        }
        ClientQueueObjectUpTo1024(this);
        // The original passes the bit pattern 0x00000001 for the float time.
        ((CCObject*)this)->ClientUpdateTrajectoryTrailEffects(1.40129846e-45f);
        return;
    }
    if (g_clientEffects.time - born > 0.2) {
        g_clientEffects.ClientProjectObjectCollisionMark(this, (EffectTrace*)&trace);
        g_clientEffects.ClientPlayObjectCollisionSound(this, (EffectTrace*)&trace);
    }
    g_entityMedia.ClientReflectObjectTrajectoryOnCollision(this, &trace);
    if (trajectory == 1) {
        base[0] = pose.origin[0];
        base[1] = pose.origin[1];
        base[2] = pose.origin[2];
    }
    ClientQueueObjectUpTo1024(this);
}

void EffectObject::UpdateBouncingRadialEffectObject() {
    float pos[3], direction[3], mins[3], maxs[3];
    float size = (g_clientEffects.time - born) * 8;
    if (size > 8) size = 8;
    else if (size < 0) size = 0;
    mins[0] = mins[1] = mins[2] = -size;
    maxs[0] = maxs[1] = maxs[2] = size;
    g_clientEffects.ClientEvaluateTrajectory(&trajectory, g_clientEffects.time, pos);
    ServerTraceResult trace;
    trace = TraceEffect(pose.origin, mins, maxs, pos);
    if (trace.fraction == 1.0) {
        pose.origin[0] = pos[0];
        pose.origin[1] = pos[1];
        pose.origin[2] = pos[2];
        direction[0] = pos[0] - previous[0];
        direction[1] = pos[1] - previous[1];
        direction[2] = pos[2] - previous[2];
        VectorToPitchYawAngles(direction, renderAngles);
    } else {
        g_entityMedia.ClientAdjustObjectTrajectoryForCollision(this, &trace);
        if (++bounces > 5 || expires < g_clientEffects.time)
            kind = 1;
        if (kind == 1)
            return;
        Difference(base, previous, direction);
        VectorToPitchYawAngles(direction, renderAngles);
    }
    ClientDrawObjectRadialEffect();
}

void EffectObject::UpdateMovingRadialEffectObject() {
    float pos[3], mins[3], maxs[3];
    mins[0] = mins[1] = mins[2] = -1;
    maxs[0] = maxs[1] = maxs[2] = 1;
    g_clientEffects.ClientEvaluateTrajectory(&trajectory, g_flClient_game_time, pos);
    ServerTraceResult trace;
    trace = TraceEffect(pose.origin, mins, maxs, pos);
    if (trace.fraction == 1.0) {
        float direction[3];
        pose.origin[0] = pos[0];
        pose.origin[1] = pos[1];
        pose.origin[2] = pos[2];
        direction[0] = pos[0] - previous[0];
        direction[1] = pos[1] - previous[1];
        direction[2] = pos[2] - previous[2];
        VectorToPitchYawAngles(direction, renderAngles);
        ClientDrawObjectRadialEffect();
        return;
    }
    kind = 1;
}
