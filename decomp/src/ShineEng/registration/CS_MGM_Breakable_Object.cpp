#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sFuncBreakableFactory(CreateRegisteredFuncBreakable, &ServerFactories::registry,
    "func_breakable", 88, 0, &CS_MGM_Breakable_ObjectMetadata::node);
ShineEntityFactory g_sFuncExplosiveFactory(CreateRegisteredFuncExplosive, &ServerFactories::registry,
    "func_explosive", 88, 0, &CS_MGM_Breakable_ObjectMetadata::node);

ShineClassHierarchyNode CS_MGM_Breakable_ObjectMetadata::node("CS_MGM_Breakable_Object", &CS_MGM_Wall_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_MGM_Breakable_Object)
