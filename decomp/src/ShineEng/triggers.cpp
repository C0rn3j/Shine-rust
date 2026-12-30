#include "registration_targets.h"
#include "factories/entity.h"

struct CServer;
extern CServer g_server;

extern "C" {
extern float g_flServer_game_time;
extern int g_nMeans_of_death;

int __cdecl strcmp(const char*, const char*);
#pragma intrinsic(strcmp)
void __cdecl TriggerTargetEntitiesUse(CEntity*, CEntity*);
void __cdecl ServerQueueClientFormattedMessage14(CServer*, CClient*, char*, ...);
void __cdecl ServerQueueClientTimedFormattedMessage15(CServer*, CClient*, float, char*, ...);
float __cdecl ApplyEntityDamageAndKnockback(CEntity* target, CEntity* inflictor, CEntity* attacker,
    float* dir, float* point, float* normal, float damage, int knockback, int flags,
    int hitLocation, char canBleed, int boneIndex);
}

enum {
    SOLID_TRIGGER = 1,
    MOVETYPE_NONE = 0,
    SVF_NOCLIENT = 1,
    SVF_MONSTER = 4,
    ENT_TYPE_PLAYER_OR_BOT = 0x29,
    MOD_TRIGGER_HURT = 0x17,
    DAMAGE_NO_PROTECTION = 0x20
};

// 0x1011a010
void __cdecl EnableTriggerTouchAndModel(CEntity* self) {
    self->solidType = SOLID_TRIGGER;
    self->movementType = MOVETYPE_NONE;
    self->ServerObjectSetModelByName(self->model);
    self->serverFlags = SVF_NOCLIENT;
}

// 0x1011a090
void __cdecl ClearEntityNextThinkTime(CEntity* self) {
    self->nextThinkTime = 0;
}

// 0x1011a0f0
void __cdecl MarkEntityState39cActive(CEntity* self) {
    if (self)
        self->removedOrInvalid = 1;
}

// 0x1011a160
void __cdecl ActivateTriggerRelayOrMessage(CEntity* self) {
    CEntity* trigger = self;
    if (trigger->nextThinkTime)
        return;
    TriggerTargetEntitiesUse(self, trigger->activator);
    // +0xec holds the wait interval on these triggers.
    if (trigger->message && trigger->activator->client) {
        if (trigger->damage <= 0)
            ServerQueueClientFormattedMessage14(&g_server,
                trigger->activator->client, trigger->message);
        else
            ServerQueueClientTimedFormattedMessage15(&g_server,
                trigger->activator->client, trigger->damage, trigger->message);
    }
    if (trigger->damage > 0) {
        trigger->think = ClearEntityNextThinkTime;
        trigger->nextThinkTime = g_flServer_game_time + trigger->damage;
    } else {
        trigger->touch = 0;
        trigger->nextThinkTime = g_flServer_game_time + 0.1;
        trigger->think = MarkEntityState39cActive;
    }
}

// 0x1011a290
void __cdecl UseTriggerRelayOrMessage(CEntity* self, CEntity*, CEntity* activator) {
    self->activator = activator;
    ActivateTriggerRelayOrMessage(self);
}

// 0x1011a300
void __cdecl TouchTriggerMultipleByPlayer(CEntity* self, CEntity* other) {
    CEntity* trigger = self;
    CEntity* entity = other;
    // The original null check only guards the player test.
    if (entity && ((entity->className && !strcmp(entity->className, "player")) ||
                   entity->entityType == ENT_TYPE_PLAYER_OR_BOT)) {
        if (trigger->spawnFlags & 2)
            return;
    } else if (entity->serverFlags & SVF_MONSTER) {
        if (!(trigger->spawnFlags & 1))
            return;
    } else {
        return;
    }
    trigger->activator = other;
    ActivateTriggerRelayOrMessage(self);
}

// 0x1011a3f0
void __cdecl EnableTriggerRelayThink(CEntity* self) {
    self->solidType = SOLID_TRIGGER;
    self->use = UseTriggerRelayOrMessage;
    self->LinkToWorld();
}

// 0x1011a520
void __cdecl UseTriggerTargetEntities(CEntity* self, CEntity*, CEntity* activator) {
    TriggerTargetEntitiesUse(self, activator);
}

// 0x1011a5a0
void __cdecl ToggleEntitySolidVisibility(CEntity* self) {
    self->solidType = !self->solidType;
    self->LinkToWorld();
    if (!(self->spawnFlags & 2))
        self->use = 0;
}

// 0x1011a630
void __cdecl TouchTriggerHurtEntity(CEntity* self, CEntity* other) {
    CEntity* trigger = self;
    if (!other->takeDamage || trigger->nextThinkTime > g_flServer_game_time)
        return;
    int spawnflags = trigger->spawnFlags;
    if (spawnflags & 16)
        trigger->nextThinkTime = g_flServer_game_time + 1;
    else
        trigger->nextThinkTime = g_flServer_game_time + 0.1;

    int damageFlags;
    if (spawnflags & 8)
        damageFlags = DAMAGE_NO_PROTECTION;
    else
        damageFlags = 0;
    g_nMeans_of_death = MOD_TRIGGER_HURT;
    // trigger_hurt uses +0x18 for damage and its integer knockback value.
    ApplyEntityDamageAndKnockback(other, self, self, trigger->origin, other->origin,
        trigger->origin, trigger->touchDebounceTime, (int)trigger->touchDebounceTime,
        damageFlags, 0, 0, -2);
}

// 0x1011a780
void __cdecl FireTriggerRelayTargets(CEntity* self) {
    TriggerTargetEntitiesUse(self, 0);
    self->nextThinkTime = 0;
    self->think = 0;
}

// 0x1011a800
void __cdecl DelayTriggerUse(int entity) {
    CEntity* trigger = reinterpret_cast<CEntity*>(entity);
    if (!trigger->nextThinkTime) {
        trigger->nextThinkTime = g_flServer_game_time + trigger->damage;
        trigger->think = FireTriggerRelayTargets;
    }
}

// 0x1011e0b0
void __cdecl HandleLightThink(CEntity* light) {
    light->nextThinkTime = g_flServer_game_time + 0.1;
}
