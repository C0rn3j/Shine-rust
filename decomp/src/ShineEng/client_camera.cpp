#include "client_entity_media.h"

extern "C" {
double __cdecl sin(double);
double __cdecl atan2(double, double);
double __cdecl tan(double);
}

#define PI 3.141592653589793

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

static inline float CvarValue(NetworkCvar& var) { return var.numericValue; }

float g_chaseMins[3] = { -4, -4, -4 };
float g_chaseMaxs[3] = { 4, 4, 4 };

void ClientEntityMedia::ClientCalculateThirdPersonCamera(int mode) {
    float forward[3], right[3], up[3], view[3], focus[3], angles[3];
    ServerTraceResult trace;
    g_viewFrame.origin[2] += predictedState.viewHeight;
    CopyVector(g_viewFrame.angles, angles);
    if (predictedState.stats[0] <= 0 && !mode)
        g_viewFrame.angles[1] = angles[1] = predictedState.stats[8];
    if (angles[0] > 45) angles[0] = 45;
    AnglesToForwardRightUpVectors(angles, forward, 0, 0);
    Advance(g_viewFrame.origin, 512, forward, focus);
    CopyVector(g_viewFrame.origin, view);
    view[2] += 8;
    g_viewFrame.angles[0] *= 0.5;
    AnglesToForwardRightUpVectors(g_viewFrame.angles, forward, right, up);
    float angle = mode ? 0 : CvarValue(g_cvar_v_ThirdPersonAngle);
    double range = mode ? 50 : CvarValue(g_cvar_v_ThirdPersonRange);
    double radians = angle / 180.0f * PI;
    Advance(view, -(range * cos(radians)), forward, view);
    Advance(view, -(range * sin(radians)), right, view);
    trace = ClientTraceWorldAndSnapshotObjects(g_viewFrame.origin, g_chaseMins, g_chaseMaxs,
        view, (int)objects[predictedState.clientEntityIndex], 0x103u, 0);
    if (trace.fraction != 1.0) {
        CopyVector(trace.endPosition, view);
        view[2] += (1.0 - trace.fraction) * 32;
        trace = ClientTraceWorldAndSnapshotObjects(g_viewFrame.origin, g_chaseMins, g_chaseMaxs,
            view, (int)objects[predictedState.clientEntityIndex], 0x103u, 0);
        view[0] = trace.endPosition[0];
        view[1] = trace.endPosition[1];
    } else {
        trace.endPosition[2] = view[2];
    }
    g_viewFrame.origin[0] = view[0];
    g_viewFrame.origin[1] = view[1];
    g_viewFrame.origin[2] = trace.endPosition[2];
    focus[0] -= view[0];
    focus[1] -= view[1];
    focus[2] -= trace.endPosition[2];
    float distance = sqrt(focus[0] * focus[0] + focus[1] * focus[1]);
    if (distance < 1) distance = 1;
    g_viewFrame.angles[0] = -atan2(focus[2], distance) * (180 / PI);
    g_viewFrame.angles[1] -= angle;
}

void ClientEntityMedia::ClientCalculateViewFieldOfView() {
    float x;
    if (predictedState.movementType == 5) {
        x = 90;
    } else {
        x = customFov > 0 ? customFov : g_cvar_v_fov.numericValue;
        if (x < 1) x = 1;
        else if (x > 160) x = 160;
        float zoom = g_cvar_v_zoomfov.numericValue;
        if (zoom < 1) zoom = 1;
        else if (zoom > 160) zoom = 160;
        if (zoomed) {
            float t = (time - zoomTime) / 0.15;
            if (t > 1.0) x = zoom;
            else x = x + t * (zoom - x);
        } else {
            float t = (time - zoomTime) / 0.15;
            if (t <= 1.0)
                x = zoom + t * (x - zoom);
        }
    }
    float distance = g_viewFrame.width / tan(x * (float)(PI / 360));
    float y = (float)atan2(g_viewFrame.height, distance) * 360 / PI;
    if (g_viewFrame.contents & 0x38) {
        float warp = sin(time * (0.4 * 2 * PI));
        x += warp;
        y -= warp;
    } else if (predictedState.movementType == 5) {
        float warp = 2 * sin(time * (0.6 * 2 * PI));
        x += warp;
        y -= warp;
    }
    g_viewFrame.fovX = x;
    g_viewFrame.fovY = y;
    if (!zoomed)
        sensitivity = 1;
    else
        sensitivity = y / 75.0;
}

extern "C" {
extern float g_afTracker_viewangles[3];
extern NetworkCvar g_cvar_vr_InitTracker, g_cvar_vr_WeaponTracker;
void __fastcall ClientApplyFirstPersonViewOffsets(ClientEntityMedia*);
}

// Keep the separate cvar reads used for the decay numerator and divisor.
static inline float ReadValue(const volatile NetworkCvar& var) { return var.numericValue; }

static inline void ViewAxis(float offset) {
    float right[3];
    AnglesToForwardRightUpVectors(g_viewFrame.angles, g_viewFrame.axis[0], right, g_viewFrame.axis[2]);
    g_viewFrame.axis[1][0] = g_vectorOrigin[0] - right[0];
    g_viewFrame.axis[1][1] = g_vectorOrigin[1] - right[1];
    g_viewFrame.axis[1][2] = g_vectorOrigin[2] - right[2];
    if (offset)
        Advance(g_viewFrame.origin, -offset, g_viewFrame.axis[1], g_viewFrame.origin);
}

void ClientEntityMedia::ClientBuildCameraView(float offset) {
    int third = g_cvar_v_ThirdPerson.integerValue;
    SHINE_GUARD("CClientGame::mfCalcView") {
        thirdPerson = third;
        g_viewFrame.frame = g_nEngine_frame_counter;
        ((ClientEffects*)this)->ClientCalculateCenteredViewport();
        if (predictedState.movementType == 5) {
            CopyVector(predictedState.origin, g_viewFrame.origin);
            CopyVector(predictedState.viewAngles, g_viewFrame.angles);
            ViewAxis(offset);
            ClientCalculateViewFieldOfView();
            return;
        }
        bobSide = (predictedState.bobCycle >> 7) & 1;
        // The game reads the cycle again and uses the original rounded sine step.
        bobSin = fabs(sin((((volatile CPlayerState&)predictedState).bobCycle & 127) * 0.024736950716634433));
        float v[2];
        v[1] = predictedState.velocity[1];
        v[0] = predictedState.velocity[0];
        float speed = sqrt(v[0] * v[0] + v[1] * v[1]);
        bobSpeed = (speed + bobSpeed) * 0.5;
        CopyVector(predictedState.origin, g_viewFrame.origin);
        if (g_cvar_vr_InitTracker.integerValue && g_cvar_vr_WeaponTracker.integerValue)
            CopyVector(g_afTracker_viewangles, g_viewFrame.angles);
        else
            CopyVector(predictedState.viewAngles, g_viewFrame.angles);
        if (g_cvar_cg_ErrorDecay.numericValue > 0) {
            float t = time - errorTime;
            float decay = ReadValue(g_cvar_cg_ErrorDecay);
            float f = (g_cvar_cg_ErrorDecay.numericValue - t) / decay;
            if (f > 0 && f < 1)
                Advance(g_viewFrame.origin, f, errorOrigin, g_viewFrame.origin);
            else
                errorTime = 0;
        }
        if (thirdPerson) {
            ClientCalculateThirdPersonCamera(0);
            g_viewFrame.flags |= 16;
        } else {
            g_viewFrame.flags &= ~16;
            ClientApplyFirstPersonViewOffsets(this);
        }
        ViewAxis(offset);
        g_viewFrame.frameDelta = (float)g_dEngine_frame_delta_sec;
        g_viewFrame.lightStyles = colors;
        g_viewFrame.sceneTime = time;
        g_viewFrame.areaMask = snap->areaMask;
        if (snap->flags & 8) g_viewFrame.flags |= 256;
        else g_viewFrame.flags &= ~256;
        ClientCalculateViewFieldOfView();
    } SHINE_UNGUARD
}
