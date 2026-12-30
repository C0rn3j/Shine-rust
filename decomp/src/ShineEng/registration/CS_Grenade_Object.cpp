#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sGrenadeFactory(CreateGrenadeRegisteredObject, &ServerFactories::registry,
    "grenade", 12, 0, &CS_Grenade_ObjectMetadata::node);

ShineClassHierarchyNode CS_Grenade_ObjectMetadata::node("CS_Grenade_Object", &CS_Missile_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_Grenade_Object)
