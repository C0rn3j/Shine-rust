# Connected Effects & Entity Polish Handoff (Next Pass)

Connected behaviors in `ShineNative` (`shine-rust/src/`) identified for the next reverse/implementation pass:

## 1. World & Entity Area Portal Visibility Culling
- **Surface, Bot & Pickup Area Culling (`LoadedMap::render`, `WorldAreAreasConnected` `0x101282d0`)**: Extend `LoadedMap::render` to use `clusters_visible` / `area_portals.areas_connected` when culling static world surfaces, bots, pickups, and world effects behind closed `func_door` / `func_door_rotating` area portals.

## 2. Mover Targetname Triggering (`TriggerTargetEntitiesUse` `0x10112500`)
- **Targeted `func_door`, `func_door_rotating`, & `func_train` (`trigger_targets_depth`)**: Wire `trigger_targets_depth` in `src/frontend/map_view.rs` to activate/toggle targeted `func_door`, `func_door_rotating`, and `func_train` (`spawnflags & 2` / `targetname`) entities, matching `UseDoorEntity` / `UseTrainEntity`.

## 3. Third-Person Bot Crouch & Sonic Visuals
- **Bot Crouch State & Animation (`ClientSelectWeaponAnimationForMovement` `0x100110f0`)**: Drive `BotActor::crouching` during low-clearance navigation/combat and sample crouching `.sma`/`.sms` base actions alongside the `Waist` override.
- **Third-Person Sonic `SonicCloud.ses` (`0x52`)**: Spawn `SonicCloud.ses` (`0x56`) at Sonic projectile impact and muzzle flash for third-person bots firing weapon `8`.
