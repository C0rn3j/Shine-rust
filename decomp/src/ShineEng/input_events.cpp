#include "input_events.h"
#include "entity_client.h"
#include "guard.h"
#include "world_collision.h"

extern "C" {
unsigned __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
int __cdecl strcmp(const char*, const char*);
void* __cdecl memset(void*, int, unsigned);
__declspec(dllimport) char* __cdecl _strlwr(char*);
extern int g_nIs_dedicated_server, g_clientSignonStage;
}

// EngineObjectTable is the global CEvent instance named by the guard strings.
extern EngineObjectTable g_objectTable;
extern ShineArray g_inputKeyBindings;
extern int g_nDebug_key_pressed, g_eKey_dest;
extern UiComposite g_uiComposite;
extern CConsole g_console;
extern ClientRuntime g_clientRuntime;
extern "C" ShineConsoleVariable g_cvar_con_Enable;
extern CCommandBuffer g_commandBuffer;
void HandleConsoleInputKeyAndAutocomplete();

// The command menu and taunt flags share the HUD receiver at 10299bb0.
struct InputHudView {
    int fields00[3], lastKey;
    unsigned char fields10[0x638 - 0x10];
    int tauntMenuActive;
    void CommandMenuHandleKeyDown(int key, int flags);
    void CommandMenuHandleKeyUp(int key, int flags);
    void ClientHudSetField08(int pressed);
};
extern InputHudView g_inputHud;

enum InputAction {
    Custom, Escape, Quit, ShowScores, TurnLeft, TurnRight, TurnUp, TurnDown,
    MoveLeft, MoveRight, MoveForward, MoveBackward, MoveUp, MoveDown, Jump,
    Fire, Strafe, Speed, Use, ToggleConsole, ToggleMenu, SizeUp, SizeDown,
    Screenshot, Switch0, Switch1, Switch2, Switch3, Switch4, Switch5, Switch6,
    Switch7, Weapon0, Weapon1, Weapon2, Weapon3, Weapon4, Weapon5, Weapon6,
    Weapon7, WeaponBest, WeaponPrev, WeaponNext, SwitchZoom, Pause, Weapon8
};

struct InputName {
    char* name;
    int action;
};

InputName g_inputNames[] = {
    {"escape", Escape}, {"turnleft", TurnLeft}, {"turnright", TurnRight},
    {"turnup", TurnUp}, {"turndown", TurnDown}, {"moveleft", MoveLeft},
    {"moveright", MoveRight}, {"moveup", MoveUp}, {"movedown", MoveDown},
    {"moveforward", MoveForward}, {"movebackward", MoveBackward},
    {"jump", Jump}, {"fire", Fire}, {"strafe", Strafe}, {"speed", Speed},
    {"use", Use}, {"quit", Quit}, {"showscores", ShowScores},
    {"sizeup", SizeUp}, {"sizedown", SizeDown}, {"screenshot", Screenshot},
    {"switch0", Switch0}, {"switch1", Switch1}, {"switch2", Switch2},
    {"switch3", Switch3}, {"switch4", Switch4}, {"switch5", Switch5},
    {"switch6", Switch6}, {"switch7", Switch7}, {"weapon0", Weapon0},
    {"weapon1", Weapon1}, {"weapon2", Weapon2}, {"weapon3", Weapon3},
    {"weapon4", Weapon4}, {"weapon5", Weapon5}, {"weapon6", Weapon6},
    {"weapon7", Weapon7}, {"weapon_best", WeaponBest}, {"weapon_prev", WeaponPrev},
    {"weapon_next", WeaponNext}, {"switch_zoom", SwitchZoom},
    {"toggleconsole", ToggleConsole}, {"togglemenu", ToggleMenu},
    {"pause", Pause}, {"weapon8", Weapon8}, {0, 0}
};

char g_shiftedKeys[96] = {
    ' ', '!', '"', '#', '$', '%', '&', '"', '(', ')', '*', '+', '<', '_', '>', '?',
    ')', '!', '@', '#', '$', '%', '^', '&', '*', '(', ':', ':', '<', '+', '>', '?',
    '@', 'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O',
    'P', 'Q', 'R', 'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z', '{', '|', '}', '^', '_',
    '~', 'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O',
    'P', 'Q', 'R', 'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z', '{', '|', '}', '~', 127
};

struct InputButtons {
    InputButton turnLeft, turnRight, moveForward, moveBackward, turnUp, turnDown;
    InputButton moveLeft, moveRight, strafe, speed, field50, jump, fire, moveUp, moveDown;
};
extern InputButtons g_inputButtons;

static inline InputBinding*& Binding(int key) {
    return static_cast<InputBinding**>(g_inputKeyBindings.data)[key];
}

static inline void* Allocate(int bytes) {
    if (!bytes)
        return 0;
    return g_pMemoryAllocator->Allocate(bytes, (unsigned)"malloc");
}

int EngineObjectTable::InputLookupKeyName(char* name) {
    int i = 0;
    _strlwr(name);
    for (; g_inputNames[i].name; ++i)
        if (!strcmp(g_inputNames[i].name, name))
            return g_inputNames[i].action;
    return 0;
}

void EngineObjectTable::InputRegisterKeyBinding(int key, int flags, char* name,
                                               float scale, char* command) {
    SHINE_GUARD("CEvent::mfBind") {
        InputBinding* head;
        int oldCount = g_inputKeyBindings.count;
        if (oldCount - 1 < key) {
            g_inputKeyBindings.count = g_inputKeyBindings.capacity = key + 1;
            void* oldData = g_inputKeyBindings.data;
            g_inputKeyBindings.data = g_pMemoryAllocator->Reallocate(
                oldData, g_inputKeyBindings.count * sizeof(InputBinding*),
                (unsigned)"TArray");
            for (; oldCount < g_inputKeyBindings.count; ++oldCount)
                Binding(oldCount) = 0;
            lastKey = key;
        } else if ((head = Binding(key))) {
            // Only the head participates in rebinding. The original copies
            // into a fixed local buffer before comparing the modifier flags.
            char lower[32];
            strcpy(lower, name);
            _strlwr(lower);
            if (head->flags == flags) {
                if (strcmp(head->command, lower)) {
                    g_pEngineHost->PrintFormatted(3, "Rebinding key %d from '%s' to '%s'...\n",
                                                  key, head->command, name);
                    if (head->command)
                        g_pMemoryAllocator->Free(head->command);
                    head->command = (char*)Allocate(strlen(name) + 1);
                    strcpy(head->command, name);
                    head->action = InputLookupKeyName(name);
                }
                return;
            }
        }

        InputBinding* binding = (InputBinding*)Allocate(sizeof(InputBinding));
        memset(binding, 0, sizeof(InputBinding));
        InputBinding* next = Binding(key);
        Binding(key) = binding;
        if (next)
            binding->next = next;
        binding->pressed = 0;
        binding->key = key;
        binding->flags = flags;
        binding->scale = scale;
        binding->action = InputLookupKeyName(name);
        char* text = binding->action ? name : command;
        binding->command = (char*)Allocate(strlen(text) + 1);
        strcpy(binding->command, text);
    } SHINE_UNGUARD
}

void EngineObjectTable::InputClearKeyBindingChain(int key) {
    SHINE_GUARD("CEvent::mfUnBind") {
        InputBinding* binding = Binding(key);
        if (binding) {
            Binding(key) = 0;
            while (binding) {
                InputBinding* next = binding->next;
                if (binding->command)
                    g_pMemoryAllocator->Free(binding->command);
                g_pMemoryAllocator->Free(binding);
                binding = next;
            }
        }
    } SHINE_UNGUARD
}

void EngineObjectTable::ClearObjectFields4And8() {
    writeIndex = readIndex = 0;
}

static inline void ToggleInputMenu() {
    if (g_clientSignonStage == 4 && g_clientRuntime.enabled == 2)
        g_uiComposite.UiSetMenuState(2);
    else
        g_uiComposite.UiSetMenuState(1);
}

static inline int MatchesModifiers(InputBinding* binding, int modifiers) {
    return !binding->flags || (binding->flags & 8) || (binding->flags & 7) == modifiers;
}

void EngineObjectTable::InputDispatchQueuedEvents() {
    SHINE_GUARD("CEvent::mfSend") {
        if (g_nIs_dedicated_server) {
            HandleConsoleInputKeyAndAutocomplete();
            return;
        }
        if (g_clientSignonStage > 0 && g_clientSignonStage != 4)
            return;
        while (writeIndex != readIndex) {
            int index = readIndex;
            readIndex = (readIndex + 1) & 255;
            InputEvent& event = events[index];
            InputBinding* binding;
            int key;
            if (g_eKey_dest == 1) {
                if (eventTypes[index] != 1)
                    continue;
                key = event.x;
                if (key <= lastKey && Binding(key)) {
                    int action = Binding(key)->action;
                    if (action == ToggleMenu) {
                        ToggleInputMenu();
                        continue;
                    }
                    if (g_worldCollision.bsp &&
                        (action == ToggleConsole || action == Escape)) {
                        g_eKey_dest = 0;
                        continue;
                    }
                }
                g_console.HandleConsoleKeyInput(key);
            } else if (g_eKey_dest == 5) {
                switch (eventTypes[index]) {
                case 1: g_inputHud.CommandMenuHandleKeyDown(event.x, event.y); break;
                case 2: g_inputHud.CommandMenuHandleKeyUp(event.x, event.y); break;
                }
            } else if (g_eKey_dest == 3) {
                switch (eventTypes[index]) {
                case 1: g_uiComposite.UIMenuDispatchKey(event.x, event.y); break;
                case 2: g_uiComposite.UIMenuDispatchCharacter(event.x); break;
                case 3: g_uiComposite.UIMenuDispatchPointerMove(event.x, event.y); break;
                case 4: g_uiComposite.UIMenuDispatchPointerPress(event.x, event.y, event.button); break;
                case 5: g_uiComposite.UIMenuDispatchPointerRelease(event.x, event.y, event.button); break;
                case 8:
                    key = event.button + 0x406;
                    if (key <= lastKey && Binding(key))
                        g_uiComposite.UIMenuDispatchPointerPress(event.x, event.y, Binding(key)->key);
                    break;
                }
            } else {
                switch (eventTypes[index]) {
                case 1:
                    g_inputHud.lastKey = event.x;
                    if (g_inputHud.tauntMenuActive && event.x >= '1' && event.x <= '9')
                        break;
                    if (event.x <= lastKey) {
                        for (binding = Binding(event.x); binding; binding = binding->next) {
                            if (MatchesModifiers(binding, event.y) && (binding->action || !binding->pressed)) {
                                InputDispatchBindingAction(binding, 1);
                                binding->pressed = 1;
                            }
                        }
                    }
                    break;
                case 2:
                    if (event.x <= lastKey) {
                        for (binding = Binding(event.x); binding; binding = binding->next) {
                            InputDispatchBindingAction(binding, 0);
                            binding->pressed = 0;
                        }
                    }
                    break;
                case 3:
                    InputDispatchMouseMotionAxes(event.x, event.y);
                    break;
                case 4:
                    key = event.button + 0x403;
                    if (key <= lastKey && (binding = Binding(key))) {
                        for (; binding; binding = binding->next) {
                            if (MatchesModifiers(binding, event.modifiers)) {
                                InputDispatchBindingAction(binding, 1);
                                binding->pressed = 1;
                            }
                        }
                    }
                    break;
                case 5:
                    // Button release clears only the head, unlike key release.
                    if (event.button + 0x403 <= lastKey && (binding = Binding(event.button + 0x403))) {
                        InputDispatchBindingAction(binding, 0);
                        binding->pressed = 0;
                    }
                    break;
                case 8:
                    key = event.button + 0x406;
                    if (key <= lastKey && Binding(key))
                        InputDispatchAlternateBindingAction(Binding(key), event.x, event.y, 1);
                    break;
                case 9:
                    key = event.button + 0x406;
                    if (key <= lastKey && Binding(key))
                        InputDispatchAlternateBindingAction(Binding(key), event.x, event.y, 0);
                    break;
                }
            }
        }
    } SHINE_UNGUARD
}

void EngineObjectTable::InputUpdateButtonTransitionFlags(InputButton* button, int pressed,
                                                        int x, int y) {
    if (pressed) {
        if (!(button->flags & 1))
            button->flags |= 3;
    } else if (button->flags & 1) {
        button->flags &= ~1;
        button->flags |= 4;
    }
}

void EngineObjectTable::InputDispatchBindingAction(InputBinding* binding, int pressed) {
    switch (binding->action) {
    case TurnLeft: InputUpdateButtonTransitionFlags(&g_inputButtons.turnLeft, pressed); break;
    case TurnRight: InputUpdateButtonTransitionFlags(&g_inputButtons.turnRight, pressed); break;
    case MoveForward: InputUpdateButtonTransitionFlags(&g_inputButtons.moveForward, pressed); break;
    case MoveBackward: InputUpdateButtonTransitionFlags(&g_inputButtons.moveBackward, pressed); break;
    case MoveLeft: InputUpdateButtonTransitionFlags(&g_inputButtons.moveLeft, pressed); break;
    case MoveRight: InputUpdateButtonTransitionFlags(&g_inputButtons.moveRight, pressed); break;
    case MoveUp: InputUpdateButtonTransitionFlags(&g_inputButtons.moveUp, pressed); break;
    case MoveDown: InputUpdateButtonTransitionFlags(&g_inputButtons.moveDown, pressed); break;
    case TurnUp: InputUpdateButtonTransitionFlags(&g_inputButtons.turnUp, pressed); break;
    case TurnDown: InputUpdateButtonTransitionFlags(&g_inputButtons.turnDown, pressed); break;
    case Jump: InputUpdateButtonTransitionFlags(&g_inputButtons.jump, pressed); break;
    case Fire: InputUpdateButtonTransitionFlags(&g_inputButtons.fire, pressed); break;
    case Weapon0: if (pressed) g_commandBuffer.CommandBufferAppendText("weapon 0"); break;
    case Weapon1: if (pressed) g_commandBuffer.CommandBufferAppendText("weapon 1"); break;
    case Weapon2: if (pressed) g_commandBuffer.CommandBufferAppendText("weapon 2"); break;
    case Weapon3: if (pressed) g_commandBuffer.CommandBufferAppendText("weapon 3"); break;
    case Weapon4: if (pressed) g_commandBuffer.CommandBufferAppendText("weapon 4"); break;
    case Weapon5: if (pressed) g_commandBuffer.CommandBufferAppendText("weapon 5"); break;
    case Weapon6: if (pressed) g_commandBuffer.CommandBufferAppendText("weapon 6"); break;
    case Weapon7: if (pressed) g_commandBuffer.CommandBufferAppendText("weapon 7"); break;
    case Weapon8:
    case WeaponBest: if (pressed) g_commandBuffer.CommandBufferAppendText("weapon 8"); break;
    case WeaponPrev: if (pressed) g_commandBuffer.CommandBufferAppendText("weapprev\n"); break;
    case WeaponNext: if (pressed) g_commandBuffer.CommandBufferAppendText("weapnext\n"); break;
    case SizeUp: if (pressed) g_commandBuffer.CommandBufferAppendText("sizeup\n"); break;
    case SizeDown: if (pressed) g_commandBuffer.CommandBufferAppendText("sizedown\n"); break;
    case SwitchZoom:
        if (binding->pressed != pressed) {
            if (pressed)
                g_commandBuffer.CommandBufferAppendText("zoomon\n");
            else
                g_commandBuffer.CommandBufferAppendText("zoomoff\n");
        }
        break;
    case Screenshot: if (pressed) g_commandBuffer.CommandBufferAppendText("screenshot\n"); break;
    case Strafe: InputUpdateButtonTransitionFlags(&g_inputButtons.strafe, pressed); break;
    case Use: if (pressed) g_commandBuffer.CommandBufferAppendText("usemedipack"); break;
    case Speed: InputUpdateButtonTransitionFlags(&g_inputButtons.speed, pressed); break;
    case ToggleMenu: if (pressed) ToggleInputMenu(); break;
    case ShowScores: g_inputHud.ClientHudSetField08(pressed); break;
    case ToggleConsole:
        if (pressed) {
            if (g_cvar_con_Enable.integerValue)
                g_console.CConsole::ActivateInput();
            else
                g_uiComposite.UiSetMenuState(3);
        }
        break;
    case Quit: g_commandBuffer.CommandBufferAppendText("quit\n"); break;
    case Pause: if (pressed) g_commandBuffer.CommandBufferAppendText(binding->command); break;
    case Custom: if (pressed) g_commandBuffer.CommandBufferAppendText(binding->command); break;
    }
}

void EngineObjectTable::InputDispatchAlternateBindingAction(InputBinding* binding, int x, int y,
                                                           int pressed) {
    switch (binding->action) {
    case Jump: InputUpdateButtonTransitionFlags(&g_inputButtons.jump, pressed); break;
    case Fire: InputUpdateButtonTransitionFlags(&g_inputButtons.fire, pressed, x, y); break;
    case Weapon0: if (pressed) g_commandBuffer.CommandBufferAppendText("weapon 0"); break;
    case Weapon1: if (pressed) g_commandBuffer.CommandBufferAppendText("weapon 1"); break;
    case Weapon2: if (pressed) g_commandBuffer.CommandBufferAppendText("weapon 2"); break;
    case Weapon3: if (pressed) g_commandBuffer.CommandBufferAppendText("weapon 3"); break;
    case Weapon4: if (pressed) g_commandBuffer.CommandBufferAppendText("weapon 4"); break;
    case Weapon5: if (pressed) g_commandBuffer.CommandBufferAppendText("weapon 5"); break;
    case Weapon6: if (pressed) g_commandBuffer.CommandBufferAppendText("weapon 6"); break;
    case Weapon7: if (pressed) g_commandBuffer.CommandBufferAppendText("weapon 7"); break;
    case WeaponBest: if (pressed) g_commandBuffer.CommandBufferAppendText("weapon 8"); break;
    case WeaponPrev: if (pressed) g_commandBuffer.CommandBufferAppendText("weapprev\n"); break;
    case WeaponNext: if (pressed) g_commandBuffer.CommandBufferAppendText("weapnext\n"); break;
    case SwitchZoom:
        if (binding->pressed != pressed) {
            if (!pressed)
                g_commandBuffer.CommandBufferAppendText("zoomoff\n");
            else
                g_commandBuffer.CommandBufferAppendText("zoomon\n");
        }
        break;
    case Speed: InputUpdateButtonTransitionFlags(&g_inputButtons.speed, pressed); break;
    case Use: if (pressed) g_commandBuffer.CommandBufferAppendText("usemedipack"); break;
    case ToggleMenu: if (pressed) ToggleInputMenu(); break;
    case ShowScores: g_inputHud.ClientHudSetField08(pressed); break;
    case ToggleConsole: if (pressed) g_console.CConsole::ActivateInput(); break;
    }
}

void EngineObjectTable::InputAccumulateAxisValue(InputButton* button, float delta) {
    if (delta != 0.0f)
        button->value += delta;
}

void EngineObjectTable::InputDispatchBindingAxis(InputBinding* binding, float delta) {
    switch (binding->action) {
    case TurnLeft: InputAccumulateAxisValue(&g_inputButtons.turnLeft, delta); break;
    case TurnRight: InputAccumulateAxisValue(&g_inputButtons.turnRight, delta); break;
    case TurnUp: InputAccumulateAxisValue(&g_inputButtons.turnUp, delta); break;
    case TurnDown: InputAccumulateAxisValue(&g_inputButtons.turnDown, delta); break;
    case MoveForward: InputAccumulateAxisValue(&g_inputButtons.moveForward, delta); break;
    case MoveBackward: InputAccumulateAxisValue(&g_inputButtons.moveBackward, delta); break;
    case MoveLeft: InputAccumulateAxisValue(&g_inputButtons.moveLeft, delta); break;
    case MoveRight: InputAccumulateAxisValue(&g_inputButtons.moveRight, delta); break;
    case MoveUp: InputAccumulateAxisValue(&g_inputButtons.moveUp, delta); break;
    case MoveDown: InputAccumulateAxisValue(&g_inputButtons.moveDown, delta); break;
    }
}

void EngineObjectTable::InputDispatchMouseMotionAxes(int dx, int dy) {
    InputBinding* binding;
    if (lastKey >= 0x401 && (binding = Binding(0x401)) && (binding->flags & 0x40)) {
        float scale = binding->scale;
        if (!scale)
            scale = 1.0f;
        InputDispatchBindingAxis(binding, dx * scale);
    }
    if (lastKey >= 0x402 && (binding = Binding(0x402)) && (binding->flags & 0x40)) {
        float scale = binding->scale;
        if (!scale)
            scale = 1.0f;
        InputDispatchBindingAxis(binding, -(dy * scale));
    }
}

CInputObject::CInputObject() {
    InputClearBindingState();
}

CInputObject::~CInputObject() { Shutdown(); }
void CInputObject::Shutdown() {}

void CInputObject::InputClearBindingState() {
    g_objectTable.writeIndex = g_objectTable.readIndex = 0;
    // The highest registered key is skipped.
    for (int i = 0; i < g_objectTable.lastKey; ++i)
        for (InputBinding* b = Binding(i); b; b = b->next)
            b->pressed = 0;
}

static inline int ModifierFlags(int shift, int alt, int ctrl) {
    return (shift ? 1 : 0) | (alt ? 4 : 0) | (ctrl ? 2 : 0);
}

void CInputObject::InputQueueKeyDownEvent(int key, int shift, int alt, int ctrl) {
    EngineObjectTable& queue = g_objectTable;
    int flags = ModifierFlags(shift, alt, ctrl);
    queue.modifiers = flags;
    int code = key;
    queue.eventTypes[queue.writeIndex] = 1;
    g_nDebug_key_pressed = key;
    if (shift && code >= 32 && code < 128)
        code = g_shiftedKeys[code - 32];
    queue.events[queue.writeIndex].x = code;
    queue.events[queue.writeIndex].y = flags;
    queue.keyDown[code] = 1;
    queue.writeIndex = (queue.writeIndex + 1) & 255;
}

void CInputObject::InputQueueKeyUpEvent(int key) {
    EngineObjectTable& queue = g_objectTable;
    g_nDebug_key_pressed = 0;
    queue.eventTypes[queue.writeIndex] = 2;
    queue.events[queue.writeIndex].x = key;
    queue.keyDown[key] = 0;
    queue.events[queue.writeIndex].y = 0;
    queue.writeIndex = (queue.writeIndex + 1) & 255;
}

CSystemServiceBase::CSystemServiceBase() {}
CSystemServiceBase::~CSystemServiceBase() { Shutdown(); }
void CSystemServiceBase::Shutdown() {}
void CSystemServiceBase::Slot20() {}

static inline void QueuePress(int type, int button, int x, int y, int shift, int alt, int ctrl) {
    EngineObjectTable& queue = g_objectTable;
    int flags = ModifierFlags(shift, alt, ctrl);
    queue.modifiers = flags;
    queue.eventTypes[queue.writeIndex] = type;
    queue.events[queue.writeIndex].x = x;
    queue.events[queue.writeIndex].y = y;
    queue.events[queue.writeIndex].button = button;
    queue.events[queue.writeIndex].modifiers = flags;
    queue.writeIndex = (queue.writeIndex + 1) & 255;
}

void CSystemServiceBase::InputQueueEventType4(int button, int x, int y, int shift, int alt, int ctrl) {
    QueuePress(4, button, x, y, shift, alt, ctrl);
}

void CSystemServiceBase::InputQueueEventType8(int button, int x, int y, int shift, int alt, int ctrl) {
    QueuePress(8, button, x, y, shift, alt, ctrl);
}

static inline void QueueRelease(int type, int button, int x, int y) {
    EngineObjectTable& queue = g_objectTable;
    queue.eventTypes[queue.writeIndex] = type;
    queue.events[queue.writeIndex].x = x;
    queue.events[queue.writeIndex].y = y;
    queue.events[queue.writeIndex].button = button;
    queue.writeIndex = (queue.writeIndex + 1) & 255;
}

void CSystemServiceBase::InputQueueEventType9(int button, int x, int y) {
    QueueRelease(9, button, x, y);
}

void CSystemServiceBase::InputQueueEventType5(int button, int x, int y) {
    QueueRelease(5, button, x, y);
}

void CSystemServiceBase::InputQueueEventType3(int x, int y) {
    EngineObjectTable& queue = g_objectTable;
    queue.eventTypes[queue.writeIndex] = 3;
    queue.events[queue.writeIndex].x = x;
    queue.events[queue.writeIndex].y = y;
    queue.writeIndex = (queue.writeIndex + 1) & 255;
}

CWin32JoystickBase::CWin32JoystickBase() {}
CWin32JoystickBase::~CWin32JoystickBase() { Shutdown(); }
void CWin32JoystickBase::Shutdown() {}

CWin32TrackerBase::CWin32TrackerBase() {}
CWin32TrackerBase::~CWin32TrackerBase() { Shutdown(); }
void CWin32TrackerBase::Shutdown() {}
