#ifndef SHINE_ENGINE_BOT_INPUT_H
#define SHINE_ENGINE_BOT_INPUT_H

#include "startup.h"

struct CUserCmd;

// The non-polymorphic input base starts at +4, after the bot's vtable.
struct CBotInputController : ClientEffectGroup {
    CBotInputController();
    virtual ~CBotInputController();
    void UpdateBotCommandButtonStates(unsigned, CPlayerState*, CEntity*);
    void UpdateButtonTransitionBits(InputButton*, int);
    void SelectBotWeaponIfOwned(int, CPlayerState*, CEntity*);
    void UpdateBotViewAnglesAndMove(CEntity*, CUserCmd*);
    void BuildBotUserCmd(CUserCmd*, int, CEntity*);
    void ResetInputButtonState(InputButton*);
    void SendBotDebugPrintToClients(char*, int);
    CEntity* owner;
};
typedef char CheckBotInputController[sizeof(CBotInputController) == 0x904 ? 1 : -1];

#endif
