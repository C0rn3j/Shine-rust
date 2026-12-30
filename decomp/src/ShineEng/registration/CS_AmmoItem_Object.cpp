#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sAmmoBulletsFlag5Factory(CreateRegisteredAmmoBullets, &ServerFactories::registry,
    "ammo_bullets", 55, 5, &CS_AmmoItem_ObjectMetadata::node);
ShineEntityFactory g_sAmmoShellsFlag6Factory(CreateRegisteredAmmoShells, &ServerFactories::registry,
    "ammo_shells", 55, 6, &CS_AmmoItem_ObjectMetadata::node);
ShineEntityFactory g_sAmmoRocketsFlag7Factory(CreateRegisteredAmmoRockets, &ServerFactories::registry,
    "ammo_rockets", 55, 7, &CS_AmmoItem_ObjectMetadata::node);
ShineEntityFactory g_sAmmoGrenadesFlag8Factory(CreateRegisteredAmmoGrenades, &ServerFactories::registry,
    "ammo_grenades", 55, 8, &CS_AmmoItem_ObjectMetadata::node);
ShineEntityFactory g_sAmmoCellsFlag9Factory(CreateRegisteredAmmoCells, &ServerFactories::registry,
    "ammo_cells", 55, 9, &CS_AmmoItem_ObjectMetadata::node);
ShineEntityFactory g_sAmmoSlugsFlag10Factory(CreateRegisteredAmmoSlugs, &ServerFactories::registry,
    "ammo_slugs", 55, 10, &CS_AmmoItem_ObjectMetadata::node);
ShineEntityFactory g_sAmmoElektraFlag11Factory(CreateRegisteredAmmoElektra, &ServerFactories::registry,
    "ammo_elektra", 55, 11, &CS_AmmoItem_ObjectMetadata::node);

ShineClassHierarchyNode CS_AmmoItem_ObjectMetadata::node("CS_AmmoItem_Object", &CS_BaseItem_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_AmmoItem_Object)
