#include "entity_client.h"
#include "player_stats.h"
#include "server_services.h"

extern "C" {
extern int g_nKilled_entities_count, g_nMeans_of_death;
extern NetworkCvar g_cvar_g_friendlyFire;
void __cdecl TriggerTargetEntitiesUse(CEntity*, CEntity*);
float __cdecl ApplyEntityDamageAndKnockback(CEntity* target, CEntity* inflictor, CEntity* attacker,
    float* dir, float* point, float* normal, float damage, int knockback, int flags,
    int hitLocation, char canBleed, int boneIndex);

void __cdecl ClearEntityDeadFlagsAndTriggerTargets(CEntity* e) {
    e->flags &= ~3;
    if (e->targetName)
        TriggerTargetEntitiesUse(e, e->enemy);
}

void __cdecl HandleEntityDeathCallback(CEntity* e, CEntity* inflictor, CEntity* attacker,
                                       int damage, float* point) {
    e->enemy = attacker;
    if ((e->serverFlags & 4) && e->deadFlag != 2) {
        e->serverFlags |= 2;
        ++g_nKilled_entities_count;
    }
    if (e->movementType == 7 || e->movementType == 12 || e->movementType == 0) {
        e->InvokeDie(e, inflictor, attacker, (void*)damage, point);
        return;
    }
    if (e->deadFlag != 2) {
        e->touch = 0;
        ClearEntityDeadFlagsAndTriggerTargets(e);
    }
    e->InvokeDie(e, inflictor, attacker, (void*)damage, point);
}

int __cdecl CheckEntityFriendlyFireDisabled(CEntity* a, CEntity* b) {
    if (g_serverServices.GameRulesGetCurrentType() < 3) return 0;
    if (a == b) return 0;
    if (g_cvar_g_friendlyFire.integerValue) return 0;
    return a->playerState->persistent[1] == b->playerState->persistent[1];
}

float __cdecl ApplyEntityDamageWithGlobalEventValue(CEntity* target, CEntity* inflictor,
    CEntity* attacker, float* dir, float* point, float* normal, float damage, int knockback,
    int flags, int cause, int hitLocation, char canBleed, int boneIndex) {
    g_nMeans_of_death = cause;
    return ApplyEntityDamageAndKnockback(target, inflictor, attacker, dir, point, normal,
                                        damage, knockback, flags, hitLocation, canBleed, boneIndex);
}

int __cdecl ApplyArmorDamageAbsorption(CEntity* e, float*, float*, int damage, int, int flags,
                                       int location) {
    if (!damage) return 0;
    CPlayerState* ps = e->playerState;
    if (!ps) return 0;
    if (flags & 2) return 0;
    if (!ps->stats[Stat::Armor]) return 0;
    float armor = ps->stats[Stat::Armor];
    float loss = 0;
    int absorbed;
    if (!g_pServer_game_rules->settings->tactical) {
        loss = damage * 0.7 - 2.0;
        absorbed = (int)(damage * 0.7);
    } else {
        switch (location) {
        case -1: case 1: case 2: case 3:
            absorbed = (int)(damage * 0.15);
            loss = damage * 0.1 - 0.5;
            break;
        case 0:
            absorbed = (int)(damage * (armor * 0.01f * 0.05 + 0.75));
            loss = damage * 0.25 - 1.0;
            break;
        default:
            // VC6 reads the original stack argument again on this path.
            absorbed = (const volatile int&)damage;
            goto apply;
        }
    }
    if (loss < 0) loss = 0;
apply:
    armor -= loss;
    if (armor < 0) armor = 0;
    ps->stats[Stat::Armor] = (short)armor;
    return absorbed;
}
}
