#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sSonicSellFactory(CreateSSonicSellRegisteredObject, &ServerFactories::registry,
    "SSonic_Sell", 16, 0, &CS_SSonic_Sell_ObjectMetadata::node);

ShineClassHierarchyNode CS_SSonic_Sell_ObjectMetadata::node("CS_SSonic_Sell_Object", &CS_Blaster_Sell_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_SSonic_Sell_Object)
