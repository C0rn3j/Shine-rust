#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sTeleportFactory(CreateRegisteredTeleport, &ServerFactories::registry,
    "teleport", 72, 0, &CS_Teleport_Trigger_ObjectMetadata::node);
ShineEntityFactory g_sMiscTeleporterFactory(CreateRegisteredMiscTeleporter, &ServerFactories::registry,
    "misc_teleporter", 72, 0, &CS_Teleport_Trigger_ObjectMetadata::node);
ShineEntityFactory g_sTeleporterFactory(CreateRegisteredTeleporter, &ServerFactories::registry,
    "teleporter", 72, 0, &CS_Teleport_Trigger_ObjectMetadata::node);

ShineClassHierarchyNode CS_Teleport_Trigger_ObjectMetadata::node("CS_Teleport_Trigger_Object", &CS_Trigger_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_Teleport_Trigger_Object)
