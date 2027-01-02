#include "../class_metadata.h"
#include "../registration_targets.h"
#include "../item_types.h"

ShineEntityFactory g_sItemHealthSmallFlag1Factory(CreateRegisteredItemHealthSmall, &ServerFactories::registry,
    "item_health_small", Item::Pickup, Item::SmallHealth, &CS_HealthItem_ObjectMetadata::node);
ShineEntityFactory g_sItemHealthFlag2Factory(CreateRegisteredItemHealth, &ServerFactories::registry,
    "item_health", Item::Pickup, Item::Health, &CS_HealthItem_ObjectMetadata::node);
ShineEntityFactory g_sItemHealthLargeFlag3Factory(CreateRegisteredItemHealthLarge, &ServerFactories::registry,
    "item_health_large", Item::Pickup, Item::LargeHealth, &CS_HealthItem_ObjectMetadata::node);
ShineEntityFactory g_sItemHealthMegaFlag4Factory(CreateRegisteredItemHealthMega, &ServerFactories::registry,
    "item_health_mega", Item::Pickup, Item::MegaHealth, &CS_HealthItem_ObjectMetadata::node);

ShineClassHierarchyNode CS_HealthItem_ObjectMetadata::node("CS_HealthItem_Object", &CS_BaseItem_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_HealthItem_Object)
