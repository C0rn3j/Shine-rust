#include "../class_metadata.h"
#include "../registration_targets.h"
#include "../mover_types.h"

ShineEntityFactory g_sFuncButtonFactory(CreateRegisteredFuncButton, &ServerFactories::registry,
    "func_button", Mover::Button, 0, &CS_MGM_Button_ObjectMetadata::node);

ShineClassHierarchyNode CS_MGM_Button_ObjectMetadata::node("CS_MGM_Button_Object", &CS_MovedGeomModel_ObjectMetadata::node);

ShineNamedCallbackNode g_callback_button_use(ButtonUseCallback, "button_use");
ShineNamedCallbackNode g_callback_button_touch(ButtonTouchCallback, "button_touch");
ShineNamedCallbackNode g_callback_button_killed(ButtonKilledCallback, "button_killed");

DEFINE_HIERARCHY_ACCESSORS(CS_MGM_Button_Object)
