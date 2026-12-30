#include "shine_object.h"

extern "C" {
char* g_botNames[] = {
    "Gregor", "LR300", "Baster", "Ron", "Mario", 0
};

// The random name selector stops at the preceding null. No caller for
// this second list has been identified.
char* g_alternateBotNames[] = {
    "T-DROID_NF002", "MxDx_ID_M2A", "DROID_MD", "SOLENOID",
    "Foocka_Yerundovaya", "Khrundel-Popsel", "Kazjopa", "Zuzlick_Masenhky",
    "Masjaka", "Pasjaka", "Kolobok", "Sir_BSOD", "SKYTALE_Jr", "On_Peredast", 0
};

// VC6 lays the bot field descriptors out after the two name lists.
ShineTypedFieldDescriptor botFields[] = {
    {"mangle", 0x5c, 5},
    {"team", 0x394, 2},
    {0, 0, 41}
};

ShineTypedFieldDescriptor botSaveFields[] = {
    {"LastCheckPARTIALGROUND_Time", 0x4ec, 2},
    {"BotInterfaceNum", 0x4f0, 0},
    {"bot_skill", 0x4fc, 2},
    {"bot_plan", 0x500, 0},
    {"bot_action", 0x504, 0},
    {0, 0, 41}
};
}
