#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sTargetSpeakerFactory(CreateRegisteredTargetSpeaker, &ServerFactories::registry,
    "target_speaker", 27, 0, &CS_Target_Speaker_ObjectMetadata::node);

ShineClassHierarchyNode CS_Target_Speaker_ObjectMetadata::node("CS_Target_Speaker_Object", &CS_Service_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_Target_Speaker_Object)
