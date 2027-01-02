#include "item_defs.h"
#include "ammo_slots.h"
#include "item_kinds.h"
#include "player_powerups.h"

extern "C" {
int PickupWeaponItem(CSBaseItemObject*, CEntity*);
int PickupAmmoItem(CSBaseItemObject*, CEntity*);
int PickupHealthItem(CSBaseItemObject*, CEntity*);
int TryPickupArmorOrItemFlag(CSBaseItemObject*, CEntity*);
int PickupArmorItem(CSBaseItemObject*, CEntity*);
int GameModeHandleFlagTouch(CSBaseItemObject*, CEntity*);
int PickupOrActivateItemEntity(CSBaseItemObject*, CEntity*);
void DropPlayerWeaponItem(CEntity*, CItemDef*);
void SpawnDroppedGameModeFlag(CEntity*, CItemDef*);
void UseItemFatality(CEntity*, CItemDef*);
void UseItemBoomerang(CEntity*, CItemDef*);
void UseItemProtector(CEntity*, CItemDef*);
void SPI_jnmInit();
void WeaponUse_Pistol(CEntity*);
void ThinkWeaponMachineGun(CEntity*);
void ThinkWeaponShotgun(CEntity*);
void WeaponUse_GrenadeLauncher(CEntity*);
void WeaponUse_Railgun(CEntity*);
void ThinkWeaponRocketLauncher(CEntity*);
void WeaponUse_Hyperblaster(CEntity*);
void ThinkWeaponElektra(CEntity*);
void ThinkWeaponSupersonic(CEntity*);
void GameModeFlagThink(CEntity*);

// Unused use/drop callbacks share the return-only entry at 100041f0.
typedef void (__cdecl* ItemAction)(CEntity*, CItemDef*);
#define NO_ACTION ((ItemAction)SPI_jnmInit)
#define WEAPON(name, think, model, icon, label, ammo, slot) \
    {name, PickupWeaponItem, NO_ACTION, DropPlayerWeaponItem, think, "weapon/w_pickup.wav", \
     "level/" model ".smd", "hands/" model ".smd", 0x01000000, model "/" model ".smd", \
     icon, label, ammo, ITEM_WEAPON, 0, slot, 0, 0, 1}
#define AMMO(name, model, icon, label, slot, capacity, amount) \
    {name, PickupAmmoItem, 0, 0, 0, "items/am_pickup.wav", "level/" model ".smd", 0, 0, \
     0, icon, label, 0, ITEM_AMMO, 0, slot, capacity, amount}
#define POWERUP(name, action, icon, label, slot) \
    {"item_" name, PickupOrActivateItemEntity, action, NO_ACTION, 0, "items/am_pickup.wav", \
     "level/" name ".smd", 0, 0x01000000, 0, icon, label, 0, ITEM_POWERUP, 0, slot}

// The order determines both weapon ownership bits and pickup event numbers.
// The six runtime resource handles at the end of each record start at zero.
CItemDef g_items[256] = {
    WEAPON("weapon_pistol", WeaponUse_Pistol, "pistol", "si_pistol", "pistol", 0, Ammo::Bullets),
    WEAPON("weapon_machinegun", ThinkWeaponMachineGun, "machinegun", "si_machinegun", "MG", "ammo_bullets", Ammo::Bullets),
    WEAPON("weapon_shotgun", ThinkWeaponShotgun, "shotgun", "si_shotgun", "SH", "ammo_shells", Ammo::Shells),
    WEAPON("weapon_grenadelauncher", WeaponUse_GrenadeLauncher, "glauncher", "si_glauncher", "GL", "ammo_grenades", Ammo::Grenades),
    WEAPON("weapon_railgun", WeaponUse_Railgun, "rifle", "si_rifle", "SN", "ammo_slugs", Ammo::Slugs),
    WEAPON("weapon_rocketlauncher", ThinkWeaponRocketLauncher, "rlauncher", "si_rlauncher", "RL", "ammo_rockets", Ammo::Rockets),
    WEAPON("weapon_hyperblaster", WeaponUse_Hyperblaster, "hyperblaster", "si_hyperblaster", "HB", "ammo_cells", Ammo::Cells),
    WEAPON("weapon_elektra", ThinkWeaponElektra, "elektra", "si_elektra", "PLS", "ammo_elektra", Ammo::Elektra),
    WEAPON("weapon_supersonic", ThinkWeaponSupersonic, "supersonic", "si_sonic", "SS", "ammo_cells", Ammo::Cells),

    AMMO("ammo_bullets", "ammob1", "si_ammo_mg", "MGB", Ammo::Bullets, 200, 50),
    AMMO("ammo_shells", "ammob2", "si_ammo_sg", "SHS", Ammo::Shells, 50, 10),
    AMMO("ammo_grenades", "gbox", "si_ammo_gl", "GLG", Ammo::Grenades, 54, 6),
    AMMO("ammo_rockets", "rbox", "si_ammo_rl", "RLR", Ammo::Rockets, 50, 5),
    AMMO("ammo_cells", "cells", "si_ammo_hb", "HBC", Ammo::Cells, 200, 50),
    AMMO("ammo_slugs", "ammob3", "si_ammo_sr", "SNB", Ammo::Slugs, 30, 5),
    AMMO("ammo_elektra", "ete_pack", "si_ammo_el", "LKTR", Ammo::Elektra, 200, 50),

    {"item_health_small", PickupHealthItem, 0, 0, 0, "items/mh_pickup.wav", "level/health10.smd",
     0, 0, 0, "si_health_t", "HS", 0, ITEM_HEALTH, 0, 0, 100, 10},
    {"item_health", PickupHealthItem, 0, 0, 0, "items/mh_pickup.wav", "level/health25.smd",
     0, 0, 0, "si_health_s", "HN", 0, ITEM_HEALTH, 0, 0, 100, 25},
    {"item_health_large", PickupHealthItem, 0, 0, 0, "items/midh_pickup.wav", "level/health50.smd",
     0, 0, 0, "si_health_l", "HL", 0, ITEM_HEALTH, 0, 0, 100, 50},
    {"item_health_mega", PickupHealthItem, 0, 0, 0, "items/mega_pickup.wav", "level/health100.smd",
     0, 0, 0, "si_health_h", "HM", 0, ITEM_HEALTH, 0, 0, 200, 100},
    {"item_medipack", TryPickupArmorOrItemFlag, 0, 0, 0, "items/midh_pickup.wav", "level/health100.smd",
     0, 0, 0, "si_health_p", "HMP", 0, ITEM_HEALTH, 0, 0, 100},
    {"ammo_health", 0, 0, 0, 0, "items/am_pickup.wav", 0, 0, 0, 0, 0, "health", 0, ITEM_HEALTH, 0, 0, 1000000, 50},
    {"item_armor_combat", PickupArmorItem, 0, 0, 0, "items/ar_pickup.wav", "level/armor_kevlar.smd",
     0, 0x01000000, 0, "si_armor_1", "KA", 0, ITEM_ARMOR, 0, 4, 50, 50},
    {"item_armor_body", PickupArmorItem, 0, 0, 0, "items/ar_pickup.wav", "level/armor_titanium.smd",
     0, 0x01000000, 0, "si_armor_2", "TA", 0, ITEM_ARMOR, 0, 4, 100, 100},
    {"team_CTF_blueflag", GameModeHandleFlagTouch, 0, SpawnDroppedGameModeFlag, GameModeFlagThink,
     "items/am_pickup.wav", "level/blueflag.smd", 0, 0x01000000, 0, 0, "Blue Flag", 0, ITEM_FLAG, 0, 2},
    {"team_CTF_redflag", GameModeHandleFlagTouch, 0, SpawnDroppedGameModeFlag, GameModeFlagThink,
     "items/am_pickup.wav", "level/redflag.smd", 0, 0x01000000, 0, 0, "Red Flag", 0, ITEM_FLAG, 0, 3},
    POWERUP("fatality", UseItemFatality, "si_fatality", "FTLT", Powerup::Fatality),
    POWERUP("boomerang", UseItemBoomerang, "si_boomerang", "BMRG", Powerup::Boomerang),
    POWERUP("protector", UseItemProtector, "si_protector", "PRTR", Powerup::Protector)
};
}
