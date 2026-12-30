#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sEnemyPredictFactory(CreateRegisteredIdealXDataEnemyPredict, &CIdealExtendedDataMetadata::registry,
    "EnemyPredict", 0, 0, 0);

ShineClassHierarchyNode CIdealXData_EnemyPredictMetadata::node("CIdealXData_EnemyPredict", &CIdealExtendedDataMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CIdealXData_EnemyPredict)
