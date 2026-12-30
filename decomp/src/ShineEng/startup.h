#ifndef SHINE_ENGINE_STARTUP_H
#define SHINE_ENGINE_STARTUP_H

#include "eng_types.h"
#include "commands.h"
#include "registry.h"
#include "static_arrays.h"
#include "pointer_array.h"
#include "factories/entity.h"
#include "world_events.h"
#include "server_trace.h"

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
    void ClientWriteGameMemoryDump(char*);
    void ClientStateInitialize();
    void ClientGameUpdateFrame(float);
    void ClientFreeGameArraysAndObjects();
    void ParsePipeDelimitedFloatVectors(CLightStyle*, char*);
    void CopyFloatVectorArray(CLightStyle*, CLightStyle*);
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
    void StepViewWeaponBobOrSpring(float);
    void InitializeVectorRecordDefaults();
    void StepDampedSpringVector3(float);
    float v04[3], v10[3], v1c[3], v28[3], field34;
    float v38[3], v44[3], v50[3], v5c[3];
};

struct InputButton {
    unsigned char down[2], flags, field03;
    float value;
};

struct CUserCmd;
struct ClientSentPacket {
    int commandNumber;
    float realtime, serverTime;
};
struct ClientEffectGroup {
    void InitializeClientVariableBatchAndRecords();
    float ClientInputConsumeButtonFraction(InputButton*);
    void ClientInputUpdateViewAnglesForCommand(CUserCmd*);
    void ClientInputBuildUserCommand(CUserCmd*);
    void ClientInputGenerateAndSendCommands();
    void ClientInputGetUserCommand(int, CUserCmd*);
    void ClientApplyInputRecoilJitter();
    void ClientUpdateViewBobAndAngles(double*);
    float viewDelta[3];
    unsigned char commandHistory[0x400];
    ClientSentPacket outgoingPackets[64];
    unsigned commandNumber;
    float lastInputTime, frameDelta, previousYaw, previousPitch;
    float viewAngles[3], savedViewAngles[3];
    InputButton extraButton, buttons[16];
    int field7c0;
    RenderEffectParams first, second, third;
};

struct ShineNetworkSocket;
struct _iobuf;
struct ClientRuntime {
    ClientRuntime();
    ~ClientRuntime();
    void ClientDisconnectAndReset(const char* reason, int notify);
    void ClientDisconnectAndScheduleNetworkRequest(char*);
    void ClientStopDemoPlayback();
    void ClientQueueNextDemoPlayback();
    void ClientRunFrameAndPollServer();
    void ClientFrameHook();
    void ClientInitialize();
    void ClientShutdownSoundAndMemory(int);
    void ClientUpdateServerTimeFromSnapshots();
    void ClientAdjustServerTimeDelta();
    int ClientShouldSendMoveCommands();
    int ClientPollAndParseServerMessages();
    void ClientSendSignonStageCommands();
    void ClientFreeGameAndStopAviRecording();
    void ClientWriteDemoMessage();
    int ClientReceiveNetworkOrDemoMessage();
    void ClientFinishTimedemoAndPrintFps();
    void ClientBuildAndSendMoveCommands();
    int enabled;
    unsigned char state[0x44 - 4];
    char spawnParameters[0x800];
    int demoPlaybackIndex;
    unsigned char field848[0x8c8 - 0x848];
    int recording, playing, timedemo;
    unsigned demoHeader;
    _iobuf* demoFile;
    int demoFrame, field8e0;
    float timedemoStartTime;
    float firstServerTime;
    int messageNumbers[2];
    float messageTimes[6];
    int field90c;
    float lastCommandTime;
    int signonStage;
    ShineNetworkSocket* connection;
    ShineSizeBuffer reliable;
    int gameInitialized, lastAckCommand, serverCommand;
    unsigned char parser[0x92cb4 - 0x948];
    ClientEffectGroup effects;
    int field935b0, outgoingSequence;
    float frameDelta, gameDelta;
    float realtime, lastPacketTime;
    float clientTime;
    float previousTime, serverTimeDelta;
    int extrapolated, newSnapshot, frameCount;
    float oldFrameServerTime;
    int timeoutCount, commandSequence;
    char reliableCommands[64][1024];
    unsigned char snapshots[0xa41f8 - 0xa35ec];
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

struct ServerEffector;
struct CClientFrame;
struct ServerRuleSet;
struct ServerVisibleObjects {
    int count;
    CEntity* objects[1024];
};
struct ServerSnapshotEntity {
    int number;
    unsigned char fields04[0xb0 - 4];
};
typedef char CheckServerSnapshotEntity[sizeof(ServerSnapshotEntity) == 0xb0 ? 1 : -1];
struct ServerFreeIndices {
    int* data;
    int count, capacity;
    int& operator[](int i) { return data[i]; }
};

struct CServer : CShineObject {
    CServer();
    virtual ~CServer();
    virtual ShineClassHierarchyNode* GetNode();
    virtual void PrintHierarchy(_iobuf*);
    CEntity* ServerAllocateIndexedObjectByType(int type, int subtype, int spawnParam);
    CEntity* ServerAllocateIndexedObjectByClassName(char*);
    int ServerLoadSerializedObjects(char*, char*);
    void ServerRebuildFreeObjectIndexList();
    CEntity* ServerFindLiveObjectById(int);
    void ServerRunFrame();
    void InitializeServerRuleSets();
    void ServerInitializeClientEntityAndPlayerState(int);
    void ServerInitializeConnectedClient(int);
    void ServerQueueClientInitialState(CClient*);
    void ServerAcceptPendingConnections();
    void ServerRunObjectFrame();
    void GameRulesUpdateMatchStateAndLimits();
    void ServerUpdateClientAverageLatency(CClient*);
    void ServerUpdateClientLatencies(int);
    void ServerResetFrameDatagram();
    void ServerWriteSnapshotObjectDeltas(ShineSizeBuffer*, CClientFrame*, CClientFrame*);
    int ServerQueueClientSnapshotMessage(CClient*);
    void ServerDistributeReliableDatagram();
    void ServerQueueClientKeepAlive(CClient*);
    void ServerCaptureObjectBaselines();
    void InitializeGameProtocolAndRuleState();
    void ServerSendClientMessages();
    void ServerDropCurrentClient(int immediate, const char* reason);
    void ServerSpawnMap(char*);
    void ServerQueueClientObjectBaselines(CClient*);
    void ServerWriteSaveGameFiles(char*);
    void ServerLoadSaveGameFiles(char*);
    void ServerWriteDiagnosticDumps(char*);
    void GameRulesLoadMapsLoopScript(char*);
    void GameRulesClearMapsLoop();
    char* GameRulesApplyCurrentMapsLoopEntry();
    void ServerInvokeActiveClientCallbacks();
    void ServerBuildClientSnapshot(CEntity*, ShineSizeBuffer*);
    void ServerCollectVisibleSnapshotObjects(float*, CClientFrame*, ServerVisibleObjects*);
    void ServerFreeGameRulesAndObjectTables();
    void ClearObjectPointerTable();
    void ResetGameStateTables();
    int nextUniqueId, maxClients;
    int allocatedClientSlots;
    CClient* clients;
    int active, restartOrLevelChange;
    ServerFreeIndices freeIndices;
    ShineIntrusiveLink objectBuckets[256];
    float* freeTimes;
    int freeTimeCount, freeTimeCapacity;
    int freeCursor;
    CEntity** objectTable;
    int objectCount, objectCapacity;
    ServerRuleSet* ruleSets[6];
    unsigned char fields85c[0x87c - 0x85c];
    int snapshotCount, nextSnapshotEntity;
    ServerSnapshotEntity snapshotEntities[2048], baselineEntities[1024];
    CWorldEventHeap events;
    unsigned char fields848bc[8];
    CWorld world;
    int field8fe6c, serverActive, paused, loadingSave;
    int leaf;
    float matchTime, intermissionQueuedTime, intermissionTime;
    int readyToExit;
    float exitTime;
    int serverId, serverId1, lastCheck;
    double lastCheckTime;
    char mapName[64];
    char* lightStyles[256];
    int edictCount, maxEdicts;
    int loadState;
    ShineSizeBuffer frameDatagram;
    unsigned char frameStorage[8192];
    ShineSizeBuffer reliableMulticast;
    unsigned char reliableStorage[8192];
    int scoreLimitHit, timeLimitHit, announcementFlags;
    int effectorCount;
    ServerEffector* effectors[256];
    int modelCount, modelIndices[256];
    unsigned char modelSlots[512];
    int soundCount, soundIndices[256];
};
typedef char CheckServerSize[sizeof(CServer) == 0x95150 ? 1 : -1];

struct RuleCvarList : ShineArray {
    RuleCvarList();
    ~RuleCvarList();
    int Count() const { return count; }
};

struct InputBinding;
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

struct NetworkCvar;
struct ConsoleCompletion {
    int type;
    union {
        NetworkCvar* variable;
        CommandEntry* command;
    };
};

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
    void TrimConsoleInputBackspaceMarker();
    void ConsoleParseInputPrefix();
    void UpdateConsolePopupVisibility();
    void ConsoleAutocompleteInput();
    void GetConsoleAutocompleteItemColor(ConsoleCompletion*, unsigned*, unsigned*, unsigned*);

    int fields04[2];
    float foreColor[4], backColor[3];
    int backgroundType;
    int active, font, initialized, drawBackground;
    int notifyExpireTime, blinkOn, nextBlinkTime, cursorPosition, logoTexture;
    int fields50[3];
    char** lines;
    int lineCount, scrollLine, maxLines;
    char** notifyLines;
    int notifyCount, maxNotifyLines;
    char* input;
    int inputCursor, inputCapacity;
    char** history;
    int historyCount, historyCapacity, historyIndex;
    char* partialLine;
    float gameStringDelay;
    int maxGameStrings, predictEnabled, selectedIndex, scrollOffset, matchCount;
    ConsoleCompletion matches[64];
};
typedef char CheckConsoleSize[sizeof(CConsole) == 0x2b0 ? 1 : -1];

struct ShineCpuInfo {
    ShineCpuInfo();
    void DetectCpuAndCalibrateTimer();
    int vendor, family;
    unsigned int features;
    const char* name;
};

#endif
