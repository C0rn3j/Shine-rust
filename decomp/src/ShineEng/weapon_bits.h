#ifndef SHINE_ENGINE_WEAPON_BITS_H
#define SHINE_ENGINE_WEAPON_BITS_H

#include "weapon_ids.h"

namespace WeaponBit {
    enum Mask {
        Pistol = 1 << WEAPON_PISTOL,
        MachineGun = 1 << WEAPON_MACHINEGUN,
        Shotgun = 1 << WEAPON_SHOTGUN,
        GrenadeLauncher = 1 << WEAPON_GRENADE_LAUNCHER,
        Rifle = 1 << WEAPON_RIFLE,
        RocketLauncher = 1 << WEAPON_ROCKET_LAUNCHER,
        HyperBlaster = 1 << WEAPON_HYPERBLASTER,
        Elektra = 1 << WEAPON_ELEKTRA,
        Supersonic = 1 << WEAPON_SUPERSONIC,
        CellWeapons = HyperBlaster | Supersonic
    };
}

#endif
