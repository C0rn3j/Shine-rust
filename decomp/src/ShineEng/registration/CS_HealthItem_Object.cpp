#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sItemHealthSmallFlag1Factory(CreateRegisteredItemHealthSmall, &ServerFactories::registry,
    "item_health_small", 55, 1, &CS_HealthItem_ObjectMetadata::node);
ShineEntityFactory g_sItemHealthFlag2Factory(CreateRegisteredItemHealth, &ServerFactories::registry,
    "item_health", 55, 2, &CS_HealthItem_ObjectMetadata::node);
ShineEntityFactory g_sItemHealthLargeFlag3Factory(CreateRegisteredItemHealthLarge, &ServerFactories::registry,
    "item_health_large", 55, 3, &CS_HealthItem_ObjectMetadata::node);
ShineEntityFactory g_sItemHealthMegaFlag4Factory(CreateRegisteredItemHealthMega, &ServerFactories::registry,
    "item_health_mega", 55, 4, &CS_HealthItem_ObjectMetadata::node);

ShineClassHierarchyNode CS_HealthItem_ObjectMetadata::node("CS_HealthItem_Object", &CS_BaseItem_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_HealthItem_Object)
