#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sBlasterSellFactory(CreateBlasterSellRegisteredObject, &ServerFactories::registry,
    "Blaster_Sell", 15, 0, &CS_Blaster_Sell_ObjectMetadata::node);

ShineClassHierarchyNode CS_Blaster_Sell_ObjectMetadata::node("CS_Blaster_Sell_Object", &CS_Base_Sell_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_Blaster_Sell_Object)
