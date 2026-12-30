#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sFuncWallFactory(CreateRegisteredFuncWall, &ServerFactories::registry,
    "func_wall", 87, 0, &CS_MGM_Wall_ObjectMetadata::node);

ShineClassHierarchyNode CS_MGM_Wall_ObjectMetadata::node("CS_MGM_Wall_Object", &CS_MovedGeomModel_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_MGM_Wall_Object)
