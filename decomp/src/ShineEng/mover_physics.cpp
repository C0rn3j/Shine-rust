#include "physics_mover.h"
#include "entity_geometry.h"

extern "C" double __cdecl sqrt(double);
#pragma intrinsic(sqrt)

void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);
void RotatePointAroundAxisDegrees(float*, const float*, const float*, float);

static inline float VectorLength(const float* v) {
    return (float)sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
}

static inline void NormalizeAxis(const float* v, float* out) {
    float length = VectorLength(v);
    if (!length)
        out[0] = out[1] = out[2] = 0;
    else {
        float scale = 1.0 / length;
        out[0] = v[0] * scale;
        out[1] = v[1] * scale;
        out[2] = v[2] * scale;
    }
}

float WrapAngle360(float);

static inline void VectorAdd(const float* a, const float* b, float* out) {
    out[0] = a[0] + b[0];
    out[1] = a[1] + b[1];
    out[2] = a[2] + b[2];
}

// Constant friction stops a component at zero if it would change sign.
#define APPLY_FRICTION(speed, amount) do { \
    if (speed > 0) { \
        speed -= amount; \
        if (speed < 0) \
            speed = 0; \
    } else { \
        speed += amount; \
        if (speed > 0) \
            speed = 0; \
    } \
} while (0)

void PhysicsMover::ServerPhysicsIntegrateVelocityAndDamping(float dt) {
    float inverseMass = 1 / mass;
    previousVelocity[0] = velocity[0];
    previousVelocity[1] = velocity[1];
    previousVelocity[2] = velocity[2];
    previousAngularVelocity[0] = angularVelocity[0];
    previousAngularVelocity[1] = angularVelocity[1];
    previousAngularVelocity[2] = angularVelocity[2];
    int i;
    if (limitSpeed) {
        float rate = VectorLength(velocity);
        if (rate > maxSpeed * 0.75) {
            float scale = (maxSpeed - rate) * 4 / maxSpeed;
            for (i = 0; i < 3; ++i) {
                velocity[i] += scale * force[i] * inverseMass * dt;
                angularVelocity[i] += inverseMass * torque[i] * dt;
            }
        } else {
            for (i = 0; i < 3; ++i) {
                velocity[i] += inverseMass * force[i] * dt;
                angularVelocity[i] += inverseMass * torque[i] * dt;
            }
        }
    } else {
        for (i = 0; i < 3; ++i) {
            velocity[i] += inverseMass * force[i] * dt;
            angularVelocity[i] += inverseMass * torque[i] * dt;
        }
    }

    switch (linearDampingMode) {
    case 1:
        for (i = 0; i < 3; ++i) {
            APPLY_FRICTION(velocity[i], linearFriction);
        }
        break;
    case 2: {
        float scale = 1 / (1 + (1 - linearDamping) * dt);
        for (i = 0; i < 3; ++i)
            velocity[i] *= scale;
        break;
    }
    case 3:
        for (i = 0; i < 3; ++i)
            velocity[i] *= linearDamping;
        break;
    case 4:
        for (i = 0; i < 3; ++i) {
            velocity[i] *= linearDamping;
            APPLY_FRICTION(velocity[i], linearFriction);
        }
        break;
    case 5: {
        float scale = 1 / (1 + (1 - linearDamping) * dt);
        for (i = 0; i < 3; ++i) {
            velocity[i] *= scale;
            APPLY_FRICTION(velocity[i], linearFriction);
        }
        break;
    }
    }

    switch (angularDampingMode) {
    case 1:
        for (i = 0; i < 3; ++i) {
            APPLY_FRICTION(angularVelocity[i], angularFriction);
        }
        break;
    case 2: {
        float scale = 1 / (1 + (1 - angularDamping) * dt);
        for (i = 0; i < 3; ++i)
            angularVelocity[i] *= scale;
        break;
    }
    case 3:
        for (i = 0; i < 3; ++i) {
            float value = angularVelocity[i];
            angularVelocity[i] = value * angularDamping;
        }
        break;
    case 4:
        for (i = 0; i < 3; ++i) {
            float rate = angularDamping;
            angularVelocity[i] *= rate;
            APPLY_FRICTION(angularVelocity[i], angularFriction);
        }
        break;
    case 5: {
        float scale = 1 / (1 + (1 - angularDamping) * dt);
        for (i = 0; i < 3; ++i) {
            angularVelocity[i] *= scale;
            APPLY_FRICTION(angularVelocity[i], angularFriction);
        }
        break;
    }
    }
}

#undef APPLY_FRICTION

void PhysicsMover::ComputeRotatedEntityVectorsAndAngles(void* data, Vector3* start, Vector3* end,
                                                         float* offset, float*, float angle) {
    if (!data || !end || !start)
        return;

    Vector3 final, src, newUp, base, newRight, up, newForward;
    Vector3 forward, initial, right, axis, dest;
    base[0] = baseAngles[0];
    base[1] = baseAngles[1];
    base[2] = baseAngles[2];
    AnglesToForwardRightUpVectors(baseAngles, forward, right, up);
    AnglesToForwardRightUpVectors(base, newForward, newRight, newUp);
    float next = angle + rotationAngle;
    next = WrapAngle360(next);
    NormalizeAxis(rotationAxis, axis);

    // A zero radius terminates the sphere list.
    const MovementSphere* spheres = (const MovementSphere*)data;
    Vector3* to = end;
    Vector3* from = start;
    for (; spheres->radius; ++to, ++from, ++spheres) {
        src[0] = forward[0] * spheres->center[0] + forward[1] * spheres->center[1] +
                 forward[2] * spheres->center[2];
        src[1] = -(right[0] * spheres->center[0] + right[1] * spheres->center[1] +
                   right[2] * spheres->center[2]);
        src[2] = up[0] * spheres->center[0] + up[1] * spheres->center[1] + up[2] * spheres->center[2];
        RotatePointAroundAxisDegrees(initial, axis, src, rotationAngle);
        VectorAdd(initial, origin, *from);

        // Keep these products separate for VC6 x87 evaluation order.
        float forwardY = newForward[1] * spheres->center[1];
        dest[0] = newForward[0] * spheres->center[0] + forwardY + newForward[2] * spheres->center[2];
        float rightY = newRight[1] * spheres->center[1];
        dest[1] = -(newRight[0] * spheres->center[0] + rightY + newRight[2] * spheres->center[2]);
        float upY = newUp[1] * spheres->center[1];
        float upZ = newUp[2] * spheres->center[2];
        dest[2] = newUp[0] * spheres->center[0] + upY + upZ;
        RotatePointAroundAxisDegrees(final, axis, dest, next);
        VectorAdd(final, origin, dest);
        VectorAdd(dest, offset, *to);
    }
}

void PhysicsMover::ComputeRotatedBasisAndWrapAngles(void* data, float* start, float* end,
                                                     float* offset, float*, float angle, int index) {
    if (!data || !end || !start || index < 0 || index > 64)
        return;

    const float* point = ((MovementSphere*)data)[index].center;
    Vector3 dest, newUp, newRight, newForward, src;
    Vector3 up, right, forward, base, axis;

    // The second basis uses a copy of the same angles. Only the axis angle advances.
    base[0] = baseAngles[0];
    base[1] = baseAngles[1];
    base[2] = baseAngles[2];
    AnglesToForwardRightUpVectors(baseAngles, forward, right, up);
    AnglesToForwardRightUpVectors(base, newForward, newRight, newUp);
    float next = angle + rotationAngle;
    next = WrapAngle360(next);
    NormalizeAxis(rotationAxis, axis);

    float forwardZ = forward[2];
    src[0] = forward[0] * point[0] + forward[1] * point[1] + forwardZ * point[2];
    float rightZ = right[2];
    src[1] = -(right[0] * point[0] + right[1] * point[1] + rightZ * point[2]);
    float upZ = up[2];
    src[2] = up[0] * point[0] + up[1] * point[1] + upZ * point[2];
    RotatePointAroundAxisDegrees(start, axis, src, rotationAngle);
    start[0] += origin[0];
    float startY = start[1];
    start[1] = startY + origin[1];
    start[2] += origin[2];

    // Read the center again after writing the start position.
    const Vector3& center = ((MovementSphere*)data)[index].center;
    dest[0] = newForward[0] * center[0] + newForward[1] * center[1] + newForward[2] * center[2];
    dest[1] = -(newRight[0] * center[0] + newRight[1] * center[1] + newRight[2] * center[2]);
    dest[2] = newUp[0] * center[0] + newUp[1] * center[1] + newUp[2] * center[2];
    RotatePointAroundAxisDegrees(end, axis, dest, next);
    float endX = end[0];
    end[0] = endX + origin[0];
    float endY = end[1];
    end[1] = endY + origin[1];
    float endZ = end[2];
    end[2] = endZ + origin[2];
    VectorAdd(end, offset, end);
}
