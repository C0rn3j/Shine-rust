#include "system_win32.h"
#include "config.h"
#include "console_variables.h"
#include "guard.h"

extern "C" {
extern void* g_pIRender3D;
extern int g_nExitRequested;
extern NetworkCvar g_cvar_vid_FullScreen, g_cvar_vid_ColorDepth, g_cvar_vid_AlphaDepth;
extern NetworkCvar g_cvar_vid_ZDepth, g_cvar_vid_StencilDepth, g_cvar_vid_Gamma;
extern NetworkCvar g_cvar_vid_XPos, g_cvar_vid_YPos, g_cvar_vid_Width, g_cvar_vid_Height;
extern char g_szSounds_resource_path[], g_szScripts_resource_path[], g_szMovies_resource_path[];
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
unsigned __cdecl strlen(const char*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
}
extern CConfigFile* g_pConfigIni;
extern ShineCpuInfo g_cpuInfo;
extern char g_mouseDriverName[], g_renderDriverName[];
extern char g_savePath[], g_idealLogDirectory[], g_szSystem_resource_path[];
extern char g_mapsPath[], g_modelsPath[], g_texturesPath[], g_musicPath[];
extern char g_botMapsPath[], g_demosPath[], g_effectorsPath[], g_hwEffectorsPath[];
extern char g_terrainsPath[], g_cdPath[];
void CreateShineLogWindow() throw();

CSystemInterface::CSystemInterface() {
    g_pEngineHost = this;
    CreateShineLogWindow();
    mouse = 0;
    joystick = 0;
    keyboard = 0;
    g_pIRender3D = 0;
}

CSystemInterface::~CSystemInterface() {}

void ShineEngineHost::InitDevices(int argc, char** argv) {
    g_cpuInfo.DetectCpuAndCalibrateTimer();
    StartupConfig();
    ((CSystemInterface*)this)->DispatchCommandLineArguments(argc, argv);
    strcpy(g_renderDriverName, g_pConfigIni->GetString("Engine", "RenderDevice", "auto"));
    Slot08(argc, argv);
    ConstructInput();
    LoadInputConfig();
    Slot14();
}

int ShineEngineHost::Slot08(int, char**) { return 1; }

int ShineEngineHost::ConstructInput() {
    CSystemInterface* system = (CSystemInterface*)this;
    system->keyboard = new CInputObject;
    return system->keyboard != 0;
}

int ShineEngineHost::LoadInputConfig() {
    strcpy(g_mouseDriverName, g_pConfigIni->GetString("Engine", "InputDevice", "auto"));
    return 1;
}

void ShineEngineHost::CopyOrFormatString(const char* filename, const char* dir, char* out) {
    if (!dir) {
        strcpy(out, filename);
        return;
    }
    strcpy(out, dir);
    char last = dir[strlen(dir) - 1];
    if (last != '/' && last != '\\')
        strcat(out, "/");
    strcat(out, filename);
}

void ShineEngineHost::StartupConfig() {
    g_cvar_vid_FullScreen.ConsoleVariableRegister();
    g_cvar_vid_ColorDepth.ConsoleVariableRegister();
    g_cvar_vid_AlphaDepth.ConsoleVariableRegister();
    g_cvar_vid_ZDepth.ConsoleVariableRegister();
    g_cvar_vid_StencilDepth.ConsoleVariableRegister();
    g_cvar_vid_Gamma.ConsoleVariableRegister();
    g_cvar_vid_XPos.ConsoleVariableRegister();
    g_cvar_vid_YPos.ConsoleVariableRegister();
    g_cvar_vid_Width.ConsoleVariableRegister();
    g_cvar_vid_Height.ConsoleVariableRegister();

    strcpy(g_savePath, g_pConfigIni->GetString("Directories", "SavePath", "../Data/Save"));
    strcpy(g_idealLogDirectory, g_pConfigIni->GetString("Directories", "CachePath", "../Data/Cache"));
    strcpy(g_szSystem_resource_path, g_pConfigIni->GetString("Directories", "SystemPath", "../Data/System"));
    strcpy(g_mapsPath, g_pConfigIni->GetString("Directories", "MapsPath", "../Data/Maps"));
    strcpy(g_modelsPath, g_pConfigIni->GetString("Directories", "ModelsPath", "../Data/Models"));
    strcpy(g_texturesPath, g_pConfigIni->GetString("Directories", "TexturesPath", "../Data/Textures"));
    strcpy(g_szSounds_resource_path, g_pConfigIni->GetString("Directories", "SoundsPath", "../Data/Sounds"));
    strcpy(g_musicPath, g_pConfigIni->GetString("Directories", "MusicPath", "../Data/Music"));
    strcpy(g_szScripts_resource_path, g_pConfigIni->GetString("Directories", "ScriptsPath", "../Data/Scripts"));
    strcpy(g_botMapsPath, g_pConfigIni->GetString("Directories", "BotMapsPath", "../Data/BotMaps"));
    strcpy(g_demosPath, g_pConfigIni->GetString("Directories", "DemosPath", "../Data/Demos"));
    strcpy(g_effectorsPath, g_pConfigIni->GetString("Directories", "EffectorsPath", "../Data/Effectors"));
    strcpy(g_hwEffectorsPath, g_pConfigIni->GetString("Directories", "HWEffectorsPath", "../Data/HWEffectors"));
    strcpy(g_terrainsPath, g_pConfigIni->GetString("Directories", "TerrainsPath", "../Data/Terrains"));
    strcpy(g_szMovies_resource_path, g_pConfigIni->GetString("Directories", "VideoPath", "../Data/Video"));
    strcpy(g_cdPath, g_pConfigIni->GetString("Directories", "CDPath", "D:"));
}

void CSystemInterface::DispatchCommandLineArguments(int argc, char** argv) {
    for (int i = 1; i < argc; ++i)
        HandleHelpCommandLineArg(argc, argv, &i);
}

void CSystemInterface::HandleHelpCommandLineArg(int, char** argv, int* index) {
    if (!_stricmp("-help", argv[*index])) {
        LogMessage();
        ((LogAppView*)g_pRealShineApp)->ShutdownFilesystemAndMemory();
        g_nExitRequested = 1;
    }
}
