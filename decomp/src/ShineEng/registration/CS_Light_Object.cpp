#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sLightFactory_104acd28(CreateRegisteredServerLight, &ServerFactories::registry,
    "light", 4, 0, &CS_Light_ObjectMetadata::node);

ShineClassHierarchyNode CS_Light_ObjectMetadata::node("CS_Light_Object", &CSObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_Light_Object)
