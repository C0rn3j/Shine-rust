#include "../class_metadata.h"
#include "../registration_targets.h"

ShineClassHierarchyNode CS_Trigger_ObjectMetadata::node("CS_Trigger_Object", &CS_MovedGeomModel_ObjectMetadata::node);

ShineEntityFactory g_sTeamCpointFactory(CreateRegisteredTeamCpoint, &ServerFactories::registry,
    "team_cpoint", 66, 666, &CS_Trigger_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_Trigger_Object)
