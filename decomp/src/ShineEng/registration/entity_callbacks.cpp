#include "../registry.h"
#include "../registration_targets.h"

ShineNamedCallbackNode g_callback_PlayerExplode(CommitPlayerEntityRespawnState, "PlayerExplode");
ShineNamedCallbackNode g_callback_PlayerDie(PlayerDie, "PlayerDie");
ShineNamedCallbackNode g_callback_BodyQueTouch(CorpseTouch, "BodyQueTouch");
ShineNamedCallbackNode g_callback_BodyQueThink(CorpseThink, "BodyQueThink");
ShineNamedCallbackNode g_callback_BodyQueDie(SpawnPlayerCorpseAndResetModel, "BodyQueDie");
ShineNamedCallbackNode g_callback_Player_think(PlayerThink, "Player_think");
ShineNamedCallbackNode g_callback_path_corner_touch(PathCornerCallback_10119ec0, "path_corner_touch");
ShineNamedCallbackNode g_callback_InitTrigger(EnableTriggerTouchAndModel, "InitTrigger");
ShineNamedCallbackNode g_callback_multi_wait(ClearEntityNextThinkTime, "multi_wait");
ShineNamedCallbackNode g_callback_FreeThink(MarkEntityState39cActive, "FreeThink");
ShineNamedCallbackNode g_callback_multi_trigger(ActivateTriggerRelayOrMessage, "multi_trigger");
ShineNamedCallbackNode g_callback_Use_Multi(UseTriggerRelayOrMessage, "Use_Multi");
ShineNamedCallbackNode g_callback_Touch_Multi(TouchTriggerMultipleByPlayer, "Touch_Multi");
ShineNamedCallbackNode g_callback_trigger_enable(EnableTriggerRelayThink, "trigger_enable");
ShineNamedCallbackNode g_callback_trigger_relay_use(UseTriggerTargetEntities, "trigger_relay_use");
ShineNamedCallbackNode g_callback_hurt_use(ToggleEntitySolidVisibility, "hurt_use");
ShineNamedCallbackNode g_callback_hurt_touch(TouchTriggerHurtEntity, "hurt_touch");
ShineNamedCallbackNode g_callback_delay_think(FireTriggerRelayTargets, "delay_think");
ShineNamedCallbackNode g_callback_delay_use(DelayTriggerUse, "delay_use");
ShineNamedCallbackNode g_callback_LightThink(HandleLightThink, "LightThink");
ShineNamedCallbackNode g_callback_light_use(ToggleTargetIndexedStringState, "light_use");
ShineNamedCallbackNode g_callback_portal_think(ResolveTargetPortalDestination, "portal_think");
