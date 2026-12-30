#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sMiscTeleporterDestFactory(CreateRegisteredMiscTeleporterDest, &ServerFactories::registry,
    "misc_teleporter_dest", 75, 0, &CS_Teleporter_Dest_ObjectMetadata::node);

ShineClassHierarchyNode CS_Teleporter_Dest_ObjectMetadata::node("CS_Teleporter_Dest_Object", &CS_Service_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_Teleporter_Dest_Object)
