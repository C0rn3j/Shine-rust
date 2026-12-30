#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sBotSayFactory(CreateRegisteredIdealXDataBotSay, &CIdealExtendedDataMetadata::registry,
    "BotSay", 0, 0, 0);

ShineClassHierarchyNode CIdealXData_BotSayMetadata::node("CIdealXData_BotSay", &CIdealExtendedDataMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CIdealXData_BotSay)
