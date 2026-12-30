#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sAcarLandingFactory(CreateRegisteredAcarLanding, &ServerFactories::registry,
    "acar_landing", 64, 0, &CS_AirCar_Landing_ObjectMetadata::node);

ShineClassHierarchyNode CS_AirCar_Landing_ObjectMetadata::node("CS_AirCar_Landing_Object", &CS_AirCar_Path_Corner_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_AirCar_Landing_Object)
