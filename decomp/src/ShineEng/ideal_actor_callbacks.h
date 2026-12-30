#ifndef SHINE_ENGINE_IDEAL_ACTOR_CALLBACKS_H
#define SHINE_ENGINE_IDEAL_ACTOR_CALLBACKS_H

#include "ideal_classes.h"
#include "registration_targets.h"

extern "C" {
extern float g_flServer_game_time;
extern CEntity** g_ppServer_entities;
extern unsigned g_aFastSqrtMantissaTable[];
extern unsigned char g_byFastRandIndex;
extern float g_aFastRandTable256[];
int __cdecl GetEntityActiveWeaponIndex(CEntity*);
void __cdecl ApplyRadiusDamageToEntities(CEntity*, CEntity*, float, CEntity*, float, int);
CEntity* __cdecl SortEnemyEntitiesByDistance(float*, CEntity*);
bool __cdecl IsWeaponFireActionName(CIdealObject*);
}

#endif
