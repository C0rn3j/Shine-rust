#include "app_win32.h"
#include "console_variables.h"
#include "guard.h"
#include "cycle_timer.h"
#include "world_collision.h"

typedef float (__cdecl* SwapFloat)(float);
typedef int (__cdecl* SwapLong)(int);
typedef short (__cdecl* SwapShort)(short);
typedef int (__cdecl* LoadModel)(char*);
typedef ServerTraceResult (__cdecl* DisplayTrace)(const float*, const float*, const float*,
                                                const float*, int, unsigned);
struct CMaterial;
struct DisplayStartup {
    ShineAllocator* allocator;
    float* seconds;
    ShineEngineHost* host;
    UIPathHost* app;
    char *models, *textures, *system, *maps, *effectors, *hardwareEffectors, *terrains;
    char* driver;
    void* field30;
    SwapShort littleShort;
    SwapLong bigLong, littleLong;
    SwapFloat bigFloat, littleFloat;
    int *cursorX, *cursorY, *reload;
    int field54;
    double secondsPerTick;
    int dedicated;
    void** materials;
    int* materialCount;
    CMaterial* (__cdecl* material)(char*, int);
    void (__cdecl* setStyle)(int, char*);
    void (__cdecl* copyStyle)(int, int);
    int (__cdecl* sound)(const char*, int);
    void (__cdecl* registerCvar)(NetworkCvar*);
    void (__cdecl* unregisterCvar)(NetworkCvar*);
    NetworkCvar* (__cdecl* findCvar)(char*);
    void (__cdecl* setCvar)(char*, char*);
    DisplayTrace clientTrace, worldTrace;
    void (__cdecl* boxBounds)(const float*, const float*);
    int* debugKey;
    void **window, **instance;
    void* windowCallbacks;
    int fielda8;
    LoadModel loadModel;
    char*** modelTable;
    int* modelCount;
    void* textureTable;
    ShineCpuInfo* cpu;
    void** effectorTable;
    int* effectorCount;
};
typedef char CheckDisplayStartup[sizeof(DisplayStartup) == 0xc8 ? 1 : -1];
typedef AppDisplay* (__cdecl* DisplayConstructor)(int, int, DisplayStartup*);

extern "C" {
extern AppDisplay* g_pIRender3D;
extern int g_nIs_dedicated_server;
extern NetworkCvar g_cvar_vid_Width, g_cvar_vid_Height, g_cvar_vid_FullScreen, g_cvar_vid_ColorDepth;
extern LoadModel g_pfnModel_load_callback;
extern char*** g_modelTable;
extern void *ghWnd, *g_hInstance;
extern SwapFloat g_pfnBig_float, g_pfnLittle_float;
extern SwapLong g_pfnBig_long, g_pfnLittle_long;
extern SwapShort g_pfnLittle_short;
void __cdecl ConsoleVariableSetStringByName(char*, char*);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
__declspec(dllimport) int __cdecl _strnicmp(const char*, const char*, unsigned);
__declspec(dllimport) void* __stdcall LoadLibraryA(const char*);
__declspec(dllimport) DisplayConstructor __stdcall GetProcAddress(void*, const char*);
}
extern char g_renderDriverName[], g_selectedDriverName[];
extern char g_mapsPath[], g_modelsPath[], g_texturesPath[], g_szSystem_resource_path[];
extern char g_effectorsPath[], g_hwEffectorsPath[], g_terrainsPath[];
extern int *g_clientModelCount, *g_clientEffectorCount;
extern void *g_clientTextures, **g_clientEffectors;
extern void* g_windowCallbacks[];
extern int g_screenCursorX, g_screenCursorY, g_resourceReload;
extern int g_nDebug_key_pressed, g_altDown;
extern float g_uiSeconds;
extern ShineArray g_materials;
extern ShineCpuInfo g_cpuInfo;
extern CConsole g_console;
extern AppHud g_appHud;
extern UiComposite g_uiComposite;
CMaterial* MaterialFindOrCreateByName(char*, int);
int SoundRegisterAndLoadByName(const char*, int);
void SetLightStyleString(int, char*);
void CopyLightStyleEntry(int, int);
void RendererCvarRegisterThunk(NetworkCvar*);
void RendererCvarUnregisterThunk(NetworkCvar*);
ServerTraceResult RendererClientTraceThunk(const float*, const float*, const float*, const float*, int, unsigned);
ServerTraceResult RendererWorldSweepTraceThunk(const float*, const float*, const float*, const float*, int, unsigned);
void RendererWorldSetBoxHullBoundsThunk(const float*, const float*);

AppDisplay* CRealShineApp::LoadAndInitializeRenderDriver(int argc, int argv, char* driver,
        DisplayStartup* startup, const char* title, void (__cdecl* callback)()) {
    strcpy(g_selectedDriverName, driver);
    startup->driver = g_selectedDriverName;
    g_pEngineHost->PrintFormatted(4, "\n  ==== Try to open render library '%s' ====\n", driver);
    int i = 0;
    while (driver[i] && driver[i] != '.')
        ++i;
    if (!driver[i]) {
        g_pEngineHost->PrintFormatted(4, "Can't open renderdevice '%s'\n", driver);
        return 0;
    }
    driver[i] = 0;
    strcat(driver, ".dll");
    displayModule = LoadLibraryA(driver);
    if (!displayModule) {
        g_pEngineHost->PrintFormatted(4, "Couldn't load library <%s>\n", driver);
        return 0;
    }
    DisplayConstructor construct = GetProcAddress(displayModule, "PackageRenderConstructor");
    if (!construct) {
        g_pEngineHost->AppendConsoleEdit("Library '%s' isn't Shine render library\n", driver);
        UnloadDynamicLibraryModule();
        return 0;
    }
    AppDisplay* display = construct(argc, argv, startup);
    if (!display) {
        g_pEngineHost->PrintFormatted(4, "Couldn't construct render driver '%s'\n", driver);
        UnloadDynamicLibraryModule();
        return 0;
    }
    if (callback)
        callback();
    g_pfnModel_load_callback = startup->loadModel;
    g_clientModelCount = startup->modelCount;
    g_clientEffectorCount = startup->effectorCount;
    g_clientEffectors = startup->effectorTable;
    g_clientTextures = startup->textureTable;
    g_modelTable = startup->modelTable;
    if (!display->Initialize(title)) {
        delete display;
        UnloadDynamicLibraryModule();
        return 0;
    }
    return display;
}

int CRealShineApp::InitializeSelectedRenderer(int argc, int argv, int name, int hook) {
    char driver[128];
    DisplayStartup startup;
    startup.bigFloat = g_pfnBig_float;
    startup.bigLong = g_pfnBig_long;
    startup.allocator = g_pMemoryAllocator;
    startup.app = g_pRealShineApp;
    startup.host = g_pEngineHost;
    startup.dedicated = g_nIs_dedicated_server;
    startup.secondsPerTick = g_dRdtsc_seconds_per_tick;
    startup.effectors = g_effectorsPath;
    startup.hardwareEffectors = g_hwEffectorsPath;
    startup.terrains = g_terrainsPath;
    startup.maps = g_mapsPath;
    startup.models = g_modelsPath;
    startup.cursorX = &g_screenCursorX;
    startup.cursorY = &g_screenCursorY;
    startup.instance = &g_hInstance;
    startup.reload = &g_resourceReload;
    startup.window = &ghWnd;
    startup.windowCallbacks = g_windowCallbacks;
    startup.system = g_szSystem_resource_path;
    startup.textures = g_texturesPath;
    startup.littleFloat = g_pfnLittle_float;
    startup.littleLong = g_pfnLittle_long;
    startup.littleShort = g_pfnLittle_short;
    startup.materials = &g_materials.data;
    startup.materialCount = &g_materials.count;
    startup.material = MaterialFindOrCreateByName;
    startup.setStyle = SetLightStyleString;
    startup.copyStyle = CopyLightStyleEntry;
    startup.debugKey = &g_nDebug_key_pressed;
    startup.seconds = &g_uiSeconds;
    startup.registerCvar = RendererCvarRegisterThunk;
    startup.unregisterCvar = RendererCvarUnregisterThunk;
    startup.setCvar = ConsoleVariableSetStringByName;
    startup.findCvar = ConsoleVariableFindByName;
    startup.cpu = &g_cpuInfo;
    startup.fielda8 = 0;
    startup.sound = SoundRegisterAndLoadByName;
    startup.clientTrace = RendererClientTraceThunk;
    startup.worldTrace = RendererWorldSweepTraceThunk;
    startup.boxBounds = RendererWorldSetBoxHullBoundsThunk;

    if (!_strnicmp("Auto", g_renderDriverName, 4)) {
        strcpy(driver, "RendD3D8.auto");
        g_pIRender3D = LoadAndInitializeRenderDriver(argc, argv, driver, &startup,
                                                   (const char*)name, (void (*)())hook);
        if (g_pIRender3D)
            return 1;
        strcpy(driver, "RendOGL.auto");
        g_pIRender3D = LoadAndInitializeRenderDriver(argc, argv, driver, &startup,
                                                   (const char*)name, (void (*)())hook);
    } else {
        strcpy(driver, g_renderDriverName);
        g_pIRender3D = LoadAndInitializeRenderDriver(argc, argv, driver, &startup,
                                                   (const char*)name, (void (*)())hook);
    }
    return g_pIRender3D != 0;
}

void VideoApplyChangedDisplayMode() {
    int changed = 0;
    if (g_nDebug_key_pressed == 10 && g_altDown) {
        float fullscreen = 0;
        if (!g_cvar_vid_FullScreen.integerValue)
            fullscreen = 1;
        g_cvar_vid_FullScreen.ConsoleVariableSetFloatValue(fullscreen);
        g_nDebug_key_pressed = 0;
        g_altDown = 0;
    }
    enum { Modified = 2 };
    if (g_cvar_vid_FullScreen.flags & Modified) {
        g_cvar_vid_FullScreen.flags &= ~Modified;
        changed |= 1;
    }
    if (g_cvar_vid_Width.flags & Modified) {
        g_cvar_vid_Width.flags &= ~Modified;
        changed |= 2;
    }
    if (g_cvar_vid_Height.flags & Modified) {
        g_cvar_vid_Height.flags &= ~Modified;
        changed |= 4;
    }
    if (g_cvar_vid_ColorDepth.flags & Modified) {
        g_cvar_vid_ColorDepth.flags &= ~Modified;
        changed |= 8;
    }
    if (!changed)
        return;
    int height = g_cvar_vid_Height.integerValue;
    int width = g_cvar_vid_Width.integerValue;
    int depth = g_cvar_vid_ColorDepth.integerValue;
    int fullscreen = g_cvar_vid_FullScreen.integerValue;
    if (!(changed & 8) && width < 512) {
        width = 512;
        height = 384;
    }
    if (changed & 8) {
        if (depth < 15)
            depth = 15;
        else if (depth > 32)
            depth = 32;
        else if (depth != 15 && depth != 16 && depth != 24 && depth != 32)
            depth = 16;
    }
    if (fullscreen) {
        if (width < 640) {
            width = 512; height = 384;
        } else if (width < 800) {
            width = 640; height = 480;
        } else if (width < 1024) {
            width = 800; height = 600;
        } else if (width < 1280) {
            width = 1024; height = 768;
        } else if (width < 1600) {
            width = 1280; height = 1024;
        } else {
            width = 1600; height = 1200;
        }
    }
    g_cvar_vid_Width.ConsoleVariableSetFloatValue((float)width);
    g_cvar_vid_Height.ConsoleVariableSetFloatValue((float)height);
    g_cvar_vid_ColorDepth.ConsoleVariableSetFloatValue((float)depth);
    g_pIRender3D->Shutdown(1);
    ((CSystemInterface*)g_pEngineHost)->mouse->Shutdown();
    ((CSystemInterface*)g_pEngineHost)->mouse = 0;
    ((CWin32JoystickBase*)((CSystemInterface*)g_pEngineHost)->joystick)->Shutdown();
    ((CSystemInterface*)g_pEngineHost)->joystick = 0;
    if (!g_pIRender3D->Initialize("Shine-2")) {
        g_cvar_vid_Width.ConsoleVariableSetFloatValue(640);
        g_cvar_vid_Height.ConsoleVariableSetFloatValue(480);
        g_cvar_vid_FullScreen.ConsoleVariableSetFloatValue(0);
        g_cvar_vid_ColorDepth.ConsoleVariableSetFloatValue(16);
        if (!g_pIRender3D->Initialize("Shine-2"))
            g_pEngineHost->ErrorFormatted("Can't init render driver '%s'", g_renderDriverName);
    }
    g_console.ConsoleLoadInterfaceLogo();
    g_appHud.ClientInitializeHudResources();
    g_uiComposite.UpdateCalibrationUiLayout();
    ((CRealShineApp*)g_pRealShineApp)->InitializeInputAndAudioDevices();
    g_cvar_vid_Width.flags &= ~Modified;
    g_cvar_vid_Height.flags &= ~Modified;
    g_cvar_vid_FullScreen.flags &= ~Modified;
    g_cvar_vid_ColorDepth.flags &= ~Modified;
}
