#ifndef SHINE_ENGINE_AI_WEAPON_HELPERS_H
#define SHINE_ENGINE_AI_WEAPON_HELPERS_H

#include "ideal_actor_callbacks.h"
#include "ai_weapon_callbacks.h"

bool __cdecl CheckEntityNeedsItemOrAmmo(int itemType, CEntity* bot);
bool __cdecl CheckBotEvasionStrafePosClear(CEntity* bot, float* dir);
CWaypointNode* __cdecl GetBotItemSlotStorageDword(int slot, CIdealObject* state);
void __cdecl RecordBotItemSlotStorageEntry(CWaypointNode* node, CIdealObject* state);

// Original evaluator used by the weapon selector.
void __cdecl EvaluateBotFightingWeaponScores(CIdealObjective*, int*, int*, int*, int*, int*, int*);

#endif
