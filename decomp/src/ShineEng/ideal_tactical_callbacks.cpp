#include "ideal_actor_callbacks.h"
#include "class_metadata.h"
#include "entity_client.h"
#include "guard.h"
#include "bot_movement.h"

void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

extern "C" {
__declspec(dllimport) int __cdecl rand();
double __cdecl fabs(double);
double __cdecl sin(double);
#pragma intrinsic(fabs, sin)

void ApplyBotImpulseDamageAtPosition(CEntity*, float, float*);
float EvalTrigWeightCurve(float);

// Keep this expression at the call site for the original x87 evaluation order.
#define RANDOM_FRACTION() ((rand() & 32767) * (1.0f / 32767))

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

static inline void CopyPosition(float* dst, float* src) {
    dst[0] = src[0];
    dst[1] = src[1];
    dst[2] = src[2];
}

static inline bool WithinHorizontalRadius(float* a, float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    if (y*y + x*x > radius*radius) return false;
    return true;
}

// Slot60 takes the raw float arguments as 32-bit words.
static const int delayBits = 0x3e4ccccd;   // 0.2f
static const int weightBits = 0x3f800000;  // 1.0f

static inline void SendPartnerEvent(CEntity* source, CEntity* target, int subtype) {
    IdealEventRecord* event = (IdealEventRecord*)source->Slot60(
        40, subtype, delayBits, weightBits, 2, 0);
    if (event) {
        event->SetTarget(target);
        event->SetSource(source);
    }
}

static inline void ScaleVelocity(float* v, float scale) {
    v[0] *= scale;
    v[1] *= scale;
    v[2] *= scale;
}

// Keep the in-place and out-of-place products separate for VC6 x87 ordering.
static inline void ScalePoint(float* point, float* dir, float distance) {
    point[0] = distance * dir[0];
    point[1] = dir[1] * distance;
    point[2] = dir[2] * distance;
}

static inline void ScaleOffset(float distance, float* dir, float* point) {
    point[0] = distance * dir[0];
    point[1] = distance * dir[1];
    point[2] = distance * dir[2];
}

extern NetworkCvar g_cvar_ai_write_bot_log;
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
CEntity* FindNextEntityByClassIdInRadius(CEntity*, float*, float, int);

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

// The intermediate product preserves the original x87 multiplication order.
static inline float ProjectileInverseLength(float square) {
    float half = square * 0.5f;
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    float first = half * scale;
    return scale * (1.5f - first * scale);
}

static inline void NormalizeProjectileDirection(float* dir) {
    float scale = ProjectileInverseLength(dir[2]*dir[2] + dir[1]*dir[1] + dir[0]*dir[0]);
    if (scale != 0) {
        dir[0] = scale * dir[0];
        dir[1] = scale * dir[1];
        dir[2] = scale * dir[2];
    }
}

void AICallback_EE_MAN_Process_EventEntry(CIdealObjective* obj, IdealEventRecord* event) {
    CEntity* bot = obj->world->owner;
    if (!event || bot->health <= 0) return;
    float pos[3];
    CopyPosition(pos, bot->origin);
    if (obj->defended) {
        CEntity* other = (CEntity*)obj->defended;
        CopyPosition(pos, other->origin);
    }
    if (event->type != 40) return;
    obj->SetStorageDword(2, (int)g_flServer_game_time);
    switch (event->subtype) {
    case 1:
        if (obj->GetStorageDword(0) != 1) obj->SetStorageDword(0, 0);
        break;
    case 2:
        if (WithinRadius(bot->origin, pos, 160)) obj->SetStorageDword(0, 1);
        break;
    case 3: obj->SetStorageDword(1, 0); break;
    case 4: obj->SetStorageDword(1, 1); break;
    case 5:
        if (WithinRadius(bot->origin, pos, 80)) {
            float forward[3];
            AnglesToForwardRightUpVectors(bot->playerState->viewAngles, forward, 0, 0);
            forward[2] = 0;
            Normalize(forward);
            ScalePoint(forward, forward, bot->maxs[0] * 2 + 4);
            float point[3];
            point[0] = bot->origin[0] + forward[0];
            point[1] = bot->origin[1] + forward[1];
            point[2] = bot->origin[2] + forward[2] + 32;
            ApplyBotImpulseDamageAtPosition(bot, event->weight, point);
            CIdealObject* goal = obj->LookupIdealObjectInBucket("EE_OB_MAN_Deer", 0, 3, true);
            if (goal) goal->SetStorageDword(0, 120);
        }
        break;
    case 6: obj->SetStorageDword(1, 2); break;
    }
}

void AICallback_EE_MAN_Deer_Think(CIdealObjective* obj) {
    obj->nextThink = g_flServer_game_time + 0.1;
    CEntity* bot = obj->world->owner;
    CIdealObjective* play = (CIdealObjective*)obj->parentGoal;
    CEntity* partner = (CEntity*)((CIdealObjective*)play->parentGoal)->defended;
    if (!partner || !obj->GetCircumstance("C_EnemyState", partner)) return;
    float dir[3];
    dir[0] = partner->origin[0] - bot->origin[0];
    dir[1] = partner->origin[1] - bot->origin[1];
    dir[2] = partner->origin[2] - bot->origin[2];
    Normalize(dir);
    dir[2] -= 0.3;
    if (fabs(dir[0]) > fabs(dir[1])) dir[1] *= 2;
    else dir[0] *= 2;
    dir[0] *= 200;
    dir[1] *= 200;
    dir[2] *= 200;
    if (bot->flags & BotMovement::Grounded) {
        bot->velocity[0] += dir[0];
        bot->velocity[1] += dir[1];
        bot->velocity[2] += dir[2];
        ScaleVelocity(bot->velocity, 0.5f);
    }
    int amplitude = obj->GetStorageDword(1);
    int current = obj->GetStorageDword(0);
    int phase = obj->GetStorageDword(2);
    if (amplitude < 50) amplitude = (int)(amplitude + RANDOM_FRACTION() * 18 - 6);
    else amplitude = (int)(amplitude - RANDOM_FRACTION() * 18 + 6);
    obj->SetStorageDword(1, amplitude);
    float target = sin(g_flServer_game_time * 6 + phase * 0.02) * amplitude;
    if (current > target) {
        current -= (current - target) * 0.3 + 18.0;
        if (current < target) current = (int)target;
    } else {
        current = (int)(current + (target - current) * 0.3 + 18.0);
        if (current > target) current = (int)target;
    }
    obj->SetStorageDword(0, current);
    if (phase < 0) phase = (int)(phase + RANDOM_FRACTION() * 28 - 12);
    else phase = (int)(phase - RANDOM_FRACTION() * 28 + 12);
    obj->SetStorageDword(2, phase);
    float frequency = (int)obj->GetStorageDword(3) * 0.1;
    float deadline = (int)obj->GetStorageDword(4) * 0.1;
    if (deadline < g_flServer_game_time) {
        obj->SetStorageDword(4, (int)((g_flServer_game_time + RANDOM_FRACTION() * 7 + 2) * 10));
        frequency = RANDOM_FRACTION() * 6 + 2;
        obj->SetStorageDword(3, (int)(frequency * 10));
    }
    if (sin(g_flServer_game_time * frequency) > 0.8) {
        IdealEventRecord* event = (IdealEventRecord*)partner->Slot60(39, 5, delayBits, weightBits, 2, 0);
        if (event) {
            event->weight = RANDOM_FRACTION() * 100 + 20;
            event->SetTarget(bot);
            event->SetSource(partner);
        }
    }
}

void AICallback_EE_MAN_Bill_Think(CIdealObjective* obj) {
    obj->nextThink = g_flServer_game_time + 0.1;
    CEntity* bot = obj->world->owner;
    CIdealObjective* play = (CIdealObjective*)obj->parentGoal;
    CEntity* partner = (CEntity*)((CIdealObjective*)play->parentGoal)->defended;
    if (!partner || !obj->GetCircumstance("C_EnemyState", partner)) return;
    float dir[3];
    dir[0] = partner->origin[0] - bot->origin[0];
    dir[1] = partner->origin[1] - bot->origin[1];
    dir[2] = partner->origin[2] - bot->origin[2];
    Normalize(dir);
    dir[2] -= 0.3;
    if (fabs(dir[0]) > fabs(dir[1])) dir[1] *= 2;
    else dir[0] *= 2;
    dir[0] *= 200;
    dir[1] *= 200;
    dir[2] *= 200;
    if (bot->flags & BotMovement::Grounded) {
        bot->velocity[0] += dir[0];
        bot->velocity[1] += dir[1];
        bot->velocity[2] += dir[2];
        ScaleVelocity(bot->velocity, 0.5f);
    }
    int amplitude = obj->GetStorageDword(1);
    int current = obj->GetStorageDword(0);
    int phase = obj->GetStorageDword(2);
    if (amplitude < 45) amplitude = (int)(amplitude + RANDOM_FRACTION() * 18 - 6);
    else amplitude = (int)(amplitude - RANDOM_FRACTION() * 18 + 6);
    obj->SetStorageDword(1, amplitude);
    float target = sin(g_flServer_game_time * 6 + phase * 0.02) * amplitude;
    if (current > target) {
        current -= (current - target) * 0.3 + 18.0;
        if (current < target) current = (int)target;
    } else {
        current = (int)(current + (target - current) * 0.3 + 18.0);
        if (current > target) current = (int)target;
    }
    obj->SetStorageDword(0, current);
    if (phase < 0) phase = (int)(phase + RANDOM_FRACTION() * 28 - 12);
    else phase = (int)(phase - RANDOM_FRACTION() * 28 + 12);
    obj->SetStorageDword(2, phase);
    float frequency = (int)obj->GetStorageDword(3) * 0.1;
    float deadline = (int)obj->GetStorageDword(4) * 0.1;
    if (deadline < g_flServer_game_time) {
        obj->SetStorageDword(4, (int)((g_flServer_game_time + RANDOM_FRACTION() * 7 + 2) * 10));
        frequency = RANDOM_FRACTION() * 6 + 2;
        obj->SetStorageDword(3, (int)(frequency * 10));
    }
    if (sin(g_flServer_game_time * frequency) > 0.8) {
        IdealEventRecord* event = (IdealEventRecord*)partner->Slot60(39, 5, delayBits, weightBits, 2, 0);
        if (event) {
            event->weight = RANDOM_FRACTION() * 80 + 2;
            event->SetTarget(bot);
            event->SetSource(partner);
        }
    }
}

void AICallback_EE_MAN_Skheta_Think(CIdealObjective* obj) {
    obj->nextThink = g_flServer_game_time + 0.1;
    CEntity* bot = obj->world->owner;
    CIdealObjective* play = (CIdealObjective*)obj->parentGoal;
    CEntity* partner = (CEntity*)((CIdealObjective*)play->parentGoal)->defended;
    if (!partner || !obj->GetCircumstance("C_EnemyState", partner)) return;
    float dir[3];
    dir[0] = partner->origin[0] - bot->origin[0];
    dir[1] = partner->origin[1] - bot->origin[1];
    dir[2] = 0;
    Normalize(dir);
    dir[2] -= 0.3;
    if (fabs(dir[0]) > fabs(dir[1]) + 0.01) dir[1] *= 1.5;
    else if (fabs(dir[1]) > fabs(dir[0]) + 0.01) dir[0] *= 1.5;
    dir[0] *= 160;
    dir[1] *= 160;
    dir[2] *= 160;
    if (bot->flags & BotMovement::Grounded) {
        bot->velocity[0] += dir[0];
        bot->velocity[1] += dir[1];
        bot->velocity[2] += dir[2];
        ScaleVelocity(bot->velocity, 0.5f);
    }
    int amplitude = obj->GetStorageDword(1);
    int current = obj->GetStorageDword(0);
    int phase = obj->GetStorageDword(2);
    if (amplitude < 45) amplitude = (int)(amplitude + RANDOM_FRACTION() * 18 - 6);
    else amplitude = (int)(amplitude - RANDOM_FRACTION() * 18 + 6);
    obj->SetStorageDword(1, amplitude);
    float target = sin(g_flServer_game_time * 6 + phase * 0.02) * amplitude;
    if (current > target) {
        current -= (current - target) * 0.3 + 18.0;
        if (current < target) current = (int)target;
    } else {
        current = (int)(current + (target - current) * 0.3 + 18.0);
        if (current > target) current = (int)target;
    }
    obj->SetStorageDword(0, current);
    if (phase < 0) phase = (int)(phase + RANDOM_FRACTION() * 28 - 12);
    else phase = (int)(phase - RANDOM_FRACTION() * 28 + 12);
    obj->SetStorageDword(2, phase);
    if (bot->playerState->stats[2] != WEAPON_GRENADE_LAUNCHER)
        obj->world->actionButtons |= BotMovement::GrenadeLauncherButton;
    float frequency = (int)obj->GetStorageDword(3) * 0.1;
    float deadline = (int)obj->GetStorageDword(4) * 0.1;
    if (deadline < g_flServer_game_time) {
        obj->SetStorageDword(4, (int)((g_flServer_game_time + RANDOM_FRACTION() * 7 + 2) * 10));
        frequency = RANDOM_FRACTION() * 6 + 2;
        obj->SetStorageDword(3, (int)(frequency * 10));
    }
    if (sin(g_flServer_game_time * frequency) > 0.8) {
        IdealEventRecord* event = (IdealEventRecord*)partner->Slot60(39, 5, delayBits, weightBits, 2, 0);
        if (event) {
            event->weight = RANDOM_FRACTION() * 80 + 2;
            event->SetTarget(bot);
            event->SetSource(partner);
        }
    }
}

void AICallback_EE_WOMAN_Process_EventEntry(CIdealObjective* obj, IdealEventRecord* event) {
    CEntity* bot = obj->world->owner;
    if (!event || bot->health <= 0) return;
    float pos[3];
    CopyPosition(pos, bot->origin);
    if (obj->defended) {
        CEntity* other = (CEntity*)obj->defended;
        CopyPosition(pos, other->origin);
    }
    if (event->type != 39) return;
    switch (event->subtype) {
    case 0:
        if (event->target) {
            if (!obj->GetStorageDword(1)) obj->SetStorageDword(1, (unsigned)event->source);
            else if (!obj->GetStorageDword(2)) obj->SetStorageDword(2, (unsigned)event->source);
        }
        break;
    case 5:
        if (WithinRadius(bot->origin, pos, 80)) {
            float forward[3];
            AnglesToForwardRightUpVectors(bot->playerState->viewAngles, forward, 0, 0);
            forward[2] = 0;
            Normalize(forward);
            float point[3], back[3], front[3];
            ScaleOffset((bot->maxs[0] * 2 + 8), forward, front);
            ScaleOffset((bot->maxs[0] * -2 - 8), forward, back);
            point[0] = bot->origin[0] + front[0];
            point[1] = bot->origin[1] + front[1];
            point[2] = bot->origin[2] + front[2] + 32;
            ApplyBotImpulseDamageAtPosition(bot, event->weight * 0.2, point);
            point[0] = bot->origin[0] + back[0];
            point[1] = bot->origin[1] + back[1];
            point[2] = bot->origin[2] + back[2] + 32;
            ApplyBotImpulseDamageAtPosition(bot, event->weight, point);
            CIdealObject* goal = obj->LookupIdealObjectInBucket("EE_OB_MAN_Deer", 0, 3, true);
            if (goal) goal->SetStorageDword(0, -30);
        }
        break;
    }
}

void AICallback_EE_WOMAN_DrinkingDeer_Check(CIdealObjective* obj, void*, CIdealProcedure* out) {
    CSVPIdealBotObject* bot = (CSVPIdealBotObject*)obj->world->owner;
    if (bot->health <= 0) { out->result = -1; return; }
    CIdealObjective* play = (CIdealObjective*)obj->parentGoal;
    if (!play) { out->result = -1; return; }
    if (play->GetStorageDword(0) != 0) {
        out->result = 1;
        out->text = "NOT_DRINKINGDEER";
        return;
    }
    if (obj->time < g_flServer_game_time) { out->result = -10; return; }
    out->result = 0;
    if ((bot->flags & BotMovement::Grounded) && obj->world->mainObjective != obj)
        obj->world->SetIdealMainObjective(obj);
    obj->moveTo = MOVE_TO_NONE;
    bot->hullRadius = 4;
    bot->hullMinZ = 0;
    bot->flags |= BotMovement::NoKnockback;
    bot->aiDistanceLimit = 511;
    if (!play->parentGoal || !play->parentGoal->GetStorageDword(1)) return;
    CEntity* partner = (CEntity*)play->parentGoal->GetStorageDword(1);
    if (!partner || !WithinRadius(bot->origin, partner->origin, 256)) return;
    obj->world->controlFlags |= BotMovement::AimPoint;
    float aim[3];
    aim[0] = bot->origin[0] - (partner->origin[0] - bot->origin[0]) * 8;
    aim[1] = bot->origin[1] - (partner->origin[1] - bot->origin[1]) * 8;
    int offset = obj->GetStorageDword(0);
    aim[2] = bot->origin[2] - 130 + offset;
    obj->world->aimTarget[0] = aim[0];
    obj->world->aimTarget[1] = aim[1];
    obj->world->aimTarget[2] = aim[2];
    obj->world->controlFlags |= BotMovement::AimPoint;
    obj->world->allowedButtons &= ~BotMovement::JumpButton;
}

void AICallback_EE_WOMAN_DrinkingDeer_Think(CIdealObjective* obj) {
    obj->nextThink = g_flServer_game_time + 0.1;
    CEntity* bot = obj->world->owner;
    CIdealObjective* play = (CIdealObjective*)obj->parentGoal;
    CEntity* partner = 0;
    if (play && play->parentGoal) {
        if (play->parentGoal->GetStorageDword(1)) {
            partner = (CEntity*)play->parentGoal->GetStorageDword(1);
            SendPartnerEvent(partner, bot, 3);
        }
        if (play->parentGoal->GetStorageDword(2))
            SendPartnerEvent((CEntity*)play->parentGoal->GetStorageDword(2), bot, 4);
    }
    int amplitude = obj->GetStorageDword(1);
    int current = obj->GetStorageDword(0);
    int phase = obj->GetStorageDword(2);
    if (amplitude < 70) amplitude = (int)(amplitude + RANDOM_FRACTION() * 8 - 2);
    else amplitude = (int)(amplitude - RANDOM_FRACTION() * 8 + 2);
    obj->SetStorageDword(1, amplitude);
    float target = sin(g_flServer_game_time * 5 + phase * 0.02) * amplitude;
    if (current > target) {
        current -= (current - target) * 0.25 + 15.0;
        if (current < target) current = (int)target;
    } else {
        current = (int)(current + (target - current) * 0.25 + 15.0);
        if (current > target) current = (int)target;
    }
    obj->SetStorageDword(0, current);
    if (phase < 0) phase = (int)(phase + RANDOM_FRACTION() * 28 - 12);
    else phase = (int)(phase - RANDOM_FRACTION() * 28 + 12);
    obj->SetStorageDword(2, phase);
    float frequency = (int)obj->GetStorageDword(3) * 0.1;
    float deadline = (int)obj->GetStorageDword(4) * 0.1;
    if (deadline < g_flServer_game_time) {
        obj->SetStorageDword(4, (int)((g_flServer_game_time + RANDOM_FRACTION() * 7 + 2) * 10));
        frequency = RANDOM_FRACTION() * 12 + 4;
        obj->SetStorageDword(3, (int)(frequency * 10));
    }
    if (sin(g_flServer_game_time * frequency) > 0.7 && partner) {
        IdealEventRecord* event = (IdealEventRecord*)partner->Slot60(40, 5, delayBits, weightBits, 2, 0);
        if (event) {
            event->weight = RANDOM_FRACTION() * 100 + 20;
            event->SetTarget(bot);
            event->SetSource(partner);
        }
    }
    bot->playerState->painDebounceTime = 0;
}

void AICallback_EE_WOMAN_Monika_Check(CIdealObjective* obj, void*, CIdealProcedure* out) {
    CSVPIdealBotObject* bot = (CSVPIdealBotObject*)obj->world->owner;
    if (bot->health <= 0) { out->result = -1; return; }
    CIdealObjective* play = (CIdealObjective*)obj->parentGoal;
    if (!play) { out->result = -1; return; }
    if (play->GetStorageDword(0) != 1) {
        out->result = 1;
        out->text = "NOT_MONIKA";
        return;
    }
    if (obj->time < g_flServer_game_time) { out->result = -10; return; }
    out->result = 0;
    if ((bot->flags & BotMovement::Grounded) && obj->world->mainObjective != obj)
        obj->world->SetIdealMainObjective(obj);
    obj->moveTo = MOVE_TO_NONE;
    bot->hullRadius = 13;
    bot->flags |= BotMovement::NoKnockback;
    bot->aiDistanceLimit = 511;
    if (!play->parentGoal || !play->parentGoal->GetStorageDword(1)) return;
    CEntity* partner = (CEntity*)play->parentGoal->GetStorageDword(1);
    if (!partner || !WithinRadius(bot->origin, partner->origin, 256)) return;
    obj->world->controlFlags |= BotMovement::AimPoint;
    float aim[3];
    float right[3];
    aim[0] = partner->origin[0] - bot->origin[0];
    aim[1] = partner->origin[1] - bot->origin[1];
    right[0] = -aim[1];
    right[1] = aim[0];
    aim[0] += right[0] * 0.35;
    aim[1] += right[1] * 0.35;
    aim[0] += bot->origin[0];
    aim[1] += bot->origin[1];
    int offset = obj->GetStorageDword(0);
    aim[2] = bot->origin[2] - 35 + offset;
    obj->world->aimTarget[0] = aim[0];
    obj->world->aimTarget[1] = aim[1];
    obj->world->aimTarget[2] = aim[2];
    obj->world->controlFlags |= BotMovement::AimPoint;
    obj->world->allowedButtons &= ~BotMovement::JumpButton;
}

void AICallback_EE_WOMAN_Monika_Think(CIdealObjective* obj) {
    obj->nextThink = g_flServer_game_time + 0.1;
    CEntity* bot = obj->world->owner;
    CIdealObjective* play = (CIdealObjective*)obj->parentGoal;
    CEntity* partner = 0;
    if (play && play->parentGoal) {
        if (play->parentGoal->GetStorageDword(1)) {
            partner = (CEntity*)play->parentGoal->GetStorageDword(1);
            SendPartnerEvent(partner, bot, 4);
        }
        if (play->parentGoal->GetStorageDword(2))
            SendPartnerEvent((CEntity*)play->parentGoal->GetStorageDword(2), bot, 4);
    }
    int amplitude = obj->GetStorageDword(1);
    int current = obj->GetStorageDword(0);
    int phase = obj->GetStorageDword(2);
    if (amplitude < 55) amplitude = (int)(amplitude + RANDOM_FRACTION() * 8 - 2);
    else amplitude = (int)(amplitude - RANDOM_FRACTION() * 8 + 2);
    obj->SetStorageDword(1, amplitude);
    float target = sin(g_flServer_game_time * 10 + phase * 0.02) * amplitude;
    if (current > target) {
        current -= (current - target) * 0.25 + 15.0;
        if (current < target) current = (int)target;
    } else {
        current = (int)(current + (target - current) * 0.25 + 15.0);
        if (current > target) current = (int)target;
    }
    obj->SetStorageDword(0, current);
    if (phase < 0) phase = (int)(phase + RANDOM_FRACTION() * 28 - 12);
    else phase = (int)(phase - RANDOM_FRACTION() * 28 + 12);
    obj->SetStorageDword(2, phase);
}

void AICallback_EE_WOMAN_Skheta_Check(CIdealObjective* obj, void*, CIdealProcedure* out) {
    CSVPIdealBotObject* bot = (CSVPIdealBotObject*)obj->world->owner;
    if (bot->health <= 0) { out->result = -1; return; }
    CIdealObjective* play = (CIdealObjective*)obj->parentGoal;
    if (!play) { out->result = -1; return; }
    if (play->GetStorageDword(0) != 2) {
        out->result = 1;
        out->text = "NOT_SKHETA";
        return;
    }
    if (obj->time < g_flServer_game_time) { out->result = -10; return; }
    out->result = 0;
    if ((bot->flags & BotMovement::Grounded) && obj->world->mainObjective != obj)
        obj->world->SetIdealMainObjective(obj);
    obj->moveTo = MOVE_TO_NONE;
    bot->hullRadius = 5;
    bot->hullMinZ = 0;
    bot->flags |= BotMovement::NoKnockback;
    bot->aiDistanceLimit = 511;
    if (!play->parentGoal || !play->parentGoal->GetStorageDword(1)) return;
    CEntity* partner = (CEntity*)play->parentGoal->GetStorageDword(1);
    if (!partner || !WithinRadius(bot->origin, partner->origin, 256)) return;
    obj->world->controlFlags |= BotMovement::AimPoint;
    float aim[3];
    float right[3];
    aim[0] = partner->origin[0] - bot->origin[0];
    aim[1] = partner->origin[1] - bot->origin[1];
    right[0] = -aim[1];
    right[1] = aim[0];
    if (obj->GetStorageDword(5)) {
        aim[0] += right[0] * 0.5;
        aim[1] += right[1] * 0.5;
    } else {
        aim[0] -= right[0] * 0.1;
        aim[1] -= right[1] * 0.1;
    }
    aim[0] += bot->origin[0];
    aim[1] += bot->origin[1];
    int offset = (int)obj->GetStorageDword(0);
    aim[2] = bot->origin[2] + 50 - offset;
    obj->world->aimTarget[0] = aim[0];
    obj->world->aimTarget[1] = aim[1];
    obj->world->aimTarget[2] = aim[2];
    obj->world->controlFlags |= BotMovement::AimPoint;
    obj->world->allowedButtons &= ~BotMovement::JumpButton;
    bot->playerState->stats[2] = 13;
    if (WithinRadius(bot->origin, partner->origin, 55) &&
        WithinHorizontalRadius(bot->origin, partner->origin, 20)) {
        float height = (offset + 20) * 0.4;
        if (height < 4) height = 4;
        else if (height > 20) height = 20;
        bot->hullMinZ = (int)-height;
    }
}

void AICallback_EE_WOMAN_Skheta_Think(CIdealObjective* obj) {
    obj->nextThink = g_flServer_game_time + 0.1;
    CEntity* bot = obj->world->owner;
    CIdealObjective* play = (CIdealObjective*)obj->parentGoal;
    CEntity* partner = 0;
    if (play && play->parentGoal) {
        if (play->parentGoal->GetStorageDword(1)) {
            partner = (CEntity*)play->parentGoal->GetStorageDword(1);
            SendPartnerEvent(partner, bot, 6);
        }
        if (play->parentGoal->GetStorageDword(2))
            SendPartnerEvent((CEntity*)play->parentGoal->GetStorageDword(2), bot, 6);
    }
    float amplitude = (int)obj->GetStorageDword(1) * 0.1;
    int current = obj->GetStorageDword(0);
    int phase = obj->GetStorageDword(2);
    if (amplitude < 25) amplitude = amplitude + RANDOM_FRACTION() * 4.0 - 1.2;
    else amplitude = amplitude - RANDOM_FRACTION() * 4.0 + 1.2;
    obj->SetStorageDword(1, (int)(amplitude * 10));
    float target = EvalTrigWeightCurve(g_flServer_game_time * 9 + phase * 0.02) * amplitude;
    if (target < 6 && partner) {
        IdealEventRecord* event = (IdealEventRecord*)partner->Slot60(40, 5, delayBits, weightBits, 2, 0);
        if (event) {
            event->weight = RANDOM_FRACTION() * 100 + 20;
            event->SetTarget(bot);
            event->SetSource(partner);
        }
    }
    if (current > target) {
        current -= (current - target) * 0.25 + 8.0;
        if (current < target) current = (int)target;
    } else {
        current = (int)(current + (target - current) * 0.25 + 8.0);
        if (current > target) current = (int)target;
    }
    obj->SetStorageDword(0, current);
    if (phase < 0) phase = (int)(phase + RANDOM_FRACTION() * 7.0 - 3.0);
    else phase = (int)(phase - RANDOM_FRACTION() * 7.0 + 3.0);
    obj->SetStorageDword(2, phase);
    float next = (int)obj->GetStorageDword(6) * 0.1;
    if (RANDOM_FRACTION() > 0.93 && next < g_flServer_game_time) {
        obj->SetStorageDword(6, (int)((float)(g_flServer_game_time + 2.5) * 10));
        if (obj->GetStorageDword(5)) obj->SetStorageDword(5, 0);
        else obj->SetStorageDword(5, 1);
    }
}

void AICallback_EE_WOMAN_BackSkheta_Check(CIdealObjective* obj, void*, CIdealProcedure* out) {
    CSVPIdealBotObject* bot = (CSVPIdealBotObject*)obj->world->owner;
    if (bot->health <= 0) { out->result = -1; return; }
    CIdealObjective* play = (CIdealObjective*)obj->parentGoal;
    if (!play) { out->result = -1; return; }
    if (play->GetStorageDword(0) != 3) {
        out->result = 1;
        out->text = "NOT_BACKSKHETA";
        return;
    }
    if (obj->time < g_flServer_game_time) { out->result = -10; return; }
    out->result = 0;
    if ((bot->flags & BotMovement::Grounded) && obj->world->mainObjective != obj)
        obj->world->SetIdealMainObjective(obj);
    obj->moveTo = MOVE_TO_NONE;
    bot->hullRadius = 4;
    bot->hullMinZ = 0;
    bot->flags |= BotMovement::NoKnockback;
    bot->aiDistanceLimit = 511;
    if (!play->parentGoal || !play->parentGoal->GetStorageDword(1)) return;
    CEntity* partner = (CEntity*)play->parentGoal->GetStorageDword(1);
    if (!partner || !WithinRadius(bot->origin, partner->origin, 256)) return;
    obj->world->controlFlags |= BotMovement::AimPoint;
    float aim[3];
    float right[3];
    aim[0] = bot->origin[0] - partner->origin[0];
    aim[1] = bot->origin[1] - partner->origin[1];
    right[0] = -aim[1];
    right[1] = aim[0];
    aim[0] -= right[0] * 0.1;
    aim[1] -= right[1] * 0.1;
    aim[0] += bot->origin[0];
    aim[1] += bot->origin[1];
    int offset = (int)obj->GetStorageDword(0);
    aim[2] = bot->origin[2] + offset + 55;
    obj->world->aimTarget[0] = aim[0];
    obj->world->aimTarget[1] = aim[1];
    obj->world->aimTarget[2] = aim[2];
    obj->world->controlFlags |= BotMovement::AimPoint;
    obj->world->allowedButtons &= ~BotMovement::JumpButton;
    bot->playerState->stats[2] = 13;
    if (WithinRadius(bot->origin, partner->origin, 55) &&
        WithinHorizontalRadius(bot->origin, partner->origin, 20)) {
        float height = (offset + 18) * 0.2;
        if (height < 4) height = 4;
        else if (height > 20) height = 20;
        bot->hullMinZ = (int)-height;
    }
}

void AICallback_EE_WOMAN_BackSkheta_Think(CIdealObjective* obj) {
    obj->nextThink = g_flServer_game_time + 0.1;
    CEntity* bot = obj->world->owner;
    CIdealObjective* play = (CIdealObjective*)obj->parentGoal;
    CEntity* partner = 0;
    if (play && play->parentGoal) {
        if (play->parentGoal->GetStorageDword(1)) {
            partner = (CEntity*)play->parentGoal->GetStorageDword(1);
            SendPartnerEvent(partner, bot, 6);
        }
        if (play->parentGoal->GetStorageDword(2))
            SendPartnerEvent((CEntity*)play->parentGoal->GetStorageDword(2), bot, 6);
    }
    float amplitude = (int)obj->GetStorageDword(1) * 0.1;
    int current = obj->GetStorageDword(0);
    int phase = obj->GetStorageDword(2);
    if (amplitude < 25) amplitude = amplitude + RANDOM_FRACTION() * 4.0 - 1.2;
    else amplitude = amplitude - RANDOM_FRACTION() * 4.0 + 1.2;
    obj->SetStorageDword(1, (int)(amplitude * 10));
    float target = EvalTrigWeightCurve(g_flServer_game_time * 9 + phase * 0.02) * amplitude;
    if (target < 6 && partner) {
        IdealEventRecord* event = (IdealEventRecord*)partner->Slot60(40, 5, delayBits, weightBits, 2, 0);
        if (event) {
            event->weight = RANDOM_FRACTION() * 100 + 20;
            event->SetTarget(bot);
            event->SetSource(partner);
        }
    }
    if (current > target) {
        current -= (current - target) * 0.25 + 8.0;
        if (current < target) current = (int)target;
    } else {
        current = (int)(current + (target - current) * 0.25 + 8.0);
        if (current > target) current = (int)target;
    }
    obj->SetStorageDword(0, current);
    if (phase < 0) phase = (int)(phase + RANDOM_FRACTION() * 7.0 - 3.0);
    else phase = (int)(phase - RANDOM_FRACTION() * 7.0 + 3.0);
    obj->SetStorageDword(2, phase);
    float next = (int)obj->GetStorageDword(6) * 0.1;
    if (RANDOM_FRACTION() > 0.93 && next < g_flServer_game_time) {
        obj->SetStorageDword(6, (int)((float)(g_flServer_game_time + 2.5) * 10));
        if (obj->GetStorageDword(5)) obj->SetStorageDword(5, 0);
        else obj->SetStorageDword(5, 1);
    }
    if (bot->playerState->stats[2] != WEAPON_ELEKTRA)
        obj->world->actionButtons |= BotMovement::ElektraButton;
}

void AICallback_GL_Deviation_EventEntry(CIdealObject* obj, void* data) {
    SHINE_GUARD("AIF_OBJ_GLAUNCHER_Deviation_EventEntry") {
        IdealEventRecord* event = (IdealEventRecord*)data;
        if (!event) return;
        CEntity* bot = obj->world->owner;
        switch (event->type) {
        case 3: {
            if (event->subtype != 3) return;
            CIdealObject* next = obj->BuildCircumstanceChain("C_GrenadeState");
            CIdealObject* previous = 0;
            while (next) {
                CIdealCircumstance* state = (CIdealCircumstance*)next;
                next = state->chain;
                PROTECT(state)
                state->UpdateIdealObjectCachedScore();
                float radius = state->lastValue == 0 ? 192.0f : 64.0f;
                if (WithinRadius(event->center, state->points[3], radius))
                    state->UnlinkAndDestroy();
                if (state->deleted) {
                    if (previous) previous->chain = next;
                } else previous = state;
                UNPROTECT(state)
            }
            break;
        }
        case 22: {
            if (event->subtype != 3) return;
            CEntity* shooter = event->target;
            if (shooter) {
                CEntity* shot = FindNextEntityByClassIdInRadius(0, event->center, 240, 12);
                if (shot) {
                    while (shot && shot->owner != shooter) shot = shot->chain;
                    if (!shot) return;
                    CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_GrenadeState", shot);
                    if (!state) return;
                    state->WriteFloat(3, event->center[2]);
                    CopyPosition(state->points[0], event->center);
                    state->WriteFloat(0, event->createdAt);
                    if (state->lastValue == 0) {
                        // The original leaves dir unset when the enemy or its key is absent.
                        float dir[3], aim[3];
                        CIdealCircumstance* enemy = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", shooter);
                        if (enemy && enemy->key) {
                            if (enemy->lastValue != 0) {
                                AnglesToForwardRightUpVectors(shooter->playerState->viewAngles, dir, 0, 0);
                            } else {
                                CEntity* target = (CEntity*)enemy->ReadDword(8);
                                if (target) {
                                    CopyPosition(aim, bot->origin);
                                    if (target != bot) {
                                        CIdealCircumstance* other = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", target);
                                        if (other) CopyPosition(aim, other->points[0]);
                                    }
                                    dir[0] = aim[0] - shooter->origin[0];
                                    dir[1] = aim[1] - shooter->origin[1];
                                    dir[2] = aim[2] - shooter->origin[2];
                                    dir[2] += 300;
                                } else {
                                    dir[0] = enemy->points[0][0] - enemy->points[2][0];
                                    dir[1] = enemy->points[0][1] - enemy->points[2][1];
                                    dir[2] = enemy->points[0][2] - enemy->points[2][2];
                                    dir[0] = -dir[0];
                                    dir[1] = -dir[1];
                                    dir[2] = -dir[2];
                                }
                            }
                        }
                        NormalizeProjectileDirection(dir);
                        state->points[6][0] = dir[0] * 620;
                        state->points[6][1] = dir[1] * 620;
                        state->points[6][2] = dir[2] * 620;
                    }
                }
            }
            if (obj->nextThink > g_flServer_game_time + 0.05)
                obj->ScheduleNextThink(g_flServer_game_time + 0.05);
            break;
        }
        case 24:
            if (event->subtype <= 2 && event->target) {
                CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_GrenadeState", event->target);
                if (!state) return;
                if (event->subtype == 1) state->WriteFloat(3, event->center[2]);
                if (event->subtype == 2) {
                    float z = state->points[6][2];
                    if (z > 0) z = -z;
                    state->points[6][2] = z;
                }
                if (state->lastValue == 0) CopyPosition(state->points[3], event->center);
                if (obj->nextThink > g_flServer_game_time + 0.05)
                    obj->ScheduleNextThink(g_flServer_game_time + 0.05);
            }
            break;
        case 34:
            if (event->subtype != 1) return;
            if (event->target) {
                CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_GrenadeState", event->target);
                if (!state) return;
                // Both writes to slot 6 occur in the DLL.
                state->WriteFloat(6, g_flServer_game_time);
                state->WriteFloat(6, g_flServer_game_time);
                CopyPosition(state->points[0], event->center);
            }
            if (obj->nextThink > g_flServer_game_time + 0.05)
                obj->ScheduleNextThink(g_flServer_game_time + 0.05);
            break;
        }
    } SHINE_UNGUARD
}

#undef PROTECT
#undef UNPROTECT
#undef RANDOM_FRACTION

} // extern "C"
