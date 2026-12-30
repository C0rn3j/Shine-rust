#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sASSTeamInfoFactory(CreateRegisteredIdealXDataASSTeamInfo, &CIdealExtendedDataMetadata::registry,
    "ASS_TeamInfo", 0, 0, 0);

ShineClassHierarchyNode CIdealXData_ASS_TeamInfoMetadata::node("CIdealXData_ASS_TeamInfo", &CIdealExtendedDataMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CIdealXData_ASS_TeamInfo)
