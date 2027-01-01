#ifndef SHINE_ENGINE_INPUT_BUTTONS_H
#define SHINE_ENGINE_INPUT_BUTTONS_H

#include "entity_client.h"
#include "startup.h"

// ClientEffectGroup::buttons slots and InputButton::flags, shared by bots.
enum ClientButton {
    MouseLook, TurnLeft, TurnRight, Forward, Back, LookUp, LookDown,
    MoveLeft, MoveRight, Strafe, Speed, Medipack, Jump, Attack, MoveUp, MoveDown
};
enum ClientButtonBits { Held = 1, Pressed = 2, Released = 4 };

enum UserCmdButton {
    BUTTON_ATTACK = 1, BUTTON_JUMP = 2, BUTTON_TALK = 8, BUTTON_WALK = 16
};

// VC6 narrows the signed short mask clears to an AND on the low byte.
static inline short& SignedCommandButtons(CUserCmd* cmd) {
    return reinterpret_cast<short&>(cmd->buttons);
}

// Clamp the caller's accumulators in place to preserve VC6's x87 spills.
static inline char ClampCommandMove(float& value) {
    if (value > 127) value = 127;
    else if (value < -128) value = -128;
    return (char)value;
}

static inline void PackCommandMovement(CUserCmd* cmd, InputButton* buttons,
                                       float& forward, float& right, float& up) {
    cmd->forward = ClampCommandMove(forward);
    cmd->right = ClampCommandMove(right);
    cmd->up = ClampCommandMove(up);
    if (buttons[Attack].flags & (Held | Pressed)) cmd->buttons |= BUTTON_ATTACK;
    buttons[Attack].flags &= ~Pressed;
    if (buttons[Jump].flags & (Held | Pressed)) cmd->buttons |= BUTTON_JUMP;
    buttons[Jump].flags &= ~Pressed;
}

#endif
