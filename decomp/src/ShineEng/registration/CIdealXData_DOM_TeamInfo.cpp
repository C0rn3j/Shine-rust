#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sDomTeamInfoFactory(CreateRegisteredIdealXDataDOMTeamInfo, &CIdealExtendedDataMetadata::registry,
    "DOM_TeamInfo", 0, 0, 0);

ShineClassHierarchyNode CIdealXData_DOM_TeamInfoMetadata::node("CIdealXData_DOM_TeamInfo", &CIdealExtendedDataMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CIdealXData_DOM_TeamInfo)
