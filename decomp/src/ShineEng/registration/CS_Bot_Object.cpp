#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sBotFactory(BotObjectFactory, &ServerFactories::registry,
    "bot", 41, 0, &CS_Bot_ObjectMetadata::node);

ShineClassHierarchyNode CS_Bot_ObjectMetadata::node("CS_Bot_Object", &CS_Entity_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_Bot_Object)
