#ifndef SHINE_ENGINE_IDEAL_EVENT_TYPES_H
#define SHINE_ENGINE_IDEAL_EVENT_TYPES_H

enum EIdealEventKind {
    AI_EVT_NULL = 0,
    AI_EVT_CLOCK = 1,
    AI_EVT_MGM_WORKING = 2,
    AI_EVT_EXPLOSION = 3,
    AI_EVT_RICOCHET = 4,
    AI_EVT_DAMAGE = 5,
    AI_EVT_KILL = 6,
    AI_EVT_VICTORY = 7,
    AI_EVT_SELF_DAMAGE = 8,
    AI_EVT_SELF_MOVEMENT = 9,
    AI_EVT_SELF_HEALTH = 10,
    AI_EVT_SELF_WEAPON = 11,
    AI_EVT_SELF_AMMO = 12,
    AI_EVT_SELF_DIRECTIVE = 13,
    AI_EVT_WAYPOINT_PASSED = 14,
    AI_EVT_WAYPOINT_IMPASSABLE = 15,
    AI_EVT_WAYPOINT_BAD = 16,
    AI_EVT_WAYPOINT_NONE = 17,
    AI_EVT_COMMANDER_DIRECTIVE = 18,
    AI_EVT_COMMANDER_ORDER = 19,
    AI_EVT_COMMANDER_MESSAGE = 20,
    AI_EVT_COMMANDER_INFO = 21,
    AI_EVT_FIRE = 22,
    AI_EVT_SOUND_RICOCHET = 23,
    AI_EVT_SOUND_LANDING = 24,
    AI_EVT_SOUND_SHOUT = 25,
    AI_EVT_SOUND_DEVICE_WORKING = 26,
    AI_EVT_INTERNAL = 27,
    AI_EVT_FORCED_MOVING = 28,
    AI_EVT_ITEM_ACTION = 29,
    AI_EVT_RESPAWN = 30,
    AI_EVT_SOUND_JUMP = 31,
    AI_EVT_DISCONNECT = 32,
    AI_EVT_CLIP_INFO = 33,
    AI_EVT_MISSILE_ENGINE = 34,
    AI_EVT_TEAM_SAY = 35,
    AI_EVT_SAY = 36,
    AI_EVT_TRIGGER_ACTION = 37,
    AI_EVT_COMBAT_ORDER = 38,
    AI_EVT_EE_MAN_MESSAGE = 39,
    AI_EVT_EE_WOMAN_MESSAGE = 40,
    AI_EVT_END = 255
};

// Subtypes are local to the event kind. Names follow GetIdealEventTypeName.
namespace IdealEvent {
    // Diagnostic event order differs from g_items for the last two weapons.
    enum FireSubtype {
        FirePistol = 0, FireMachineGun = 1, FireShotgun = 2, FireGrenadeLauncher = 3,
        FireRifle = 4, FireRocketLauncher = 5, FireHyperBlaster = 6,
        FireSupersonic = 7, FireElektra = 8
    };
    enum MoverSubtype {
        MoverOpen = 0,
        MoverClose = 1,
        MoverMovedToOpen = 2,
        MoverMovedToClose = 3,
        MoverBlocked = 4,
        MoverStop = 5,
        MoverDuty = 6
    };
    enum ExplosionSubtype {
        ExplosionUnknown = 0,
        ExplosionRocket = 1,
        ExplosionMine = 2,
        ExplosionGrenade = 3,
        ExplosionBarrel = 4
    };
    enum KillSubtype {
        KillSimple = 0,
        KillGibs = 1
    };
    enum LandingSubtype {
        LandingGrenadeWall = 0,
        LandingGrenadeFloor = 1,
        LandingGrenadeCeiling = 2,
        LandingGrenadePlayer = 3,
        LandingPlayerFall = 4,
        LandingPlayerWalk = 5,
        LandingPlayerTeleOut = 6
    };
    enum ItemSubtype {
        ItemBorn = 0,
        ItemTake = 1,
        ItemDrop = 2,
        ItemDead = 3,
        ItemLand = 4,
        ItemReserved = 5
    };
    enum EngineSubtype {
        EngineMissile = 0,
        EngineGrenade = 1,
        EngineBlaster = 2,
        EngineSupersonic = 3
    };
    enum TriggerSubtype {
        TriggerDomSetTeam = 0
    };
}

#endif
