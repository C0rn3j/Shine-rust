#ifndef SHINE_ENGINE_INPUT_EVENTS_H
#define SHINE_ENGINE_INPUT_EVENTS_H

#include "startup.h"

struct InputBinding {
    int key, flags, pressed;
    float scale;
    char* command;
    int action;
    InputBinding* next;
};

struct InputButton {
    unsigned short field00;
    unsigned char flags, field03;
    float value;
};

typedef char CheckInputBinding[sizeof(InputBinding) == 28 ? 1 : -1];
typedef char CheckInputButton[sizeof(InputButton) == 8 ? 1 : -1];

struct InputButtons {
    InputButton turnLeft, turnRight, moveForward, moveBackward, turnUp, turnDown;
    InputButton moveLeft, moveRight, strafe, speed, field50, jump, fire, moveUp, moveDown;
};
extern InputButtons g_inputButtons;

struct CInputObject {
    CInputObject();
    virtual ~CInputObject();
    virtual int Initialize() { return 1; }
    virtual void Shutdown();
    virtual void InputClearBindingState();
    void InputQueueKeyDownEvent(int key, int shift, int alt, int ctrl);
    void InputQueueKeyUpEvent(int key);
    int field04;
};
typedef char CheckInputObject[sizeof(CInputObject) == 8 ? 1 : -1];

struct CSystemServiceBase {
    int initialized;
    CSystemServiceBase();
    virtual ~CSystemServiceBase();
    virtual int Initialize();
    virtual void Shutdown();
    virtual void Slot0c() {}
    virtual void Slot10() {}
    virtual void Slot14() {}
    virtual void Slot18() {}
    virtual int GetStatus() { return 0; }
    virtual void Slot20();
    void InputQueueEventType4(int button, int x, int y, int shift, int alt, int ctrl);
    void InputQueueEventType8(int button, int x, int y, int shift, int alt, int ctrl);
    void InputQueueEventType9(int button, int x, int y);
    void InputQueueEventType5(int button, int x, int y);
    void InputQueueEventType3(int x, int y);
};

struct CUserCmd;
struct CWin32JoystickBase {
    CWin32JoystickBase();
    virtual ~CWin32JoystickBase();
    virtual int Initialize();
    virtual void Shutdown();
    virtual void Slot0c(CUserCmd*) {}
    virtual void Slot10() {}
};

struct CWin32TrackerBase {
    CWin32TrackerBase();
    virtual ~CWin32TrackerBase();
    virtual int Initialize();
    virtual void Shutdown();
    virtual void Slot0c(int) {}
    virtual void Slot10() {}
};

#endif
