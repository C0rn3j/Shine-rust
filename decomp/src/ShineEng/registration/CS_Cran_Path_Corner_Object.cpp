#include "../class_metadata.h"
#include "../registration_targets.h"

ShineClassHierarchyNode CS_Cran_Path_Corner_ObjectMetadata::node("CS_Cran_Path_Corner_Object", &CS_Path_Corner_ObjectMetadata::node);

ShineEntityFactory g_sKranPathCornerFactory(CreateRegisteredKranPathCorner, &ServerFactories::registry,
    "kran_path_corner", 59, 0, &CS_Cran_Path_Corner_ObjectMetadata::node);
ShineEntityFactory g_sCranPathCornerFactory(CreateRegisteredCranPathCorner, &ServerFactories::registry,
    "cran_path_corner", 59, 0, &CS_Cran_Path_Corner_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_Cran_Path_Corner_Object)
