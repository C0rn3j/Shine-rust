#include "animation_defs.h"

struct CCObject;
struct CEntity;

extern "C" {
void SPI_jnmInit();
void ClientOnWeaponHolsterAnimComplete(CCObject*);
void ClientOnWeaponDrawAnimComplete(CCObject*);
void ClientAdvanceTorsoAimYawAndClearBones(CCObject*);
void ClientOnStepAroundLegsAnimComplete(CCObject*);
void ClientStartStandingLegAnimation(CCObject*);
void ClientStartStandingLegAnimationIfAllowed(CCObject*);
void ClientOnRunningLegsStartComplete(CCObject*);
void ClientCheckStopRunningLegsAnim(CCObject*);
void ClientOnWalkingLegsStartComplete(CCObject*);
void ClientCheckStopWalkingLegsAnim(CCObject*);
void ClientOnWalkBackLegsStartComplete(CCObject*);
void ClientOnJumpingLegsStartComplete(CCObject*);
void ClientStartStandingWeaponAnimation(CCObject*);
void ClientStartRunningWeaponAnimationReset(CCObject*);
void HandleClientFiringFrameEvent(CCObject*);
void ClientStartWeaponFireAnimationReset(CCObject*);
void ClientUpdateDeathCameraAngles(CCObject*);
void ClientOnDeathAnimComplete(CCObject*);
void OnPlayerWeaponHolsterAnimComplete(CEntity*);
void OnPlayerWeaponSwitchAnimComplete(CEntity*);
void UpdatePlayerTorsoYawAndBoneHooks(CEntity*);
void OnServerStepAroundLegsAnimComplete(CEntity*);
void OnServerRunningLegsStartComplete(CEntity*);
void CheckServerStopRunningLegsAnim(CEntity*);
void OnServerWalkingLegsStartComplete(CEntity*);
void CheckServerStopWalkingLegsAnim(CEntity*);
void OnServerWalkBackLegsStartComplete(CEntity*);
void SetPlayerIdleLegsAnimation(CEntity*);
void PlayPlayerStandingLegsAnim(CEntity*);
void OnServerJumpingLegsStartComplete(CEntity*);
void PlayPlayerStandingWeaponAnim(CEntity*);
void PlayPlayerRunningWeaponAnimResetWaist(CEntity*);
void HandleServerFiringFrameEvent(CEntity*);
void PlayPlayerWeaponFireAnimation(CEntity*);
void SetEntityDeadFlagCompleted(CEntity*);
void PlayWeaponChangeSoundAndClearPending(CEntity*);
void PlayMachineGunIdleAnim(CEntity*);
void FireWeaponMachineGunThunk(CEntity*);
void OnMachineGunReadyEvent(CEntity*);
void PlayMachineGunIdleAndReady(CEntity*);
void StartMachineGunFireLoopAnim(CEntity*);
void FireWeaponGrenadeLauncher(CEntity*);
void PlayGrenadeLauncherIdleAnim(CEntity*);
void PlayGrenadePostFireReloadAnim(CEntity*);
void PlayGrenadeLauncherIdleAndReady(CEntity*);
void PlayShotgunIdleAnim(CEntity*);
void FireWeaponShotgun(CEntity*);
void OnShotgunFireComplete(CEntity*);
void OnShotgunReloadComplete(CEntity*);
void PlayRifleIdleAnim(CEntity*);
void PlayRifleIdleAndReady(CEntity*);
void OnRifleFireComplete(CEntity*);
void FireWeaponRifle(CEntity*);
void PlayRocketLauncherIdleAnim(CEntity*);
void PlayRocketLauncherIdleAndReady(CEntity*);
void OnRocketLauncherReadyEvent(CEntity*);
void FireWeaponRocketLauncher(CEntity*);
void PlayPistolIdleAnim(CEntity*);
void FireWeaponPistol(CEntity*);
void PlayPistolIdleAndReady(CEntity*);
void PlayHyperblasterIdleAnim(CEntity*);
void HandleHyperblasterFireFrameEvent(CEntity*);
void StartHyperblasterSpinAndLoopSound(CEntity*);
void PlaySupersonicIdleAndHum(CEntity*);
void OnSonicFlySoundEvent(CEntity*);
void OnSonicFinishFireAnim(CEntity*);
void FireWeaponSupersonic(CEntity*);
void OnElektraStartLoopAnim(CEntity*);
void OnElektraFinishStopAnim(CEntity*);
void OnElektraFinishSwitchAnim(CEntity*);
void FireWeaponElektraTick(CEntity*);

// Client third-person animations.
CClientAnimDescriptor g_sAnimDesc_CL3P_Switch_Pistol_Holster =
    {"switching_pistol", 0, 9, -1, -1, 0, 0x21, ClientOnWeaponHolsterAnimComplete, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Switch_Pistol_Draw =
    {"switching_pistol", 9, 20, -1, -1, 0, 0x21, ClientOnWeaponDrawAnimComplete, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Switch_MachineGun_Holster =
    {"switching_machinegun", 0, 30, -1, -1, 0, 0x21, ClientOnWeaponHolsterAnimComplete, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Switch_MachineGun_Draw =
    {"switching_machinegun", 30, 61, -1, -1, 0, 0x21, ClientOnWeaponDrawAnimComplete, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Switch_Shotgun_Holster =
    {"switching_shotgun2", 0, 17, -1, -1, 0, 0x21, ClientOnWeaponHolsterAnimComplete, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Switch_Shotgun_Draw =
    {"switching_shotgun2", 16, 35, -1, -1, 0, 0x21, ClientOnWeaponDrawAnimComplete, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Switch_GLauncher_Holster =
    {"switching_glauncher", 0, 35, -1, -1, 0, 0x21, ClientOnWeaponHolsterAnimComplete, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Switch_GLauncher_Draw =
    {"switching_glauncher", 35, 66, -1, -1, 0, 0x21, ClientOnWeaponDrawAnimComplete, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Switch_Rifle_Holster =
    {"switching_rifle", 0, 35, -1, -1, 0, 0x21, ClientOnWeaponHolsterAnimComplete, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Switch_Rifle_Draw =
    {"switching_rifle", 35, 71, -1, -1, 0, 0x21, ClientOnWeaponDrawAnimComplete, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Switch_RLauncher_Holster =
    {"switching_rlauncher", 0, 20, -1, -1, 0, 0x21, ClientOnWeaponHolsterAnimComplete, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Switch_RLauncher_Draw =
    {"switching_rlauncher", 20, 40, -1, -1, 0, 0x21, ClientOnWeaponDrawAnimComplete, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Switch_Hyperblaster_Holster =
    {"switching_blaster", 0, 40, -1, -1, 0, 0x21, ClientOnWeaponHolsterAnimComplete, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Switch_Hyperblaster_Draw =
    {"switching_blaster", 41, 81, -1, -1, 0, 0x21, ClientOnWeaponDrawAnimComplete, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Switch_Sonic_Holster =
    {"switching_sonic", 0, 26, -1, -1, 0, 0x21, ClientOnWeaponHolsterAnimComplete, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Switch_Sonic_Draw =
    {"switching_sonic", 26, 61, -1, -1, 0, 0x21, ClientOnWeaponDrawAnimComplete, 2};
CSmdActionFrameEvent g_aAnimEvents_CL3P_StepAround_Legs[] = {
    {0, 38, 0, ClientAdvanceTorsoAimYawAndClearBones},
    {-1, 0, 0, 0},
};
CClientAnimDescriptor g_sAnimDesc_CL3P_StepAroundRight_Legs =
    {"steparoundright3_legs", 0, 31, -1, -1, g_aAnimEvents_CL3P_StepAround_Legs, 0x1, ClientOnStepAroundLegsAnimComplete, 1};
CClientAnimDescriptor g_sAnimDesc_CL3P_StepAroundLeft_Legs =
    {"steparoundleft3_legs", 0, 31, -1, -1, g_aAnimEvents_CL3P_StepAround_Legs, 0x1, ClientOnStepAroundLegsAnimComplete, 1};
CClientAnimDescriptor g_sAnimDesc_CL3P_Staying_Legs_Transition =
    {"staying_legs", 0, 10, -1, -1, 0, 0x41, ClientStartStandingLegAnimationIfAllowed, 1};
CClientAnimDescriptor g_sAnimDesc_CL3P_Staying_Legs_Loop =
    {"staying_legs", 0, 41, 0, 41, 0, 0x1001, 0, 1};
CClientAnimDescriptor g_sAnimDesc_CL3P_Running_Legs_Transition =
    {"running_legs", 0, 10, -1, -1, 0, 0x241, ClientOnRunningLegsStartComplete, 3};
CSmdActionFrameEvent g_aAnimEvents_CL3P_Running_Legs[] = {
    {0, 30, 0, ClientCheckStopRunningLegsAnim},
    {-1, 0, 0, 0},
};
CClientAnimDescriptor g_sAnimDesc_CL3P_Running_Legs_Loop =
    {"running_legs", 10, 30, 0, 30, g_aAnimEvents_CL3P_Running_Legs, 0x201, 0, 1};
CClientAnimDescriptor g_sAnimDesc_CL3P_Walking_Legs_Transition =
    {"walking_legs", 5, 15, -1, -1, 0, 0x141, ClientOnWalkingLegsStartComplete, 3};
CSmdActionFrameEvent g_aAnimEvents_CL3P_Walking_Legs[] = {
    {0, 40, 0, ClientCheckStopWalkingLegsAnim},
    {-1, 0, 0, 0},
};
CClientAnimDescriptor g_sAnimDesc_CL3P_Walking_Legs_Loop =
    {"walking_legs", 15, 40, 0, 40, g_aAnimEvents_CL3P_Walking_Legs, 0x101, 0, 1};
CClientAnimDescriptor g_sAnimDesc_CL3P_WalkBack_Legs_Transition =
    {"walkback_legs", 0, 5, -1, -1, 0, 0x141, ClientOnWalkBackLegsStartComplete, 3};
CClientAnimDescriptor g_sAnimDesc_CL3P_WalkBack_Legs_Loop =
    {"walkback_legs", 5, 43, 0, 40, g_aAnimEvents_CL3P_Walking_Legs, 0x101, 0, 1};
CClientAnimDescriptor g_sAnimDesc_CL3P_Jumping_Legs_Transition =
    {"jumping_legs", 5, 10, -1, -1, 0, 0x40, ClientOnJumpingLegsStartComplete, 3};
CClientAnimDescriptor g_sAnimDesc_CL3P_Jumping_Legs_Main =
    {"jumping_legs", 10, 35, -1, -1, 0, 0x1, ClientStartStandingLegAnimation, 1};
CClientAnimDescriptor g_sAnimDesc_CL3P_Swimming_Legs =
    {"swim_3_baked_45grade", 0, 31, -1, -1, 0, 0x1, ClientStartStandingLegAnimation, 1};
CClientAnimDescriptor g_sAnimDesc_CL3P_Staying_Pistol_Transition =
    {"staying_pistol", 0, 5, -1, -1, 0, 0x41, ClientStartStandingWeaponAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Staying_MachineGun_Transition =
    {"staying_machinegun3", 0, 5, -1, -1, 0, 0x41, ClientStartStandingWeaponAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Staying_Shotgun_Transition =
    {"staying_shotgun2", 0, 5, -1, -1, 0, 0x41, ClientStartStandingWeaponAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Staying_GLauncher_Transition =
    {"staying_glauncher", 0, 5, -1, -1, 0, 0x41, ClientStartStandingWeaponAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Staying_Rifle_Transition =
    {"staying_rifle", 0, 5, -1, -1, 0, 0x41, ClientStartStandingWeaponAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Staying_RLauncher_Transition =
    {"staying_rlauncher", 0, 5, -1, -1, 0, 0x41, ClientStartStandingWeaponAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Staying_Hyperblaster_Transition =
    {"staying_blaster", 0, 5, -1, -1, 0, 0x41, ClientStartStandingWeaponAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Staying_Sonic_Transition =
    {"staying_sonic", 0, 5, -1, -1, 0, 0x41, ClientStartStandingWeaponAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Staying_Pistol_Loop =
    {"staying_pistol", 0, 5, -1, -1, 0, 0x21, ClientStartStandingWeaponAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Staying_MachineGun_Loop =
    {"staying_machinegun3", 0, 41, -1, -1, 0, 0x21, ClientStartStandingWeaponAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Staying_Shotgun_Loop =
    {"staying_shotgun2", 0, 10, -1, -1, 0, 0x21, ClientStartStandingWeaponAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Staying_GLauncher_Loop =
    {"staying_glauncher", 0, 41, -1, -1, 0, 0x21, ClientStartStandingWeaponAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Staying_Rifle_Loop =
    {"staying_rifle", 0, 11, -1, -1, 0, 0x21, ClientStartStandingWeaponAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Staying_RLauncher_Loop =
    {"staying_rlauncher", 0, 40, -1, -1, 0, 0x21, ClientStartStandingWeaponAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Staying_Hyperblaster_Loop =
    {"staying_blaster", 0, 11, -1, -1, 0, 0x21, ClientStartStandingWeaponAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Staying_Sonic_Loop =
    {"staying_sonic", 0, 11, -1, -1, 0, 0x21, ClientStartStandingWeaponAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Running_Pistol_Transition =
    {"running_pistol2", 0, 20, -1, -1, 0, 0x41, ClientStartRunningWeaponAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Running_MachineGun_Transition =
    {"running_machinegun", 20, 30, -1, -1, 0, 0x41, ClientStartRunningWeaponAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Running_Shotgun_Transition =
    {"running_shotgun2", 20, 30, -1, -1, 0, 0x41, ClientStartRunningWeaponAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Running_GLauncher_Transition =
    {"running_glauncher", 20, 30, -1, -1, 0, 0x41, ClientStartRunningWeaponAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Running_Rifle_Transition =
    {"running_rifle", 20, 30, -1, -1, 0, 0x41, ClientStartRunningWeaponAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Running_RLauncher_Transition =
    {"running_rlauncher", 20, 30, -1, -1, 0, 0x41, ClientStartRunningWeaponAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Running_Hyperblaster_Transition =
    {"running_blaster", 20, 30, -1, -1, 0, 0x41, ClientStartRunningWeaponAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Running_Sonic_Transition =
    {"running_sonic", 20, 30, -1, -1, 0, 0x41, ClientStartRunningWeaponAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Running_Pistol_Loop =
    {"running_pistol2", 0, 20, -1, -1, 0, 0x21, ClientStartRunningWeaponAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Running_MachineGun_Loop =
    {"running_machinegun", 0, 30, -1, -1, 0, 0x21, ClientStartRunningWeaponAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Running_Shotgun_Loop =
    {"running_shotgun2", 0, 30, -1, -1, 0, 0x21, ClientStartRunningWeaponAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Running_GLauncher_Loop =
    {"running_glauncher", 0, 30, -1, -1, 0, 0x21, ClientStartRunningWeaponAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Running_Rifle_Loop =
    {"running_rifle", 0, 30, -1, -1, 0, 0x21, ClientStartRunningWeaponAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Running_RLauncher_Loop =
    {"running_rlauncher", 0, 30, -1, -1, 0, 0x21, ClientStartRunningWeaponAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Running_Hyperblaster_Loop =
    {"running_blaster", 0, 30, -1, -1, 0, 0x21, ClientStartRunningWeaponAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Running_Sonic_Loop =
    {"running_sonic", 0, 30, -1, -1, 0, 0x21, ClientStartRunningWeaponAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Firing_Pistol_Transition =
    {"firing_pistol", 0, 1, -1, -1, 0, 0x40041, ClientStartWeaponFireAnimationReset, 4};
CClientAnimDescriptor g_sAnimDesc_CL3P_Firing_MachineGun_Transition =
    {"firing_machinegun", 0, 5, -1, -1, 0, 0x40041, ClientStartWeaponFireAnimationReset, 4};
CClientAnimDescriptor g_sAnimDesc_CL3P_Firing_Shotgun_Transition =
    {"firing_shotgun2", 0, 1, -1, -1, 0, 0x40041, ClientStartWeaponFireAnimationReset, 4};
CClientAnimDescriptor g_sAnimDesc_CL3P_Firing_GLauncher_Transition =
    {"firing_glauncher", 0, 5, -1, -1, 0, 0x40041, ClientStartWeaponFireAnimationReset, 4};
CClientAnimDescriptor g_sAnimDesc_CL3P_Firing_Rifle_Transition =
    {"firing_rifle", 0, 5, -1, -1, 0, 0x40041, ClientStartWeaponFireAnimationReset, 4};
CClientAnimDescriptor g_sAnimDesc_CL3P_Firing_RLauncher_Transition =
    {"firing_rlauncher", 0, 4, -1, -1, 0, 0x40041, ClientStartWeaponFireAnimationReset, 4};
CClientAnimDescriptor g_sAnimDesc_CL3P_Firing_Hyperblaster_Transition =
    {"firing_blaster", 0, 5, -1, -1, 0, 0x40041, ClientStartWeaponFireAnimationReset, 4};
CClientAnimDescriptor g_sAnimDesc_CL3P_Firing_Sonic_Transition =
    {"firing_sonic", 0, 5, -1, -1, 0, 0x40041, ClientStartWeaponFireAnimationReset, 4};
CSmdActionFrameEvent g_aAnimEvents_CL3P_Firing_Weapon[] = {
    {0, 26, 0, HandleClientFiringFrameEvent},
    {-1, 0, 0, 0},
};
CClientAnimDescriptor g_sAnimDesc_CL3P_Firing_Pistol_Loop =
    {"firing_pistol", 0, 5, -1, -1, g_aAnimEvents_CL3P_Firing_Weapon, 0x40021, ClientStartWeaponFireAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Firing_MachineGun_Loop =
    {"firing_machinegun", 0, 26, -1, -1, g_aAnimEvents_CL3P_Firing_Weapon, 0x40021, ClientStartWeaponFireAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Firing_Shotgun_Loop =
    {"firing_shotgun2", 0, 10, -1, -1, g_aAnimEvents_CL3P_Firing_Weapon, 0x40021, ClientStartWeaponFireAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Firing_GLauncher_Loop =
    {"firing_glauncher", 0, 41, -1, -1, g_aAnimEvents_CL3P_Firing_Weapon, 0x40021, ClientStartWeaponFireAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Firing_Rifle_Loop =
    {"firing_rifle", 0, 16, -1, -1, g_aAnimEvents_CL3P_Firing_Weapon, 0x40021, ClientStartWeaponFireAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Firing_RLauncher_Loop =
    {"firing_rlauncher", 0, 15, -1, -1, g_aAnimEvents_CL3P_Firing_Weapon, 0x40021, ClientStartWeaponFireAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Firing_Hyperblaster_Loop =
    {"firing_blaster", 0, 4, -1, -1, g_aAnimEvents_CL3P_Firing_Weapon, 0x40021, ClientStartWeaponFireAnimationReset, 2};
CClientAnimDescriptor g_sAnimDesc_CL3P_Firing_Sonic_Loop =
    {"firing_sonic", 0, 21, -1, -1, g_aAnimEvents_CL3P_Firing_Weapon, 0x40021, ClientStartWeaponFireAnimationReset, 2};
CSmdActionFrameEvent g_aAnimEvents_CL3P_Player_Death[] = {
    {0, 20, 0, ClientUpdateDeathCameraAngles},
    {-1, 0, 0, 0},
};
CClientAnimDescriptor g_aClient_player_death_anim_descriptors[] = {
    {"death_head_hit", 0, 61, -1, -1, g_aAnimEvents_CL3P_Player_Death, 0x4001, ClientOnDeathAnimComplete, 1},
    {"death_abdomen_hit", 0, 61, -1, -1, g_aAnimEvents_CL3P_Player_Death, 0x4001, ClientOnDeathAnimComplete, 1},
    {"back_death1", 0, 41, -1, -1, g_aAnimEvents_CL3P_Player_Death, 0x4001, ClientOnDeathAnimComplete, 1},
    {"blow_jump_back", 0, 41, -1, -1, g_aAnimEvents_CL3P_Player_Death, 0x4001, ClientOnDeathAnimComplete, 1},
    {"blow_jump_front2", 0, 41, -1, -1, g_aAnimEvents_CL3P_Player_Death, 0x4001, ClientOnDeathAnimComplete, 1},
    {"twist_death4", 0, 34, -1, -1, g_aAnimEvents_CL3P_Player_Death, 0x4001, ClientOnDeathAnimComplete, 1},
};
CClientAnimDescriptor g_aClient_corpse_death_anim_descriptors[] = {
    {"death_head_hit", 61, 61, -1, -1, g_aAnimEvents_CL3P_Player_Death, 0x4001, ClientOnDeathAnimComplete, 1},
    {"death_abdomen_hit", 61, 61, -1, -1, g_aAnimEvents_CL3P_Player_Death, 0x4001, ClientOnDeathAnimComplete, 1},
    {"back_death1", 41, 41, -1, -1, g_aAnimEvents_CL3P_Player_Death, 0x4001, ClientOnDeathAnimComplete, 1},
    {"blow_jump_back", 41, 41, -1, -1, g_aAnimEvents_CL3P_Player_Death, 0x4001, ClientOnDeathAnimComplete, 1},
    {"blow_jump_front2", 41, 41, -1, -1, g_aAnimEvents_CL3P_Player_Death, 0x4001, ClientOnDeathAnimComplete, 1},
    {"twist_death4", 34, 34, -1, -1, g_aAnimEvents_CL3P_Player_Death, 0x4001, ClientOnDeathAnimComplete, 1},
};

// Server third-person animations.
CClientAnimDescriptor g_sAnimDesc_SV3P_Switch_Pistol_Holster =
    {"switching_pistol", 0, 16, -1, -1, 0, 0x21, OnPlayerWeaponHolsterAnimComplete, 0};
CClientAnimDescriptor g_sAnimDesc_SV3P_Switch_Pistol_Draw =
    {"switching_pistol", 16, 35, -1, -1, 0, 0x21, OnPlayerWeaponSwitchAnimComplete, 0};
CClientAnimDescriptor g_sAnimDesc_SV3P_Switch_MachineGun_Holster =
    {"switching_machinegun", 0, 30, -1, -1, 0, 0x21, OnPlayerWeaponHolsterAnimComplete, 0};
CClientAnimDescriptor g_sAnimDesc_SV3P_Switch_MachineGun_Draw =
    {"switching_machinegun", 30, 61, -1, -1, 0, 0x21, OnPlayerWeaponSwitchAnimComplete, 0};
CClientAnimDescriptor g_sAnimDesc_SV3P_Switch_Shotgun_Holster =
    {"switching_shotgun2", 0, 17, -1, -1, 0, 0x21, OnPlayerWeaponHolsterAnimComplete, 0};
CClientAnimDescriptor g_sAnimDesc_SV3P_Switch_Shotgun_Draw =
    {"switching_shotgun2", 16, 35, -1, -1, 0, 0x21, OnPlayerWeaponSwitchAnimComplete, 0};
CClientAnimDescriptor g_sAnimDesc_SV3P_Switch_GLauncher_Holster =
    {"switching_glauncher", 0, 35, -1, -1, 0, 0x21, OnPlayerWeaponHolsterAnimComplete, 0};
CClientAnimDescriptor g_sAnimDesc_SV3P_Switch_GLauncher_Draw =
    {"switching_glauncher", 35, 66, -1, -1, 0, 0x21, OnPlayerWeaponSwitchAnimComplete, 0};
CClientAnimDescriptor g_sAnimDesc_SV3P_Switch_Rifle_Holster =
    {"switching_rifle", 0, 35, -1, -1, 0, 0x21, OnPlayerWeaponHolsterAnimComplete, 0};
CClientAnimDescriptor g_sAnimDesc_SV3P_Switch_Rifle_Draw =
    {"switching_rifle", 35, 71, -1, -1, 0, 0x21, OnPlayerWeaponSwitchAnimComplete, 0};
CClientAnimDescriptor g_sAnimDesc_SV3P_Switch_RLauncher_Holster =
    {"switching_rlauncher", 0, 20, -1, -1, 0, 0x21, OnPlayerWeaponHolsterAnimComplete, 0};
CClientAnimDescriptor g_sAnimDesc_SV3P_Switch_RLauncher_Draw =
    {"switching_rlauncher", 20, 40, -1, -1, 0, 0x21, OnPlayerWeaponSwitchAnimComplete, 0};
CClientAnimDescriptor g_sAnimDesc_SV3P_Switch_Hyperblaster_Holster =
    {"switching_blaster", 0, 40, -1, -1, 0, 0x21, OnPlayerWeaponHolsterAnimComplete, 0};
CClientAnimDescriptor g_sAnimDesc_SV3P_Switch_Hyperblaster_Draw =
    {"switching_blaster", 41, 81, -1, -1, 0, 0x21, OnPlayerWeaponSwitchAnimComplete, 0};
CClientAnimDescriptor g_sAnimDesc_SV3P_Switch_Sonic_Holster =
    {"switching_sonic", 0, 26, -1, -1, 0, 0x21, OnPlayerWeaponHolsterAnimComplete, 0};
CClientAnimDescriptor g_sAnimDesc_SV3P_Switch_Sonic_Draw =
    {"switching_sonic", 26, 61, -1, -1, 0, 0x21, OnPlayerWeaponSwitchAnimComplete, 0};
CSmdActionFrameEvent g_aAnimEvents_SV3P_StepAround_Legs[] = {
    {0, 38, 0, UpdatePlayerTorsoYawAndBoneHooks},
    {-1, 0, 0, 0},
};
CClientAnimDescriptor g_sAnimDesc_SV3P_StepAroundRight_Legs =
    {"steparoundright3_legs", 0, 31, -1, -1, g_aAnimEvents_SV3P_StepAround_Legs, 0x1, OnServerStepAroundLegsAnimComplete, 0};
CClientAnimDescriptor g_sAnimDesc_SV3P_StepAroundLeft_Legs =
    {"steparoundleft3_legs", 0, 31, -1, -1, g_aAnimEvents_SV3P_StepAround_Legs, 0x1, OnServerStepAroundLegsAnimComplete, 0};
CClientAnimDescriptor g_sAnimDesc_SV3P_Running_Legs_Transition =
    {"running_legs", 0, 10, -1, -1, 0, 0x241, OnServerRunningLegsStartComplete, 3};
CSmdActionFrameEvent g_aAnimEvents_SV3P_Running_Legs[] = {
    {0, 30, 0, CheckServerStopRunningLegsAnim},
    {-1, 0, 0, 0},
};
CClientAnimDescriptor g_sAnimDesc_SV3P_Running_Legs_Loop =
    {"running_legs", 10, 30, 0, 30, g_aAnimEvents_SV3P_Running_Legs, 0x201, 0, 1};
CClientAnimDescriptor g_sAnimDesc_SV3P_Walking_Legs_Transition =
    {"walking_legs", 5, 15, -1, -1, 0, 0x141, OnServerWalkingLegsStartComplete, 3};
CSmdActionFrameEvent g_aAnimEvents_SV3P_Walking_Legs[] = {
    {0, 40, 0, CheckServerStopWalkingLegsAnim},
    {-1, 0, 0, 0},
};
CClientAnimDescriptor g_sAnimDesc_SV3P_Walking_Legs_Loop =
    {"walking_legs", 15, 40, 0, 40, g_aAnimEvents_SV3P_Walking_Legs, 0x101, 0, 1};
CClientAnimDescriptor g_sAnimDesc_SV3P_WalkBack_Legs_Transition =
    {"walkback_legs", 0, 5, -1, -1, 0, 0x141, OnServerWalkBackLegsStartComplete, 3};
CClientAnimDescriptor g_sAnimDesc_SV3P_WalkBack_Legs_Loop =
    {"walkback_legs", 5, 43, 0, 40, g_aAnimEvents_SV3P_Walking_Legs, 0x101, 0, 1};
CClientAnimDescriptor g_sAnimDesc_SV3P_Staying_Legs_Transition =
    {"staying_legs", 0, 10, -1, -1, 0, 0x41, PlayPlayerStandingLegsAnim, 1};
CClientAnimDescriptor g_sAnimDesc_SV3P_Staying_Legs_Loop =
    {"staying_legs", 0, 41, 0, 41, 0, 0x1001, 0, 1};
CClientAnimDescriptor g_sAnimDesc_SV3P_Jumping_Legs_Transition =
    {"jumping_legs", 5, 10, -1, -1, 0, 0x40, OnServerJumpingLegsStartComplete, 3};
CClientAnimDescriptor g_sAnimDesc_SV3P_Jumping_Legs_Main =
    {"jumping_legs", 10, 35, -1, -1, 0, 0x1, SetPlayerIdleLegsAnimation, 1};
CClientAnimDescriptor g_sAnimDesc_SV3P_Swimming_Legs =
    {"swim_3_baked_45grade", 0, 31, -1, -1, 0, 0x1, SetPlayerIdleLegsAnimation, 1};
CClientAnimDescriptor g_sAnimDesc_SV3P_Staying_Pistol_Transition =
    {"staying_pistol", 0, 5, -1, -1, 0, 0x41, PlayPlayerStandingWeaponAnim, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Staying_MachineGun_Transition =
    {"staying_machinegun3", 0, 5, -1, -1, 0, 0x41, PlayPlayerStandingWeaponAnim, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Staying_Shotgun_Transition =
    {"staying_shotgun2", 0, 5, -1, -1, 0, 0x41, PlayPlayerStandingWeaponAnim, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Staying_GLauncher_Transition =
    {"staying_glauncher", 0, 5, -1, -1, 0, 0x41, PlayPlayerStandingWeaponAnim, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Staying_Rifle_Transition =
    {"staying_rifle", 0, 5, -1, -1, 0, 0x41, PlayPlayerStandingWeaponAnim, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Staying_RLauncher_Transition =
    {"staying_rlauncher", 0, 5, -1, -1, 0, 0x41, PlayPlayerStandingWeaponAnim, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Staying_Hyperblaster_Transition =
    {"staying_blaster", 0, 5, -1, -1, 0, 0x41, PlayPlayerStandingWeaponAnim, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Staying_Sonic_Transition =
    {"staying_sonic", 0, 5, -1, -1, 0, 0x41, PlayPlayerStandingWeaponAnim, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Staying_Pistol_Loop =
    {"staying_pistol", 0, 40, -1, -1, 0, 0x21, PlayPlayerStandingWeaponAnim, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Staying_MachineGun_Loop =
    {"staying_machinegun3", 0, 41, -1, -1, 0, 0x21, PlayPlayerStandingWeaponAnim, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Staying_Shotgun_Loop =
    {"staying_shotgun2", 0, 10, -1, -1, 0, 0x21, PlayPlayerStandingWeaponAnim, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Staying_GLauncher_Loop =
    {"staying_glauncher", 0, 41, -1, -1, 0, 0x21, PlayPlayerStandingWeaponAnim, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Staying_Rifle_Loop =
    {"staying_rifle", 0, 11, -1, -1, 0, 0x21, PlayPlayerStandingWeaponAnim, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Staying_RLauncher_Loop =
    {"staying_rlauncher", 0, 40, -1, -1, 0, 0x21, PlayPlayerStandingWeaponAnim, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Staying_Hyperblaster_Loop =
    {"staying_blaster", 0, 12, -1, -1, 0, 0x21, PlayPlayerStandingWeaponAnim, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Staying_Sonic_Loop =
    {"staying_sonic", 0, 11, -1, -1, 0, 0x21, PlayPlayerStandingWeaponAnim, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Running_Pistol_Transition =
    {"running_pistol2", 20, 30, -1, -1, 0, 0x41, PlayPlayerRunningWeaponAnimResetWaist, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Running_MachineGun_Transition =
    {"running_machinegun", 20, 30, -1, -1, 0, 0x41, PlayPlayerRunningWeaponAnimResetWaist, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Running_Shotgun_Transition =
    {"running_shotgun2", 20, 30, -1, -1, 0, 0x41, PlayPlayerRunningWeaponAnimResetWaist, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Running_GLauncher_Transition =
    {"running_glauncher", 20, 30, -1, -1, 0, 0x41, PlayPlayerRunningWeaponAnimResetWaist, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Running_Rifle_Transition =
    {"running_rifle", 20, 30, -1, -1, 0, 0x41, PlayPlayerRunningWeaponAnimResetWaist, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Running_RLauncher_Transition =
    {"running_rlauncher", 20, 30, -1, -1, 0, 0x41, PlayPlayerRunningWeaponAnimResetWaist, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Running_Hyperblaster_Transition =
    {"running_blaster", 20, 30, -1, -1, 0, 0x41, PlayPlayerRunningWeaponAnimResetWaist, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Running_Sonic_Transition =
    {"running_sonic", 20, 30, -1, -1, 0, 0x41, PlayPlayerRunningWeaponAnimResetWaist, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Running_Pistol_Loop =
    {"running_pistol2", 0, 30, -1, -1, 0, 0x21, PlayPlayerRunningWeaponAnimResetWaist, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Running_MachineGun_Loop =
    {"running_machinegun", 0, 30, -1, -1, 0, 0x21, PlayPlayerRunningWeaponAnimResetWaist, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Running_Shotgun_Loop =
    {"running_shotgun2", 0, 30, -1, -1, 0, 0x21, PlayPlayerRunningWeaponAnimResetWaist, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Running_GLauncher_Loop =
    {"running_glauncher", 0, 30, -1, -1, 0, 0x21, PlayPlayerRunningWeaponAnimResetWaist, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Running_Rifle_Loop =
    {"running_rifle", 0, 30, -1, -1, 0, 0x21, PlayPlayerRunningWeaponAnimResetWaist, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Running_RLauncher_Loop =
    {"running_rlauncher", 0, 30, -1, -1, 0, 0x21, PlayPlayerRunningWeaponAnimResetWaist, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Running_Hyperblaster_Loop =
    {"running_blaster", 0, 30, -1, -1, 0, 0x21, PlayPlayerRunningWeaponAnimResetWaist, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Running_Sonic_Loop =
    {"running_sonic", 0, 30, -1, -1, 0, 0x21, PlayPlayerRunningWeaponAnimResetWaist, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Firing_Pistol_Transition =
    {"firing_pistol", 0, 1, -1, -1, 0, 0x40041, PlayPlayerWeaponFireAnimation, 4};
CClientAnimDescriptor g_sAnimDesc_SV3P_Firing_MachineGun_Transition =
    {"firing_machinegun", 0, 5, -1, -1, 0, 0x40041, PlayPlayerWeaponFireAnimation, 4};
CClientAnimDescriptor g_sAnimDesc_SV3P_Firing_Shotgun_Transition =
    {"firing_shotgun2", 0, 1, -1, -1, 0, 0x40041, PlayPlayerWeaponFireAnimation, 4};
CClientAnimDescriptor g_sAnimDesc_SV3P_Firing_GLauncher_Transition =
    {"firing_glauncher", 0, 5, -1, -1, 0, 0x40041, PlayPlayerWeaponFireAnimation, 4};
CClientAnimDescriptor g_sAnimDesc_SV3P_Firing_Rifle_Transition =
    {"firing_rifle", 0, 5, -1, -1, 0, 0x40041, PlayPlayerWeaponFireAnimation, 4};
CClientAnimDescriptor g_sAnimDesc_SV3P_Firing_RLauncher_Transition =
    {"firing_rlauncher", 0, 4, -1, -1, 0, 0x40041, PlayPlayerWeaponFireAnimation, 4};
CClientAnimDescriptor g_sAnimDesc_SV3P_Firing_Hyperblaster_Transition =
    {"firing_blaster", 0, 5, -1, -1, 0, 0x40041, PlayPlayerWeaponFireAnimation, 4};
CClientAnimDescriptor g_sAnimDesc_SV3P_Firing_Sonic_Transition =
    {"firing_sonic", 0, 5, -1, -1, 0, 0x40041, PlayPlayerWeaponFireAnimation, 4};
CSmdActionFrameEvent g_aAnimEvents_SV3P_Firing_Weapon[] = {
    {0, 26, 0, HandleServerFiringFrameEvent},
    {-1, 0, 0, 0},
};
CClientAnimDescriptor g_sAnimDesc_SV3P_Firing_Pistol_Loop =
    {"firing_pistol", 0, 6, -1, -1, g_aAnimEvents_SV3P_Firing_Weapon, 0x40021, PlayPlayerWeaponFireAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Firing_MachineGun_Loop =
    {"firing_machinegun", 0, 26, -1, -1, g_aAnimEvents_SV3P_Firing_Weapon, 0x40021, PlayPlayerWeaponFireAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Firing_Shotgun_Loop =
    {"firing_shotgun2", 0, 10, -1, -1, g_aAnimEvents_SV3P_Firing_Weapon, 0x40021, PlayPlayerWeaponFireAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Firing_GLauncher_Loop =
    {"firing_glauncher", 0, 41, -1, -1, g_aAnimEvents_SV3P_Firing_Weapon, 0x40021, PlayPlayerWeaponFireAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Firing_Rifle_Loop =
    {"firing_rifle", 0, 16, -1, -1, g_aAnimEvents_SV3P_Firing_Weapon, 0x40021, PlayPlayerWeaponFireAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Firing_RLauncher_Loop =
    {"firing_rlauncher", 0, 15, -1, -1, g_aAnimEvents_SV3P_Firing_Weapon, 0x40021, PlayPlayerWeaponFireAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Firing_Hyperblaster_Loop =
    {"firing_blaster", 0, 4, -1, -1, g_aAnimEvents_SV3P_Firing_Weapon, 0x40021, PlayPlayerWeaponFireAnimation, 2};
CClientAnimDescriptor g_sAnimDesc_SV3P_Firing_Sonic_Loop =
    {"firing_sonic", 0, 21, -1, -1, g_aAnimEvents_SV3P_Firing_Weapon, 0x40021, PlayPlayerWeaponFireAnimation, 2};
CClientAnimDescriptor g_aPlayer_death_anim_descriptors[] = {
    {"death_head_hit", 0, 61, -1, -1, 0, 0x4001, SetEntityDeadFlagCompleted, 1},
    {"death_abdomen_hit", 0, 61, -1, -1, 0, 0x4001, SetEntityDeadFlagCompleted, 1},
    {"back_death1", 0, 41, -1, -1, 0, 0x4001, SetEntityDeadFlagCompleted, 1},
    {"blow_jump_back", 0, 41, -1, -1, 0, 0x4001, SetEntityDeadFlagCompleted, 1},
    {"blow_jump_front2", 0, 41, -1, -1, 0, 0x4001, SetEntityDeadFlagCompleted, 1},
    {"twist_death4", 0, 34, -1, -1, 0, 0x4001, SetEntityDeadFlagCompleted, 1},
};

// First-person weapon animations.
CClientAnimDescriptor g_sAnimDesc_VM_MachineGun_Draw =
    {"machineGun", 88, 58, -1, -1, 0, 0x802, PlayMachineGunIdleAnim, 0};
CClientAnimDescriptor g_sAnimDesc_VM_MachineGun_Holster =
    {"machineGun", 100, 88, -1, -1, 0, 0x802, PlayWeaponChangeSoundAndClearPending, 0};
CClientAnimDescriptor g_sAnimDesc_VM_MachineGun_Idle =
    {"machineGun", 20, 20, 20, 20, 0, 0x802, 0, 0};
CSmdActionFrameEvent g_aFrameEvents_VM_MachineGun[] = {
    {21, 21, 0, FireWeaponMachineGunThunk},
    {22, 23, 0, OnMachineGunReadyEvent},
    {31, 31, 0, FireWeaponMachineGunThunk},
    {32, 32, 0, SPI_jnmInit},
    {34, 34, 0, FireWeaponMachineGunThunk},
    {35, 35, 0, SPI_jnmInit},
    {37, 37, 0, FireWeaponMachineGunThunk},
    {38, 38, 0, SPI_jnmInit},
    {40, 40, 0, FireWeaponMachineGunThunk},
    {41, 41, 0, SPI_jnmInit},
    {43, 43, 0, FireWeaponMachineGunThunk},
    {44, 44, 0, SPI_jnmInit},
    {-1, 0, 0, 0},
};
CClientAnimDescriptor g_sAnimDesc_VM_MachineGun_FireStart =
    {"machineGun", 20, 23, -1, -1, g_aFrameEvents_VM_MachineGun, 0x40002, StartMachineGunFireLoopAnim, 0};
CClientAnimDescriptor g_sAnimDesc_VM_MachineGun_FireLoop =
    {"machineGun", 31, 45, 31, 45, g_aFrameEvents_VM_MachineGun, 0x40002, 0, 0};
CClientAnimDescriptor g_sAnimDesc_VM_MachineGun_FireStop =
    {"machineGun", 24, 30, -1, -1, 0, 0x40002, PlayMachineGunIdleAndReady, 0};
CClientAnimDescriptor g_sAnimDesc_VM_GLauncher_Draw =
    {"GrenadeLauncher", 50, 101, -1, -1, 0, 0x802, PlayGrenadeLauncherIdleAnim, 0};
CClientAnimDescriptor g_sAnimDesc_VM_GLauncher_Holster =
    {"GrenadeLauncher", 30, 50, -1, -1, 0, 0x802, PlayWeaponChangeSoundAndClearPending, 0};
CClientAnimDescriptor g_sAnimDesc_VM_GLauncher_Idle =
    {"GrenadeLauncher", 100, 100, 100, 100, 0, 0x802, 0, 0};
CSmdActionFrameEvent g_aFrameEvents_VM_GLauncher[] = {
    {21, 21, 0, FireWeaponGrenadeLauncher},
    {-1, 0, 0, 0},
};
CClientAnimDescriptor g_sAnimDesc_VM_GLauncher_Fire =
    {"GrenadeLauncher", 20, 30, -1, -1, g_aFrameEvents_VM_GLauncher, 0x40002, PlayGrenadePostFireReloadAnim, 0};
CClientAnimDescriptor g_sAnimDesc_VM_GLauncher_Reload =
    {"GrenadeLauncher", 70, 87, -1, -1, 0, 0x40002, PlayGrenadeLauncherIdleAndReady, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Shotgun_Draw =
    {"Shotgun", 140, 150, -1, -1, 0, 0x802, PlayShotgunIdleAnim, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Shotgun_Holster =
    {"Shotgun", 120, 130, -1, -1, 0, 0x802, PlayWeaponChangeSoundAndClearPending, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Shotgun_Idle =
    {"Shotgun", 150, 151, 150, 151, 0, 0x802, 0, 0};
CSmdActionFrameEvent g_aFrameEvents_VM_Shotgun[] = {
    {22, 22, 0, FireWeaponShotgun},
    {-1, 0, 0, 0},
};
CClientAnimDescriptor g_sAnimDesc_VM_Shotgun_Fire =
    {"Shotgun", 20, 35, -1, -1, g_aFrameEvents_VM_Shotgun, 0x40002, OnShotgunFireComplete, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Shotgun_Reload =
    {"Shotgun", 70, 115, -1, -1, 0, 0x40002, OnShotgunReloadComplete, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Rifle_Draw =
    {"Rifle", 42, 60, -1, -1, 0, 0x802, PlayRifleIdleAnim, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Rifle_Holster =
    {"Rifle", 30, 40, -1, -1, 0, 0x802, PlayWeaponChangeSoundAndClearPending, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Rifle_Idle =
    {"Rifle", 60, 61, 60, 61, 0, 0x802, 0, 0};
CSmdActionFrameEvent g_aFrameEvents_VM_Rifle[] = {
    {21, 21, 0, FireWeaponRifle},
    {-1, 0, 0, 0},
};
CClientAnimDescriptor g_sAnimDesc_VM_Rifle_Fire =
    {"Rifle", 20, 25, -1, -1, g_aFrameEvents_VM_Rifle, 0x40002, OnRifleFireComplete, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Rifle_PostFireDelay =
    {"Rifle", 59, 61, -1, -1, 0, 0x802, PlayRifleIdleAndReady, 0};
CClientAnimDescriptor g_sAnimDesc_VM_RLauncher_Draw =
    {"rlauncher", 100, 126, -1, -1, 0, 0x802, PlayRocketLauncherIdleAnim, 0};
CClientAnimDescriptor g_sAnimDesc_VM_RLauncher_Holster =
    {"rlauncher", 75, 100, -1, -1, 0, 0x802, PlayWeaponChangeSoundAndClearPending, 0};
CClientAnimDescriptor g_sAnimDesc_VM_RLauncher_Idle =
    {"rlauncher", 75, 75, 75, 75, 0, 0x802, 0, 0};
CSmdActionFrameEvent g_aFrameEvents_VM_RLauncher[] = {
    {21, 21, 0, FireWeaponRocketLauncher},
    {40, 40, 0, OnRocketLauncherReadyEvent},
    {-1, 0, 0, 0},
};
CClientAnimDescriptor g_sAnimDesc_VM_RLauncher_Fire =
    {"rlauncher", 20, 75, -1, -1, g_aFrameEvents_VM_RLauncher, 0x40002, PlayRocketLauncherIdleAndReady, 0};
int g_nRLauncher_last_fire_frame = -1;
CClientAnimDescriptor g_sAnimDesc_VM_Pistol_Draw =
    {"Pistol", 255, 340, -1, -1, 0, 0x802, PlayPistolIdleAnim, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Pistol_Holster =
    {"Pistol", 230, 255, -1, -1, 0, 0x802, PlayWeaponChangeSoundAndClearPending, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Pistol_Idle =
    {"Pistol", 50, 50, 50, 50, 0, 0x802, 0, 0};
CSmdActionFrameEvent g_aFrameEvents_VM_Pistol[] = {
    {51, 51, 0, FireWeaponPistol},
    {-1, 0, 0, 0},
};
CClientAnimDescriptor g_sAnimDesc_VM_Pistol_Fire =
    {"Pistol", 50, 60, -1, -1, g_aFrameEvents_VM_Pistol, 0x40002, PlayPistolIdleAndReady, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Hyperblaster_Draw =
    {"hyperblaster", 230, 261, -1, -1, 0, 0x802, PlayHyperblasterIdleAnim, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Hyperblaster_Holster =
    {"hyperblaster", 200, 230, -1, -1, 0, 0x802, PlayWeaponChangeSoundAndClearPending, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Hyperblaster_Idle =
    {"hyperblaster", 20, 20, 20, 20, 0, 0x802, 0, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Hyperblaster_SpinUp =
    {"hyperblaster", 23, 33, -1, -1, 0, 0x802, StartHyperblasterSpinAndLoopSound, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Hyperblaster_SpinDown =
    {"hyperblaster", 170, 200, -1, -1, 0, 0x802, PlayHyperblasterIdleAnim, 0};
CSmdActionFrameEvent g_aFrameEvents_VM_Hyperblaster[] = {
    {34, 34, 0, HandleHyperblasterFireFrameEvent},
    {37, 37, 0, HandleHyperblasterFireFrameEvent},
    {40, 40, 0, HandleHyperblasterFireFrameEvent},
    {43, 43, 0, HandleHyperblasterFireFrameEvent},
    {46, 46, 0, HandleHyperblasterFireFrameEvent},
    {-1, 0, 0, 0},
};
CClientAnimDescriptor g_sAnimDesc_VM_Hyperblaster_FireLoop =
    {"hyperblaster", 34, 46, 34, 46, g_aFrameEvents_VM_Hyperblaster, 0x40002, 0, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Supersonic_Draw =
    {"supersonic", 80, 101, -1, -1, 0, 0x802, PlaySupersonicIdleAndHum, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Supersonic_Holster =
    {"supersonic", 60, 80, -1, -1, 0, 0x802, PlayWeaponChangeSoundAndClearPending, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Supersonic_Idle =
    {"supersonic", 101, 101, 101, 101, 0, 0x802, 0, 0};
CSmdActionFrameEvent g_aFrameEvents_VM_Supersonic[] = {
    {32, 32, 0, FireWeaponSupersonic},
    {35, 35, 0, OnSonicFlySoundEvent},
    {-1, 0, 0, 0},
};
CClientAnimDescriptor g_sAnimDesc_VM_Supersonic_Fire =
    {"supersonic", 20, 60, -1, -1, g_aFrameEvents_VM_Supersonic, 0x40002, OnSonicFinishFireAnim, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Elektra_Draw =
    {"elektra", 80, 100, -1, -1, 0, 0x802, OnElektraFinishSwitchAnim, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Elektra_Holster =
    {"elektra", 60, 80, -1, -1, 0, 0x802, PlayWeaponChangeSoundAndClearPending, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Elektra_Idle =
    {"elektra", 101, 101, 101, 101, 0, 0x802, 0, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Elektra_FireStart =
    {"elektra", 20, 30, -1, -1, 0, 0x802, OnElektraStartLoopAnim, 0};
CClientAnimDescriptor g_sAnimDesc_VM_Elektra_FireStop =
    {"elektra", 50, 60, -1, -1, 0, 0x802, OnElektraFinishStopAnim, 0};
CSmdActionFrameEvent g_aFrameEvents_VM_Elektra[] = {
    {30, 50, 0, FireWeaponElektraTick},
    {-1, 0, 0, 0},
};
CClientAnimDescriptor g_sAnimDesc_VM_Elektra_FireLoop =
    {"Elektra", 30, 50, 30, 50, g_aFrameEvents_VM_Elektra, 0x40002, 0, 0};
}
