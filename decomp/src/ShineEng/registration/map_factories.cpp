#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sPlayerStartFactory(EntityFactory_player_start, &ServerFactories::registry,
    "player_start", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sInfoPlayerStartFactory(EntityFactory_info_player_start, &ServerFactories::registry,
    "info_player_start", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sInfoPlayerIntermissionFactory(EntityFactory_info_player_intermission, &ServerFactories::registry,
    "info_player_intermission", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sInfoPlayerStart2Factory(EntityFactory_info_player_start2, &ServerFactories::registry,
    "info_player_start2", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sInfoPlayerDeathmatchFactory(EntityFactory_info_player_deathmatch, &ServerFactories::registry,
    "info_player_deathmatch", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sInfoPlayerTeam1Factory(EntityFactory_info_player_team1, &ServerFactories::registry,
    "info_player_team1", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sInfoPlayerTeam2Factory(EntityFactory_info_player_team2, &ServerFactories::registry,
    "info_player_team2", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sPlayerStart1Factory(EntityFactory_player_start1, &ServerFactories::registry,
    "player_start1", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sPlayerStart2Factory(EntityFactory_player_start2, &ServerFactories::registry,
    "player_start2", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sPlayerStart3Factory(EntityFactory_player_start3, &ServerFactories::registry,
    "player_start3", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sPlayerStart4Factory(EntityFactory_player_start4, &ServerFactories::registry,
    "player_start4", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sPlayerStart5Factory(EntityFactory_player_start5, &ServerFactories::registry,
    "player_start5", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sPlayerStart6Factory(EntityFactory_player_start6, &ServerFactories::registry,
    "player_start6", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sPlayerStart7Factory(EntityFactory_player_start7, &ServerFactories::registry,
    "player_start7", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sLightFactory(EntityFactory_light, &ServerFactories::registry,
    "light", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sPlanetFactory(EntityFactory_planet, &ServerFactories::registry,
    "planet", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sPathCornerFactory(EntityFactory_path_corner, &ServerFactories::registry,
    "path_corner", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sTriggerMultipleFactory(EntityFactory_trigger_multiple, &ServerFactories::registry,
    "trigger_multiple", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sModelFactory(EntityFactory_model, &ServerFactories::registry,
    "model", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sMotModelFactory(EntityFactory_mot_model, &ServerFactories::registry,
    "mot_model", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sTriggerOnceFactory(EntityFactory_trigger_once, &ServerFactories::registry,
    "trigger_once", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sTriggerRelayFactory(EntityFactory_trigger_relay, &ServerFactories::registry,
    "trigger_relay", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sTriggerHurtFactory(EntityFactory_trigger_hurt, &ServerFactories::registry,
    "trigger_hurt", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sTriggerDelayFactory(EntityFactory_trigger_delay, &ServerFactories::registry,
    "trigger_delay", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sTargetPortalFactory(EntityFactory_target_portal, &ServerFactories::registry,
    "target_portal", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sFuncPortalFactory(EntityFactory_func_portal, &ServerFactories::registry,
    "func_portal", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sClientEffectFactory(EntityFactory_client_effect, &ServerFactories::registry,
    "client_effect", 0, 0, &CSObjectMetadata::node);
ShineEntityFactory g_sMapEffectFactory(EntityFactory_map_effect, &ServerFactories::registry,
    "map_effect", 0, 0, &CSObjectMetadata::node);
