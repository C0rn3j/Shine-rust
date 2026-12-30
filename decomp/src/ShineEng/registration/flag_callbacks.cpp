#include "../registry.h"
#include "../registration_targets.h"

ShineNamedCallbackNode g_callback_assault_flagtouch(AssaultFlagTouch, "assault_flagtouch");
ShineNamedCallbackNode g_callback_ctf_flagtouch(CtfHandleDroppedFlagTouch, "ctf_flagtouch");
