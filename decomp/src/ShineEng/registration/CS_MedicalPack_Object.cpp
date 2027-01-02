#include "../class_metadata.h"
#include "../registration_targets.h"
#include "../item_types.h"

ShineEntityFactory g_sItemMedipackFactory(CreateRegisteredItemMedipack, &ServerFactories::registry,
    "item_medipack", Item::Pickup, Item::MedicalPack, &CS_MedicalPack_ObjectMetadata::node);
ShineEntityFactory g_sItemHealthMegaFactory(CreateMedicalPackRegisteredItemHealthMega, &ServerFactories::registry,
    "item_health_mega", Item::Pickup, Item::MedicalPack, &CS_MedicalPack_ObjectMetadata::node);

ShineClassHierarchyNode CS_MedicalPack_ObjectMetadata::node("CS_MedicalPack_Object", &CS_HealthItem_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_MedicalPack_Object)
