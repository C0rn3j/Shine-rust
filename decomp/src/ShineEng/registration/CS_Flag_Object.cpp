#include "../class_metadata.h"
#include "../registration_targets.h"

ShineClassHierarchyNode CS_Flag_ObjectMetadata::node("CS_Flag_Object", &CS_BaseItem_ObjectMetadata::node);

ShineEntityFactory g_sFlagFactory(FlagItemObjectFactory, &ServerFactories::registry,
    "flag", 56, 0, &CS_Flag_ObjectMetadata::node);
ShineEntityFactory g_sTeamCtfRedflagFlag34Factory(CreateRegisteredTeamCtfRedFlag, &ServerFactories::registry,
    "team_ctf_redflag", 55, 34, &CS_Flag_ObjectMetadata::node);
ShineEntityFactory g_sTeamCtfBlueflagFlag35Factory(CreateRegisteredTeamCtfBlueFlag, &ServerFactories::registry,
    "team_ctf_blueflag", 55, 35, &CS_Flag_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_Flag_Object)
