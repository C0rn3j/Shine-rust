#include "ai_weapon_callbacks.h"
#include "ideal_actor_callbacks.h"
#include "entity_client.h"
#include "server_trace.h"
#include "bot_movement.h"

void __cdecl AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

using namespace BotMovement;

static inline void NormalizeAim(float* v) {
    float square = v[0]*v[0] + v[1]*v[1] + v[2]*v[2];
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    scale *= 1.5f - half * scale * scale;
    if (scale) {
        v[0] *= scale;
        v[1] *= scale;
        v[2] *= scale;
    }
}

static inline float NormalizeDistance(float* v) {
    float square = v[0]*v[0] + v[1]*v[1] + v[2]*v[2];
    unsigned bits = *(unsigned*)&square;
    float length;
    if (!bits) goto zero;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    length = *(float*)&bits;
    if (!length) {
    zero:
        return 0;
    } else {
        float scale = 1.0f / length;
        v[0] *= scale;
        v[1] *= scale;
        v[2] *= scale;
        return length;
    }
}

#define COPY_POINT(src, dst) \
    (dst)[0] = (src)[0]; (dst)[1] = (src)[1]; (dst)[2] = (src)[2]
#define DIFFERENCE(a, b, v) \
    (v)[0] = (a)[0] - (b)[0]; (v)[1] = (a)[1] - (b)[1]; (v)[2] = (a)[2] - (b)[2]
#define DOT(a, b) ((a)[0]*(b)[0] + (a)[1]*(b)[1] + (a)[2]*(b)[2])

#define FIRE_CHECK(ammoCount) \
    CIdealProcedure* result = (CIdealProcedure*)output; \
    CEntity* bot = obj->world->owner; \
    result->result = CheckBotWeaponFireConditions(obj, bot, ammoCount, &result->text); \
    if (result->result) return; \
    obj->ValidateEnemy(); \
    CEntity* enemy = (CEntity*)obj->enemy

#define ENEMY_STATE \
    CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", enemy)
#define UNSEEN \
    result->text = "FIGHTING_END_ENEMY_UNVISIBLE"; \
    result->result = 7; \
    return
#define REQUEST(id) \
    if (!CheckOrRequestBotWeapon(id, bot, obj)) { result->result = 0; return; }
#define AIM_FROM_EYES(point) \
    DIFFERENCE(point, bot->origin, dir); \
    dir[2] -= 55; \
    NormalizeAim(dir); \
    AnglesToForwardRightUpVectors(bot->playerState->viewAngles, forward, 0, 0)
#define TRY_SHOT(test, delay, cone) \
    float dot = DOT(forward, dir); \
    int skill = obj->world->GetIndexedClampedDigitFromAIString(0); \
    if (test) { \
        float last = (int)obj->GetStorageDword(0)*0.1; \
        if (last + (9-skill)*delay < g_flServer_game_time) { \
            obj->SetStorageDword(0, (int)(g_flServer_game_time*10)); \
            if (dot > cone) obj->world->actionButtons |= AttackButton; \
        } \
    } else if (dot > cone) obj->world->actionButtons |= AttackButton
#define TIMED_SHOT(test, delay, cone) \
    TRY_SHOT(test, delay, cone); \
    result->result = 0

void AICallback_RIFLE_Fire_Check(CIdealObjective* obj, void*, void* output) {
    FIRE_CHECK(bot->playerState->ammo[5]);
    ENEMY_STATE;
    if ((int)state->lastValue == 1) {
        COPY_POINT(enemy->origin, obj->world->aimTarget);
        obj->world->aimTarget[2] += 32;
        obj->world->controlFlags |= AimPoint;
        REQUEST(WEAPON_RIFLE);
        float dir[3], forward[3];
        AIM_FROM_EYES(obj->world->aimTarget);
        TIMED_SHOT(skill < 9, 0.2, 0.95);
    } else { UNSEEN; }
}

void AICallback_GLAUNCHER_Fire_Check(CIdealObjective* obj, void*, void* output) {
    FIRE_CHECK(bot->playerState->ammo[4]);
    ENEMY_STATE;
    if ((int)state->lastValue == 1) {
        COPY_POINT(enemy->origin, obj->world->aimTarget);
        obj->world->aimTarget[2] += 32;
        obj->world->controlFlags |= AimPoint;
        REQUEST(WEAPON_GRENADE_LAUNCHER);
        float dir[3], forward[3];
        AIM_FROM_EYES(enemy->origin);
        TIMED_SHOT(skill < 9, 0.35, 0.85);
    } else { UNSEEN; }
}

void AICallback_RLAUNCHER_Fire_Check(CIdealObjective* obj, void*, void* output) {
    FIRE_CHECK(bot->playerState->ammo[1]);
    if (!enemy) {
        result->text = "FIGHTING_END_NO_ENEMY";
        result->result = 12;
        return;
    }
    ENEMY_STATE;
    if (!state) {
        result->text = "FIGHTING_END_NO_ENEMY";
        result->result = 12;
        return;
    }
    if ((int)state->lastValue == 1) {
        COPY_POINT(enemy->origin, obj->world->aimTarget);
        obj->world->controlFlags |= AimPoint;
        REQUEST(WEAPON_ROCKET_LAUNCHER);
        float dir[3], forward[3];
        AIM_FROM_EYES(enemy->origin);
        // The base rocket callback gates the delay on nonzero skill.
        TIMED_SHOT(skill != 0, 0.35, 0.85);
    } else { UNSEEN; }
}

#define LIFT(range, amount, factor, height, extra) \
    if (distance < range) obj->world->aimTarget[2] += (range-distance)*amount*factor; \
    if (enemy->origin[2] > bot->origin[2]+height) obj->world->aimTarget[2] += extra

void AICallback_SHOTGUN_Fire_Check(CIdealObjective* obj, void*, void* output) {
    FIRE_CHECK(bot->playerState->ammo[0]);
    ENEMY_STATE;
    if ((int)state->lastValue == 1) {
        COPY_POINT(enemy->origin, obj->world->aimTarget);
        obj->world->aimTarget[2] += 32;
        obj->world->controlFlags |= AimPoint;
        REQUEST(WEAPON_SHOTGUN);
        float dir[3], forward[3];
        DIFFERENCE(enemy->origin, bot->origin, dir);
        float distance = NormalizeDistance(dir);
        LIFT(500, 23, 0.002, 200, 8);
        DIFFERENCE(obj->world->aimTarget, bot->origin, dir);
        NormalizeAim(dir);
        AnglesToForwardRightUpVectors(bot->playerState->viewAngles, forward, 0, 0);
        // This shotgun variant subtracts eye height after normalization.
        dir[2] -= 55;
        TIMED_SHOT(skill < 9, 0.2, 0.75);
    } else { UNSEEN; }
}

void AICallback_SHOTGUN_Fire_Check_1(CIdealObjective* obj, void*, void* output) {
    FIRE_CHECK(bot->playerState->ammo[0]);
    ENEMY_STATE;
    if ((int)state->lastValue == 1) {
        float dir[3], forward[3];
        DIFFERENCE(enemy->origin, bot->origin, dir);
        COPY_POINT(enemy->origin, obj->world->aimTarget);
        float distance = NormalizeDistance(dir);
        obj->world->aimTarget[2] += 32;
        LIFT(200, 23, 0.005, 100, 6);
        obj->world->controlFlags |= AimPoint;
        REQUEST(WEAPON_SHOTGUN);
        AIM_FROM_EYES(obj->world->aimTarget);
        TIMED_SHOT(skill < 9, 0.2, 0.85);
    } else { UNSEEN; }
}

void AICallback_RIFLE_Fire_Check_1(CIdealObjective* obj, void*, void* output) {
    FIRE_CHECK(bot->playerState->ammo[5]);
    ENEMY_STATE;
    if ((int)state->lastValue == 1) {
        COPY_POINT(enemy->origin, obj->world->aimTarget);
        obj->world->aimTarget[2] += 32;
        obj->world->controlFlags |= AimPoint;
        REQUEST(WEAPON_RIFLE);
        float dir[3], forward[3];
        DIFFERENCE(enemy->origin, bot->origin, dir);
        float distance = NormalizeDistance(dir);
        LIFT(2000, 6, 0.0005, 200, 3);
        AIM_FROM_EYES(obj->world->aimTarget);
        TIMED_SHOT(skill < 9, 0.2, 0.95);
    } else { UNSEEN; }
}

void AICallback_PISTOL_Fire_Check(CIdealObjective* obj, void*, void* output) {
    FIRE_CHECK(100);
    ENEMY_STATE;
    if ((int)state->lastValue == 1) {
        COPY_POINT(enemy->origin, obj->world->aimTarget);
        obj->world->aimTarget[2] += 32;
        float dir[3], forward[3];
        DIFFERENCE(enemy->origin, bot->origin, dir);
        float distance = NormalizeDistance(dir);
        LIFT(500, 23, 0.002, 200, 3);
        obj->world->controlFlags |= AimPoint;
        bot = obj->world->owner;
        if (GetEntityActiveWeaponIndex(bot) != WEAPON_PISTOL) {
            obj->world->actionButtons |= BotMovement::PistolButton;
            result->result = 0;
            return;
        }
        NormalizeAim(dir);
        AnglesToForwardRightUpVectors(bot->playerState->viewAngles, forward, 0, 0);
        float dot = DOT(forward, dir);
        int skill = obj->world->GetIndexedClampedDigitFromAIString(0);
        if (skill < 9) {
            float last = (int)obj->GetStorageDword(0)*0.1;
            if (last + (9-skill)*0.22 < g_flServer_game_time)
                obj->SetStorageDword(0, (int)(g_flServer_game_time*10));
            else goto done;
            if (dot > 0.75) obj->world->actionButtons |= AttackButton;
        } else if (dot > 0.75) obj->world->actionButtons |= AttackButton;
    } else if (!state->GetStorageWord1(14)) { UNSEEN; }
done:
    result->result = 0;
}

extern "C" NetworkCvar g_cvar_w_sonic_shot_size;
void __cdecl VectorToPitchYawAngles(const float*, float*);

static inline float FastLength(const float* dir) {
    float square = DOT(dir, dir);
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return square;
}

void AICallback_SUPERSONIC_Fire_Check(CIdealObjective* obj, void*, void* output) {
    FIRE_CHECK(bot->playerState->ammo[2] - g_cvar_w_sonic_shot_size.GetInteger());
    ENEMY_STATE;
    if ((int)state->lastValue == 1) {
        COPY_POINT(enemy->origin, obj->world->aimTarget);
        if (enemy->origin[2] > bot->origin[2]) obj->world->aimTarget[2] += 32;
        obj->world->controlFlags |= AimPoint;
        if (GetEntityActiveWeaponIndex(bot) != WEAPON_SUPERSONIC) {
            obj->world->actionButtons |= BotMovement::SupersonicButton;
            result->result = 0;
            return;
        }
        float dir[3], angles[3];
        DIFFERENCE(enemy->origin, bot->origin, dir);
        COPY_POINT(enemy->origin, obj->world->aimTarget);
        VectorToPitchYawAngles(dir, angles);
        DIFFERENCE(angles, bot->playerState->viewAngles, dir);
        dir[2] = 0;
        for (int i = 0; i < 2; ++i) {
            if (dir[i] > 180) dir[i] -= 360;
            else if (dir[i] < -180) dir[i] += 360;
        }
        double error = FastLength(dir);
        if ((float)error < 10) {
            int skill = obj->world->GetIndexedClampedDigitFromAIString(0);
            float last = (int)obj->GetStorageDword(0)*0.1;
            if (last + (9-skill)*0.35 < g_flServer_game_time) {
                obj->SetStorageDword(0, (int)(g_flServer_game_time*10));
                obj->world->actionButtons |= AttackButton;
            }
        }
        result->result = 0;
    } else { UNSEEN; }
}

#define BURST_SHOT(cone) \
    float dot = DOT(forward, dir); \
    int skill = obj->world->GetIndexedClampedDigitFromAIString(0); \
    if (skill < 9) { \
        float start = (int)obj->GetStorageDword(0)*0.1; \
        float stop = (int)obj->GetStorageDword(1)*0.1; \
        if (start < stop) { \
            if (stop < g_flServer_game_time - (9-skill)*0.2) { \
                obj->SetStorageDword(0, (int)(g_flServer_game_time*10)); \
                if (dot > cone) obj->world->actionButtons |= AttackButton; \
            } \
        } else if (start + skill*0.2 + 1.5 < g_flServer_game_time) { \
            if (start > stop) obj->SetStorageDword(1, (int)(g_flServer_game_time*10)); \
            if (dot > cone) obj->world->actionButtons |= AttackButton; \
        } \
    } else if (dot > cone) obj->world->actionButtons |= AttackButton

static __forceinline void CheckBurstFire(CIdealObjective* obj, void* output, int weapon) {
    FIRE_CHECK(bot->playerState->ammo[3]);
    ENEMY_STATE;
    if ((int)state->lastValue == 1) {
        COPY_POINT(enemy->origin, obj->world->aimTarget);
        obj->world->aimTarget[2] += 32;
        obj->world->controlFlags |= AimPoint;
        float dir[3], forward[3];
        DIFFERENCE(enemy->origin, bot->origin, dir);
        float distance = NormalizeDistance(dir);
        LIFT(500, 23, 0.002, 200, 3);
        REQUEST(weapon);
        AIM_FROM_EYES(obj->world->aimTarget);
        BURST_SHOT(0.75);
        result->result = 0;
    } else { UNSEEN; }
}

void AICallback_MACHINEGUN_Fire_Check(CIdealObjective* obj, void*, void* output) {
    CheckBurstFire(obj, output, WEAPON_MACHINEGUN);
}

void AICallback_ELEKTRA_Fire_Check(CIdealObjective* obj, void*, void* output) {
    CheckBurstFire(obj, output, WEAPON_ELEKTRA);
}

// The original timeout leaves a reason string but clears the return code.
#define LAST_SEEN(timeout) \
    float seen = state->ReadFloat(12); \
    if (g_flServer_game_time - seen > timeout) { \
        result->result = 7; \
        result->text = "FIGHTING_END_ENEMY_UNVISIBLE"; \
        goto done; \
    }

void AICallback_HYPERBLASTER_Fire_Check(CIdealObjective* obj, void*, void* output) {
    FIRE_CHECK(bot->playerState->ammo[2]);
    ENEMY_STATE;
    float dir[3], forward[3];
    if ((int)state->lastValue == 1) {
        obj->world->controlFlags |= AimPoint;
        COPY_POINT(enemy->origin, obj->world->aimTarget);
        obj->world->aimTarget[2] += 40;
        REQUEST(WEAPON_HYPERBLASTER);
        AIM_FROM_EYES(obj->world->aimTarget);
        if (DOT(forward, dir) > 0.65) obj->world->actionButtons |= AttackButton;
    } else {
        LAST_SEEN(0.3);
        COPY_POINT(state->points[2], obj->world->aimTarget);
        obj->world->aimTarget[2] += 40;
        obj->world->controlFlags |= AimPoint;
        REQUEST(WEAPON_HYPERBLASTER);
        DIFFERENCE(obj->world->aimTarget, bot->origin, dir);
        NormalizeAim(dir);
        AnglesToForwardRightUpVectors(bot->playerState->viewAngles, forward, 0, 0);
        BURST_SHOT(0.65);
    }
done:
    result->result = 0;
}

static __forceinline void CheckBurstFireWithLastPosition(CIdealObjective* obj, void* output, int weapon) {
    FIRE_CHECK(bot->playerState->ammo[3]);
    ENEMY_STATE;
    float dir[3], forward[3];
    if ((int)state->lastValue == 1) {
        COPY_POINT(enemy->origin, obj->world->aimTarget);
        obj->world->aimTarget[2] += 32;
        obj->world->controlFlags |= AimPoint;
        REQUEST(weapon);
        DIFFERENCE(enemy->origin, bot->origin, dir);
        float distance = NormalizeDistance(dir);
        LIFT(500, 23, 0.002, 200, 8);
        AIM_FROM_EYES(obj->world->aimTarget);
        if (DOT(forward, dir) > 0.75) obj->world->actionButtons |= AttackButton;
    } else {
        LAST_SEEN(0.5);
        REQUEST(weapon);
        COPY_POINT(state->points[2], obj->world->aimTarget);
        obj->world->aimTarget[2] += 32;
        obj->world->controlFlags |= AimPoint;
        AIM_FROM_EYES(obj->world->aimTarget);
        BURST_SHOT(0.75);
    }
done:
    result->result = 0;
}

void AICallback_MACHINEGUN_Fire_Check_1(CIdealObjective* obj, void*, void* output) {
    CheckBurstFireWithLastPosition(obj, output, WEAPON_MACHINEGUN);
}

void AICallback_ELEKTRA_Fire_Check_1(CIdealObjective* obj, void*, void* output) {
    CheckBurstFireWithLastPosition(obj, output, WEAPON_ELEKTRA);
}

extern "C" {
__declspec(dllimport) int __cdecl rand();
extern NetworkCvar g_cvar_ai_trace_stats, g_cvar_w_grenade_speed;
extern NetworkCvar g_cvar_w_blaster_speed, g_cvar_w_missile_speed;
}
void RecordStringAndValueOccurrence(char*, int);

#define TRACE_SITE(line) \
    if (g_cvar_ai_trace_stats.GetInteger()) \
        RecordStringAndValueOccurrence("F:\\prejects\\shine2\\ShineDll\\engine\\server\\game\\gameobjects\\bots\\botaiprocedures\\fire_objectiveprocs.cpp", line)
#define TRACE(start, low, high, end, skip) \
    g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, low, high, end, skip, 0x6000103, 0)
#define CLEAR_SHOT (tr.fraction == 1 || tr.hitObject == enemy)
#define JITTER ((rand() & 32767) * (1.0f / 32767) * 0.08 + 0.92)
#define START_AT(height) \
    COPY_POINT(bot->origin, start); \
    start[2] += height
#define HALFWAY \
    target[0] += enemy->origin[0]; target[1] += enemy->origin[1]; target[2] += enemy->origin[2]; \
    target[0] *= 0.5f; target[1] *= 0.5f; target[2] *= 0.5f; \
    target[2] += 16
#define SHOT_BOX(r) \
    float mins[3] = { -r, -r, -r }, maxs[3] = { r, r, r }
#define PLAYER_BOX \
    float playerMins[3] = { -16, -16, 0 }, playerMaxs[3] = { 16, 16, 64 }

void AICallback_GLAUNCHER_Fire_Check_1(CIdealObjective* obj, void*, void* output) {
    FIRE_CHECK(bot->playerState->ammo[4]);
    ENEMY_STATE;
    if ((int)state->lastValue == 1) {
        COPY_POINT(enemy->origin, obj->world->aimTarget);
        obj->world->aimTarget[2] += 32;
        obj->world->controlFlags |= AimPoint;
        REQUEST(WEAPON_GRENADE_LAUNCHER);
        float dir[3], forward[3], start[3], target[3];
        DIFFERENCE(enemy->origin, bot->origin, dir);
        SHOT_BOX(1);
        PLAYER_BOX;
        float distance = FastLength(dir);
        float speed = g_cvar_w_grenade_speed.numericValue * 0.7;
        if (speed < 1) speed = 1;
        float time = JITTER * (distance / speed);
        PredictBotProjectileTargetPos(enemy, time, target);
        TRACE_SITE(0x414);
        ServerTraceResult tr;
        tr = TRACE(enemy->origin, playerMins, playerMaxs, target, enemy);
        if (tr.fraction != 1) { COPY_POINT(tr.endPosition, target); }
        target[2] += 32;
        START_AT(55);
        TRACE_SITE(0x41b);
        tr = TRACE(start, mins, maxs, target, bot);
        if (!CLEAR_SHOT) {
            HALFWAY;
            TRACE_SITE(0x424);
            tr = TRACE(start, mins, maxs, target, bot);
            if (!CLEAR_SHOT) {
                COPY_POINT(enemy->origin, obj->world->aimTarget);
                obj->world->aimTarget[2] += 16;
            } else { COPY_POINT(target, obj->world->aimTarget); }
        } else { COPY_POINT(target, obj->world->aimTarget); }
        DIFFERENCE(enemy->origin, bot->origin, dir);
        NormalizeAim(dir);
        AnglesToForwardRightUpVectors(bot->playerState->viewAngles, forward, 0, 0);
        TIMED_SHOT(skill < 9, 0.35, 0.85);
    } else { UNSEEN; }
}

#define ROCKET_BOX \
    float shotBounds[2][3]; \
    shotBounds[1][0] = -1; shotBounds[1][1] = -1; shotBounds[1][2] = -1; \
    shotBounds[0][0] = 1; shotBounds[0][1] = 1; shotBounds[0][2] = 1
#define ROCKET_SHOT(cone) \
    AIM_FROM_EYES(obj->world->aimTarget); \
    TRY_SHOT(skill < 9, 0.35, cone)
#define LAST_ROCKET(timeout, cone) \
    LAST_SEEN(timeout); \
    COPY_POINT(state->points[2], obj->world->aimTarget); \
    obj->world->aimTarget[2] += 32; \
    obj->world->controlFlags |= AimPoint; \
    REQUEST(WEAPON_ROCKET_LAUNCHER); \
    ROCKET_SHOT(cone)

void AICallback_RLAUNCHER_Fire_Check_1(CIdealObjective* obj, void*, void* output) {
    FIRE_CHECK(bot->playerState->ammo[1]);
    ENEMY_STATE;
    float dir[3], forward[3];
    if ((int)state->lastValue == 1) {
        COPY_POINT(enemy->origin, obj->world->aimTarget);
        obj->world->controlFlags |= AimPoint;
        REQUEST(WEAPON_ROCKET_LAUNCHER);
        float start[3], target[3];
        DIFFERENCE(enemy->origin, bot->origin, dir);
        ROCKET_BOX;
        float time = FastLength(dir) / g_cvar_w_missile_speed.numericValue;
        time *= (rand() & 32767) * (1.0f / 32767) * 0.1 + 0.9;
        dir[0] = time*enemy->velocity[0];
        dir[1] = time*enemy->velocity[1];
        dir[2] = time*enemy->velocity[2];
        target[0] = enemy->origin[0] + dir[0];
        target[1] = enemy->origin[1] + dir[1];
        target[2] = enemy->origin[2] + dir[2] + 32;
        START_AT(55);
        TRACE_SITE(0x4b2);
        ServerTraceResult tr;
        tr = TRACE(start, shotBounds[1], shotBounds[0], target, bot);
        if (!CLEAR_SHOT) {
            HALFWAY;
            START_AT(55);
            TRACE_SITE(0x4bd);
            tr = TRACE(start, shotBounds[1], shotBounds[0], target, bot);
            if (!CLEAR_SHOT) {
                COPY_POINT(enemy->origin, obj->world->aimTarget);
            } else {
                COPY_POINT(target, obj->world->aimTarget);
                obj->world->aimTarget[2] -= 10;
            }
        } else {
            COPY_POINT(target, obj->world->aimTarget);
            obj->world->aimTarget[2] -= 10;
        }
        obj->world->controlFlags |= AimPoint;
        ROCKET_SHOT(0.85);
    } else { LAST_ROCKET(0.6, 0.85); }
done:
    result->result = 0;
}

void AICallback_RLAUNCHER_Fire_Check_2(CIdealObjective* obj, void*, void* output) {
    FIRE_CHECK(bot->playerState->ammo[1]);
    ENEMY_STATE;
    float dir[3], forward[3];
    if ((int)state->lastValue == 1) {
        COPY_POINT(enemy->origin, obj->world->aimTarget);
        obj->world->controlFlags |= AimPoint;
        REQUEST(WEAPON_ROCKET_LAUNCHER);
        float start[3], target[3];
        DIFFERENCE(enemy->origin, bot->origin, dir);
        ROCKET_BOX;
        PLAYER_BOX;
        float distance = FastLength(dir);
        float speed = g_cvar_w_missile_speed.numericValue;
        float time = distance / speed;
        time *= JITTER;
        PredictBotProjectileTargetPos(enemy, time, target);
        TRACE_SITE(0x52a);
        ServerTraceResult tr;
        tr = TRACE(enemy->origin, playerMins, playerMaxs, target, enemy);
        if (tr.fraction != 1) { COPY_POINT(tr.endPosition, target); }
        target[2] += 32;
        if ((enemy->flags & BotMovement::Grounded) && distance < 512 && bot->origin[2]+64 < enemy->origin[2])
            target[2] += 10;
        START_AT(55);
        TRACE_SITE(0x535);
        tr = TRACE(start, shotBounds[1], shotBounds[0], target, bot);
        if (!CLEAR_SHOT) {
            HALFWAY;
            TRACE_SITE(0x53f);
            tr = TRACE(start, shotBounds[1], shotBounds[0], target, bot);
            if (!CLEAR_SHOT) { COPY_POINT(enemy->origin, obj->world->aimTarget); }
            else { COPY_POINT(target, obj->world->aimTarget); }
        } else { COPY_POINT(target, obj->world->aimTarget); }
        obj->world->controlFlags |= AimPoint;
        ROCKET_SHOT(0.75);
    } else { LAST_ROCKET(1.5, 0.75); }
done:
    result->result = 0;
}

#define SUPPRESSIVE_BURST \
    if (DOT(forward, dir) > 0.65) { \
        int skill = obj->world->GetIndexedClampedDigitFromAIString(0); \
        float begin = (int)obj->GetStorageDword(0)*0.1; \
        float stop = (int)obj->GetStorageDword(1)*0.1; \
        if (begin < stop) { \
            if (stop < g_flServer_game_time - (9-skill)*0.2) { \
                obj->SetStorageDword(0, (int)(g_flServer_game_time*10)); \
                obj->world->actionButtons |= AttackButton; \
            } \
        } else if (begin + skill*0.2 + 1.5 < g_flServer_game_time) { \
            if (begin > stop) obj->SetStorageDword(1, (int)(g_flServer_game_time*10)); \
            obj->world->actionButtons |= AttackButton; \
        } \
    }

void AICallback_HYPERBLASTER_Fire_Check_1(CIdealObjective* obj, void*, void* output) {
    FIRE_CHECK(bot->playerState->ammo[2]);
    ENEMY_STATE;
    float dir[3];
    if ((int)state->lastValue == 1) {
        float forward[3];
        obj->world->controlFlags |= AimPoint;
        COPY_POINT(enemy->origin, obj->world->aimTarget);
        obj->world->aimTarget[2] += 40;
        REQUEST(WEAPON_HYPERBLASTER);
        float start[3], target[3];
        DIFFERENCE(enemy->origin, bot->origin, dir);
        SHOT_BOX(1);
        float distance = FastLength(dir);
        float speed = g_cvar_w_blaster_speed.numericValue;
        if (speed < 1) speed = 1;
        float time = JITTER * (distance / speed);
        dir[0] = time*enemy->velocity[0];
        dir[1] = time*enemy->velocity[1];
        dir[2] = time*enemy->velocity[2];
        target[0] = enemy->origin[0] + dir[0];
        target[1] = enemy->origin[1] + dir[1];
        target[2] = enemy->origin[2] + dir[2] + 40;
        START_AT(40);
        TRACE_SITE(0x2e6);
        ServerTraceResult tr;
        tr = TRACE(start, mins, maxs, target, bot);
        if (!CLEAR_SHOT) {
            dir[0] *= 0.5f; dir[1] *= 0.5f; dir[2] *= 0.5f;
            target[0] = enemy->origin[0] + dir[0];
            target[1] = enemy->origin[1] + dir[1];
            target[2] = enemy->origin[2] + dir[2] + 40;
            START_AT(40);
            TRACE_SITE(0x2f1);
            tr = TRACE(start, mins, maxs, target, bot);
            if (!CLEAR_SHOT) {
                COPY_POINT(enemy->origin, obj->world->aimTarget);
                obj->world->aimTarget[2] += 42;
            } else { COPY_POINT(target, obj->world->aimTarget); }
        } else { COPY_POINT(target, obj->world->aimTarget); }
        AIM_FROM_EYES(obj->world->aimTarget);
        if (DOT(forward, dir) > 0.65) obj->world->actionButtons |= AttackButton;
    } else {
        float forward[3];
        LAST_SEEN(0.6);
        COPY_POINT(state->points[2], obj->world->aimTarget);
        obj->world->aimTarget[2] -= 5;
        obj->world->controlFlags |= AimPoint;
        REQUEST(WEAPON_HYPERBLASTER);
        DIFFERENCE(obj->world->aimTarget, bot->origin, dir);
        NormalizeAim(dir);
        AnglesToForwardRightUpVectors(bot->playerState->viewAngles, forward, 0, 0);
        SUPPRESSIVE_BURST;
    }
done:
    result->result = 0;
}

void AICallback_HYPERBLASTER_Fire_Check_2(CIdealObjective* obj, void*, void* output) {
    FIRE_CHECK(bot->playerState->ammo[2]);
    ENEMY_STATE;
    float dir[3];
    if ((int)state->lastValue == 1) {
        float forward[3];
        obj->world->controlFlags |= AimPoint;
        COPY_POINT(enemy->origin, obj->world->aimTarget);
        obj->world->aimTarget[2] += 40;
        float start[3], target[3], end[3];
        DIFFERENCE(enemy->origin, bot->origin, dir);
        SHOT_BOX(4);
        PLAYER_BOX;
        float distance = FastLength(dir);
        float speed = g_cvar_w_blaster_speed.numericValue;
        if (speed < 1) speed = 1;
        float time = JITTER * (distance / speed);
        PredictBotProjectileTargetPos(enemy, time, target);
        COPY_POINT(enemy->origin, start);
        start[2] += 18;
        COPY_POINT(target, end);
        end[2] += 18;
        TRACE_SITE(0x35c);
        ServerTraceResult tr;
        tr = TRACE(start, playerMins, playerMaxs, end, enemy);
        if (tr.fraction != 1) { COPY_POINT(tr.endPosition, target); }
        else { COPY_POINT(end, target); }
        target[2] += 14;
        START_AT(40);
        TRACE_SITE(0x366);
        tr = TRACE(start, mins, maxs, target, bot);
        if (!CLEAR_SHOT) {
            HALFWAY;
            TRACE_SITE(0x370);
            tr = TRACE(start, mins, maxs, target, bot);
            if (!CLEAR_SHOT) {
                COPY_POINT(enemy->origin, obj->world->aimTarget);
                obj->world->aimTarget[2] += 40;
            } else { COPY_POINT(target, obj->world->aimTarget); }
        } else { COPY_POINT(target, obj->world->aimTarget); }
        REQUEST(WEAPON_HYPERBLASTER);
        DIFFERENCE(obj->world->aimTarget, bot->origin, dir);
        NormalizeAim(dir);
        AnglesToForwardRightUpVectors(bot->playerState->viewAngles, forward, 0, 0);
        if (DOT(forward, dir) > 0.65) obj->world->actionButtons |= AttackButton;
        result->result = 0;
    } else {
        float forward[3];
        float seen = state->ReadFloat(12);
        if (g_flServer_game_time - seen > 0.6) {
            result->result = 7;
            result->text = "FIGHTING_END_ENEMY_UNVISIBLE";
            return;
        }
        COPY_POINT(state->points[2], obj->world->aimTarget);
        obj->world->aimTarget[2] += 32;
        obj->world->controlFlags |= AimPoint;
        REQUEST(WEAPON_HYPERBLASTER);
        AIM_FROM_EYES(obj->world->aimTarget);
        SUPPRESSIVE_BURST;
    }
}

float ScoreWeaponRangeEffectiveness(int weapon, float distance) {
    float score = 0;
    switch (weapon) {
    case WEAPON_PISTOL:
        if (distance < 2000) {
            if (distance > 1000) score = (2000-distance)*0.001;
            else score = distance*0.001;
        }
        break;
    case WEAPON_MACHINEGUN:
        if (distance < 1000) score = (1000-distance)*0.001;
        break;
    case WEAPON_SHOTGUN:
    case WEAPON_GRENADE_LAUNCHER:
        if (distance < 500) score = (500-distance)*0.002;
        break;
    case WEAPON_RIFLE:
        if (distance < 1000) score = distance*0.001;
        else score = 1;
        break;
    case WEAPON_ROCKET_LAUNCHER:
        if (distance < 2500) {
            if (distance > 500) score = (2500-distance)*0.0005;
            else score = distance*0.002;
        }
        break;
    case WEAPON_HYPERBLASTER:
        if (distance < 3000) score = (3000-distance)*0.00033;
        break;
    case WEAPON_ELEKTRA:
        if (distance < 6000) {
            if (distance > 1000) score = (6000-distance)*0.0002;
            else score = 1;
        }
        break;
    case WEAPON_SUPERSONIC:
        if (distance < 3000) {
            if (distance > 1000) score = (3000-distance)*0.0005;
            else score = distance*0.001;
        }
        break;
    }
    return score;
}

extern "C" __declspec(dllimport) int __cdecl _strnicmp(const char*, const char*, unsigned);

int SelectBotFightingWeapon(CIdealObjective* obj, WeaponEvaluator evaluate) {
    if (!evaluate) return -2;
    if (!obj) return -2;
    CEntity* bot = obj->world->owner;
    if (bot->health <= 0) return -1;
    ShineIntrusiveLink* head = &obj->world->buckets[IdealKind::Objective];
    for (ShineIntrusiveLink* p = head->next; p != head; p = p->next) {
        CIdealObjective* other = (CIdealObjective*)((char*)p - 0x20);
        if (other != obj && (IsWeaponFireActionName(other) || !_strnicmp(other->name, "OB_Fighting", 10)))
            return -1;
    }
    CIdealCircumstance* nearest = (CIdealCircumstance*)obj->GetCircumstance("C_Nearst_Enemy", 0);
    if (nearest && nearest->lastValue > 0) obj->enemy = (CEntity*)nearest->ReadDword(0);
    else obj->enemy = bot;
    int first, firstScore, second, secondScore, third, thirdScore;
    evaluate(obj, &first, &firstScore, &second, &secondScore, &third, &thirdScore);
    int weapon = second, score = secondScore;
    if (firstScore > score) {
        weapon = first;
        score = firstScore;
    }
    if (thirdScore > score) weapon = third;
    obj->world->actionButtons = BotMovement::AddCombatWeaponRequest(obj->world->actionButtons, weapon);
    return weapon;
}
