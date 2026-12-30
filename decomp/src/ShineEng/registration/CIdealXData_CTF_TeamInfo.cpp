#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sCTFTeamInfoFactory(CreateRegisteredIdealXDataCTFTeamInfo, &CIdealExtendedDataMetadata::registry,
    "CTF_TeamInfo", 0, 0, 0);

ShineClassHierarchyNode CIdealXData_CTF_TeamInfoMetadata::node("CIdealXData_CTF_TeamInfo", &CIdealExtendedDataMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CIdealXData_CTF_TeamInfo)
