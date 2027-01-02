#include "player_move.h"
#include "player_stats.h"
#include "ideal_event_types.h"
#include "item_defs.h"
#include "server_trace.h"
#include "world_events.h"

#include "network_schedule.h"
#include "server_services.h"
#include "player_limits.h"
#include "player_powerups.h"

struct PlayerLocalizer {
    char* Token(char*);
};
// Only the scale query at vtable offset 0x3c is used here.
struct DamageModel {
    virtual void Slot00();
    virtual void Slot04();
    virtual void Slot08();
    virtual void Slot0c();
    virtual void Slot10();
    virtual void Slot14();
    virtual void Slot18();
    virtual void Slot1c();
    virtual void Slot20();
    virtual void Slot24();
    virtual void Slot28();
    virtual void Slot2c();
    virtual void Slot30();
    virtual void Slot34();
    virtual void Slot38();
    virtual float DamageScale(int);
};

extern float g_vectorOrigin[3];
void VectorToPitchYawAngles(const float*, float*);
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);
extern "C" {
__declspec(dllimport) int __cdecl rand();
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
double __cdecl sqrt(double);
double __cdecl fabs(double);
#pragma intrinsic(strcpy, strcat, sqrt, fabs)

extern CWorldEventHeap g_Ideal_ai_event_heap;
extern int g_nLevel_freeze_players, g_nMeans_of_death;
extern float g_flServer_game_time, g_flIntermission_time;
extern double g_dEngine_frame_delta_sec;
extern unsigned g_nLocalizationTokenCursor;
extern char g_szLocalizationTokenRing[16][64];
extern NetworkCvar g_cvar_tct_critical_piersing;
extern NetworkCvar g_cvar_tct_piersing_damage, g_cvar_tct_piersing_factor, g_cvar_tct_drop_of_blood;
extern NetworkCvar g_cvar_tct_medipack_power, g_cvar_tct_medipack_piersing_factor;
extern NetworkCvar g_cvar_tct_medipack_damage_factor, g_cvar_tct_self_radius_damage_factor;

void UpdatePlayerWaterAndHazardDamage(CEntity*);
void UpdatePlayerDamageFeedback(CEntity*);
CEntity* ServerSpawnTemporaryEvent(int, float*);
int GetPowerArmorType(CEntity*);
CItemDef* FindItemDefinitionByClassName(char*);
void SpawnDamageEffect(int, float*, float*, int);
float ApplyEntityDamageAndKnockback(CEntity*, CEntity*, CEntity*, float*, float*, float*,
                                    float, int, int, int, char, int);

#define COPY3(dst, src) do { (dst)[0] = (src)[0]; (dst)[1] = (src)[1]; (dst)[2] = (src)[2]; } while (0)
#define SUB3(a, b, d) do { (d)[0] = (a)[0] - (b)[0]; (d)[1] = (a)[1] - (b)[1]; (d)[2] = (a)[2] - (b)[2]; } while (0)
#define ADD3(a, b, d) do { (d)[0] = (a)[0] + (b)[0]; (d)[1] = (a)[1] + (b)[1]; (d)[2] = (a)[2] + (b)[2]; } while (0)
#define DOT(a, b) ((a)[0]*(b)[0] + (a)[1]*(b)[1] + (a)[2]*(b)[2])

static inline void Normalize(float* dir) {
    float length = sqrt(DOT(dir, dir));
    if (length) {
        float scale = 1.0f / length;
        dir[0] *= scale;
        dir[1] *= scale;
        dir[2] *= scale;
    }
}

#define SCALE3(v, s, d) do { (d)[0] = (v)[0]*(s); (d)[1] = (v)[1]*(s); (d)[2] = (v)[2]*(s); } while (0)
static inline void MA3(float* a, float s, float* v, float* d) {
    d[0] = a[0] + s*v[0];
    d[1] = a[1] + s*v[1];
    d[2] = a[2] + s*v[2];
}

int CheckDamageTraceToEntity(CEntity* target, CEntity* inflictor) {
    ServerTraceResult trace;
    float center[3], span, end[3], start[3], dir[3], base[3], up[3], right[3], forward[3];
    if (target->movementType == 7) {
        ADD3(target->absMin, target->absMax, center);
        SCALE3(center, 0.5f, center);
        trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(inflictor->origin, g_vectorOrigin,
                                     g_vectorOrigin, center, inflictor, 0x103, 0);
        if (trace.fraction == 1.0) return 1;
        if (trace.hitObject == target) return 1;
        return 0;
    }
    // The original uses the sum of the bounds for both span and center.
    ADD3(target->mins, target->maxs, center);
    span = sqrt(DOT(center, center)) * 0.25;
    MA3(target->origin, 0.5f, center, center);
    COPY3(base, center);
    trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(inflictor->origin, g_vectorOrigin,
                                  g_vectorOrigin, center, inflictor, 0x103, 0);
    if (trace.fraction == 1.0 || trace.hitObject == target) return 1;
    SUB3(center, inflictor->origin, dir);
    Normalize(dir);
    VectorToPitchYawAngles(dir, dir);
    AnglesToForwardRightUpVectors(dir, forward, right, up);
#define TRACE_OFFSET(axis, distance, radius) \
    MA3(inflictor->origin, distance, axis, start); \
    MA3(base, radius, axis, end); \
    trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, g_vectorOrigin, \
                                   g_vectorOrigin, end, inflictor, 0x103, 0); \
    if (trace.fraction == 1.0 || trace.hitObject == target) return 1
    TRACE_OFFSET(forward, 18, -span);
    TRACE_OFFSET(right, 18, span);
    TRACE_OFFSET(right, -18, -span);
    TRACE_OFFSET(up, 18, span);
    TRACE_OFFSET(up, -18, -span);
#undef TRACE_OFFSET
    return 0;
}

extern NetworkCvar g_cvar_Skill, g_cvar_bot_damage_factor, g_cvar_tct_knockback_factor;
extern NetworkCvar g_cvar_tct_max_organ_damage, g_cvar_tct_max_organ_piersing;
extern int g_nServer_frame_count;
extern char*** g_modelTable;
int ApplyPowerArmorAbsorption(CEntity*, float*, float*, int);
int ApplyArmorDamageAbsorption(CEntity*, float*, float*, int, int, int, int);
int CheckEntityFriendlyFireDisabled(CEntity*, CEntity*);
void DispatchEntityModelDamageMethod(CEntity*, float, int, float, float);
void HandleEntityDeathCallback(CEntity*, CEntity*, CEntity*, int, float*);
typedef void (__cdecl* PainCallback)(CEntity*, CEntity*, float, int);

static inline int SameDirection(const float* a, const float* b) {
    if (fabs(a[0] - b[0]) > 0.031 || fabs(a[1] - b[1]) > 0.031 ||
        fabs(a[2] - b[2]) > 0.031) return 0;
    return 1;
}

float ApplyEntityDamageAndKnockback(CEntity* target, CEntity* inflictor, CEntity* attacker,
                                    float* dir, float* point, float* normal, float damage,
                                    int knockback, int flags, int location, char canBleed, int bone) {
    if (!target->takeDamage) return 0;
    if (!dir) dir = g_vectorOrigin;
    if (!g_cvar_Skill.integerValue && g_serverServices.GameRulesGetCurrentType() == 1 && target->client)
        damage *= 0.5;
    if (!damage) damage = 0.1f;
    CClient* client = target->client;
    CPlayerState* ps = target->playerState;
    damage *= ((DamageModel*)(*g_modelTable)[target->modelIndex])->DamageScale(bone);
    if (target && target->playerState &&
        target->playerState->powerups[Powerup::Boomerang] >= g_flServer_game_time &&
        target != attacker)
        damage *= 2;
    if (attacker && attacker->playerState &&
        attacker->playerState->powerups[Powerup::Boomerang] >= g_flServer_game_time)
        damage *= 4.0;
    if (attacker && attacker->playerState && attacker->entityType == 41)
        damage *= g_cvar_bot_damage_factor.numericValue;
    int sparks = flags & 0x10 ? 15 : 10;
    Normalize(dir);
    if (!(flags & 1) && (target->serverFlags & 4) && attacker->client && !target->enemy &&
        target->health > 0) damage *= 2;
    if (target->flags & 0x40000) knockback = 0;
    if (!(flags & 8) && knockback && target->movementType && target->movementType != 10 &&
        target->movementType != 7 && target->movementType != 12) {
        float mass;
        if (target->mass < 50) mass = 50;
        else mass = target->mass;
        float push[3];
        float force = knockback;
        float impulse = g_cvar_tct_knockback_factor.numericValue * force;
        if (target->playerState && attacker == target && !g_pServer_game_rules->settings->tactical) {
            float scale = 1600.0 * impulse / mass;
            SCALE3(dir, scale, push);
        } else {
            float scale = 500.0 * impulse / mass;
            SCALE3(dir, scale, push);
        }
        ADD3(target->velocity, push, target->velocity);
        if (target->playerState && !target->playerState->movementTime) {
            float time = force * 2;
            if (time < 50) time = 50;
            else if (time > 200) time = 200;
            target->playerState->movementTime = time * 0.001;
            target->playerState->movementFlags |= 0x40;
        }
    }
    float take = damage, save = 0;
    if ((target->flags & 0x40) && !(flags & 0x20)) {
        take = 0;
        save = damage;
        SpawnDamageEffect(sparks, point, normal, (int)damage);
    }
    if (client && ps && client->playerState->field420 > g_nServer_frame_count && !(flags & 0x20)) {
        if (ps->painDebounceTime < g_flServer_game_time)
            ps->painDebounceTime = g_flServer_game_time + 2;
        take = 0;
        save = damage;
    }
    float powerSave = ApplyPowerArmorAbsorption(target, point, normal, (int)take);
    take -= powerSave;
    float armorSave = ApplyArmorDamageAbsorption(target, point, normal, (int)take, sparks, flags, location);
    take -= armorSave;
    armorSave += save;
    if (CheckEntityFriendlyFireDisabled(target, attacker)) return 0;
    if (ps && take && damage > 5 && !(flags & 0x40) && take > 0) {
        if (attacker) ps->persistent[3] = attacker->number;
        else ps->persistent[3] = -1;
        ps->damageArmor += armorSave;
        ps->damageBlood += take;
        ps->damageKnockback += knockback;
        if (!SameDirection(dir, g_vectorOrigin)) {
            COPY3(ps->damageFrom, dir);
            ps->damageFromWorld = 0;
        } else {
            COPY3(ps->damageFrom, target->origin);
            ps->damageFromWorld = 1;
        }
    }
    if (take) {
        if (ps) DispatchEntityModelDamageMethod(target, take, bone, 0, 100);
        if (g_pServer_game_rules->settings->tactical) {
            if (ps && location == -1) {
                float height = point[2] - target->origin[2];
                if (height < 30) location = 2;
                else if (height > ps->viewHeight - 4) location = 3;
                else location = 0;
            }
            if (location > -1 && location <= 3) {
                // Head hits increase health damage only. Each limb has its own switch entry.
                float organ;
                switch (location) {
                case 0: organ = take; break;
                case 1: damage = take * 0.5; organ = damage; take = damage; break;
                case 2: damage = take * 0.5; organ = damage; take = damage; break;
                case 3: organ = take; take *= 1.4; break;
                }
                int amount = (int)(target->hitDamage[location] + organ);
                if (amount > (double)g_cvar_tct_max_organ_damage.numericValue)
                    amount = (int)g_cvar_tct_max_organ_damage.numericValue;
                target->hitDamage[location] = amount;
                target->hitTimer[location] += organ;
                if (canBleed) {
                    amount = (int)(target->hitBleed[location] + organ);
                    if (amount > (double)g_cvar_tct_max_organ_piersing.numericValue)
                        amount = (int)g_cvar_tct_max_organ_piersing.numericValue;
                    target->hitBleed[location] = amount;
                }
            }
        }
        target->health -= take;
        if (take < 0) {
            float cap = target->maxHealth * 2;
            if (target->health > cap) target->health = cap;
        } else {
            int subtype = 0;
            if (flags & 0x15) subtype = 3;
            if (flags & 0x80) subtype = 4;
            if (target->health > 0 && !(flags & 0x40)) {
                IdealEventRecord* event = target->QueueEvent(&g_Ideal_ai_event_heap, AI_EVT_DAMAGE, subtype,
                                                            0.15f, 1, 0, 0, 700, 350);
                if (event) {
                    event->SetSource(attacker);
                    event->weight = take;
                    event->param = g_nMeans_of_death;
                }
            }
        }
        if (target->health < 1.0 && target->health > 0) target->health = 0;
        if (target->health <= 0) {
            HandleEntityDeathCallback(target, inflictor, attacker, (int)take, point);
            return take;
        }
    }
    if (client) {
        if (!(target->flags & 0x40) && take > 0 && target->pain)
            ((PainCallback)target->pain)(target, attacker, knockback, (int)take);
    } else if (take && target->pain && take > 0)
        ((PainCallback)target->pain)(target, attacker, knockback, (int)take);
    return take;
}

int ApplyPowerArmorAbsorption(CEntity* ent, float* point, float* normal, int damage) {
    if (!damage) return 0;
    CClient* client = ent->client;
    // The original leaves these unset for non-client monsters. VC6 reuses the
    // damage argument for type/index and the entity argument slot for power.
    int type, index, power;
    if (client) {
        type = GetPowerArmorType(ent);
        if (!type) return 0;
        index = FindItemDefinitionByClassName("ammo_cells") - g_items;
        power = (int)client->playerState->powerups[g_items[index].ammoType];
    } else if (!(ent->serverFlags & 4)) return 0;
    if (!type || !power) return 0;
    int perCell, effect;
    if (type == 1) {
        float forward[3], dir[3];
        AnglesToForwardRightUpVectors(ent->angles, forward, 0, 0);
        SUB3(point, ent->origin, dir);
        Normalize(dir);
        if (DOT(dir, forward) <= 0.3) return 0;
        perCell = 1;
        effect = 13;
        damage /= 3;
    } else {
        perCell = 2;
        effect = 14;
        damage = damage * 2 / 3;
    }
    int saved = power * perCell;
    if (!saved) return 0;
    if (saved > damage) saved = damage;
    SpawnDamageEffect(effect, point, normal, saved);
    if (ent->playerState)
        client->playerState->powerups[g_items[index].ammoType] -= saved / perCell;
    return saved;
}

extern NetworkCvar g_cvar_tct_buhhh_kick_factor;
CEntity* BuildEntityListIntersectingSphere(CEntity*, float*, float);

void ApplyRadiusDamageToEntities(CEntity* inflictor, CEntity* attacker, float damage,
                                 CEntity* ignore, float radius, int cause) {
    float radiusSquared = radius * radius;
    float inverse = 1.0f / radiusSquared;
    CEntity* target = BuildEntityListIntersectingSphere(0, inflictor->origin, radius);
    for (; target; target = target->chain) {
        if (target == ignore || !target->takeDamage) continue;
        g_nMeans_of_death = cause;
        float delta[3], center[3], dir[3], bounds[3], offset[3], dimensions[3];
        ADD3(target->maxs, target->mins, bounds);
        MA3(target->origin, 0.5f, bounds, dimensions);
        SUB3(inflictor->origin, dimensions, delta);
        for (int i = 0; i < 3; ++i) {
            dimensions[i] = fabs(bounds[i] - target->mins[i]);
            delta[i] = (float)fabs(delta[i]) - dimensions[i];
            if (delta[i] < 0) delta[i] = 0;
        }
        float points = (radiusSquared - DOT(delta, delta)) * inverse * damage;
        float kick;
        if (target == attacker) {
            points *= g_cvar_tct_self_radius_damage_factor.numericValue;
            kick = points * g_cvar_tct_buhhh_kick_factor.numericValue;
            if (target->entityType == 41) {
                float reduction = points * 0.5;
                if (reduction > 40) reduction = 40;
                points -= reduction;
            }
        } else kick = points * g_cvar_tct_buhhh_kick_factor.numericValue;
#define RADIUS_HIT(location, amount, impulse) \
        ApplyEntityDamageAndKnockback(target, inflictor, attacker, dir, inflictor->origin, \
                                      g_vectorOrigin, (int)(amount), (int)(impulse), 1, location, 0, -2)
        if (points > 0) {
            if (!CheckDamageTraceToEntity(target, inflictor)) continue;
            SUB3(target->origin, inflictor->origin, dir);
            if (!g_pServer_game_rules->settings->tactical) {
                RADIUS_HIT(0, points, kick);
            } else {
                ADD3(target->maxs, target->mins, center);
                SCALE3(center, 0.5f, center);
                ADD3(center, target->origin, center);
                SUB3(center, inflictor->origin, offset);
                float length = sqrt(DOT(offset, offset));
                float vertical;
                if (length == 0) vertical = 0;
                else {
                    length = 1.0 / length;
                    vertical = length * offset[2];
                }
                if (vertical > 0.25) {
                    if (vertical > 0.85) {
                        RADIUS_HIT(2, points, kick);
                    } else {
                        float legs = (vertical - 0.25) / 0.6;
                        if (legs < 0) legs = 0;
                        float body = 1.0f - legs;
                        if (body < 0) body = 0;
                        RADIUS_HIT(2, points * legs, kick * legs);
                        RADIUS_HIT(0, points * body, kick * body);
                    }
                } else if (vertical < -0.85) {
                    RADIUS_HIT(3, points, kick);
                } else {
                    float rest = 1;
                    if (vertical < 0) {
                        float head = vertical / 0.85;
                        if (head < 0) head = 0;
                        rest = 1.0 - head;
                        RADIUS_HIT(3, points * head, kick * head);
                    }
                    float forward[3], up[3], right[3], unit[3];
                    AnglesToForwardRightUpVectors(target->angles, forward, right, up);
                    length = sqrt(DOT(offset, offset));
                    if (!length) unit[0] = unit[1] = unit[2] = 0;
                    else {
                        length = 1.0 / length;
                        SCALE3(offset, length, unit);
                    }
                    float side = unit[1] * right[1];
                    side += unit[0] * right[0];
                    side += unit[2] * right[2];
                    if (fabs(side) > 0.7)
                        RADIUS_HIT(1, points * rest, kick * rest);
                    else
                        RADIUS_HIT(0, points * rest, kick * rest);
                }
            }
        } else {
            // This path passes the direction buffer without recomputing it.
            RADIUS_HIT(0, points, kick);
        }
#undef RADIUS_HIT
    }
}

static inline void ClampArmorAndHeal(CEntity* ent, CPlayerState* ps, int armorLimit, int healthLimit) {
    if (ps->stats[Stat::Armor] > armorLimit) ps->stats[Stat::Armor] = armorLimit;
    ent->health += Powerup::RegenAmount;
    if (ent->health > healthLimit) ent->health = healthLimit;
}

void UpdatePlayerTimersAndPowerups(CEntity* ent) {
    CPlayerState* ps = ent->playerState;
    if (!ps || g_flIntermission_time) return;
    int expired = 0;
    for (int i = 0; i < 16; ++i) {
        if (ps->powerups[i] < g_flServer_game_time) {
            ++expired;
            ps->powerups[i] = 0;
        }
        if (i == Powerup::Protector) {
            if (ps->powerups[Powerup::Protector] >= g_flServer_game_time &&
                g_flServer_game_time - ps->protectorRegenTime >= Powerup::RegenInterval && ent->health > 1) {
                ps->stats[Stat::Armor] += Powerup::RegenAmount;
                if (!PlayerLimits::NewGameTestActive())
                    ClampArmorAndHeal(ent, ps, PlayerLimits::Armor, PlayerLimits::ProtectorHealth);
                else
                    ClampArmorAndHeal(ent, ps, PlayerLimits::TestHealthAndArmor, PlayerLimits::TestHealthAndArmor);
                ps->protectorRegenTime = g_flServer_game_time;
            }
            ps->weapon = g_serverServices.ServerFindOrPrecacheSoundIndex("items/protector.wav");
        } else if (i == Powerup::Boomerang)
            ps->weapon = g_serverServices.ServerFindOrPrecacheSoundIndex("items/boomer.wav");
        else if (i == Powerup::Fatality)
            ps->weapon = g_serverServices.ServerFindOrPrecacheSoundIndex("items/fatality.wav");
    }
    if (expired == 16) ps->weapon = 0;
    ps->persistent[4] = ent->playerState->frags;
    if (ent->health < 0) ps->stats[Stat::Health] = 0;
    else ps->stats[Stat::Health] = (short)ent->health;
    UpdatePlayerWaterAndHazardDamage(ent);
    UpdatePlayerDamageFeedback(ent);
    g_playerMoveLocals.PlayerStateToClientEntityState(ps, &ent->number, 1);
    COPY3(ps->origin, ent->origin);
    ps->organState = ent->GetEntityOrganStateFlags();
    if (ent->modelIndex) ent->modelIndex2 = ent->modelIndex;
}

void ProcessPlayerEntityDamageAndPhysics(CEntity* ent) {
    float damage = 0;
    if (ent->health > 0) {
        if ((ent->flags & 0x200) && DOT(ent->velocity, ent->velocity) > 20000)
            ent->QueueEvent(
                &g_Ideal_ai_event_heap, AI_EVT_SOUND_LANDING, IdealEvent::LandingPlayerWalk, 0.11f, 1, 0, 0, 512, 256);
        if (ent->flags & 0x40) return;
        float critical = g_cvar_tct_critical_piersing.numericValue;
        float base = g_cvar_tct_piersing_damage.numericValue;
        float factor = g_cvar_tct_piersing_factor.numericValue;
        for (int i = 0; i < 4; ++i) {
            if (ent->hitTimer[i] > 0) {
                ent->hitTimer[i] -= g_dEngine_frame_delta_sec;
                if (ent->hitTimer[i] < 0) ent->hitTimer[i] = 0;
            }
            if (ent->hitBleed[i] > critical)
                damage += base + (ent->hitBleed[i] - critical) * factor;
        }
        damage *= g_dEngine_frame_delta_sec;
        ent->bleedDropTimer += damage;
        float threshold = g_cvar_tct_drop_of_blood.numericValue;
        if (ent->bleedDropTimer > threshold) ent->bleedDropTimer = threshold;
        if ((ent->flags & 0x200) && ent->bleedDropTimer == threshold) {
            float start[3], size[3], end[3];
            COPY3(start, ent->origin);
            SUB3(ent->maxs, ent->mins, size);
            size[0] *= 0.75;
            size[1] *= 0.75;
            float rx = (rand() & 32767) * (1.0f / 32767);
            start[0] += rx * size[0] - size[0] * 0.5;
            float ry = (rand() & 32767) * (1.0f / 32767);
            start[1] += ry * size[1] - size[1] * 0.5;
            COPY3(end, start);
            end[2] -= 8;
            ServerTraceResult trace;
            trace = g_sServerCollisionWorld.ServerTraceBoxWorldAndObjects(start, ent->mins, ent->maxs,
                                                                          end, ent, 0x2010103, 0);
            if (!trace.startSolid && trace.fraction < 1 && ((CEntity*)trace.hitObject)->entityType == 6) {
                CEntity* drop;
                if (ent->model && !_stricmp(ent->model, "players/lr300.smd"))
                    drop = ServerSpawnTemporaryEvent(0x59, trace.endPosition);
                else
                    drop = ServerSpawnTemporaryEvent(0x2d, trace.endPosition);
                drop->tempEventParam = trace.plane.directionIndex;
                ent->bleedDropTimer = 0;
            }
        }
        if (damage > 0) {
            g_nMeans_of_death = 0;
            ApplyEntityDamageAndKnockback(ent, 0, 0, g_vectorOrigin, ent->origin, g_vectorOrigin,
                                          damage, 0, 0x6e, -1, 0, -2);
        }
    } else if (ent->flags & 0x200) {
        if (!(ent->flags & 0x200000)) ent->flags |= 0x200000;
    } else ent->flags &= ~0x200000;
}

void PlayerThink(CEntity* ent) {
    if (g_nLevel_freeze_players) {
        // Toggle readiness before clearing either button field.
        volatile CPlayerState* ps = ent->playerState;
        if (ps->latchedWeaponButtons & 3) {
            ps->intermissionReady ^= 1;
            ps->latchedWeaponButtons = 0;
            ps->weaponButtons = 0;
        }
    } else
        ProcessPlayerEntityDamageAndPhysics(ent);
    ent->nextThinkTime = g_flServer_game_time + 0.1;
}

void ApplyMedipackTacticalHealing(CEntity* ent) {
    CPlayerState* ps = ent->playerState;
    if (!ps || !ps->autoHealActive || ent->health <= 0) return;
    ps->autoHealActive = 0;
    float critical = g_cvar_tct_critical_piersing.numericValue;
    float power = g_cvar_tct_medipack_power.numericValue;
    float bleedFactor = g_cvar_tct_medipack_piersing_factor.numericValue;
    float damageFactor = g_cvar_tct_medipack_damage_factor.numericValue;
    if (bleedFactor <= 0) bleedFactor = 0.1f;
    float bleed = 0, damage = 0;
    float missing = ent->maxHealth - ent->health;
    if (missing < 0) missing = 0;
    int i;
    for (i = 0; i < 4; ++i) {
        if (ent->hitBleed[i] > 0) bleed += ent->hitBleed[i];
        if (ent->hitDamage[i] > 0) damage += ent->hitDamage[i];
    }
    damage *= damageFactor;
#define TREAT_BLEED(amount) do { \
    float heal = amount; \
    float cost = heal * bleedFactor; \
    if (cost > power) { cost = power; heal /= bleedFactor; } \
    power -= cost; \
    ent->hitBleed[i] -= heal; \
} while (0)
    if (bleed * bleedFactor > power) {
        for (i = 0; i < 4; ++i) {
            if (ent->hitBleed[i] > critical)
                TREAT_BLEED(ent->hitBleed[i] - critical);
            // The second pass uses the same counter as the critical bleed loop.
            if (power > 0) {
                for (i = 0; i < 4; ++i)
                    if (ent->hitBleed[i] > 0) TREAT_BLEED(ent->hitBleed[i]);
            }
        }
    }
    for (i = 0; i < 4; ++i)
        if (ent->hitBleed[i] > 0) TREAT_BLEED(ent->hitBleed[i]);
#undef TREAT_BLEED
    if (power > 0) {
        float organ = power * 0.5;
        float health = power * 0.5;
        if (damage < organ) health += organ - damage;
        if (ent->health > 100) {
            organ += health;
            health = 0;
        }
        if (missing < health) organ += health - missing;
        ent->health += health;
        if (ent->health > ent->maxHealth) ent->health = ent->maxHealth;
        if (damage > organ) {
            float share = organ / (damageFactor * 4);
            for (i = 0; i < 4; ++i) {
                if (ent->hitDamage[i] > 0) {
                    float heal = ent->hitDamage[i];
                    if (heal > share) heal = share;
                    organ -= heal * damageFactor;
                    ent->hitDamage[i] -= heal;
                }
            }
        }
        for (i = 0; i < 4; ++i) {
            if (ent->hitDamage[i] > 0) {
                float heal = ent->hitDamage[i];
                float cost = heal * damageFactor;
                if (cost > organ) {
                    cost = organ;
                    heal = organ / damageFactor;
                }
                organ -= cost;
                ent->hitDamage[i] -= heal;
                if (organ <= 0) break;
            }
        }
    }
}
} // extern "C"

char* PlayerLocalizer::Token(char* name) {
    unsigned index = g_nLocalizationTokenCursor & 15;
    char* token = g_szLocalizationTokenRing[index];
    g_szLocalizationTokenRing[index][0] = '$';
    strcpy(g_szLocalizationTokenRing[index] + 1, name);
    strcat(g_szLocalizationTokenRing[index], "$");
    ++g_nLocalizationTokenCursor;
    return token;
}

void ClearGlobalRecordFlags() {
    for (int i = 0; i < 256; ++i) {
        if (!g_items[i].className) return;
        g_items[i].serverViewModelIndex = 0;
    }
}
