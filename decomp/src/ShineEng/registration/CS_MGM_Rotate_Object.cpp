#include "../class_metadata.h"
#include "../registration_targets.h"
#include "../mover_types.h"

ShineEntityFactory g_sFuncRotatingFactory(CreateRegisteredFuncRotating, &ServerFactories::registry,
    "func_rotating", Mover::RotatingBrush, 0, &CS_MGM_Rotate_ObjectMetadata::node);

ShineClassHierarchyNode CS_MGM_Rotate_ObjectMetadata::node("CS_MGM_Rotate_Object", &CS_MovedGeomModel_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_MGM_Rotate_Object)
