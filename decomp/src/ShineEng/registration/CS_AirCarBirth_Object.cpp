#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sAirCarBirthFactory(CreateRegisteredAirCarBirth, &ServerFactories::registry,
    "air_car_birth", 62, 0, &CS_AirCarBirth_ObjectMetadata::node);

ShineClassHierarchyNode CS_AirCarBirth_ObjectMetadata::node("CS_AirCarBirth_Object", &CS_Service_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_AirCarBirth_Object)
