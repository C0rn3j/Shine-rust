#ifndef SHINE_ENGINE_BOT_PICKUP_VALUES_H
#define SHINE_ENGINE_BOT_PICKUP_VALUES_H

#include "bot_inventory.h"

static inline void ScoreBasicWeapon(float& score, const CPlayerState* ps, WeaponBit::Mask weapon,
                                    Ammo::Slot slot, int missingBonus, int ammoGoal) {
    if (HasWeaponAndAmmo(ps, WeaponBit::HyperBlaster, Ammo::Cells, 40)) score += 10;
    else if (HasWeaponAndAmmo(ps, WeaponBit::GrenadeLauncher, Ammo::Grenades, 5)) score += 10;
    else if (HasWeaponAndAmmo(ps, WeaponBit::RocketLauncher, Ammo::Rockets, 5)) score += 10;
    else if (!(ps->stats[Stat::WeaponMask] & weapon)) score += missingBonus;
    else score += ammoGoal - ps->ammo[slot];
}

static inline void ScoreMachineGunPickup(float& score, const CPlayerState* ps, int cellThreshold) {
    if (HasWeaponAndAmmo(ps, WeaponBit::HyperBlaster, Ammo::Cells, cellThreshold)) score -= 10;
    else if (HasWeaponAndAmmo(ps, WeaponBit::GrenadeLauncher, Ammo::Grenades, 10)) score -= 20;
    else if (HasWeaponAndAmmo(ps, WeaponBit::RocketLauncher, Ammo::Rockets, 5)) score -= 10;
    if (!(ps->stats[Stat::WeaponMask] & WeaponBit::MachineGun)) score += 110;
    score += 100 - ps->ammo[Ammo::Bullets];
    if (!(ps->stats[Stat::WeaponMask] & WeaponBit::Rifle)) score += 30;
}

// Profiles differ only while automatic healing is already active.
static inline void ScoreMedicalPack(float& score, const CPlayerState* ps, float health,
                                    int activeLimit = 75, int activeTarget = 80, int activePenalty = 100) {
    if (!ps->autoHealActive) {
        score = 1500;
        if (health < 75) score += (80 - health) * 15;
    } else if (health < activeLimit)
        score = (activeTarget - health) * 15 + 700;
    else
        score = -activePenalty;
}

#endif
