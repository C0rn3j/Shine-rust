#include "../startup.h"

ShineArray g_materials;
UiComposite g_uiComposite;
ShineArray g_newServerMapNames;
ShineArray g_uiArray1029cd58;
ShineArray g_uiArray1029c680;
ShineArray g_uiArray1029c670;
ShineArray g_uiArray1029a360;
ShineArray g_uiArray1029a350;
ShineArray g_skinDefinitions;
ShineArray g_creditsStrings;
UiOwnedList g_uiOwnedList;
ShineArray g_soundEntries;

struct CSound {
    void* backend;
    int cvarsRegistered;
    char device[64];
    int suppressed, initialized;

    CSound() {
        backend = 0;
        cvarsRegistered = initialized = 0;
    }
};

CSound g_sound;
