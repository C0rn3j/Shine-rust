#include "../class_metadata.h"
#include "../registration_targets.h"
#include "../box_stack.h"

ShineEntityFactory g_sBoxFactory(CSBoxObjectFactory, &ServerFactories::registry,
    "box", BoxStack::Box, 0, &CS_Box_ObjectMetadata::node);
ShineEntityFactory g_sFuncBoxFactory(CreateFuncBoxRegisteredObject, &ServerFactories::registry,
    "func_box", BoxStack::Box, 0, &CS_Box_ObjectMetadata::node);

ShineClassHierarchyNode CS_Box_ObjectMetadata::node("CS_Box_Object", &CS_AnyThing_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_Box_Object)
