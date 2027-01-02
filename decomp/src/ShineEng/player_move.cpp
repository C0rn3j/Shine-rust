#include "player_move.h"
#include "player_stats.h"
#include "player_render_flags.h"
#include "guard.h"
#include "input_buttons.h"

extern "C" {
extern NetworkCvar g_cvar_pl_jump_speed, g_cvar_pl_maxairspeed, g_cvar_pl_maxspeed;
extern NetworkCvar g_cvar_pl_Friction, g_cvar_pl_StopSpeed, g_cvar_pl_DuckScale, g_cvar_pl_SwimScale;
extern NetworkCvar g_cvar_pl_maxladderspeed, g_cvar_pl_maxladder_h_speed, g_cvar_sv_laddercontrol;
extern NetworkCvar g_cvar_pl_Accelerate, g_cvar_pl_AirAccelerate, g_cvar_pl_WaterAccelerate;
extern NetworkCvar g_cvar_pl_FlyAccelerate, g_cvar_pl_waterjump_factor;
extern NetworkCvar g_cvar_VirtuSphere, g_cvar_VirtuSphere_go_forward;
extern NetworkCvar g_cvar_VirtuSphere_smooth_move, g_cvar_pl_smooth_move;
extern NetworkCvar g_cvar_pl_WaterFriction, g_cvar_pl_FlightFriction;
int __cdecl abs(int);
extern float g_playerHullMins[3], g_playerHullMaxs[3];
extern int g_nBotHullRadius, g_nBotHullMinZ, g_nPlayer_move_step_counter;
extern float g_flTestBrushBestDepth;
extern unsigned g_aFastSqrtMantissaTable[];
extern ShineCollisionPlane* g_pTestBrushBestPlane;
void __cdecl StatusPrintToLocalConsole(char*, ...);
double __cdecl sqrt(double);
double __cdecl fabs(double);
void* __cdecl memset(void*, int, unsigned);
}

extern Vector3 g_vectorOrigin;
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

enum {
    PM_NOCLIP = 1, PM_SPECTATOR, PM_DEAD, PM_FREEZE, PM_INTERMISSION,
    PMF_DUCKED = 1, PMF_JUMP_HELD = 2, PMF_BACKWARDS_JUMP = 8, PMF_BACKWARDS_RUN = 16,
    PMF_TIME_LAND = 32, PMF_TIME_KNOCKBACK = 64, PMF_TIME_WATERJUMP = 256,
    PMF_TIMED = PMF_TIME_LAND | PMF_TIME_KNOCKBACK | PMF_TIME_WATERJUMP,
    PMF_RESPAWNED = 512, PMF_GRAPPLE_PULL = 2048,
    NO_GROUND = 1023, WATER_MASK = 0x38
};

#define Dot3(a, b) ((a)[0]*(b)[0] + (a)[1]*(b)[1] + (a)[2]*(b)[2])
#define Copy3(a, b) do { (b)[0] = (a)[0]; (b)[1] = (a)[1]; (b)[2] = (a)[2]; } while (0)

static inline void Scale3(const float* v, float scale, float* out) {
    out[0] = v[0] * scale;
    out[1] = v[1] * scale;
    out[2] = v[2] * scale;
}

static inline float Length3(const float* v) {
    return (float)sqrt(Dot3(v, v));
}

static inline float Normalize3(float* v) {
    float length = Length3(v);
    if (length)
        Scale3(v, 1.0f / length, v);
    return length;
}

static inline void NormalizeTo(const float* v, float* out) {
    float length = Length3(v);
    if (!length)
        out[0] = out[1] = out[2] = 0;
    else
        Scale3(v, (float)(1.0 / length), out);
}

#define FaceForward(angles, dir) do {                            \
    Vector3 look;                                                \
    AnglesToForwardRightUpVectors(angles, look, 0, 0);           \
    look[2] = (dir)[2];                                         \
    float length = Length3(look);                               \
    if (!length)                                                \
        (dir)[0] = (dir)[1] = (dir)[2] = 0;                    \
    else {                                                      \
        float inverse = 1.0 / length;                           \
        Scale3(look, inverse, dir);                             \
    }                                                           \
} while (0)

static inline float Value(const NetworkCvar& var) { return var.numericValue; }

static inline void AddScaled(const float* a, float scale, const float* b, float* out) {
    out[0] = a[0] + scale*b[0];
    out[1] = a[1] + scale*b[1];
    out[2] = a[2] + scale*b[2];
}

int CPlayerMoveLocals::PlayerTryGroundJump() {
    CPlayerState* ps = pm->ps;
    if (ps->movementFlags & PMF_RESPAWNED)
        return 0;
    if (!(pm->cmd.buttons & BUTTON_JUMP))
        return 0;
    if (ps->movementFlags & PMF_JUMP_HELD) {
        pm->cmd.up = 0;
        SignedCommandButtons(&pm->cmd) &= ~BUTTON_JUMP;
        return 0;
    }
    groundPlane = 0;
    walking = 0;
    ps->groundObject = NO_GROUND;
    ps->movementFlags |= PMF_JUMP_HELD;
    ps->velocity[2] += g_cvar_pl_jump_speed.numericValue;
    AddPlayerMoveEvent(0x44, 0);
    if (pm->cmd.forward >= 0)
        ps->movementFlags &= ~PMF_BACKWARDS_JUMP;
    else
        ps->movementFlags |= PMF_BACKWARDS_JUMP;
    return 1;
}

int CPlayerMoveLocals::CheckPlayerJumpInput() {
    if (pm->ps->movementTime)
        return 0;
    if (!(pm->ps->movementFlags & PMF_RESPAWNED) && (pm->cmd.buttons & BUTTON_JUMP)) {
        if (pm->ps->movementFlags & PMF_JUMP_HELD) {
            pm->cmd.up = 0;
            SignedCommandButtons(&pm->cmd) &= ~BUTTON_JUMP;
        } else {
            if (pm->ps->groundObject != NO_GROUND) {
                groundPlane = 0;
                pm->ps->groundObject = NO_GROUND;
                float impulse = g_cvar_pl_jump_speed.numericValue * 0.5;
                pm->ps->velocity[2] += impulse;
                return 1;
            }
            groundPlane = 0;
            pm->ps->groundObject = NO_GROUND;
            float level = (float)pm->waterLevel;
            pm->ps->velocity[2] += g_cvar_pl_waterjump_factor.numericValue * frameTime *
                g_cvar_pl_jump_speed.numericValue * level * level;
        }
    }
    if (pm->waterLevel != 2)
        return 0;
    Vector3 spot, flat;
    flat[0] = forward[0];
    flat[1] = forward[1];
    flat[2] = 0;
    Normalize3(flat);
    AddScaled(pm->ps->origin, 30, flat, spot);
    spot[2] += 4;
    if (!(pm->pointContents(spot) & 1))
        return 0;
    spot[2] += 16;
    if (pm->pointContents(spot))
        return 0;
    Scale3(forward, 200, pm->ps->velocity);
    pm->ps->velocity[2] += g_cvar_pl_jump_speed.numericValue;
    pm->ps->movementFlags |= PMF_TIME_WATERJUMP;
    pm->ps->movementTime = 2;
    return 1;
}

void CPlayerMoveLocals::StepPlayerSlideAndGravityDecay() {
    PlayerStepSlideMove(1);
    pm->ps->velocity[2] -= pm->ps->gravity * frameTime;
    if (pm->ps->velocity[2] < 0) {
        pm->ps->movementFlags &= ~PMF_TIMED;
        pm->ps->movementTime = 0;
    }
}

static inline float NormalizeWish(float* v) {
    float length = Length3(v);
    if (!length)
        return 0;
    Scale3(v, 1.0f / length, v);
    return length;
}

// The original VirtuSphere paths set only X and Y before using wish[2].
// The idle ladder path also leaves Z untouched.
void CPlayerMoveLocals::PlayerFlyOrWaterMove() {
    Vector3 dir, wish;
    UpdatePlayerWishMovementVectors();
    if (CheckPlayerJumpInput()) {
        StepPlayerSlideAndGravityDecay();
        return;
    }
    PlayerApplyMovementFriction();
    float scale = PlayerCalculateCommandScale(&pm->cmd);
    if (!scale) {
        wish[0] = 0;
        wish[1] = 0;
        if (!onLadder)
            wish[2] = -(pm->ps->gravity * 0.075);
    } else {
        if (g_cvar_VirtuSphere.integerValue) {
            wish[0] = pm->cmd.forward;
            wish[1] = pm->cmd.right;
        } else {
            for (int i = 0; i < 3; ++i)
                wish[i] = scale * (forward[i] * pm->cmd.forward + right[i] * pm->cmd.right);
        }
        wish[2] += scale * pm->cmd.up;
        if (wish[2] > 0 && pm->waterLevel < 3)
            wish[2] *= (float)pm->waterLevel * 0.2;
    }
    Copy3(wish, dir);
    float speed = NormalizeWish(dir);
    if (g_cvar_VirtuSphere_go_forward.integerValue)
        FaceForward(pm->ps->viewAngles, dir);
    if (speed > pm->ps->speed * g_cvar_pl_SwimScale.numericValue)
        speed = pm->ps->speed * g_cvar_pl_SwimScale.numericValue;
    PlayerAccelerateWishVelocity(dir, speed, Value(g_cvar_pl_WaterAccelerate));
    if (groundPlane && Dot3(pm->ps->velocity, groundTrace.plane.normal) < 0)
        ClipVelocityVector(pm->ps->velocity, groundTrace.plane.normal, pm->ps->velocity, 1.001f);
    PlayerSlideMoveWithGravity(0);
}

void CPlayerMoveLocals::PlayerSpectatorOrNoclipMove() {
    Vector3 dir, wish;
    PlayerApplyMovementFriction();
    float scale = PlayerCalculateCommandScale(&pm->cmd);
    if (!scale) {
        wish[0] = 0;
        wish[1] = 0;
        wish[2] = 0;
    } else {
        if (g_cvar_VirtuSphere.integerValue) {
            wish[0] = pm->cmd.forward;
            wish[1] = pm->cmd.right;
        } else {
            for (int i = 0; i < 3; ++i)
                wish[i] = scale * (forward[i] * pm->cmd.forward + right[i] * pm->cmd.right);
        }
        wish[2] += scale * pm->cmd.up;
    }
    Copy3(wish, dir);
    float speed = NormalizeWish(dir);
    if (g_cvar_VirtuSphere_go_forward.integerValue)
        FaceForward(pm->ps->viewAngles, dir);
    PlayerAccelerateWishVelocity(dir, speed, Value(g_cvar_pl_FlyAccelerate));
    PlayerStepSlideMove(0);
}

void CPlayerMoveLocals::PlayerAirMove() {
    CUserCmd cmd;
    Vector3 dir, wish;
    PlayerApplyMovementFriction();
    float f = pm->cmd.forward, s = pm->cmd.right;
    cmd = pm->cmd;
    float scale = PlayerCalculateCommandScale(&cmd);
    UpdatePlayerLegAnimDirection();
    if (!onLadder) {
        forward[2] = 0;
        right[2] = 0;
        Normalize3(forward);
        Normalize3(right);
    }
    if (g_cvar_VirtuSphere.integerValue) {
        wish[0] = f;
        wish[1] = s;
    } else {
        for (int i = 0; i < 3; ++i)
            wish[i] = forward[i] * f + right[i] * s;
    }
    if (onLadder)
        wish[2] += pm->cmd.up;
    if (onLadder && groundPlane && wish[2] < 0)
        wish[2] = 0;
    Copy3(wish, dir);
    float speed = NormalizeWish(dir) * scale;
    if (g_cvar_VirtuSphere_go_forward.integerValue)
        FaceForward(pm->ps->viewAngles, dir);
    if (!onLadder) {
        PlayerAccelerateAirVelocity(dir, speed);
    } else {
        PlayerAccelerateWishVelocity(dir, speed, Value(g_cvar_pl_Accelerate));
        float length = Length3(pm->ps->velocity);
        if (length > Value(g_cvar_pl_maxladderspeed))
            Scale3(pm->ps->velocity, g_cvar_pl_maxladderspeed.numericValue / length, pm->ps->velocity);
        Vector3 horizontal;
        Copy3(pm->ps->velocity, horizontal);
        horizontal[2] = 0;
        length = Length3(horizontal);
        if (length > Value(g_cvar_pl_maxladder_h_speed)) {
            length = g_cvar_pl_maxladder_h_speed.numericValue / length;
            horizontal[0] *= length;
            horizontal[1] *= length;
            pm->ps->velocity[0] = horizontal[0];
            pm->ps->velocity[1] = horizontal[1];
        }
    }
    if (groundPlane)
        ClipVelocityVector(pm->ps->velocity, groundTrace.plane.normal, pm->ps->velocity, 1.001f);
    PlayerStepSlideMove(!onLadder);
}

void CPlayerMoveLocals::UpdatePlayerAirTurnAndStep() {
    Vector3 target, dir;
    Scale3(forward, -16, target);
    target[0] += pm->ps->grapplePoint[0];
    target[1] += pm->ps->grapplePoint[1];
    target[2] += pm->ps->grapplePoint[2];
    dir[0] = target[0] - pm->ps->origin[0];
    dir[1] = target[1] - pm->ps->origin[1];
    dir[2] = target[2] - pm->ps->origin[2];
    float distance = Length3(dir);
    Normalize3(dir);
    if (distance <= 100)
        Scale3(dir, distance * 10, dir);
    else
        Scale3(dir, 800, dir);
    pm->ps->velocity[0] = dir[0];
    pm->ps->velocity[1] = dir[1];
    pm->ps->velocity[2] = dir[2];
    groundPlane = 0;
}

void CPlayerMoveLocals::PlayerWalkMoveCandidate() {
    CUserCmd cmd;
    Vector3 dir, wish;
    if (pm->waterLevel > 2 && Dot3(forward, groundTrace.plane.normal) > 0) {
        PlayerFlyOrWaterMove();
        return;
    }
    if (PlayerTryGroundJump()) {
        if (pm->waterLevel > 1)
            PlayerFlyOrWaterMove();
        else
            PlayerAirMove();
        return;
    }
    PlayerApplyMovementFriction();
    float f = pm->cmd.forward, s = pm->cmd.right;
    cmd = pm->cmd;
    float scale = PlayerCalculateCommandScale(&cmd);
    UpdatePlayerLegAnimDirection();
    if (!onLadder) {
        forward[2] = 0;
        right[2] = 0;
        ClipVelocityVector(forward, groundTrace.plane.normal, forward, 1.001f);
        ClipVelocityVector(right, groundTrace.plane.normal, right, 1.001f);
    }
    Normalize3(forward);
    Normalize3(right);
    if (g_cvar_VirtuSphere.integerValue) {
        wish[0] = f;
        wish[1] = s;
    } else {
        for (int i = 0; i < 3; ++i)
            wish[i] = forward[i] * f + right[i] * s;
    }
    if (onLadder)
        wish[2] += pm->cmd.up;
    Copy3(wish, dir);
    float speed = NormalizeWish(dir) * scale;
    if (g_cvar_pl_maxspeed.numericValue < speed)
        speed = g_cvar_pl_maxspeed.numericValue;
    if (pm->ps->movementFlags & PMF_DUCKED) {
        float duck = pm->ps->speed * g_cvar_pl_DuckScale.numericValue;
        if (speed > duck)
            speed = duck;
    }
    if (pm->waterLevel) {
        float waterScale = pm->waterLevel / 3.0;
        waterScale = 1.0 - (1.0 - g_cvar_pl_SwimScale.numericValue) * waterScale;
        if (speed > pm->ps->speed * waterScale)
            speed = pm->ps->speed * waterScale;
    }
    float accel;
    if ((groundTrace.surface->flags & 2) || (pm->ps->movementFlags & PMF_TIME_KNOCKBACK))
        accel = g_cvar_pl_AirAccelerate.numericValue;
    else
        accel = g_cvar_pl_Accelerate.numericValue;
    if (g_cvar_VirtuSphere_go_forward.integerValue)
        FaceForward(pm->ps->viewAngles, dir);
    PlayerAccelerateWishVelocity(dir, speed, accel);
    if ((groundTrace.surface->flags & 2) || (pm->ps->movementFlags & PMF_TIME_KNOCKBACK))
        pm->ps->velocity[2] -= pm->ps->gravity * frameTime;
    float oldSpeed = Length3(pm->ps->velocity);
    ClipVelocityVector(pm->ps->velocity, groundTrace.plane.normal, pm->ps->velocity, 1.001f);
    Normalize3(pm->ps->velocity);
    Scale3(pm->ps->velocity, oldSpeed, pm->ps->velocity);
    if (pm->ps->velocity[0] || pm->ps->velocity[1])
        PlayerStepSlideMove(0);
}

void CPlayerMoveLocals::ApplyPlayerGroundFriction() {
    if (!walking)
        return;
    float speed = Length3(pm->ps->velocity) - 20;
    if (speed <= 0) {
        pm->ps->velocity[0] = pm->ps->velocity[1] = pm->ps->velocity[2] = 0;
        return;
    }
    Normalize3(pm->ps->velocity);
    Scale3(pm->ps->velocity, speed, pm->ps->velocity);
}

void CPlayerMoveLocals::UpdatePlayerWalkMove() {
    Vector3 dir, wish;
    pm->ps->viewHeight = 55;
    float speed = Length3(pm->ps->velocity);
    if (speed < 1) {
        Copy3(g_vectorOrigin, pm->ps->velocity);
    } else {
        float friction = g_cvar_pl_Friction.numericValue * 1.5;
        float control = speed < Value(g_cvar_pl_StopSpeed) ? g_cvar_pl_StopSpeed.numericValue : speed;
        float newSpeed = speed - control * friction * frameTime;
        if (newSpeed < 0)
            newSpeed = 0;
        Scale3(pm->ps->velocity, newSpeed / speed, pm->ps->velocity);
    }
    float scale = PlayerCalculateCommandScale(&pm->cmd);
    float f = pm->cmd.forward, s = pm->cmd.right;
    if (g_cvar_VirtuSphere.integerValue) {
        wish[0] = f;
        wish[1] = s;
    } else {
        for (int i = 0; i < 3; ++i)
            wish[i] = forward[i] * f + right[i] * s;
    }
    wish[2] += pm->cmd.up;
    Copy3(wish, dir);
    float wishSpeed = NormalizeWish(dir) * scale;
    if (g_cvar_VirtuSphere_go_forward.integerValue)
        FaceForward(pm->ps->viewAngles, dir);
    PlayerAccelerateWishVelocity(dir, wishSpeed, Value(g_cvar_pl_Accelerate));
    AddScaled(pm->ps->origin, frameTime, pm->ps->velocity, pm->ps->origin);
}

void CPlayerMoveLocals::ComputePlayerCrashLandDamage() {
    float distance = pm->ps->origin[2] - previousOrigin[2];
    float velocity = previousVelocity[2];
    float accel = -pm->ps->gravity;
    float a = accel * 0.5f;
    float c = -distance;
    float discriminant = velocity*velocity - 4 * a * c;
    if (discriminant < 0)
        return;
    float time = (-velocity - sqrt(discriminant)) / (2 * a);
    float delta = velocity + time * accel;
    if (pm->ps->movementFlags & PMF_DUCKED)
        delta *= 2;
    if (pm->waterLevel == 3)
        return;
    if (pm->waterLevel == 2)
        delta *= 0.25;
    if (pm->waterLevel == 1)
        delta *= 0.5;
    if (-delta < 1)
        return;
    Vector3 dir, impact;
    impact[0] = previousVelocity[0];
    impact[1] = previousVelocity[1];
    impact[2] = delta;
    NormalizeTo(impact, dir);
    impact[0] *= 0.5;
    impact[1] *= 0.5;
    if (!(groundTrace.surface->flags & 0x1000000)) {
        float factor = fabs(Dot3(dir, groundTrace.plane.normal)) * 0.6 + 0.4;
        float speed = Length3(impact) * factor;
        if (speed > 200)
            AddPlayerMoveEvent(0x35, (int)(speed * 0.1));
    }
}

void CPlayerMoveLocals::SetPlayerAllSolidGroundState() {
    if (pm->debugLevel)
        StatusPrintToLocalConsole("%i:allsolid\n", g_nPlayer_move_step_counter);
    pm->ps->groundObject = NO_GROUND;
    groundPlane = 0;
    walking = 0;
}

void CPlayerMoveLocals::CheckPlayerLiftGroundState() {
    if (pm->ps->groundObject != NO_GROUND) {
        if (pm->debugLevel)
            StatusPrintToLocalConsole("%i:lift\n", g_nPlayer_move_step_counter);
        ServerTraceResult tr;
        Vector3 point;
        point[0] = pm->ps->origin[0];
        point[1] = pm->ps->origin[1];
        point[2] = pm->ps->origin[2] - 64;
        tr = pm->trace(pm->ps->origin, pm->mins, pm->maxs, point,
                       pm->ps->clientEntityIndex, pm->traceMask, 0);
        if (tr.fraction == 1.0) {
            if (pm->cmd.forward >= 0)
                pm->ps->movementFlags &= ~PMF_BACKWARDS_JUMP;
            else
                pm->ps->movementFlags |= PMF_BACKWARDS_JUMP;
        }
    }
    pm->ps->groundObject = NO_GROUND;
    groundPlane = 0;
    walking = onLadder;
}

void CPlayerMoveLocals::PlayerCategorizeGroundTrace() {
    ServerTraceResult tr;
    Vector3 point;
    UpdatePlayerWishMovementVectors();
    point[0] = pm->ps->origin[0];
    point[1] = pm->ps->origin[1];
    point[2] = pm->ps->origin[2] - 0.25;
    groundTrace = tr = pm->trace(pm->ps->origin, pm->mins, pm->maxs, point,
                                 pm->ps->clientEntityIndex, pm->traceMask, 0);
    if (tr.allSolid) {
        SetPlayerAllSolidGroundState();
        return;
    }
    if (tr.fraction == 1.0) {
        CheckPlayerLiftGroundState();
        groundPlane = 0;
        walking = 0;
        return;
    }
    if (pm->ps->velocity[2] > 0 && Dot3(pm->ps->velocity, tr.plane.normal) > 10) {
        if (pm->debugLevel)
            StatusPrintToLocalConsole("%i:kickoff\n", g_nPlayer_move_step_counter);
        if (pm->cmd.forward >= 0)
            pm->ps->movementFlags &= ~PMF_BACKWARDS_JUMP;
        else
            pm->ps->movementFlags |= PMF_BACKWARDS_JUMP;
        pm->ps->groundObject = NO_GROUND;
        groundPlane = 0;
        walking = 0;
        return;
    }
    if (tr.plane.normal[2] < 0.7) {
        if (pm->debugLevel)
            StatusPrintToLocalConsole("%i:steep\n", g_nPlayer_move_step_counter);
        pm->ps->groundObject = NO_GROUND;
        groundPlane = 1;
        walking = 0;
        return;
    }
    groundPlane = 1;
    walking = 1;
    if (pm->ps->movementFlags & PMF_TIME_WATERJUMP) {
        pm->ps->movementFlags &= ~(PMF_TIME_WATERJUMP | PMF_TIME_LAND);
        pm->ps->movementTime = 0;
    }
    if (pm->ps->groundObject == NO_GROUND) {
        if (pm->debugLevel)
            StatusPrintToLocalConsole("%i:Land\n", g_nPlayer_move_step_counter);
        ComputePlayerCrashLandDamage();
        if (previousVelocity[2] < -200) {
            pm->ps->movementFlags |= PMF_TIME_LAND;
            pm->ps->movementTime = 0.25f;
        }
    }
    if (!pm->isClient) {
        if (tr.hitObject) pm->ps->groundObject = ((CEntity*)tr.hitObject)->number;
        else pm->ps->groundObject = NO_GROUND;
    } else {
        if (tr.hitObject) pm->ps->groundObject = *(int*)tr.hitObject;
        else pm->ps->groundObject = NO_GROUND;
    }
    AddPlayerMoveTouchedEntity(pm->ps->groundObject);
}

void CPlayerMoveLocals::CheckPlayerWaterLevel() {
    pm->waterLevel = 0;
    pm->waterType = 0;
    Vector3 point;
    point[0] = pm->ps->origin[0];
    point[1] = pm->ps->origin[1];
    point[2] = pm->ps->origin[2] + 1;
    unsigned contents = pm->pointContents(point);
    if (contents & WATER_MASK) {
        int height = pm->ps->viewHeight;
        pm->waterType = contents;
        pm->waterLevel = 1;
        point[2] = pm->ps->origin[2] + height / 2;
        if (pm->pointContents(point) & WATER_MASK) {
            pm->waterLevel = 2;
            point[2] = pm->ps->origin[2] + height;
            if (pm->pointContents(point) & WATER_MASK)
                pm->waterLevel = 3;
        }
    }
}

void CPlayerMoveLocals::SetPlayerMovementBounds() {
    if (!g_nBotHullRadius && !g_nBotHullMinZ) {
        pm->mins[0] = g_playerHullMins[0];
        pm->mins[1] = g_playerHullMins[1];
        pm->mins[2] = g_playerHullMins[2];
        pm->maxs[0] = g_playerHullMaxs[0];
        pm->maxs[1] = g_playerHullMaxs[1];
    } else {
        int radius = g_nBotHullRadius;
        if (!radius) radius = 16;
        else if (radius < 4) radius = 4;
        else if (radius > 16) radius = 16;
        int minZ = g_nBotHullMinZ;
        if (minZ < -32) minZ = -32;
        else if (minZ > 32) minZ = 32;
        pm->mins[0] = -radius;
        pm->mins[1] = -radius;
        pm->mins[2] = minZ;
        pm->maxs[0] = radius;
        pm->maxs[1] = radius;
    }
    if (pm->ps->movementType == PM_DEAD) {
        pm->maxs[2] = 8;
        pm->ps->viewHeight = 55;
        return;
    }
    if (pm->cmd.up < 0) {
        pm->ps->movementFlags |= PMF_DUCKED;
    } else if (pm->ps->movementFlags & PMF_DUCKED) {
        pm->maxs[2] = g_playerHullMaxs[2];
        ServerTraceResult tr;
        tr = pm->trace(pm->ps->origin, pm->mins, pm->maxs, pm->ps->origin,
                       pm->ps->clientEntityIndex, pm->traceMask, 0);
        if (!tr.allSolid)
            pm->ps->movementFlags &= ~PMF_DUCKED;
    }
    if (pm->ps->movementFlags & PMF_DUCKED) {
        pm->maxs[2] = g_playerHullMaxs[2] * 0.5f;
        pm->ps->viewHeight = 35;
    } else {
        pm->maxs[2] = g_playerHullMaxs[2];
        pm->ps->viewHeight = 55;
    }
}

void CPlayerMoveLocals::UpdatePlayerSpeedAndBobCycle() {
    pm->xySpeed = (float)sqrt(pm->ps->velocity[0]*pm->ps->velocity[0] +
                              pm->ps->velocity[1]*pm->ps->velocity[1]);
    if (pm->ps->groundObject == NO_GROUND)
        return;
    if (!pm->cmd.forward && !pm->cmd.right) {
        if (pm->xySpeed < 5)
            pm->ps->bobCycle = 0;
        return;
    }
    float rate;
    if (pm->ps->movementFlags & PMF_DUCKED)
        rate = 0.5f;
    else if (pm->ps->movementFlags & PMF_BACKWARDS_RUN)
        rate = !(pm->cmd.buttons & BUTTON_WALK) ? 0.4f : 0.3f;
    else
        rate = !(pm->cmd.buttons & BUTTON_WALK) ? 0.4f : 0.3f;
    pm->ps->bobCycle = (int)(pm->ps->bobCycle + rate * (int)(dt * 1000)) & 255;
}

// The four events in this routine track water transitions.
void CPlayerMoveLocals::UpdatePlayerCrouchAndStandEvents() {
    if (!previousWaterLevel && pm->waterLevel)
        AddPlayerMoveEvent(0x30, 0);
    if (previousWaterLevel && !pm->waterLevel)
        AddPlayerMoveEvent(0x33, 0);
    if (previousWaterLevel != 3 && pm->waterLevel == 3)
        AddPlayerMoveEvent(0x32, 0);
    if (previousWaterLevel == 3 && pm->waterLevel != 3)
        AddPlayerMoveEvent(0x31, 0);
}

void CPlayerMoveLocals::UpdatePlayerMoveTimerFlags() {
    if (pm->ps->movementTime) {
        if (dt >= pm->ps->movementTime) {
            pm->ps->movementFlags &= ~PMF_TIMED;
            pm->ps->movementTime = 0;
        } else {
            pm->ps->movementTime -= dt;
        }
    }
}

void CPlayerMoveLocals::ApplyPlayerDeltaViewAngles(CPlayerState* ps, CUserCmd* cmd) {
    if (ps->movementType == PM_INTERMISSION)
        return;
    if (ps->movementType != PM_SPECTATOR && ps->stats[Stat::Health] <= 0)
        return;
    for (int i = 0; i < 3; ++i) {
        short angle = cmd->angles[i] + ps->deltaAngles[i];
        if (i == 0) {
            if (angle > 16000) {
                ps->deltaAngles[i] = 16000 - cmd->angles[i];
                angle = 16000;
            } else if (angle < -16000) {
                ps->deltaAngles[i] = -16000 - cmd->angles[i];
                angle = -16000;
            }
        }
        ps->viewAngles[i] = angle * (360.0 / 65536);
    }
}

void CPlayerMoveLocals::ExecutePlayerMoveStep(CPlayerMove* move) {
    pm = move;
    ++g_nPlayer_move_step_counter;
    pm->touchCount = 0;
    pm->waterType = 0;
    pm->waterLevel = 0;
    if (pm->cmd.buttons & BUTTON_WALK)
        pm->ps->renderFlags |= PlayerRender::Walking;
    else
        pm->ps->renderFlags &= ~PlayerRender::Walking;
    if (pm->cmd.buttons & BUTTON_TALK)
        pm->ps->renderFlags |= PlayerRender::Talking;
    else
        pm->ps->renderFlags &= ~PlayerRender::Talking;
    // This render flag uses the weapon index directly as the ammo slot.
    if (!(pm->ps->movementFlags & PMF_RESPAWNED) && pm->ps->movementType != PM_INTERMISSION &&
        (pm->cmd.buttons & BUTTON_ATTACK) && pm->ps->ammo[pm->ps->stats[Stat::Weapon]])
        pm->ps->renderFlags |= PlayerRender::Firing;
    else
        pm->ps->renderFlags &= ~PlayerRender::Firing;
    if (pm->ps->stats[Stat::Health] > 0 && !(pm->cmd.buttons & (BUTTON_ATTACK | BUTTON_JUMP)))
        pm->ps->movementFlags &= ~PMF_RESPAWNED;
    if (move->cmd.buttons & BUTTON_TALK) {
        move->cmd.buttons = 0;
        move->cmd.forward = 0;
        move->cmd.right = 0;
        move->cmd.up = 0;
    }
    memset(forward, 0, sizeof(*this) - 8);
    dt = move->cmd.serverTime - pm->ps->commandTime;
    if (dt < 0.001) dt = 0.001f;
    else if (dt > 0.2) dt = 0.2f;
    pm->ps->commandTime = move->cmd.serverTime;
    bool checkStep = false;
    Copy3(pm->ps->origin, previousOrigin);
    Copy3(pm->ps->velocity, previousVelocity);
    frameTime = dt;
    ApplyPlayerDeltaViewAngles(pm->ps, &pm->cmd);
    AnglesToForwardRightUpVectors(pm->ps->viewAngles, forward, right, up);
    if (pm->cmd.up < 10)
        pm->ps->movementFlags &= ~PMF_JUMP_HELD;
    if (pm->cmd.forward < 0)
        pm->ps->movementFlags |= PMF_BACKWARDS_RUN;
    else if (pm->cmd.forward > 0 || (!pm->cmd.forward && pm->cmd.right))
        pm->ps->movementFlags &= ~PMF_BACKWARDS_RUN;
    if (pm->ps->movementType >= PM_DEAD) {
        pm->cmd.forward = 0;
        pm->cmd.right = 0;
        pm->cmd.up = 0;
        SignedCommandButtons(&pm->cmd) &= ~BUTTON_JUMP;
    }
    if (pm->ps->movementType == PM_SPECTATOR) {
        SetPlayerMovementBounds();
        PlayerSpectatorOrNoclipMove();
        UpdatePlayerMoveTimerFlags();
        return;
    }
    if (pm->ps->movementType == PM_NOCLIP) {
        SetPlayerMovementBounds();
        UpdatePlayerWalkMove();
        UpdatePlayerMoveTimerFlags();
        return;
    }
    if (pm->ps->movementType == PM_FREEZE || pm->ps->movementType == PM_INTERMISSION)
        return;
    CheckPlayerWaterLevel();
    previousWaterLevel = move->waterLevel;
    SetPlayerMovementBounds();
    if (pm->ps->movementType != PM_NOCLIP)
        checkStep = TryStepUpPlayerMove(true);
    PlayerCategorizeGroundTrace();
    if (pm->ps->movementType == PM_DEAD)
        ApplyPlayerGroundFriction();
    UpdatePlayerMoveTimerFlags();
    if (pm->ps->powerups[0])
        PlayerSpectatorOrNoclipMove();
    else if (pm->ps->movementFlags & PMF_GRAPPLE_PULL) {
        UpdatePlayerAirTurnAndStep();
        PlayerAirMove();
    } else if (pm->ps->movementFlags & PMF_TIME_WATERJUMP)
        StepPlayerSlideAndGravityDecay();
    else if (pm->waterLevel > 1)
        PlayerFlyOrWaterMove();
    else if (walking)
        PlayerWalkMoveCandidate();
    else
        PlayerAirMove();
    if (checkStep)
        TryStepUpPlayerMove(false);
    PlayerCategorizeGroundTrace();
    CheckPlayerWaterLevel();
    FinishPlayerMoveStub(); // Empty method sharing the entry at 0x100041f0.
    UpdatePlayerSpeedAndBobCycle();
    UpdatePlayerCrouchAndStandEvents();
}

void CPlayerMoveLocals::StepPlayerMovementSimulation(CPlayerMove* move) {
    SHINE_GUARD("CPlayerMove::mfPlayerMove") {
        float endTime = move->cmd.serverTime;
        if (endTime < move->ps->commandTime)
            return;
        if (endTime > move->ps->commandTime + 1)
            move->ps->commandTime = endTime - 1;
        while (move->ps->commandTime != endTime) {
            float step = endTime - move->ps->commandTime;
            if (step > 0.066)
                step = 0.066f;
            move->cmd.serverTime = move->ps->commandTime + step;
            ExecutePlayerMoveStep(move);
        }
    } SHINE_UNGUARD
}

// The flag at +0x3c, also used by air movement, is copied to ps->onLadder.
void CPlayerMoveLocals::UpdatePlayerWishMovementVectors() {
    pm->ps->onLadder = 0;
    if (pm->ps->stats[Stat::Health] <= 0)
        return;
    float side = (float)g_cvar_sv_laddercontrol.integerValue;
    if (side < 0) side = 0;
    else if (side > 1) side = 1;
    float front = 1 - side;
    Vector3 f, r, first, second, point, mins, maxs;
    AnglesToForwardRightUpVectors(pm->ps->viewAngles, f, r, 0);
    Scale3(f, front, f);
    Scale3(r, side, r);
    first[0] = f[0] + r[0];
    first[1] = f[1] + r[1];
    first[2] = 0;
    second[0] = f[0] - r[0];
    second[1] = f[1] - r[1];
    second[2] = 0;
    Normalize3(first);
    Normalize3(second);
    AddScaled(pm->ps->origin, 5.5f, first, point);
    mins[0] = pm->mins[0] + 1;
    mins[1] = pm->mins[1] + 1;
    mins[2] = pm->mins[2] + 1;
    mins[2] += 1;
    maxs[0] = pm->maxs[0] - 1;
    maxs[1] = pm->maxs[1] - 1;
    maxs[2] = pm->maxs[2] - 1;
    maxs[2] -= 1;
    ServerTraceResult tr = pm->trace(pm->ps->origin, mins, maxs, point,
                                     pm->ps->clientEntityIndex, pm->traceMask, 0);
    bool ladder = tr.fraction < 1 && (tr.contents & 0x20000000);
    if (!ladder) {
        AddScaled(pm->ps->origin, 5.5f, second, point);
        tr = pm->trace(pm->ps->origin, mins, maxs, point, pm->ps->clientEntityIndex, pm->traceMask, 0);
        ladder = tr.fraction < 1 && (tr.contents & 0x20000000);
    }
    if (!ladder) {
        AnglesToForwardRightUpVectors(pm->ps->viewAngles, f, r, 0);
        if (f[2] > 0.5) {
            float height = (f[2] - 0.5) * 128.0 + 8.0;
            Vector3 low, high, top, across;
            low[0] = -16;
            low[1] = -16;
            low[2] = 0;
            high[0] = 16;
            high[1] = 16;
            high[2] = 8;
            first[0] = f[0];
            first[1] = f[1];
            first[2] = 0;
            Normalize3(first);
            top[0] = pm->ps->origin[0];
            top[1] = pm->ps->origin[1];
            top[2] = pm->ps->origin[2];
            top[2] += height;
            tr = pm->trace(pm->ps->origin, low, high, top, pm->ps->clientEntityIndex, pm->traceMask, 0);
            if (!tr.startSolid) {
                height = tr.endPosition[2];
                second[0] = pm->ps->origin[0];
                second[1] = pm->ps->origin[1];
                second[2] = height;
                across[0] = second[0] + first[0];
                across[1] = second[1] + first[1];
                across[2] = second[2] + first[2];
                tr = pm->trace(second, low, high, across, pm->ps->clientEntityIndex, pm->traceMask, 0);
                if (tr.fraction > 0.1) {
                    Vector3 end;
                    Copy3(tr.endPosition, end);
                    end[2] = pm->ps->origin[2] + 18;
                    tr = pm->trace(across, low, high, end, pm->ps->clientEntityIndex, pm->traceMask, 0);
                    if (tr.fraction != 1.0 && tr.plane.normal[2] > 0.7)
                        ladder = true;
                }
            }
        }
    }
    onLadder = ladder;
    pm->ps->onLadder = ladder;
}

#define Sub3(a, b, out) do {                \
    (out)[0] = (a)[0] - (b)[0];            \
    (out)[1] = (a)[1] - (b)[1];            \
    (out)[2] = (a)[2] - (b)[2];            \
} while (0)

#define Add3(a, b, out) do {                \
    (out)[0] = (a)[0] + (b)[0];            \
    (out)[1] = (a)[1] + (b)[1];            \
    (out)[2] = (a)[2] + (b)[2];            \
} while (0)

static inline bool Displaced(const float* a, const float* b) {
    return fabs(a[0] - b[0]) > 0.031 || fabs(a[1] - b[1]) > 0.031 || fabs(a[2] - b[2]) > 0.031;
}

// Use the same scratch vector for all three recovery paths. VC6 shares
// the tail that removes the inward component of velocity.
#define CorrectVelocity(start, dir) do {                                    \
    Sub3(pm->ps->origin, start, dir);                                       \
    Normalize3(dir);                                                        \
    if (dir[2] > 0.7 && g_pTestBrushBestPlane) {                            \
        groundTrace.allSolid = 0;                                           \
        groundTrace.contents = 0;                                           \
        Copy3(start, groundTrace.endPosition);                              \
        groundTrace.fraction = 0;                                           \
        groundTrace.plane = *g_pTestBrushBestPlane;                         \
        groundTrace.startSolid = 0;                                         \
        groundPlane = 1;                                                    \
    }                                                                       \
    float inward = Dot3(pm->ps->velocity, dir);                             \
    if (inward < 0) {                                                       \
        Scale3(dir, inward, dir);                                           \
        Sub3(pm->ps->velocity, dir, pm->ps->velocity);                       \
    }                                                                       \
} while (0)

bool CPlayerMoveLocals::TryStepUpPlayerMove(bool checkStep) {
    if (pm->isClient) {
        if (checkStep)
            Copy3(pm->ps->origin, previousOrigin);
        return false;
    }
    Vector3 original, start, dir;
    Copy3(pm->ps->origin, original);
    g_pTestBrushBestPlane = 0;
    Copy3(pm->ps->origin, start);
    ShineCollisionPlane planes[5];
    int count = 0;
    for (int attempt = 0; attempt < 5; ++attempt) {
        g_pTestBrushBestPlane = 0;
        g_flTestBrushBestDepth = 1;
        if (!CheckBotCanStandAtPos() && !(g_pTestBrushBestPlane && g_flTestBrushBestDepth < 0)) {
            if (checkStep)
                Copy3(pm->ps->origin, previousOrigin);
            if (attempt > 0) {
                if (Displaced(pm->ps->origin, start))
                    CorrectVelocity(start, dir);
                Copy3(pm->ps->origin, pm->ps->savedOrigin);
                return true;
            }
            Copy3(pm->ps->origin, pm->ps->savedOrigin);
            return false;
        }
        if (g_flTestBrushBestDepth >= 0 || !g_pTestBrushBestPlane)
            break;
        Vector3 offset;
        planes[count++] = *g_pTestBrushBestPlane;
        Copy3(g_pTestBrushBestPlane->normal, offset);
        Scale3(offset, -g_flTestBrushBestDepth, offset);
        Add3(pm->ps->origin, offset, pm->ps->origin);
        Copy3(planes[0].normal, offset);
        for (int i = 1; i < count; ++i)
            Add3(offset, planes[i].normal, offset);
        if (Displaced(g_vectorOrigin, offset)) {
            float amount = NormalizeWish(offset);
            if (amount > 2)
                amount = 2;
            amount = amount * 0.15 + 0.01;
            Scale3(offset, amount, offset);
            Add3(pm->ps->origin, offset, pm->ps->origin);
        }
    }
    Copy3(previousOrigin, pm->ps->origin);
    if (!CheckBotCanStandAtPos()) {
        if (Displaced(pm->ps->origin, start))
            CorrectVelocity(start, dir);
        Copy3(pm->ps->origin, pm->ps->savedOrigin);
        return true;
    }
    Copy3(pm->ps->savedOrigin, pm->ps->origin);
    if (!CheckBotCanStandAtPos())
        return true;
    for (int z = 0; z < 18; ++z) {
        for (int x = -1; x <= 1; ++x) {
            for (int y = -1; y <= 1; ++y) {
                pm->ps->origin[0] = start[0] + x;
                pm->ps->origin[1] = start[1] + y;
                pm->ps->origin[2] = start[2] + z;
                if (!CheckBotCanStandAtPos() && Displaced(pm->ps->origin, start)) {
                    CorrectVelocity(start, dir);
                    Copy3(pm->ps->origin, pm->ps->savedOrigin);
                    return true;
                }
            }
        }
    }
    Copy3(original, pm->ps->origin);
    return false;
}

// True means the stationary trace started inside a solid.
bool CPlayerMoveLocals::CheckBotCanStandAtPos() {
    ServerTraceResult tr;
    tr = pm->trace(pm->ps->origin, pm->mins, pm->maxs, pm->ps->origin,
                   pm->ps->clientEntityIndex, pm->traceMask, 0);
    if (tr.startSolid)
        return true;
    return false;
}

void CPlayerMoveLocals::PlayerAccelerateAirVelocity(float* dir, float wishSpeed) {
    if (g_cvar_pl_maxairspeed.numericValue < wishSpeed)
        wishSpeed = g_cvar_pl_maxairspeed.numericValue;
    float remaining = wishSpeed - Dot3(pm->ps->velocity, dir);
    if (remaining <= 0)
        return;
    float increase = g_cvar_pl_AirAccelerate.numericValue * frameTime * wishSpeed;
    if (increase > remaining)
        increase = remaining;
    for (int i = 0; i < 3; ++i)
        pm->ps->velocity[i] += increase * dir[i];
}

static inline void Cross3(const float* a, const float* b, float* out) {
    out[0] = a[1]*b[2] - a[2]*b[1];
    out[1] = a[2]*b[0] - a[0]*b[2];
    float ax = a[0], bx = b[0];
    out[2] = ax*b[1] - a[1]*bx;
}

static inline void VecCopy(const float* a, float* out) {
    Copy3(a, out);
}

int CPlayerMoveLocals::PlayerSlideMoveWithGravity(int applyGravity) {
    Vector3 clipped = {0, 0, 0}, endVelocity = {0, 0, 0}, clippedEnd = {0, 0, 0};
    Vector3 original, end, dir, planes[5];
    ServerTraceResult tr;
    bool retried = false;
    Copy3(pm->ps->velocity, original);
retry:
    if (applyGravity) {
        Copy3(pm->ps->velocity, endVelocity);
        endVelocity[2] -= pm->ps->gravity * frameTime;
        pm->ps->velocity[2] = (pm->ps->velocity[2] + endVelocity[2]) * 0.5;
        original[2] = endVelocity[2];
        if (groundPlane)
            ClipVelocityVector(pm->ps->velocity, groundTrace.plane.normal, pm->ps->velocity, 1.001f);
    }
    float timeLeft = frameTime;
    int count;
    if (groundPlane) {
        count = 1;
        VecCopy(groundTrace.plane.normal, planes[0]);
    } else {
        count = 0;
    }
    NormalizeTo(pm->ps->velocity, planes[count]);
    ++count;
    for (int bump = 0; bump < 6; ++bump) {
        AddScaled(pm->ps->origin, timeLeft, pm->ps->velocity, end);
        tr = pm->trace(pm->ps->origin, pm->mins, pm->maxs, end,
                       pm->ps->clientEntityIndex, pm->traceMask, 0);
        if (tr.allSolid) {
            if (!retried) {
                retried = true;
                TryStepUpPlayerMove(false);
                goto retry;
            }
            pm->ps->velocity[2] = 0;
            return 1;
        }
        if (tr.fraction > 0.001024) {
            Copy3(tr.endPosition, pm->ps->origin);
            count = 0;
        }
        if (tr.fraction == 1)
            break;
        if (!pm->isClient)
            AddPlayerMoveTouchedEntity(((CEntity*)tr.hitObject)->number);
        else
            AddPlayerMoveTouchedEntity(*(int*)tr.hitObject);
        timeLeft = timeLeft - tr.fraction * timeLeft;
        if (count >= 5) {
            pm->ps->velocity[0] = pm->ps->velocity[1] = pm->ps->velocity[2] = 0;
            return 1;
        }
        int i;
        for (i = 0; i < count; ++i) {
            // These temporaries preserve VC6's x87 order at the plane threshold.
            float nx = tr.plane.normal[0], ny = tr.plane.normal[1];
            if (nx*planes[i][0] + ny*planes[i][1] + tr.plane.normal[2]*planes[i][2] > 0.99) {
                Add3(tr.plane.normal, pm->ps->velocity, pm->ps->velocity);
                break;
            }
        }
        if (i < count)
            continue;
        Copy3(tr.plane.normal, planes[count]);
        ++count;
        for (i = 0; i < count; ++i) {
            float into = Dot3(pm->ps->velocity, planes[i]);
            if (into >= 0.1)
                continue;
            if (-into > impactSpeed)
                impactSpeed = -into;
            ClipVelocityVector(pm->ps->velocity, planes[i], clipped, 1.001f);
            ClipVelocityVector(endVelocity, planes[i], clippedEnd, 1.001f);
            for (int j = 0; j < count; ++j) {
                if (j == i)
                    continue;
                float other = Dot3(clipped, planes[j]);
                if (other >= 0.1)
                    continue;
                ClipVelocityVector(clipped, planes[j], clipped, 1.001f);
                ClipVelocityVector(clippedEnd, planes[j], clippedEnd, 1.001f);
                if (Dot3(clipped, planes[i]) >= 0)
                    continue;
                Cross3(planes[i], planes[j], dir);
                NormalizeWish(dir);
                Scale3(dir, Dot3(dir, pm->ps->velocity), clipped);
                float x = endVelocity[0], y = endVelocity[1], z = endVelocity[2];
                float d = x*dir[0] + y*dir[1] + z*dir[2];
                Scale3(dir, d, clippedEnd);
                for (int k = 0; k < count; ++k) {
                    if (k == i || k == j)
                        continue;
                    if (Dot3(clipped, planes[k]) < 0.01) {
                        pm->ps->velocity[0] = pm->ps->velocity[1] = pm->ps->velocity[2] = 0;
                        return 1;
                    }
                }
            }
            Copy3(clipped, pm->ps->velocity);
            Copy3(clippedEnd, endVelocity);
            break;
        }
    }
    if (applyGravity)
        Copy3(endVelocity, pm->ps->velocity);
    if (pm->ps->movementTime)
        Copy3(original, pm->ps->velocity);
    return bump != 0;
}

static inline float StepDistance(const float* delta) {
    float square = Dot3(delta, delta);
    unsigned bits = *(unsigned*)&square;
    if (!bits)
        return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return *(float*)&bits;
}

void CPlayerMoveLocals::PlayerStepSlideMove(int applyGravity) {
    Vector3 start, velocity, up, down, saved, delta;
    ServerTraceResult tr;
    Copy3(pm->ps->origin, start);
    Copy3(pm->ps->velocity, velocity);
    if (!PlayerSlideMoveWithGravity(applyGravity))
        return;
    Copy3(start, down);
    down[2] -= 18;
    tr = pm->trace(start, pm->mins, pm->maxs, down, pm->ps->clientEntityIndex, pm->traceMask, 0);
    up[0] = 0;
    up[1] = 0;
    up[2] = 1;
    if (pm->ps->velocity[2] > 0 && (tr.fraction == 1.0 || tr.plane.normal[2] < 0.7))
        return;
    Copy3(start, up);
    up[2] += 18;
    tr = pm->trace(up, pm->mins, pm->maxs, up, pm->ps->clientEntityIndex, pm->traceMask, 0);
    if (tr.allSolid) {
        if (pm->debugLevel)
            StatusPrintToLocalConsole("%i:bend can't step\n", g_nPlayer_move_step_counter);
        return;
    }
    Copy3(pm->ps->origin, saved);
    Copy3(up, pm->ps->origin);
    Copy3(velocity, pm->ps->velocity);
    PlayerSlideMoveWithGravity(applyGravity);
    Copy3(pm->ps->origin, down);
    down[2] -= 18;
    tr = pm->trace(pm->ps->origin, pm->mins, pm->maxs, down,
                   pm->ps->clientEntityIndex, pm->traceMask, 0);
    if (!tr.allSolid) {
        Copy3(tr.endPosition, pm->ps->origin);
    } else {
        Sub3(pm->ps->origin, up, delta);
        if (StepDistance(delta) < 1) {
            Copy3(saved, pm->ps->origin);
        } else {
            Add3(pm->ps->origin, up, pm->ps->origin);
            float* origin = pm->ps->origin;
            Scale3(origin, 0.5f, origin);
            Copy3(pm->ps->origin, down);
            down[2] -= 18;
            tr = pm->trace(pm->ps->origin, pm->mins, pm->maxs, down,
                           pm->ps->clientEntityIndex, pm->traceMask, 0);
            if (!tr.allSolid)
                Copy3(tr.endPosition, pm->ps->origin);
            else
                Copy3(saved, pm->ps->origin);
        }
    }
    if (tr.fraction < 1.0)
        ClipVelocityVector(pm->ps->velocity, tr.plane.normal, pm->ps->velocity, 1.001f);
}

struct TrajectoryEvaluator {
    void Evaluate(int*, float, float*);
    void EvaluateDelta(int*, float, float*);
};
extern TrajectoryEvaluator g_trajectoryEvaluator;

int __stdcall CheckClientPickupTrajectoryOverlap(CPlayerState* ps, void* state, float time) {
    Vector3 pos;
    g_trajectoryEvaluator.Evaluate((int*)((char*)state + 0x3c), time, pos);
    if (ps->origin[0] - pos[0] > 17 || ps->origin[0] - pos[0] < -17 ||
        ps->origin[1] - pos[1] > 17 || ps->origin[1] - pos[1] < -17 ||
        ps->origin[2] - pos[2] > 65 || ps->origin[2] - pos[2] < -1)
        return 0;
    return 1;
}

void CPlayerMoveLocals::PushPlayerStateEvent(int event, int param, CPlayerState* ps) {
    ps->events[ps->eventSequence & 1] = event;
    ps->eventParams[ps->eventSequence & 1] = param;
    ++ps->eventSequence;
}

void CPlayerMoveLocals::AddPlayerMoveEvent(int event, int param) {
    PushPlayerStateEvent(event, param, pm->ps);
}

void CPlayerMoveLocals::AddPlayerMoveTouchedEntity(int entity) {
    if (!entity || pm->touchCount == 32)
        return;
    for (int i = 0; i < pm->touchCount; ++i)
        if (pm->touchedEntities[i] == entity)
            return;
    pm->touchedEntities[pm->touchCount] = entity;
    ++pm->touchCount;
}

void CPlayerMoveLocals::ClipVelocityVector(float* in, float* normal, float* out, float overbounce) {
    float backoff = Dot3(in, normal);
    if (backoff < 0) {
        backoff *= overbounce;
        for (int i = 0; i < 3; ++i)
            out[i] = in[i] - normal[i] * backoff;
    } else {
        Copy3(in, out);
    }
}

void CPlayerMoveLocals::PlayerApplyMovementFriction() {
    Vector3 velocity, tangent, normal;
    CPlayerState* ps = pm->ps;
    Copy3(ps->velocity, velocity);
    float speed = Length3(velocity);
    normal[0] = 0;
    normal[1] = 0;
    normal[2] = 0;
    float tangentSpeed;
    if (walking) {
        float projected = Dot3(velocity, groundTrace.plane.normal);
        Scale3(groundTrace.plane.normal, projected, normal);
        Sub3(velocity, normal, tangent);
        tangentSpeed = Length3(tangent);
    } else {
        Copy3(ps->velocity, tangent);
        tangentSpeed = speed;
    }
    if (tangentSpeed < 1) {
        Copy3(normal, ps->velocity);
        return;
    }
    if (speed < 1) {
        ps->velocity[0] = 0;
        ps->velocity[1] = 0;
        return;
    }
    float drop = 0;
    if (pm->waterLevel <= 1 && (onLadder || (walking && !(groundTrace.surface->flags & 2))) &&
        !(ps->movementFlags & PMF_TIME_KNOCKBACK)) {
        float control = tangentSpeed < Value(g_cvar_pl_StopSpeed) ? g_cvar_pl_StopSpeed.numericValue : speed;
        drop += g_cvar_pl_Friction.numericValue * (control * frameTime);
    }
    if (pm->waterLevel)
        drop += tangentSpeed * g_cvar_pl_WaterFriction.numericValue * pm->waterLevel * frameTime;
    if (ps->powerups[0] || ps->movementType == PM_SPECTATOR)
        drop += tangentSpeed * g_cvar_pl_FlightFriction.numericValue * frameTime;
    float newSpeed = tangentSpeed - drop;
    if (newSpeed < 0)
        newSpeed = 0;
    newSpeed /= tangentSpeed;
    Scale3(tangent, newSpeed, tangent);
    Add3(tangent, normal, ps->velocity);
}

void CPlayerMoveLocals::PlayerAccelerateWishVelocity(float* dir, float wishSpeed, float accel) {
    int grounded = groundPlane;
    int inWater = pm->waterLevel > 0;
    if (g_cvar_VirtuSphere.integerValue) {
        float dt = frameTime;
        if (dt < 0.001)
            dt = 0.001f;
        float inv = 1.0f / dt;
        Vector3 input;
        input[0] = 0.1 * (wishSpeed * (inv * dir[0]));
        input[1] = 0.1 * (wishSpeed * (inv * dir[1]));
        float old = 0.5f, blend = 0.5f;
        if (g_cvar_VirtuSphere_smooth_move.integerValue && frameTime < 0.15) {
            blend = frameTime * 0.5;
            blend /= 0.15;
            if (blend < 0.05)
                blend = 0.05f;
            old = 1.0 - blend;
        }
        pm->ps->velocity[0] = input[0] * blend + old * pm->ps->velocity[0];
        pm->ps->velocity[1] = input[1] * blend + old * pm->ps->velocity[1];
        float remaining = wishSpeed - Dot3(pm->ps->velocity, dir);
        if (remaining <= 0)
            return;
        float increase = (float)(wishSpeed * accel) * frameTime;
        if (increase > remaining)
            increase = remaining;
        pm->ps->velocity[2] += increase * dir[2];
        return;
    }
    if ((grounded || inWater) && g_cvar_pl_maxspeed.numericValue < wishSpeed)
        wishSpeed = g_cvar_pl_maxspeed.numericValue;
    float remaining = wishSpeed - Dot3(pm->ps->velocity, dir);
    if (remaining <= 0)
        return;
    float increase = accel * frameTime * wishSpeed;
    if (increase > remaining)
        increase = remaining;
    for (int i = 0; i < 3; ++i)
        pm->ps->velocity[i] += increase * dir[i];
}

float CPlayerMoveLocals::PlayerCalculateCommandScale(CUserCmd* cmd) {
    int max = abs(cmd->forward);
    if (abs(cmd->right) > max)
        max = abs(cmd->right);
    if (abs(cmd->up) > max)
        max = abs(cmd->up);
    if (!max)
        return 0;
    float total = (float)sqrt(cmd->forward * cmd->forward + cmd->right * cmd->right + cmd->up * cmd->up);
    return pm->ps->speed * max / (127.0 * total);
}

static inline float NormalizeCommand(const float* in, float* out) {
    float length = Length3(in);
    if (length) {
        float inverse = 1.0f / length;
        Scale3(in, inverse, out);
    } else {
        out[0] = out[1] = out[2] = 0;
    }
    return length;
}

void CPlayerMoveLocals::UpdatePlayerLegAnimDirection() {
    if (g_cvar_pl_smooth_move.numericValue) {
        Vector3 v, dir;
        Copy3(pm->ps->velocity, v);
        v[2] = 0;
        float max = g_cvar_pl_maxspeed.numericValue;
        float speed = (max * 1.2 - Length3(v)) / max;
        if (pm->ps->smoothMoveCursor < 0)
            pm->ps->smoothMoveCursor = 0;
        else if (pm->ps->smoothMoveCursor > 23)
            pm->ps->smoothMoveCursor = 0;
        pm->ps->smoothMoveSpeedWeights[pm->ps->smoothMoveCursor] = speed;
        v[0] = pm->cmd.forward;
        v[1] = pm->cmd.right;
        v[2] = 0;
        NormalizeCommand(v, dir);
        Copy3(dir, pm->ps->smoothMoveDirections[pm->ps->smoothMoveCursor]);
        pm->ps->smoothMoveTimes[pm->ps->smoothMoveCursor] = pm->ps->commandTime;
        dir[0] = 0;
        dir[1] = 0;
        dir[2] = 0;
        CPlayerMove* move = pm;
        for (int i = 0; i < 24; ++i) {
            int j = move->ps->smoothMoveCursor + 1 + i;
            if (j > 23)
                j -= 24;
            float age = move->ps->commandTime - move->ps->smoothMoveTimes[j];
            if (age > 1.2 || age < -0.01)
                age = 0;
            else
                age = 1.2 - age;
            float weight = (i + 24) * move->ps->smoothMoveSpeedWeights[j] * age;
            dir[0] += weight * move->ps->smoothMoveDirections[j][0];
            dir[1] += weight * move->ps->smoothMoveDirections[j][1];
            dir[2] += weight * move->ps->smoothMoveDirections[j][2];
        }
        ++move->ps->smoothMoveCursor;
        if (pm->ps->smoothMoveCursor > 23)
            pm->ps->smoothMoveCursor = 0;
        if (NormalizeWish(dir) > 16 && (pm->cmd.forward || pm->cmd.right)) {
            if (dir[0] > 0.92) pm->ps->moveDirection = 0;
            else if (dir[1] < 0 && dir[1] > -0.92 && dir[0] > 0) pm->ps->moveDirection = 1;
            else if (dir[1] < -0.92) pm->ps->moveDirection = 2;
            else if (dir[1] < 0 && dir[1] > -0.92 && dir[0] < 0) pm->ps->moveDirection = 3;
            else if (dir[0] < -0.92) pm->ps->moveDirection = 4;
            else if (dir[1] > 0 && dir[1] < 0.92 && dir[0] < 0) pm->ps->moveDirection = 5;
            else if (dir[1] > 0.92) pm->ps->moveDirection = 6;
            else if (dir[1] > 0 && dir[1] < 0.92 && dir[0] > 0) pm->ps->moveDirection = 7;
        } else {
            if (pm->ps->moveDirection == 2) pm->ps->moveDirection = 1;
            else if (pm->ps->moveDirection == 6) pm->ps->moveDirection = 7;
        }
    } else if (!pm->cmd.forward && !pm->cmd.right) {
        if (pm->ps->moveDirection == 2) pm->ps->moveDirection = 1;
        else if (pm->ps->moveDirection == 6) pm->ps->moveDirection = 7;
    } else {
        if (!pm->cmd.right && pm->cmd.forward > 0) pm->ps->moveDirection = 0;
        else if (pm->cmd.right < 0 && pm->cmd.forward > 0) pm->ps->moveDirection = 1;
        else if (pm->cmd.right < 0 && !pm->cmd.forward) pm->ps->moveDirection = 2;
        else if (pm->cmd.right < 0 && pm->cmd.forward < 0) pm->ps->moveDirection = 3;
        else if (!pm->cmd.right && pm->cmd.forward < 0) pm->ps->moveDirection = 4;
        else if (pm->cmd.right > 0 && pm->cmd.forward < 0) pm->ps->moveDirection = 5;
        else if (pm->cmd.right > 0 && !pm->cmd.forward) pm->ps->moveDirection = 6;
        else if (pm->cmd.right > 0 && pm->cmd.forward > 0) pm->ps->moveDirection = 7;
    }
}
