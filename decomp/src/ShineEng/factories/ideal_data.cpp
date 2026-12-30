#include "../registration_targets.h"
#include "../ideal_xdata.h"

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
