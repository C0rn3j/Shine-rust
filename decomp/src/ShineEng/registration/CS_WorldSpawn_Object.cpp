#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sWorldspawnFactory(CreateRegisteredWorldspawn, &ServerFactories::registry,
    "worldspawn", 6, 0, &CS_WorldSpawn_ObjectMetadata::node);

ShineClassHierarchyNode CS_WorldSpawn_ObjectMetadata::node("CS_WorldSpawn_Object", &CSObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_WorldSpawn_Object)
