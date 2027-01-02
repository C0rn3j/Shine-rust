#include "ideal_internal_events.h"

extern "C" {
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
}

// Preserve the diagnostic text, including misspellings. Unrecognized subtypes
// leave the event prefix and its trailing slash in the output.
void GetIdealEventTypeName(char* dest, int type, int subtype) {
    if (!dest)
        return;
    *dest = '\0';
    switch (type) {
    case AI_EVT_NULL:
        strcpy(dest, "Null");
        break;
    case AI_EVT_CLOCK:
        strcpy(dest, "Clock");
        break;
    case AI_EVT_MGM_WORKING:
        strcpy(dest, "MGM_Working/");
        switch (subtype) {
        case IdealEvent::MoverOpen: strcat(dest, "Open"); break;
        case IdealEvent::MoverClose: strcat(dest, "Close"); break;
        case IdealEvent::MoverMovedToOpen: strcat(dest, "Moved_to_open"); break;
        case IdealEvent::MoverMovedToClose: strcat(dest, "Moved_to_close"); break;
        case IdealEvent::MoverBlocked: strcat(dest, "Bloked"); break;
        case IdealEvent::MoverStop: strcat(dest, "Stop"); break;
        case IdealEvent::MoverDuty: strcat(dest, "Duty_Event"); break;
        }
        break;
    case AI_EVT_EXPLOSION:
        strcpy(dest, "Babahhh/");
        switch (subtype) {
        case IdealEvent::ExplosionUnknown: strcat(dest, "Unknown"); break;
        case IdealEvent::ExplosionRocket: strcat(dest, "Rocket"); break;
        case IdealEvent::ExplosionMine: strcat(dest, "Mine"); break;
        case IdealEvent::ExplosionGrenade: strcat(dest, "Grenade"); break;
        case IdealEvent::ExplosionBarrel: strcat(dest, "Barrel"); break;
        }
        break;
    case AI_EVT_RICOCHET:
        strcpy(dest, "Ricochet");
        break;
    case AI_EVT_DAMAGE:
        strcpy(dest, "Damage/");
        switch (subtype) {
        case 0: strcat(dest, "Unknown"); break;
        case 1: strcat(dest, "Lawa"); break;
        case 2: strcat(dest, "Swim"); break;
        case 3: strcat(dest, "Fire"); break;
        case 4: strcat(dest, "Shock"); break;
        case 5: strcat(dest, "Piercing"); break;
        }
        break;
    case AI_EVT_KILL:
        strcpy(dest, "Kill/");
        switch (subtype) {
        case IdealEvent::KillSimple: strcat(dest, "Simple"); break;
        case IdealEvent::KillGibs: strcat(dest, "Gibs"); break;
        }
        break;
    case AI_EVT_VICTORY:
        strcpy(dest, "Victory");
        break;
    case AI_EVT_SELF_DAMAGE:
        strcpy(dest, "Self_Damage/");
        switch (subtype) {
        case 0: strcat(dest, "Light"); break;
        case 1: strcat(dest, "Medium"); break;
        case 2: strcat(dest, "Hard"); break;
        case 3: strcat(dest, "Critical"); break;
        }
        break;
    case AI_EVT_SELF_MOVEMENT:
        strcpy(dest, "Self_Movement/");
        switch (subtype) {
        case 0: strcat(dest, "Change_RPoint"); break;
        case 1: strcat(dest, "Change_Cluster"); break;
        case 2: strcat(dest, "Move"); break;
        }
        break;
    case AI_EVT_SELF_HEALTH:
        strcpy(dest, "Self_Health/");
        switch (subtype) {
        case 0: strcat(dest, "Full"); break;
        case 1: strcat(dest, "Medium"); break;
        case 2: strcat(dest, "Hard"); break;
        case 3: strcat(dest, "Critical"); break;
        }
        break;
    case AI_EVT_SELF_WEAPON:
        strcpy(dest, "Self_Weapon");
        break;
    case AI_EVT_SELF_AMMO:
        strcpy(dest, "Self_Ammo/");
        switch (subtype) {
        case 0: strcat(dest, "Full"); break;
        case 1: strcat(dest, "LessThanLow"); break;
        case 2: strcat(dest, "MoreThanLow"); break;
        case 3: strcat(dest, "NoAmmo"); break;
        }
        break;
    case AI_EVT_SELF_DIRECTIVE:
        strcpy(dest, "Self_Directive");
        break;
    case AI_EVT_WAYPOINT_PASSED:
        strcpy(dest, "WayPoint_Passed");
        break;
    case AI_EVT_WAYPOINT_IMPASSABLE:
        strcpy(dest, "WayPoint_Impassible");
        break;
    case AI_EVT_WAYPOINT_BAD:
        strcpy(dest, "WayPoint_Bad");
        break;
    case AI_EVT_WAYPOINT_NONE:
        strcpy(dest, "WayPoint_None");
        break;
    case AI_EVT_COMMANDER_DIRECTIVE:
        strcpy(dest, "Commander_Directive");
        break;
    case AI_EVT_COMMANDER_ORDER:
        strcpy(dest, "Commander_Order/");
        switch (subtype) {
        case 0: strcat(dest, "CTF_Im_Commader"); break;
        case 1: strcat(dest, "CTF_Im_Carrier"); break;
        case 2: strcat(dest, "CTF_Im_DefendBase"); break;
        case 3: strcat(dest, "CTF_Im_DefendCarrier"); break;
        case 4: strcat(dest, "CTF_Im_AttackEnemyCarrier"); break;
        case 5: strcat(dest, "CTF_Im_ReturnFlag"); break;
        case 6: strcat(dest, "CTF_Carrier"); break;
        case 7: strcat(dest, "CTF_DefendBase"); break;
        case 8: strcat(dest, "CTF_DefendCarrier"); break;
        case 9: strcat(dest, "CTF_AttackEnemyCarrier"); break;
        case 10: strcat(dest, "CTF_ReturnFlag"); break;
        case 11: strcat(dest, "CTF_Go"); break;
        case 12: strcat(dest, "CTF_SetAmplua"); break;
        case 13: strcat(dest, "CTF_Stop"); break;
        case 20: strcat(dest, "DOM_Im_Commader"); break;
        case 21: strcat(dest, "DOM_Im_FREE_WALKER"); break;
        case 22: strcat(dest, "DOM_Im_POINTS_DEFENDER"); break;
        case 23: strcat(dest, "DOM_Im_OWNER_DEFENDER"); break;
        case 24: strcat(dest, "DOM_Im_OTHER_ATTACKER"); break;
        case 25: strcat(dest, "DOM_Im_ATTACK_ENEMY_POINTS"); break;
        case 26: strcat(dest, "DOM_FREE_WALKER"); break;
        case 27: strcat(dest, "DOM_POINTS_DEFENDER"); break;
        case 28: strcat(dest, "DOM_OWNER_DEFENDER"); break;
        case 29: strcat(dest, "DOM_OTHER_ATTACKER"); break;
        case 30: strcat(dest, "DOM_ATTACK_ENEMY_POINTS"); break;
        case 31: strcat(dest, "DOM_Go"); break;
        case 32: strcat(dest, "DOM_SetAmplua"); break;
        case 33: strcat(dest, "DOM_Stop"); break;
        case 34: strcat(dest, "DOM_Set_Point"); break;
        case 35: strcat(dest, "DOM_Set_Enemy"); break;
        case 36: strcat(dest, "DOM_Set_Defended"); break;
        case 40: strcat(dest, "ASS_Im_Commader"); break;
        case 41: strcat(dest, "ASS_Im_Carrier"); break;
        case 42: strcat(dest, "ASS_Im_DefendBase"); break;
        case 43: strcat(dest, "ASS_Im_DefendCarrier"); break;
        case 44: strcat(dest, "ASS_Im_AttackEnemyCarrier"); break;
        case 45: strcat(dest, "ASS_Im_ReturnFlag"); break;
        case 46: strcat(dest, "ASS_Carrier"); break;
        case 47: strcat(dest, "ASS_DefendBase"); break;
        case 48: strcat(dest, "ASS_DefendCarrier"); break;
        case 49: strcat(dest, "ASS_AttackEnemyCarrier"); break;
        case 50: strcat(dest, "ASS_ReturnFlag"); break;
        case 51: strcat(dest, "ASS_Go"); break;
        case 52: strcat(dest, "ASS_SetAmplua"); break;
        case 53: strcat(dest, "ASS_Stop"); break;
        }
        break;
    case AI_EVT_COMMANDER_MESSAGE:
        strcpy(dest, "Commander_Message");
        break;
    case AI_EVT_COMMANDER_INFO:
        strcpy(dest, "Commander_Info/");
        switch (subtype) {
        case 0: strcat(dest, "I Carri A Flag"); break;
        case 1: strcat(dest, "I Was Prepared"); break;
        case 2: strcat(dest, "I Weak"); break;
        case 3: strcat(dest, "I See A Flag"); break;
        case 4: strcat(dest, "I In Battle"); break;
        case 5: strcat(dest, "I Have Lost A Flag"); break;
        }
        break;
    case AI_EVT_FIRE:
        strcpy(dest, "Fire/");
        switch (subtype) {
        case IdealEvent::FirePistol: strcat(dest, "PISTOL"); break;
        case IdealEvent::FireMachineGun: strcat(dest, "MACHINEGUN"); break;
        case IdealEvent::FireShotgun: strcat(dest, "SHOTGUN"); break;
        case IdealEvent::FireGrenadeLauncher: strcat(dest, "GLAUNCHER"); break;
        case IdealEvent::FireRifle: strcat(dest, "RIFLE"); break;
        case IdealEvent::FireRocketLauncher: strcat(dest, "RLAUNCHER"); break;
        case IdealEvent::FireHyperBlaster: strcat(dest, "HYPERBLASTER"); break;
        case IdealEvent::FireSupersonic: strcat(dest, "SUPERSONIC"); break;
        case IdealEvent::FireElektra: strcat(dest, "ELEKTRA"); break;
        }
        break;
    case AI_EVT_SOUND_RICOCHET:
        strcpy(dest, "Sound_Ricoshet");
        break;
    case AI_EVT_SOUND_LANDING:
        strcpy(dest, "Sound_Landing/");
        switch (subtype) {
        case IdealEvent::LandingGrenadeWall: strcat(dest, "Grenade_Wall"); break;
        case IdealEvent::LandingGrenadeFloor: strcat(dest, "Grenade_Floor"); break;
        case IdealEvent::LandingGrenadeCeiling: strcat(dest, "Grenade_Ceiling"); break;
        case IdealEvent::LandingGrenadePlayer: strcat(dest, "Grenade_Player"); break;
        case IdealEvent::LandingPlayerFall: strcat(dest, "Player_Fall"); break;
        case IdealEvent::LandingPlayerWalk: strcat(dest, "Player_Walk"); break;
        case IdealEvent::LandingPlayerTeleOut: strcat(dest, "Player_TeleOut"); break;
        }
        break;
    case AI_EVT_SOUND_SHOUT:
        strcpy(dest, "Sound_Shout");
        break;
    case AI_EVT_SOUND_DEVICE_WORKING:
        strcpy(dest, "Sound_Device_Working");
        break;
    case AI_EVT_INTERNAL:
        strcpy(dest, "Internal/");
        switch (subtype) {
        case IdealEvent::ChildCompleted: strcat(dest, "CompletionOfChildObjective"); break;
        case IdealEvent::UnderAttack: strcat(dest, "Under_Attack!"); break;
        case IdealEvent::EnemyAttacked: strcat(dest, "Enemy_Attacked!"); break;
        case IdealEvent::NeedToMove: strcat(dest, "NecessaryToGo_Kuda_Nito"); break;
        case IdealEvent::EnemyVisible: strcat(dest, "Enemy_Visible!"); break;
        case IdealEvent::EnemyNearby: strcat(dest, "Enemy_Nearby!"); break;
        }
        break;
    case AI_EVT_FORCED_MOVING:
        strcpy(dest, "Forced_Moving/");
        switch (subtype) {
        case 0: strcat(dest, "Lift"); break;
        case 1: strcat(dest, "JumpPad"); break;
        case 2: strcat(dest, "TriggerPush"); break;
        case 3: strcat(dest, "Teleport"); break;
        case 4: strcat(dest, "Buhhh"); break;
        case 5: strcat(dest, "KnockBack"); break;
        case 6: strcat(dest, "Friction"); break;
        case 7: strcat(dest, "SelfFriction"); break;
        }
        break;
    case AI_EVT_ITEM_ACTION:
        strcpy(dest, "Item_Action/");
        switch (subtype) {
        case IdealEvent::ItemBorn: strcat(dest, "Born"); break;
        case IdealEvent::ItemTake: strcat(dest, "Take"); break;
        case IdealEvent::ItemDrop: strcat(dest, "Drop"); break;
        case IdealEvent::ItemDead: strcat(dest, "Dead"); break;
        case IdealEvent::ItemLand: strcat(dest, "Land"); break;
        case IdealEvent::ItemReserved: strcat(dest, "Reserved"); break;
        }
        break;
    case AI_EVT_RESPAWN:
        strcpy(dest, "Respawn");
        break;
    case AI_EVT_SOUND_JUMP:
        strcpy(dest, "Sound_Jump");
        break;
    case AI_EVT_DISCONNECT:
        strcpy(dest, "Disconnect");
        break;
    case AI_EVT_CLIP_INFO:
        strcpy(dest, "ClipInfo/");
        switch (subtype) {
        case 0: strcat(dest, "Ahead_Wall"); break;
        case 1: strcat(dest, "Ahead_Breakaway"); break;
        case 2: strcat(dest, "Right_Breakaway"); break;
        case 3: strcat(dest, "Left_Breakaway"); break;
        case 4: strcat(dest, "WayPoint_Too_Highly"); break;
        }
        break;
    case AI_EVT_MISSILE_ENGINE:
        strcpy(dest, "MissileEngine/");
        switch (subtype) {
        case IdealEvent::EngineMissile: strcat(dest, "Missile"); break;
        case IdealEvent::EngineGrenade: strcat(dest, "Grenade"); break;
        case IdealEvent::EngineBlaster: strcat(dest, "Blaster"); break;
        case IdealEvent::EngineSupersonic: strcat(dest, "SSonic"); break;
        }
        break;
    case AI_EVT_TRIGGER_ACTION:
        strcpy(dest, "Trigger_Action/");
        switch (subtype) {
        case IdealEvent::TriggerDomSetTeam: strcat(dest, "DOM_SetTeam"); break;
        }
        break;
    case AI_EVT_TEAM_SAY:
        strcpy(dest, "TeamSay");
        break;
    case AI_EVT_SAY:
        strcpy(dest, "Say");
        break;
    case AI_EVT_COMBAT_ORDER:
        strcpy(dest, "CombatOrder/");
        switch (subtype) {
        case 0: strcat(dest, "ProtectPosition"); break;
        case 1: strcat(dest, "CTF_DefendFlag"); break;
        case 2: strcat(dest, "CTF_CarriFlag"); break;
        case 3: strcat(dest, "CTF_ReturnFlag"); break;
        case 4: strcat(dest, "CTF_DefendMe"); break;
        case 5: strcat(dest, "CTF_DefendCarrier"); break;
        case 6: strcat(dest, "CTF_FreeAttack"); break;
        case 11: strcat(dest, "DOM_ProtectPoint"); break;
        case 12: strcat(dest, "DOM_FreeAttack"); break;
        case 13: strcat(dest, "DOM_AttackPoints"); break;
        case 14: strcat(dest, "DOM_DefendMe"); break;
        case 21: strcat(dest, "ASS_DefendMe"); break;
        case 22: strcat(dest, "ASS_DefendFlag"); break;
        case 23: strcat(dest, "ASS_CarriFlag"); break;
        case 24: strcat(dest, "ASS_FreeAttack"); break;
        }
        break;
    case AI_EVT_EE_MAN_MESSAGE:
        strcpy(dest, "EE_MAN_Message");
        break;
    case AI_EVT_EE_WOMAN_MESSAGE:
        strcpy(dest, "EE_WOMAN_Message");
        break;
    case AI_EVT_END:
        strcpy(dest, "Bad!");
        break;
    default:
        strcpy(dest, "Unknown/Unknown");
        break;
    }
}
