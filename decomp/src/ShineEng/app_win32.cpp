#include "system_win32.h"
#include "cycle_timer.h"
#include "input_direct.h"
#include "network_schedule.h"
#include "console_variables.h"
#include "sound_dispatch.h"
#include "cd_audio.h"
#include "config.h"
#include "guard.h"

struct _iobuf;
extern "C" {
extern int g_nApp_active, g_nApp_minimized, g_nGame_paused, g_nIs_dedicated_server;
extern int g_nDemo_timedemo, g_nDemo_fps_override, g_demoPlaybackIndex;
extern int g_nEngine_frame_counter, g_nServer_active;
extern int g_nServer_max_clients, g_nServer_allocated_client_slots;
extern int g_nTotalTraceCount, g_nTraceBrushTests, g_nTraceCollisionObjectTests;
extern int g_nPointTraceCount, g_nPointTestBrushCount, g_nPointTestCollisionObjectCount;
extern double g_dEngine_frame_delta_sec, g_dClient_frame_delta_sec;
extern NetworkCvar g_cvar_FilterTime, g_cvar_Log, g_cvar_ShowActivate, g_cvar_ShowTrace;
extern NetworkCvar g_cvar_fpu_precision, g_cvar_maxFPS, g_cvar_Rate, g_cvar_Snaps;
extern NetworkCvar g_cvar_FragLimit, g_cvar_CaptureLimit, g_cvar_TimeLimit;
extern NetworkCvar g_cvar_TeamPlay, g_cvar_NoExit, g_cvar_Skill, g_cvar_PointsOfVictory;
extern NetworkCvar g_cvar_Developer, g_cvar_Pausable, g_cvar_temp1, g_cvar_write_orgs;
extern NetworkCvar g_cvar_Intro_played;
extern NetworkCvar g_cvar_vr_WeaponTracker;
extern int g_nArgc;
extern char** g_ppArgv;
extern CClient* g_pServer_clients;
int __cdecl CommandLineFindArgument(char*);
void __cdecl SizeBufferResetExtended(ShineSizeBuffer*);
void __cdecl NameSubsystemShutdown();
void* __cdecl memset(void*, int, unsigned);
void* __cdecl memcpy(void*, const void*, unsigned);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
int __cdecl strcmp(const char*, const char*);
__declspec(dllimport) int __cdecl atoi(const char*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) char* __cdecl _strlwr(char*);
__declspec(dllimport) unsigned __cdecl _controlfp(unsigned, unsigned);
__declspec(dllimport) char* __cdecl _strtime(char*);
__declspec(dllimport) char* __cdecl _strdate(char*);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
__declspec(dllimport) int __cdecl fseek(_iobuf*, long, int);
__declspec(dllimport) long __cdecl ftell(_iobuf*);
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) int __stdcall FreeLibrary(void*);
__declspec(dllimport) unsigned __stdcall GetDriveTypeA(const char*);
}

extern float g_uiSeconds;
extern _iobuf* g_gameLog;
extern EngineObjectTable g_objectTable;
extern CServer g_server;
extern ClientRuntime g_clientRuntime;
extern CNet g_networkMessages;
extern CConfigFile* g_pConfigIni;
extern UiComposite g_uiComposite;
extern CConsole g_console;
extern int g_endingGame, g_gameStateFlag;
void VideoApplyChangedDisplayMode();
void ClientWriteFormattedDebugLog(const char* fmt, ...);
void DestroyConsoleOutputWindow();
void RegisterGameCommands();

struct CRealShineApp : CWin32SystemDriver {
    CRealShineApp();
    virtual ~CRealShineApp();
    virtual void InitDevices(int argc, char** argv);
    virtual void ConstructInput();
    virtual void LoadInputConfig();
    virtual int Slot1c(int argc, int argv, int name);
    virtual void Slot20();
    virtual void RunEngineMainFrame(double elapsed);
    void UnloadDynamicLibraryModule();
    int InitializeInputAndAudioDevices();
    int InitializeSelectedRenderer(int, int, int, int);
    void InitializeServerClientSlots();
    void InitializeGameCommandsAndServerSlots();
    void EnumerateStartupConfigEntries();
    int AdvanceEngineFrameClock(double elapsed);
    void ClearGameMemory(int full);

    double frameDelta, gameTime, rawTime, lastFrame;
    int frameCount;
    void* displayModule;
};
typedef char CheckRealShineApp[sizeof(CRealShineApp) == 0x48 ? 1 : -1];

CRealShineApp::CRealShineApp() {
    rawTime = lastFrame = 0;
    frameCount = 0;
}

CRealShineApp::~CRealShineApp() {
    initialized = 0;
    SHINE_GUARD("CRealShineApp::~CRealShineApp") {
        g_pEngineHost->PrintFormatted(4, "\nCleaning up...\n\n");
        if (g_clientRuntime.enabled) {
            g_pEngineHost->PrintFormatted(4, "  Client close...\n");
            g_clientRuntime.ClientFreeGameAndStopAviRecording();
            g_pEngineHost->PrintFormatted(4, "  Sound subsystem close...\n");
            g_sound.SoundShutdownBackend();
            g_pEngineHost->PrintFormatted(4, "  CDAudio close...\n");
            g_cdAudio.MciShutdownCdAudio();
        }
        g_pEngineHost->PrintFormatted(4, "  Server close...\n");
        g_server.ServerFreeGameRulesAndObjectTables();
        g_pEngineHost->PrintFormatted(4, "  Network close...\n");
        reinterpret_cast<CNetworkSubsystem*>(&g_networkMessages)->NetworkSubsystemShutdown();
        g_pEngineHost->PrintFormatted(4, "  Console close...\n");
        g_console.FreeConsoleHistoryBuffers();
        NameSubsystemShutdown();
        g_pEngineHost->PrintFormatted(4, "  Close system-depended devices...\n");
        Slot20();
        char time[128], date[128];
        _strtime(time);
        _strdate(date);
        g_pEngineHost->PrintFormatted(4, "\n==========================================\n");
        g_pEngineHost->PrintFormatted(4, "Log file close: %s (%s)\n", date, time);
        g_pEngineHost->PrintFormatted(4, "==========================================\n");
        DestroyConsoleOutputWindow();
    } SHINE_UNGUARD
}

struct AppAllocator : ShineAllocator {
    virtual void Slot0c();
    virtual void Shutdown();
};

void LogAppView::ShutdownFilesystemAndMemory() {
    if (g_pRealShineApp)
        delete (CRealShineApp*)g_pRealShineApp;
    ((AppAllocator*)g_pMemoryAllocator)->Shutdown();
}

void CRealShineApp::UnloadDynamicLibraryModule() {
    if (displayModule) {
        FreeLibrary(displayModule);
        displayModule = 0;
    }
}

extern char g_mouseDriverName[];

int CRealShineApp::InitializeInputAndAudioDevices() {
    mouse = 0;
    joystick = 0;
    if (!_stricmp("Auto", g_mouseDriverName))
        strcpy(g_mouseDriverName, "GS");
    if (!_stricmp("GS", g_mouseDriverName)) {
        mouse = new CDirectInputLightGunDevice;
        if (mouse && !mouse->Initialize()) {
            strcpy(g_mouseDriverName, "DirectInput");
            delete mouse;
            mouse = 0;
        }
    }
    if (!mouse) {
        if (!_stricmp("DirectInput", g_mouseDriverName)) {
            mouse = new CDirectInputManager;
            if (mouse && !mouse->Initialize()) {
                delete mouse;
                mouse = 0;
            }
        }
        if (!mouse) {
            mouse = new CWin32MouseInputDevice;
            if (mouse)
                mouse->Initialize();
        }
    }
    joystick = new CWin32JoystickDevice;
    ((CWin32JoystickBase*)joystick)->Initialize();
    headTracker = new CWin32TrackerDriver(0);
    ((CWin32TrackerBase*)headTracker)->Initialize();
    weaponTracker = new CWin32TrackerDriver(1);
    if (g_cvar_vr_WeaponTracker.integerValue)
        ((CWin32TrackerBase*)weaponTracker)->Initialize();
    return mouse != 0;
}

int CRealShineApp::Slot1c(int argc, int argv, int name) {
    g_pEngineHost->PrintFormatted(4, "Keyboard driver is opening...\n");
    if (!keyboard->Initialize())
        return 0;
    g_pEngineHost->PrintFormatted(4, "3D Render driver is opening...\n\n");
    if (!InitializeSelectedRenderer(argc, argv, name, 0))
        return 0;
    g_pEngineHost->PrintFormatted(4, "Mouse driver is opening...\n");
    return InitializeInputAndAudioDevices() != 0;
}

void EndGameAndCleanup(const char* reason, int flags) {
    if (g_endingGame)
        g_pEngineHost->ErrorFormatted("CRealShineApp::mfError: recursively entered");
    g_endingGame = 1;
    g_gameStateFlag = 0;
    g_objectTable.ClearObjectFields4And8();
    g_clientRuntime.ClientDisconnectAndReset(reason, flags);
    ((LogAppView*)g_pRealShineApp)->ShutdownServerClients(0);
    ((CRealShineApp*)g_pRealShineApp)->ClearGameMemory(0);
    g_uiComposite.UiSetMenuState(1);
    g_uiComposite.UiShowStatusMessage(reason);
    if (!g_clientRuntime.enabled)
        g_pEngineHost->ErrorFormatted("CRealShineApp::mfEndGame: %s\n", reason);
    g_demoPlaybackIndex = -1;
    g_endingGame = 0;
}

extern CClient* g_currentServerClient;
extern int g_connectedClients;
extern ShineSizeBuffer g_netReceiveMessage;

void LogAppView::ShutdownServerClients(int reason) {
    SHINE_GUARD("CRealShineApp::mfShutdownServer") {
        if (!g_nServer_active)
            return;
        int i;
        for (i = 0, g_currentServerClient = g_pServer_clients; i < g_nServer_max_clients;
             ++i, ++g_currentServerClient) {
            if (g_currentServerClient->state)
                g_networkMessages.NetworkMessageWriteByte(&g_currentServerClient->connection->channel.queuedReliable, 2);
        }
        g_server.ServerSendClientMessages();
        for (i = 0, g_currentServerClient = g_pServer_clients; i < g_nServer_max_clients;
             ++i, ++g_currentServerClient) {
            if (g_currentServerClient->state)
                g_server.ServerDropCurrentClient(reason, "Dropped due to shutdown server");
        }
        reinterpret_cast<CNetworkSubsystem*>(&g_networkMessages)->NetworkPublishMasterShutdownCandidate();
        memset(g_pServer_clients, 0, g_nServer_allocated_client_slots * sizeof(CClient));
        g_connectedClients = 0;
        SizeBufferResetExtended(&g_netReceiveMessage);
        g_nServer_active = 0;
    } SHINE_UNGUARD
}

// Only two virtual calls cross the display interface from the app.
struct AppDisplay {
    virtual void Slot00(); virtual void Slot04(); virtual void Slot08(); virtual void Slot0c();
    virtual void Slot10(); virtual void Slot14(); virtual void Slot18(); virtual void Slot1c();
    virtual void Slot20(); virtual void Slot24(); virtual void Slot28(); virtual void Slot2c();
    virtual void Slot30(); virtual void Slot34(); virtual int DriverType(); virtual void Slot3c();
    virtual void Slot40(); virtual void Slot44(); virtual void Slot48(); virtual void Slot4c();
    virtual void Slot50(); virtual void Slot54(); virtual void Slot58(); virtual void Slot5c();
    virtual void Slot60(); virtual void Slot64(); virtual void Slot68(); virtual void Slot6c();
    virtual void Slot70(); virtual void Slot74(); virtual void Slot78(); virtual void Slot7c();
    virtual void Slot80(); virtual void Slot84(); virtual void Slot88(); virtual void Slot8c();
    virtual void Slot90(); virtual void Slot94(); virtual void Slot98(); virtual void Slot9c();
    virtual void SlotA0(); virtual void SlotA4(); virtual void SlotA8(); virtual void SlotAc();
    virtual void SlotB0(); virtual void SlotB4(); virtual void SlotB8(); virtual void SlotBc();
    virtual void SlotC0(); virtual void SlotC4(); virtual void SlotC8(); virtual void SlotCc();
    virtual void SlotD0(); virtual void SlotD4(); virtual void SlotD8(); virtual void SlotDc();
    virtual void SlotE0(); virtual void SlotE4(); virtual void SlotE8(); virtual void SlotEc();
    virtual void SlotF0(); virtual void SlotF4(); virtual void SlotF8(); virtual void SlotFc();
    virtual void Slot100(); virtual void Slot104(); virtual void Slot108(); virtual void Slot10c();
    virtual void Slot110(); virtual void Slot114(int);
};

struct AppWaypointGraph {
    void* vtable;
    void ClearWaypointNodesClustersAndGrid();
};
extern "C" {
extern AppDisplay* g_pIRender3D;
extern int g_clientSignonStage, g_nGameMemoryResetMode, g_nScoreboard_max_clients;
extern int g_nNumSnapshotTriggerObjects, g_nNumSnapshotSolidObjects;
extern int g_nDeferred_scoreboard_queue_count;
extern float g_flClient_game_time;
extern void* g_pDom_cpoint_list_head;
void __cdecl ConsoleVariableClearModifiedFlags(int);
}
extern int g_screenState, g_clientStateFlag, g_scoreboardState, g_scoreboardIndex;
extern AppWaypointGraph g_waypointGraph;
extern WorldState g_world;
extern unsigned char g_serverStorage[0x95150];
extern char g_savedClientState[0x948];
void ClearGlobalRecordFlags();

void CRealShineApp::ClearGameMemory(int full) {
    SHINE_GUARD("CRealShineApp::mfClearMemory") {
        g_pEngineHost->PrintFormatted(7, "Clearing memory...\n");
        g_screenState = 0;
        ConsoleVariableClearModifiedFlags(2);
        g_sound.SoundDispatchControlEvent(-1, -2, 0, -1);
        g_server.ClearObjectPointerTable();
        g_waypointGraph.ClearWaypointNodesClustersAndGrid();
        if (!(full & 1) && g_pIRender3D) {
            g_nGameMemoryResetMode = 0;
            g_pIRender3D->Slot114(3);
        } else
            g_nGameMemoryResetMode = 1;
        g_uiComposite.UpdateCalibrationUiLayout();
        g_console.ConsoleLoadInterfaceLogo();

        // The persistent world starts eight bytes into the server. Clear
        // both pointer arrays before saving it, and retain the graph vptr.
        WorldState* world = (WorldState*)(g_serverStorage + 8);
        memset(world->array830.data, 0, world->array830.capacity * sizeof(void*));
        g_pDom_cpoint_list_head = 0;
        memset(world->array820.data, 0, world->array820.capacity * sizeof(void*));
        AppWaypointGraph* graph = (AppWaypointGraph*)(g_serverStorage + 0x84ce8);
        void* graphVtable = graph->vtable;
        memcpy(&g_world, world, sizeof(g_world));
        // The reset spans the 0x9514c server and four following bytes.
        memset(g_serverStorage, 0, sizeof(g_serverStorage));
        graph->vtable = graphVtable;
        memcpy(world, &g_world, sizeof(g_world));
        g_server.ResetGameStateTables();
        memcpy(g_savedClientState, &g_clientRuntime, sizeof(g_savedClientState));
        memset(&g_clientRuntime, 0, sizeof(g_clientRuntime));
        g_clientStateFlag = 0;
        memcpy(&g_clientRuntime, g_savedClientState, sizeof(g_savedClientState));
        memset(&g_world, 0, sizeof(g_world));
        memset(g_savedClientState, 0, sizeof(g_savedClientState));
        g_clientSignonStage = 0;
        g_flClient_game_time = 0;
        g_gameStateFlag = 0;
        ClearGlobalRecordFlags();
        g_screenState = 0;
        g_nDeferred_scoreboard_queue_count = 0;
        g_nNumSnapshotTriggerObjects = 0;
        g_nNumSnapshotSolidObjects = 0;
        g_scoreboardState = 0;
        g_scoreboardIndex = 0;
        g_nScoreboard_max_clients = 0;
        g_cdAudio.MciStopPlayback();
    } SHINE_UNGUARD
}

void CRealShineApp::InitializeServerClientSlots() {
    g_nServer_max_clients = 16;
    int i = CommandLineFindArgument("-dedicated");
    if (i) {
        g_clientRuntime.enabled = 0;
        if (i != g_nArgc - 1)
            g_nServer_max_clients = atoi(g_ppArgv[i + 1]);
        else
            g_nServer_max_clients = 16;
    } else
        g_clientRuntime.enabled = 1;
    i = CommandLineFindArgument("-listen");
    if (i) {
        if (!g_clientRuntime.enabled)
            g_pEngineHost->ErrorFormatted("Only one of -dedicated or -listen can be specified");
        if (i != g_nArgc - 1)
            g_nServer_max_clients = atoi(g_ppArgv[i + 1]);
        else
            g_nServer_max_clients = 16;
    }
    if (g_nServer_max_clients < 1)
        g_nServer_max_clients = 16;
    else if (g_nServer_max_clients > 32)
        g_nServer_max_clients = 32;
    g_nServer_allocated_client_slots = g_nServer_max_clients;
    if (g_nServer_allocated_client_slots < 4)
        g_nServer_allocated_client_slots = 4;
    unsigned size = g_nServer_allocated_client_slots * sizeof(CClient);
    CClient* clients = !size ? 0 : (CClient*)g_pMemoryAllocator->Allocate(size, (unsigned)"malloc");
    g_pServer_clients = clients;
    memset(g_pServer_clients, 0, g_nServer_allocated_client_slots * sizeof(CClient));
    g_pEngineHost->PrintFormatted(4, "  Max clients on server: %i\n", g_nServer_allocated_client_slots);
}

void CRealShineApp::InitializeGameCommandsAndServerSlots() {
    RegisterGameCommands();
    g_cvar_maxFPS.ConsoleVariableRegister();
    g_cvar_Rate.ConsoleVariableRegister();
    g_cvar_Snaps.ConsoleVariableRegister();
    g_cvar_FilterTime.ConsoleVariableRegister();
    g_cvar_ShowActivate.ConsoleVariableRegister();
    g_cvar_ShowTrace.ConsoleVariableRegister();
    g_cvar_Log.ConsoleVariableRegister();
    g_cvar_FragLimit.ConsoleVariableRegister();
    g_cvar_CaptureLimit.ConsoleVariableRegister();
    g_cvar_TimeLimit.ConsoleVariableRegister();
    g_cvar_TeamPlay.ConsoleVariableRegister();
    g_cvar_NoExit.ConsoleVariableRegister();
    g_cvar_Skill.ConsoleVariableRegister();
    g_cvar_PointsOfVictory.ConsoleVariableRegister();
    g_cvar_Developer.ConsoleVariableRegister();
    g_cvar_fpu_precision.ConsoleVariableRegister();
    g_cvar_Pausable.ConsoleVariableRegister();
    g_cvar_temp1.ConsoleVariableRegister();
    g_cvar_write_orgs.ConsoleVariableRegister();
    g_cvar_Intro_played.ConsoleVariableRegister();
    InitializeServerClientSlots();
    gameTime = 1.0;
}

int StartupCfgCallback(void*, char* key, unsigned, char* value) {
    char command[128], name[128];
    strcpy(command, value);
    strcpy(name, key);
    _strlwr(command);
    _strlwr(name);
    if (strcmp(name, "command") == 0) {
        strcat(command, "\n");
        g_commandBuffer.CommandBufferAppendText(command);
    }
    return 0;
}

void CRealShineApp::EnumerateStartupConfigEntries() {
    g_pConfigIni->ForEachKey("StartUp", StartupCfgCallback, 0);
}

struct ProfileStrings : StringTable {
    void AppendStringEntryToTArray103a98e8(NameHandle, const char*);
    void ProfilesLoadFile(const char*);
    void ProfilesLoadDefaultFile();
};
struct AppLocalization {
    void LocalizationLoadDefaultFile();
};
struct AppStringPool {
    void InitializeGlobalBuffer();
};
struct AppScreen {
    void InitializeScreenCommandsAndVariables();
    void ClientSetAndDrawLoadingText(const char* text, int slot, int draw, int color, int progress);
};
struct AppHud {
    void ClientInitializeHud();
};
struct AppWorld {
    void RegisterMapNoAreasVariable();
};
extern AppLocalization g_localization;
extern AppStringPool g_appStringPool;
extern AppScreen g_appScreen;
extern AppHud g_appHud;
extern AppWorld g_appWorld;
extern int g_loadingProgress, g_sqrtTableReady;
extern "C" {
extern ProfileStrings g_profiles;
extern NetworkCvar g_cvar_vid_Width, g_cvar_vid_Height, g_cvar_vid_FullScreen;
extern unsigned g_aFastSqrtMantissaTable[];
__declspec(dllimport) unsigned long __stdcall timeGetTime();
__declspec(dllimport) void __cdecl srand(unsigned seed);
double __cdecl sqrt(double);
void __cdecl NameTableValidate();
void __cdecl InitializeCommandCallbacks_10124b80();
char* __cdecl FormatSharedBuffer(char*, ...);
}
void AttemptShinePackageRegistration(const char*);
void CheckHiredTeamDisc();
void UpdateUiStateAfterMovie();

struct AppLocalizedText {
    int fields00[3];
    const char* text;
};
static inline const char* Localized(NameHandle name) {
    AppLocalizedText* entry;
    if (name.index < Localization::overrides.count &&
        (entry = ((AppLocalizedText**)Localization::overrides.data)[name.index]) != 0)
        return entry->text;
    return name.Text();
}

static inline char* DriverLabel(NameHandle name, const char* driver) {
    return FormatSharedBuffer("%s '%s'", Localized(name), driver);
}

void CRealShineApp::InitDevices(int argc, char** argv) {
    SHINE_GUARD("CRealShineApp::mfInitialize") {
        char time[128], date[128];
        _strtime(time);
        _strdate(date);
        g_nArgc = argc;
        g_ppArgv = argv;
        g_pEngineHost->PrintFormatted(4, "\n==========================================\n");
        g_pEngineHost->PrintFormatted(4, "Log file open: %s (%s)\n", date, time);
        g_pEngineHost->PrintFormatted(4, "==========================================\n");
        g_pEngineHost->PrintFormatted(4, "\nStart Engine (Version: %.2f)\n", 2.0);
        g_pEngineHost->PrintFormatted(4, "File system init...\n");
        AttemptShinePackageRegistration("../Data");
        ShineEngineHost::InitDevices(argc, argv);
        srand(timeGetTime());
        NameHandle("Shine", 1);
        NameTableValidate();
        g_localization.LocalizationLoadDefaultFile();
        g_profiles.ProfilesLoadDefaultFile();
        g_pEngineHost->PrintFormatted(4, "Command line init...\n");
        InitializeCommandCallbacks_10124b80();
        g_pEngineHost->PrintFormatted(4, "Console init...\n");
        g_console.Initialize();
        g_pEngineHost->PrintFormatted(4, "Command script init...\n");
        g_commandBuffer.CommandSystemInitialize();
        g_pEngineHost->PrintFormatted(4, "Set local state...\n");
        InitializeGameCommandsAndServerSlots();
        g_pEngineHost->PrintFormatted(4, "Extern language init...\n");
        g_appStringPool.InitializeGlobalBuffer();
        g_pEngineHost->PrintFormatted(4, "Network init...\n");
        reinterpret_cast<CNetworkSubsystem*>(&g_networkMessages)->NetworkSubsystemInitialize();
        g_pEngineHost->PrintFormatted(4, "Server init...\n");
        g_server.InitializeGameProtocolAndRuleState();
        if (g_clientRuntime.enabled) {
            g_pEngineHost->PrintFormatted(4, "Screen init...\n");
            g_appScreen.InitializeScreenCommandsAndVariables();
            g_pEngineHost->PrintFormatted(4, "Client init...\n");
            g_clientRuntime.ClientInitialize();
        }
        CheckHiredTeamDisc();
        EnumerateStartupConfigEntries();
        g_pEngineHost->PrintFormatted(4, "\n  Opening System-depended devices...\n\n");
        if (!Slot1c(argc, (int)argv, (int)"Shine-2"))
            g_pEngineHost->ErrorFormatted("Error opening system devices!");

        g_loadingProgress = 10;
        g_appScreen.ClientSetAndDrawLoadingText(0, 8, 1, -1, g_loadingProgress);
        g_appScreen.ClientSetAndDrawLoadingText(Localized(NameHandle("Initialization", 0)),
                                               0, 1, -1, g_loadingProgress);
        g_loadingProgress += 8;
        const char* driver = g_pIRender3D->DriverType() == 4 ? "OpenGL" : "Direct3D";
        g_appScreen.ClientSetAndDrawLoadingText(
            DriverLabel(NameHandle("RenderSubsystem", 0), driver),
            1, 1, -1, g_loadingProgress);
        g_loadingProgress += 5;
        if (g_clientRuntime.enabled) {
            g_pEngineHost->PrintFormatted(4, "\nSound subsystem init...\n");
            g_appScreen.ClientSetAndDrawLoadingText(Localized(NameHandle("SoundSubsystemInit", 0)),
                                                   2, 1, -1, g_loadingProgress);
            g_loadingProgress += 5;
            g_sound.SoundInitializeConfiguredBackend();
            g_pEngineHost->PrintFormatted(4, "\nCDAudio init...\n");
            g_appScreen.ClientSetAndDrawLoadingText(Localized(NameHandle("CDAudioInit", 0)),
                                                   3, 1, -1, g_loadingProgress);
            g_loadingProgress += 5;
            g_cdAudio.MciInitializeCdAudio();
        }
        g_pEngineHost->PrintFormatted(4, "World init...\n");
        g_appWorld.RegisterMapNoAreasVariable();
        if (g_clientRuntime.enabled) {
            g_pEngineHost->PrintFormatted(4, "Interface init...\n");
            g_appScreen.ClientSetAndDrawLoadingText(Localized(NameHandle("InterfaceInit", 0)),
                                                   4, 1, -1, g_loadingProgress);
            g_loadingProgress += 5;
            g_appHud.ClientInitializeHud();
            g_pEngineHost->PrintFormatted(4, "Menu init...\n");
            g_appScreen.ClientSetAndDrawLoadingText(Localized(NameHandle("MenuInit", 0)),
                                                   5, 1, -1, g_loadingProgress);
            g_loadingProgress += 5;
            g_uiComposite.UIInitializeMenuSystem();
        }
        g_screenState = 0;
        UpdateUiStateAfterMovie();
        if (!g_sqrtTableReady) {
            // Samples from [1,2) and [2,4) occupy opposite table halves.
            union { unsigned bits; float value; } sample;
            for (unsigned i = 0; i <= 0x7fff; ++i) {
                sample.bits = (i | 0x3f8000) << 8;
                sample.value = (float)sqrt(sample.value);
                g_aFastSqrtMantissaTable[i + 0x8000] = sample.bits & 0x7fffff;
                sample.bits = (i | 0x400000) << 8;
                sample.value = (float)sqrt(sample.value);
                g_aFastSqrtMantissaTable[i] = sample.bits & 0x7fffff;
            }
            g_sqrtTableReady = 1;
        }
        initialized = 1;
        g_cvar_vid_Width.flags &= ~2;
        g_cvar_vid_Height.flags &= ~2;
        g_cvar_vid_FullScreen.flags &= ~2;
        if (g_clientRuntime.enabled && !g_pConfigIni->GetInteger("Player", "Intro_played", 0)) {
            g_commandBuffer.CommandExecuteText("aviplay intronmg.avi full", 1);
            g_commandBuffer.CommandExecuteText("aviplay introhtt.avi full", 1);
            g_pConfigIni->SetString("Player", "Intro_played", "1");
            g_pConfigIni->Save("Shine.ini");
        }
    } SHINE_UNGUARD
}

void CheckHiredTeamDisc() {
    if (g_cvar_Developer.integerValue >= 2)
        return;
    char drive[20], path[100];
    for (int letter = 'c'; letter < 'z'; ++letter) {
        drive[0] = (char)letter;
        drive[1] = ':';
        drive[2] = '\\';
        drive[3] = 0;
        if (GetDriveTypeA(drive) == 5) {
            sprintf(path, "%s%s\\htt.exe", drive, "HTT");
            _iobuf* file = fopen(path, "rb");
            if (file) {
                fclose(file);
                return;
            }
        }
    }
    g_pEngineHost->PrintFormatted(3, "You must have the 'Hired Team' CD in the drive to play.\n");
    g_pEngineHost->ErrorFormatted("No Hired Team CD in the drive.");
}

int CRealShineApp::AdvanceEngineFrameClock(double elapsed) {
    rawTime += elapsed;
    float interval = 0.01f;
    if (g_nIs_dedicated_server)
        interval = 0.02f;
    if (!g_nDemo_timedemo && rawTime - lastFrame < interval && g_cvar_FilterTime.integerValue)
        return 0;
    int uncapped = 0;
    if (g_nDemo_fps_override) {
        if (rawTime - lastFrame < (float)(1.0 / g_nDemo_fps_override))
            return 0;
    } else if (g_cvar_maxFPS.numericValue) {
        if (rawTime - lastFrame < (float)(1.0 / g_cvar_maxFPS.numericValue))
            return 0;
    } else
        uncapped = 1;
    frameDelta = rawTime - lastFrame;
    lastFrame = rawTime;
    if (frameDelta > 0.2)
        frameDelta = 0.2;
    if (uncapped && frameDelta < 0.01)
        frameDelta = 0.01;
    return 1;
}

void SyncDebugLogFileState() {
    char time[128], date[128];
    if (g_cvar_Log.flags & 2) {
        g_cvar_Log.flags &= ~2;
        if (g_cvar_Log.numericValue) {
            if (!g_gameLog) {
                g_pEngineHost->PrintFormatted(5, "Game log file '%s'\n", "Game.log");
                g_gameLog = fopen("Game.log", "a+");
                if (g_gameLog) {
                    fseek(g_gameLog, 0, 2);
                    long length = ftell(g_gameLog);
                    fseek(g_gameLog, 0, 0);
                    if (length > 65536) {
                        fclose(g_gameLog);
                        g_gameLog = fopen("Game.log", "w");
                    }
                    _strtime(time);
                    _strdate(date);
                    fprintf(g_gameLog, "\n==========================================\n");
                    fprintf(g_gameLog, "Game Log file open: %s (%s)\n", date, time);
                    fprintf(g_gameLog, "==========================================\n");
                }
            }
        } else if (g_gameLog) {
            _strtime(time);
            _strdate(date);
            fprintf(g_gameLog, "\n==========================================\n");
            fprintf(g_gameLog, "Game Log file close: %s (%s)\n", date, time);
            fprintf(g_gameLog, "==========================================\n");
            fclose(g_gameLog);
            g_gameLog = 0;
        }
    }
    ClientWriteFormattedDebugLog("\n\n **** Start %d frame, Time: %f sec ****\n",
                                 g_nEngine_frame_counter, g_uiSeconds);
}

// VC6 keeps the end reading in the x87 stack until subtraction. The
// starting timestamp is stored as a float across the intervening call.
#define PROFILE_START(stamp) \
    if (g_gameLog) { \
        unsigned lo, hi; \
        __asm { SHINE_READ_COUNTER(lo, hi) } \
        stamp = (float)SHINE_COUNTER_SECONDS(lo, hi); \
    } else stamp = 0

#define PROFILE_END(stamp, fmt) \
    { \
        float now; \
        if (g_gameLog) { \
            unsigned lo, hi; \
            __asm { SHINE_READ_COUNTER(lo, hi) } \
            now = (float)SHINE_COUNTER_SECONDS(lo, hi); \
        } else now = 0; \
        ClientWriteFormattedDebugLog(fmt, now - stamp); \
    }

void CRealShineApp::RunEngineMainFrame(double elapsed) {
    SHINE_GUARD("CRealShineApp::mfNextFrame") {
        if (!AdvanceEngineFrameClock(elapsed))
            return;
        g_dEngine_frame_delta_sec = frameDelta;
        g_uiSeconds = (float)rawTime;
        g_nEngine_frame_counter = frameCount;
        SyncDebugLogFileState();
        float frameStart, start;
        PROFILE_START(frameStart);
        switch (g_cvar_fpu_precision.integerValue) {
        case 0: _controlfp(0x20000, 0x30000); break;
        case 1: _controlfp(0x10000, 0x30000); break;
        default: _controlfp(0, 0x30000); break;
        }
        mouse->Slot0c();
        ((CWin32JoystickBase*)joystick)->Slot10();
        if (g_cvar_ShowTrace.integerValue) {
            g_nTotalTraceCount = g_nTraceBrushTests = g_nTraceCollisionObjectTests = 0;
            g_nPointTraceCount = g_nPointTestBrushCount = g_nPointTestCollisionObjectCount = 0;
        }
        g_objectTable.InputDispatchQueuedEvents();
        PROFILE_START(start);
        g_commandBuffer.CommandBufferExecutePending();
        PROFILE_END(start, "Execute commands time: %f sec\n");
        VideoApplyChangedDisplayMode();
        PROFILE_START(start);
        reinterpret_cast<CNetworkSubsystem*>(&g_networkMessages)->NetworkRunScheduledCallbacks();
        PROFILE_END(start, "Net poll time: %f sec\n");
        PROFILE_START(start);
        if (g_nServer_active)
            g_server.ServerRunFrame();
        PROFILE_END(start, "Server frame time: %f sec\n");
        mouse->Slot14();
        gameTime += frameDelta;
        g_dClient_frame_delta_sec = frameDelta;
        if (!g_nIs_dedicated_server) {
            PROFILE_START(start);
            g_clientRuntime.ClientRunFrameAndPollServer();
            PROFILE_END(start, "Client frame time: %f sec\n");
        }
        g_cdAudio.MciUpdateVolumeAndPlayback();
        if (g_cvar_ShowActivate.integerValue)
            g_pEngineHost->PrintFormatted(5, "Active: %d, Minimized: %d, Pause: %d\n",
                g_nApp_active, g_nApp_minimized, g_nGame_paused);
        if (g_cvar_ShowTrace.integerValue)
            g_pEngineHost->PrintFormatted(5, "Tr: %d (B: %d, RE: %d); Chk: %d (B: %d, RE: %d)\n",
                g_nTotalTraceCount, g_nTraceBrushTests, g_nTraceCollisionObjectTests,
                g_nPointTraceCount, g_nPointTestBrushCount, g_nPointTestCollisionObjectCount);
        PROFILE_END(frameStart, "Full Frame time: %f sec\n");
        ++frameCount;
    } SHINE_UNGUARD
}
#undef PROFILE_START
#undef PROFILE_END
