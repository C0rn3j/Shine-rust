#include "../class_metadata.h"
#include "../registration_targets.h"

ShineClassHierarchyNode CS_VolumeBuhh_ObjectMetadata::node("CS_VolumeBuhh_Object", &CS_Buhh_ObjectMetadata::node);

ShineEntityFactory g_sVolumeBuhhFactory(VolumeBuhhObjectFactory, &ServerFactories::registry,
    "VolumeBuhh", 34, 0, &CS_VolumeBuhh_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_VolumeBuhh_Object)
