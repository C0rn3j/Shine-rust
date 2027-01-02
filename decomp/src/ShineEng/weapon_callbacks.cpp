#include "entity_client.h"
#include "player_stats.h"
#include "startup.h"
#include "server_services.h"
#include "item_defs.h"

struct CClientAnimDescriptor;

enum { READY = 1, FIRING_LOOP = 2, BUSY = 3 };
enum { ATTACK = 1, VIEWMODEL_BASE = 0x800, SONIC_PRE_FIRE = 0x53 };

extern CServer g_server;

extern "C" {
extern int g_nShotgun_shots_pending_reload;
extern NetworkCvar g_cvar_w_rifle_delay, g_cvar_w_sonic_shot_size;

int GetOrLoadWeaponViewModel(int);
void SwitchToBestAvailableWeaponOnEmpty(CEntity*);
int ServerDispatchModelAnimationDescriptor(CClientAnimDescriptor*, CEntity*, CSmdModelAnimState*, int);
int ClearModelAnimationSlotsByMask(CSmdModelAnimState*, int, int);
void UpdateServerModelAnimationFrame(CEntity*, void*, int);
CEntity* ServerSpawnTemporaryEventWithParameter(int, float*, int);

#define VIEWMODEL(weapon) \
    extern CClientAnimDescriptor g_sAnimDesc_VM_##weapon##_Draw; \
    extern CClientAnimDescriptor g_sAnimDesc_VM_##weapon##_Holster; \
    extern CClientAnimDescriptor g_sAnimDesc_VM_##weapon##_Idle

VIEWMODEL(MachineGun);
VIEWMODEL(GLauncher);
VIEWMODEL(Shotgun);
VIEWMODEL(Rifle);
VIEWMODEL(RLauncher);
VIEWMODEL(Pistol);
VIEWMODEL(Hyperblaster);
VIEWMODEL(Supersonic);
VIEWMODEL(Elektra);
#undef VIEWMODEL

extern CClientAnimDescriptor g_sAnimDesc_VM_MachineGun_FireStart, g_sAnimDesc_VM_MachineGun_FireLoop;
extern CClientAnimDescriptor g_sAnimDesc_VM_MachineGun_FireStop;
extern CClientAnimDescriptor g_sAnimDesc_VM_GLauncher_Fire, g_sAnimDesc_VM_GLauncher_Reload;
extern CClientAnimDescriptor g_sAnimDesc_VM_Shotgun_Fire, g_sAnimDesc_VM_Shotgun_Reload;
extern CClientAnimDescriptor g_sAnimDesc_VM_Rifle_Fire, g_sAnimDesc_VM_Rifle_PostFireDelay;
extern CClientAnimDescriptor g_sAnimDesc_VM_RLauncher_Fire, g_sAnimDesc_VM_Pistol_Fire;
extern CClientAnimDescriptor g_sAnimDesc_VM_Hyperblaster_SpinUp, g_sAnimDesc_VM_Hyperblaster_SpinDown;
extern CClientAnimDescriptor g_sAnimDesc_VM_Hyperblaster_FireLoop, g_sAnimDesc_VM_Supersonic_Fire;
extern CClientAnimDescriptor g_sAnimDesc_VM_Elektra_FireStart, g_sAnimDesc_VM_Elektra_FireLoop;
extern CClientAnimDescriptor g_sAnimDesc_VM_Elektra_FireStop;

#define PLAY(action) ServerDispatchModelAnimationDescriptor( \
    &g_sAnimDesc_VM_##action, player, anim, ps->weaponModelIndex)

#define IDLE_CALLBACK(name, weapon) \
    void name(CEntity* player) { \
        CPlayerState* ps = player->playerState; \
        CSmdModelAnimState* anim = &ps->viewModel; \
        PLAY(weapon##_Idle); \
    }

#define READY_CALLBACK(name, weapon) \
    void name(CEntity* player) { \
        CPlayerState* ps = player->playerState; \
        CSmdModelAnimState* anim = &ps->viewModel; \
        PLAY(weapon##_Idle); \
        ps->weaponState = READY; \
    }

READY_CALLBACK(PlayMachineGunIdleAndReady, MachineGun)
IDLE_CALLBACK(PlayGrenadeLauncherIdleAnim, GLauncher)
READY_CALLBACK(PlayGrenadeLauncherIdleAndReady, GLauncher)
IDLE_CALLBACK(PlayShotgunIdleAnim, Shotgun)
IDLE_CALLBACK(PlayRifleIdleAnim, Rifle)
READY_CALLBACK(PlayRifleIdleAndReady, Rifle)
IDLE_CALLBACK(PlayRocketLauncherIdleAnim, RLauncher)
READY_CALLBACK(PlayRocketLauncherIdleAndReady, RLauncher)
IDLE_CALLBACK(PlayPistolIdleAnim, Pistol)
READY_CALLBACK(PlayPistolIdleAndReady, Pistol)
// Both draw and spin-down complete here.
IDLE_CALLBACK(PlayHyperblasterIdleAnim, Hyperblaster)
READY_CALLBACK(OnSonicFinishFireAnim, Supersonic)
IDLE_CALLBACK(OnElektraFinishSwitchAnim, Elektra)
#undef READY_CALLBACK
#undef IDLE_CALLBACK

void StopMachineGunFireAnim(CEntity* player) {
    CPlayerState* ps = player->playerState;
    CSmdModelAnimState* anim = &ps->viewModel;
    ps->weaponState = BUSY;
    ClearModelAnimationSlotsByMask(anim, -1, ps->weaponModelIndex);
    PLAY(MachineGun_FireStop);
}

void StartMachineGunFireLoopAnim(CEntity* player) {
    CPlayerState* ps = player->playerState;
    CSmdModelAnimState* anim = &ps->viewModel;
    int slot = PLAY(MachineGun_FireLoop);
    if (slot)
        anim->slots[slot - 1].frameTime *= 1.5;
}

void PlayGrenadePostFireReloadAnim(CEntity* player) {
    CPlayerState* ps = player->playerState;
    CSmdModelAnimState* anim = &ps->viewModel;
    if (ps->ammo[g_items[ps->stats[Stat::Weapon]].ammoType])
        player->ServerObjectAddSoundEvent(-1, "weapon/gl/reload.wav", 0);
    PLAY(GLauncher_Reload);
}

void OnShotgunFireComplete(CEntity* player) {
    CPlayerState* ps = player->playerState;
    CSmdModelAnimState* anim = &ps->viewModel;
    if (!ps->ammo[g_items[ps->stats[Stat::Weapon]].ammoType]) {
        PLAY(Shotgun_Idle);
        ps->weaponState = READY;
        g_nShotgun_shots_pending_reload = 0;
        return;
    }
    player->ServerObjectAddSoundEvent(-1, "weapon/shotgun/shotgun_reload.wav", 0);
    PLAY(Shotgun_Reload);
    anim->slots[0].frameTime *= 0.8;
}

void OnShotgunReloadComplete(CEntity* player) {
    CPlayerState* ps = player->playerState;
    CSmdModelAnimState* anim = &ps->viewModel;
    g_nShotgun_shots_pending_reload = 0;
    PLAY(Shotgun_Idle);
    ps->weaponState = READY;
}

void OnRifleFireComplete(CEntity* player) {
    CPlayerState* ps = player->playerState;
    CSmdModelAnimState* anim = &ps->viewModel;
    PLAY(Rifle_PostFireDelay);
    anim->slots[0].frameTime = g_cvar_w_rifle_delay.numericValue * anim->slots[0].frameTime * 30;
}

void OnRocketLauncherReadyEvent(CEntity* player) {
    player->playerState->weaponState = READY;
}

void StartHyperblasterSpinAndLoopSound(CEntity* player) {
    player->loopSound = g_serverServices.ServerFindOrPrecacheSoundIndex("weapon/hyperblaster/rotate.wav");
    CPlayerState* ps = player->playerState;
    CSmdModelAnimState* anim = &ps->viewModel;
    ps->weaponState = FIRING_LOOP;
    PLAY(Hyperblaster_FireLoop);
}

void StopHyperblasterFireAnimationAndSound(CEntity* player) {
    CPlayerState* ps = player->playerState;
    CSmdModelAnimState* anim = &ps->viewModel;
    ps->weaponState = READY;
    player->loopSound = 0;
    ClearModelAnimationSlotsByMask(anim, -1, ps->weaponModelIndex);
    player->ServerObjectAddSoundEvent(-1, "weapon/hyperblaster/stop.wav", 0);
    PLAY(Hyperblaster_SpinDown);
}

void PlaySupersonicIdleAndHum(CEntity* player) {
    CPlayerState* ps = player->playerState;
    CSmdModelAnimState* anim = &ps->viewModel;
    PLAY(Supersonic_Idle);
    player->loopSound = g_serverServices.ServerFindOrPrecacheSoundIndex("weapon/supersonic/hum.wav");
}

void OnSonicFlySoundEvent(CEntity* player) {
    player->ServerObjectAddSoundEvent(-1, "weapon/supersonic/fly.wav", 0);
}

void OnElektraStartLoopAnim(CEntity* player) {
    CPlayerState* ps = player->playerState;
    CSmdModelAnimState* anim = &ps->viewModel;
    player->loopSound = g_serverServices.ServerFindOrPrecacheSoundIndex("weapon/elektra/elektra_fire_loop.wav");
    PLAY(Elektra_FireLoop);
    ps->weaponState = FIRING_LOOP;
}

void OnElektraFinishStopAnim(CEntity* player) {
    CPlayerState* ps = player->playerState;
    CSmdModelAnimState* anim = &ps->viewModel;
    ps->weaponState = READY;
    PLAY(Elektra_Idle);
}

void StopElektraFireAnimationAndSound(CEntity* player) {
    CPlayerState* ps = player->playerState;
    CSmdModelAnimState* anim = &ps->viewModel;
    ps->weaponState = READY;
    player->loopSound = 0;
    ClearModelAnimationSlotsByMask(anim, -1, ps->weaponModelIndex);
    PLAY(Elektra_FireStop);
}

#define DRAW_WEAPON(weaponName, scale) \
    int model = GetOrLoadWeaponViewModel(ps->stats[Stat::Weapon]); \
    if (ps->weaponModelIndex != model) { \
        ps->weaponModelIndex = model; \
        ps->weaponState = READY; \
        player->weapon = ps->stats[Stat::Weapon]; \
        ps->stats[Stat::RequestedWeapon] = -1; \
        ps->pendingWeapon = -1; \
        PLAY(weaponName##_Draw); \
        if (scale != 1) anim->slots[0].frameTime *= scale; \
    }

#define HOLSTER_WEAPON(weaponName, stopSound) \
    if (ps->stats[Stat::RequestedWeapon] >= 0 && ps->weaponState != BUSY) { \
        if (stopSound) player->loopSound = 0; \
        PLAY(weaponName##_Holster); \
        ps->weaponState = BUSY; \
    }

#define SINGLE_SHOT(name, weaponName) \
    void name(CEntity* player) { \
        CPlayerState* ps = player->playerState; \
        CSmdModelAnimState* anim = &ps->viewModel; \
        DRAW_WEAPON(weaponName, 1) \
        HOLSTER_WEAPON(weaponName, false) \
        switch (ps->weaponState) { \
        case READY: \
            if (!(anim->slots[0].flags & VIEWMODEL_BASE)) { \
                PLAY(weaponName##_Idle); \
            } else if (ps->weaponButtons & ATTACK) { \
                if (ps->ammo[g_items[ps->stats[Stat::Weapon]].ammoType] <= 0) { \
                    SwitchToBestAvailableWeaponOnEmpty(player); \
                    break; \
                } \
                ps->weaponState = BUSY; \
                PLAY(weaponName##_Fire); \
            } \
            break; \
        } \
        UpdateServerModelAnimationFrame(player, anim, ps->weaponModelIndex); \
    }

SINGLE_SHOT(WeaponUse_GrenadeLauncher, GLauncher)
SINGLE_SHOT(ThinkWeaponShotgun, Shotgun)
SINGLE_SHOT(WeaponUse_Railgun, Rifle)
SINGLE_SHOT(ThinkWeaponRocketLauncher, RLauncher)
#undef SINGLE_SHOT

void WeaponUse_Pistol(CEntity* player) {
    CPlayerState* ps = player->playerState;
    CSmdModelAnimState* anim = &ps->viewModel;
    DRAW_WEAPON(Pistol, 1)
    HOLSTER_WEAPON(Pistol, false)
    switch (ps->weaponState) {
    case READY:
        if (!(anim->slots[0].flags & VIEWMODEL_BASE)) {
            PLAY(Pistol_Idle);
        } else if (ps->weaponButtons & ATTACK) {
            ps->weaponState = BUSY;
            PLAY(Pistol_Fire);
        }
        break;
    }
    UpdateServerModelAnimationFrame(player, anim, ps->weaponModelIndex);
}

void ThinkWeaponMachineGun(CEntity* player) {
    CPlayerState* ps = player->playerState;
    CSmdModelAnimState* anim = &ps->viewModel;
    DRAW_WEAPON(MachineGun, 1.5)
    HOLSTER_WEAPON(MachineGun, false)
    switch (ps->weaponState) {
    case READY:
        if (!(anim->slots[0].flags & VIEWMODEL_BASE)) {
            PLAY(MachineGun_Idle);
        } else if (ps->weaponButtons & ATTACK) {
            if (ps->ammo[g_items[ps->stats[Stat::Weapon]].ammoType] <= 0) {
                SwitchToBestAvailableWeaponOnEmpty(player);
                break;
            }
            ps->weaponState = BUSY;
            PLAY(MachineGun_FireStart);
        }
        break;
    case FIRING_LOOP:
        if (!(ps->weaponButtons & ATTACK))
            StopMachineGunFireAnim(player);
        break;
    }
    UpdateServerModelAnimationFrame(player, anim, ps->weaponModelIndex);
}

void WeaponUse_Hyperblaster(CEntity* player) {
    CPlayerState* ps = player->playerState;
    CSmdModelAnimState* anim = &ps->viewModel;
    DRAW_WEAPON(Hyperblaster, 1)
    HOLSTER_WEAPON(Hyperblaster, false)
    switch (ps->weaponState) {
    case READY:
        if (!(anim->slots[0].flags & VIEWMODEL_BASE)) {
            PLAY(Hyperblaster_Idle);
        } else if (ps->weaponButtons & ATTACK) {
            if (ps->ammo[g_items[ps->stats[Stat::Weapon]].ammoType] <= 0) {
                SwitchToBestAvailableWeaponOnEmpty(player);
                break;
            }
            ps->weaponState = BUSY;
            player->ServerObjectAddSoundEvent(-1, "weapon/hyperblaster/start_1.wav", 0);
            PLAY(Hyperblaster_SpinUp);
        }
        break;
    case FIRING_LOOP:
        if (!(ps->weaponButtons & ATTACK))
            StopHyperblasterFireAnimationAndSound(player);
        break;
    }
    UpdateServerModelAnimationFrame(player, anim, ps->weaponModelIndex);
}

void ThinkWeaponSupersonic(CEntity* player) {
    CPlayerState* ps = player->playerState;
    CSmdModelAnimState* anim = &ps->viewModel;
    DRAW_WEAPON(Supersonic, 1)
    HOLSTER_WEAPON(Supersonic, true)
    switch (ps->weaponState) {
    case READY:
        if (!(anim->slots[0].flags & VIEWMODEL_BASE)) {
            PLAY(Supersonic_Idle);
        } else if (ps->weaponButtons & ATTACK) {
            if (ps->ammo[g_items[ps->stats[Stat::Weapon]].ammoType] < g_cvar_w_sonic_shot_size.integerValue) {
                SwitchToBestAvailableWeaponOnEmpty(player);
                break;
            }
            ps->weaponState = BUSY;
            PLAY(Supersonic_Fire);
            anim->slots[0].frameTime *= 2;
            ServerSpawnTemporaryEventWithParameter(SONIC_PRE_FIRE, player->origin, player->number);
            player->ServerObjectAddSoundEvent(-1, "weapon/supersonic/shot.wav", 0);
        }
        break;
    }
    UpdateServerModelAnimationFrame(player, anim, ps->weaponModelIndex);
}

void ThinkWeaponElektra(CEntity* player) {
    CPlayerState* ps = player->playerState;
    CSmdModelAnimState* anim = &ps->viewModel;
    DRAW_WEAPON(Elektra, 1)
    HOLSTER_WEAPON(Elektra, true)
    switch (ps->weaponState) {
    case READY:
        if (!(anim->slots[0].flags & VIEWMODEL_BASE)) {
            PLAY(Elektra_Idle);
        } else if (ps->weaponButtons & ATTACK) {
            CItemDef* item = &g_items[ps->stats[Stat::Weapon]];
            if (ps->ammo[item->ammoType] < item->weaponFlag) {
                SwitchToBestAvailableWeaponOnEmpty(player);
                break;
            }
            ps->weaponState = BUSY;
            PLAY(Elektra_FireStart);
        }
        break;
    case FIRING_LOOP:
        if (!(ps->weaponButtons & ATTACK))
            StopElektraFireAnimationAndSound(player);
        break;
    }
    UpdateServerModelAnimationFrame(player, anim, ps->weaponModelIndex);
}
#undef HOLSTER_WEAPON
#undef DRAW_WEAPON
#undef PLAY
}

extern "C" {
extern float g_flServer_game_time;
extern double g_dEngine_frame_delta_sec;

void SpawnOwnedProjectileEntity(CEntity* owner, float* origin, float* direction,
                                int, int, int, int, int, int type, int subtype, int param, float speed) {
    float offset = owner->projectileTimeOffset;
    if (offset < 0)
        offset = 0;
    else {
        if (offset > 0.1)
            offset = 0.1f;
        if (offset > g_dEngine_frame_delta_sec)
            offset = (float)g_dEngine_frame_delta_sec;
        if (offset < 0)
            offset = 0;
    }

    CEntity* projectile = g_server.ServerAllocateIndexedObjectByType(type, subtype, param);
    projectile->origin[0] = origin[0];
    projectile->origin[1] = origin[1];
    projectile->origin[2] = origin[2];
    projectile->owner = owner;
    projectile->velocity[0] = direction[0];
    projectile->velocity[1] = direction[1];
    projectile->velocity[2] = direction[2];
    projectile->speed = speed;
    projectile->tempEventType = 7;

    float saved = g_flServer_game_time;
    g_flServer_game_time -= offset;
    projectile->OnSpawn();
    g_flServer_game_time = saved;
    projectile->LinkToWorld();
    saved = (float)g_dEngine_frame_delta_sec;
    g_dEngine_frame_delta_sec = offset;
    projectile->RunMovement();
    g_dEngine_frame_delta_sec = saved;
}
}
