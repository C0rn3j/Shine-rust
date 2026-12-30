#ifndef SHINE_ENGINE_WEAPON_PROJECTILES_H
#define SHINE_ENGINE_WEAPON_PROJECTILES_H

#include "entity_client.h"
#include "network_schedule.h"
#include "item_defs.h"
#include "server_trace.h"
#include "registration_targets.h"
#include "startup.h"
#include "server_services.h"

struct CClientAnimDescriptor;
struct WeaponViewport {
    int x, y, width, height;
};

extern CServer g_server;
extern int g_resourceReload;

struct DamageModel {
    virtual void Slot00() = 0;
    virtual void Slot04() = 0;
    virtual void Slot08() = 0;
    virtual void Slot0c() = 0;
    virtual void Slot10() = 0;
    virtual void Slot14() = 0;
    virtual void Slot18() = 0;
    virtual void Slot1c() = 0;
    virtual void Slot20() = 0;
    virtual void Slot24() = 0;
    virtual void Slot28() = 0;
    virtual void Slot2c() = 0;
    virtual void Slot30() = 0;
    virtual void Slot34() = 0;
    virtual void Slot38() = 0;
    virtual void Slot3c() = 0;
    virtual void AddAllSmdBoneGroupValues(CEntity*, float, float, float) = 0;
    virtual void AddSmdBoneGroupValue(CEntity*, float, int, float, float) = 0;
    virtual void Slot48() = 0;
    virtual int GetHitLocation(int) = 0;
};

void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);
void VectorToPitchYawAngles(const float*, float*);
extern ShineIntrusiveLink g_botList;

extern "C" {
extern unsigned g_aFastSqrtMantissaTable[];
extern NetworkCvar g_cvar_pl_maxspeed, g_cvar_w_run_spread;
extern NetworkCvar g_cvar_w_max_lead_dist, g_cvar_w_lead_dist_factor;
void VectorToEulerAngles(float*, float*);
CEntity* ServerSpawnTemporaryEventWithParameter(int, float*, int);
extern CClient* g_pServer_clients;
extern int g_nServer_max_clients;
extern float g_flServer_game_time;
extern char g_szEmptyString[], g_szLocalizationTokenRing[16][64];
extern unsigned g_nLocalizationTokenCursor;
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) void __cdecl qsort(void*, unsigned, unsigned, int (__cdecl*)(const void*, const void*));
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
int __cdecl abs(int);
void ServerQueueClientFormattedPrint(CClient*, int, int, const char*, ...);
float ApplyEntityDamageWithGlobalEventValue(CEntity*, CEntity*, CEntity*, float*, float*, float*,
                                           float, int, int, int, int, char, int);
extern CEntity** g_ppServer_entities;
extern int g_nNum_server_entities;
struct EffectModel;
extern EffectModel*** g_modelTable;
double __cdecl fabs(double);
CEntity* PickRandomEntityByTargetName(char*);
char* FormatVector3IntToRingBuffer(float*);
float ApplyEntityDamageAndKnockback(CEntity*, CEntity*, CEntity*, float*, float*, float*,
                                    float, int, int, int, char, int);
extern ShineEngineHost* g_pEngineHost;
extern int (__cdecl* g_pfnModel_load_callback)(char*);
extern int g_nClient_predict_active, g_nMeans_of_death;
extern int g_nRLauncher_last_fire_frame, g_nEngine_frame_counter, g_nShotgun_shots_pending_reload;
extern CPlayerState* g_pClient_weapon_predict_ps;
extern CWorldEventHeap g_Ideal_ai_event_heap;
extern WeaponViewport g_OGLRenderFrameInput;
extern CClientAnimDescriptor g_sAnimDesc_VM_MachineGun_Idle;
extern NetworkCvar g_cvar_w_machinegun_damage, g_cvar_w_machinegun_kick;
extern NetworkCvar g_cvar_w_machinegun_hspread, g_cvar_w_machinegun_vspread;
extern NetworkCvar g_cvar_w_shotgun_damage, g_cvar_w_shotgun_kick, g_cvar_w_shotgun_nlead;
extern NetworkCvar g_cvar_w_shotgun_hspread, g_cvar_w_shotgun_vspread;
extern NetworkCvar g_cvar_w_rifle_damage, g_cvar_w_rifle_kick;
extern NetworkCvar g_cvar_w_pistol_damage, g_cvar_w_pistol_kick;
extern NetworkCvar g_cvar_w_pistol_hspread, g_cvar_w_pistol_vspread;
extern NetworkCvar g_cvar_w_hyperblaster_damage, g_cvar_w_hyperblaster_kick;
extern NetworkCvar g_cvar_w_sonic_shot_size, g_cvar_w_missile_speed;

__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl rand();
double __cdecl sqrt(double);
void ProjectWeaponOffsetToWorld(float*, float*, float*, float*, float*);
CItemDef* FindItemDefinitionByClassName(char*);
int SelectEntityNextWeapon(CEntity*, int);
void StartPlayerWeaponSwitchHolsterAnim(CEntity*);
void PlayThirdPersonWeaponFiringAnimation(CEntity*);
int ServerDispatchModelAnimationDescriptor(CClientAnimDescriptor*, CEntity*, CSmdModelAnimState*, int);
void StopMachineGunFireAnim(CEntity*);
void FireWeaponMachineGun(CEntity*);
void PlayGrenadeLauncherIdleAndReady(CEntity*);
void StopHyperblasterFireAnimationAndSound(CEntity*);
void StopElektraFireAnimationAndSound(CEntity*);
void SpawnOwnedProjectileEntity(CEntity*, float*, float*, int, int, int, int, int, int, int, int, float);
void ServerFireHitscanAndSpawnImpact(CEntity*, float*, float*, int, int, int, int, int);
void AdjustWeaponAimForScreenPosition(CPlayerState*, float*, float*, float*);
}

#endif
