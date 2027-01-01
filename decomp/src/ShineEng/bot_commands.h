#ifndef SHINE_ENGINE_BOT_COMMANDS_H
#define SHINE_ENGINE_BOT_COMMANDS_H

enum EWeaponId {
    WEAPON_PISTOL, WEAPON_MACHINEGUN, WEAPON_SHOTGUN, WEAPON_GRENADE_LAUNCHER,
    WEAPON_RIFLE, WEAPON_ROCKET_LAUNCHER, WEAPON_HYPERBLASTER, WEAPON_ELEKTRA,
    WEAPON_SUPERSONIC
};

namespace BotMovement {
    // CIdealWorld::actionButtons and allowedButtons use these masks.
    // CBotInputController translates them into button states and weapon requests.
    enum CommandButtons {
        ForwardButton = 4, BackButton = 8, LeftButton = 64, RightButton = 128,
        SpeedButton = 0x200, MedipackButton = 0x400, JumpButton = 0x800, AttackButton = 0x1000,
        UpButton = 0x2000, DownButton = 0x4000,
        PistolButton = 1 << (15 + WEAPON_PISTOL),
        MachinegunButton = 1 << (15 + WEAPON_MACHINEGUN),
        ShotgunButton = 1 << (15 + WEAPON_SHOTGUN),
        GrenadeLauncherButton = 1 << (15 + WEAPON_GRENADE_LAUNCHER),
        RifleButton = 1 << (15 + WEAPON_RIFLE),
        RocketLauncherButton = 1 << (15 + WEAPON_ROCKET_LAUNCHER),
        HyperblasterButton = 1 << (15 + WEAPON_HYPERBLASTER),
        ElektraButton = 1 << (15 + WEAPON_ELEKTRA),
        // The AI also requests slot 8, but the input controller stops at 7.
        SupersonicButton = 1 << (15 + WEAPON_SUPERSONIC)
    };

    // Combat scoring leaves the pistol and invalid selections unchanged.
    // Keep the switch: VC6 emits a jump table with a separate OR per weapon.
    static inline unsigned AddCombatWeaponRequest(unsigned buttons, int weapon) {
        switch (weapon) {
        case WEAPON_MACHINEGUN:       buttons |= MachinegunButton; break;
        case WEAPON_SHOTGUN:          buttons |= ShotgunButton; break;
        case WEAPON_RIFLE:            buttons |= RifleButton; break;
        case WEAPON_HYPERBLASTER:     buttons |= HyperblasterButton; break;
        case WEAPON_GRENADE_LAUNCHER: buttons |= GrenadeLauncherButton; break;
        case WEAPON_ROCKET_LAUNCHER:  buttons |= RocketLauncherButton; break;
        case WEAPON_SUPERSONIC:       buttons |= SupersonicButton; break;
        case WEAPON_ELEKTRA:          buttons |= ElektraButton; break;
        }
        return buttons;
    }
}

#endif
