#ifndef SHINE_ENGINE_ITEM_TYPES_H
#define SHINE_ENGINE_ITEM_TYPES_H

namespace Item {
    enum EntityType { Pickup = 55, GenericFlag = 56 };

    // Factory spawnParam values, independent of inventory and powerup indices.
    // The medical pack factory also registers item_health_mega with parameter 0.
    enum SpawnParam {
        MedicalPack = 0, SmallHealth = 1, Health = 2, LargeHealth = 3, MegaHealth = 4,
        Bullets = 5, Shells = 6, Rockets = 7, Grenades = 8, Cells = 9, Slugs = 10, ElektraAmmo = 11,
        PlasmaGun = 13, HyperBlaster = 14, Supersonic = 15, Elektra = 16,
        MachineGun = 17, Shotgun = 18, LaserCannon = 19, GrenadeLauncher = 20,
        RocketLauncher = 22, SuperShotgun = 24, Railgun = 25,
        CombatArmor = 29, BodyArmor = 30, Fatality = 31, Boomerang = 32, Protector = 33,
        RedFlag = 34, BlueFlag = 35
    };
}

#endif
