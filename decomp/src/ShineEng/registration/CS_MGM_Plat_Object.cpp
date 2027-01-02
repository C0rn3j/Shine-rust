#include "../class_metadata.h"
#include "../registration_targets.h"
#include "../mover_types.h"

ShineEntityFactory g_sFuncPlatFactory(CreateRegisteredFuncPlat, &ServerFactories::registry,
    "func_plat", Mover::Platform, 0, &CS_MGM_Plat_ObjectMetadata::node);

ShineClassHierarchyNode CS_MGM_Plat_ObjectMetadata::node("CS_MGM_Plat_Object", &CS_MovedGeomModel_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_MGM_Plat_Object)
