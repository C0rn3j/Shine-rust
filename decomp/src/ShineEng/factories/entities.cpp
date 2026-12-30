#include "../registration_targets.h"
#include "server_objects.h"

// Keep the callback signatures used by the registration units, including
// the provisional int and int* types. The name is a borrowed pointer.
// /EHc- keeps VC6's constructor-failure cleanup in these C-linkage callbacks.
#define ENTITY_FACTORY(name, type, result, nameType)                         \
    extern "C" result __cdecl name(nameType className, int id, int param) { \
        type* entity = new type;                                            \
        if (entity) {                                                       \
            if (entity->removedOrInvalid) {                                 \
                delete entity;                                              \
                return 0;                                                   \
            }                                                               \
            entity->className = (char*)className;                           \
            entity->entityType = id;                                        \
            entity->spawnParam = param;                                     \
        }                                                                   \
        return (result)entity;                                              \
    }

#define MAP_ENTITY(key) ENTITY_FACTORY(EntityFactory_##key, CEntity, CEntity*, char*)

MAP_ENTITY(player_start)
MAP_ENTITY(info_player_start)
MAP_ENTITY(info_player_intermission)
MAP_ENTITY(info_player_start2)
MAP_ENTITY(info_player_deathmatch)
MAP_ENTITY(info_player_team1)
MAP_ENTITY(info_player_team2)
MAP_ENTITY(player_start1)
MAP_ENTITY(player_start2)
MAP_ENTITY(player_start3)
MAP_ENTITY(player_start4)
MAP_ENTITY(player_start5)
MAP_ENTITY(player_start6)
MAP_ENTITY(player_start7)
MAP_ENTITY(light)
MAP_ENTITY(planet)
MAP_ENTITY(path_corner)
MAP_ENTITY(trigger_multiple)
MAP_ENTITY(model)
MAP_ENTITY(mot_model)
MAP_ENTITY(trigger_once)
MAP_ENTITY(trigger_relay)
MAP_ENTITY(trigger_hurt)
MAP_ENTITY(trigger_delay)
MAP_ENTITY(target_portal)
MAP_ENTITY(func_portal)
MAP_ENTITY(client_effect)
MAP_ENTITY(map_effect)

#undef MAP_ENTITY

ENTITY_FACTORY(CreateBlasterSellRegisteredObject, CSBlasterSellObject, CSBlasterSellObject*, char*)
ENTITY_FACTORY(CreateGrenadeRegisteredObject, CSGrenadeObject, int*, int)
ENTITY_FACTORY(CreateMissileRegisteredObject, CSMissileObject, int*, int)
ENTITY_FACTORY(CreateSSonicSellRegisteredObject, CSSSonicSellObject, CSBlasterSellObject*, char*)
ENTITY_FACTORY(CSBoxObjectFactory, CSBoxObject, int*, int)
ENTITY_FACTORY(CreateFuncBoxRegisteredObject, CSBoxObject, int*, int)
ENTITY_FACTORY(VolumeBuhhObjectFactory, CSVolumeBuhhObject, CSVolumeBuhhObject*, char*)

ENTITY_FACTORY(CreateRegisteredItemFatality, CSPowerupItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredItemBoomerang, CSPowerupItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredItemProtector, CSPowerupItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredAmmoBullets, CSAmmoItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredAmmoShells, CSAmmoItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredAmmoRockets, CSAmmoItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredAmmoGrenades, CSAmmoItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredAmmoCells, CSAmmoItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredAmmoSlugs, CSAmmoItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredAmmoElektra, CSAmmoItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredItemArmorCombat, CSArmorItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredItemArmorBody, CSArmorItemObject, CSBaseItemObject*, char*)

ENTITY_FACTORY(FlagItemObjectFactory, CSFlagObject, CSFlagObject*, int)
ENTITY_FACTORY(CreateRegisteredTeamCtfRedFlag, CSFlagObject, CSFlagObject*, int)
ENTITY_FACTORY(CreateRegisteredTeamCtfBlueFlag, CSFlagObject, CSFlagObject*, int)
ENTITY_FACTORY(CreateRegisteredItemHealthSmall, CSHealthItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredItemHealth, CSHealthItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredItemHealthLarge, CSHealthItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredItemHealthMega, CSHealthItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredItemMedipack, CSMedicalPackObject, CSMedicalPackObject*, char*)
ENTITY_FACTORY(CreateMedicalPackRegisteredItemHealthMega, CSMedicalPackObject, int*, int)

ENTITY_FACTORY(CreateRegisteredWeaponPlasmagun, CSWeaponItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredWeaponSupershotgun, CSWeaponItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredWeaponLaserCannon, CSWeaponItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredWeaponMachinegun, CSWeaponItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredWeaponShotgun, CSWeaponItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredWeaponGrenadelauncher, CSWeaponItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredWeaponRocketlauncher, CSWeaponItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredWeaponRailgun, CSWeaponItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredWeaponHyperblaster, CSWeaponItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredWeaponSupersonic, CSWeaponItemObject, CSBaseItemObject*, char*)
ENTITY_FACTORY(CreateRegisteredWeaponElektra, CSWeaponItemObject, CSBaseItemObject*, char*)

ENTITY_FACTORY(BotObjectFactory, CSBotObject, int*, int)
ENTITY_FACTORY(CreateRegisteredAcarLanding, CSAirCarLandingObject, int*, int)
ENTITY_FACTORY(CreateRegisteredAcarPathCorner, CSAirCarPathCornerObject, CSAirCarPathCornerObject*, char*)
ENTITY_FACTORY(CreateRegisteredAirCarBirth, CSAirCarBirthObject, CSAirCarBirthObject*, char*)
ENTITY_FACTORY(CreateRegisteredBoxStack, CSBoxStackObject, int*, int)
ENTITY_FACTORY(CreateRegisteredKranPathCorner, CSCranPathCornerObject, CSCranPathCornerObject*, char*)
ENTITY_FACTORY(CreateRegisteredCranPathCorner, CSCranPathCornerObject, CSCranPathCornerObject*, int)

ENTITY_FACTORY(CreateRegisteredTriggerJumppad, CSJumpPadTriggerObject, CEntity*, char*)
ENTITY_FACTORY(CreateRegisteredTeleport, CSTeleportTriggerObject, CSMovedGeomModelObject*, char*)
ENTITY_FACTORY(CreateRegisteredMiscTeleporter, CSTeleportTriggerObject, CSMovedGeomModelObject*, char*)
ENTITY_FACTORY(CreateRegisteredTeleporter, CSTeleportTriggerObject, CSMovedGeomModelObject*, char*)
ENTITY_FACTORY(CreateRegisteredMiscTeleporterDest, CSTeleporterDestObject, int*, int)
ENTITY_FACTORY(CreateRegisteredTeamCpoint, CSTriggerObject, CSTriggerObject*, char*)
ENTITY_FACTORY(CreateRegisteredTriggerPush, CSTriggerPushObject, CSMovedGeomModelObject*, char*)

ENTITY_FACTORY(CreateRegisteredFuncBreakable, CSMGMBreakableObject, CSMGMBreakableObject*, char*)
ENTITY_FACTORY(CreateRegisteredFuncExplosive, CSMGMBreakableObject, CSMGMBreakableObject*, char*)
ENTITY_FACTORY(CreateRegisteredFuncButton, CSMGMButtonObject, CSMovedGeomModelObject*, char*)
ENTITY_FACTORY(CreateRegisteredFuncCran, CSMGMCranObject, CSMovedGeomModelObject*, char*)
ENTITY_FACTORY(CreateRegisteredFuncKran, CSMGMCranObject, CSMovedGeomModelObject*, char*)
ENTITY_FACTORY(CreateRegisteredFuncDoor, CSMGMDoorObject, CSMGMDoorObject*, char*)
ENTITY_FACTORY(CreateRegisteredFuncPlat, CSMGMPlatObject, CSMGMDoorObject*, char*)
ENTITY_FACTORY(CreateRegisteredFuncRotating, CSMGMRotateObject, CSMovedGeomModelObject*, char*)
ENTITY_FACTORY(CreateRegisteredFuncDoorRotating, CSMGMRotDoorObject, CSMGMRotDoorObject*, int)
ENTITY_FACTORY(CreateRegisteredFuncTrain, CSMGMTrainObject, CSMovedGeomModelObject*, char*)
ENTITY_FACTORY(CreateRegisteredFuncWall, CSMGMWallObject, CSMovedGeomModelObject*, char*)

ENTITY_FACTORY(CreateBotIdealWorldInstance, CSVPIdealBotObject, CSVPIdealBotObject*, char*)
ENTITY_FACTORY(CreateBotObject, CSVPIdealBotObject, CSVPIdealBotObject*, char*)
ENTITY_FACTORY(CreateRegisteredTorch, CSTorchObject, int*, int)
ENTITY_FACTORY(CreateRegisteredLightTorch, CSTorchObject, CEntity*, char*)
ENTITY_FACTORY(CreateRegisteredWorldspawn, CWorldspawn, CWorldspawn*, char*)
ENTITY_FACTORY(CreateRegisteredServerLight, CSLightObject, CSLightObject*, char*)
ENTITY_FACTORY(CreateRegisteredTargetSpeaker, CSSoundEmitter, CSSoundEmitter*, char*)
ENTITY_FACTORY(CreateRegisteredTriggerGravity, CSTriggerGravityObject, CSMovedGeomModelObject*, char*)
ENTITY_FACTORY(CreateRegisteredViewvoice, CSViewVoiceObject, CSViewVoiceObject*, char*)

#undef ENTITY_FACTORY
