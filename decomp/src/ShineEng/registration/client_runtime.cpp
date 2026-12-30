#include "../startup.h"

extern "C" void* __cdecl memset(void*, int, unsigned);
#pragma intrinsic(memset)

CClientGame g_clientGame;

struct FrameMediaObject {
    unsigned char fields00[0x160];
    float transform[4][3];
    unsigned char fields190[0x1c0];
    unsigned int flags;
    void* effector;
    void* lightFlare;
    unsigned char fields35c[0xa4];

    FrameMediaObject() {
        memset(transform, 0, sizeof(transform));
        flags = 0;
        effector = lightFlare = 0;
    }
};

FrameMediaObject g_frameMediaObjects[8];
CEntity g_weaponPredictionEntity;

// 10016330 has an empty body but retains its own .CRT$XCU entry.
struct ClientMediaStartup {
    ClientMediaStartup() {}
};
ClientMediaStartup g_clientMediaStartup;

ClientRuntime g_clientRuntime;

struct HudWeaponState {
    int fields00[3];
    int fields0c[3];
    int field18, pickupIcon;
    float field20, scale;
    unsigned char fields28[0x604];
    int fields62c[3];

    HudWeaponState() {
        pickupIcon = -1;
        fields00[0] = 0;
        fields00[1] = 0;
        fields00[2] = 0;
        field20 = 0;
        scale = 1;
        field18 = 0;
        fields62c[0] = 0;
        fields62c[1] = 0;
        fields62c[2] = 0;
    }
};
HudWeaponState g_hudWeaponState;
