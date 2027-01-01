#include "ideal_classes.h"
#include "bot_movement.h"
#include "entity_client.h"
#include "guard.h"
#include "bot_path.h"
#include "server_services.h"
#include "console_variables.h"
#include "ai_weapon_helpers.h"
#include "server_trace.h"

void RecordStringAndValueOccurrence(char*, int);
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);
extern "C" {
__declspec(dllimport) int __cdecl rand();
double __cdecl fabs(double);
extern NetworkCvar g_cvar_ai_trace_stats, g_cvar_w_missile_speed;
extern NetworkCvar g_cvar_w_missile_size, g_cvar_w_missile_damage_radius;
extern int g_nAiRLauncherFireCheck3Line;
}
#pragma intrinsic(fabs)

#define RANDOM_UNIT ((rand() & 32767) * (1.0f / 32767))
#define DOT(a, b) ((a)[0] * (b)[0] + (a)[1] * (b)[1] + (a)[2] * (b)[2])

// Separate operands keep VC6 from merging the two foot-aim branches.
// The linker pools this COMDAT with the 30.0f literal at 0x10156410.
__declspec(selectany) extern const float kRocketAimDrop = 30.0f;

using namespace BotMovement;

#define COPY_POINT(src, dst) \
    (dst)[0] = (src)[0]; \
    (dst)[1] = (src)[1]; \
    (dst)[2] = (src)[2]
#define DIFFERENCE(a, b, v) \
    (v)[0] = (a)[0] - (b)[0]; \
    (v)[1] = (a)[1] - (b)[1]; \
    (v)[2] = (a)[2] - (b)[2]
#define REQUEST_LAUNCHER() \
    if (!CheckOrRequestBotWeapon(WEAPON_ROCKET_LAUNCHER, bot, obj)) { \
        result->result = 0; \
        return; \
    }
#define TRY_SHOT(dot) \
    int skill = obj->world->GetIndexedClampedDigitFromAIString(0); \
    if (skill < 9) { \
        float last = (int)obj->GetStorageDword(0) * 0.1; \
        if (last + (9 - skill) * 0.35 < g_flServer_game_time) { \
            obj->SetStorageDword(0, (int)(g_flServer_game_time * 10)); \
            if (dot > 0.75) obj->world->actionButtons |= AttackButton; \
        } \
    } else if (dot > 0.75) { \
        obj->world->actionButtons |= AttackButton; \
    }

static inline float FastSqrt(float square) {
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return square;
}

#define TRACE_SITE(line) \
    if (g_cvar_ai_trace_stats.GetInteger()) { \
        RecordStringAndValueOccurrence( \
            "F:\\prejects\\shine2\\ShineDll\\engine\\server\\game\\gameobjects\\bots\\botaiprocedures\\fire_objectiveprocs.cpp", \
            line); \
    }
#define TRACE_BOX(start, low, high, end, skip) \
    g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, low, high, end, skip, mask, 0)
#define TRACE_SHOT(n, point) \
    TRACE_SITE(n); \
    MARK(n + 1); \
    tr = TRACE_BOX(start, mins, maxs, point, bot)
#define CLEAR_SHOT (tr.fraction == 1 || tr.hitObject == enemy)
#define MARK(n) g_nAiRLauncherFireCheck3Line = n
#define PREDICT(n, when) \
    data->values[0] = when; \
    MARK(n); \
    data->Dispatch(0); \
    COPY_POINT(data->vectors[0], target); \
    target[2] += 32; \
    if (target[2] > bot->origin[2]) target[2] += 16

static inline bool WithinSplash(float* a, float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    if (x * x + y * y + z * z > radius * radius) return false;
    return true;
}

#define SPLASH_AIM(n, height, drop) \
    if ((enemy->flags & Grounded) && bot->origin[2] >= height) { \
        COPY_POINT(target, obj->world->aimTarget); \
        obj->world->aimTarget[2] -= drop; \
    } else { \
        COPY_POINT(target, above); \
        above[2] += radius; \
        TRACE_SITE(n); \
        MARK(n + 1); \
        overhead = TRACE_BOX(target, mins, maxs, above, enemy); \
        if (overhead.fraction != 1) { \
            COPY_POINT(overhead.endPosition, obj->world->aimTarget); \
        } else { \
            COPY_POINT(target, obj->world->aimTarget); \
        } \
    }

static inline void NormalizeAim(float* dir) {
    float square = dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2];
    float half = square * 0.5f;
    unsigned& bits = *(unsigned*)&square;
    bits = 0x5f3759df - (bits >> 1);
    float scale = square;
    scale *= 1.5f - half * scale * scale;
    if (scale) {
        dir[0] *= scale;
        dir[1] *= scale;
        dir[2] *= scale;
    }
}

extern "C" void AICallback_RLAUNCHER_Fire_Check_3(CIdealObjective* obj, void*, void* output) {
    int mask = 0x6000103;
    SHINE_GUARD("AIF_OBJ_RLAUNCHER_Fire_Check_3") {
        CIdealProcedure* result = (CIdealProcedure*)output;
        CEntity* bot = obj->world->owner;
        MARK(0x5d1);
        result->result = CheckBotWeaponFireConditions(obj, bot, bot->playerState->ammo[1], &result->text);
        if (result->result) return;

        MARK(0x5d4);
        obj->ValidateEnemy();
        CEntity* enemy = (CEntity*)obj->enemy;
        if (!enemy) {
            result->result = 12;
            result->text = "FIGHTING_END_NO_ENEMY";
            return;
        }

        MARK(0x5dc);
        CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", enemy);
        if (!state) {
            result->result = 12;
            result->text = "FIGHTING_END_NO_ENEMY";
            return;
        }

        MARK(0x5e3);
        CIdealObject* prediction = obj->GetCircumstance("C_EnemyPredict", enemy);
        int visible = (int)state->lastValue;
        float start[3], target[3];
        float size = g_cvar_w_missile_size.numericValue + 0.5;
        float mins[3], maxs[3];
        mins[0] = mins[1] = mins[2] = -size;
        maxs[0] = maxs[1] = maxs[2] = size;
        float playerMins[3] = {-16, -16, 0}, playerMaxs[3] = {16, 16, 64};
        COPY_POINT(bot->origin, start);
        start[2] += bot->playerState->viewHeight;
        if (!state->ReadFloat(6)) {
            result->result = 1;
            result->text = "FIGHTING_END_ENEMY_DIE";
            return;
        }

        ServerTraceResult tr;
        if (visible == 1) {
            float dir[3], forward[3];
            float delta[3];
            COPY_POINT(enemy->origin, obj->world->aimTarget);
            obj->world->controlFlags |= AimPoint;
            MARK(0x5fb);
            REQUEST_LAUNCHER();

            DIFFERENCE(enemy->origin, bot->origin, delta);
            float distance = FastSqrt(DOT(delta, delta));
            float speed = g_cvar_w_missile_speed.numericValue;
            float time = (RANDOM_UNIT * 0.08 + 0.92) * (distance / speed);
            MARK(0x607);
            PredictBotProjectileTargetPos(enemy, time, target);
            TRACE_SITE(0x608);
            MARK(0x609);
            tr = TRACE_BOX(enemy->origin, playerMins, playerMaxs, target, enemy);
            if (tr.fraction != 1) {
                COPY_POINT(tr.endPosition, target);
            }

            // Blend long shots with the enemy movement prediction.
            if (time > 0.4 && (enemy->flags & Grounded) && prediction) {
                float lead = (RANDOM_UNIT + 1.0) * 0.4;
                if (time > lead && prediction->extended) {
                    CIdealExtendedData* data = prediction->extended;
                    data->values[0] = g_flServer_game_time + time;
                    MARK(0x617);
                    data->Dispatch(0);
                    COPY_POINT(data->vectors[0], dir);
                    float remain = time - lead;
                    dir[0] = remain * dir[0];
                    dir[1] = remain * dir[1];
                    dir[2] = remain * dir[2];
                    target[0] = dir[0] + target[0] * lead;
                    target[1] = dir[1] + target[1] * lead;
                    target[2] = dir[2] + target[2] * lead;
                    float inv = 1.0f / time;
                    target[0] *= inv;
                    target[1] *= inv;
                    target[2] *= inv;
                }
            }

            int enemyFlags = enemy->flags;
            target[2] += 32;
            if ((enemyFlags & Grounded) && distance < 512 && target[2] > bot->origin[2] + 40) target[2] += 10;
            DIFFERENCE(target, start, dir);
            NormalizeAim(dir);

            float radius = g_cvar_w_missile_damage_radius.numericValue * 0.7 + 8.0;
            float beyond[3], above[3];
            ServerTraceResult overhead;
            float dx, dy, dz;
            beyond[0] = target[0] + (dx = dir[0] * radius);
            beyond[1] = target[1] + (dy = dir[1] * radius);
            beyond[2] = target[2] + (dz = dir[2] * radius);
            TRACE_SHOT(0x62e, beyond);
            if (CLEAR_SHOT) {
                SPLASH_AIM(0x640, target[2], kRocketAimDrop);
            } else if (WithinSplash(tr.endPosition, target, radius)) {
                COPY_POINT(tr.endPosition, obj->world->aimTarget);
            } else {
                // Retry halfway between the predicted and current positions.
                float sumX = target[0] + enemy->origin[0];
                target[1] += enemy->origin[1];
                target[2] += enemy->origin[2];
                target[0] = sumX * 0.5f;
                target[1] *= 0.5f;
                target[2] *= 0.5f;
                target[2] += 16;
                beyond[0] = target[0] + dx;
                beyond[1] = target[1] + dy;
                beyond[2] = target[2] + dz;
                ServerTraceResult midpointTrace;
                TRACE_SITE(0x662);
                MARK(0x663);
                midpointTrace = TRACE_BOX(start, mins, maxs, beyond, bot);
                if (midpointTrace.fraction == 1 || midpointTrace.hitObject == enemy) {
                    SPLASH_AIM(0x674, enemy->origin[2], 30.0f);
                } else if (WithinSplash(midpointTrace.endPosition, target, radius)) {
                    COPY_POINT(midpointTrace.endPosition, obj->world->aimTarget);
                } else {
                    COPY_POINT(enemy->origin, obj->world->aimTarget);
                }
            }
            obj->world->controlFlags |= AimPoint;
            DIFFERENCE(obj->world->aimTarget, bot->origin, dir);
            dir[2] -= 55;
            NormalizeAim(dir);
            AnglesToForwardRightUpVectors(bot->playerState->viewAngles, forward, 0, 0);
            MARK(0x6a5);
            float dot = DOT(forward, dir);
            TRY_SHOT(dot);
        } else {
            float dir[3], forward[3];
            float seen = state->ReadFloat(11);
            if (g_flServer_game_time - seen > 32) {
                result->result = 7;
                result->text = "FIGHTING_END_ENEMY_UNVISIBLE";
                return;
            }

            bool found = false;
            CIdealExtendedData* data;
            if (prediction) {
                data = prediction->extended;
                if (bot->playerState->ammo[1] > 2 && data) {
                    seen = state->ReadFloat(11);
                    float age = g_flServer_game_time - seen;
                    float now = g_flServer_game_time;
                    PREDICT(0x6ca, now);
                    TRACE_SITE(0x6cf);
                    tr = TRACE_BOX(start, mins, maxs, target, bot);
                    if (CLEAR_SHOT) {
                        if (age < 6.0) {
                            COPY_POINT(target, obj->world->aimTarget);
                            found = true;
                            goto savePrediction;
                        } else {
                            float offset = 1;
                            int tries = (int)(RANDOM_UNIT * 10);
                            int i = 0;
                            COPY_POINT(target, dir);
                            for (; offset < age && i < tries; ++i) {
                                PREDICT(0x6e6, g_flServer_game_time - offset);
                                TRACE_SHOT(0x6eb, target);
                                if (!CLEAR_SHOT) {
                                    // Aim at the last clear sample; retain the blocked sample in target.
                                    COPY_POINT(dir, obj->world->aimTarget);
                                    found = true;
                                    break;
                                }
                                COPY_POINT(target, dir);
                                offset += 0.5;
                            }
                        }
                    } else {
                        float delta[3];
                        DIFFERENCE(target, bot->origin, delta);
                        float flightSpeed = g_cvar_w_missile_speed.numericValue;
                        // Preserve the x87 addition order used for this flight time.
                        float distance = FastSqrt(delta[0] * delta[0] + (delta[1] * delta[1] + delta[2] * delta[2]));
                        PREDICT(0x704, g_flServer_game_time + distance / flightSpeed + 0.3);
                        TRACE_SHOT(0x709, target);
                        if (CLEAR_SHOT) {
                            COPY_POINT(target, obj->world->aimTarget);
                            found = true;
                        } else if (bot->origin[2] + 64 < target[2] && age < 4) {
                            COPY_POINT(target, dir);
                            dir[2] -= 67;
                            TRACE_SHOT(0x71b, dir);
                            if (CLEAR_SHOT) {
                                COPY_POINT(dir, target);
                                COPY_POINT(dir, obj->world->aimTarget);
                                found = true;
                            }
                        } else if (age > 10 && RANDOM_UNIT > 0.7) {
                            PREDICT(0x730, g_flServer_game_time - age);
                            TRACE_SHOT(0x735, target);
                            if (CLEAR_SHOT) {
                                COPY_POINT(target, obj->world->aimTarget);
                                found = true;
                            }
                        }
                    }
                }

                if (!found) goto tryStoredPoint;
            savePrediction:
                COPY_POINT(target, obj->point);
                obj->SetStorageDword(2, 1);
                goto checkLastSight;
            tryStoredPoint:
                if (obj->GetStorageDword(2)) {
                    COPY_POINT(obj->point, target);
                    TRACE_SHOT(0x74e, target);
                    if (CLEAR_SHOT) {
                        COPY_POINT(target, obj->world->aimTarget);
                        found = true;
                    } else {
                        obj->SetStorageDword(2, 0);
                    }
                }
            checkLastSight:
                if (!found) {
                    COPY_POINT(state->points[2], dir);
                    seen = state->ReadFloat(11);
                    if (seen + 3.0 > g_flServer_game_time) {
                        dir[2] += 32;
                        if (dir[2] > bot->origin[2]) dir[2] += 16;
                        TRACE_SHOT(0x76c, dir);
                        if (CLEAR_SHOT) {
                            COPY_POINT(dir, obj->world->aimTarget);
                            found = true;
                        }
                    }
                }
            }

            if (!found) {
                MARK(0x77e);
                CheckOrRequestBotWeapon(WEAPON_ROCKET_LAUNCHER, bot, obj);
                COPY_POINT(state->points[2], obj->world->aimTarget);
                obj->world->controlFlags |= AimPoint;
                obj->world->aimTarget[2] += 8;
                return;
            }
            obj->world->controlFlags |= AimPoint;
            REQUEST_LAUNCHER();
            DIFFERENCE(obj->world->aimTarget, bot->origin, dir);
            dir[2] -= 55;
            NormalizeAim(dir);
            AnglesToForwardRightUpVectors(bot->playerState->viewAngles, forward, 0, 0);
            float dot = DOT(forward, dir);
            if (!(bot->flags & BotMovement::OnLadder) && !(obj->world->controlFlags & BotMovement::FaceLadder)) {
                TRY_SHOT(dot);
            }
        }
        result->result = 0;
    }
    catch (char* message) {
        throw message;
    }
    catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_nAiRLauncherFireCheck3Line);
        throw;
    }
}
