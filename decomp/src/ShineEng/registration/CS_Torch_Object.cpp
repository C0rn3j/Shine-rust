#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sTorchFactory(CreateRegisteredTorch, &ServerFactories::registry,
    "torch", 91, 0, &CS_Torch_ObjectMetadata::node);
ShineEntityFactory g_sLightTorchFactory(CreateRegisteredLightTorch, &ServerFactories::registry,
    "light_torch", 91, 0, &CS_Torch_ObjectMetadata::node);

ShineClassHierarchyNode CS_Torch_ObjectMetadata::node("CS_Torch_Object", &CS_AnyThing_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_Torch_Object)
