#include "../class_metadata.h"
#include "../registration_targets.h"
#include "../mover_types.h"

ShineEntityFactory g_sFuncTrainFactory(CreateRegisteredFuncTrain, &ServerFactories::registry,
    "func_train", Mover::Train, 0, &CS_MGM_Train_ObjectMetadata::node);

ShineClassHierarchyNode CS_MGM_Train_ObjectMetadata::node("CS_MGM_Train_Object", &CS_MovedGeomModel_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_MGM_Train_Object)
