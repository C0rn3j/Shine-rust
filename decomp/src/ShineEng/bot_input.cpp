#include "bot_input.h"
#include "bot_commands.h"
#include "entity_client.h"
#include "input_buttons.h"
#include "network_schedule.h"

extern "C" {
extern double g_dEngine_frame_delta_sec;
extern float g_flServer_game_time;
extern NetworkCvar g_cvar_cl_anglespeedkey, g_cvar_cl_movespeedkey;
extern NetworkCvar g_cvar_cl_sidespeed, g_cvar_cl_upspeed, g_cvar_cl_forwardspeed, g_cvar_cl_backspeed;
extern NetworkCvar g_cvar_TeamPlay;
extern CClient* g_pServer_clients;
extern int g_nServer_max_clients;
void __cdecl ApplyMedipackTacticalHealing(CEntity*);
int __cdecl SelectEntityNextWeapon(CEntity*, int);
void __cdecl ServerQueueCurrentClientFormattedPrint(int, int, const char*, ...);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
char* __cdecl strcat(char*, const char*);
}
#pragma intrinsic(strcat)
float UnpackAngle16BitToDegrees(float);
extern CClient* g_currentServerClient;

CBotInputController::CBotInputController() {
    owner = 0;
    ResetInputButtonState(&extraButton);
    ResetInputButtonState(&buttons[MouseLook]);
    ResetInputButtonState(&buttons[TurnLeft]);
    ResetInputButtonState(&buttons[TurnRight]);
    ResetInputButtonState(&buttons[Forward]);
    ResetInputButtonState(&buttons[Back]);
    ResetInputButtonState(&buttons[LookUp]);
    ResetInputButtonState(&buttons[LookDown]);
    ResetInputButtonState(&buttons[MoveLeft]);
    ResetInputButtonState(&buttons[MoveRight]);
    ResetInputButtonState(&buttons[Strafe]);
    ResetInputButtonState(&buttons[Speed]);
    ResetInputButtonState(&buttons[Medipack]);
    ResetInputButtonState(&buttons[Jump]);
    ResetInputButtonState(&buttons[Attack]);
    ResetInputButtonState(&buttons[MoveUp]);
    ResetInputButtonState(&buttons[MoveDown]);
    viewDelta[0] = 0;
    viewDelta[1] = viewDelta[2] = 0;
    field7c0 = 0;
}

CBotInputController::~CBotInputController() {}

void CBotInputController::UpdateBotCommandButtonStates(unsigned commands, CPlayerState* ps, CEntity* bot) {
#define UPDATE(button) \
    if (commands & (1 << (button - 1))) UpdateButtonTransitionBits(&buttons[button], 1); \
    else UpdateButtonTransitionBits(&buttons[button], 0)
    UPDATE(TurnLeft);
    UPDATE(TurnRight);
    UPDATE(Forward);
    UPDATE(Back);
    UPDATE(LookUp);
    UPDATE(LookDown);
    UPDATE(MoveLeft);
    UPDATE(MoveRight);
    UPDATE(Strafe);
    UPDATE(Speed);
    if (commands & BotMovement::MedipackButton) ApplyMedipackTacticalHealing(bot);
    UPDATE(Jump);
    UPDATE(Attack);
    UPDATE(MoveUp);
    UPDATE(MoveDown);
#undef UPDATE
    // Process every requested slot in order. The original stops before Supersonic.
    if (commands & BotMovement::PistolButton) SelectBotWeaponIfOwned(WEAPON_PISTOL, ps, bot);
    if (commands & BotMovement::MachinegunButton) SelectBotWeaponIfOwned(WEAPON_MACHINEGUN, ps, bot);
    if (commands & BotMovement::ShotgunButton) SelectBotWeaponIfOwned(WEAPON_SHOTGUN, ps, bot);
    if (commands & BotMovement::GrenadeLauncherButton) SelectBotWeaponIfOwned(WEAPON_GRENADE_LAUNCHER, ps, bot);
    if (commands & BotMovement::RifleButton) SelectBotWeaponIfOwned(WEAPON_RIFLE, ps, bot);
    if (commands & BotMovement::RocketLauncherButton) SelectBotWeaponIfOwned(WEAPON_ROCKET_LAUNCHER, ps, bot);
    if (commands & BotMovement::HyperblasterButton) SelectBotWeaponIfOwned(WEAPON_HYPERBLASTER, ps, bot);
    if (commands & BotMovement::ElektraButton) SelectBotWeaponIfOwned(WEAPON_ELEKTRA, ps, bot);
}

void CBotInputController::UpdateButtonTransitionBits(InputButton* button, int pressed) {
    if (pressed) {
        if (!(button->flags & Held))
            button->flags |= Held | Pressed;
    } else if (button->flags & Held) {
        button->flags &= ~Held;
        button->flags |= Released;
    }
}

void CBotInputController::SelectBotWeaponIfOwned(int id, CPlayerState* ps, CEntity*) {
    if (!owner || owner->deadFlag || id < 0 || id > 10) return;
    if (ps->stats[7] & (1 << id)) SelectEntityNextWeapon(owner, id);
}

void CBotInputController::UpdateBotViewAnglesAndMove(CEntity* bot, CUserCmd* cmd) {
    owner = bot;
    float step;
    if (buttons[Speed].flags & Held)
        step = g_dEngine_frame_delta_sec * g_cvar_cl_anglespeedkey.numericValue;
    else
        step = g_dEngine_frame_delta_sec;
    if (!(buttons[Strafe].flags & Held)) {
        bot->playerState->viewAngles[1] -= step * ClientInputConsumeButtonFraction(&buttons[TurnRight]);
        bot->playerState->viewAngles[1] += step * ClientInputConsumeButtonFraction(&buttons[TurnLeft]);
        bot->playerState->viewAngles[1] = UnpackAngle16BitToDegrees(bot->playerState->viewAngles[1]);
    }
    if (buttons[MouseLook].flags & Held) {
        bot->playerState->viewAngles[0] -= step * ClientInputConsumeButtonFraction(&buttons[Forward]);
        bot->playerState->viewAngles[0] += step * ClientInputConsumeButtonFraction(&buttons[Back]);
    }
    float up = ClientInputConsumeButtonFraction(&buttons[LookUp]);
    float down = ClientInputConsumeButtonFraction(&buttons[LookDown]);
    bot->playerState->viewAngles[0] -= step * up;
    bot->playerState->viewAngles[0] += step * down;
    if (bot->playerState->viewAngles[0] > 90) bot->playerState->viewAngles[0] = 90;
    if (bot->playerState->viewAngles[0] < -90) bot->playerState->viewAngles[0] = -90;
    bot->playerState->viewAngles[2] = 0;
    // Keep the pointer load inside the loop. The reference also preserves
    // the original base and index register order in VC6's angle load.
    CPlayerState*& ps = bot->playerState;
    for (int i = 0; i < 3; ++i)
        cmd->angles[i] = (short)(ps->viewAngles[i] * (65536.0f / 360.0f));
}

static inline float SpeedValue(NetworkCvar& var) { return var.numericValue; }

void CBotInputController::BuildBotUserCmd(CUserCmd* cmd, int, CEntity* bot) {
    if (!((unsigned)cmd & 3)) {
        for (int i = 0; i < sizeof(*cmd) / 4; ++i) ((int*)cmd)[i] = 0;
    } else {
        for (int i = 0; i < sizeof(*cmd); ++i) ((char*)cmd)[i] = 0;
    }
    frameDelta = g_dEngine_frame_delta_sec;
    UpdateBotViewAnglesAndMove(bot, cmd);
    float forward = 0, right = 0, up = 0;
    if (buttons[Strafe].flags & Held) {
        right += SpeedValue(g_cvar_cl_sidespeed) * ClientInputConsumeButtonFraction(&buttons[TurnRight]);
        right -= SpeedValue(g_cvar_cl_sidespeed) * ClientInputConsumeButtonFraction(&buttons[TurnLeft]);
    }
    right += SpeedValue(g_cvar_cl_sidespeed) * ClientInputConsumeButtonFraction(&buttons[MoveRight]);
    right -= SpeedValue(g_cvar_cl_sidespeed) * ClientInputConsumeButtonFraction(&buttons[MoveLeft]);
    up += SpeedValue(g_cvar_cl_upspeed) * ClientInputConsumeButtonFraction(&buttons[MoveUp]);
    up -= SpeedValue(g_cvar_cl_upspeed) * ClientInputConsumeButtonFraction(&buttons[MoveDown]);
    if (!(buttons[MouseLook].flags & Held)) {
        forward += SpeedValue(g_cvar_cl_forwardspeed) * ClientInputConsumeButtonFraction(&buttons[Forward]);
        forward -= SpeedValue(g_cvar_cl_backspeed) * ClientInputConsumeButtonFraction(&buttons[Back]);
    }
    if (!(buttons[Speed].flags & Held)) {
        forward *= g_cvar_cl_movespeedkey.numericValue;
        right *= g_cvar_cl_movespeedkey.numericValue;
        up *= g_cvar_cl_movespeedkey.numericValue;
    }
    PackCommandMovement(cmd, buttons, forward, right, up);
    cmd->serverTime = g_flServer_game_time;
}

void CBotInputController::ResetInputButtonState(InputButton* button) {
    button->down[0] = button->down[1] = 0;
    button->flags = 0;
    button->value = 0;
}

static inline int MessageLength(char* text) {
    int n = 0;
    while (text[n]) ++n;
    return n;
}

void CBotInputController::SendBotDebugPrintToClients(char* message, int teamOnly) {
    if (!message) return;
    CClient* saved = g_currentServerClient;
    if (*message == '"') {
        ++message;
        message[MessageLength(message) - 1] = 0;
    }
    char text[256];
    sprintf(text, "%c%s: ", 1, owner->playerState->netName);
    int limit = 254 - MessageLength(text);
    if (MessageLength(message) > limit) message[limit] = 0;
    strcat(text, message);
    strcat(text, "\n");
    CClient* client = g_pServer_clients;
    for (int i = 0; i < g_nServer_max_clients; ++i, ++client) {
        if (!client || !client->state || !client->active) continue;
        if (g_cvar_TeamPlay.integerValue && teamOnly &&
            client->playerState->persistent[1] != owner->teamNumber) continue;
        g_currentServerClient = client;
        ServerQueueCurrentClientFormattedPrint(0, 5, text);
    }
    g_currentServerClient = saved;
}
