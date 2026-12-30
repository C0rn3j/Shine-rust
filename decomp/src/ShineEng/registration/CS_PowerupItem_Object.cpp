#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sItemFatalityFlag31Factory(CreateRegisteredItemFatality, &ServerFactories::registry,
    "item_fatality", 55, 31, &CS_PowerupItem_ObjectMetadata::node);
ShineEntityFactory g_sItemBoomerangFlag32Factory(CreateRegisteredItemBoomerang, &ServerFactories::registry,
    "item_boomerang", 55, 32, &CS_PowerupItem_ObjectMetadata::node);
ShineEntityFactory g_sItemProtectorFlag33Factory(CreateRegisteredItemProtector, &ServerFactories::registry,
    "item_protector", 55, 33, &CS_PowerupItem_ObjectMetadata::node);

ShineClassHierarchyNode CS_PowerupItem_ObjectMetadata::node("CS_PowerupItem_Object", &CS_BaseItem_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_PowerupItem_Object)
