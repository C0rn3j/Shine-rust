#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sItemArmorCombatFlag29Factory(CreateRegisteredItemArmorCombat, &ServerFactories::registry,
    "item_armor_combat", 55, 29, &CS_ArmorItem_ObjectMetadata::node);
ShineEntityFactory g_sItemArmorBodyFlag30Factory(CreateRegisteredItemArmorBody, &ServerFactories::registry,
    "item_armor_body", 55, 30, &CS_ArmorItem_ObjectMetadata::node);

ShineClassHierarchyNode CS_ArmorItem_ObjectMetadata::node("CS_ArmorItem_Object", &CS_BaseItem_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_ArmorItem_Object)
