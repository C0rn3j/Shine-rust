#ifndef SHINE_AI_WEAPON_CALLBACKS_H
#define SHINE_AI_WEAPON_CALLBACKS_H

struct CEntity;
struct CIdealObject;
struct CIdealObjective;

// Shared implementations in ideal_actor_callbacks.cpp.
extern "C" {
int __cdecl CheckBotWeaponFireConditions(CIdealObjective*, CEntity*, int ammo, char** reason);
bool __cdecl CheckOrRequestBotWeapon(int weapon, CEntity*, CIdealObject*);
void __cdecl PredictBotProjectileTargetPos(CEntity*, float leadTime, float* out);
}

typedef void __cdecl CombatSelector(CIdealObjective*, int* duelWeapon, int* duelScore,
                                    int* pursuitWeapon, int* pursuitScore, int* evasionWeapon, int* evasionScore);
typedef CombatSelector* WeaponEvaluator;
int __cdecl SelectBotFightingWeapon(CIdealObjective*, WeaponEvaluator);
float __cdecl ScoreWeaponRangeEffectiveness(int weapon, float distance);

#endif
