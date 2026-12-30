#include "ideal_classes.h"
#include "entity_client.h"
#include "guard.h"

#include "server_waypoints.h"
#include "server_services.h"
#include "ai_weapon_helpers.h"

extern CReferenceMap g_sBotWaypointGraph;
extern int g_nWaypoint_search_gen;
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

// The graph updates one byte. Its caller reads a full word and masks to the low byte.
union WaypointEnvironment {
    unsigned char env;
    volatile unsigned value;
};

typedef CIdealOperationEntry Operation;
typedef CIdealCircumstance State;
typedef CIdealObjective Goal;

extern "C" {
extern float g_flServer_game_time;
extern unsigned g_aFastSqrtMantissaTable[];
extern CEntity** g_ppServer_entities;
extern NetworkCvar g_cvar_sv_gravity, g_cvar_w_max_lead_dist, g_cvar_w_pistol_hspread,
    g_cvar_w_pistol_vspread, g_cvar_w_shotgun_hspread, g_cvar_w_shotgun_vspread, g_cvar_w_sonic_shot_size;
bool HasEntityActiveWeaponAmmo(CEntity*);
int GetEntityActiveWeaponIndex(CEntity*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
unsigned __cdecl strlen(const char*);
double __cdecl sqrt(double);
double __cdecl fabs(double);
#pragma intrinsic(strlen, sqrt, fabs)

void BotSelectCombatWeapons_10082c40(Goal*, int*, int*, int*, int*, int*, int*);
void BotSelectCombatWeapons_100886f0(Goal*, int*, int*, int*, int*, int*, int*);
void BotSelectCombatWeapons_1008dd40(Goal*, int*, int*, int*, int*, int*, int*);
float ScoreBotItemGoalVariantB(int, CEntity*, CIdealObject*, CEntity*);
float EvaluateBotItemPickupScore(int, CEntity*, CIdealObject*, CEntity*);
float ScoreBotItemGoalVariantC(int, CEntity*, CIdealObject*, CEntity*);
float ScoreBotItemGoalVariantD(int, CEntity*, CIdealObject*, CEntity*);
unsigned GetEntityUsableWeaponsMask(CEntity*);
float EvaluateEnemyThreatPower(CIdealObject*, float*);
float GetEnemyEstimatedEffectiveHealth(CIdealObject*);

#define DOT(a, b) ((a)[0] * (b)[0] + (a)[1] * (b)[1] + (a)[2] * (b)[2])
#define SUB(a, b, v)                                                                                         \
    do {                                                                                                     \
        (v)[0] = (a)[0] - (b)[0];                                                                            \
        (v)[1] = (a)[1] - (b)[1];                                                                            \
        (v)[2] = (a)[2] - (b)[2];                                                                            \
    } while (0)
#define COPY(a, v)                                                                                           \
    do {                                                                                                     \
        (v)[0] = (a)[0];                                                                                     \
        (v)[1] = (a)[1];                                                                                     \
        (v)[2] = (a)[2];                                                                                     \
    } while (0)

static inline float DistanceSq(float* a, float* b) {
    float v[3];
    SUB(a, b, v);
    return DOT(v, v);
}

static inline float RangeSq(float* a, float* b) {
    float v[3];
    v[2] = a[2] - b[2];
    v[1] = a[1] - b[1];
    v[0] = a[0] - b[0];
    return DOT(v, v);
}

static inline bool Within(float* a, float* b, float radius) {
    float x = a[0] - b[0];
    if (fabs(x) > radius) return false;
    float y = a[1] - b[1];
    if (fabs(y) > radius) return false;
    float z = a[2] - b[2];
    if (fabs(z) > radius) return false;
    if (x * x + y * y + z * z > radius * radius) return false;
    return true;
}

// VC6/x86: use the same binary32 mantissa lookup and exponent adjustment as the engine.
static inline float Root(float square) {
    unsigned& bits = *(unsigned*)&square;
    if (!bits) return 0;
    bits = g_aFastSqrtMantissaTable[(bits >> 8) & 0xffff] |
           ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return square;
}

static inline float FastNormalize(float* v) {
    float d = Root(DOT(v, v));
    if (!d) return 0;
    float scale = 1.0f / d;
    v[0] *= scale;
    v[1] *= scale;
    v[2] *= scale;
    return d;
}

static inline void NormalizeFromSquare(float* v, float square) {
    unsigned bits = 0x5f3759df - (*(unsigned*)&square >> 1);
    float scale = *(float*)&bits;
    scale *= 1.5f - scale * scale * (square * 0.5f);
    if (scale) {
        v[0] *= scale;
        v[1] *= scale;
        v[2] *= scale;
    }
}

static inline float Normalize(float* v, float* out) {
    float length = sqrt(DOT(v, v));
    if (!length) {
        out[0] = out[1] = out[2] = 0;
        return 0;
    }
    float scale = 1.0 / length;
    out[0] = v[0] * scale;
    out[1] = v[1] * scale;
    out[2] = v[2] * scale;
    return length;
}

static inline State* EnemyState(CIdealObject* obj, CEntity* enemy) {
    return (State*)obj->GetCircumstance("C_EnemyState", enemy);
}

#define WATER_SCORE(weight)                                                                                  \
    do {                                                                                                     \
        if (bot->inWater > 0 && nodes[i]->origin[2] > bot->origin[2] + 40) {                                 \
            float lift = nodes[i]->origin[2] - (bot->origin[2] + 40);                                        \
            if (lift > 256) lift = 256;                                                                      \
            nodes[i]->landingScore += lift * weight;                                                         \
        }                                                                                                    \
        if (nodes[i]->hasWater) nodes[i]->landingScore -= 450;                                               \
        if (nodes[i]->poiType == 7) nodes[i]->landingScore -= 1000;                                          \
    } while (0)

#define HEIGHT_SCORE()                                                                                       \
    do {                                                                                                     \
        float height = (nodes[i]->origin[2] - bot->origin[2]) * 0.3;                                         \
        if (height > 512)                                                                                    \
            height = 512;                                                                                    \
        else if (height < -512)                                                                              \
            height = -512;                                                                                   \
        nodes[i]->landingScore += height;                                                                    \
    } while (0)

static inline void PenalizeRespawn(CIdealRule* rule, Operation* op) {
    State* item = (State*)rule->GetCircumstance("C_ItemState", op->target);
    if (item) {
        float respawn = item->ReadFloat(1);
        if (respawn > g_flServer_game_time + 5)
            op->score -= 1500;
        else if (respawn > g_flServer_game_time)
            op->score -= (respawn + 5 - g_flServer_game_time) * 100;
    }
}

static inline float TimeSinceEnemy(CIdealObject* obj, CEntity* bot, float limit) {
    State* state = EnemyState(obj, bot);
    float time = g_flServer_game_time;
    if (state) time = state->ReadFloat(0);
    float age = g_flServer_game_time - time;
    if (age < 0)
        age = 0;
    else if (age > limit)
        age = limit;
    return age;
}

// The two inlined length calculations have distinct x87 spill and zero paths.
static inline float PointLength(float* v) { return Root(DOT(v, v)); }
static inline float ItemLength(float* v) {
    float square = DOT(v, v);
    unsigned bits = *(unsigned*)&square;
    if (!bits) return 0;
    *(unsigned*)&square = g_aFastSqrtMantissaTable[(bits >> 8) & 65535] |
                          ((((bits - 0x3f800000) >> 1) + 0x3f800000) & 0x7f800000);
    return square;
}
extern NetworkCvar g_cvar_pl_maxspeed;
void AICallback_Lr300_FindItem_Think(Goal* goal, void* event, CIdealProcedure* procedure) {
    Goal* self = goal;
    SHINE_GUARD("AIF_OBJ_FindItem_Think") {
        State* nearby = (State*)self->GetCircumstance("C_Nearst_Items", 0);
        CEntity* bot = self->world->owner;
        Goal* main = self->world->mainObjective;
        if (main && main->parentGoal == goal) {
            procedure->result = 0;
            self->nextThink = g_flServer_game_time + 3;
            return;
        }
        float age = g_flServer_game_time - self->GetStorageFloat(0);
        self->SetStorageFloat(0, g_flServer_game_time);
        CIdealWorld* world = self->world;
        if (world && world->mainObjective && world->mainObjective->parentGoal &&
            ((Goal*)world->mainObjective->parentGoal)->parentGoal &&
            ((Goal*)world->mainObjective->parentGoal)->parentGoal == goal) {
            procedure->result = 0;
            self->nextThink = g_flServer_game_time + 3;
            return;
        }
        if (bot->health <= 0) {
            procedure->result = 0;
            self->nextThink = g_flServer_game_time + 0.1;
            return;
        }
        if (nearby && nearby->lastValue >= 0) {
            world->RefreshBotVisibleWaypoints();
            int visible = self->world->visibleCount;
            float visibility = visible / 48.0;
            if (visibility > 1) visibility = (visibility - 1) * 0.4 + 1.0;
            if (visibility > 2) visibility = (visibility - 2) * 0.4 + 2.0;
            CIdealObject* take = self->GetSentence("S_TakeItem");
            CIdealObject* walk = self->GetSentence("S_Walk");
            float start[3];
            COPY(bot->origin, start);
            Operation* group = self->world->CreateIdealOperationEntry(event, 0, 0, 2, 0, 0, 0, 0, 0);
            if (group) {
                group->world.InsertAfter(&self->world->pendingOps);
                float need = (75 - bot->health) + (40 - bot->playerState->stats[4]) * 0.25;
                unsigned weapons = GetEntityUsableWeaponsMask(bot);
                if (!weapons) need -= 65;
                if ((weapons & 16) && bot->health > 30) need += 50;
                // Original fixed-capacity arrays; a missing enemy leaves its state slot unset.
                CEntity* enemies[24];
                State* states[24];
                float distances[24];
                int count = 0;
                State* nearest = (State*)self->GetCircumstance("C_Nearst_Enemy", 0);
                if (nearest && nearest->lastValue > 0) {
                    count = (int)nearest->lastValue;
                    for (int i = 0; i < count; ++i) {
                        CEntity* enemy = (CEntity*)nearest->ReadDword(i);
                        enemies[i] = enemy;
                        if (!enemy) continue;
                        State* state = EnemyState(procedure, enemy);
                        states[i] = state;
                        if (!state) continue;
                        if (!state->key) {
                            states[i] = 0;
                            continue;
                        }
                        float hp = state->ReadFloat(6);
                        if (hp <= 0) {
                            states[i] = 0;
                            continue;
                        }
                        float delta[3];
                        SUB(enemy->origin, bot->origin, delta);
                        if (need > 0) {
                            if (delta[2] < 0) delta[2] *= 0.7;
                        } else if (delta[2] > 0)
                            delta[2] *= 0.7;
                        distances[i] = Root(DOT(delta, delta));
                    }
                }
                for (int index = 0; index < nearby->lastValue; ++index) {
                    CEntity* pickup = (CEntity*)nearby->ReadDword(index);
                    State* item = (State*)self->GetCircumstance("C_ItemState", pickup);
                    if (!pickup || !item || (CEntity*)item->key != pickup) continue;
                    float ready = item->ReadFloat(1);
                    float respawn = ready;
                    float pos[3];
                    COPY(pickup->origin, pos);
                    float delta[3];
                    SUB(pos, bot->origin, delta);
                    float distance = Root(DOT(delta, delta));
                    double speed = g_cvar_pl_maxspeed.numericValue;
                    if (respawn > (float)(distance / speed) + g_flServer_game_time + 5) continue;

                    float danger = 0;
                    for (int j = 0; j < count; ++j) {
                        State* enemy = states[j];
                        if (!enemy) continue;
                        float point[3];
                        COPY(enemy->points[0], point);
                        if (!Within(pos, point, 1024)) continue;
                        float weight = 1;
                        if (bot->enemy == enemies[j]) weight = 2;
                        if ((CEntity*)enemy->ReadDword(8) == bot) weight += 1;
                        float separation[3];
                        SUB(pos, point, separation);
                        float d = ItemLength(separation);
                        if (d < distances[j])
                            danger += (double)weight * (1024 - d) * 0.1;
                        else
                            danger += (double)weight * (1024 - d) * 0.05;
                    }
                    danger = danger * need * 0.01;
                    if (!item || !item->key) continue;
                    CEntity* attached = g_ppServer_entities[item->entityIndex];
                    if (!attached || attached->uniqueId != item->attachedId || attached->removedOrInvalid)
                        item->key = 0;
                    if (!item->key) continue;
                    float factor = 1;
                    for (int k = 0; k < item->pointCount; ++k) {
                        SUB(item->points[k], start, delta);
                        float dist = PointLength(delta);
                        if (dist < 64.0f) {
                            factor = 0;
                            break;
                        }
                    }
                    if (!factor) continue;
                    Operation* op = self->world->CreateIdealOperationEntry(
                        event, take, goal, 2, (CEntity*)nearby->ReadDword(index), 0, 0, 0, 0);
                    if (!op) continue;
                    op->type = 2;
                    int attempts = (signed char)item->GetStorageByte(4, 3);
                    op->args[0] = 0;
                    op->score = -30 * attempts + danger;
                    CWaypointNode* node = op->target->currentWaypoint;
                    if (node) {
                        factor = -(1.0 - visibility * 0.4);
                        if (node->triggerCount > 0 && (node->contents & 2) && node->triggers[0] &&
                            node->triggers[0]->className &&
                            !_stricmp(node->triggers[0]->className, "trigger_hurt") &&
                            node->triggers[0]->touchDebounceTime > 10)
                            op->score = node->triggers[0]->touchDebounceTime * -800;
                        else {
                            float taken = item->ReadFloat(3);
                            float elapsed = g_flServer_game_time - taken;
                            if (elapsed > 300) elapsed = 300;
                            op->score += elapsed * 2;
                        }
                        if (node->searchGeneration == g_nWaypoint_search_gen) {
                            if (bot->origin[2] + 140 < node->origin[2]) {
                                float lift = node->origin[2] - (bot->origin[2] + 140);
                                if (lift > 512) lift = 512;
                                factor += lift * 0.005;
                            }
                            factor += (52 - node->hops) * visibility * 0.03;
                        } else {
                            if (bot->origin[2] - 100 > node->origin[2]) {
                                float drop = bot->origin[2] - 100 - node->origin[2];
                                if (drop > 1000) drop = 1000;
                                factor += drop * 0.005;
                            }
                            factor += visibility * 1.3;
                        }
                        if ((bot->flags & 512) && item->lastValue > 0) {
                            float x = pickup->origin[0] - bot->origin[0];
                            if (fabs(x) <= 128) {
                                float y = pickup->origin[1] - bot->origin[1];
                                if (fabs(y) <= 128 && x * x + y * y <= 16384 &&
                                    fabs(pickup->origin[2] - bot->origin[2]) < 48) {
                                    factor *= 5;
                                    op->score += 100;
                                }
                            }
                        }
                        *(float*)&op->args[0] = factor;
                    }
                    op->child.InsertAfter(&group->child);
                }
                Operation* step = self->world->CreateIdealOperationEntry(event, walk, goal, 2, 0, 0, 0, 0, 0);
                if (step) {
                    float score = 0;
                    if (age < 0.5)
                        score = (0.55 - age) * 1000.0;
                    else if (age < 6)
                        score = (6 - age) * 9;
                    step->score = score;
                    step->child.InsertAfter(&group->child);
                }
            }
        }
        self->moveTo = 6;
        procedure->result = 0;
        self->nextThink = g_flServer_game_time + 4;
    }
    SHINE_UNGUARD
}

void AICallback_R_Mario_Fighting_Control(CIdealRule* rule) {
    if (!rule) return;
    Operation* op = (Operation*)rule->field74;
    if (!op) return;
    CEntity* bot = rule->world->owner;
    if (!bot) return;
    CEntity* target = op->target;
    switch (op->prototype->objectType) {
    case 1:
        State* state = EnemyState(rule, target);
        if (state && state->key) {
            if ((CEntity*)state->ReadDword(8) == bot) op->score += 250;
            float pos[3];
            COPY(state->points[0], pos);
            if (Within(pos, bot->origin, 800)) op->score += DistanceSq(pos, bot->origin) * 0.00234375f;
        }
        if (op->prototype->subtype == 1)
            op->score += (target->playerState->frags - bot->playerState->frags) * 20.0f;
        break;
    }
}

#define OFFER(mode, weapon, scoreValue)                                                                      \
    do {                                                                                                     \
        if (scoreValue != -1000) {                                                                           \
            CIdealObject* sentence = goal->GetSentence("S_New" #mode);                                       \
            if (sentence) {                                                                                  \
                Operation* op = goal->world->CreateIdealOperationEntry(                                      \
                    0, sentence, goal, 2, (CEntity*)goal->enemy, 0, weapon, (int)"OB_Fighting" #mode, 0);    \
                if (op) {                                                                                    \
                    op->score = (float)scoreValue;                                                           \
                    op->child.InsertAfter(&group->child);                                                    \
                }                                                                                            \
            }                                                                                                \
        }                                                                                                    \
    } while (0)

#define CHECK_OFFER(mode, weapon, scoreValue)                                                                \
    {                                                                                                        \
        if (scoreValue != -1000) {                                                                           \
            CIdealObject* sentence = goal->GetSentence("S_New" #mode);                                       \
            if (sentence) {                                                                                  \
                Operation* op = goal->world->CreateIdealOperationEntry(                                      \
                    0, sentence, goal, 2, (CEntity*)goal->enemy, 0, weapon, (int)"OB_Fighting" #mode, 0);    \
                if (!op) {                                                                                   \
                    procedure->result = 0;                                                                   \
                    return;                                                                                  \
                }                                                                                            \
                op->score = (float)scoreValue;                                                               \
                op->child.InsertAfter(&group->child);                                                        \
            }                                                                                                \
        }                                                                                                    \
    }

void AICallback_R_Mario_BaseOrgCtrl(CIdealRule* rule) {
    if (!rule) return;
    Operation* op = (Operation*)rule->field74;
    if (!op) return;
    CIdealWorld* world = rule->world;
    CEntity* bot = world->owner;
    if (!bot) return;
    CEntity *target = 0, *source = 0;
    if (op->target)
        target = op->target;
    else {
        IdealEventRecord* event = (IdealEventRecord*)op->event;
        if (event && event->target) {
            target = event->target;
            source = event->source;
        }
    }
    bool busy = false;
    if ((world->motionFlags & 8) && world->mainObjective &&
        (world->mainObjective->getTargets || world->mainObjective->moveTo))
        busy = true;
    if (op->prototype->objectType != 6) return;
    if (busy) op->score -= 20000;
    if (!target && !source) return;
    if (source && source->entityType == 55) target = source;
    if (target->entityType != 55) return;
    State* item = (State*)rule->GetCircumstance("C_ItemState", op->target);
    float delta[3];
    SUB(bot->origin, op->target->origin, delta);
    op->score += 100.0 - Root(DOT(delta, delta)) * 0.03;
    if (item) {
        for (int i = 0; i < item->pointCount; ++i) {
            if (Within(item->points[i], rule->world->owner->origin, 64)) {
                op->score -= 400;
                return;
            }
        }
    }
}

void AICallback_R_Lr300_BaseOrgCtrl(CIdealRule* rule) {
    if (!rule) return;
    Operation* op = (Operation*)rule->field74;
    if (!op) return;
    CIdealWorld* world = rule->world;
    CEntity* bot = world->owner;
    if (!bot) return;
    CEntity *target = 0, *source = 0;
    if (op->target)
        target = op->target;
    else {
        IdealEventRecord* event = (IdealEventRecord*)op->event;
        if (event && event->target) {
            target = event->target;
            source = event->source;
        }
    }
    bool busy = false;
    if ((world->motionFlags & 8) && world->mainObjective &&
        (world->mainObjective->getTargets || world->mainObjective->moveTo))
        busy = true;
    if (op->prototype->objectType != 6) return;
    if (busy) op->score -= 20000;
    if (!target && !source) return;
    if (source && source->entityType == 55) target = source;
    if (target->entityType != 55 || !op->target) return;
    State* item = (State*)rule->GetCircumstance("C_ItemState", op->target);
    float delta[3];
    SUB(bot->origin, op->target->origin, delta);
    op->score += 100.0 - Root(DOT(delta, delta)) * 0.03;
    if (item) {
        for (int i = 0; i < item->pointCount; ++i) {
            if (Within(item->points[i], rule->world->owner->origin, 64)) {
                op->score -= 400;
                return;
            }
        }
    }
}

void AICallback_Ron_Fighting_Check(Goal* goal, int, CIdealProcedure* procedure) {
    CEntity* bot = goal->world->owner;
    goal->ValidateEnemy();
    if (bot->health <= 0 || !goal->enemy) {
        procedure->result = -1;
        procedure->text = "BOT_DIE_OR_NULL_ENEMY";
        return;
    }
    CEntity* enemy = (CEntity*)goal->enemy;
    bot->enemy = enemy;
    State* state = EnemyState(goal, enemy);
    if (!state || !state->key) {
        procedure->result = -1;
        procedure->text = "NO_ENEMY_Circumstance!";
        return;
    }
    if (state->ReadFloat(6) < 1) {
        procedure->result = -1;
        procedure->text = "ENEMY_DIE!!!";
        return;
    }
    if (g_flServer_game_time > goal->time) {
        procedure->result = 5;
        procedure->text = "FIGHTING_END_TIME_OUT";
        return;
    }
    if (g_serverServices.GameRulesGetCurrentType() >= 3 && enemy->teamNumber == bot->teamNumber) {
        procedure->result = -1;
        procedure->text = "FIGHTING_END_ENEMY_IS_NOT_ENEMY!!!";
        return;
    }
    if (state->ReadFloat(11) + 30 < g_flServer_game_time) {
        procedure->result = 15;
        procedure->text = "FIGHTING_END_ENEMY_LOST";
        return;
    }
    bool dueling = false, evading = false, pursuing = false, firing = false;
    Goal* main = goal->world->mainObjective;
    if (main->parentGoal == goal) {
        if (!_stricmp(main->name, "OB_FightingEvas"))
            evading = true;
        else if (!_stricmp(main->name, "OB_FightingDuel"))
            dueling = true;
        else if (!_stricmp(main->name, "OB_FightingPros"))
            pursuing = true;
    }
    ShineIntrusiveLink* head = &goal->world->buckets[3];
    for (ShineIntrusiveLink* link = head->next; link != head; link = link->next) {
        Goal* child = (Goal*)((char*)link - 0x20);
        if (child != goal->world->mainObjective && child->parentGoal == goal) {
            int len = strlen(child->name);
            if (len > 5 && !_stricmp(child->name + len - 5, "_Fire")) {
                firing = true;
                break;
            }
        }
    }
    int duel, pros, evas, duelScore, prosScore, evasScore;
    int visible = (int)state->lastValue;
    bool start = false, shoot = false;
    unsigned weapons = GetEntityUsableWeaponsMask(bot);
    unsigned old = goal->GetStorageDword(5);
    if (visible && weapons != old) shoot = true;
    goal->SetStorageDword(5, weapons);
    if (!dueling && !evading && !pursuing && !firing)
        start = true;
    else if (visible == 1 && (dueling || evading || pursuing) && !firing)
        shoot = true;
    else {
        float after = (float)((int)goal->GetStorageDword(1) + 2);
        if (g_flServer_game_time > after && !dueling && !evading && !pursuing)
            start = true;
        else if (visible == 1) {
            if (!firing) shoot = true;
        }
    }
    if (start || shoot) {

        BotSelectCombatWeapons_100886f0(goal, &duel, &duelScore, &pros, &prosScore, &evas, &evasScore);
        if (start) {
            goal->SetStorageDword(1, (int)g_flServer_game_time);
            Operation* group = goal->world->CreateIdealOperationEntry(0, 0, goal, 2, 0, 0, 0, 0, 0);
            if (!group) {
                procedure->result = 0;
                return;
            }
            group->world.InsertAfter(&goal->world->pendingOps);
            CHECK_OFFER(Duel, duel, duelScore);
            CHECK_OFFER(Pros, pros, prosScore);
            CHECK_OFFER(Evas, evas, evasScore);
            CIdealObject* sentence = goal->GetSentence("S_DuringSooting");
            if (sentence) {
                Operation* op = goal->world->CreateIdealOperationEntry(0, sentence, goal, 2,
                                                                       (CEntity*)goal->enemy, 0, duel, 0, 0);
                if (!op) {
                    procedure->result = 0;
                    return;
                }
                op->score = 100;
                op->child.InsertAfter(&group->child);
            }
        } else if (shoot) {
            CIdealObject* sentence = goal->GetSentence("S_DuringSooting");
            if (sentence) {
                Operation* op = goal->world->CreateIdealOperationEntry(0, sentence, goal, 3,
                                                                       (CEntity*)goal->enemy, 0, duel, 0, 0);
                if (!op) {
                    procedure->result = 0;
                    return;
                }
                if (evading)
                    op->args[1] = evas;
                else if (pursuing)
                    op->args[1] = pros;
                op->score = 100;
                op->world.InsertAfter(&goal->world->pendingOps);
            }
        }
    }
    procedure->result = 0;
}

void AICallback_Gregor_Fighting_Check(Goal* goal, int, CIdealProcedure* procedure) {
    CEntity* bot = goal->world->owner;
    goal->ValidateEnemy();
    if (bot->health <= 0 || !goal->enemy) {
        procedure->result = -1;
        procedure->text = "BOT_DIE_OR_NULL_ENEMY";
        return;
    }
    CEntity* enemy = (CEntity*)goal->enemy;
    bot->enemy = enemy;
    State* state = EnemyState(goal, enemy);
    goal->GetCircumstance("C_EnemyPredict", enemy);
    if (!state || !state->key) {
        procedure->result = -1;
        procedure->text = "NO_ENEMY_Circumstance!";
        return;
    }
    if (state->ReadFloat(6) < 1) {
        procedure->result = -1;
        procedure->text = "ENEMY_DIE!!!";
        return;
    }
    if (g_flServer_game_time > goal->time) {
        procedure->result = 5;
        procedure->text = "FIGHTING_END_TIME_OUT";
        return;
    }
    if (g_serverServices.GameRulesGetCurrentType() >= 3 && enemy->teamNumber == bot->teamNumber) {
        procedure->result = -1;
        procedure->text = "FIGHTING_END_ENEMY_IS_NOT_ENEMY!!!";
        return;
    }
    if (state->ReadFloat(11) + 30 < g_flServer_game_time) {
        procedure->result = 15;
        procedure->text = "FIGHTING_END_ENEMY_LOST";
        return;
    }
    bool dueling = false, evading = false, pursuing = false, firing = false;
    Goal* main = goal->world->mainObjective;
    if (main->parentGoal == goal) {
        if (!_stricmp(main->name, "OB_FightingEvas"))
            evading = true;
        else if (!_stricmp(main->name, "OB_FightingDuel"))
            dueling = true;
        else if (!_stricmp(main->name, "OB_FightingPros"))
            pursuing = true;
    }
    ShineIntrusiveLink* head = &goal->world->buckets[3];
    for (ShineIntrusiveLink* link = head->next; link != head; link = link->next) {
        Goal* child = (Goal*)((char*)link - 0x20);
        if (child != goal->world->mainObjective && child->parentGoal == goal) {
            int len = strlen(child->name);
            if (len > 5 && !_stricmp(child->name + len - 5, "_Fire")) {
                firing = true;
                break;
            }
        }
    }
    int duel, pros, evas, duelScore, prosScore, evasScore;
    int visible = (int)state->lastValue;
    bool start = false, shoot = false;
    unsigned weapons = GetEntityUsableWeaponsMask(bot);
    unsigned old = goal->GetStorageDword(5);
    if (visible && weapons != old) shoot = true;
    goal->SetStorageDword(5, weapons);
    if (!dueling && !evading && !pursuing && !firing)
        start = true;
    else if (visible == 1 && (dueling || evading || pursuing) && !firing)
        shoot = true;
    else {
        float after = (float)((int)goal->GetStorageDword(1) + 2);
        if (g_flServer_game_time > after && !dueling && !evading && !pursuing)
            start = true;
        else if (visible == 1) {
            if (!firing) shoot = true;
        }
    }
    if (start || shoot) {

        BotSelectCombatWeapons_1008dd40(goal, &duel, &duelScore, &pros, &prosScore, &evas, &evasScore);
        if (start) {
            goal->SetStorageDword(1, (int)g_flServer_game_time);
            Operation* group = goal->world->CreateIdealOperationEntry(0, 0, goal, 2, 0, 0, 0, 0, 0);
            if (!group) {
                procedure->result = 0;
                return;
            }
            group->world.InsertAfter(&goal->world->pendingOps);
            CHECK_OFFER(Duel, duel, duelScore);
            CHECK_OFFER(Pros, pros, prosScore);
            CHECK_OFFER(Evas, evas, evasScore);
            CIdealObject* sentence = goal->GetSentence("S_DuringSooting");
            if (sentence) {
                Operation* op = goal->world->CreateIdealOperationEntry(0, sentence, goal, 2,
                                                                       (CEntity*)goal->enemy, 0, duel, 0, 0);
                if (!op) {
                    procedure->result = 0;
                    return;
                }
                op->score = 100;
                op->child.InsertAfter(&group->child);
            }
        } else if (shoot) {
            CIdealObject* sentence = goal->GetSentence("S_DuringSooting");
            if (sentence) {
                Operation* op = goal->world->CreateIdealOperationEntry(0, sentence, goal, 3,
                                                                       (CEntity*)goal->enemy, 0, duel, 0, 0);
                if (!op) {
                    procedure->result = 0;
                    return;
                }
                if (evading)
                    op->args[1] = evas;
                else if (pursuing)
                    op->args[1] = pros;
                op->score = 100;
                op->world.InsertAfter(&goal->world->pendingOps);
            }
        }
    }
    procedure->result = 0;
}

void AICallback_Lr300_Fighting_Check(Goal* goal, int, CIdealProcedure* procedure) {
    CEntity* bot = goal->world->owner;
    goal->ValidateEnemy();
    if (bot->health <= 0 || !goal->enemy) {
        procedure->result = -1;
        procedure->text = "BOT_DIE_OR_NULL_ENEMY";
        return;
    }
    CEntity* enemy = (CEntity*)goal->enemy;
    bot->enemy = enemy;
    State* state = EnemyState(goal, enemy);
    if (!state || !state->key) {
        procedure->result = -1;
        procedure->text = "NO_ENEMY_Circumstance!";
        return;
    }
    if (state->ReadFloat(6) < 1) {
        procedure->result = -1;
        procedure->text = "ENEMY_DIE!!!";
        return;
    }
    if (g_flServer_game_time > goal->time) {
        procedure->result = 5;
        procedure->text = "FIGHTING_END_TIME_OUT";
        return;
    }
    if (g_serverServices.GameRulesGetCurrentType() >= 3 && enemy->teamNumber == bot->teamNumber) {
        procedure->result = -1;
        procedure->text = "FIGHTING_END_ENEMY_IS_NOT_ENEMY!!!";
        return;
    }
    if (state->ReadFloat(11) + 30 < g_flServer_game_time) {
        procedure->result = 15;
        procedure->text = "FIGHTING_END_ENEMY_LOST";
        return;
    }
    bool dueling = false, evading = false, pursuing = false, firing = false;
    Goal* main = goal->world->mainObjective;
    if (main->parentGoal == goal) {
        if (!_stricmp(main->name, "OB_FightingEvas"))
            evading = true;
        else if (!_stricmp(main->name, "OB_FightingDuel"))
            dueling = true;
        else if (!_stricmp(main->name, "OB_FightingPros"))
            pursuing = true;
    }
    ShineIntrusiveLink* head = &goal->world->buckets[3];
    for (ShineIntrusiveLink* link = head->next; link != head; link = link->next) {
        Goal* child = (Goal*)((char*)link - 0x20);
        if (child != goal->world->mainObjective && child->parentGoal == goal) {
            int len = strlen(child->name);
            if (len > 5 && !_stricmp(child->name + len - 5, "_Fire")) {
                firing = true;
                break;
            }
        }
    }
    int duel, pros, evas, duelScore, prosScore, evasScore;
    int visible = (int)state->lastValue;
    bool start = false, shoot = false;
    unsigned weapons = GetEntityUsableWeaponsMask(bot);
    unsigned old = goal->GetStorageDword(5);
    if (visible && weapons != old) shoot = true;
    goal->SetStorageDword(5, weapons);
    if (!dueling && !evading && !pursuing && !firing)
        start = true;
    else if (visible == 1 && (dueling || evading || pursuing) && !firing)
        shoot = true;
    else {
        float after = (float)((int)goal->GetStorageDword(1) + 2);
        if (g_flServer_game_time > after && !dueling && !evading && !pursuing)
            start = true;
        else if (visible == 1) {
            if (!firing) shoot = true;
        } else if (!visible) {
            float last = state->ReadFloat(11);
            int skill = goal->world->GetIndexedClampedDigitFromAIString(1);
            if (g_flServer_game_time - last < skill * 0.2) shoot = true;
        }
    }
    BotSelectCombatWeapons_10082c40(goal, &duel, &duelScore, &pros, &prosScore, &evas, &evasScore);
    if (!shoot && !firing && !start) {
        CIdealWorld* world = goal->world;
        unsigned buttons = world->actionButtons;
        switch (duel) {
        case 1:
            buttons |= 0x10000;
            break;
        case 2:
            buttons |= 0x20000;
            break;
        case 4:
            buttons |= 0x80000;
            break;
        case 6:
            buttons |= 0x200000;
            break;
        case 3:
            buttons |= 0x40000;
            break;
        case 5:
            buttons |= 0x100000;
            break;
        case 8:
            buttons |= 0x800000;
            break;
        case 7:
            buttons |= 0x400000;
            break;
        }
        world->actionButtons = buttons;
    } else if (start) {
        goal->SetStorageDword(1, (int)g_flServer_game_time);
        Operation* group = goal->world->CreateIdealOperationEntry(0, 0, goal, 2, 0, 0, 0, 0, 0);
        if (!group) {
            procedure->result = 0;
            return;
        }
        group->world.InsertAfter(&goal->world->pendingOps);
        CHECK_OFFER(Duel, duel, duelScore);
        CHECK_OFFER(Pros, pros, prosScore);
        CHECK_OFFER(Evas, evas, evasScore);
        CIdealObject* sentence = goal->GetSentence("S_DuringSooting");
        if (sentence) {
            Operation* op = goal->world->CreateIdealOperationEntry(0, sentence, goal, 2,
                                                                   (CEntity*)goal->enemy, 0, duel, 0, 0);
            if (!op) {
                procedure->result = 0;
                return;
            }
            op->score = 100;
            op->child.InsertAfter(&group->child);
        }
    } else if (shoot) {
        CIdealObject* sentence = goal->GetSentence("S_DuringSooting");
        if (sentence) {
            Operation* op = goal->world->CreateIdealOperationEntry(0, sentence, goal, 3,
                                                                   (CEntity*)goal->enemy, 0, duel, 0, 0);
            if (!op) {
                procedure->result = 0;
                return;
            }
            if (evading)
                op->args[1] = evas;
            else if (pursuing)
                op->args[1] = pros;
            op->score = 100;
            op->world.InsertAfter(&goal->world->pendingOps);
        }
    }
    procedure->result = 0;
}

void AICallback_Lr300_Fighting_CheckChild(Goal* goal, IdealEventRecord* event) {
    if (!event) return;
    CIdealObject* child = (CIdealObject*)event->extraData;
    if (!child || child->type != 3) return;
    if (_stricmp(child->name, "OB_FightingEvas") && _stricmp(child->name, "OB_FightingDuel") &&
        _stricmp(child->name, "OB_FightingPros")) {
        int len = strlen(child->name);
        if (len > 5) _stricmp(child->name + len - 5, "_Fire");
        return;
    }
    int duel, pros, evas, duelScore, prosScore, evasScore;
    BotSelectCombatWeapons_10082c40(goal, &duel, &duelScore, &pros, &prosScore, &evas, &evasScore);
    int reason = event->param;
    char* name = child->name;
    if (reason == 1 || reason == 2 || reason == 6) {
        goal->deleted = 1;
        return;
    }
    if (reason == 11) {
        goal->SetStorageDword(1, (int)(g_flServer_game_time * 4));
        return;
    }
    if (reason == 7) {
        if (!_stricmp(name, "OB_FightingEvas")) {
            goal->deleted = 1;
            return;
        }
    } else if (reason != 5 && reason != 8 && reason != 9 && name) {
        if (!_stricmp(name, "OB_FightingDuel")) {
            duel = 0;
            duelScore = -1000;
        } else if (!_stricmp(name, "OB_FightingPros")) {
            pros = 0;
            prosScore = -1000;
        } else {
            evas = 0;
            evasScore = -1000;
        }
    }
    goal->ValidateEnemy();
    if (goal->enemy) {
        State* state = EnemyState(goal, (CEntity*)goal->enemy);
        if (state && state->key && (int)state->lastValue == 0) duelScore = evasScore = -1000;
    }
    Operation* group = goal->world->CreateIdealOperationEntry(0, 0, 0, 2, 0, 0, 0, 0, 0);
    if (!group) return;
    group->world.InsertAfter(&goal->world->pendingOps);
    OFFER(Duel, duel, duelScore);
    OFFER(Pros, pros, prosScore);
    OFFER(Evas, evas, evasScore);
}

void AICallback_Ron_Fighting_CheckChild(Goal* goal, IdealEventRecord* event) {
    if (!event) return;
    CIdealObject* child = (CIdealObject*)event->extraData;
    if (!child || child->type != 3) return;
    if (_stricmp(child->name, "OB_FightingEvas") && _stricmp(child->name, "OB_FightingDuel") &&
        _stricmp(child->name, "OB_FightingPros")) {
        int len = strlen(child->name);
        if (len > 5) _stricmp(child->name + len - 5, "_Fire");
        return;
    }
    int duel, pros, evas, duelScore, prosScore, evasScore;
    BotSelectCombatWeapons_100886f0(goal, &duel, &duelScore, &pros, &prosScore, &evas, &evasScore);
    int reason = event->param;
    char* name = child->name;
    if (reason == 1 || reason == 2 || reason == 6) {
        goal->deleted = 1;
        return;
    }
    if (reason == 11) {
        goal->SetStorageDword(1, (int)(g_flServer_game_time * 4));
        return;
    }
    if (reason == 7) {
        if (!_stricmp(name, "OB_FightingEvas")) {
            goal->deleted = 1;
            return;
        }
    } else if (reason != 5 && reason != 8 && reason != 9 && name) {
        if (!_stricmp(name, "OB_FightingDuel")) {
            duel = 0;
            duelScore = -1000;
        } else if (!_stricmp(name, "OB_FightingPros")) {
            pros = 0;
            prosScore = -1000;
        } else {
            evas = 0;
            evasScore = -1000;
        }
    }
    goal->ValidateEnemy();
    if (goal->enemy) {
        State* state = EnemyState(goal, (CEntity*)goal->enemy);
        if (state && state->key && (int)state->lastValue == 0) duelScore = evasScore = -1000;
    }
    Operation* group = goal->world->CreateIdealOperationEntry(0, 0, 0, 2, 0, 0, 0, 0, 0);
    if (!group) return;
    group->world.InsertAfter(&goal->world->pendingOps);
    OFFER(Duel, duel, duelScore);
    OFFER(Pros, pros, prosScore);
    OFFER(Evas, evas, evasScore);
}

void AICallback_Gregor_Fighting_CheckChild(Goal* goal, IdealEventRecord* event) {
    if (!event) return;
    CIdealObject* child = (CIdealObject*)event->extraData;
    if (!child || child->type != 3) return;
    if (_stricmp(child->name, "OB_FightingEvas") && _stricmp(child->name, "OB_FightingDuel") &&
        _stricmp(child->name, "OB_FightingPros")) {
        int len = strlen(child->name);
        if (len > 5) _stricmp(child->name + len - 5, "_Fire");
        return;
    }
    int duel, pros, evas, duelScore, prosScore, evasScore;
    BotSelectCombatWeapons_1008dd40(goal, &duel, &duelScore, &pros, &prosScore, &evas, &evasScore);
    int reason = event->param;
    char* name = child->name;
    if (reason == 1 || reason == 2 || reason == 6) {
        goal->deleted = 1;
        return;
    }
    if (reason == 11) {
        goal->SetStorageDword(1, (int)(g_flServer_game_time * 4));
        return;
    }
    if (reason == 7) {
        if (!_stricmp(name, "OB_FightingEvas")) {
            goal->deleted = 1;
            return;
        }
    } else if (reason != 5 && reason != 8 && reason != 9 && name) {
        if (!_stricmp(name, "OB_FightingDuel")) {
            duel = 0;
            duelScore = -1000;
        } else if (!_stricmp(name, "OB_FightingPros")) {
            pros = 0;
            prosScore = -1000;
        } else {
            evas = 0;
            evasScore = -1000;
        }
    }
    goal->ValidateEnemy();
    if (goal->enemy) {
        State* state = EnemyState(goal, (CEntity*)goal->enemy);
        if (state && state->key && (int)state->lastValue == 0) duelScore = evasScore = -1000;
    }
    Operation* group = goal->world->CreateIdealOperationEntry(0, 0, 0, 2, 0, 0, 0, 0, 0);
    if (!group) return;
    group->world.InsertAfter(&goal->world->pendingOps);
    OFFER(Duel, duel, duelScore);
    OFFER(Pros, pros, prosScore);
    OFFER(Evas, evas, evasScore);
}

void AICallback_R_Mario_FightingDuel(CIdealRule* rule) {
    if (!rule) return;
    Operation* op = (Operation*)rule->field74;
    if (!op) return;
    CEntity* bot = rule->world->owner;
    if (!bot) return;
    switch (op->prototype->objectType) {
    case 1:
    case 2:
    case 3:
    case 5:
        op->score -= 1000;
        return;
    case 6:
        if (op->prototype->subtype) return;
        op->score -= 500;
        if (!bot->enemy) return;
        State* state = EnemyState(rule, bot->enemy);
        if (!state || !state->key) return;
        int visible = (int)state->lastValue;
        float time = state->ReadFloat(11);
        float distance;
        if (visible == 1 && g_flServer_game_time - time <= 3) {
            op->score -= 200;
        } else {
            float item[3], enemy[3];
            SUB(op->target->origin, bot->origin, item);
            SUB(bot->enemy->origin, bot->origin, enemy);
            float itemDir[3], enemyDir[3];
            float range = Normalize(enemy, enemyDir);
            distance = Normalize(item, itemDir);
            if (range > distance * 2.2 && distance > 100) return;
            float dot = DOT(enemyDir, itemDir);
            op->score += (1 - dot * dot) * 200;
        }
        break;
    }
}

void AICallback_R_Lr300_FightingDuel(CIdealRule* rule) {
    if (!rule) return;
    Operation* op = (Operation*)rule->field74;
    if (!op) return;
    CEntity* bot = rule->world->owner;
    if (!bot) return;
    switch (op->prototype->objectType) {
    case 1:
    case 2:
    case 5:
        op->score -= 1000;
        return;
    case 6:
        if (op->prototype->subtype) return;
        op->score -= 500;
        if (!bot->enemy) return;
        State* state = EnemyState(rule, bot->enemy);
        if (!state || !state->key || !op->target) return;
        int visible = (int)state->lastValue;
        float time = state->ReadFloat(11);
        float distance;
        if (visible == 1 && g_flServer_game_time - time <= 3) {
            op->score -= 200;
        } else {
            float item[3], enemy[3];
            SUB(op->target->origin, bot->origin, item);
            SUB(bot->enemy->origin, bot->origin, enemy);
            float itemDir[3], enemyDir[3];
            float range = Normalize(enemy, enemyDir);
            distance = Normalize(item, itemDir);
            if (range > distance * 2.2 && distance > 100) return;
            float dot = DOT(enemyDir, itemDir);
            op->score += (1 - dot * dot) * 200;
        }
        // On the recent-sighting path VC6 reuses the incoming rule slot without assigning distance.
        if (distance < 250000) op->score += (*(float*)&op->args[0] + 1) * (500 - distance * 0.002f) * 0.4;
        break;
    }
}

void AICallback_R_Ron_FightingDuel(CIdealRule* rule) {
    if (!rule) return;
    Operation* op = (Operation*)rule->field74;
    if (!op) return;
    CEntity* bot = rule->world->owner;
    if (!bot) return;
    switch (op->prototype->objectType) {
    case 1:
    case 2:
    case 5:
        op->score -= 1000;
        return;
    case 6:
        if (op->prototype->subtype) return;
        op->score -= 500;
        if (!bot->enemy) return;
        State* state = EnemyState(rule, bot->enemy);
        if (!state || !state->key || !op->target) return;
        int visible = (int)state->lastValue;
        float time = state->ReadFloat(11);
        float distance;
        if (visible == 1 && g_flServer_game_time - time <= 3) {
            op->score -= 200;
        } else {
            float item[3], enemy[3];
            SUB(op->target->origin, bot->origin, item);
            SUB(bot->enemy->origin, bot->origin, enemy);
            float itemDir[3], enemyDir[3];
            float range = Normalize(enemy, enemyDir);
            distance = Normalize(item, itemDir);
            if (range > distance * 2.2 && distance > 100) return;
            float dot = DOT(enemyDir, itemDir);
            op->score += (1 - dot * dot) * 200;
        }
        // On the recent-sighting path VC6 reuses the incoming rule slot without assigning distance.
        if (distance < 250000) op->score += (*(float*)&op->args[0] + 1) * (500 - distance * 0.002f) * 0.4;
        break;
    }
}

void AICallback_R_Mario_FightingEvas(CIdealRule* rule) {
    if (!rule) return;
    Operation* op = (Operation*)rule->field74;
    if (!op) return;
    CEntity* bot = rule->world->owner;
    if (!bot) return;
    CPlayerState* ps = bot->playerState;
    switch (op->prototype->objectType) {
    case 1:
    case 2:
    case 5:
        op->score -= 1000;
        return;
    case 6:
        if (op->prototype->subtype) return;
        op->score -= 100;
        if (bot->health > 40) op->score -= (bot->health + bot->playerState->stats[4] - 40) * 3;
        if (bot->enemy) {
            State* state = EnemyState(rule, bot->enemy);
            if (state && state->key) {
                int visible = (int)state->lastValue;
                float time = state->ReadFloat(11);
                if (visible == 1 || g_flServer_game_time - time > 3) {
                    float item[3], enemy[3];
                    SUB(op->target->origin, bot->origin, item);
                    SUB(bot->enemy->origin, bot->origin, enemy);
                    float itemDir[3], enemyDir[3];
                    float range = Normalize(enemy, enemyDir);
                    float distance = Normalize(item, itemDir);
                    if (range > distance * 0.7) return;
                    op->score -= DOT(enemyDir, itemDir) * 100;
                }
            }
        }
        if (!op->target || op->target->entityType != 55) return;
        switch (op->target->spawnParam) {
        case 14:
        case 15:
        case 16:
        case 17:
        case 18:
        case 20:
        case 22:
        case 25:
            if (!ps->stats[7]) op->score += 250;
            break;
        case 0:
            if (!ps->autoHealActive) {
                op->score += 100;
                if (bot->health < 50) op->score += 50;
                if (bot->health < 25) op->score += 200;
            }
            break;
        case 1:
        case 2:
        case 3:
        case 4:
            if (bot->health < 25)
                op->score += 200;
            else if (bot->health < 50)
                op->score += (bot->health - 50) * 4 + 100;
            break;
        }
    }
}

void AICallback_R_Lr300_FightingEvas(CIdealRule* rule) {
    if (!rule) return;
    Operation* op = (Operation*)rule->field74;
    if (!op) return;
    CEntity* bot = rule->world->owner;
    if (!bot) return;
    CPlayerState* ps = bot->playerState;
    switch (op->prototype->objectType) {
    // Separate case bodies preserve VC6 register allocation before it folds the common return.
    case 1:
        op->score -= 1000;
        return;
    case 2:
    case 5:
        op->score -= 1000;
        return;
    case 6:
        if (op->prototype->subtype) return;
        op->score -= 100;
        if (bot->enemy) {
            State* state = EnemyState(rule, bot->enemy);
            if (!state || !state->key || !op->target) return;
            int visible = (int)state->lastValue;
            float time = state->ReadFloat(11);
            if (visible == 1 || g_flServer_game_time - time > 3) {
                float item[3], enemy[3];
                SUB(op->target->origin, bot->origin, item);
                SUB(bot->enemy->origin, bot->origin, enemy);
                float itemDir[3], enemyDir[3];
                float range = Normalize(enemy, enemyDir);
                float distance = Normalize(item, itemDir);
                if (range > distance * 0.7) return;
                op->score -= DOT(enemyDir, itemDir) * 100;
                if (distance < 90000)
                    op->score += (*(float*)&op->args[0] + 1) * (300 - distance * (1.0f / 300)) * 0.5;
            }
        }
        if (!op->target || op->target->entityType != 55) return;
        switch (op->target->spawnParam) {
        case 14:
        case 15:
        case 16:
        case 17:
        case 18:
        case 20:
        case 22:
        case 25:
            if (!ps->stats[7]) op->score += 250;
            break;
        case 0:
            if (!ps->autoHealActive) {
                op->score += 100;
                if (bot->health < 50) op->score += 50;
                if (bot->health < 25) op->score += 200;
            }
            break;
        case 1:
        case 2:
        case 3:
        case 4:
            if (bot->health < 25)
                op->score += 200;
            else if (bot->health < 50)
                op->score += (bot->health - 50) * 4 + 100;
            break;
        }
    }
}

void AICallback_R_Ron_FightingEvas(CIdealRule* rule) {
    if (!rule) return;
    Operation* op = (Operation*)rule->field74;
    if (!op) return;
    CEntity* bot = rule->world->owner;
    if (!bot) return;
    CPlayerState* ps = bot->playerState;
    switch (op->prototype->objectType) {
    // Separate case bodies preserve VC6 register allocation before it folds the common return.
    case 1:
        op->score -= 1000;
        return;
    case 2:
    case 5:
        op->score -= 1000;
        return;
    case 6:
        if (op->prototype->subtype) return;
        op->score -= 100;
        if (bot->enemy) {
            State* state = EnemyState(rule, bot->enemy);
            if (!state || !op->target || !state->key) return;
            int visible = (int)state->lastValue;
            float time = state->ReadFloat(11);
            if (visible == 1 || g_flServer_game_time - time > 3) {
                float item[3], enemy[3];
                SUB(op->target->origin, bot->origin, item);
                SUB(bot->enemy->origin, bot->origin, enemy);
                float itemDir[3], enemyDir[3];
                float range = Normalize(enemy, enemyDir);
                float distance = Normalize(item, itemDir);
                if (range > distance * 0.7) return;
                op->score -= DOT(enemyDir, itemDir) * 100;
                if (distance < 90000)
                    op->score += (*(float*)&op->args[0] + 1) * (300 - distance * (1.0f / 300)) * 0.5;
            }
        }
        if (!op->target || op->target->entityType != 55) return;
        switch (op->target->spawnParam) {
        case 14:
        case 15:
        case 16:
        case 17:
        case 18:
        case 20:
        case 22:
        case 25:
            if (!ps->stats[7]) op->score += 250;
            break;
        case 0:
            if (!ps->autoHealActive) {
                op->score += 100;
                if (bot->health < 50) op->score += 50;
                if (bot->health < 25) op->score += 200;
            }
            break;
        case 1:
        case 2:
        case 3:
        case 4:
            if (bot->health < 25)
                op->score += 200;
            else if (bot->health < 50)
                op->score += (bot->health - 50) * 4 + 100;
            break;
        }
    }
}

void AICallback_Lr300_Fighting_Control_event_entry(CIdealObject* obj, IdealEventRecord* event) {
    SHINE_GUARD("AIF_OBJ_Fighting_Control_event_entry") {
        CEntity* bot = obj->world->owner;
        if (!event) return;
        switch (event->type) {
        case 29:
            if (event->source && event->source == bot && event->subtype == 1)
                SelectBotFightingWeapon((Goal*)obj, BotSelectCombatWeapons_10082c40);
            break;
        case 27:
            if (event->subtype == 3 || event->subtype == 1 || event->subtype == 4 || event->subtype == 5) {
                if (obj->nextThink - g_flServer_game_time > 0.1)
                    obj->ScheduleNextThink(g_flServer_game_time);
                else if (obj->nextThink + 1 < g_flServer_game_time)
                    obj->ScheduleNextThink(g_flServer_game_time);
            }
            break;
        }
    }
    SHINE_UNGUARD
}

void AICallback_Ron_Fighting_Control_event_entry(CIdealObject* obj, IdealEventRecord* event) {
    SHINE_GUARD("AIF_OBJ_Fighting_Control_event_entry") {
        CEntity* bot = obj->world->owner;
        if (!event) return;
        switch (event->type) {
        case 29:
            if (event->source && event->source == bot && event->subtype == 1)
                SelectBotFightingWeapon((Goal*)obj, BotSelectCombatWeapons_100886f0);
            break;
        case 27:
            if (event->subtype == 3 || event->subtype == 1 || event->subtype == 4 || event->subtype == 5) {
                if (obj->nextThink - g_flServer_game_time > 0.1)
                    obj->ScheduleNextThink(g_flServer_game_time);
                else if (obj->nextThink + 1 < g_flServer_game_time)
                    obj->ScheduleNextThink(g_flServer_game_time);
            }
            break;
        }
    }
    SHINE_UNGUARD
}

void AICallback_Gregor_Fighting_Control_event_entry(CIdealObject* obj, IdealEventRecord* event) {
    SHINE_GUARD("AIF_OBJ_Gregor_Fighting_Control_event_entry") {
        CEntity* bot = obj->world->owner;
        if (!event) return;
        switch (event->type) {
        case 29:
            if (event->source && event->source == bot && event->subtype == 1)
                SelectBotFightingWeapon((Goal*)obj, BotSelectCombatWeapons_1008dd40);
            break;
        case 27:
            if (event->subtype == 3 || event->subtype == 1 || event->subtype == 4 || event->subtype == 5) {
                if (obj->nextThink - g_flServer_game_time > 0.1)
                    obj->ScheduleNextThink(g_flServer_game_time);
                else if (obj->nextThink + 1 < g_flServer_game_time)
                    obj->ScheduleNextThink(g_flServer_game_time);
            }
            break;
        }
    }
    SHINE_UNGUARD
}

void AICallback_R_Mario_FightingPros(CIdealRule* rule) {
    if (!rule) return;
    Operation* op = (Operation*)rule->field74;
    if (!op) return;
    CEntity* bot = rule->world->owner;
    if (!bot) return;
    switch (op->prototype->objectType) {
    case 1:
    case 2:
    case 5:
        op->score -= 1000;
        return;
    case 6:
        if (op->prototype->subtype) return;
        op->score -= 1000;
        if (bot->health > 40) op->score -= (bot->health + bot->playerState->stats[4] - 40) * 5;
        if (!op->target) return;
        float value = ScoreBotItemGoalVariantB(op->target->spawnParam, bot, rule, op->target);
        if (!bot->enemy) return;
        State* state = EnemyState(rule, bot->enemy);
        if (!state || !state->key) return;
        int visible = (int)state->lastValue;
        float amount = state->ReadFloat(6);
        if (amount < 70) op->score -= (100 - amount) * 12;
        float time = state->ReadFloat(11);
        float distance;
        if (visible == 1 && g_flServer_game_time - time <= 5) {
            op->score -= 300;
        } else {
            float item[3], enemy[3];
            SUB(op->target->origin, bot->origin, item);
            SUB(bot->enemy->origin, bot->origin, enemy);
            float itemDir[3], enemyDir[3];
            float range = Normalize(enemy, enemyDir);
            distance = Normalize(item, itemDir);
            if (range > distance * 1.7) return;
            op->score += DOT(enemyDir, itemDir) * value * 0.5;
        }
        break;
    }
}

void AICallback_R_Lr300_FightingPros(CIdealRule* rule) {
    if (!rule) return;
    Operation* op = (Operation*)rule->field74;
    if (!op) return;
    CEntity* bot = rule->world->owner;
    if (!bot) return;
    switch (op->prototype->objectType) {
    case 1:
    case 2:
    case 5:
        op->score -= 1000;
        return;
    case 6:
        if (op->prototype->subtype) return;
        op->score -= 1000;
        if (!op->target) return;
        float value = EvaluateBotItemPickupScore(op->target->spawnParam, bot, rule, op->target);
        if (!bot->enemy) return;
        State* state = EnemyState(rule, bot->enemy);
        if (!state || !state->key || !op->target) return;
        int visible = (int)state->lastValue;
        float time = state->ReadFloat(11);
        float distance;
        if (visible == 1 && g_flServer_game_time - time <= 3) {
            op->score -= 300;
        } else {
            float item[3], enemy[3];
            SUB(op->target->origin, bot->origin, item);
            SUB(bot->enemy->origin, bot->origin, enemy);
            float itemDir[3], enemyDir[3];
            float range = Normalize(enemy, enemyDir);
            distance = Normalize(item, itemDir);
            if (range > distance * 1.7) return;
            op->score += DOT(enemyDir, itemDir) * value;
        }
        // The recent-sighting path reaches this test without assigning distance in the DLL.
        if (distance < 40000) op->score += (*(float*)&op->args[0] + 1) * (200 - distance * 0.005f) * 0.5;
        break;
    }
}

void AICallback_R_Ron_FightingPros(CIdealRule* rule) {
    if (!rule) return;
    Operation* op = (Operation*)rule->field74;
    if (!op) return;
    CEntity* bot = rule->world->owner;
    if (!bot) return;
    switch (op->prototype->objectType) {
    case 1:
    case 2:
    case 5:
        op->score -= 1000;
        return;
    case 6:
        if (op->prototype->subtype) return;
        op->score -= 1000;
        if (!op->target) return;
        float value = ScoreBotItemGoalVariantC(op->target->spawnParam, bot, rule, op->target);
        if (!bot->enemy) return;
        State* state = EnemyState(rule, bot->enemy);
        if (!state || !state->key || !op->target) return;
        int visible = (int)state->lastValue;
        float time = state->ReadFloat(11);
        float distance;
        if (visible == 1 && g_flServer_game_time - time <= 3) {
            op->score -= 300;
        } else {
            float item[3], enemy[3];
            SUB(op->target->origin, bot->origin, item);
            SUB(bot->enemy->origin, bot->origin, enemy);
            float itemDir[3], enemyDir[3];
            float range = Normalize(enemy, enemyDir);
            distance = Normalize(item, itemDir);
            if (range > distance * 1.7) return;
            op->score += DOT(enemyDir, itemDir) * value;
        }
        // The recent-sighting path reaches this test without assigning distance in the DLL.
        if (distance < 40000) op->score += (*(float*)&op->args[0] + 1) * (200 - distance * 0.005f) * 0.5;
        break;
    }
}

float EvaluateBotItemPickupScore(int kind, CEntity* bot, CIdealObject* obj, CEntity* item) {
    if (!bot) return 0;
    if (!CheckEntityNeedsItemOrAmmo(kind, bot)) return -2000;
    CPlayerState* ps = bot->playerState;
    float health = bot->health;
    float score = 0;
    unsigned weapons = GetEntityUsableWeaponsMask(bot);
    switch (kind) {
    case 0:
        if (!ps->autoHealActive) {
            score = 1500;
            if (health < 75) score += (80 - health) * 15;
        } else if (health < 75)
            score = (80 - health) * 15 + 700;
        else
            score = -100;
        break;
    case 1:
    case 2:
    case 3:
        if (health < 25) score += 400;
        if (health < 100) {
            score += (100 - health) * 3.6;
        } else
            score -= 100;
        break;
    case 4:
        if (health < 25) score += 800;
        if (health < 190)
            score += (270 - health) * 5;
        else
            score -= 100;
        break;
    // The local adjusted scores keep the separate VC6 ammunition bonus paths.
    case 5:
        score = (200 - ps->ammo[3]) * 0.25;
        if (ps->stats[7] & 2) {
            score *= 4;
            if (!weapons) score += 120;
        }
        break;
    case 6:
        score = (float)(50 - ps->ammo[0]);
        if (ps->stats[7] & 4) {
            score *= 1.2;
            if (!weapons) score += 100;
            break;
        }
        score *= 0.3;
        break;
    case 7:
        if (ps->ammo[1] < 20)
            score = (float)(170 - ps->ammo[1] * 3);
        else
            score = (float)(60 - ps->ammo[1]);
        if (ps->stats[7] & 32) {
            score *= 1.5;
            if (!weapons) score += 200;
            break;
        }
        score *= 0.4;
        break;
    case 8:
        if (ps->ammo[4] < 20)
            score = (float)(190 - ps->ammo[4] * 4);
        else
            score = (float)(54 - ps->ammo[4]);
        if (ps->stats[7] & 8) {
            score *= 1.5;
            if (!weapons) score += 100;
            break;
        }
        score *= 0.4;
        break;
    case 9:
        score = (float)(200 - ps->ammo[2]);
        if (ps->stats[7] & 0x140) {
            score *= 1.2;
            if (!weapons) {
                float adjusted = score + 100;
                score = adjusted;
            }
            break;
        }
        score *= 0.4;
        break;
    case 10:
        score = (float)((40 - ps->ammo[5]) * 4);
        break;
    case 11:
        score = (200 - ps->ammo[6]) * 1.4;
        if (ps->stats[7] & 128) {
            score *= 1.5;
            if (!weapons) score += 300;
        }
        break;
    case 17:
        if (!weapons) score += 580;
        if ((ps->stats[7] & 64) && ps->ammo[2] >= 40)
            score -= 10;
        else if ((ps->stats[7] & 8) && ps->ammo[4] >= 10)
            score -= 20;
        else if ((ps->stats[7] & 32) && ps->ammo[1] >= 5)
            score -= 10;
        if (!(ps->stats[7] & 2)) score += 110;
        score += 100 - ps->ammo[3];
        if (!(ps->stats[7] & 16)) score += 30;
        break;
    case 18:
        if (!weapons) score += 400;
        if ((ps->stats[7] & 64) && ps->ammo[2] >= 40)
            score += 10;
        else if ((ps->stats[7] & 8) && ps->ammo[4] >= 5)
            score += 10;
        else if ((ps->stats[7] & 32) && ps->ammo[1] >= 5)
            score += 10;
        else if (!(ps->stats[7] & 4))
            score += 60;
        else
            score += 40 - ps->ammo[0];
        break;
    case 20:
        if (!weapons) score += 520;
        if (!(ps->stats[7] & 8))
            score += 350;
        else
            score += (50 - ps->ammo[4]) * 4;
        break;
    case 25:
        if (!weapons) score = 2400;
        if (!(weapons & 16)) score += 1400;
        if (!(ps->stats[7] & 16))
            score += TimeSinceEnemy(obj, bot, 50) * 100 + 700;
        else
            score += (50 - ps->ammo[5]) * 20;
        break;
    case 22:
        if (!weapons) score += 900;
        if (!(ps->stats[7] & 32))
            score += 180;
        else
            score += 60 - ps->ammo[1];
        break;
    case 14:
        if (!weapons) score += 650;
        if (!(ps->stats[7] & 64))
            score += 115;
        else
            score += 160 - ps->ammo[2];
        break;
    case 15:
        if (!weapons) score += 320;
        if (!(ps->stats[7] & 256))
            score += 150;
        else
            score += 200 - ps->ammo[2];
        break;
    case 16:
        if (!weapons) score += 920;
        if (!(ps->stats[7] & 128))
            score += 350;
        else
            score += (200 - ps->ammo[6]);
        break;
    case 29:
    case 30:
        if (bot->health < 100 && ps->stats[4] < 180) score += (100 - bot->health) * 4;
        if (ps->stats[4] < 200) score += (200 - ps->stats[4]) * 5;
        if (ps->stats[4] < bot->health) score += (bot->health - ps->stats[4]) * 5;
        if ((ps->stats[4] < 10 && (ps->stats[7] & 32)) || ps->ammo[1] > 0) score += 1800;
        if (((ps->stats[4] < 200 && (ps->stats[7] & 32)) || ps->ammo[1] > 0))
            score += (200 - ps->stats[4]) * 10;
        break;
    case 33:
        score = 1500;
        break;
    case 34:
        if (bot->playerState && bot->playerState->persistent[1] == 1) score = 500;
        break;
    case 35:
        if (bot->playerState && bot->playerState->persistent[1] == 2) score = 500;
        break;
    case 31:
        score = 500;
        break;
    case 32:
        score = 500;
        break;
    case 36:
        score = 500;
        break;
    }
    if (item && (item->spawnFlags & 0x8000)) {
        if (item->flags & 512) {
            score *= 1.4;
            if (item->spawnParam == 22 && (ps->ammo[1] < 50 || (!(ps->stats[7] & 32)))) score += 300;
        } else
            score -= 1900;
    }
    // The DLL requires a valid item here, even though it guards the spawn flags above.
    CWaypointNode* node = item->currentWaypoint;
    bool hazard = false;
    if (node && (node->contents & 2) && node->triggerCount && node->triggers[0] &&
        node->triggers[0]->className && !_stricmp(node->triggers[0]->className, "trigger_hurt")) {
        hazard = true;
        score -= (item->currentWaypoint)->triggers[0]->touchDebounceTime * 800;
    }
    if (item && !hazard) {
        State* state = (State*)obj->GetCircumstance("C_ItemState", item);
        if (state) {
            float age = g_flServer_game_time - state->ReadFloat(3);
            if (age > 150) age = 150;
            score *= 0.9 + age * 0.025;
        }
    }
    return score;
}

float ScoreBotItemGoalVariantC(int kind, CEntity* bot, CIdealObject* obj, CEntity* item) {
    if (!bot) return 0;
    if (!CheckEntityNeedsItemOrAmmo(kind, bot)) return -2000;
    CPlayerState* ps = bot->playerState;
    float health = bot->health;
    float score = 0;
    unsigned weapons = GetEntityUsableWeaponsMask(bot);
    switch (kind) {
    case 0:
        if (!ps->autoHealActive) {
            score = 1500;
            if (health < 75) score += (80 - health) * 15;
        } else if (health < 75)
            score = (80 - health) * 15 + 700;
        else
            score = -100;
        break;
    case 1:
    case 2:
    case 3:
        if (health < 25) score += 500;
        if (health < 100) {
            score += (100 - health) * 7 + 100;
        } else
            score -= 100;
        break;
    case 4:
        if (health < 25) score += 700;
        if (health < 200)
            score += (250 - health) * 7;
        else
            score -= 100;
        break;
    // The local adjusted scores keep the separate VC6 ammunition bonus paths.
    case 5:
        score = (200 - ps->ammo[3]) * 0.5;
        if (ps->stats[7] & 2) {
            score *= 4;
            if (!weapons) score += 320;
        }
        break;
    case 6:
        score = (float)(50 - ps->ammo[0]);
        if (ps->stats[7] & 4) {
            score *= 1.2;
            if (!weapons) {
                float adjusted = score + 120;
                score = adjusted;
            }
            break;
        }
        score *= 0.3;
        break;
    case 7:
        if (ps->ammo[1] < 20)
            score = (float)(90 - ps->ammo[1] * 2);
        else
            score = (float)(60 - ps->ammo[1]);
        if (ps->stats[7] & 32) {
            score *= 1.5;
            if (!weapons) {
                float adjusted = score + 320;
                score = adjusted;
            }
            break;
        }
        score *= 0.4;
        break;
    case 8:
        if (ps->ammo[4] < 20)
            score = (float)(70 - ps->ammo[4] * 2);
        else
            score = (float)(54 - ps->ammo[4]);
        if (ps->stats[7] & 8) {
            score *= 1.5;
            if (!weapons) {
                float adjusted = score + 120;
                score = adjusted;
            }
            break;
        }
        score *= 0.4;
        break;
    case 9:
        score = (float)(200 - ps->ammo[2]);
        if (ps->stats[7] & 0x140) {
            score *= 3.2;
            if (!weapons) score += 420;
            break;
        }
        score *= 0.6;
        break;
    case 10:
        score = (float)((40 - ps->ammo[5]) * 8);
        if (ps->stats[7] & 16) {
            score *= 1.5;
            if (!weapons) score += 120;
            break;
        }
        score *= 0.3;
        break;
    case 11:
        score = (float)((200 - ps->ammo[6]) * 2);
        if (ps->stats[7] & 128) {
            score *= 1.5;
            if (!weapons) score += 300;
        }
        break;
    case 17:
        if (!weapons) score = 1580;
        if (!(ps->stats[7] & 2)) score += TimeSinceEnemy(obj, bot, 45) * 40 + 210;
        score += 200 - ps->ammo[3];
        break;
    case 18:
        if (!weapons) score += 350;
        if (!(ps->stats[7] & 4))
            score += 60;
        else
            score += 40 - ps->ammo[0];
        break;
    case 20:
        if (!weapons) score += 420;
        if (!(ps->stats[7] & 8))
            score += 150;
        else
            score += (50 - ps->ammo[4]);
        break;
    case 25:
        if (!weapons) score += 500;
        if (!(ps->stats[7] & 16))
            score += 230;
        else
            score += (50 - ps->ammo[5]) * 6;
        break;
    case 22:
        if (!weapons) score += 800;
        if (!(ps->stats[7] & 32))
            score += 180;
        else
            score += 60 - ps->ammo[1];
        break;
    case 14:
        if (!weapons) score = 1350;
        if (!(ps->stats[7] & 64))
            score += TimeSinceEnemy(obj, bot, 50) * 150 + 115;
        else
            score += 160 - ps->ammo[2];
        break;
    case 15:
        if (!weapons) score += 320;
        if (!(ps->stats[7] & 256))
            score += 150;
        else
            score += 200 - ps->ammo[2];
        break;
    case 16:
        if (!weapons) score += 620;
        if (!(ps->stats[7] & 128))
            score += 750;
        else
            score += (200 - ps->ammo[6]) * 4;
        break;
    case 29:
    case 30:
        if (bot->health < 100 && ps->stats[4] < 180) score += (100 - bot->health) * 4;
        if (ps->stats[4] < 200) score += (200 - ps->stats[4]) * 5;
        if ((ps->stats[4] < 10 && (ps->stats[7] & 32)) || ps->ammo[1] > 0) score += 1000;
        break;
    case 31:
        score = 2500;
        break;
    case 34:
        if (bot->playerState && bot->playerState->persistent[1] == 1) score = 500;
        break;
    case 35:
        if (bot->playerState && bot->playerState->persistent[1] == 2) score = 500;
        break;
    case 33:
        score = 500;
        break;
    case 32:
        score = 500;
        break;
    case 36:
        score = 500;
        break;
    }
    if (item && (item->spawnFlags & 0x8000)) {
        if (item->flags & 512) {
            score *= 1.7;
            if (item->spawnParam == 22 && (ps->ammo[1] < 50)) score += 300;
        } else
            score -= 1000;
    }
    // The DLL requires a valid item here, even though it guards the spawn flags above.
    CWaypointNode* node = item->currentWaypoint;
    bool hazard = false;
    if (node && (node->contents & 2) && node->triggerCount && node->triggers[0] &&
        node->triggers[0]->className && !_stricmp(node->triggers[0]->className, "trigger_hurt")) {
        hazard = true;
        score -= (item->currentWaypoint)->triggers[0]->touchDebounceTime * 800;
    }
    if (item && !hazard) {
        State* state = (State*)obj->GetCircumstance("C_ItemState", item);
        if (state) {
            float age = g_flServer_game_time - state->ReadFloat(3);
            if (age > 150) age = 150;
            score *= 0.9 + age * 0.025;
        }
    }
    return score;
}

void AICallback_R_Lr300_TakeItem(CIdealRule* rule) {
    if (!rule) return;
    Operation* op = (Operation*)rule->field74;
    CEntity* bot = rule->world->owner;
    if (!bot) return;
    CPlayerState* ps = bot->playerState;
    unsigned weapons = GetEntityUsableWeaponsMask(bot);
    if (!op) return;
    Goal* goal;

    float penalty = 0, distance, value;
    CEntity* item = 0;
    if ((goal = (Goal*)rule->parent) && goal->type == 3) {
        goal->ValidateItem();
        item = (CEntity*)goal->item;
        if (item) {
            float delta[3];
            SUB(bot->origin, item->origin, delta);
            distance = Root(DOT(delta, delta));
            if (distance < 1000) {
                value = EvaluateBotItemPickupScore(item->spawnParam, bot, rule, item);
                penalty = (1000 - distance) * value * 0.022;
                if (distance < 300) penalty *= 2;
                if (bot->health < 75 && item->entityType >= 0 && item->entityType <= 4)
                    penalty *= (100 - bot->health) * 0.04;
            }
        }
    }
    CIdealWorld* world = rule->world;
    if (!world->path.stuck || world->path.creationTime == g_flServer_game_time) {
        penalty += world->path.direct ? 550.0f : (64 + world->path.cursor - world->path.count) * 9;
    }
    switch (op->prototype->objectType) {
    case 1:
        switch (op->prototype->subtype) {
        case 2:
        case 3:
        case 4:
            op->score -= penalty;
            if (!item) return;
            if (!GetEntityUsableWeaponsMask(bot)) {
                if (item->spawnParam >= 13 && item->spawnParam <= 28) op->score -= penalty;
                if (item->spawnParam == 25) op->score -= 100;
            }
            if (item->spawnParam >= 0 && item->spawnParam <= 4 && bot->health < 75)
                op->score -= (75 - bot->health) * penalty * 0.05;
        }
        break;
    case 2:
        switch (op->prototype->subtype) {
        case 0:
        case 1:
        case 2:
            op->score -= 400;
        }
        break;
    case 3:
        op->score -= 200;
        return;
    case 6:
        if (!op->target) return;
        switch (op->prototype->subtype) {
        case 1:
        case 2:
            if (!weapons)
                op->score -= 80;
            else if (!(weapons & 500))
                op->score -= 40;
            if (ps->stats[4] < 20 && bot->health < 30)
                op->score -= 20;
            else if (ps->stats[4] < 50 || bot->health < 25)
                op->score -= 10;
            break;
        case 0: {
            if (op->target->entityType != 55) return;
            if (CheckEntityNeedsItemOrAmmo(op->target->spawnParam, bot)) {
                PenalizeRespawn(rule, op);
                float score = EvaluateBotItemPickupScore(op->target->spawnParam, bot, rule, op->target);
                op->score += (*(float*)&op->args[0] + 1) * score;
            } else
                op->score -= 2000;
            break;
        }
        }
        break;
    }
}

void AICallback_R_Ron_TakeItem(CIdealRule* rule) {
    if (!rule) return;
    Operation* op = (Operation*)rule->field74;
    CEntity* bot = rule->world->owner;
    if (!op) return;
    Goal* goal = (Goal*)rule->parent;

    float penalty = 0;
    CEntity* item = 0;
    float distance = 0, value = 0;
    if (goal && goal->type == 3) {
        goal->ValidateItem();
        item = (CEntity*)goal->item;
        if (item) {
            float delta[3];
            SUB(bot->origin, item->origin, delta);
            float dist = Root(DOT(delta, delta));
            distance = dist;
            if (dist < 1000) {
                value = ScoreBotItemGoalVariantC(item->spawnParam, bot, rule, item);
                penalty = (1000 - dist) * 0.012 * value;
                if (dist < 300) penalty *= 2;
                if (bot->health < 75 && item->entityType >= 0 && item->entityType <= 4)
                    penalty *= (100 - bot->health) * 0.03;
            }
        }
    }
    CIdealWorld* world = rule->world;
    if (!world->path.stuck || world->path.creationTime == g_flServer_game_time) {
        penalty += world->path.direct ? 500.0f : (64 + world->path.cursor - world->path.count) * 8;
    }
    switch (op->prototype->objectType) {
    case 1:
        switch (op->prototype->subtype) {
        case 2:
        case 3:
        case 4:
            op->score -= penalty;
            if (!item) return;
            if (!GetEntityUsableWeaponsMask(bot)) {
                if (item->spawnParam >= 13 && item->spawnParam <= 28) op->score -= penalty;
                if (item->spawnParam == 22) op->score -= 100;
            }
            if (item->spawnParam >= 0 && item->spawnParam <= 4 && bot->health < 75)
                op->score -= (75 - bot->health) * penalty * 0.02;
        }
        break;
    case 2:
        switch (op->prototype->subtype) {
        case 0:
        case 1:
        case 2:
            op->score -= 400;
        }
        break;
    case 6:
        switch (op->prototype->subtype) {
        case 0:
            if (op->target && op->target->entityType == 55) {
                float delta[3];
                SUB(bot->origin, op->target->origin, delta);
                float candidate = Root(DOT(delta, delta));
                if (candidate < distance) {
                    penalty = value + 100;
                } else
                    penalty = candidate / (distance + 1) * value + 130;
            }
            op->score -= penalty;
            break;
        case 1:
        case 2:
            op->score -= 100;
            op->score -= penalty * 0.05;
            break;
        }
        break;
    }
}

void AICallback_Lr300_Fighting_GetTargetsFild(Goal* goal) {
    int duel, pros, evas, duelScore, prosScore, evasScore;
    BotSelectCombatWeapons_10082c40(goal, &duel, &duelScore, &pros, &prosScore, &evas, &evasScore);
    Operation* group = goal->world->CreateIdealOperationEntry(0, 0, 0, 2, 0, 0, 0, 0, 0);
    group->world.InsertAfter(&goal->world->pendingOps);
    OFFER(Duel, duel, duelScore);
    OFFER(Pros, pros, prosScore);
    OFFER(Evas, evas, evasScore);
}

void AICallback_Ron_Fighting_GetTargetsFild(Goal* goal) {
    int duel, pros, evas, duelScore, prosScore, evasScore;
    BotSelectCombatWeapons_100886f0(goal, &duel, &duelScore, &pros, &prosScore, &evas, &evasScore);
    Operation* group = goal->world->CreateIdealOperationEntry(0, 0, 0, 2, 0, 0, 0, 0, 0);
    group->world.InsertAfter(&goal->world->pendingOps);
    OFFER(Duel, duel, duelScore);
    OFFER(Pros, pros, prosScore);
    OFFER(Evas, evas, evasScore);
}

void AICallback_Gregor_Fighting_GetTargetsFild(Goal* goal) {
    int duel, pros, evas, duelScore, prosScore, evasScore;
    BotSelectCombatWeapons_1008dd40(goal, &duel, &duelScore, &pros, &prosScore, &evas, &evasScore);
    Operation* group = goal->world->CreateIdealOperationEntry(0, 0, 0, 2, 0, 0, 0, 0, 0);
    group->world.InsertAfter(&goal->world->pendingOps);
    goal->ValidateEnemy();
    OFFER(Duel, duel, duelScore);
    OFFER(Pros, pros, prosScore);
    OFFER(Evas, evas, evasScore);
}

void AICallback_Lr300_Fighting_Control_Think(CIdealObject* obj, void* event) {
    SHINE_GUARD("AIF_OBJ_Fighting_Control_Think") {
        obj->nextThink = g_flServer_game_time + 0.5;
        CEntity* bot = obj->world->owner;
        Goal* main = obj->world->mainObjective;
        if (obj->world->mainObjective && obj->world->mainObjective->parentGoal == obj) return;
        if (main && main->parentGoal && ((Goal*)main->parentGoal)->parentGoal == obj) return;
        SelectBotFightingWeapon((Goal*)obj, BotSelectCombatWeapons_10082c40);
        State* nearest = (State*)obj->GetCircumstance("C_Nearst_Enemy", 0);
        if (!nearest || nearest->lastValue <= 0) return;
        CIdealObject* sentence = obj->GetSentence("S_BeginNewFighting");
        if (!sentence) return;
        Operation* group = obj->world->CreateIdealOperationEntry(event, 0, 0, 5, 0, 0, 0, 0, 0);
        if (!group) return;
        group->world.InsertAfter(&obj->world->pendingOps);
        int skill = obj->world->GetIndexedClampedDigitFromAIString(1);
        for (int i = 0; i < nearest->lastValue; ++i) {
            CEntity* enemy = (CEntity*)nearest->ReadDword(i);
            if (!enemy) continue;
            State* state = EnemyState(obj, enemy);
            if (!state || !state->key) continue;
            int visible = (int)state->lastValue;
            float amount = state->ReadFloat(6);
            Operation* op = obj->world->CreateIdealOperationEntry(
                event, sentence, 0, 5, (CEntity*)nearest->ReadDword(i), 0, 0, 0, 0);
            if (!op) return;
            if (amount <= 0)
                op->score -= 200;
            else if (amount <= 25)
                op->score += (30 - amount) * 8;
            if (visible == 1 && amount > 0) {
                op->score += 100;
                if (Within(bot->origin, state->points[0], 400)) {
                    float d = RangeSq(bot->origin, state->points[0]) / 400.0;
                    op->score += 400 - d;
                }
            }
            if (enemy->entityType != 41)
                op->score += skill * 17 - 100;
            else
                op->score -= skill * 17 - 100;
            op->child.InsertAfter(&group->child);
        }
    }
    SHINE_UNGUARD
}

void AICallback_Ron_Fighting_Control_Think(CIdealObject* obj, void* event) {
    SHINE_GUARD("AIF_OBJ_Fighting_Control_Think") {
        obj->nextThink = g_flServer_game_time + 0.5;
        CEntity* bot = obj->world->owner;
        Goal* main = obj->world->mainObjective;
        if (obj->world->mainObjective && obj->world->mainObjective->parentGoal == obj) return;
        if (main && main->parentGoal && ((Goal*)main->parentGoal)->parentGoal == obj) return;
        SelectBotFightingWeapon((Goal*)obj, BotSelectCombatWeapons_100886f0);
        State* nearest = (State*)obj->GetCircumstance("C_Nearst_Enemy", 0);
        if (!nearest || nearest->lastValue <= 0) return;
        CIdealObject* sentence = obj->GetSentence("S_BeginNewFighting");
        if (!sentence) return;
        Operation* group = obj->world->CreateIdealOperationEntry(event, 0, 0, 5, 0, 0, 0, 0, 0);
        if (!group) return;
        group->world.InsertAfter(&obj->world->pendingOps);
        int skill = obj->world->GetIndexedClampedDigitFromAIString(1);
        for (int i = 0; i < nearest->lastValue; ++i) {
            CEntity* enemy = (CEntity*)nearest->ReadDword(i);
            if (!enemy) continue;
            State* state = EnemyState(obj, enemy);
            if (!state || !state->key) continue;
            int visible = (int)state->lastValue;
            float amount = state->ReadFloat(6);
            Operation* op = obj->world->CreateIdealOperationEntry(
                event, sentence, 0, 5, (CEntity*)nearest->ReadDword(i), 0, 0, 0, 0);
            if (!op) return;
            if (amount <= 0)
                op->score -= 250;
            else if (amount <= 25)
                op->score += (30 - amount) * 18;
            if (visible == 1 && amount > 0) {
                op->score += 100;
                if (Within(bot->origin, state->points[0], 300)) {
                    float d = RangeSq(bot->origin, state->points[0]) / 300.0;
                    op->score += 400 - d;
                }
            }
            if (enemy->entityType != 41)
                op->score += skill * 25 - 100;
            else
                op->score -= skill * 25 - 100;
            op->child.InsertAfter(&group->child);
        }
    }
    SHINE_UNGUARD
}

void AICallback_Gregor_Fighting_Control_Think(CIdealObject* obj, void* event) {
    SHINE_GUARD("AIF_OBJ_Gregor_Fighting_Control_Think") {
        obj->nextThink = g_flServer_game_time + 0.5;
        CEntity* bot = obj->world->owner;
        Goal* main = obj->world->mainObjective;
        if (obj->world->mainObjective && obj->world->mainObjective->parentGoal == obj) return;
        if (main && main->parentGoal && ((Goal*)main->parentGoal)->parentGoal == obj) return;
        SelectBotFightingWeapon((Goal*)obj, BotSelectCombatWeapons_1008dd40);
        State* nearest = (State*)obj->GetCircumstance("C_Nearst_Enemy", 0);
        if (!nearest || nearest->lastValue <= 0) return;
        CIdealObject* sentence = obj->GetSentence("S_BeginNewFighting");
        if (!sentence) return;
        Operation* group = obj->world->CreateIdealOperationEntry(event, 0, 0, 5, 0, 0, 0, 0, 0);
        if (!group) return;
        group->world.InsertAfter(&obj->world->pendingOps);
        int skill = obj->world->GetIndexedClampedDigitFromAIString(1);
        for (int i = 0; i < nearest->lastValue; ++i) {
            CEntity* enemy = (CEntity*)nearest->ReadDword(i);
            if (!enemy) continue;
            State* state = EnemyState(obj, enemy);
            if (!state || !state->key) continue;
            int visible = (int)state->lastValue;
            float amount = state->ReadFloat(6);
            Operation* op = obj->world->CreateIdealOperationEntry(
                event, sentence, 0, 5, (CEntity*)nearest->ReadDword(i), 0, 0, 0, 0);
            if (!op) return;
            if (amount <= 0)
                op->score -= 250;
            else if (amount <= 25)
                op->score += (30 - amount) * 18;
            if (visible == 1 && amount > 0) {
                op->score += 100;
                if (Within(bot->origin, state->points[0], 300)) {
                    float d = RangeSq(bot->origin, state->points[0]) / 300.0;
                    op->score += 400 - d * 1.3;
                }
            }
            if (enemy->entityType != 41)
                op->score += skill * 12 - 100;
            else
                op->score -= skill * 12 - 100;
            op->child.InsertAfter(&group->child);
        }
    }
    SHINE_UNGUARD
}

void AICallback_Lr300_FightingDuel_GetTargetsFild(Goal* goal) {
    CEntity* bot = goal->world->owner;
    goal->ValidateEnemy();
    CEntity* enemy = (CEntity*)goal->enemy;
    if (!enemy) return;
    if (!bot->currentWaypoint) {
        float where[3];
        where[2] = bot->origin[2] + 30;
        where[0] = bot->origin[0];
        where[1] = bot->origin[1];
        bot->currentWaypoint = g_sBotWaypointGraph.FindNearestWaypointInGrid(where);
    }

    CWaypointNode* start = bot->currentWaypoint;
    if (!start) return;
    CWaypointNode* nodes[256];
    int n = start->CollectWaypointsBfs(nodes, 256, 10);
    int i;
    for (i = 0; i < n; ++i)
        nodes[i]->landingScore = 0;
    float highest = -1000000;
    CWaypointNode* best = 0;
    float forward[3];
    AnglesToForwardRightUpVectors(enemy->playerState->viewAngles, forward, 0, 0);
    State* state = EnemyState(goal, enemy);
    if (!state || !state->key) return;
    float pos[3];
    float delta[3];
    COPY(state->points[0], pos);
    pos[2] += 30;
    for (i = 0; i < n; ++i) {
        if (nodes[i] == bot->currentWaypoint) nodes[i]->landingScore -= 180;
        SUB(pos, nodes[i]->origin, delta);
        float dz = delta[2];
        if (dz < 0) {
            float diff = dz;
            if (diff > 512) diff = 512;
            nodes[i]->landingScore += diff * 0.2;
            if (nodes[i]->coverOrDuel) nodes[i]->landingScore += 80;
        }
        WATER_SCORE(0.5);

        SUB(nodes[i]->origin, pos, delta);
        double distance = Root(DOT(delta, delta));
        float value = ScoreWeaponRangeEffectiveness(GetEntityActiveWeaponIndex(bot), distance);
        nodes[i]->landingScore += value * 200;
        float aim[3], offset[3], step[3];
        SUB(enemy->origin, bot->origin, aim);
        float range = FastNormalize(aim);
        SUB(enemy->origin, nodes[i]->origin, offset);
        if (range < 400) {
            FastNormalize(offset);
            nodes[i]->landingScore += (1 - DOT(forward, offset)) * 100;
        }
        SUB(nodes[i]->origin, bot->origin, step);
        float travel = FastNormalize(step);
        float dot = DOT(aim, step);
        float side = 1 - dot * dot;
        nodes[i]->landingScore += side * 100;
        if (travel < 1000) {
            if (travel > 300)
                nodes[i]->landingScore += (1000 - travel) * side * 0.2;
            else
                nodes[i]->landingScore += side * travel * 0.5;
        }
        if (nodes[i]->landingScore > highest) {
            highest = nodes[i]->landingScore;
            best = nodes[i];
        }
    }

    COPY(best->origin, delta);
    goal->waypoint = best;
    goal->moveTo = 2;
    COPY(delta, goal->point);
    goal->SetStorageDword(1, start->number);
}

void AICallback_Ron_FightingDuel_GetTargetsFild(Goal* goal) {
    CEntity* bot = goal->world->owner;
    goal->ValidateEnemy();
    CEntity* enemy = (CEntity*)goal->enemy;
    if (!enemy) return;
    if (!bot->currentWaypoint) {
        float where[3];
        where[2] = bot->origin[2] + 30;
        where[0] = bot->origin[0];
        where[1] = bot->origin[1];
        bot->currentWaypoint = g_sBotWaypointGraph.FindNearestWaypointInGrid(where);
    }

    CWaypointNode* start = bot->currentWaypoint;
    if (!start) return;
    CWaypointNode* nodes[256];
    int n = start->CollectWaypointsBfs(nodes, 256, 10);
    int i;
    for (i = 0; i < n; ++i)
        nodes[i]->landingScore = 0;
    float highest = -1000000;
    CWaypointNode* best = 0;
    float forward[3];
    AnglesToForwardRightUpVectors(enemy->playerState->viewAngles, forward, 0, 0);
    State* state = EnemyState(goal, enemy);
    if ((!state) | (!state->key)) return;
    float pos[3];
    float delta[3];
    COPY(state->points[0], pos);
    pos[2] += 30;
    for (i = 0; i < n; ++i) {
        if (nodes[i] == bot->currentWaypoint) nodes[i]->landingScore -= 180;
        SUB(pos, nodes[i]->origin, delta);
        float dz = delta[2];
        if (dz < 0) {
            float diff = dz;
            if (diff > 512) diff = 512;
            nodes[i]->landingScore += diff * 0.2;
            if (nodes[i]->coverOrDuel) nodes[i]->landingScore += 80;
        }
        WATER_SCORE(0.5);

        SUB(nodes[i]->origin, pos, delta);
        double distance = Root(DOT(delta, delta));
        float value = ScoreWeaponRangeEffectiveness(GetEntityActiveWeaponIndex(bot), distance);
        nodes[i]->landingScore += value * 200;
        float aim[3], offset[3], step[3];
        SUB(enemy->origin, bot->origin, aim);
        float range = FastNormalize(aim);
        SUB(enemy->origin, nodes[i]->origin, offset);
        if (range < 400) {
            FastNormalize(offset);
            nodes[i]->landingScore += (1 - DOT(forward, offset)) * 100;
        }
        SUB(nodes[i]->origin, bot->origin, step);
        float travel = FastNormalize(step);
        float dot = DOT(aim, step);
        float side = 1 - dot * dot;
        nodes[i]->landingScore += side * 100;
        if (travel < 1000) {
            if (travel > 300)
                nodes[i]->landingScore += (1000 - travel) * side * 0.2;
            else
                nodes[i]->landingScore += side * travel * 0.5;
        }
        if (nodes[i]->landingScore > highest) {
            highest = nodes[i]->landingScore;
            best = nodes[i];
        }
    }

    COPY(best->origin, delta);
    goal->waypoint = best;
    goal->moveTo = 2;
    COPY(delta, goal->point);
    goal->SetStorageDword(1, start->number);
}

void AICallback_Ron_FightingEvas_GetTargetsFild(Goal* goal) {
    CEntity* bot = goal->world->owner;
    goal->ValidateEnemy();
    CEntity* enemy = (CEntity*)goal->enemy;
    if (!enemy) return;
    State* state = EnemyState(goal, enemy);
    if (!state || !state->key) return;
    float pos[3];

    COPY(state->points[0], pos);
    pos[2] += 30;
    CWaypointNode* target;
    WaypointEnvironment environment;
    if ((int)state->lastValue == 1) {
        target = enemy->currentWaypoint;
        environment.env = enemy->waypointEnvironment;
    } else {
        target = (CWaypointNode*)state->ReadDword(15);
        environment.env = (unsigned char)state->GetStorageWord0(14);
    }
    target = g_sBotWaypointGraph.SearchIdealWaypointGraph(
        pos, target, target ? target->groundObject : g_ppServer_entities[0], &environment.env, 0);
    state->WriteDword(15, (unsigned)target);
    state->SetStorageWord0(14, environment.value & 255);

    if (!target) return;

    if (!bot->currentWaypoint) {
        float where[3];
        where[2] = bot->origin[2] + 30;
        where[0] = bot->origin[0];
        where[1] = bot->origin[1];
        bot->currentWaypoint = g_sBotWaypointGraph.FindNearestWaypointInGrid(where);
    }
    if (!bot->currentWaypoint) return;
    float initial = DistanceSq(bot->origin, pos) + 1000;
    CWaypointNode *nodes[256], *other[256];
    int n = bot->currentWaypoint->CollectWaypointsBfs(nodes, 256, 12);
    int i;
    for (i = 0; i < n; ++i) {
        nodes[i]->landingScore = (float)(nodes[i]->hops * 10);
        float relative = DistanceSq(pos, nodes[i]->origin) / initial - 1;
        if (relative > 20)
            relative = 20;
        else if (relative < 0)
            relative *= 20;
        nodes[i]->landingScore += relative * 10;
    }
    target->CollectWaypointsBfs(other, 256, 12);
    if (n <= 0) return;
    CWaypointNode* best = 0;
    float highest = -1000000;
    for (i = 0; i < n; ++i) {
        if (nodes[i]->searchGeneration == g_nWaypoint_search_gen)
            nodes[i]->landingScore += nodes[i]->hops * 5;
        else
            nodes[i]->landingScore += 200;
        WATER_SCORE(1.2);
        HEIGHT_SCORE();
        nodes[i]->landingScore += 256 - nodes[i]->envPointCount;
        nodes[i]->landingScore += (8 - nodes[i]->neighborCount) * 10;
        if (nodes[i]->groundObject) nodes[i]->landingScore -= 500;
        float delta[3];
        SUB(nodes[i]->origin, pos, delta);
        nodes[i]->landingScore += Root(DOT(delta, delta)) * 0.04;
        nodes[i]->landingScore += delta[2] * 0.05;
        if (nodes[i]->landingScore > highest) {
            highest = nodes[i]->landingScore;
            best = nodes[i];
        }
    }
    float destination[3];
    COPY(best->origin, destination);
    goal->moveTo = 1;
    COPY(destination, goal->point);
    goal->SetStorageDword(1, target->number);
}

void AICallback_Lr300_FightingPros_GetTargetsFild(Goal* goal) {
    CEntity* bot = goal->world->owner;
    goal->ValidateEnemy();
    CEntity* enemy = (CEntity*)goal->enemy;
    if (!enemy) return;
    State* state = EnemyState(goal, enemy);
    if (!state || !state->key) return;
    float pos[3];

    COPY(state->points[0], pos);
    pos[2] += 30;
    CWaypointNode* target;
    WaypointEnvironment environment;
    if ((int)state->lastValue == 1) {
        target = enemy->currentWaypoint;
        environment.env = enemy->waypointEnvironment;
    } else {
        target = (CWaypointNode*)state->ReadDword(15);
        environment.env = (unsigned char)state->GetStorageWord0(14);
    }
    target = g_sBotWaypointGraph.SearchIdealWaypointGraph(
        pos, target, target ? target->groundObject : g_ppServer_entities[0], &environment.env, 0);
    state->WriteDword(15, (unsigned)target);
    state->SetStorageWord0(14, environment.value & 255);

    if (!target) return;
    float initial = DistanceSq(bot->origin, pos);
    if (!bot->currentWaypoint) return;
    CWaypointNode *nodes[256], *other[256];
    int n = bot->currentWaypoint->CollectWaypointsBfs(nodes, 256, 12);
    int i;
    for (i = 0; i < n; ++i) {
        float d = DistanceSq(pos, nodes[i]->origin);
        if (d < 10000) d = 10000;
        float relative = initial / (d + 10000);
        if (relative > 20) relative = 20;
        nodes[i]->landingScore = relative * 10;
    }
    target->CollectWaypointsBfs(other, 256, 12);
    if (n <= 0) return;
    float forward[3];
    AnglesToForwardRightUpVectors(enemy->playerState->viewAngles, forward, 0, 0);
    CWaypointNode* best = 0;
    float highest = -1000000;
    for (i = 0; i < n; ++i) {
        if (nodes[i]->searchGeneration == g_nWaypoint_search_gen)
            nodes[i]->landingScore += 12 - nodes[i]->hops * 10;
        else
            nodes[i]->landingScore -= 400;
        WATER_SCORE(1.2);
        HEIGHT_SCORE();
        float delta[3];
        SUB(nodes[i]->origin, pos, delta);
        float square = DOT(delta, delta);
        float distance = Root(square);
        float value = ScoreWeaponRangeEffectiveness(GetEntityActiveWeaponIndex(bot), distance);
        nodes[i]->landingScore += value * 200;
        if (distance < 1000) nodes[i]->landingScore += (1000 - distance) * 0.1;
        nodes[i]->landingScore += delta[2] * 0.05;
        NormalizeFromSquare(delta, DOT(delta, delta));
        float dot = DOT(forward, delta);
        nodes[i]->landingScore += (1 - dot) * 200;
        float side = 1 - dot * dot;
        if (side < 0)
            side = 0;
        else {
            side *= side;
            side *= side;
        }
        nodes[i]->landingScore += side * 250;
        if (nodes[i]->landingScore > highest) {
            highest = nodes[i]->landingScore;
            best = nodes[i];
        }
    }
    float destination[3];
    COPY(best->origin, destination);
    COPY(destination, goal->point);
    goal->moveTo = 1;
    goal->SetStorageDword(1, target->number);
}

void AICallback_Ron_FightingPros_GetTargetsFild(Goal* goal) {
    CEntity* bot = goal->world->owner;
    goal->ValidateEnemy();
    CEntity* enemy = (CEntity*)goal->enemy;
    if (!enemy) return;
    State* state = EnemyState(goal, enemy);
    if (!state || !state->key) return;
    float pos[3];

    COPY(state->points[0], pos);
    pos[2] += 30;
    CWaypointNode* target;
    WaypointEnvironment environment;
    if ((int)state->lastValue == 1) {
        target = enemy->currentWaypoint;
        environment.env = enemy->waypointEnvironment;
    } else {
        target = (CWaypointNode*)state->ReadDword(15);
        environment.env = (unsigned char)state->GetStorageWord0(14);
    }
    target = g_sBotWaypointGraph.SearchIdealWaypointGraph(
        pos, target, target ? target->groundObject : g_ppServer_entities[0], &environment.env, 0);
    state->WriteDword(15, (unsigned)target);
    state->SetStorageWord0(14, environment.value & 255);

    if (!target) return;
    float initial = DistanceSq(bot->origin, pos);
    if (!bot->currentWaypoint) return;
    CWaypointNode *nodes[256], *other[256];
    int n = bot->currentWaypoint->CollectWaypointsBfs(nodes, 256, 12);
    int i;
    for (i = 0; i < n; ++i) {
        float d = DistanceSq(pos, nodes[i]->origin);
        if (d < 10000) d = 10000;
        float relative = initial / (d + 10000);
        if (relative > 20) relative = 20;
        nodes[i]->landingScore = relative * 10;
    }
    target->CollectWaypointsBfs(other, 256, 12);
    if (n <= 0) return;
    float forward[3];
    AnglesToForwardRightUpVectors(enemy->playerState->viewAngles, forward, 0, 0);
    CWaypointNode* best = 0;
    float highest = -1000000;
    for (i = 0; i < n; ++i) {
        if (nodes[i]->searchGeneration == g_nWaypoint_search_gen)
            nodes[i]->landingScore += (4 - nodes[i]->hops) * 50;
        else
            nodes[i]->landingScore -= 400;
        WATER_SCORE(1.2);
        HEIGHT_SCORE();
        float delta[3];
        SUB(nodes[i]->origin, pos, delta);
        float square = DOT(delta, delta);
        float distance = Root(square);
        float value = ScoreWeaponRangeEffectiveness(GetEntityActiveWeaponIndex(bot), distance);
        nodes[i]->landingScore += value * 200;
        if (distance < 1000) nodes[i]->landingScore += (1000 - distance) * 0.1;
        nodes[i]->landingScore += delta[2] * 0.05;
        NormalizeFromSquare(delta, DOT(delta, delta));
        float dot = DOT(forward, delta);
        nodes[i]->landingScore += (1 - dot) * 200;
        float side = 1 - dot * dot;
        if (side < 0)
            side = 0;
        else {
            side *= side;
            side *= side;
        }
        nodes[i]->landingScore += side * 250;
        if (nodes[i]->landingScore > highest) {
            highest = nodes[i]->landingScore;
            best = nodes[i];
        }
    }
    float destination[3];
    COPY(best->origin, destination);
    COPY(destination, goal->point);
    goal->moveTo = 1;
    goal->SetStorageDword(1, target->number);
}

void AICallback_Gregor_FightingEvas_GetTargetsFild(Goal* goal) {
    goal->ValidateEnemy();
    CEntity* enemy = (CEntity*)goal->enemy;
    CEntity* bot = goal->world->owner;
    if (!enemy) return;
    State* state = EnemyState(goal, enemy);
    goal->GetCircumstance("C_EnemyPredict", enemy);
    if (!state || !state->key) return;
    float pos[3];

    COPY(state->points[0], pos);
    pos[2] += 30;
    CWaypointNode* target;
    WaypointEnvironment environment;
    if ((int)state->lastValue == 1) {
        target = enemy->currentWaypoint;
        environment.env = enemy->waypointEnvironment;
    } else {
        target = (CWaypointNode*)state->ReadDword(15);
        environment.env = (unsigned char)state->GetStorageWord0(14);
    }
    target = g_sBotWaypointGraph.SearchIdealWaypointGraph(
        pos, target, target ? target->groundObject : g_ppServer_entities[0], &environment.env, 0);
    state->WriteDword(15, (unsigned)target);
    state->SetStorageWord0(14, environment.value & 255);

    if (!target) return;

    if (!bot->currentWaypoint) {
        float where[3];
        where[2] = bot->origin[2] + 30;
        where[0] = bot->origin[0];
        where[1] = bot->origin[1];
        bot->currentWaypoint = g_sBotWaypointGraph.FindNearestWaypointInGrid(where);
    }
    CWaypointNode* start = bot->currentWaypoint;
    if (!start) return;
    float initial = DistanceSq(bot->origin, pos) + 1000;
    CWaypointNode *nodes[256], *other[256];
    // The DLL relies on the nearby-item list having at most 24 eligible entries.
    State* items[24];
    State* nearby = (State*)goal->GetCircumstance("C_Nearst_Items", 0);
    int itemCount = 0;
    if (nearby) {
        for (int j = 0; j < nearby->lastValue; ++j) {
            CEntity* ent = (CEntity*)nearby->ReadDword(j);
            State* item = (State*)goal->GetCircumstance("C_ItemState", ent);
            if (item && item->ReadFloat(1) <= g_flServer_game_time && item->key &&
                ((CEntity*)item->key)->currentWaypoint)
                items[itemCount++] = item;
        }
    }
    int n = start->CollectWaypointsBfs(nodes, 256, 12);
    int i;
    for (i = 0; i < n; ++i) {
        nodes[i]->landingScore = (float)(nodes[i]->hops * 10);
        float relative = DistanceSq(pos, nodes[i]->origin) / initial - 1;
        if (relative > 20)
            relative = 20;
        else if (relative < 0)
            relative *= 20;
        nodes[i]->landingScore += relative * 10;
    }
    for (i = 0; i < itemCount; ++i) {
        State* item = items[i];
        CEntity* ent = (CEntity*)item->key;
        int type = ent->spawnParam;
        float score = ScoreBotItemGoalVariantD(type, bot, goal, ent);
        if (score > 0) ((CEntity*)item->key)->currentWaypoint->landingScore += score;
    }
    target->CollectWaypointsBfs(other, 256, 12);
    if (n <= 0) return;
    CWaypointNode* best = 0;
    float highest = -1000000;
    for (i = 0; i < n; ++i) {
        if (nodes[i]->searchGeneration == g_nWaypoint_search_gen)
            nodes[i]->landingScore += nodes[i]->hops * 5;
        else
            nodes[i]->landingScore += 200;
        if (bot->inWater > 0 && nodes[i]->origin[2] > bot->origin[2] + 40) {
            float lift = nodes[i]->origin[2] - (bot->origin[2] + 40);
            if (lift > 256) lift = 256;
            nodes[i]->landingScore += lift * 1.2;
        }
        HEIGHT_SCORE();
        nodes[i]->landingScore += 256 - nodes[i]->envPointCount;
        nodes[i]->landingScore += (8 - nodes[i]->neighborCount) * 10;
        if (nodes[i]->groundObject) nodes[i]->landingScore -= 500;
        float delta[3];
        SUB(nodes[i]->origin, pos, delta);
        nodes[i]->landingScore += Root(DOT(delta, delta)) * 0.04;
        nodes[i]->landingScore += delta[2] * 0.05;
        if (nodes[i]->landingScore > highest) {
            highest = nodes[i]->landingScore;
            best = nodes[i];
        }
    }
    float destination[3];
    COPY(best->origin, destination);
    goal->moveTo = 1;
    COPY(destination, goal->point);
    goal->SetStorageDword(1, target->number);
    for (i = 0; i < itemCount; ++i) {
        if (best == ((CEntity*)items[i]->key)->currentWaypoint) {
            goal->moveTo = 6;
            goal->item = (CEntity*)items[i]->key;
            break;
        }
    }
}

void AICallback_Gregor_FightingDuel_GetTargetsFild(Goal* goal) {
    goal->ValidateEnemy();
    CEntity* bot = goal->world->owner;
    CEntity* enemy = (CEntity*)goal->enemy;
    if (!enemy) return;
    if (!bot->currentWaypoint) {
        float where[3];
        where[2] = bot->origin[2] + 30;
        where[0] = bot->origin[0];
        where[1] = bot->origin[1];
        bot->currentWaypoint = g_sBotWaypointGraph.FindNearestWaypointInGrid(where);
    }

    CWaypointNode* start = bot->currentWaypoint;
    if (!start) return;
    CWaypointNode* nodes[256];
    // The DLL relies on the nearby-item list having at most 24 eligible entries.
    State* items[24];
    State* nearby = (State*)goal->GetCircumstance("C_Nearst_Items", 0);
    int itemCount = 0;
    if (nearby) {
        for (int j = 0; j < nearby->lastValue; ++j) {
            CEntity* ent = (CEntity*)nearby->ReadDword(j);
            State* item = (State*)goal->GetCircumstance("C_ItemState", ent);
            if (item && item->ReadFloat(1) <= g_flServer_game_time && item->key &&
                ((CEntity*)item->key)->currentWaypoint)
                items[itemCount++] = item;
        }
    }
    int n = start->CollectWaypointsBfs(nodes, 256, 10);
    int i;
    for (i = 0; i < n; ++i)
        nodes[i]->landingScore = 0;
    for (i = 0; i < itemCount; ++i) {
        State* item = items[i];
        CEntity* ent = (CEntity*)item->key;
        int type = ent->spawnParam;
        float score = ScoreBotItemGoalVariantD(type, bot, goal, ent);
        if (score > 0) ((CEntity*)item->key)->currentWaypoint->landingScore += score;
    }
    float highest = -1000000;
    CWaypointNode* best = 0;
    float forward[3];
    AnglesToForwardRightUpVectors(enemy->playerState->viewAngles, forward, 0, 0);
    State* state = EnemyState(goal, enemy);
    goal->GetCircumstance("C_EnemyPredict", enemy);
    // 1009011d: the shipped null path reads key through a null base.
    // Keep the original conjunction, including that fault path.
    if (!state && state->key) return;
    float pos[3];
    float delta[3];
    COPY(state->points[0], pos);
    pos[2] += 30;
    for (i = 0; i < n; ++i) {
        if (nodes[i] == bot->currentWaypoint) nodes[i]->landingScore -= 180;
        SUB(pos, nodes[i]->origin, delta);
        float dz = delta[2];
        if (dz < 0) {
            float diff = dz;
            if (diff > 512) diff = 512;
            nodes[i]->landingScore += diff * 0.2;
            if (nodes[i]->coverOrDuel) nodes[i]->landingScore += 80;
        }
        WATER_SCORE(0.5);

        SUB(nodes[i]->origin, pos, delta);
        double distance = Root(DOT(delta, delta));
        float value = ScoreWeaponRangeEffectiveness(GetEntityActiveWeaponIndex(bot), distance);
        nodes[i]->landingScore += value * 200;
        float aim[3], offset[3], step[3];
        SUB(enemy->origin, bot->origin, aim);
        float range = FastNormalize(aim);
        SUB(enemy->origin, nodes[i]->origin, offset);
        if (range < 400) {
            FastNormalize(offset);
            nodes[i]->landingScore += (1 - DOT(forward, offset)) * 100;
        }
        SUB(nodes[i]->origin, bot->origin, step);
        float travel = FastNormalize(step);
        float dot = DOT(aim, step);
        float side = 1 - dot * dot;
        nodes[i]->landingScore += side * 100;
        if (travel < 1000) {
            if (travel > 300)
                nodes[i]->landingScore += (1000 - travel) * side * 0.2;
            else
                nodes[i]->landingScore += side * travel * 0.5;
        }
        if (nodes[i]->landingScore > highest) {
            highest = nodes[i]->landingScore;
            best = nodes[i];
        }
    }

    COPY(best->origin, delta);
    goal->waypoint = best;
    goal->moveTo = 2;
    COPY(delta, goal->point);
    goal->SetStorageDword(1, start->number);
    for (i = 0; i < itemCount; ++i) {
        if (best == ((CEntity*)items[i]->key)->currentWaypoint) {
            goal->moveTo = 6;
            goal->item = (CEntity*)items[i]->key;
            break;
        }
    }
}

void BotSelectCombatWeapons_10082c40(Goal* goal, int* outDuelWeapon, int* outDuelScore, int* outPursuitWeapon,
                                     int* outPursuitScore, int* outEvasionWeapon, int* outEvasionScore) {
    goal->ValidateEnemy();
    CEntity* enemy = (CEntity*)goal->enemy;
    if (!enemy) return;
    int duelBias = 0, pursuitBias = 0, evasionBias = 0;
    CEntity* bot = goal->world->owner;
    int active = GetEntityActiveWeaponIndex(bot);
    int weapons = bot->playerState->stats[7];
    bool loaded = HasEntityActiveWeaponAmmo(bot);
    State* state = EnemyState(goal, enemy);
    State* prediction = (State*)goal->GetCircumstance("C_EnemyPredict", enemy);
    // The DLL leaves position unset when neither state nor prediction supplies a point.
    float position[3];
    bool visible = false;
    if (state && state->key) {
        if (state->lastValue != 0) {
            visible = true;
            COPY(enemy->origin, position);
        } else {
            COPY(state->points[0], position);
            visible = false;
        }
    }
    if (!visible && prediction && prediction->extended) {
        CIdealExtendedData* ext = prediction->extended;
        ext->values[0] = g_flServer_game_time;
        ext->Dispatch(0);
        COPY(ext->vectors[0], position);
    }
    float* delta = position;
    SUB(bot->origin, position, position);
    float distance = FastNormalize(delta);
    if (distance < 200) {
        pursuitBias = 100;
        if (bot->health > 50)
            pursuitBias = 800;
        else {
            duelBias = 40;
            if (bot->health < 30) evasionBias = 25;
        }
    } else if (distance > 512 && distance < 1024) {
        duelBias = 40;
        if (bot->health < 60) evasionBias = (int)((60 - bot->health) * 3 + 35);
    } else {
        duelBias = 40;
        if (bot->health < 60)
            evasionBias = 130;
        else
            duelBias = 60;
    }
    int duel, pursuit, evasion;
    int skill;
    float currentScore, weaponRating, sonicAmmo, rocketHeight;
    short ammo;
    float bestDuel, bestPursuit, bestEvasion, rating, pursuitScore, evasionScore, value, adjustment, bonus;
    duel = 0;
    evasion = 0;
    pursuit = 0;
    // Pistol baseline for all three choices.
    if (g_cvar_w_max_lead_dist.numericValue < distance) {
        bestEvasion = -10000.0f;
    } else {
        bestEvasion =
            2048.0 / ((float)((g_cvar_w_pistol_vspread.numericValue * g_cvar_w_pistol_hspread.numericValue) *
                              (distance * 4.0f) * 0.0001220703125) +
                      1.0f);
        if (bestEvasion > 1.0f) {
            bestEvasion = 1.0f;
        }
        float limit = g_cvar_w_max_lead_dist.numericValue;
        value = 1.0f - distance / limit;
        bestEvasion = value * value * bestEvasion * -2000.0f;
    }
    bestEvasion -= 300.0f;
    bestPursuit = bestEvasion;
    bestDuel = bestEvasion;
    if (delta[2] > 0.0f) {
        duelBias += 10;
    }
    if (delta[2] > 0.5) {
        duelBias += 10;
    }
    if (delta[2] > 0.7) {
        duelBias += 10;
    }

    // Rifle
    if (((weapons & 0x10) != 0) && (ammo = bot->playerState->ammo[5], 0 < ammo)) {
        pursuitScore = 35.0;
        evasionScore = 75.0;
        rating = 120.0;
        if (2 < ammo) {
            rating = 145.0;
            pursuitScore = 40.0;
            evasionScore = 85.0;
        }
        if (distance > 512) {
            value = distance;
            if (distance > 2000.0f) {
                value = 2000.0f;
            }
            float bonus = (value - 512.0f) * 0.2 + 90.0;
            rating += bonus;
            pursuitScore += 12.0f;
            evasionScore += 10.0f;
        } else {
            skill = goal->world->GetIndexedClampedDigitFromAIString(4);
            value = (550.0f - distance) * (10.0f - (float)skill) * 0.1;
            rating -= value;
            pursuitScore -= value;
            evasionScore -= value;
        }
        if (visible) {
            if (active == 4) {
                rating += 700.0f;
                pursuitScore += 400.0f;
                evasionScore += 500.0f;
            } else if ((loaded) && (active != 0)) {
                rating -= 50.0f;
                pursuitScore -= 50.0f;
                evasionScore -= 50.0f;
            }
        }
        if ((float)duelBias + rating > bestDuel) {
            duel = 4;
            bestDuel = (float)duelBias + rating;
        }
        if ((float)pursuitBias + pursuitScore > bestPursuit) {
            pursuit = 4;
            bestPursuit = (float)pursuitBias + pursuitScore;
        }
        currentScore = (float)evasionBias + evasionScore;
        if (currentScore > bestEvasion) {
            bestEvasion = currentScore;
            evasion = 4;
        }
    }

    // Shotgun
    if (((weapons & 4) != 0) && (ammo = bot->playerState->ammo[0], 0 < ammo)) {
        if (g_cvar_w_max_lead_dist.numericValue < distance) {
            weaponRating = -10000.0;
        } else {
            value = 2048.0 /
                    ((float)((g_cvar_w_shotgun_vspread.numericValue * g_cvar_w_shotgun_hspread.numericValue) *
                             (distance * 4.0f) * 0.0001220703125) +
                     1.0f);
            if (value > 1.0f) {
                value = 1.0f;
            }
            float limit = g_cvar_w_max_lead_dist.numericValue;
            adjustment = 1.0f - distance / limit;
            weaponRating = 30.0f - (1.0f - adjustment * adjustment * value) * 170.0f;
        }
        value = weaponRating + 8.0f;
        adjustment = weaponRating + 20.0f;
        bonus = weaponRating + 40.0f;
        if (distance < 512.0f) {
            bonus += 10.0f;
            adjustment += 5.0f;
        }
        if (10 < ammo) {
            bonus += 10.0f;
        }
        if (distance < 256.0f) {
            bonus += 30.0f;
            value += 50.0f;
            adjustment += 15.0f;
        }
        if (distance < 160.0f) {
            bonus += 30.0f;
        }
        if (visible) {
            if (active == 2 && weaponRating > 0) {
                adjustment += 100.0f;
                bonus += 100.0f;
                value += 100.0f;
            } else {
                if ((loaded) && (active != 0)) {
                    adjustment -= 100.0f;
                    bonus -= 100.0f;
                    value -= 100.0f;
                }
            }
        }
        if (bonus + (float)pursuitBias > bestPursuit) {
            pursuit = 2;
            bestPursuit = bonus + (float)pursuitBias;
        }
        if (adjustment + (float)duelBias > bestDuel) {
            duel = 2;
            bestDuel = adjustment + (float)duelBias;
        }
        currentScore = value + (float)evasionBias;
        if (currentScore > bestEvasion) {
            bestEvasion = currentScore;
            evasion = 2;
        }
    }

    // Supersonic
    if ((weapons & 0x100) != 0) {
        sonicAmmo = (float)(int)bot->playerState->ammo[2];
        if (g_cvar_w_sonic_shot_size.numericValue < sonicAmmo) {
            adjustment = 20.0f;
            if (sonicAmmo > g_cvar_w_sonic_shot_size.numericValue * 3.0f) {
                adjustment = 30.0f;
            }
            if (distance < 512.0f) {
                adjustment -= 30.0f;
            }
            if (distance > 512.0f) {
                adjustment += 40.0f;
            }
            if (distance > 1024.0f) {
                adjustment += 50.0f;
            }
            if (distance > 2048.0f) {
                adjustment += 20.0f;
            }
            if (adjustment + (float)duelBias > bestDuel) {
                duel = 8;
                bestDuel = adjustment + (float)duelBias;
            }
            adjustment = 25.0f;
            if (g_cvar_w_sonic_shot_size.numericValue + g_cvar_w_sonic_shot_size.numericValue < sonicAmmo) {
                adjustment = 35.0f;
            }
            if (sonicAmmo > g_cvar_w_sonic_shot_size.numericValue * 3.0f) {
                adjustment += 15.0f;
            }
            if (distance < 256.0f) {
                adjustment -= 20.0f;
            }
            if (distance > 256.0f) {
                adjustment += 40.0f;
            }
            if (distance > 512.0f) {
                adjustment += 50.0f;
            }
            if (distance > 1024.0f) {
                adjustment += 30.0f;
            }
            currentScore = adjustment + (float)evasionBias;
            if (currentScore > bestEvasion) {
                bestEvasion = currentScore;
                evasion = 8;
            }
        }
    }

    // Rocket launcher
    if ((weapons & 0x20) != 0) {
        ammo = bot->playerState->ammo[1];
        if (0 < ammo) {
            rocketHeight = 0.0;
            if (delta[2] > 0)
                rocketHeight = delta[2] * 50;
            else if (delta[2] < -0.4)
                rocketHeight = -150;
            value = rocketHeight + 15.0f;
            pursuitScore = rocketHeight * 0.7 + 10.0;
            evasionScore = rocketHeight + 35.0f;
            if (5 < ammo) {
                value += 15.0f;
                pursuitScore += 10.0f;
                evasionScore += 10.0f;
            }
            if (distance < 150) {
                value -= 30;
                pursuitScore -= 30;
                evasionScore += 15;
            } else {
                float gravity = g_cvar_sv_gravity.numericValue;
                adjustment = distance * 0.0025f;
                adjustment = (adjustment * 400.0f - (gravity * adjustment * adjustment) * 0.5);
                adjustment -= distance * delta[2];
                if (distance < 512.0f) {
                    value = adjustment + value + 15.0f;
                    if (adjustment > 0)
                        pursuitScore += 20;
                    else
                        pursuitScore = adjustment + pursuitScore + 20;
                    evasionScore = adjustment + evasionScore + 70.0f;
                } else if (distance < 1024) {
                    if (adjustment > 0) {
                        value += 10;
                        evasionScore += 40;
                    }
                } else {
                    value -= 100;
                    pursuitScore -= 100;
                    evasionScore -= 100;
                }
            }
            if (visible) {
                if (active == 5) {
                    value += 300.0f;
                    pursuitScore += 300.0f;
                    evasionScore += 300.0f;
                } else if ((loaded) && (active != 0)) {
                    value -= 80.0f;
                    pursuitScore -= 80.0f;
                    evasionScore -= 80.0f;
                }
            }
            if (value + (float)duelBias > bestDuel) {
                duel = 5;
                bestDuel = value + (float)duelBias;
            }
            if ((float)pursuitBias + pursuitScore > bestPursuit) {
                pursuit = 5;
                bestPursuit = (float)pursuitBias + pursuitScore;
            }
            currentScore = (float)evasionBias + evasionScore;
            if (currentScore > bestEvasion) {
                bestEvasion = currentScore;
                evasion = 5;
            }
        }
    }

    // Grenade launcher
    if ((weapons & 8) != 0) {
        ammo = bot->playerState->ammo[4];
        if (0 < ammo) {
            pursuitScore = 0;
            float heightScore = 0.0f;
            if ((delta[2] < 0.0f) && (heightScore = -10.0f, distance > 200.0f)) {
                heightScore = -30.0f;
            }
            if (delta[2] > 0.0f) {
                heightScore += 10.0f;
            }
            if (delta[2] > 0.5) {
                heightScore += 25.0f;
            }
            if (delta[2] > 0.7) {
                heightScore += 20.0f;
            }
            weaponRating = heightScore + 15;
            pursuitScore += heightScore;
            value = heightScore + 45;
            if (5 < ammo) {
                weaponRating += 10.0f;
                value += 10.0f;
            }
            if (distance < 256) {
                weaponRating += 10;
                value += 55;
            } else if (distance < 512) {
                value += 15;
                weaponRating -= 10;
            } else if (distance < 1024)
                weaponRating -= 40;
            else {
                weaponRating -= 200;
                value -= 150;
            }
            if (visible) {
                if (active == 3) {
                    weaponRating += 100.0f;
                    pursuitScore += 100.0f;
                    value += 100.0f;
                } else if ((loaded) && (active != 0)) {
                    weaponRating -= 100.0f;
                    pursuitScore -= 100.0f;
                    value -= 100.0f;
                }
            }
            if (weaponRating + (float)duelBias > bestDuel) {
                duel = 3;
                bestDuel = weaponRating + (float)duelBias;
            }
            if ((float)pursuitBias + pursuitScore > bestPursuit) {
                pursuit = 3;
                bestPursuit = (float)pursuitBias + pursuitScore;
            }
            currentScore = value + (float)evasionBias;
            if (currentScore > bestEvasion) {
                bestEvasion = currentScore;
                evasion = 3;
            }
        }
    }

    // Machine gun
    if (((weapons & 2) != 0) && (ammo = bot->playerState->ammo[3], 0 < ammo)) {
        value = 15.0f;
        pursuitScore = 40.0;
        evasionScore = 35.0;

        if (15 < ammo) {
            value = 20.0f;
            pursuitScore = 50.0;
        }
        if (50 < ammo) {
            value += 15.0f;
            pursuitScore += 20.0f;
        }
        if (distance < 256) {
            value += 20;
            pursuitScore += 20;
        } else if (distance < 512) {
            value += 10;
            pursuitScore += 10;
        }
        if (visible) {
            if (active == 1) {
                value += 170.0f;
                pursuitScore += 270.0f;
                evasionScore = 205.0;
            } else if ((loaded) && (active != 0)) {
                value -= 80.0f;
                pursuitScore -= 80.0f;
                evasionScore = -45.0;
            }
        }
        if (value + (float)duelBias > bestDuel) {
            duel = 1;
            bestDuel = value + (float)duelBias;
        }
        if ((float)pursuitBias + pursuitScore > bestPursuit) {
            pursuit = 1;
            bestPursuit = (float)pursuitBias + pursuitScore;
        }
        currentScore = (float)evasionBias + evasionScore;
        if (currentScore > bestEvasion) {
            bestEvasion = currentScore;
            evasion = 1;
        }
    }

    // Hyperblaster
    if ((weapons & 0x40) != 0) {
        ammo = bot->playerState->ammo[2];
        if (0 < ammo) {
            value = 15.0f;
            pursuitScore = 10.0;
            evasionScore = 15.0;

            if (5 < ammo) {
                value = 40.0f;
                pursuitScore = 30.0;
                evasionScore = 50.0;
            }
            if (50 < ammo) {
                value += 10.0f;
                pursuitScore += 5.0f;
                evasionScore += 25.0f;
            }
            if (100 < ammo) {
                value += 10.0f;
                pursuitScore += 5.0f;
            }
            if (distance < 256) {
                value += 20;
                pursuitScore += 10;
                evasionScore += 15;
            } else if (distance < 512) {
                value -= 10;
                pursuitScore += 10;
                evasionScore += 25;
            }
            if (visible) {
                if (active == 6) {
                    value += 200.0f;
                    pursuitScore += 200.0f;
                    evasionScore += 200.0f;
                } else if ((loaded) && (active != 0)) {
                    value -= 70.0f;
                    pursuitScore -= 70.0f;
                    evasionScore -= 70.0f;
                }
            }
            if (value + (float)duelBias > bestDuel) {
                duel = 6;
                bestDuel = value + (float)duelBias;
            }
            if ((float)pursuitBias + pursuitScore > bestPursuit) {
                pursuit = 6;
                bestPursuit = (float)pursuitBias + pursuitScore;
            }
            currentScore = (float)evasionBias + evasionScore;
            if (currentScore > bestEvasion) {
                bestEvasion = currentScore;
                evasion = 6;
            }
        }
    }

    // Elektra
    if (((weapons & 0x80) == 0) || (ammo = bot->playerState->ammo[6], ammo <= 0)) goto writeChoices;
    value = 75.0f;
    pursuitScore = 50.0;
    evasionScore = 45.0;

    if (15 < ammo) {
        value = 110.0f;
        pursuitScore = 70.0;
    }
    if (50 < ammo) {
        value += 95.0f;
        pursuitScore += 60.0f;
    }
    if (distance < 256) {
        value += 20;
        pursuitScore += 20;
    } else if (distance < 512) {
        value += 200;
        pursuitScore += 10;
    }
    if (visible) {
        if (active == 7) {
            value += 500.0f;
            pursuitScore += 500.0f;
            evasionScore = 545.0;
        } else if ((loaded) && (active != 0)) {
            value -= 50.0f;
            pursuitScore -= 50.0f;
            evasionScore = -5.0;
        }
    }
    if ((float)duelBias + value > bestDuel) {
        duel = 7;
    }
    if ((float)pursuitBias + pursuitScore > bestPursuit) {
        pursuit = 7;
    }
    if ((float)evasionBias + evasionScore > bestEvasion) {
        evasion = 7;
    }
writeChoices:
    // The score outputs receive the mode biases used in the comparisons.
    if (outDuelWeapon) {
        *outDuelWeapon = duel;
    }
    if (outDuelScore) {
        *outDuelScore = duelBias;
    }
    if (outPursuitWeapon) {
        *outPursuitWeapon = pursuit;
    }
    if (outPursuitScore) {
        *outPursuitScore = pursuitBias;
    }
    if (outEvasionWeapon) {
        *outEvasionWeapon = evasion;
    }
    if (outEvasionScore) {
        *outEvasionScore = evasionBias;
    }
    return;
}

void BotSelectCombatWeapons_100886f0(Goal* goal, int* outDuelWeapon, int* outDuelScore, int* outPursuitWeapon,
                                     int* outPursuitScore, int* outEvasionWeapon, int* outEvasionScore) {
    goal->ValidateEnemy();
    CEntity* enemy = (CEntity*)goal->enemy;
    if (!enemy) return;
    int duelBias = 0, pursuitBias = 0, evasionBias = 0;
    CEntity* bot = goal->world->owner;
    int active = GetEntityActiveWeaponIndex(bot);
    int weapons = bot->playerState->stats[7];
    bool loaded = HasEntityActiveWeaponAmmo(bot);
    State* state = EnemyState(goal, enemy);
    State* prediction = (State*)goal->GetCircumstance("C_EnemyPredict", enemy);
    // The DLL leaves position unset when neither state nor prediction supplies a point.
    float position[3];
    bool visible = false;
    if (state && state->key) {
        if (state->lastValue != 0) {
            visible = true;
            COPY(enemy->origin, position);
        } else {
            COPY(state->points[0], position);
            visible = false;
        }
    }
    if (!visible && prediction && prediction->extended) {
        CIdealExtendedData* ext = prediction->extended;
        ext->values[0] = g_flServer_game_time;
        ext->Dispatch(0);
        COPY(ext->vectors[0], position);
    }
    float* delta = position;
    SUB(bot->origin, position, position);
    float distance = FastNormalize(delta);
    if (distance < 400) {
        pursuitBias = 100;
        if (bot->health > 50)
            pursuitBias = 600;
        else
            evasionBias = 25;
    } else if (distance < 1024) {
        duelBias = 10;
        if (bot->health < 20) evasionBias = 35;
    } else {
        if (bot->health < 20)
            evasionBias = 45;
        else
            duelBias = 20;
    }
    int duel, pursuit, evasion;
    float currentScore, rocketHeight, grenadeHeight;
    short ammo;
    float bestDuel, bestPursuit, bestEvasion, rating, pursuitScore, evasionScore, value, adjustment, bonus;
    duel = pursuit = evasion = 0;
    // Pistol baseline for all three choices.
    if (g_cvar_w_max_lead_dist.numericValue < distance) {
        bestEvasion = -10000.0f;
    } else {
        bestEvasion =
            2048.0 / ((float)((g_cvar_w_pistol_vspread.numericValue * g_cvar_w_pistol_hspread.numericValue) *
                              (distance * 4.0f) * 0.0001220703125) +
                      1.0f);
        if (bestEvasion > 1.0f) {
            bestEvasion = 1.0f;
        }
        float limit = g_cvar_w_max_lead_dist.numericValue;
        value = 1.0f - distance / limit;
        bestEvasion = value * value * bestEvasion * -2000.0f;
    }
    bestEvasion -= 300.0f;
    bestPursuit = bestEvasion;
    bestDuel = bestEvasion;
    if (delta[2] > 0.0f) {
        duelBias += 10;
    }
    if (delta[2] > 0.5) {
        duelBias += 0x28;
    }
    if (delta[2] > 0.7) {
        duelBias += 0x6e;
    }

    // Rifle
    if (((weapons & 0x10) != 0) && (ammo = bot->playerState->ammo[5], 0 < ammo)) {
        value = 20.0f;
        pursuitScore = 15.0;
        evasionScore = 10.0;

        if (5 < ammo) {
            value = 30.0f;
            pursuitScore = 20.0;
            evasionScore = 20.0;
        }
        if (distance > 512.0f) {
            value += 10.0f;
            pursuitScore += 5.0f;
            evasionScore += 10.0f;
        }
        if (distance > 1024.0f) {
            value += 20.0f;
        }
        if (distance > 2048.0f) {
            value += 40.0f;
        }
        if (visible) {
            if (active == 4) {
                value += 100.0f;
                pursuitScore += 100.0f;
                evasionScore += 100.0f;
            } else if ((loaded) && (active != 0)) {
                value -= 100.0f;
                pursuitScore -= 100.0f;
                evasionScore -= 100.0f;
            }
        }
        currentScore = value + (float)duelBias;
        if (currentScore > bestDuel) {
            bestDuel = currentScore;
            duel = 4;
        }
        currentScore = (float)pursuitBias + pursuitScore;
        if (currentScore > bestPursuit) {
            bestPursuit = currentScore;
            pursuit = 4;
        }
        currentScore = (float)evasionBias + evasionScore;
        if (currentScore > bestEvasion) {
            bestEvasion = currentScore;
            evasion = 4;
        }
    }

    // Shotgun
    if ((weapons & 4) != 0) {
        ammo = bot->playerState->ammo[0];
        if (0 < ammo) {
            if (g_cvar_w_max_lead_dist.numericValue < distance) {
                rating = -10000.0;
            } else {
                value =
                    2048.0 /
                    ((float)((g_cvar_w_shotgun_vspread.numericValue * g_cvar_w_shotgun_hspread.numericValue) *
                             (distance * 4.0f) * 0.0001220703125) +
                     1.0f);
                if (value > 1.0f) {
                    value = 1.0f;
                }
                float limit = g_cvar_w_max_lead_dist.numericValue;
                adjustment = 1.0f - distance / limit;
                rating = 80.0f - (1.0f - adjustment * adjustment * value) * 300.0f;
            }
            value = rating + 2.0f;
            adjustment = rating + 5.0f;
            bonus = rating + 10.0f;
            if (distance < 512.0f) {
                bonus += 10.0f;
            }
            if (10 < ammo) {
                bonus += 10.0f;
            }
            if (distance < 256.0f) {
                bonus += 30.0f;
                value += 20.0f;
                adjustment += 15.0f;
            }
            if (visible) {
                if (active == 2 && rating > 0) {
                    adjustment += 120.0f;
                    bonus += 120.0f;
                    value += 120.0f;
                } else {
                    if ((loaded) && (active != 0)) {
                        adjustment -= 100.0f;
                        bonus -= 100.0f;
                        value -= 100.0f;
                    }
                }
            }
            if (distance < 160.0f) {
                bonus += 30.0f;
            }
            currentScore = bonus + (float)pursuitBias;
            if (currentScore > bestPursuit) {
                bestPursuit = currentScore;
                pursuit = 2;
            }
            currentScore = adjustment + (float)duelBias;
            if (currentScore > bestDuel) {
                bestDuel = currentScore;
                duel = 2;
            }
            currentScore = value + (float)evasionBias;
            if (currentScore > bestEvasion) {
                bestEvasion = currentScore;
                evasion = 2;
            }
        }
    }

    // Supersonic
    if ((weapons & 0x100) != 0) {
        rating = (float)(int)bot->playerState->ammo[2];
        if (g_cvar_w_sonic_shot_size.numericValue < rating) {
            adjustment = 20.0f;
            if (rating > g_cvar_w_sonic_shot_size.numericValue * 3.0f) {
                adjustment = 30.0f;
            }
            if (distance < 512.0f) {
                adjustment -= 30.0f;
            }
            if (distance > 512.0f) {
                adjustment += 40.0f;
            }
            if (distance > 1024.0f) {
                adjustment += 50.0f;
            }
            if (distance > 2048.0f) {
                adjustment += 20.0f;
            }
            currentScore = adjustment + (float)duelBias;
            if (currentScore > bestDuel) {
                bestDuel = currentScore;
                duel = 8;
            }
            adjustment = 25.0f;
            if (g_cvar_w_sonic_shot_size.numericValue + g_cvar_w_sonic_shot_size.numericValue < rating) {
                adjustment = 35.0f;
            }
            if (rating > g_cvar_w_sonic_shot_size.numericValue * 3.0f) {
                adjustment += 15.0f;
            }
            if (distance < 256.0f) {
                adjustment -= 20.0f;
            }
            if (distance > 256.0f) {
                adjustment += 40.0f;
            }
            if (distance > 512.0f) {
                adjustment += 50.0f;
            }
            if (distance > 1024.0f) {
                adjustment += 30.0f;
            }
            if (visible) {
                if (active == 8) {
                    adjustment += 100.0f;
                } else if ((loaded) && (active != 0)) {
                    adjustment -= 100.0f;
                }
            }
            currentScore = adjustment + (float)evasionBias;
            if (currentScore > bestEvasion) {
                bestEvasion = currentScore;
                evasion = 8;
            }
        }
    }

    // Rocket launcher
    if ((weapons & 0x20) != 0) {
        ammo = bot->playerState->ammo[1];
        if (0 < ammo) {
            rocketHeight = 0.0;
            if (delta[2] > 0)
                rocketHeight = delta[2] * 50;
            else if (delta[2] < -0.4)
                rocketHeight = -150;
            value = rocketHeight + 15.0f;
            pursuitScore = rocketHeight + 20.0f;
            evasionScore = rocketHeight + 25.0f;
            if (5 < ammo) {
                value += 15.0f;
                evasionScore += 10.0f;
                pursuitScore = 10.0;
            }
            if (distance < 150) {
                value -= 30;
                pursuitScore -= 30;
                evasionScore += 5;
            } else {
                float gravity = g_cvar_sv_gravity.numericValue;
                adjustment = distance * 0.0025f;
                adjustment = (adjustment * 400.0f - (gravity * adjustment * adjustment) * 0.5);
                adjustment -= distance * delta[2];
                if (distance < 512.0f) {
                    value = adjustment + value + 15.0f;
                    if (adjustment > 0)
                        pursuitScore += 20;
                    else
                        pursuitScore = adjustment + pursuitScore + 20;
                    evasionScore = adjustment + evasionScore + 50.0f;
                } else if (distance < 1024) {
                    if (adjustment > 0) {
                        value += 10;
                        evasionScore += 20;
                    }
                } else {
                    value -= 100;
                    pursuitScore -= 100;
                    evasionScore -= 100;
                }
            }
            if (visible) {
                if (active == 5) {
                    value += 300.0f;
                    pursuitScore += 300.0f;
                    evasionScore += 300.0f;
                } else if ((loaded) && (active != 0)) {
                    value -= 50.0f;
                    pursuitScore -= 50.0f;
                    evasionScore -= 50.0f;
                }
            }
            currentScore = value + (float)duelBias;
            if (currentScore > bestDuel) {
                bestDuel = currentScore;
                duel = 5;
            }
            currentScore = (float)pursuitBias + pursuitScore;
            if (currentScore > bestPursuit) {
                bestPursuit = currentScore;
                pursuit = 5;
            }
            currentScore = (float)evasionBias + evasionScore;
            if (currentScore > bestEvasion) {
                bestEvasion = currentScore;
                evasion = 5;
            }
        }
    }

    // Grenade launcher
    if ((weapons & 8) != 0) {
        ammo = bot->playerState->ammo[4];
        if (0 < ammo) {
            grenadeHeight = 0.0;
            if ((delta[2] < 0.0f) && (grenadeHeight = -10.0, distance > 200.0f)) {
                grenadeHeight = -60.0;
            }
            if (delta[2] > 0.0f) {
                grenadeHeight += 30.0f;
            }
            if (delta[2] > 0.5) {
                grenadeHeight += 45.0f;
            }
            if (delta[2] > 0.7) {
                grenadeHeight += 40.0f;
            }
            value = grenadeHeight + 15.0f;
            evasionScore = grenadeHeight + 45.0f;
            pursuitScore = grenadeHeight;

            if (5 < ammo) {
                value += 10.0f;
                evasionScore += 20.0f;
            }
            if (distance < 256) {
                value += 10;
                evasionScore += 75;
            } else if (distance < 512)
                evasionScore += 15;
            else if (distance < 1024)
                value -= 10;
            else {
                value -= 20;
                evasionScore -= 15;
            }
            if (visible) {
                if (active == 3) {
                    value += 150.0f;
                    pursuitScore = *(volatile float*)&pursuitScore + 150;
                    evasionScore += 150.0f;
                } else if ((loaded) && (active != 0)) {
                    value -= 200.0f;
                    pursuitScore = *(volatile float*)&pursuitScore - 200;
                    evasionScore -= 200.0f;
                }
            }
            currentScore = value + (float)duelBias;
            if (currentScore > bestDuel) {
                bestDuel = currentScore;
                duel = 3;
            }
            currentScore = (float)pursuitBias + pursuitScore;
            if (currentScore > bestPursuit) {
                bestPursuit = currentScore;
                pursuit = 3;
            }
            currentScore = (float)evasionBias + evasionScore;
            if (currentScore > bestEvasion) {
                bestEvasion = currentScore;
                evasion = 3;
            }
        }
    }

    // Machine gun
    if (((weapons & 2) != 0) && (ammo = bot->playerState->ammo[3], 0 < ammo)) {
        value = 15.0f;
        pursuitScore = 40.0;
        evasionScore = 5.0;

        if (15 < ammo) {
            value = 20.0f;
            pursuitScore = 50.0;
        }
        if (50 < ammo) {
            value += 15.0f;
            pursuitScore += 20.0f;
        }
        if (distance < 256) {
            value += 20;
            pursuitScore += 20;
        } else if (distance < 512) {
            value += 10;
            pursuitScore += 10;
        }
        if (visible) {
            if (active == 1) {
                value += 200.0f;
                pursuitScore += 300.0f;
                evasionScore = 205.0;
            } else if ((loaded) && (active != 0)) {
                value -= 50.0f;
                pursuitScore -= 50.0f;
                evasionScore = -45.0;
            }
        }
        currentScore = value + (float)duelBias;
        if (currentScore > bestDuel) {
            bestDuel = currentScore;
            duel = 1;
        }
        currentScore = (float)pursuitBias + pursuitScore;
        if (currentScore > bestPursuit) {
            bestPursuit = currentScore;
            pursuit = 1;
        }
        currentScore = (float)evasionBias + evasionScore;
        if (currentScore > bestEvasion) {
            bestEvasion = currentScore;
            evasion = 1;
        }
    }

    // Hyperblaster
    if ((weapons & 0x40) != 0) {
        ammo = bot->playerState->ammo[2];
        if (0 < ammo) {
            value = 15.0f;
            pursuitScore = 10.0;
            evasionScore = 5.0;

            if (5 < ammo) {
                value = 30.0f;
                pursuitScore = 20.0;
                evasionScore = 10.0;
            }
            if (50 < ammo) {
                value += 10.0f;
                pursuitScore += 5.0f;
                evasionScore += 25.0f;
            }
            if (100 < ammo) {
                value += 10.0f;
                pursuitScore += 5.0f;
            }
            if (distance < 256) {
                value += 20;
                pursuitScore += 10;
                evasionScore += 15;
            } else if (distance < 512) {
                value -= 10;
                pursuitScore += 10;
                evasionScore += 25;
            }
            if (visible) {
                if (active == 6) {
                    value += 400.0f;
                    pursuitScore += 400.0f;
                    evasionScore += 400.0f;
                } else if ((loaded) && (active != 0)) {
                    value -= 40.0f;
                    pursuitScore -= 40.0f;
                    evasionScore -= 40.0f;
                }
            }
            currentScore = value + (float)duelBias;
            if (currentScore > bestDuel) {
                bestDuel = currentScore;
                duel = 6;
            }
            currentScore = (float)pursuitBias + pursuitScore;
            if (currentScore > bestPursuit) {
                bestPursuit = currentScore;
                pursuit = 6;
            }
            currentScore = (float)evasionBias + evasionScore;
            if (currentScore > bestEvasion) {
                bestEvasion = currentScore;
                evasion = 6;
            }
        }
    }

    // Elektra
    if (((weapons & 0x80) == 0) || (ammo = bot->playerState->ammo[6], ammo <= 0)) goto writeChoices;
    value = 25.0f;
    pursuitScore = 60.0;
    evasionScore = 15.0;

    if (15 < ammo) {
        value = 40.0f;
        pursuitScore = 80.0;
    }
    if (50 < ammo) {
        value += 15.0f;
        pursuitScore += 30.0f;
    }
    if (distance < 256) {
        value += 20;
        pursuitScore += 20;
    } else if (distance < 512) {
        value += 10;
        pursuitScore += 10;
    }
    if (visible) {
        if (active == 7) {
            value += 300.0f;
            pursuitScore += 300.0f;
            evasionScore = 315.0;
        } else if ((loaded) && (active != 0)) {
            value -= 20.0f;
            pursuitScore -= 20.0f;
            evasionScore = -5.0;
        }
    }
    if ((float)duelBias + value > bestDuel) {
        duel = 7;
    }
    if ((float)pursuitBias + pursuitScore > bestPursuit) {
        pursuit = 7;
    }
    if ((float)evasionBias + evasionScore > bestEvasion) {
        evasion = 7;
    }
writeChoices:
    // The score outputs receive the mode biases used in the comparisons.
    if (outDuelWeapon) {
        *outDuelWeapon = duel;
    }
    if (outDuelScore) {
        *outDuelScore = duelBias;
    }
    if (outPursuitWeapon) {
        *outPursuitWeapon = pursuit;
    }
    if (outPursuitScore) {
        *outPursuitScore = pursuitBias;
    }
    if (outEvasionWeapon) {
        *outEvasionWeapon = evasion;
    }
    if (outEvasionScore) {
        *outEvasionScore = evasionBias;
    }
    return;
}

void BotSelectCombatWeapons_1008dd40(Goal* goal, int* outDuelWeapon, int* outDuelScore, int* outPursuitWeapon,
                                     int* outPursuitScore, int* outEvasionWeapon, int* outEvasionScore) {
    goal->ValidateEnemy();
    CEntity* enemy = (CEntity*)goal->enemy;
    if (!enemy) return;
    int duelBias = 0, pursuitBias = 0, evasionBias = 0;
    CEntity* bot = goal->world->owner;
    int active = GetEntityActiveWeaponIndex(bot);
    int weapons = bot->playerState->stats[7];

    State* state = EnemyState(goal, enemy);
    State* prediction = (State*)goal->GetCircumstance("C_EnemyPredict", enemy);
    // The DLL leaves position unset when neither state nor prediction supplies a point.
    float position[3];
    bool visible = false;
    if (state && state->key) {
        if (state->lastValue != 0) {
            visible = true;
            COPY(enemy->origin, position);
        } else {
            COPY(state->points[0], position);
            visible = false;
        }
    }
    if (!visible && prediction && prediction->extended) {
        CIdealExtendedData* ext = prediction->extended;
        ext->values[0] = g_flServer_game_time;
        ext->Dispatch(0);
        COPY(ext->vectors[0], position);
    }
    float* delta = position;
    SUB(bot->origin, position, position);
    float distance = FastNormalize(delta);
    if (distance < 200) {
        pursuitBias = 100;
        if (bot->health > 50)
            pursuitBias = 600;
        else
            evasionBias = 25;
    } else if (distance > 512 && distance < 1024) {
        duelBias = 10;
        if (bot->health < 20) evasionBias = 35;
    } else {
        if (bot->health < 20)
            evasionBias = 45;
        else
            duelBias = 20;
    }
    int duel, pursuit, evasion;
    float currentScore, sonicRating, rocketHeight, grenadeHeight;
    short ammo;
    float bestDuel, bestPursuit, bestEvasion, rating, pursuitScore, evasionScore, value, adjustment, bonus;
    duel = pursuit = evasion = 0;
    // Pistol baseline for all three choices.
    if (g_cvar_w_max_lead_dist.numericValue < distance) {
        bestEvasion = -10000.0f;
    } else {
        bestEvasion =
            2048.0 / ((float)((g_cvar_w_pistol_vspread.numericValue * g_cvar_w_pistol_hspread.numericValue) *
                              (distance * 4.0f) * 0.0001220703125) +
                      1.0f);
        if (bestEvasion > 1.0f) {
            bestEvasion = 1.0f;
        }
        float limit = g_cvar_w_max_lead_dist.numericValue;
        value = 1.0f - distance / limit;
        bestEvasion = value * value * bestEvasion * -2000.0f;
    }
    bestEvasion -= 300.0f;
    bestPursuit = bestEvasion;
    bestDuel = bestEvasion;
    if (delta[2] > 0.0f) {
        duelBias += 10;
    }
    if (delta[2] > 0.5) {
        duelBias += 10;
    }
    if (delta[2] > 0.7) {
        duelBias += 10;
    }

    // Rifle
    if (((weapons & 0x10) != 0) && (ammo = bot->playerState->ammo[5], 0 < ammo)) {
        value = 20.0f;
        pursuitScore = 15.0;
        evasionScore = 10.0;

        if (5 < ammo) {
            value = 30.0f;
            pursuitScore = 20.0;
            evasionScore = 20.0;
        }
        if (distance > 512.0f) {
            value += 10.0f;
            pursuitScore += 5.0f;
            evasionScore += 10.0f;
        }
        if (distance > 1024.0f) {
            value += 20.0f;
        }
        if (distance > 2048.0f) {
            value += 40.0f;
        }
        if (visible) {
            if (active == 4) {
                value += 100.0f;
                pursuitScore += 100.0f;
                evasionScore += 100.0f;
            } else if (active != 0) {
                value -= 100.0f;
                pursuitScore -= 100.0f;
                evasionScore -= 100.0f;
            }
        }
        currentScore = value + (float)duelBias;
        if (currentScore > bestDuel) {
            bestDuel = currentScore;
            duel = 4;
        }
        currentScore = (float)pursuitBias + pursuitScore;
        if (currentScore > bestPursuit) {
            bestPursuit = currentScore;
            pursuit = 4;
        }
        currentScore = (float)evasionBias + evasionScore;
        if (currentScore > bestEvasion) {
            bestEvasion = currentScore;
            evasion = 4;
        }
    }

    // Shotgun
    if ((weapons & 4) != 0) {
        ammo = bot->playerState->ammo[0];
        if (0 < ammo) {
            if (g_cvar_w_max_lead_dist.numericValue < distance) {
                rating = -10000.0;
            } else {
                value =
                    2048.0 /
                    ((float)((g_cvar_w_shotgun_vspread.numericValue * g_cvar_w_shotgun_hspread.numericValue) *
                             (distance * 4.0f) * 0.0001220703125) +
                     1.0f);
                if (value > 1.0f) {
                    value = 1.0f;
                }
                float limit = g_cvar_w_max_lead_dist.numericValue;
                adjustment = 1.0f - distance / limit;
                rating = 100.0f - (1.0f - adjustment * adjustment * value) * 400.0f;
            }
            value = rating + 2.0f;
            adjustment = rating + 5.0f;
            bonus = rating + 10.0f;
            if (distance < 512.0f) {
                bonus += 10.0f;
            }
            if (10 < ammo) {
                bonus += 10.0f;
            }
            if (distance < 256.0f) {
                bonus += 30.0f;
                value += 20.0f;
                adjustment += 15.0f;
            }
            if (distance < 160.0f) {
                bonus += 30.0f;
            }
            if (visible) {
                if (active == 2 && rating > 0) {
                    adjustment += 100.0f;
                    bonus += 100.0f;
                    value += 100.0f;
                } else if (active != 0) {
                    adjustment -= 100.0f;
                    bonus -= 100.0f;
                    value -= 100.0f;
                }
            }
            currentScore = bonus + (float)pursuitBias;
            if (currentScore > bestPursuit) {
                bestPursuit = currentScore;
                pursuit = 2;
            }
            currentScore = adjustment + (float)duelBias;
            if (currentScore > bestDuel) {
                bestDuel = currentScore;
                duel = 2;
            }
            currentScore = value + (float)evasionBias;
            if (currentScore > bestEvasion) {
                bestEvasion = currentScore;
                evasion = 2;
            }
        }
    }

    // Supersonic
    if ((weapons & 0x100) != 0) {
        value = (float)(int)bot->playerState->ammo[2];
        if (g_cvar_w_sonic_shot_size.numericValue < value) {
            sonicRating = 200.0;
            if (value > g_cvar_w_sonic_shot_size.numericValue * 3.0f) {
                sonicRating = 300.0;
            }
            if (distance < 512.0f) {
                sonicRating -= 130.0f;
            }
            if (distance > 512.0f) {
                sonicRating += 140.0f;
            }
            if (distance > 1024.0f) {
                sonicRating += 150.0f;
            }
            if (distance > 2048.0f) {
                sonicRating += 120.0f;
            }
            adjustment = 25.0f;
            if (g_cvar_w_sonic_shot_size.numericValue + g_cvar_w_sonic_shot_size.numericValue < value) {
                adjustment = 125.0f;
            }
            if (value > g_cvar_w_sonic_shot_size.numericValue * 3.0f) {
                adjustment += 150.0f;
            }
            if (distance < 256.0f) {
                adjustment -= 120.0f;
            }
            if (distance > 256.0f) {
                adjustment += 140.0f;
            }
            if (distance > 512.0f) {
                adjustment += 150.0f;
            }
            if (distance > 1024.0f) {
                adjustment += 130.0f;
            }
            if (visible) {
                if (active == 8) {
                    sonicRating += 100.0f;
                    adjustment += 100.0f;
                } else if (active != 0) {
                    sonicRating -= 100.0f;
                    adjustment -= 100.0f;
                }
            }
            currentScore = sonicRating + (float)duelBias;
            if (currentScore > bestDuel) {
                bestDuel = currentScore;
                duel = 8;
            }
            currentScore = adjustment + (float)evasionBias;
            if (currentScore > bestEvasion) {
                bestEvasion = currentScore;
                evasion = 8;
            }
        }
    }

    // Rocket launcher
    if ((weapons & 0x20) != 0) {
        ammo = bot->playerState->ammo[1];
        if (0 < ammo) {
            value = 25.0f;
            pursuitScore = 20.0;
            evasionScore = 25.0;

            if (!visible) {
                evasionScore = 50.0;
                value = 80.0f;
                pursuitScore = 90.0;
            }
            rocketHeight = 0.0;
            if (delta[2] > 0)
                rocketHeight = delta[2] * 50;
            else if (delta[2] < -0.4)
                rocketHeight = -150;
            value += rocketHeight;
            pursuitScore = rocketHeight + pursuitScore;
            evasionScore = rocketHeight + evasionScore;
            if (5 < ammo) {
                value += 35.0f;
                evasionScore += 10.0f;
                pursuitScore = 10.0;
            }
            if (distance < 150) {
                value -= 30;
                pursuitScore -= 30;
                evasionScore += 5;
            } else {
                float gravity = g_cvar_sv_gravity.numericValue;
                adjustment = distance * 0.0025f;
                adjustment = (adjustment * 400.0f - (gravity * adjustment * adjustment) * 0.5);
                adjustment -= distance * delta[2];
                if (distance < 512.0f) {
                    value = adjustment + value + 15.0f;
                    if (adjustment > 0)
                        pursuitScore += 20;
                    else
                        pursuitScore = adjustment + pursuitScore + 20;
                    evasionScore = adjustment + evasionScore + 50.0f;
                } else if (distance < 1024) {
                    if (adjustment > 0) {
                        value += 10;
                        evasionScore += 20;
                    }
                } else {
                    value -= 100;
                    pursuitScore -= 100;
                    evasionScore -= 100;
                }
            }
            if (visible) {
                if (active == 5) {
                    value += 300.0f;
                    pursuitScore += 300.0f;
                    evasionScore += 300.0f;
                } else if (active != 0) {
                    value -= 300.0f;
                    pursuitScore -= 300.0f;
                    evasionScore -= 300.0f;
                }
            }
            currentScore = value + (float)duelBias;
            if (currentScore > bestDuel) {
                bestDuel = currentScore;
                duel = 5;
            }
            currentScore = (float)pursuitBias + pursuitScore;
            if (currentScore > bestPursuit) {
                bestPursuit = currentScore;
                pursuit = 5;
            }
            currentScore = (float)evasionBias + evasionScore;
            if (currentScore > bestEvasion) {
                bestEvasion = currentScore;
                evasion = 5;
            }
        }
    }

    // Grenade launcher
    if ((weapons & 8) != 0) {
        ammo = bot->playerState->ammo[4];
        if (0 < ammo) {
            value = 15.0f;
            pursuitScore = 0.0;
            evasionScore = 45.0;

            if (!visible) {
                evasionScore = 95.0;
                value = 35.0f;
                pursuitScore = 10.0;
            }
            grenadeHeight = 0.0;
            if ((delta[2] < 0.0f) && (grenadeHeight = delta[2] * 0.5 - 70.0, distance > 200.0f)) {
                grenadeHeight = grenadeHeight - ((distance - 200.0f) * 0.5 + 50.0);
            }
            if (delta[2] > 0.0f) {
                grenadeHeight += 30.0f;
            }
            if (delta[2] > 0.5) {
                grenadeHeight += 45.0f;
            }
            if (delta[2] > 0.7) {
                grenadeHeight += 40.0f;
            }
            value += grenadeHeight;
            pursuitScore = grenadeHeight + pursuitScore;
            evasionScore = grenadeHeight + evasionScore;
            if (5 < ammo) {
                value += 10.0f;
                evasionScore += 20.0f;
            }
            if (distance < 256) {
                value += 10;
                evasionScore += 75;
            } else if (distance < 512)
                evasionScore += 15;
            else if (distance < 1024)
                value -= 10;
            else {
                value -= 20;
                evasionScore -= 15;
            }
            if (visible) {
                if (active == 3) {
                    value += 100.0f;
                    pursuitScore += 100.0f;
                    evasionScore += 100.0f;
                } else if (active != 0) {
                    value -= 200.0f;
                    pursuitScore -= 200.0f;
                    evasionScore -= 200.0f;
                }
            }
            currentScore = value + (float)duelBias;
            if (currentScore > bestDuel) {
                bestDuel = currentScore;
                duel = 3;
            }
            currentScore = (float)pursuitBias + pursuitScore;
            if (currentScore > bestPursuit) {
                bestPursuit = currentScore;
                pursuit = 3;
            }
            currentScore = (float)evasionBias + evasionScore;
            if (currentScore > bestEvasion) {
                bestEvasion = currentScore;
                evasion = 3;
            }
        }
    }

    // Machine gun
    if (((weapons & 2) != 0) && (ammo = bot->playerState->ammo[3], 0 < ammo)) {
        value = 15.0f;
        pursuitScore = 40.0;
        evasionScore = 5.0;

        if (15 < ammo) {
            value = 20.0f;
            pursuitScore = 50.0;
        }
        if (50 < ammo) {
            value += 15.0f;
            pursuitScore += 20.0f;
        }
        if (distance < 256) {
            value += 20;
            pursuitScore += 20;
        } else if (distance < 512) {
            value += 10;
            pursuitScore += 10;
        }
        if (visible) {
            if (active == 1) {
                value += 300.0f;
                pursuitScore += 300.0f;
                evasionScore = 305.0;
            } else if (active != 0) {
                value -= 200.0f;
                pursuitScore -= 200.0f;
                evasionScore = -195.0;
            }
        }
        currentScore = value + (float)duelBias;
        if (currentScore > bestDuel) {
            bestDuel = currentScore;
            duel = 1;
        }
        currentScore = (float)pursuitBias + pursuitScore;
        if (currentScore > bestPursuit) {
            bestPursuit = currentScore;
            pursuit = 1;
        }
        currentScore = (float)evasionBias + evasionScore;
        if (currentScore > bestEvasion) {
            bestEvasion = currentScore;
            evasion = 1;
        }
    }

    // Hyperblaster
    if ((weapons & 0x40) != 0) {
        ammo = bot->playerState->ammo[2];
        if (0 < ammo) {
            value = 15.0f;
            pursuitScore = 10.0;
            evasionScore = 5.0;

            if (5 < ammo) {
                value = 30.0f;
                pursuitScore = 20.0;
                evasionScore = 10.0;
            }
            if (50 < ammo) {
                value += 10.0f;
                pursuitScore += 5.0f;
                evasionScore += 25.0f;
            }
            if (100 < ammo) {
                value += 10.0f;
                pursuitScore += 5.0f;
            }
            if (distance < 256) {
                value += 20;
                pursuitScore += 10;
                evasionScore += 15;
            } else if (distance < 512) {
                value -= 10;
                pursuitScore += 10;
                evasionScore += 25;
            }
            if (visible) {
                if (active == 6) {
                    value += 200.0f;
                    pursuitScore += 200.0f;
                    evasionScore += 200.0f;
                } else if (active != 0) {
                    value -= 200.0f;
                    pursuitScore -= 200.0f;
                    evasionScore -= 200.0f;
                }
            }
            currentScore = value + (float)duelBias;
            if (currentScore > bestDuel) {
                bestDuel = currentScore;
                duel = 6;
            }
            currentScore = (float)pursuitBias + pursuitScore;
            if (currentScore > bestPursuit) {
                bestPursuit = currentScore;
                pursuit = 6;
            }
            currentScore = (float)evasionBias + evasionScore;
            if (currentScore > bestEvasion) {
                bestEvasion = currentScore;
                evasion = 6;
            }
        }
    }

    // Elektra
    if (((weapons & 0x80) == 0) || (ammo = bot->playerState->ammo[6], ammo <= 0)) goto writeChoices;
    value = 25.0f;
    pursuitScore = 60.0;
    evasionScore = 15.0;

    if (15 < ammo) {
        value = 40.0f;
        pursuitScore = 80.0;
    }
    if (50 < ammo) {
        value += 15.0f;
        pursuitScore += 30.0f;
    }
    if (distance < 256) {
        value += 20;
        pursuitScore += 20;
    } else if (distance < 512) {
        value += 10;
        pursuitScore += 10;
    }
    if (visible) {
        if (active == 7) {
            value += 200.0f;
            pursuitScore += 200.0f;
            evasionScore = 215.0;
        } else if (active != 0) {
            value -= 200.0f;
            pursuitScore -= 200.0f;
            evasionScore = -185.0;
        }
    }
    if ((float)duelBias + value > bestDuel) {
        duel = 7;
    }
    if ((float)pursuitBias + pursuitScore > bestPursuit) {
        pursuit = 7;
    }
    if ((float)evasionBias + evasionScore > bestEvasion) {
        evasion = 7;
    }
writeChoices:
    // The score outputs receive the mode biases used in the comparisons.
    if (outDuelWeapon) {
        *outDuelWeapon = duel;
    }
    if (outDuelScore) {
        *outDuelScore = duelBias;
    }
    if (outPursuitWeapon) {
        *outPursuitWeapon = pursuit;
    }
    if (outPursuitScore) {
        *outPursuitScore = pursuitBias;
    }
    if (outEvasionWeapon) {
        *outEvasionWeapon = evasion;
    }
    if (outEvasionScore) {
        *outEvasionScore = evasionBias;
    }
    return;
}

void AICallback_R_Lr300_Fighting(CIdealRule* rule) {
    if (!rule) return;
    Operation* op = (Operation*)rule->field74;
    if (!op) return;
    CEntity* bot = rule->world->owner;
    if (!bot) return;
    CPlayerState* ps = bot->playerState;
    CEntity* current = bot->enemy;
    State* previous = 0;
    if (current) previous = EnemyState(rule, current);
    float health = 75;
    if (previous && previous->key) health = GetEnemyEstimatedEffectiveHealth(previous);
    switch (op->prototype->objectType) {
    case 6: {
        if (op->prototype->subtype || !op->target || op->target->entityType != 55) return;
        unsigned weapons = GetEntityUsableWeaponsMask(bot);
        op->score -= (80 - health) * 8;
        switch (op->target->spawnParam) {
        case 14:
        case 15:
        case 16:
        case 17:
        case 18:
        case 20:
        case 22:
        case 25:
            if (!weapons)
                op->score += 1250;
            else {
                unsigned flags = ps->stats[7];
                float ammo =
                    (float)((int)((flags >> 3) & 1) * ps->ammo[4] * 7 +
                            (int)((flags >> 4) & 1) * ps->ammo[5] * 8 +
                            (int)((flags >> 5) & 1) * ps->ammo[1] * 10 +
                            (int)((flags >> 6) & 1) * ps->ammo[2] + (int)((flags >> 1) & 1) * ps->ammo[3] +
                            (int)((flags >> 2) & 1) * ps->ammo[0]);
                if (ammo < 120) op->score += 120 - ammo;
            }
            break;
        case 5:
            if (ps->stats[2] == 1 && ps->ammo[3] < 80) op->score += 80 - ps->ammo[3];
            break;
        case 6:
            if (ps->stats[2] == 2 && ps->ammo[0] < 10) op->score += (10 - ps->ammo[0]) * 4;
            break;
        case 7:
            if (ps->stats[2] == 5 && ps->ammo[1] < 17) op->score += (17 - ps->ammo[1]) * 10;
            break;
        case 8:
            if (ps->stats[2] == 3 && ps->ammo[4] < 7) op->score += (7 - ps->ammo[4]) * 10;
            break;
        case 9:
            if (ps->stats[2] == 6 && ps->ammo[2] < 120) op->score += (120 - ps->ammo[2]) * 2;
            break;
        case 10:
            if (ps->stats[2] == 4 && ps->ammo[5] < 5) op->score += (5 - ps->ammo[5]) * 10;
            break;
        case 11:
            if (ps->stats[2] == 7 && ps->ammo[6] < 50) op->score += (50 - ps->ammo[6]) * 10;
            break;
        }
        break;
    }
    case 1: {
        switch (op->prototype->subtype) {
        case 1:
            break;
        case 2:
        case 3:
        case 4:
            goto compareTargets;
        default:
            return;
        }
        {
            op->score -= 200;
            CEntity* enemy = op->target;
            if (!enemy) goto compareTargets;
            State* state = EnemyState(rule, enemy);
            if (!state || !previous || !state->key || !previous->key) goto compareTargets;
            int oldVisible = (int)previous->lastValue;
            int visible = (int)state->lastValue;
            if (!visible && current != enemy) op->score -= 250;
            int skill = rule->world->GetIndexedClampedDigitFromAIString(1);
            if (enemy->entityType != 41 && current->entityType == 41) op->score += skill * 5 - 50;
            if (enemy != current && rule->parent) {
                float age = g_flServer_game_time - (((Goal*)rule->parent)->time - 35);
                if (age > 10)
                    age = 10;
                else if (age < 0)
                    age = 0;
                if (oldVisible) {
                    int focus = rule->world->GetIndexedClampedDigitFromAIString(3);
                    float penalty = (14 - age - focus) * (focus * 10);
                    if (penalty > 0) {
                        if (age < 0.3) penalty *= 3;
                        op->score -= penalty;
                    }
                }
            }
            CEntity* attacker = (CEntity*)state->ReadDword(8);
            CEntity* oldAttacker = (CEntity*)previous->ReadDword(8);
            float delta[3], prior[3];
            // VC6 keeps X on the x87 stack while copying Y and Z as binary32 words.
            float dx = state->points[0][0];
            int yBits = *(int*)&state->points[0][1];
            int zBits = *(int*)&state->points[0][2];
            *(int*)&delta[1] = yBits;
            prior[0] = previous->points[0][0];
            *(int*)&delta[2] = zBits;
            prior[1] = previous->points[0][1];
            prior[2] = previous->points[0][2];
            delta[0] = dx - bot->origin[0];
            delta[1] -= bot->origin[1];
            delta[2] -= bot->origin[2];
            SUB(prior, bot->origin, prior);
            float oldSquare = DOT(prior, prior);
            float square = DOT(delta, delta);
            if (oldSquare > square * 1.5)
                op->score += oldSquare * 0.2 / (square + 1000) + 100.0;
            else if (oldSquare * 1.5 < square)
                op->score -= square * 0.2 / (oldSquare + 1000) + 100.0;
            if (!oldVisible && visible == 1) {
                op->score += 550;
                if (square < 200000) op->score += (200000 - square) * 0.006;
            }
            float ratio = square / oldSquare;
            if (ratio > 10)
                ratio = 10;
            else if (ratio < 0.1)
                ratio = 0.1f;
            if (attacker == bot) {
                op->score += ratio * 20;
                if (oldAttacker != bot) op->score += 50;
            }
            if (oldAttacker != bot) {
                int frags = bot->playerState->frags;
                float diff = (float)(enemy->playerState->frags - frags);
                float priorDiff = (float)(current->playerState->frags - frags);
                op->score += (diff - priorDiff) * 12;
            }
            float oldPower = EvaluateEnemyThreatPower(previous, prior);
            float power = EvaluateEnemyThreatPower(state, delta);
            if (power > oldPower * 1.2) {
                float bonus = power * ratio / oldPower;
                if (bonus > 6) bonus = 6;
                op->score += bonus * 30;
            } else if (power * 1.2 < oldPower) {
                float penalty = oldPower * ratio / power;
                if (penalty > 6) penalty = 6;
                op->score -= penalty * 30;
            }
            op->score -= (100 - health) * 3;
            float enemyHealth = GetEnemyEstimatedEffectiveHealth(state);
            op->score += (100 - enemyHealth) * 2;
        }
    compareTargets:
        if (!op->target) return;
        State* target = EnemyState(rule, op->target);
        if (!target || !target->key) return;
        float point[3];
        COPY(target->points[0], point);
        CEntity* opponent = (CEntity*)target->ReadDword(8);
        if (!opponent || opponent == bot) return;
        State* other = EnemyState(rule, opponent);
        if (!other || !other->key) return;
        float distance = Root(DistanceSq(other->points[0], point));
        float range = Root(DistanceSq(target->points[0], bot->origin));
        if (range > distance) {
            float bonus = range * 100 / distance;
            if (bonus > 400) bonus = 400;
            if (op->prototype->subtype == 2)
                op->score += bonus;
            else
                op->score -= 100;
        } else if (op->prototype->subtype == 2)
            op->score -= 100;
        else
            op->score += 100;
        break;
    }
    }
}

} // extern "C"
