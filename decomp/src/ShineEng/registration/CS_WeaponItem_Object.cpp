#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sWeaponPlasmagunFlag13Factory(CreateRegisteredWeaponPlasmagun, &ServerFactories::registry,
    "weapon_plasmagun", 55, 13, &CS_WeaponItem_ObjectMetadata::node);
ShineEntityFactory g_sWeaponSupershotgunFlag24Factory(CreateRegisteredWeaponSupershotgun, &ServerFactories::registry,
    "weapon_supershotgun", 55, 24, &CS_WeaponItem_ObjectMetadata::node);
ShineEntityFactory g_sWeaponLaserCannonFlag19Factory(CreateRegisteredWeaponLaserCannon, &ServerFactories::registry,
    "weapon_laser_cannon", 55, 19, &CS_WeaponItem_ObjectMetadata::node);
ShineEntityFactory g_sWeaponMachinegunFlag17Factory(CreateRegisteredWeaponMachinegun, &ServerFactories::registry,
    "weapon_machinegun", 55, 17, &CS_WeaponItem_ObjectMetadata::node);
ShineEntityFactory g_sWeaponShotgunFlag18Factory(CreateRegisteredWeaponShotgun, &ServerFactories::registry,
    "weapon_shotgun", 55, 18, &CS_WeaponItem_ObjectMetadata::node);
ShineEntityFactory g_sWeaponGrenadelauncherFlag20Factory(CreateRegisteredWeaponGrenadelauncher, &ServerFactories::registry,
    "weapon_grenadelauncher", 55, 20, &CS_WeaponItem_ObjectMetadata::node);
ShineEntityFactory g_sWeaponRocketlauncherFlag22Factory(CreateRegisteredWeaponRocketlauncher, &ServerFactories::registry,
    "weapon_rocketlauncher", 55, 22, &CS_WeaponItem_ObjectMetadata::node);
ShineEntityFactory g_sWeaponRailgunFlag25Factory(CreateRegisteredWeaponRailgun, &ServerFactories::registry,
    "weapon_railgun", 55, 25, &CS_WeaponItem_ObjectMetadata::node);
ShineEntityFactory g_sWeaponHyperblasterFlag14Factory(CreateRegisteredWeaponHyperblaster, &ServerFactories::registry,
    "weapon_hyperblaster", 55, 14, &CS_WeaponItem_ObjectMetadata::node);
ShineEntityFactory g_sWeaponSupersonicFlag15Factory(CreateRegisteredWeaponSupersonic, &ServerFactories::registry,
    "weapon_supersonic", 55, 15, &CS_WeaponItem_ObjectMetadata::node);
ShineEntityFactory g_sWeaponElektraFlag16Factory(CreateRegisteredWeaponElektra, &ServerFactories::registry,
    "weapon_elektra", 55, 16, &CS_WeaponItem_ObjectMetadata::node);

ShineClassHierarchyNode CS_WeaponItem_ObjectMetadata::node("CS_WeaponItem_Object", &CS_BaseItem_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_WeaponItem_Object)
