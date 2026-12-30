#include "binding_keys.h"

BindingKeyName g_bindingKeyNames[] = {
    {"esc", 27},
    {"leftarrow", 1002},
    {"rightarrow", 1003},
    {"uparrow", 1000},
    {"downarrow", 1001},
    {"space", 32},
    {"tab", 9},
    {"enter", 10},
    {"backspace", 8},
    {"pgup", 1004},
    {"pgdn", 1005},
    {"home", 1006},
    {"end", 1007},
    {"ins", 1008},
    {"del", 1009},
    {"alt", 1011},
    {"ctrl", 1010},
    {"shift", 1012},
    {"f1", 1013},
    {"f2", 1014},
    {"f3", 1015},
    {"f4", 1016},
    {"f5", 1017},
    {"f6", 1018},
    {"f7", 1019},
    {"f8", 1020},
    {"f9", 1021},
    {"f10", 1022},
    {"f11", 1023},
    {"f12", 1024},
    {"mousex", 1025},
    {"mousey", 1026},
    {"mousebutl", 1027},
    {"mousebutm", 1028},
    {"mousebutr", 1029},
    {"mousewheelup", 1033},
    {"mousewheeldown", 1034},
    {"pistolfire", 1031},
    {"pistolselect", 1032},
    {"pause", 1030},
    {"joybut0", 1040},
    {"joybut1", 1041},
    {"joybut2", 1042},
    {"joybut3", 1043},
    {"joybut4", 1044},
    {"joybut5", 1045},
    {"joybut6", 1046},
    {"joybut7", 1047},
    {"joybut8", 1048},
    {"joybut9", 1049},
    {"joybut10", 1050},
    {"joybut11", 1051},
    {"joybut12", 1052},
    {"joybut13", 1053},
    {"joybut14", 1054},
    {"joybut15", 1055},
    {0, 0}
};

extern "C" {

// Snapshot IDs 32 through 88 inclusive. LastEvent is the final pointer.
char* g_apszSnapshot_event_names[] = {
    "FirstEvent", "BulletMark", "GrenadeMark", "RocketMark",
    "BeamMgun", "BeamBlaster", "BeamSonic", "BeamMgunMark",
    "BeamBlasterMark", "BreakableMark", "BeamSonicMark", "TargetSpot",
    "BloodExplode", "BloodMark", "BloodFlow", "PlayerGibs",
    "WaterTouch", "WaterClear", "WaterUnder", "WaterLeave",
    "FallFar", "FallMedium", "FallShort", "Step4",
    "Step8", "Step12", "Step16", "ItemPickup",
    "ItemRespawn", "JumpPad", "Sound", "GlobalSound",
    "Pain", "CreateBodyQue", "TeleOut", "PlayerDeath",
    "PlayerJump", "PlayerSpawn", "PlayerAttack", "PowerupRegenerate",
    "WeaponFire", "SupersonicExplode", "FirePistol", "FireMachinegun",
    "FireShotgun", "FireGlauncher", "FireRlauncher", "FireRifle",
    "FireHyperblaster", "FireSupersonic", "CreateSonicCloud", "SonicPreFire",
    "CTF_RetFlag", "CTF_CapFlag", "PlayerGurp", "PulserMark",
    "LastEvent",
};

char* g_levelSearchPattern = "*.slv";

char* g_waypointHelp[] = {
    "Building of a reference map for bots.\n",
    " A format of the command:\n",
    " Buildrmap [n=NAME] [d=DEBUG_INFO]\n",
    "  NAME - alternate name for a reference map\n",
    "         (by default a map receives a name\n",
    "         LEVEL_NAME + \"_rmp.map\")\n",
    "  DEBUG_INFO - type of the debug information\n",
    "         of a map, registered in the file,\n",
    "         (d = 5 - to write all information)\n",
    0,
};

char* g_mapPattern = "*.slv";

char* g_botHelp[] = {
    "Creation new bot.                                  \n",
    "Parameters of a command:                           \n",
    "f=*** - to indicate a name of the file with the    \n",
    "        description of the bot AI-world            \n",
    "t=### - number of a command for which will play bot\n",
    "n=$$$$$$$$$$$$$ - bot name                         \n",
    0,
};

char* g_filePattern = "*.*";

char* g_consoleDownFrames[] = {
    "buttondn0", "buttondn1", "buttondn2", "buttondn3",
    "buttondn4", "buttondn5", "buttondn6", "buttondn7",
    "buttondn6", "buttondn5", "buttondn4", "buttondn3",
    "buttondn2", "buttondn1",
};

char* g_consoleUpFrames[] = {
    "buttonup0", "buttonup1", "buttonup2", "buttonup3",
    "buttonup4", "buttonup5", "buttonup6", "buttonup7",
    "buttonup6", "buttonup5", "buttonup4", "buttonup3",
    "buttonup2", "buttonup1",
};

char* g_gifSignatures[] = {
    "GIF87a", "GIF89a",
};

}
