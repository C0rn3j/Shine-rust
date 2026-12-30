#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sAcarPathCornerFactory(CreateRegisteredAcarPathCorner, &ServerFactories::registry,
    "acar_path_corner", 63, 0, &CS_AirCar_Path_Corner_ObjectMetadata::node);

ShineClassHierarchyNode CS_AirCar_Path_Corner_ObjectMetadata::node("CS_AirCar_Path_Corner_Object", &CS_Path_Corner_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_AirCar_Path_Corner_Object)
