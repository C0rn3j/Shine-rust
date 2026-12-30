#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sViewvoiceFactory(CreateRegisteredViewvoice, &ServerFactories::registry,
    "viewvoice", 93, 0, &CS_ViewVoice_ObjectMetadata::node);

ShineClassHierarchyNode CS_ViewVoice_ObjectMetadata::node("CS_ViewVoice_Object", &CSObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_ViewVoice_Object)
