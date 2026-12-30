#include "../registration_targets.h"

struct CIdealExtendedDataVtable;
struct CIdealExtendedData {
    CIdealExtendedDataVtable* vtable;
    int active;
    int intArgs[4];
    unsigned unknown18[4];
    void* args[4];
    unsigned unknown38[12];
    unsigned factoryArg;                 // +0x68
    CIdealCircumstance* teamState;
};

struct TeamSoldier {
    CEntity* entity;
    int uniqueId;
    short number;
    unsigned char role;
    unsigned stateBits;
    int targetUniqueId;
    CEntity* target;
};
struct DomSoldier {
    CEntity* entity;
    int uniqueId;
    short number, secondaryNumber;
    int secondaryUniqueId;
    CEntity* secondary;
    float value14;
    CEntity* fallbackA;
    int fallbackAUniqueId;
    short fallbackANumber, fallbackBNumber;
    int fallbackBUniqueId;
    CEntity* fallbackB;
    unsigned stateBits;
    int targetUniqueId;
    CEntity* target;
};

struct CIdealXData_ASS_TeamInfo : CIdealExtendedData {
    CIdealXData_ASS_TeamInfo();
    int commander;
    TeamSoldier soldiers[24];
};
struct CIdealXData_CTF_TeamInfo : CIdealExtendedData {
    CIdealXData_CTF_TeamInfo();
    int commander;
    TeamSoldier soldiers[24];
};
struct CIdealXData_DOM_TeamInfo : CIdealExtendedData {
    CIdealXData_DOM_TeamInfo();
    int commander;
    DomSoldier soldiers[24];
};
struct CIdealXData_BotSay : CIdealExtendedData {
    CIdealXData_BotSay();
    int field70, field74, entryCount;
    void* entries[4096];
    struct { void *next, *prev; } buckets[256];
};
struct CIdealXData_EnemyPredict : CIdealExtendedData {
    CIdealXData_EnemyPredict();
    float times[32], points[32][3];
    int pointCount;
    float startTime, startPoint[3];
};

typedef char CheckExtendedDataSize[sizeof(CIdealExtendedData) == 0x70 ? 1 : -1];

// The extended-data registry passes just the first word through to the
// instance. Some callback declarations still describe the returned pointer
// as a 32-bit integer.
#define IDEAL_FACTORY(name, type, result)                 \
    extern "C" result __cdecl name(unsigned arg) {        \
        type* data = new type;                           \
        if (data)                                        \
            data->factoryArg = arg;                      \
        return (result)data;                             \
    }

IDEAL_FACTORY(CreateRegisteredIdealXDataASSTeamInfo, CIdealXData_ASS_TeamInfo, int)
IDEAL_FACTORY(CreateRegisteredIdealXDataBotSay, CIdealXData_BotSay, int)
IDEAL_FACTORY(CreateRegisteredIdealXDataCTFTeamInfo, CIdealXData_CTF_TeamInfo, int)
IDEAL_FACTORY(CreateRegisteredIdealXDataDOMTeamInfo, CIdealXData_DOM_TeamInfo, CIdealXData_DOM_TeamInfo*)
IDEAL_FACTORY(CreateRegisteredIdealXDataEnemyPredict, CIdealXData_EnemyPredict, int)

#undef IDEAL_FACTORY
