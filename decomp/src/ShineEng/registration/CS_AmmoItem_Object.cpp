#include "../class_metadata.h"
#include "../registration_targets.h"
#include "../item_types.h"

ShineEntityFactory g_sAmmoBulletsFlag5Factory(CreateRegisteredAmmoBullets, &ServerFactories::registry,
    "ammo_bullets", Item::Pickup, Item::Bullets, &CS_AmmoItem_ObjectMetadata::node);
ShineEntityFactory g_sAmmoShellsFlag6Factory(CreateRegisteredAmmoShells, &ServerFactories::registry,
    "ammo_shells", Item::Pickup, Item::Shells, &CS_AmmoItem_ObjectMetadata::node);
ShineEntityFactory g_sAmmoRocketsFlag7Factory(CreateRegisteredAmmoRockets, &ServerFactories::registry,
    "ammo_rockets", Item::Pickup, Item::Rockets, &CS_AmmoItem_ObjectMetadata::node);
ShineEntityFactory g_sAmmoGrenadesFlag8Factory(CreateRegisteredAmmoGrenades, &ServerFactories::registry,
    "ammo_grenades", Item::Pickup, Item::Grenades, &CS_AmmoItem_ObjectMetadata::node);
ShineEntityFactory g_sAmmoCellsFlag9Factory(CreateRegisteredAmmoCells, &ServerFactories::registry,
    "ammo_cells", Item::Pickup, Item::Cells, &CS_AmmoItem_ObjectMetadata::node);
ShineEntityFactory g_sAmmoSlugsFlag10Factory(CreateRegisteredAmmoSlugs, &ServerFactories::registry,
    "ammo_slugs", Item::Pickup, Item::Slugs, &CS_AmmoItem_ObjectMetadata::node);
ShineEntityFactory g_sAmmoElektraFlag11Factory(CreateRegisteredAmmoElektra, &ServerFactories::registry,
    "ammo_elektra", Item::Pickup, Item::ElektraAmmo, &CS_AmmoItem_ObjectMetadata::node);

ShineClassHierarchyNode CS_AmmoItem_ObjectMetadata::node("CS_AmmoItem_Object", &CS_BaseItem_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_AmmoItem_Object)
