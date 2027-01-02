#include "../class_metadata.h"
#include "../registration_targets.h"
#include "../item_types.h"

ShineEntityFactory g_sWeaponPlasmagunFlag13Factory(CreateRegisteredWeaponPlasmagun, &ServerFactories::registry,
    "weapon_plasmagun", Item::Pickup, Item::PlasmaGun, &CS_WeaponItem_ObjectMetadata::node);
ShineEntityFactory g_sWeaponSupershotgunFlag24Factory(CreateRegisteredWeaponSupershotgun, &ServerFactories::registry,
    "weapon_supershotgun", Item::Pickup, Item::SuperShotgun, &CS_WeaponItem_ObjectMetadata::node);
ShineEntityFactory g_sWeaponLaserCannonFlag19Factory(CreateRegisteredWeaponLaserCannon, &ServerFactories::registry,
    "weapon_laser_cannon", Item::Pickup, Item::LaserCannon, &CS_WeaponItem_ObjectMetadata::node);
ShineEntityFactory g_sWeaponMachinegunFlag17Factory(CreateRegisteredWeaponMachinegun, &ServerFactories::registry,
    "weapon_machinegun", Item::Pickup, Item::MachineGun, &CS_WeaponItem_ObjectMetadata::node);
ShineEntityFactory g_sWeaponShotgunFlag18Factory(CreateRegisteredWeaponShotgun, &ServerFactories::registry,
    "weapon_shotgun", Item::Pickup, Item::Shotgun, &CS_WeaponItem_ObjectMetadata::node);
ShineEntityFactory g_sWeaponGrenadelauncherFlag20Factory(CreateRegisteredWeaponGrenadelauncher, &ServerFactories::registry,
    "weapon_grenadelauncher", Item::Pickup, Item::GrenadeLauncher, &CS_WeaponItem_ObjectMetadata::node);
ShineEntityFactory g_sWeaponRocketlauncherFlag22Factory(CreateRegisteredWeaponRocketlauncher, &ServerFactories::registry,
    "weapon_rocketlauncher", Item::Pickup, Item::RocketLauncher, &CS_WeaponItem_ObjectMetadata::node);
ShineEntityFactory g_sWeaponRailgunFlag25Factory(CreateRegisteredWeaponRailgun, &ServerFactories::registry,
    "weapon_railgun", Item::Pickup, Item::Railgun, &CS_WeaponItem_ObjectMetadata::node);
ShineEntityFactory g_sWeaponHyperblasterFlag14Factory(CreateRegisteredWeaponHyperblaster, &ServerFactories::registry,
    "weapon_hyperblaster", Item::Pickup, Item::HyperBlaster, &CS_WeaponItem_ObjectMetadata::node);
ShineEntityFactory g_sWeaponSupersonicFlag15Factory(CreateRegisteredWeaponSupersonic, &ServerFactories::registry,
    "weapon_supersonic", Item::Pickup, Item::Supersonic, &CS_WeaponItem_ObjectMetadata::node);
ShineEntityFactory g_sWeaponElektraFlag16Factory(CreateRegisteredWeaponElektra, &ServerFactories::registry,
    "weapon_elektra", Item::Pickup, Item::Elektra, &CS_WeaponItem_ObjectMetadata::node);

ShineClassHierarchyNode CS_WeaponItem_ObjectMetadata::node("CS_WeaponItem_Object", &CS_BaseItem_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_WeaponItem_Object)
