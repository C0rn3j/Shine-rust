#include "client_entity_media.h"

static inline void CopyVector(const float* in, float* out) {
    out[0] = in[0];
    out[1] = in[1];
    out[2] = in[2];
}

static inline void Advance(const float* base, float distance, const float* dir, float* out) {
    out[0] = base[0] + distance * dir[0];
    out[1] = base[1] + distance * dir[1];
    out[2] = base[2] + distance * dir[2];
}

extern "C" {
double __cdecl sin(double);
extern float g_previousGameTime;
}

static inline float CvarValue(NetworkCvar& var) { return var.numericValue; }

static inline void ClampOffsets(float* origin, float* limit) {
    for (int i = 0; i < 3; ++i) {
        if (origin[i] > limit[i]) origin[i] = limit[i];
        else if (origin[i] < -limit[i]) origin[i] = -limit[i];
    }
}

static inline float ReadValue(volatile NetworkCvar& v) { return v.numericValue; }

static inline float Dot(const float* a, const float* b) {
    return a[0]*b[0] + a[1]*b[1] + a[2]*b[2];
}

static inline float Normalize(const float* in, float* out) {
    float length = (float)sqrt(Dot(in, in));
    if (length == 0) {
        out[0] = out[1] = out[2] = 0;
        return 0;
    }
    float scale = 1.0 / length;
    out[0] = in[0] * scale;
    out[1] = in[1] * scale;
    out[2] = in[2] * scale;
    return length;
}

static inline void Add(float* a, const float* b) {
    a[0] += b[0];
    a[1] += b[1];
    a[2] += b[2];
}

static inline void Subtract(const float* a, const float* b, float* out) {
    out[0] = a[0] - b[0];
    out[1] = a[1] - b[1];
    out[2] = a[2] - b[2];
}

#define DOT(a, b) ((a)[0] * (b)[0] + (a)[1] * (b)[1] + (a)[2] * (b)[2])
#define COPY_VECTOR(src, dest) do { \
    (dest)[0] = (src)[0]; \
    (dest)[1] = (src)[1]; \
    (dest)[2] = (src)[2]; \
} while (0)

void ClientEntityMedia::ClientCalculateViewWeaponTransform(float* origin, float* angles) {
    CopyVector(g_viewFrame.origin, origin);
    CopyVector(g_viewFrame.angles, angles);
    float speed = (bobSide & 1) ? -bobSpeed : bobSpeed;
    if (g_sClient_predicted_ps.stats[2] == 5) speed *= 0.25;
    angles[2] += speed * bobSin * 0.005;
    angles[1] += speed * bobSin * 0.01;
    angles[0] += bobSin * bobSpeed * 0.005;

    float dt = g_flClient_game_time - g_previousGameTime;
    float shift[3], limit[3];
    limit[0] = 8;
    limit[1] = 8;
    limit[2] = 16;
    if (!(teleported | nextTeleported) && g_sClient_predicted_ps.stats[2] == 5)
        limit[2] = 4;
    RenderEffectParams& spring = g_clientRuntime.fifth;
    ClampOffsets(spring.v50, limit);
    spring.v1c[0] = spring.v1c[1] = spring.v1c[2] = ReadValue(g_cvar_v_mViewKolbasa_aphases_accel) + 1;
    spring.v5c[0] = spring.v5c[1] = spring.v5c[2] = CvarValue(g_cvar_v_mViewKolbasa_avel_accel) - 1.5;
    spring.v38[0] = spring.v38[1] = spring.v38[2] = ReadValue(g_cvar_v_mViewKolbasa_aconst_deccel);
    // VC6 interleaves the rounded coefficient copies with the two clears.
    spring.v44[1] = spring.v44[2] = (float)(CvarValue(g_cvar_v_mViewKolbasa_a_deccel) + 1);
    spring.v04[0] = spring.v04[1] = spring.v04[2] = 0;
    spring.v10[0] = spring.v10[1] = spring.v10[2] = 0;
    spring.v44[0] = spring.v44[1];
    if (spring.v50[2] > 0) spring.v44[2] += 5.5;
    spring.StepViewWeaponBobOrSpring(dt);

    shift[0] = 0.02f;
    shift[1] = 0.02f;
    shift[2] = 0.02f;
    for (int i = 0; i < 3; ++i) {
        if (spring.v50[i] > shift[i]) {
            spring.v50[i] -= shift[i];
            if (spring.v50[i] < 0) spring.v50[i] = 0;
        } else if (spring.v50[i] < -shift[i]) {
            spring.v50[i] = (float)(spring.v50[i] + shift[i]);
            if (spring.v50[i] > 0) spring.v50[i] = 0;
        } else spring.v50[i] = 0;
    }
    float offset[3];
    CopyVector(spring.v50, offset);
    ClampOffsets(offset, limit);
    origin[0] += offset[0];
    origin[1] += offset[1];
    origin[2] += offset[2];
    double amplitude = (bobSpeed + 40);
    double wave = sin(((volatile ClientEntityMedia*)this)->time);
    angles[2] += amplitude * wave * 0.01;
    angles[1] += amplitude * wave * 0.01;
    angles[0] += amplitude * wave * 0.01;
}

void ClientEntityMedia::ClientQueueFirstPersonWeaponModel(EffectPlayer* ps) {
    if (ps->moveType == 5 || ps->moveType == 3 || thirdPerson || !g_cvar_v_DrawGun.integerValue)
        return;
    EffectObject* gun = view;
    float offset;
    if (g_cvar_v_fov.numericValue > 90)
        offset = (g_cvar_v_fov.numericValue - 90) * -0.2;
    else
        offset = 0;
    ((ClientEffects*)this)->ClientInitializeWeaponMediaEntry(ps->stats[2]);
    float angles[3], right[3];
    EffectPose* pose = &gun->pose;
    ClientCalculateViewWeaponTransform(pose->origin, angles);
    Advance(pose->origin, g_cvar_v_Gun_X.numericValue, g_viewFrame.axis[0], pose->origin);
    Advance(pose->origin, g_cvar_v_Gun_Y.numericValue, g_viewFrame.axis[1], pose->origin);
    Advance(pose->origin, g_cvar_v_Gun_Z.numericValue + offset, g_viewFrame.axis[2], pose->origin);
    AnglesToForwardRightUpVectors(angles, pose->axis[0], right, pose->axis[2]);
    // The first two float casts affect VC6 scheduling of the final thiscall.
    pose->axis[1][0] = (float)(g_vectorOrigin[0] - right[0]);
    pose->axis[1][1] = (float)(g_vectorOrigin[1] - right[1]);
    pose->axis[1][2] = g_vectorOrigin[2] - right[2];
    CopyVector(angles, gun->renderAngles);
    gun->flags = 0x4000800;
    ((ClientEffects*)this)->ClientQueueWeaponModelAndEffect(gun, ps, predicted);
}

void ClientEntityMedia::ApplyFirstPersonViewOffsets() {
    if (snap->player.stats[0] <= 0 || snap->player.movementType == 5) {
        g_viewFrame.origin[2] += predictedState.viewHeight;
        return;
    }
    Add(g_viewFrame.angles, damageAngles);
    if (damageTime) {
        float kick = time - damageTime;
        if (kick < 0.1) {
            kick /= 0.1;
            g_viewFrame.angles[0] += kick * damagePitch;
            g_viewFrame.angles[2] += kick * damageRoll;
        } else {
            kick = 1.0 - (kick - 0.1) / 0.4;
            if (kick > 0) {
                g_viewFrame.angles[0] += kick * damagePitch;
                g_viewFrame.angles[2] += kick * damageRoll;
            }
        }
    }
    float velocity[3];
    CopyVector(predictedState.velocity, velocity);
    g_viewFrame.angles[0] += DOT(velocity, g_viewFrame.axis[0]) * CvarValue(g_cvar_v_RunPitch);
    g_viewFrame.angles[2] -= DOT(velocity, g_viewFrame.axis[1]) * CvarValue(g_cvar_v_RunRoll);
    float speed = bobSpeed > 200 ? bobSpeed : 200;
    float bob = CvarValue(g_cvar_v_BobPitch) * bobSin * speed;
    if (predictedState.movementFlags & 1) bob *= 3;
    g_viewFrame.angles[0] += bob;
    bob = CvarValue(g_cvar_v_BobRoll) * bobSin * speed;
    if (predictedState.movementFlags & 1) bob *= 3;
    if (bobSide & 1) bob = -bob;
    g_viewFrame.angles[2] += bob;
    g_viewFrame.origin[2] += predictedState.viewHeight;
    // The original truncates to whole seconds before the 0.1 second test.
    int elapsed = (int)(time - landTime);
    if (elapsed < 0.1)
        g_viewFrame.origin[2] -= (0.1 - elapsed) * landChange / 0.1;
    bob = CvarValue(g_cvar_v_BobUp) * bobSin * bobSpeed;
    if (bob > 6) bob = 6;
    g_viewFrame.origin[2] += bob;

    RenderEffectParams& spring = g_clientRuntime.fourth;
    float dt = g_flClient_game_time - g_previousGameTime;
    float delta[3], predictedOrigin[3], direction[3];
    delta[0] = 0;
    delta[1] = 0;
    delta[2] = 0;
    if (!(teleported | nextTeleported)) {
        Advance(g_entityMedia.previousOrigin, dt, g_entityMedia.previousVelocity, predictedOrigin);
        if (g_sClient_predicted_ps.groundObject != 1023) {
            float before = g_previousGameTime, after = g_flClient_game_time;
            EffectObject* ground = ClientGetOrCreateObjectByNumber(g_sClient_predicted_ps.groundObject);
            if (ground->kind == 8) {
                float start[3], end[3], shift[3];
                ((ClientEffects*)this)->ClientEvaluateTrajectory(&ground->trajectory, before, start);
                ((ClientEffects*)this)->ClientEvaluateTrajectory(&ground->trajectory, after, end);
                shift[0] = end[0] - start[0];
                shift[1] = end[1] - start[1];
                shift[2] = end[2] - start[2];
                Add(predictedOrigin, shift);
            }
        }
        COPY_VECTOR(g_sClient_predicted_ps.velocity, g_entityMedia.previousVelocity);
        COPY_VECTOR(g_sClient_predicted_ps.origin, g_entityMedia.previousOrigin);
        Subtract(g_sClient_predicted_ps.origin, predictedOrigin, delta);
        float distance = Normalize(delta, direction);
        if (distance > 0.1) {
            float* travel = predictedOrigin;
            float length = Normalize(g_sClient_predicted_ps.velocity, travel);
            float alignment = DOT(direction, travel);
            if (alignment > 0 && distance < length * dt) {
                alignment -= 1;
                delta[0] *= alignment;
                delta[1] *= alignment;
                delta[2] *= alignment;
            }
        }
        delta[0] *= 0.2;
        delta[1] *= 0.2;
        for (int i = 0; i < 3; ++i) {
            spring.v50[i] -= delta[i];
            if (spring.v50[i] < -32) spring.v50[i] = -32;
            else if (spring.v50[i] > 32) spring.v50[i] = 32;
        }
    } else {
        COPY_VECTOR(g_sClient_predicted_ps.velocity, g_entityMedia.previousVelocity);
        COPY_VECTOR(g_sClient_predicted_ps.origin, g_entityMedia.previousOrigin);
    }
    // Reuse the direction and velocity buffers for the clamps and final offset.
    float* limit = direction;
    limit[0] = 10;
    limit[1] = 10;
    limit[2] = 30;
    ClampOffsets(spring.v50, limit);
    if (spring.v50[2] > 7) {
        spring.v50[2] = 7;
        if (spring.v28[2] > 0) spring.v28[2] *= 0.1;
    }
    spring.v1c[0] = spring.v1c[1] = spring.v1c[2] = CvarValue(g_cvar_v_mViewKolbasa_aphases_accel);
    spring.v5c[0] = spring.v5c[1] = spring.v5c[2] = CvarValue(g_cvar_v_mViewKolbasa_avel_accel);
    spring.v38[0] = spring.v38[1] = spring.v38[2] = CvarValue(g_cvar_v_mViewKolbasa_aconst_deccel);
    spring.v44[2] = CvarValue(g_cvar_v_mViewKolbasa_a_deccel);
    spring.v44[1] = spring.v44[2];
    spring.v04[0] = spring.v04[1] = spring.v04[2] = 0;
    spring.v10[0] = spring.v10[1] = spring.v10[2] = 0;
    spring.v44[0] = spring.v44[1];
    if (spring.v50[2] > 0) spring.v44[2] += 5.5;
    spring.StepViewWeaponBobOrSpring(dt);
    for (int j = 0; j < 3; ++j) {
        float value = spring.v50[j];
        if (value > 0.12) {
            value -= 0.12;
            if (value < 0) value = 0;
        } else if (value < -0.12) {
            value += 0.12;
            if (value > 0) value = 0;
        } else value = 0;
        spring.v50[j] = value;
    }
    float* offset = velocity;
    CopyVector(spring.v50, offset);
    limit[0] = 10;
    limit[1] = 10;
    limit[2] = 25;
    ClampOffsets(offset, limit);
    Add(g_viewFrame.origin, offset);
    Add(g_viewFrame.origin, damageOrigin);
}
