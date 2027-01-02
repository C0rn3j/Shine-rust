#include "../class_metadata.h"
#include "../registration_targets.h"
#include "../mover_types.h"

ShineEntityFactory g_sFuncCranFactory(CreateRegisteredFuncCran, &ServerFactories::registry,
    "func_cran", Mover::Crane, 0, &CS_MGM_Cran_ObjectMetadata::node);
ShineEntityFactory g_sFuncKranFactory(CreateRegisteredFuncKran, &ServerFactories::registry,
    "func_kran", Mover::Crane, 0, &CS_MGM_Cran_ObjectMetadata::node);

ShineClassHierarchyNode CS_MGM_Cran_ObjectMetadata::node("CS_MGM_Cran_Object", &CS_MovedGeomModel_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_MGM_Cran_Object)
