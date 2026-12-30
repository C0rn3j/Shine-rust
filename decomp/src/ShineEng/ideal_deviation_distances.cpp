#include "ideal_actor_callbacks.h"
#include "guard.h"
#include "player_move.h"

extern "C" {

double __cdecl fabs(double);
#pragma intrinsic(fabs)

// The estimate and the table lookup below operate on the original IEEE-754 bits.
static inline float InverseLength(float square) {
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    return scale * (1.5f - half * scale * scale);
}

static inline void Normalize(float* dir) {
    float scale = InverseLength(dir[2]*dir[2] + dir[1]*dir[1] + dir[0]*dir[0]);
    if (scale != 0) {
        dir[0] = scale * dir[0];
        dir[1] = scale * dir[1];
        dir[2] = scale * dir[2];
    }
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

// Keeping the X square separate preserves VC6 x87 ordering at the first offset.
static inline bool WithinEarlyRadius(float* a, float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    float x2 = x*x;
    if (z*z + y*y + x2 > radius*radius) return false;
    return true;
}

static inline void CopyPosition(float* dst, float* src) {
    dst[0] = src[0];
    dst[1] = src[1];
    dst[2] = src[2];
}

static inline void ScaleVelocity(float* v, float scale) {
    v[0] *= scale;
    v[1] *= scale;
    v[2] *= scale;
}

static inline float RadiusRoot(float square) {
    unsigned bits = *(unsigned*)&square;
    if (!bits) return 0;
    *(unsigned*)&square = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return square;
}

// Keep the bit conversion in the same scope as the three differences for VC6.
static inline float PointDistance(float* a, float* b) {
    float x = a[0] - b[0], y = a[1] - b[1], z = a[2] - b[2];
    float square = z*z + y*y + x*x;
    unsigned bits = *(unsigned*)&square;
    if (!bits) return 0;
    *(unsigned*)&square = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return square;
}

extern NetworkCvar g_cvar_ai_write_bot_log, g_cvar_sv_gravity;
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);

// The overflow path in these traversals reverses sprintf's destination
// and format arguments, then deliberately faults before reporting the error.
#define PROTECT(obj) \
    if (++(obj)->calls > 30) { \
        char text[256]; \
        sprintf("CIdealObject %s(%i) CallCounter overflow", text, (obj)->name, (obj)->type); \
        ShineEngineHost* host = g_pEngineHost; \
        *(int*)0 = 100; \
        host->ErrorFormatted("CIdealObject CallCounter overflow!"); \
    }

#define UNPROTECT(obj) \
    if ((obj)->calls) --(obj)->calls; \
    if (!(obj)->calls && (obj)->deleted) { \
        if (g_cvar_ai_write_bot_log.integerValue) \
            (obj)->DebugMessage("mfUnProtect used at: %s\n", (obj)->name); \
        (obj)->UnlinkAndDestroy(); \
    }

static inline float ApproxLength(float* vector) {
    return RadiusRoot(vector[2]*vector[2] + vector[1]*vector[1] + vector[0]*vector[0]);
}

static inline void UpdateMinimum(float* a, float* b, float* minimum, float* d) {
    d[0] = a[0] - b[0];
    d[1] = a[1] - b[1];
    d[2] = a[2] - b[2];
    float radius = *minimum;
    if (d[0] > radius || d[0] < -radius) return;
    if (d[1] > radius || d[1] < -radius) return;
    if (d[2] > radius || d[2] < -radius) return;
    if (d[2]*d[2] + d[1]*d[1] + d[0]*d[0] > radius*radius) return;
    *minimum = ApproxLength(d);
}

// FastSqrtDistanceSq reads the raw bits of its one 32-bit cdecl argument.
// On VC6/x86 this call type lets x87 store the square directly into that slot.
float FastSqrtDistanceSq(unsigned);
typedef float (__cdecl *SquareRootFn)(float);

bool IsVecWithinCubeAndSphere(float*, float);
bool IsPointWithinCubeAndSphere(float*, float*, float);

static inline float RocketDistance(float* a, float* b) {
    float x = a[0] - b[0], y = a[1] - b[1], z = a[2] - b[2];
    float square = z*z + y*y + x*x;
    return ((SquareRootFn)FastSqrtDistanceSq)(square);
}

// The rocket routines keep the partial YZ sum live across the radius test.
static inline void UpdateRocketMinimum(float* a, float* b, float* minimum, float* d) {
    d[0] = a[0] - b[0];
    d[1] = a[1] - b[1];
    d[2] = a[2] - b[2];
    float radius = *minimum;
    if (d[0] > radius || d[0] < -radius) return;
    if (d[1] > radius || d[1] < -radius) return;
    if (d[2] > radius || d[2] < -radius) return;
    float zz = d[2]*d[2];
    float yz = zz + d[1]*d[1];
    if (yz + d[0]*d[0] > radius*radius) return;
    *minimum = RadiusRoot(yz + d[0]*d[0]);
}

// Only the initial grenade position contributes to the path minimum.
void EvaluateGrenadeDeviationDistances(CIdealCircumstance* first, float* direction, float speed,
    float* origin, float* path, float* blast) {
    if (!first || !path || !blast) return;
    *path = 1000000;
    *blast = 1000000;

    CIdealCircumstance* list = first;
    float velocity[3], move[3], start[3], bot[3], position[3], impact[3];
    float normal[3], delta[3], diff[3];
    CopyPosition(move, direction);
    Normalize(move);
    ScaleVelocity(move, speed);
    CopyPosition(start, origin);
    start[2] += 40;
    float gravity = g_cvar_sv_gravity.numericValue * 0.1;
    gravity *= 0.5;
    CIdealCircumstance* previous = 0;

    do {
        float time = g_flServer_game_time;
        CIdealCircumstance* projectile = list;
        list = (CIdealCircumstance*)projectile->chain;
        PROTECT(projectile)
        projectile->UpdateIdealObjectCachedScore();
        if (projectile->deleted) {
            if (previous) previous->chain = list;
            UNPROTECT(projectile)
            continue;
        }
        UNPROTECT(projectile)
        previous = projectile;

        float expires = projectile->ReadFloat(5);
        CopyPosition(bot, start);
        CopyPosition(velocity, projectile->points[6]);
        float current[3];
        CopyPosition(current, projectile->points[3]);
        CopyPosition(impact, projectile->points[2]);
        CopyPosition(position, current);
        UpdateMinimum(current, bot, path, diff);
        if (fabs(expires - time) < 0.4) UpdateMinimum(impact, bot, blast, delta);

        float floorZ = start[2] - 40;
        bool stopped = false;
        normal[0] = 0;
        normal[1] = 0;
        normal[2] = 1;
        if (velocity[0] == 0 && velocity[1] == 0 && velocity[2] == 0 && position[2] <= floorZ + 10)
            stopped = true;

        for (int i = 0; i < 20; ++i) {
            time += 0.1;
            bot[0] += move[0] * 0.1f;
            bot[1] += move[1] * 0.1f;
            bot[2] += move[2] * 0.1f;
            if (fabs(expires - time) < 0.4) UpdateMinimum(impact, bot, blast, delta);
            if (stopped) continue;
            velocity[2] -= gravity;
            position[0] += velocity[0] * 0.1f;
            position[1] += velocity[1] * 0.1f;
            position[2] += velocity[2] * 0.1f;
            if (velocity[2] < 0 && position[2] < floorZ) {
                position[2] = floorZ;
                g_playerMoveLocals.ClipVelocityVector(velocity, normal, velocity, 1.65f);
                if (velocity[2] < 50) {
                    velocity[0] = velocity[1] = velocity[2] = 0;
                    stopped = true;
                    continue;
                }
            }
            velocity[2] -= gravity;
        }
    } while (list);
}

// Move Z carries over between projectiles. There is a third half-step after the floor check.
void EvaluateGrenadeDeviationDistancesWithGravity(CIdealCircumstance* first, float* direction, float speed,
    float* origin, float* path, float* blast) {
    if (!first || !path || !blast) return;
    *path = 1000000;
    *blast = 1000000;
    float gravity = g_cvar_sv_gravity.numericValue * 0.1;
    gravity *= 0.5;

    CIdealCircumstance* list = first;
    float velocity[3], move[3], start[3], bot[3], position[3], impact[3];
    float normal[3], delta[3], diff[3];
    move[0] = direction[0];
    move[1] = direction[1];
    move[2] = direction[2];
    Normalize(move);
    ScaleVelocity(move, speed);
    CopyPosition(start, origin);
    start[2] += 40;
    CIdealCircumstance* previous = 0;

    do {
        float time = g_flServer_game_time;
        CIdealCircumstance* projectile = list;
        list = (CIdealCircumstance*)projectile->chain;
        PROTECT(projectile)
        projectile->UpdateIdealObjectCachedScore();
        if (projectile->deleted) {
            if (previous) previous->chain = list;
            UNPROTECT(projectile)
            continue;
        }
        UNPROTECT(projectile)
        previous = projectile;

        float expires = projectile->ReadFloat(5);
        CopyPosition(bot, start);
        CopyPosition(velocity, projectile->points[6]);
        float current[3];
        CopyPosition(current, projectile->points[3]);
        CopyPosition(impact, projectile->points[2]);
        CopyPosition(position, current);
        UpdateMinimum(current, bot, path, diff);
        if (fabs(expires - time) < 0.4) UpdateMinimum(impact, bot, blast, delta);

        float floorZ = start[2] - 40;
        bool stopped = false;
        normal[0] = 0;
        normal[1] = 0;
        normal[2] = 1;
        if (velocity[0] == 0 && velocity[1] == 0 && velocity[2] == 0 && position[2] <= floorZ + 10)
            stopped = true;

        for (int i = 0; i < 20; ++i) {
            time += 0.1;
            move[2] -= gravity;
            bot[0] += move[0] * 0.1f;
            bot[1] += move[1] * 0.1f;
            bot[2] += move[2] * 0.1f;
            move[2] -= gravity;
            if (bot[2] < origin[2]) {
                bot[2] = origin[2];
                move[2] = 0;
            }
            move[2] -= gravity;
            if (fabs(expires - time) < 0.4) UpdateMinimum(impact, bot, blast, delta);
            if (stopped) continue;
            velocity[2] -= gravity;
            position[0] += velocity[0] * 0.1f;
            position[1] += velocity[1] * 0.1f;
            position[2] += velocity[2] * 0.1f;
            if (velocity[2] < 0 && position[2] < floorZ) {
                position[2] = floorZ;
                g_playerMoveLocals.ClipVelocityVector(velocity, normal, velocity, 1.65f);
                if (velocity[2] < 50) {
                    velocity[0] = velocity[1] = velocity[2] = 0;
                    stopped = true;
                    continue;
                }
            }
            velocity[2] -= gravity;
        }
    } while (list);
}

void EvaluateRocketDeviationDistances(CIdealCircumstance* first, float* direction, float speed,
    float* origin, float* path, float* blast) {
    if (!first || !path || !blast) return;
    *path = 1000000;
    *blast = 1000000;

    CIdealCircumstance* list = first;
    float velocity[3], move[3], start[3], bot[3], position[3], impact[3];
    float early[3], mid[3], late[3], delta[3], diff[3];
    CopyPosition(move, direction);
    Normalize(move);
    ScaleVelocity(move, speed);
    CopyPosition(start, origin);
    start[2] += 40;
    CIdealCircumstance* previous = 0;

    do {
        float time = g_flServer_game_time;
        CIdealCircumstance* projectile = list;
        list = (CIdealCircumstance*)projectile->chain;
        PROTECT(projectile)
        projectile->UpdateIdealObjectCachedScore();
        if (projectile->deleted) {
            if (previous) previous->chain = list;
            UNPROTECT(projectile)
            continue;
        }
        UNPROTECT(projectile)
        previous = projectile;

        float expires = projectile->ReadFloat(3);
        CopyPosition(bot, start);
        CopyPosition(velocity, projectile->points[1]);
        float current[3];
        CopyPosition(current, projectile->points[3]);
        CopyPosition(impact, projectile->points[2]);
        CopyPosition(position, current);
        UpdateRocketMinimum(current, bot, path, diff);
        if (fabs(expires - time) < 0.4) UpdateRocketMinimum(impact, bot, blast, delta);

        // Sample at the advanced rocket position and at three additional offsets.
        float botStepX = move[0] * 0.1f;
        float botStepY = move[1] * 0.1f;
        float botStepZ = move[2] * 0.1f;
        float rocketStepX = velocity[0] * 0.1f;
        float rocketStepY = velocity[1] * 0.1f;
        float rocketStepZ = velocity[2] * 0.1f;
        float quarterStepX = velocity[0] * 0.025f;
        float quarterStepY = velocity[1] * 0.025f;
        float quarterStepZ = velocity[2] * 0.025f;
        float halfStepX = velocity[0] * 0.05f;
        float halfStepY = velocity[1] * 0.05f;
        float halfStepZ = velocity[2] * 0.05f;
        float threeQuarterStepX = velocity[0] * 0.075f;
        float threeQuarterStepY = velocity[1] * 0.075f;
        float threeQuarterStepZ = velocity[2] * 0.075f;

        for (int i = 0; i < 20; ++i) {
            time += 0.1;
            bot[0] += botStepX;
            bot[1] += botStepY;
            bot[2] += botStepZ;
            position[0] += rocketStepX;
            position[1] += rocketStepY;
            position[2] += rocketStepZ;
            early[0] = position[0] + quarterStepX;
            early[1] = position[1] + quarterStepY;
            early[2] = position[2] + quarterStepZ;
            mid[0] = position[0] + halfStepX;
            mid[1] = position[1] + halfStepY;
            mid[2] = position[2] + halfStepZ;
            late[0] = position[0] + threeQuarterStepX;
            late[1] = position[1] + threeQuarterStepY;
            late[2] = position[2] + threeQuarterStepZ;
            if (WithinRadius(position, bot, *path)) *path = PointDistance(position, bot);
            if (WithinRadius(early, bot, *path)) *path = RocketDistance(early, bot);
            if (WithinRadius(mid, bot, *path)) *path = RocketDistance(mid, bot);
            if (IsPointWithinCubeAndSphere(late, bot, *path)) *path = RocketDistance(late, bot);
            if (fabs(expires - time) < 0.4) {
                delta[0] = impact[0] - bot[0];
                delta[1] = impact[1] - bot[1];
                delta[2] = impact[2] - bot[2];
                if (IsVecWithinCubeAndSphere(delta, *blast)) {
                    *blast = ((SquareRootFn)FastSqrtDistanceSq)(
                        delta[2]*delta[2] + delta[1]*delta[1] + delta[0]*delta[0]);
                }
            }
        }
    } while (list);
}

// This variant keeps the rocket samples fixed and advances only the bot.
// Deleted nodes are released without splicing them out of the chain here.
void EvaluateRocketDeviationDistancesWithGravity(CIdealCircumstance* first, float* direction, float speed,
    float* origin, float* path, float* blast) {
    if (!first || !path || !blast) return;
    *path = 1000000;
    *blast = 1000000;
    float gravity = g_cvar_sv_gravity.numericValue * 0.1;
    gravity *= 0.5;

    CIdealCircumstance* list = first;
    float velocity[3], move[3], start[3], bot[3], position[3], impact[3];
    float early[3], mid[3], late[3], delta[3], diff[3];
    move[0] = direction[0];
    move[1] = direction[1];
    move[2] = direction[2];
    Normalize(move);
    ScaleVelocity(move, speed);
    start[0] = origin[0];
    start[1] = origin[1];
    start[2] = origin[2];
    start[2] += 40;

    do {
        float time = g_flServer_game_time;
        CIdealCircumstance* projectile = list;
        list = (CIdealCircumstance*)projectile->chain;
        PROTECT(projectile)
        projectile->UpdateIdealObjectCachedScore();
        if (projectile->deleted) {
            UNPROTECT(projectile)
            continue;
        }
        UNPROTECT(projectile)

        float expires = projectile->ReadFloat(3);
        float current[3];
        bot[0] = start[0];
        bot[1] = start[1];
        bot[2] = start[2];
        velocity[0] = projectile->points[1][0];
        velocity[1] = projectile->points[1][1];
        velocity[2] = projectile->points[1][2];
        current[0] = projectile->points[3][0];
        current[1] = projectile->points[3][1];
        current[2] = projectile->points[3][2];
        impact[0] = projectile->points[2][0];
        impact[1] = projectile->points[2][1];
        impact[2] = projectile->points[2][2];
        // Keep the original point copy separate for VC6 instruction scheduling.
        position[0] = current[0];
        position[1] = current[1];
        position[2] = current[2];
        UpdateRocketMinimum(position, bot, path, diff);
        if (fabs(expires - time) < 0.4) UpdateRocketMinimum(impact, bot, blast, delta);

        for (int i = 0; i < 20; ++i) {
            time += 0.1;
            move[2] -= gravity;
            bot[0] += move[0] * 0.1f;
            bot[1] += move[1] * 0.1f;
            bot[2] += move[2] * 0.1f;
            move[2] -= gravity;
            if (bot[2] < origin[2]) {
                bot[2] = origin[2];
                move[2] = 0;
            }
            early[0] = position[0] + velocity[0] * 0.025f;
            early[1] = position[1] + velocity[1] * 0.025f;
            early[2] = position[2] + velocity[2] * 0.025f;
            mid[0] = position[0] + velocity[0] * 0.05f;
            mid[1] = position[1] + velocity[1] * 0.05f;
            mid[2] = position[2] + velocity[2] * 0.05f;
            late[0] = position[0] + velocity[0] * 0.075f;
            late[1] = position[1] + velocity[1] * 0.075f;
            late[2] = position[2] + velocity[2] * 0.075f;
            if (WithinRadius(position, bot, *path)) *path = PointDistance(position, bot);
            if (WithinEarlyRadius(early, bot, *path)) *path = PointDistance(early, bot);
            if (WithinRadius(mid, bot, *path)) *path = RocketDistance(mid, bot);
            if (WithinRadius(late, bot, *path)) *path = RocketDistance(late, bot);
            if (fabs(expires - time) < 0.4) {
                delta[0] = impact[0] - bot[0];
                delta[1] = impact[1] - bot[1];
                delta[2] = impact[2] - bot[2];
                if (IsVecWithinCubeAndSphere(delta, *blast)) {
                    *blast = ((SquareRootFn)FastSqrtDistanceSq)(
                        delta[2]*delta[2] + delta[1]*delta[1] + delta[0]*delta[0]);
                }
            }
        }
    } while (list);
}

#undef PROTECT
#undef UNPROTECT

} // extern "C"
