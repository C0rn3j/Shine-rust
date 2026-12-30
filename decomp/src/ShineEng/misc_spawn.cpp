#include "startup.h"
#include "server_services.h"
#include "world_collision.h"
#include "registration_targets.h"

extern "C" {
extern float g_flServer_game_time;
void __cdecl ServerSetAndBroadcastIndexedString(int, char*);
CEntity* __cdecl FindNextEntityByStringField(CEntity*, int, char*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);

void Spawn_worldspawn(CEntity* ent) {
    ent->movementType = 7;
    ent->solidType = 4;
    ent->removedOrInvalid = 0;
    ent->modelIndex = (unsigned char)g_worldCollision.bsp->index;
}

void SpawnMapEffectEntity(CEntity* ent) {
    ent->removedOrInvalid = 1;
}

void ToggleTargetIndexedStringState(CEntity* ent) {
    if (ent->spawnFlags & 1) {
        ServerSetAndBroadcastIndexedString(ent->lightStyle, "|1|");
        ent->spawnFlags &= ~1;
    } else {
        ServerSetAndBroadcastIndexedString(ent->lightStyle, "|0|");
        ent->spawnFlags |= 1;
    }
}

void Spawn_light(CEntity* ent) {
    if (!ent->lightStyle && !ent->target) {
        ent->removedOrInvalid = 1;
        return;
    }
    if (ent->lightStyle >= 32) {
        ent->use = (void (__cdecl*)(CEntity*, CEntity*, CEntity*))ToggleTargetIndexedStringState;
        if (ent->spawnFlags & 1)
            ServerSetAndBroadcastIndexedString(ent->lightStyle, "|0|");
        else
            ServerSetAndBroadcastIndexedString(ent->lightStyle, "|1|");
    }
}

void SpawnEffectorEntity(CEntity* ent) {
    if (!ent->clefName) {
        ent->ServerDestroyIndexedObject();
        return;
    }
    g_serverServices.ServerPrecacheEffector(ent->clefName, 2);
    ent->clefIndex = g_serverServices.ServerFindPrecachedEffectorIndex(ent->clefName);
    if (ent->spawnFlags & 1)
        ent->renderEffects |= 0x40;
    else
        ent->renderEffects |= 0x80;
    ent->serverFlags = 0x20;
    ent->tempEventType = 9;
}

void SpawnWallGibModelEntity(CEntity* ent) {
    ent->angularVelocity[0] = 0;
    ent->angularVelocity[1] = 0;
    ent->angularVelocity[2] = 0;
    ent->angles[0] = 0;
    ent->angles[2] = 0;
    ent->movementType = 7;
    ent->angles[1] = 45;
    ent->solidType = 4;
    ent->ServerObjectSetModelByName(ent->model);
    ent->LinkToWorld();
}

void SpawnMiscModelEntity(CEntity* ent) {
    ent->solidType = 3;
    ent->flags |= 0x4000;
    if (ent->spawnFlags & 1)
        ent->renderEffects |= 0x1000000;
    if (ent->spawnFlags & 2)
        ent->angles[2] += 90.0f;
    ent->ServerObjectSetModelByName(ent->model);
    ent->mins[0] = -20;
    ent->mins[1] = -20;
    ent->mins[2] = 0;
    ent->maxs[0] = 20;
    ent->maxs[1] = 20;
    ent->maxs[2] = 55;
    ent->LinkToWorld();
}

void SpawnMiscEffectorEntity(CEntity* ent) {
    if (!ent->clefName) {
        ent->ServerDestroyIndexedObject();
        return;
    }
    g_serverServices.ServerPrecacheEffector(ent->clefName, 2);
    ent->clefIndex = g_serverServices.ServerFindPrecachedEffectorIndex(ent->clefName);
    ent->solidType = 3;
    if (ent->spawnFlags & 1)
        ent->renderEffects |= 0x100000;
    ent->LinkToWorld();
    ent->tempEventType = 9;
}

void Spawn_target_portal(CEntity* ent) {
    ent->serverFlags |= 1;
}

void ResolveTargetPortalDestination(CEntity* ent) {
    if (!ent->targetName)
        return;
    CEntity* target = FindNextEntityByStringField(0, 0x90, ent->targetName);
    if (!target || _stricmp(target->className, "target_portal"))
        return;
    ent->origin2[0] = target->origin[0];
    ent->origin2[1] = target->origin[1];
    ent->origin2[2] = target->origin[2];
    for (int i = 0; i < 3; ++i) {
        if (ent->origin2[i] < 0)
            ent->origin2[i] = (float)(int)(ent->origin2[i] - 0.5f);
        else
            ent->origin2[i] = (float)(int)(ent->origin2[i] + 0.5f);
    }
    ent->portalAngles[0] = target->angles[0];
    ent->portalAngles[1] = target->angles[1];
    ent->portalAngles[2] = target->angles[2];
}

void SpawnMiscPortalEntity(CEntity* ent) {
    ent->renderEffects |= 0x20;
    ent->nextThinkTime = g_flServer_game_time + 0.1;
    ent->think = ResolveTargetPortalDestination;
    ent->ServerObjectSetModelByName(ent->model);
    ent->LinkToWorld();
}
}
