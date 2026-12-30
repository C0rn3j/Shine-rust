#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sMissileFactory(CreateMissileRegisteredObject, &ServerFactories::registry,
    "missile", 11, 0, &CS_Missile_ObjectMetadata::node);

ShineClassHierarchyNode CS_Missile_ObjectMetadata::node("CS_Missile_Object", &CS_Base_Sell_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_Missile_Object)
