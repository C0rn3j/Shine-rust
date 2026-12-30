#ifndef SHINE_ENGINE_STARTUP_H
#define SHINE_ENGINE_STARTUP_H

#include "eng_types.h"
#include "commands.h"
#include "registry.h"
#include "static_arrays.h"
#include "pointer_array.h"
#include "factories/entity.h"
#include "world_events.h"

struct ClientSpriteObject : ShineIntrusiveLink {
    unsigned char state[0x12c];
};

struct ClientMarkObject : ShineIntrusiveLink {
    unsigned char state[0x108];
};

// Storage for the global objects whose out-of-line methods are still
// being recovered. Only fields used by the reconstructed code are named.
struct CClientGame {
    CClientGame();
    ~CClientGame();
    int latestSnapshot;
    void* mediaGroups[101];
    ShineArray lightStyles;
    unsigned char pvs[0x1000];
    ShineArray dynamicLights;
    int fields11b0[2];
    ShineIntrusiveLink activeSprites;
    ClientSpriteObject sprites[384];
    ClientSpriteObject* freeSprites;
    ShineIntrusiveLink activeMarks;
    ClientMarkObject marks[200];
    ClientMarkObject* freeMarks;
    ShineArray clientObjects;
    unsigned char fields2b45c[0x80];
    ShineArray visibleObjects;
    unsigned char fields2b4e8[0x50];
    ShineArray trailNodes;
    unsigned char fields2b544[0x429e4 - 0x2b544];
    ShineArray sceneEntities;
    ShineArray renderSprites;
    unsigned char fields429fc[0x84];
};

typedef char CheckClientGameSize[sizeof(CClientGame) == 0x42a80 ? 1 : -1];

struct RenderEffectParams {
    RenderEffectParams();
    virtual ~RenderEffectParams();
    float v04[3], v10[3], v1c[3], v28[3], field34;
    float v38[3], v44[3], v50[3], v5c[3];
};

struct ClientEffectGroup {
    unsigned char fields00[0x7c4];
    RenderEffectParams first, second, third;
};

struct ClientRuntime {
    ClientRuntime();
    ~ClientRuntime();
    void ClientDisconnectAndReset(const char* reason, int notify);
    void ClientRunFrameAndPollServer();
    void ClientInitialize();
    void ClientFreeGameAndStopAviRecording();
    int enabled;
    unsigned char state[0x92cb4 - 4];
    ClientEffectGroup effects;
    unsigned char snapshots[0xa41f8 - 0x935b0];
    RenderEffectParams fourth, fifth;
};

struct UiContainer {
    UiContainer();
    virtual ~UiContainer();
    void ClearSlot(int index);
    bool Remove(int index);
    struct Slot {
        void* window;
        int id, field08;
    } slots[30];
    int order[40];
    int count, current, field214, field218, field21c;
    void* data;
};

typedef char CheckUiContainerSize[sizeof(UiContainer) == 0x224 ? 1 : -1];

struct UiComposite {
    UiComposite();
    virtual ~UiComposite();
    void UiSetMenuState(int state);
    void UpdateCalibrationUiLayout();
    void UIInitializeMenuSystem();
    void UIMenuDispatchKey(int key, int modifiers);
    void UIMenuDispatchCharacter(int key);
    void UIMenuDispatchPointerMove(int x, int y);
    void UIMenuDispatchPointerPress(int x, int y, int button);
    void UIMenuDispatchPointerRelease(int x, int y, int button);
    void UIMenuDrawIfActive();
    void UiShowStatusMessage(const char* message);
    int menuState, pointerX, pointerY;
    UiContainer first, second;
    int field458, field45c;
};

struct UiOwnedList {
    UiOwnedList();
    virtual ~UiOwnedList();
    struct List* list;
};

struct WorldState {
    WorldState();
    ~WorldState();
    int fields00[5];
    ShineArray objects;
    ShineIntrusiveLink buckets[256];
    ShineArray array820;
    int field82c;
    ShineArray array830;
    int fields83c[7];
    ShineArray array858;
    unsigned char worldData[0x8487c - 0x864];
    CWorldEventHeap events;
};

struct CServer {
    CServer();
    virtual ~CServer();
    CEntity* ServerAllocateIndexedObjectByType(int type, int subtype, int spawnParam);
    CEntity* ServerFindLiveObjectById(int);
    void ServerRunFrame();
    void InitializeGameProtocolAndRuleState();
    void ServerSendClientMessages();
    void ServerDropCurrentClient(int immediate, const char* reason);
    void ServerFreeGameRulesAndObjectTables();
    void ClearObjectPointerTable();
    void ResetGameStateTables();
    unsigned char state[0x24];
    ShineIntrusiveLink objectBuckets[256];
    unsigned char field828[0x10];
    CEntity** objectTable;
    unsigned char field83c[0x902e8 - 0x83c];
    int edictCount;
    unsigned char field902ec[0x9514c - 0x902ec];
};
typedef char CheckServerSize[sizeof(CServer) == 0x9514c ? 1 : -1];

struct RuleCvarList : ShineArray {
    RuleCvarList();
    ~RuleCvarList();
};

struct InputBinding;
struct InputButton;
struct InputEvent {
    int x, y, button, modifiers; // Key events use the first two words for key and modifiers.
};

struct EngineObjectTable : EngineObjectBase {
    EngineObjectTable();
    virtual ~EngineObjectTable();

    int InputLookupKeyName(char* name);
    void InputRegisterKeyBinding(int key, int flags, char* name, float scale, char* command);
    void InputClearKeyBindingChain(int key);
    void ClearObjectFields4And8();
    void InputDispatchQueuedEvents();
    void InputUpdateButtonTransitionFlags(InputButton*, int pressed, int x = -1, int y = -1);
    void InputAccumulateAxisValue(InputButton*, float delta);
    void InputDispatchBindingAction(InputBinding*, int pressed);
    void InputDispatchAlternateBindingAction(InputBinding*, int x, int y, int pressed);
    void InputDispatchBindingAxis(InputBinding*, float delta);
    void InputDispatchMouseMotionAxes(int dx, int dy);

    int writeIndex, readIndex;
    int eventTypes[256];
    unsigned char keyDown[4096];
    int modifiers, lastKey, field1414, field1418;
    InputEvent events[256];
};
typedef char CheckInputEvent[sizeof(InputEvent) == 16 ? 1 : -1];
typedef char CheckEngineObjectTable[sizeof(EngineObjectTable) == 0x241c ? 1 : -1];

struct CConsole {
    CConsole();
    virtual void ActivateInput();
    virtual void ClearAndInitialize();
    virtual void Initialize();
    virtual void AppendFormatted(const char*, ...);
    virtual void Execute(char*);
    virtual void Draw();
    virtual int IsActive();
    virtual void ResetViewport();
    virtual ~CConsole();
    int HandleConsoleKeyInput(int key);
    void UpdateConsoleActiveVisibility();
    void FreeConsoleHistoryBuffers();
    void ConsoleLoadInterfaceLogo();

    int fields04[10];
    int active, font, initialized, drawBackground;
    unsigned char fields3c[0x74];
};

struct ShineCpuInfo {
    ShineCpuInfo();
    int vendor, family;
    unsigned int features;
    const char* name;
};

#endif
