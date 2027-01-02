#include "../class_metadata.h"
#include "../registration_targets.h"
#include "../item_types.h"

ShineClassHierarchyNode CS_Flag_ObjectMetadata::node("CS_Flag_Object", &CS_BaseItem_ObjectMetadata::node);

ShineEntityFactory g_sFlagFactory(FlagItemObjectFactory, &ServerFactories::registry,
    "flag", Item::GenericFlag, 0, &CS_Flag_ObjectMetadata::node);
ShineEntityFactory g_sTeamCtfRedflagFlag34Factory(CreateRegisteredTeamCtfRedFlag, &ServerFactories::registry,
    "team_ctf_redflag", Item::Pickup, Item::RedFlag, &CS_Flag_ObjectMetadata::node);
ShineEntityFactory g_sTeamCtfBlueflagFlag35Factory(CreateRegisteredTeamCtfBlueFlag, &ServerFactories::registry,
    "team_ctf_blueflag", Item::Pickup, Item::BlueFlag, &CS_Flag_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_Flag_Object)
