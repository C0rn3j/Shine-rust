#include "player_move.h"
#include "guard.h"

extern "C" {
extern NetworkCvar g_cvar_pl_jump_speed, g_cvar_pl_maxairspeed, g_cvar_pl_maxspeed;
extern NetworkCvar g_cvar_pl_Friction, g_cvar_pl_StopSpeed, g_cvar_pl_DuckScale, g_cvar_pl_SwimScale;
extern NetworkCvar g_cvar_pl_maxladderspeed, g_cvar_pl_maxladder_h_speed, g_cvar_sv_laddercontrol;
extern NetworkCvar g_cvar_pl_Accelerate, g_cvar_pl_AirAccelerate, g_cvar_pl_WaterAccelerate;
extern NetworkCvar g_cvar_pl_FlyAccelerate, g_cvar_pl_waterjump_factor;
extern NetworkCvar g_cvar_VirtuSphere, g_cvar_VirtuSphere_go_forward;
extern float g_flPlayerHullMinX, g_flPlayerHullMinY, g_flPlayerHullMinZ;
extern float g_flPlayerHullMaxX, g_flPlayerHullMaxY, g_flPlayerHullMaxZ;
extern int g_nBotHullRadius, g_nBotHullMinZ, g_nPlayer_move_step_counter;
extern float g_flTestBrushBestDepth;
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
    BUTTON_ATTACK = 1, BUTTON_JUMP = 2, BUTTON_TALK = 8, BUTTON_WALK = 16,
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
        *(short*)&pm->cmd.buttons &= ~BUTTON_JUMP;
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
            *(short*)&pm->cmd.buttons &= ~BUTTON_JUMP;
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
        pm->mins[0] = g_flPlayerHullMinX;
        pm->mins[1] = g_flPlayerHullMinY;
        pm->mins[2] = g_flPlayerHullMinZ;
        pm->maxs[0] = g_flPlayerHullMaxX;
        pm->maxs[1] = g_flPlayerHullMaxY;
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
        pm->maxs[2] = g_flPlayerHullMaxZ;
        ServerTraceResult tr;
        tr = pm->trace(pm->ps->origin, pm->mins, pm->maxs, pm->ps->origin,
                       pm->ps->clientEntityIndex, pm->traceMask, 0);
        if (!tr.allSolid)
            pm->ps->movementFlags &= ~PMF_DUCKED;
    }
    if (pm->ps->movementFlags & PMF_DUCKED) {
        pm->maxs[2] = g_flPlayerHullMaxZ * 0.5f;
        pm->ps->viewHeight = 35;
    } else {
        pm->maxs[2] = g_flPlayerHullMaxZ;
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
    if (ps->movementType != PM_SPECTATOR && ps->stats[0] <= 0)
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
        pm->ps->renderFlags |= 0x10000000;
    else
        pm->ps->renderFlags &= ~0x10000000;
    if (pm->cmd.buttons & BUTTON_TALK)
        pm->ps->renderFlags |= 4;
    else
        pm->ps->renderFlags &= ~4;
    if (!(pm->ps->movementFlags & PMF_RESPAWNED) && pm->ps->movementType != PM_INTERMISSION &&
        (pm->cmd.buttons & BUTTON_ATTACK) && pm->ps->ammo[pm->ps->stats[2]])
        pm->ps->renderFlags |= 0x8000;
    else
        pm->ps->renderFlags &= ~0x8000;
    if (pm->ps->stats[0] > 0 && !(pm->cmd.buttons & (BUTTON_ATTACK | BUTTON_JUMP)))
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
        *(short*)&pm->cmd.buttons &= ~BUTTON_JUMP;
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
    if (pm->ps->stats[0] <= 0)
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
