#include "../class_metadata.h"
#include "../registration_targets.h"
#include "../box_stack.h"

ShineEntityFactory g_sBoxStackFactory(CreateRegisteredBoxStack, &ServerFactories::registry,
    "box_stack", BoxStack::Stack, 0, &CS_BoxStack_ObjectMetadata::node);

ShineClassHierarchyNode CS_BoxStack_ObjectMetadata::node("CS_BoxStack_Object", &CS_Service_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_BoxStack_Object)
