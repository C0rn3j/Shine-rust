#include "ideal_actor_callbacks.h"
#include "item_kinds.h"
#include "ideal_event_types.h"
#include "item_types.h"
#include "bot_movement.h"
#include "entity_client.h"
#include "factories/server_objects.h"
#include "item_defs.h"
#include "waypoint_triggers.h"
#include "waypoint_targets.h"

extern "C" {
extern NetworkCvar g_cvar_w_sonic_shot_size;
extern NetworkCvar g_cvar_pl_jump_speed;
CItemDef* FindItemDefinitionByClassName(char*);
void InitializeBotIdealDefaultStorage(CIdealCircumstance*);
void TryRecordEnemyEventPosition(float*, CIdealCircumstance*, float);
void RecordEnemyOriginSample(float*, CIdealCircumstance*);

static inline bool HasHurtTrigger(CWaypointNode* node) {
    return node->triggerCount && node->triggers[0] && IsHurtTriggerName(node->triggers[0]->className);
}

void AICallback_SlimPolish_Check(CIdealObject* obj, void*, CIdealObject* result) {
    ((CIdealProcedure*)result)->result = 0;
    if (!obj) return;
    CIdealWorld* world = obj->world;
    CEntity* bot = world->owner;
    if (bot->currentWaypoint && ((bot->flags & BotMovement::Grounded) || bot->inWater > 0) &&
        (bot->currentWaypoint->contents & WP_TRIGGER_HURT)) world->actionButtons |= BotMovement::JumpButton;
    if (world->path.direct || world->path.stuck) return;
    int start = world->path.cursor + 1;
    int end = world->path.cursor + 5;
    if (end > world->path.count) end = world->path.count;
    for (int i = start; i < end; ++i) {
        if (i == world->path.cursor) continue;
        if (i >= 64) break;
        CWaypointTargetDescriptor* desc = &world->path.targets[i];
        if ((desc->type != CHANGE_BY_RPOINT && desc->type != CHANGE_BY_ENVPOINT) ||
            (desc->flags & BotMovement::SkipPolish) || !desc->node || !HasHurtTrigger(desc->node)) continue;
        CWaypointNode* prev = world->path.targets[i - 1].node;
        CWaypointNode* current = world->path.targets[i].node;
        int next = i + 1;
        while (world->path.targets[next].node == current) {
            if (++next >= world->path.count) goto skip;
        }
        {
            CWaypointNode* after = world->path.targets[next].node;
            if (!after) continue;
            for (int j = 0; j < prev->neighborCount; ++j) {
                CWaypointNode* bridge = prev->neighbors[j];
                if (HasHurtTrigger(bridge)) continue;
                int count = after->neighborCount;
                for (int k = 0; k < count; ++k) {
                    if (after->neighbors[k] != bridge) continue;
                    while (desc[1].node != after)
                        if (!world->path.RemoveTargetDescriptorAt(i + 1)) break;
                    float random = g_aFastRandTable256[g_byFastRandIndex++];
                    int index = (int)(random * after->envPointCount);
                    if (index >= after->envPointCount) index = 0;
                    // Bind the index here so VC6 recomputes the insertion position.
                    int& currentIndex = i;
                    world->path.InsertTargetDescriptorAt(currentIndex + 1, after, index, 0,
                                                         (int)after->groundObject, CHANGE_BY_RPOINT, 0);
                    break;
                }
            }
        }
    skip:;
    }
}

void AICallback_S_UpdateEnemy(CIdealObject* obj, void* data) {
    IdealEventRecord* event = (IdealEventRecord*)data;
    if (!event) return;
    CEntity* target = event->target;
    if (!target && !event->source) return;
    switch (event->type) {
    case AI_EVT_DAMAGE: case AI_EVT_KILL: case AI_EVT_FIRE:
    case AI_EVT_SOUND_RICOCHET: case AI_EVT_SOUND_LANDING:
    case AI_EVT_RESPAWN: case AI_EVT_SOUND_JUMP: break;
    case AI_EVT_ITEM_ACTION: target = event->source; break;
    default: return;
    }
    if (!target || !target->playerState) return;
    CIdealCircumstance* state = (CIdealCircumstance*)obj->GetCircumstance("C_EnemyState", target);
    if (!state || !state->key) return;
    float last = state->ReadFloat(11);
    float hp;
    int mask, ammo;
    switch (event->type) {
    case AI_EVT_DAMAGE:
        if (!state->lastValue) {
            hp = state->ReadFloat(6);
            if (hp > 0) {
                hp -= event->weight * 1.3;
                if (hp < 2) hp = 2;
                state->WriteFloat(6, hp);
            }
            float time = event->createdAt;
            if (time > last) TryRecordEnemyEventPosition(event->center, state, time);
        } else {
            hp = state->ReadFloat(6);
            if (hp > 0) {
                hp -= event->weight;
                if (hp < 2) hp = 2;
                state->WriteFloat(6, hp);
            }
            RecordEnemyOriginSample(target->origin, state);
        }
        break;
    case AI_EVT_KILL:
        InitializeBotIdealDefaultStorage(state);
        state->WriteFloat(6, 0);
        break;
    case AI_EVT_FIRE:
        if (!state->lastValue) {
            float time = event->createdAt;
            if (time > last) {
                TryRecordEnemyEventPosition(event->center, state, time);
                hp = state->ReadFloat(6);
                if (hp < 2) hp = 2;
                state->WriteFloat(6, hp);
            }
        } else {
            RecordEnemyOriginSample(target->origin, state);
            hp = state->ReadFloat(6);
            if (hp < 2) hp = 2;
            state->WriteFloat(6, hp);
        }
        mask = (short)state->GetStorageWord0(1);
        state->WriteFloat(11, g_flServer_game_time);
        switch (event->subtype) {
        case IdealEvent::FirePistol: state->SetStorageWord1(1, 1); break;
        case IdealEvent::FireMachineGun:
            state->SetStorageWord1(1, 2);
            mask |= 2;
            ammo = (short)state->GetStorageWord1(2) - 1;
            if (ammo < 0) ammo = 0;
            state->SetStorageWord1(2, ammo);
            break;
        case IdealEvent::FireShotgun:
            state->SetStorageWord1(1, 4);
            mask |= 4;
            ammo = (short)state->GetStorageWord0(2) - 1;
            if (ammo < 0) ammo = 0;
            state->SetStorageWord0(2, ammo);
            break;
        case IdealEvent::FireGrenadeLauncher:
            state->SetStorageWord1(1, 8);
            mask |= 8;
            ammo = (short)state->GetStorageWord0(4) - 1;
            if (ammo < 0) ammo = 0;
            state->SetStorageWord0(4, ammo);
            break;
        case IdealEvent::FireRifle:
            state->SetStorageWord1(1, 16);
            mask |= 16;
            ammo = (short)state->GetStorageWord1(4) - 1;
            if (ammo < 0) ammo = 0;
            state->SetStorageWord1(4, ammo);
            break;
        case IdealEvent::FireRocketLauncher:
            state->SetStorageWord1(1, 32);
            mask |= 32;
            ammo = (short)state->GetStorageWord1(5) - 1;
            if (ammo < 0) ammo = 0;
            state->SetStorageWord1(5, ammo);
            break;
        case IdealEvent::FireHyperBlaster:
            state->SetStorageWord1(1, 64);
            mask |= 64;
            ammo = (short)state->GetStorageWord0(3) - 1;
            if (ammo < 0) ammo = 0;
            state->SetStorageWord0(3, ammo);
            break;
        case IdealEvent::FireSupersonic:
            state->SetStorageWord1(1, 256);
            mask |= 256;
            ammo = (short)state->GetStorageWord1(4) - g_cvar_w_sonic_shot_size.numericValue;
            if (ammo < 0) ammo = 0;
            state->SetStorageWord1(4, ammo);
            break;
        case IdealEvent::FireElektra:
            state->SetStorageWord1(1, 128);
            mask |= 128;
            ammo = (short)state->GetStorageWord1(5) - 1;
            if (ammo < 0) ammo = 0;
            state->SetStorageWord1(5, ammo);
            break;
        }
        state->SetStorageWord0(1, mask);
        break;
    case AI_EVT_SOUND_LANDING:
        if (!state->lastValue) {
            float time = event->createdAt;
            if (time > last) TryRecordEnemyEventPosition(event->center, state, time);
        } else RecordEnemyOriginSample(target->origin, state);
        state->points[1][2] = 0;
        break;
    case AI_EVT_ITEM_ACTION: {
        // The weapon mask starts with the stored bits of the event time
        // or the updated health, whichever was written last.
        union { float value; int bits; } sample;

        if (!state->lastValue) {
            sample.value = event->createdAt;
            if (sample.value > last) {
                TryRecordEnemyEventPosition(event->center, state, sample.value);
                sample.value = state->ReadFloat(6);
                if (sample.value < 2) sample.value = 2;
                state->WriteFloat(6, sample.value);
            }
        } else {
            RecordEnemyOriginSample(target->origin, state);
            sample.value = state->ReadFloat(6);
            if (sample.value < 2) sample.value = 2;
            state->WriteFloat(6, sample.value);
        }
        CSBaseItemObject* item = (CSBaseItemObject*)event->target;
        if (!item || (event->targetType != Item::Pickup && event->targetType != Item::GenericFlag)) return;
        int type = item->itemDef->ammoType;
        // The two ammo switches have no default. For unknown ammo types
        // this VC6 build reads the same sample slot as the original.
        switch (item->itemDef->type) {
        case ITEM_WEAPON: {
            mask = sample.bits | (1 << (item->itemDef - g_items));
            state->SetStorageWord0(1, mask);
            CItemDef* def = FindItemDefinitionByClassName(item->itemDef->ammoName);
            if (def) {
                int slot;
                int low = 0;
                switch (def->ammoType) {
                case 0: slot = 2; low = 1; break;
                case 1: low = 0; slot = 5; break;
                case 2: slot = 3; low = 1; break;
                case 3: low = 0; slot = 2; break;
                case 4: slot = 4; low = 1; break;
                case 5: low = 0; slot = 4; break;
                case 6: slot = 5; low = 1; break;
                }
                int ammo;
                if (low) ammo = (short)state->GetStorageWord0(slot);
                else ammo = (short)state->GetStorageWord1(slot);
                ammo += item->itemDef->pickupAmount;
                int cap = item->itemDef->maxQuantity;
                if (ammo > cap) ammo = cap;
                if (low) state->SetStorageWord0(slot, ammo);
                else state->SetStorageWord1(slot, ammo);
            }
            break;
        }
        case ITEM_AMMO: {
            int slot;
            int low = 0;
            switch (type) {
            case 0: slot = 2; low = 1; break;
            case 1: low = 0; slot = 5; break;
            case 2: slot = 3; low = 1; break;
            case 3: low = 0; slot = 2; break;
            case 4: slot = 4; low = 1; break;
            case 5: low = 0; slot = 4; break;
            case 6: slot = 5; low = 1; break;
            }
            int ammo;
            if (low) ammo = (short)state->GetStorageWord0(slot);
            else ammo = (short)state->GetStorageWord1(slot);
            ammo += item->itemDef->pickupAmount;
            int cap = item->itemDef->maxQuantity;
            if (ammo > cap) ammo = cap;
            if (low) state->SetStorageWord0(slot, ammo);
            else state->SetStorageWord1(slot, ammo);
            break;
        }
        case ITEM_HEALTH: {
            float value = state->ReadFloat(6);
            value += item->itemDef->pickupAmount;
            if (value > item->itemDef->maxQuantity) value = item->itemDef->maxQuantity;
            state->WriteFloat(6, value);
            break;
        }
        case ITEM_ARMOR: {
            float value = state->ReadFloat(7);
            value += item->itemDef->pickupAmount;
            if (value > item->itemDef->maxQuantity) value = item->itemDef->maxQuantity;
            state->WriteFloat(7, value);
            break;
        }
        }
        break;
    }
    case AI_EVT_RESPAWN: InitializeBotIdealDefaultStorage(state); break;
    case AI_EVT_SOUND_JUMP:
        if (!state->lastValue) {
            float time = event->createdAt;
            if (time > last) {
                TryRecordEnemyEventPosition(event->center, state, time);
                hp = state->ReadFloat(6);
                if (hp < 2) hp = 2;
                state->WriteFloat(6, hp);
            }
        } else {
            RecordEnemyOriginSample(target->origin, state);
            hp = state->ReadFloat(6);
            if (hp < 2) hp = 2;
            state->WriteFloat(6, hp);
        }
        state->points[1][2] += g_cvar_pl_jump_speed.integerValue;
        break;
    case AI_EVT_DISCONNECT: state->UnlinkAndDestroy(); break;
    }
}
}
