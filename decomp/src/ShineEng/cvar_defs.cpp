#include "console_variables.h"

// Writable defaults before ConsoleVariableRegister builds the lists.
extern "C" {
extern char g_szEmptyString[];

NetworkCvar g_cvar_hostname = {"hostname", "UNNAMED"};
NetworkCvar g_cvar_net_showObjsEfficiency = {"net_showObjsEfficiency", "0"};
NetworkCvar g_cvar_net_publishmystatus = {"net_publishmystatus", "1"};
NetworkCvar g_cvar_net_crypt = {"net_crypt", "1", 0x888};

NetworkCvar g_cvar_cg_BrassTrail = {"cg_BrassTrail", "1", 0x1000};
NetworkCvar g_cvar_cg_SmokeTrail = {"cg_SmokeTrail", "1", 0x1000};

NetworkCvar g_cvar_cg_ShowEvents = {"cg_ShowEvents", "0"};

NetworkCvar g_cvar_cg_IconItems = {"cg_IconItems", "0", 0x1000};

NetworkCvar g_cvar_cg_MarkTime = {"cg_MarkTime", "200"};
NetworkCvar g_cvar_cg_NoMarks = {"cg_NoMarks", "0"};

NetworkCvar g_cvar_cg_NoStepSounds = {"cg_NoStepSounds", "0", 0x1000};
NetworkCvar g_cvar_cg_ShowInfo = {"cg_ShowInfo", "0", 0x1000};
NetworkCvar g_cvar_cg_NoSound = {"cg_NoSound", "0"};

NetworkCvar g_cvar_cg_NoSplash = {"cg_NoSplash", "0", 0x1000};
NetworkCvar g_cvar_cg_NoShadows = {"cg_NoShadows", "0", 0x1000};

NetworkCvar g_cvar_cg_Blood = {"cg_Blood", "1"};
NetworkCvar g_cvar_cg_Gibs = {"cg_Gibs", "1"};

NetworkCvar g_cvar_cg_NoFootSteps = {"cg_NoFootSteps", "0"};
NetworkCvar g_cvar_cg_ErrorDecay = {"cg_ErrorDecay", "0.1"};
NetworkCvar g_cvar_cg_NoPredict = {"cg_NoPredict", "0"};
NetworkCvar g_cvar_cg_NoPredictItems = {"cg_NoPredictItems", "0", 0x8};

NetworkCvar g_cvar_v_ThirdPerson = {"v_ThirdPerson", "0", 0x1000};
NetworkCvar g_cvar_v_ThirdPersonAngle = {"v_ThirdPersonAngle", "0", 0x1000};
NetworkCvar g_cvar_v_ThirdPersonRange = {"v_ThirdPersonRange", "50", 0x1000};
NetworkCvar g_cvar_v_DrawGun = {"v_DrawGun", "1", 0x1000};
NetworkCvar g_cvar_v_writeavi = {"v_writeavi", "0"};
NetworkCvar g_cvar_v_fov = {"v_fov", "90", 0x1000};
NetworkCvar g_cvar_v_zoomfov = {"v_zoomfov", "22", 0x1000};
NetworkCvar g_cvar_v_Gun_X = {"v_Gun_X", "0", 0x1000};
NetworkCvar g_cvar_v_Gun_Y = {"v_Gun_Y", "0", 0x1000};
NetworkCvar g_cvar_v_Gun_Z = {"v_Gun_Z", "0", 0x1000};
NetworkCvar g_cvar_v_RunPitch = {"v_RunPitch", "0.002", 0x1000};
NetworkCvar g_cvar_v_RunRoll = {"v_RunRoll", "0.005", 0x1000};
NetworkCvar g_cvar_v_BobPitch = {"v_BobPitch", "0.002", 0x1000};
NetworkCvar g_cvar_v_BobRoll = {"v_BobRoll", "0.002", 0x1000};
NetworkCvar g_cvar_v_BobUp = {"v_BobUp", "0.005", 0x1000};
NetworkCvar g_cvar_v_mViewKolbasa_aphases_accel = {"v_mViewKolbasa_aphases_accel", "0.7", 0x1000};
NetworkCvar g_cvar_v_mViewKolbasa_avel_accel = {"v_mViewKolbasa_avel_accel", "4.0", 0x1000};
NetworkCvar g_cvar_v_mViewKolbasa_aconst_deccel = {"v_mViewKolbasa_aconst_deccel", "0.0002", 0x1000};
NetworkCvar g_cvar_v_mViewKolbasa_a_deccel = {"v_mViewKolbasa_a_deccel", "4.95", 0x1000};

NetworkCvar g_cvar_cg_cartridgeCaseTime = {"cg_cartridgeCaseTime", "3.5", 0x1000};

NetworkCvar g_cvar_cl_Name = {"cl_Name", "player", 0x1000};
NetworkCvar g_cvar_cl_Color = {"cl_Color", "0", 0x1000};
NetworkCvar g_cvar_cl_Model = {"cl_Model", "players/soldier", 0x1008};
NetworkCvar g_cvar_cl_AutoSwitch = {"cl_AutoSwitch", "0", 0x1008};
NetworkCvar g_cvar_cl_IdentityTarget = {"cl_IdentityTarget", "1", 0x1000};
NetworkCvar g_cvar_cl_CrosshaireType = {"cl_CrosshaireType", "1", 0x1000};
NetworkCvar g_cvar_cl_CrosshaireSize = {"cl_CrosshaireSize", "0", 0x1000};
NetworkCvar g_cvar_cl_Menu = {"cl_Menu", "0", 0x1008};
NetworkCvar g_cvar_cl_Console = {"cl_Console", "0", 0x1008};
NetworkCvar g_cvar_cl_ShowNet = {"cl_ShowNet", "0"};
NetworkCvar g_cvar_cl_MaxPackets = {"cl_MaxPackets", "30"};
NetworkCvar g_cvar_cl_TimeNudge = {"cl_TimeNudge", "0", 0x1000};
NetworkCvar g_cvar_cl_TimeOut = {"cl_TimeOut", "180", 0x1000};
NetworkCvar g_cvar_cl_PacketDup = {"cl_PacketDup", "1"};
NetworkCvar g_cvar_cl_Stereo_Separation = {"cl_Stereo_Separation", "0"};

NetworkCvar g_cvar_cl_upspeed = {"cl_upspeed", "80", 0x1000};
NetworkCvar g_cvar_cl_forwardspeed = {"cl_forwardspeed", "80", 0x1000};
NetworkCvar g_cvar_cl_backspeed = {"cl_backspeed", "80", 0x1000};
NetworkCvar g_cvar_cl_sidespeed = {"cl_sidespeed", "100", 0x1000};
NetworkCvar g_cvar_cl_alwaysrun = {"cl_alwaysrun", "0", 0x1000};
NetworkCvar g_cvar_cl_movespeedkey = {"cl_movespeedkey", "2.0", 0x1000};
NetworkCvar g_cvar_cl_yawspeed = {"cl_yawspeed", "140", 0x1000};
NetworkCvar g_cvar_cl_pitchspeed = {"cl_pitchspeed", "150", 0x1000};
NetworkCvar g_cvar_cl_anglespeedkey = {"cl_anglespeedkey", "1.5", 0x1000};

NetworkCvar g_cvar_viewsize = {"viewsize", "100", 0x1000};
NetworkCvar g_cvar_fov = {"fov", "90", 0x1000};
NetworkCvar g_cvar_scr_centertime = {"scr_centertime", "10"};
NetworkCvar g_cvar_scr_showpause = {"scr_showpause", "1", 0x1000};
NetworkCvar g_cvar_scr_printspeed = {"scr_printspeed", "8"};
NetworkCvar g_cvar_scr_drawinterface = {"scr_drawinterface", "1", 0x1000};
NetworkCvar g_cvar_scr_printrenderstatus = {"scr_printrenderstatus", "0"};
NetworkCvar g_cvar_scr_drawfps = {"scr_drawfps", "0", 0x1000};
NetworkCvar g_cvar_scr_GraphVelocity = {"scr_GraphVelocity", "0"};
NetworkCvar g_cvar_scr_GraphFrameTime = {"scr_GraphFrameTime", "0"};
NetworkCvar g_cvar_scr_GraphNet = {"scr_GraphNet", "0"};
NetworkCvar g_cvar_scr_GraphNetScale = {"scr_GraphNetScale", "1000"};

NetworkCvar g_cvar_sv_Inactivity = {"sv_Inactivity", "0"};

NetworkCvar g_cvar_sv_GameType = {"sv_GameType", "DM", 0x40};
NetworkCvar g_cvar_sv_RuleProfile = {"sv_RuleProfile", "Custom", 0x40};
NetworkCvar g_cvar_sv_RuleTask = {"sv_RuleTask", "None", 0x40};
NetworkCvar g_cvar_sv_RuleTaskNum = {"sv_RuleTaskNum", "0"};
NetworkCvar g_cvar_sv_RuleModGame = {"sv_RuleModGame", "Arcade", 0x40};
NetworkCvar g_cvar_sv_ScoreBlue = {"sv_ScoreBlue", "0", 0x1244};
NetworkCvar g_cvar_sv_ScoreRed = {"sv_ScoreRed", "0", 0x1244};
NetworkCvar g_cvar_sv_DomStat = {"sv_DomStat", "0", 0x1244};
NetworkCvar g_cvar_sv_DomPoints = {"sv_DomPoints", "0", 0x1244};
NetworkCvar g_cvar_g_friendlyFire = {"g_friendlyFire", "1", 0x1000};
NetworkCvar g_cvar_g_forceRespawn = {"g_forceRespawn", "0", 0x1000};
NetworkCvar g_cvar_g_weaponsStay = {"g_weaponsStay", "0", 0x1000};
NetworkCvar g_cvar_g_fallingDamage = {"g_fallingDamage", "1", 0x1000};
NetworkCvar g_cvar_g_sameMap = {"g_sameMap", "0", 0x1000};
NetworkCvar g_cvar_g_dropableItems = {"g_dropableItems", "1", 0x1000};
NetworkCvar g_cvar_g_allowPowerups = {"g_allowPowerups", "1", 0x1000};

NetworkCvar g_cvar_sv_numplayers = {"sv_numplayers", "2"};
NetworkCvar g_cvar_sv_NoPhysics = {"sv_NoPhysics", "0"};
NetworkCvar g_cvar_sv_maxRate = {"sv_maxRate", "0"};
NetworkCvar g_cvar_sv_timeout = {"sv_timeout", "200"};
NetworkCvar g_cvar_sv_loadtimeout = {"sv_loadtimeout", "300"};
NetworkCvar g_cvar_sv_weaponstay = {"sv_weaponstay", "0"};
NetworkCvar g_cvar_sv_PrecacheModels = {"sv_PrecacheModels", "1"};

NetworkCvar g_cvar_w_blaster_speed = {"w_blaster_speed", "1400", 0, 1.0f};

NetworkCvar g_cvar_w_grenade_damage = {"w_grenade_damage", "120", 0, 1.0f};
NetworkCvar g_cvar_w_grenade_damage_radius = {"w_grenade_damage_radius", "120", 0, 1.0f};
NetworkCvar g_cvar_w_grenade_size = {"w_grenade_size", "8", 0, 1.0f};
NetworkCvar g_cvar_w_grenade_speed = {"w_grenade_speed", "700", 0, 1.0f};
NetworkCvar g_cvar_w_grenade_delay = {"w_grenade_delay", "2.2", 0, 1.0f};

NetworkCvar g_cvar_w_missile_damage = {"w_missile_damage", "90", 0, 1.0f};
NetworkCvar g_cvar_w_missile_damage_radius = {"w_missile_damage_radius", "120", 0, 1.0f};
NetworkCvar g_cvar_w_missile_size = {"w_missile_size", "4", 0, 1.0f};
NetworkCvar g_cvar_w_missile_speed = {"w_missile_speed", "950", 0, 1.0f};

NetworkCvar g_cvar_w_ssonic_speed = {"w_ssonic_speed", "500", 0, 1.0f};

NetworkCvar g_cvar_w_sonicmaxdamage = {"w_sonicmaxdamage", "20"};
NetworkCvar g_cvar_w_sonicinitdamageradius = {"w_sonicinitdamageradius", "256"};
NetworkCvar g_cvar_w_sonicmaxquakeamplitude = {"w_sonicmaxquakeamplitude", "500"};
NetworkCvar g_cvar_w_sonicquakewavelength = {"w_sonicquakewavelength", "256"};
NetworkCvar g_cvar_w_sonicquake_h_waveamplitude = {"w_sonicquake_h_waveamplitude", "0.8"};
NetworkCvar g_cvar_w_sonicpreparebuhhhtime = {"w_sonicpreparebuhhhtime", "0.7"};
NetworkCvar g_cvar_w_sonic_gamma_of_wind = {"w_sonic_gamma_of_wind", "0.95"};
NetworkCvar g_cvar_w_sonic_life_time = {"w_sonic_life_time", "3"};
NetworkCvar g_cvar_w_sonicmaxwindspeed = {"w_sonicmaxwindspeed", "2000"};
NetworkCvar g_cvar_w_sonicmaxshockwavedamage = {"w_sonicmaxshockwavedamage", "150"};
NetworkCvar g_cvar_w_sonicdamagecloudradius = {"w_sonicdamagecloudradius", "160"};
NetworkCvar g_cvar_w_soniccloudmaxdamage = {"w_soniccloudmaxdamage", "50"};
NetworkCvar g_cvar_w_volume_buhh_write_debud_tga = {"w_volume_buhh_write_debud_tga", "0"};

NetworkCvar g_cvar_tct_medipack_power = {"tct_medipack_power", "100", 0, 1.0f};
NetworkCvar g_cvar_tct_medipack_piersing_factor = {"tct_medipack_piersing_factor", "0.1", 0, 1.0f};
NetworkCvar g_cvar_tct_medipack_damage_factor = {"tct_medipack_damage_factor", "0.2", 0, 1.0f};

NetworkCvar g_cvar_DefaultDoorRunSound = {"g_DefaultDoorRunSound", "elevator/fast_platf_go.wav"};
NetworkCvar g_cvar_DefaultDoorStartSound = {"g_DefaultDoorStartSound", "elevator/fast_platf_start.wav"};
NetworkCvar g_cvar_DefaultDoorStopSound = {"g_DefaultDoorStopSound", "elevator/fast_platf_end.wav"};
NetworkCvar g_cvar_DefaultDoorStaiSound = {"g_DefaultDoorStaiSound", g_szEmptyString};
NetworkCvar g_cvar_DefaultDoorBlockSound = {"g_DefaultDoorBlockSound", g_szEmptyString};

NetworkCvar g_cvar_usedefaultMGMsounds = {"g_usedefaultMGMsounds", "1"};

NetworkCvar g_cvar_ai_trace_stats = {"ai_trace_stats", "0"};
NetworkCvar g_cvar_ai_write_bot_log = {"ai_write_bot_log", "0"};
NetworkCvar g_cvar_ai_accuracy_correct = {"ai_accuracy_correct", "0"};
NetworkCvar g_cvar_ai_create_debug_markers = {"ai_create_debug_markers", "0"};
NetworkCvar g_cvar_ai_event_logout = {"ai_event_logout", "1"};
NetworkCvar g_cvar_ai_sentence_logout = {"ai_sentence_logout", "1"};
NetworkCvar g_cvar_ai_objective_logout = {"ai_objective_logout", "1"};
NetworkCvar g_cvar_ai_create_MGM_links = {"ai_create_MGM_links", "0"};
NetworkCvar g_cvar_ai_write_bot_output = {"ai_write_bot_output", "0"};
NetworkCvar g_cvar_ai_write_bot_errors = {"ai_write_bot_errors", "0"};
NetworkCvar g_cvar_ai_ophistory = {"ai_ophistory", "0"};
NetworkCvar g_cvar_ai_fasttrace = {"ai_fasttrace", "1"};

NetworkCvar g_cvar_ai_besttrace = {"ai_besttrace", "1"};

NetworkCvar g_cvar_tct_critical_piersing = {"tct_critical_piersing", "20", 0, 1.0f};
NetworkCvar g_cvar_tct_piersing_damage = {"tct_piersing_damage", "1", 0, 1.0f};
NetworkCvar g_cvar_tct_piersing_factor = {"tct_piersing_factor", "0.03", 0, 1.0f};
NetworkCvar g_cvar_tct_drop_of_blood = {"tct_drop_of_blood", "1", 0, 1.0f};
NetworkCvar g_cvar_tct_self_radius_damage_factor = {"tct_self_radius_damage_factor", "0.5", 0, 1.0f};
NetworkCvar g_cvar_tct_buhhh_kick_factor = {"tct_buhhh_kick_factor", "0.5", 0, 1.0f};
NetworkCvar g_cvar_tct_knockback_factor = {"tct_knockback_factor", "1.0", 0, 1.0f};
NetworkCvar g_cvar_tct_max_organ_damage = {"tct_max_organ_damage", "100", 0, 1.0f};
NetworkCvar g_cvar_tct_max_organ_piersing = {"tct_max_organ_piersing", "100", 0, 1.0f};
NetworkCvar g_cvar_tct_healthitem_in_tactical = {"tct_healthitem_in_tactical", "0", 0, 1.0f};
NetworkCvar g_cvar_bot_damage_factor = {"bot_damage_factor", "1", 0, 1.0f};

NetworkCvar g_cvar_tct_min_leg_damage = {"tct_min_leg_damage", "30", 0, 1.0f};
NetworkCvar g_cvar_tct_max_leg_damage = {"tct_max_leg_damage", "100", 0, 1.0f};
NetworkCvar g_cvar_tct_min_jump_speed = {"tct_min_jump_speed", "120", 0, 1.0f};
NetworkCvar g_cvar_bodyque_time = {"bodyque_time", "10", 0, 1.0f};
NetworkCvar g_cvar_new_game_test = {"new_game_test", "0", 0, 1.0f};

NetworkCvar g_cvar_i_Respawn_Armor = {"i_Respawn_Armor", "20"};
NetworkCvar g_cvar_i_Team_Weapon = {"i_Team_Weapon", "30"};
NetworkCvar g_cvar_i_Respawn_Health = {"i_Respawn_Health", "30"};
NetworkCvar g_cvar_i_Respawn_Ammo = {"i_Respawn_Ammo", "30"};
NetworkCvar g_cvar_i_Respawn_Holdable = {"i_Respawn_Holdable", "60"};
NetworkCvar g_cvar_i_Respawn_Megalealth = {"i_Respawn_Megalealth", "120"};
NetworkCvar g_cvar_i_Respawn_MediPack = {"i_Respawn_MediPack", "30"};
NetworkCvar g_cvar_i_Respawn_PowerUp = {"i_Respawn_PowerUp", "120"};
NetworkCvar g_cvar_i_Respawn_Weapon = {"i_Respawn_Weapon", "30"};
NetworkCvar g_cvar_i_Respawn_RLauncher = {"i_Respawn_RLauncher", "10"};
NetworkCvar g_cvar_i_Respawn_Sonic = {"i_Respawn_Sonic", "90"};

NetworkCvar g_cvar_w_machinegun_damage = {"w_machinegun_damage", "8"};
NetworkCvar g_cvar_w_machinegun_kick = {"w_machinegun_kick", "8"};
NetworkCvar g_cvar_w_machinegun_hspread = {"w_machinegun_hspread", "350"};
NetworkCvar g_cvar_w_machinegun_vspread = {"w_machinegun_vspread", "350"};
NetworkCvar g_cvar_w_shotgun_damage = {"w_shotgun_damage", "6"};
NetworkCvar g_cvar_w_shotgun_kick = {"w_shotgun_kick", "8"};
NetworkCvar g_cvar_w_shotgun_nlead = {"w_shotgun_nlead", "12"};
NetworkCvar g_cvar_w_shotgun_hspread = {"w_shotgun_hspread", "500"};
NetworkCvar g_cvar_w_shotgun_vspread = {"w_shotgun_vspread", "500"};
NetworkCvar g_cvar_w_rifle_damage = {"w_rifle_damage", "65"};
NetworkCvar g_cvar_w_rifle_kick = {"w_rifle_kick", "20"};
NetworkCvar g_cvar_w_rifle_delay = {"w_rifle_delay", "2.12"};
NetworkCvar g_cvar_w_pistol_damage = {"w_pistol_damage", "8"};
NetworkCvar g_cvar_w_pistol_kick = {"w_pistol_kick", "8"};
NetworkCvar g_cvar_w_pistol_hspread = {"w_pistol_hspread", "600"};
NetworkCvar g_cvar_w_pistol_vspread = {"w_pistol_vspread", "600"};
NetworkCvar g_cvar_w_hyperblaster_damage = {"w_hyperblaster_damage", "8"};
NetworkCvar g_cvar_w_hyperblaster_kick = {"w_hyperblaster_kick", "4"};
NetworkCvar g_cvar_w_sonic_shot_size = {"w_sonic_shot_size", "20"};
NetworkCvar g_cvar_w_max_lead_dist = {"w_max_lead_dist", "1800"};
NetworkCvar g_cvar_w_lead_dist_factor = {"w_lead_dist_factor", "2"};
NetworkCvar g_cvar_w_run_spread = {"w_run_spread", "0"};

NetworkCvar g_cvar_pl_jump_speed = {"pl_jump_speed", "300"};
NetworkCvar g_cvar_pl_maxairspeed = {"pl_maxairspeed", "320"};
NetworkCvar g_cvar_pl_maxspeed = {"pl_maxspeed", "320"};

NetworkCvar g_cvar_VirtuSphere = {"VirtuSphere", "0"};
NetworkCvar g_cvar_VirtuSphere_smooth_move = {"VirtuSphere_smooth_move", "1"};
NetworkCvar g_cvar_VirtuSphere_go_forward = {"VirtuSphere_go_forward", "0"};
NetworkCvar g_cvar_pl_Friction = {"pl_Friction", "6", 0x4};
NetworkCvar g_cvar_pl_WaterFriction = {"pl_WaterFriction", "1", 0x4};
NetworkCvar g_cvar_pl_FlightFriction = {"pl_FlightFriction", "3", 0x4};
NetworkCvar g_cvar_pl_StopSpeed = {"pl_StopSpeed", "100", 0x4};
NetworkCvar g_cvar_pl_DuckScale = {"pl_DuckScale", "0.25", 0x4};
NetworkCvar g_cvar_pl_SwimScale = {"pl_SwimScale", "0.5", 0x4};
NetworkCvar g_cvar_pl_WadeScale = {"pl_WadeScale", "0.7", 0x4};
NetworkCvar g_cvar_pl_maxladderspeed = {"pl_maxladderspeed", "250", 0x4};
NetworkCvar g_cvar_pl_maxladder_h_speed = {"pl_maxladder_h_speed", "50", 0x4};
NetworkCvar g_cvar_pl_ladder_h_deccel = {"pl_ladder_h_deccel", "150", 0x4};
NetworkCvar g_cvar_pl_Accelerate = {"pl_Accelerate", "10", 0x4};
NetworkCvar g_cvar_pl_AirAccelerate = {"pl_AirAccelerate", "2", 0x4};
NetworkCvar g_cvar_pl_WaterAccelerate = {"pl_WaterAccelerate", "4", 0x4};
NetworkCvar g_cvar_pl_FlyAccelerate = {"pl_FlyAccelerate", "8", 0x4};
NetworkCvar g_cvar_pl_smooth_move = {"pl_smooth_move", "1", 0x4};
NetworkCvar g_cvar_pl_waterjump_factor = {"pl_waterjump_factor", "0.1"};

NetworkCvar g_cvar_map_noareas = {"map_noareas", "0", 0x1000};

NetworkCvar g_cvar_in_initmouse = {"in_initmouse", "1"};
NetworkCvar g_cvar_m_filter = {"m_filter", "0"};

NetworkCvar g_cvar_in_InitJoystick = {"in_InitJoystick", "1"};
NetworkCvar g_cvar_joy_Name = {"joy_Name", "joystick"};
NetworkCvar g_cvar_joy_Pitch = {"joy_Pitch", "1"};
NetworkCvar g_cvar_joy_Advanced = {"joy_Advanced", "0"};
NetworkCvar g_cvar_joy_advaxisx = {"joy_advaxisx", "0"};
NetworkCvar g_cvar_joy_advaxisy = {"joy_advaxisy", "0"};
NetworkCvar g_cvar_joy_advaxisz = {"joy_advaxisz", "0"};
NetworkCvar g_cvar_joy_advaxisr = {"joy_advaxisr", "0"};
NetworkCvar g_cvar_joy_advaxisu = {"joy_advaxisu", "0"};
NetworkCvar g_cvar_joy_advaxisv = {"joy_advaxisv", "0"};
NetworkCvar g_cvar_joy_ForwardThreshold = {"joy_ForwardThreshold", "0.15"};
NetworkCvar g_cvar_joy_SideThreshold = {"joy_SideThreshold", "0.15"};
NetworkCvar g_cvar_joy_PitchThreshold = {"joy_PitchThreshold", "0.15"};

NetworkCvar g_cvar_joy_ForwardSensitivity = {"joy_ForwardSensitivity", "1.0"};
NetworkCvar g_cvar_joy_SideSensitivity = {"joy_SideSensitivity", "-1.0"};
NetworkCvar g_cvar_joy_PitchSensitivity = {"joy_PitchSensitivity", "1.0"};
NetworkCvar g_cvar_joy_YawSensitivity = {"joy_YawSensitivity", "-1.0"};
NetworkCvar g_cvar_joy_wwhack1 = {"joy_wwhack1", "0"};
NetworkCvar g_cvar_joy_wwhack2 = {"joy_wwhack2", "0"};

NetworkCvar g_cvar_vr_InitTracker = {"vr_InitTracker", "0"};
NetworkCvar g_cvar_vr_WeaponTracker = {"vr_WeaponTracker", "0"};
NetworkCvar g_cvar_vr_tracker_dll_name = {"vr_tracker_dll_name", "Interrack"};
NetworkCvar g_cvar_vr_tracker_server_name = {"vr_tracker_server_name", "InterSrv"};
NetworkCvar g_cvar_vr_tracker_head_port_name = {"vr_tracker_head_port_name", "COM1"};
NetworkCvar g_cvar_vr_tracker_weapon_port_name = {"vr_tracker_weapon_port_name", "COM2"};

NetworkCvar g_cvar_FilterTime = {"FilterTime", "0"};
NetworkCvar g_cvar_Log = {"Log", "0"};
NetworkCvar g_cvar_ShowActivate = {"ShowActivate", "0"};
NetworkCvar g_cvar_ShowTrace = {"ShowTrace", "0"};
NetworkCvar g_cvar_fpu_precision = {"fpu_precision", "1"};
NetworkCvar g_cvar_maxFPS = {"maxFPS", "90"};
NetworkCvar g_cvar_FragLimit = {"FragLimit", "0", 0x4};
NetworkCvar g_cvar_CaptureLimit = {"CaptureLimit", "0", 0x4};
NetworkCvar g_cvar_TimeLimit = {"TimeLimit", "0", 0x4};
NetworkCvar g_cvar_TeamPlay = {"TeamPlay", "0"};
NetworkCvar g_cvar_PointsOfVictory = {"PointsOfVictory", "100", 0x4};
NetworkCvar g_cvar_Rate = {"Rate", "3000", 0x8};
NetworkCvar g_cvar_Snaps = {"Snaps", "20", 0x8};
NetworkCvar g_cvar_NoExit = {"NoExit", "0"};
NetworkCvar g_cvar_Developer = {"Developer", "0"};
NetworkCvar g_cvar_Skill = {"Skill", "1"};
NetworkCvar g_cvar_Pausable = {"Pausable", "1"};
NetworkCvar g_cvar_temp1 = {"temp1", "0"};
NetworkCvar g_cvar_write_orgs = {"write_orgs", "0"};
NetworkCvar g_cvar_Intro_played = {"Intro_played", "0"};

NetworkCvar g_cvar_con_predict = {"con_predict", "2"};
NetworkCvar g_cvar_con_ScreenStatFont = {"con_ScreenStatFont", "0"};
NetworkCvar g_cvar_con_Enable = {"con_Enable", "0"};

NetworkCvar g_cvar_vid_Gamma = {"vid_Gamma", "1.2"};
NetworkCvar g_cvar_vid_XPos = {"vid_XPos", "0"};
NetworkCvar g_cvar_vid_YPos = {"vid_YPos", "0"};
NetworkCvar g_cvar_vid_Width = {"vid_Width", "640"};
NetworkCvar g_cvar_vid_Height = {"vid_Height", "480"};
NetworkCvar g_cvar_vid_ColorDepth = {"vid_ColorDepth", "16"};
NetworkCvar g_cvar_vid_AlphaDepth = {"vid_AlphaDepth", "8", 0x20};
NetworkCvar g_cvar_vid_ZDepth = {"vid_ZDepth", "16", 0x20};
NetworkCvar g_cvar_vid_StencilDepth = {"vid_StencilDepth", "4", 0x20};
NetworkCvar g_cvar_vid_FullScreen = {"vid_FullScreen", "0"};

NetworkCvar g_cvar_sv_ambient_volume = {"sv_ambient_volume", "0.5", 0x10};
}
