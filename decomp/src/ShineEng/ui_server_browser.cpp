#include "ui_lists.h"
#include "config.h"
#include "network_schedule.h"
#include "cycle_timer.h"
#include "app_win32.h"
#include "path_host.h"
#include "console_variables.h"
#include "rules_profile.h"

extern "C" {
char* __cdecl strcpy(char*, const char*);
unsigned __cdecl strlen(const char*);
void* __cdecl memset(void*, int, unsigned);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __stdcall DeleteFileA(const char*);
float __cdecl ConsoleVariableGetNumericValueByName(char*);
char* __cdecl ConsoleVariableGetStringByName(char*);
void __cdecl ConsoleVariableSetFloatByName(char*, float);
void __cdecl ConsoleVariableSetStringByName(char*, char*);
extern char g_szEmptyString[], g_demoDirectory[];
extern WinsockLanDriver* g_lanDrivers[];
}

inline void* UIControl::operator new(unsigned size) {
    void* memory = g_pMemoryAllocator->Allocate(size, (unsigned)"new CMessageReceiver");
    memset(memory, 0, size);
    return memory;
}

struct MenuLocalizedText {
    int fields00[3];
    const char* text;
};

static inline const char* LocalizedLabel(NameHandle name) {
    MenuLocalizedText* entry;
    if (name.index < Localization::overrides.count &&
        (entry = ((MenuLocalizedText**)Localization::overrides.data)[name.index]) != 0)
        return entry->text;
    return name.Text();
}

// These sites pass g_localizer in ECX to 10024fd0. The entry also
// serves callers of the stack-only NameTableGetEntryIfInRange view.
struct BrowserLocalizer {
    MenuLocalizedText* Lookup(int index);
    __forceinline const char* Label(int index) {
        MenuLocalizedText* entry = Lookup(index);
        return entry ? entry->text : ((char**)NameTable::entries.data)[index] + 12;
    }
};
extern "C" BrowserLocalizer g_localizer;

extern "C" ShineEngineHost* g_pEngineHost;
static inline CSystemInterface* System() { return (CSystemInterface*)g_pEngineHost; }
static inline char* GetEditText(UIFramedTextEdit* edit) { return edit->text; }
struct BrowserShade : UIColor4 {
    BrowserShade(float value) { r = g = b = a = value; }
};
extern "C" int g_hudGameType;
extern int g_totalBots;
static inline int Width(UIControl* control) { return control->bounds.width; }
static inline int Height(UIControl* control) { return control->bounds.height; }
static inline void SelectChoice(UIChoiceControl* control, int index) {
    if (index < control->count)
        control->selected = index;
}

struct RendererSelection {
    int type;
    char name[32], suffix[32];
};
extern RendererSelection g_currentRenderer, g_savedRenderer;
extern char g_renderDriverName[];
extern UiComposite g_uiComposite;
extern int g_eKey_dest;
extern CNet g_networkMessages;
extern CConfigFile* g_pConfigIni;
extern UIWindow *g_uiDesktop, *g_pUiWinControls;
extern int g_quitWidth, g_quitInset, g_cancelWidth, g_okWidth, g_rightInset, g_leftInset;

static __forceinline UIComponentContainer& Menu() {
    return (UIComponentContainer&)g_uiComposite.first;
}

unsigned ResolveUIServerMapPreviewResource(UIImageDescriptor*);
void ConfigWriteConsoleVariableString(const char*, const char*, const char*);
void ParseMapEntitiesForServerWindow(int);
void UIServerBrowserRefreshLocalList();

// Each selected bot has a 675-byte record. The portrait starts 355 bytes
// after the text shown under the list.
struct BrowserBot {
    char description[50], script[305], portrait[20], skill[3][100];
};
typedef char CheckBrowserBot[sizeof(BrowserBot) == 675 ? 1 : -1];
extern BrowserBot g_botDescriptions[];
extern int g_botDifficulty, g_botRed, g_newServerTeamMode, g_addedBotCount;
extern ShineArray g_newServerMapNames, g_uiArray1029a360, g_uiArray1029a350, g_uiArray1029cd58;
static __forceinline void ClearArray(ShineArray& a) {
    if (a.data) {
        g_pMemoryAllocator->Free(a.data);
        a.data = 0;
    }
    a.count = a.capacity = 0;
}

// Same subsystem view as the datagram driver.
#define NET_STATE (*reinterpret_cast<CNetworkSubsystem*>(&g_networkMessages))
extern int g_browserTab, g_masterRows;
extern float g_lastMasterUpdate;

struct BrowserSkin {
    char model[52];
    int color;
    char effector[52];
};
typedef char CheckBrowserSkin[sizeof(BrowserSkin) == 108 ? 1 : -1];
extern ShineArray g_skinDefinitions;
static __forceinline BrowserSkin& Skin(int i) {
    return ((BrowserSkin*)g_skinDefinitions.data)[i];
}
extern int g_crosshairType, g_selectedSkin;
extern int g_savedFullscreen, g_savedDepth, g_savedZDepth, g_savedWidth, g_savedHeight;
extern char g_savedDriverOption[];

void UIReadAndSnapshotRendererSelection();
void UIChoiceSetFromConsoleVariable(UIChoiceControl*, const char*);
void UIChoiceSetFromInvertedConsoleVariable(UIChoiceControl*, const char*);
extern int g_savedNoFog, g_savedCurveChoice;
void VideoSettingsUpdateCustomOpenGlDriverControls();
void ConfigWriteFormattedInteger(const char*, const char*, int);
void ConfigWriteFormattedFloat(const char*, const char*, float);
void OverwriteConfigSectionString(const char*, const char*, const char*);
extern "C" char* __cdecl FormatSharedBuffer(char*, ...);
extern "C" __declspec(dllimport) int __cdecl atoi(const char*);
extern int g_addedBots[];
extern int g_cfgIdentityTarget;
extern int g_cfgNoMarks;
extern int g_cfgDrawFps;
extern int g_cfgAlwaysRun;
extern int g_cfgBlood;
extern int g_cfgIconItems;
extern int g_cfgDrawGun;
extern float g_cfgCartridgeTime;
extern int g_cfgGibs;
extern int g_cfgNoSplash;
extern int g_cfgNoShadows;
extern int g_cfgSmokeTrail;
extern int g_cfgAutoSwitch;

struct DemoFindData {
    unsigned attributes, created, accessed, written, size;
    char name[260];
};
extern "C" {
__declspec(dllimport) int __cdecl _findfirst(const char*, DemoFindData*);
__declspec(dllimport) int __cdecl _findnext(int, DemoFindData*);
void PathCopyWithBackslashes(char*, char*);
void PathCopyWithoutExtensionUnbounded(char*, char*);
void* AllocateAviObject(unsigned size);
extern int g_nServer_max_clients;
extern NetworkCvar g_cvar_net_publishmystatus;
extern NetworkCvar g_cvar_sv_GameType, g_cvar_sv_RuleTask;
extern NetworkCvar g_cvar_vid_Width, g_cvar_vid_Height, g_cvar_vid_FullScreen, g_cvar_vid_ColorDepth;
}
extern char* g_demoPattern; // "*.sdm"
extern int g_previousQuality, g_previousResolution, g_previousFullscreen;
extern int g_previousDriver, g_previousExtensions;
extern unsigned char g_serverStorage[];

static inline void SetChecked(UICheckBox* box, bool state) {
    if (box->checked != state) {
        box->checked = state;
        if (box->onChange)
            box->onChange();
    }
}

static inline void AppendSetting(ShineArray& settings, int value) {
    int i = settings.count;
    ((UIPointers&)settings).Extend(1);
    ((int*)settings.data)[i] = value;
}

template<class T> static inline void AppendEntry(ShineArray& array, const T& entry) {
    int i = array.count++;
    if (array.count > array.capacity) {
        array.capacity = array.count + (array.count >> 2) + 32;
        void* old = array.data;
        unsigned size = array.capacity * sizeof(T);
        array.data = g_pMemoryAllocator->Reallocate(old, size, (unsigned)"TArray");
    }
    ((T*)array.data)[i] = entry;
}

extern "C" {
char* __cdecl strcat(char*, const char*);
__declspec(dllimport) char* __cdecl strtok(char*, const char*);
void ConsoleVariableBuildModifiedInfoString(int mask, char* output);
extern int g_viewActive;
extern CConsole g_screenConsole;
extern AppHud g_screenHud;
extern AppDisplay* g_pIRender3D;
}
struct VideoDisplay : AppDisplay {
    virtual void Slot118();
    virtual void SetDriver(const char* name);
};
extern char g_previousDriverName[64];
extern bool g_calibrate;
void UIChoiceWriteConsoleVariable(UIChoiceControl*, const char*);
void UIChoiceWriteInvertedConsoleVariable(UIChoiceControl*, const char*);
void VideoSettingsRefreshRendererControls();
struct UIMessageColor {
    float r, g, b, a;
};
struct MessageBlack : UIMessageColor {
    MessageBlack() {
        r = 0;
        g = 0;
        b = 0;
        a = 1;
    }
};
void CloseModalMessageDialogCallback();
bool UIBuildModalMessageDialog(int width, int height, const char* title, const char* message,
                               void (*callback)(), bool, bool, UIMessageColor color, bool);
static inline CRealShineApp* Application() { return (CRealShineApp*)g_pRealShineApp; }
static inline void ResetVideoFlags() {
    g_cvar_vid_Width.flags &= ~2;
    g_cvar_vid_Height.flags &= ~2;
    g_cvar_vid_FullScreen.flags &= ~2;
    g_cvar_vid_ColorDepth.flags &= ~2;
}

template<class T> static inline int Selected(T* ctrl) { return ctrl->selected; }
static inline char*& DemoAt(int i) { return ((char**)g_uiArray1029cd58.data)[i]; }
UIFrameWindow* UIBuildWindowFromConfig(const char* section);
UILabel* UIBuildLabelFromConfig(const char* section);
UIFramedTextEdit* UIBuildFramedTextEditFromConfig(const char* section);
UIFramedButton* BuildUIMessageReceiverFromConfig(const char* section);
UIChoiceControl* UIBuildChoiceControlFromConfig(const char* section);
UITextList* UIBuildTextListFromConfig(const char* section);
UIMultiColumnList* UIBuildMultiColumnListFromConfig(const char* section);
UIImageControl* BuildUIImageControlFromConfig(const char* section);
UIHorizontalBar* UIBuildWrappedTextScrollbarFromConfig(const char* section);
UICheckBox* BuildUIEditOrLabelControlFromConfig(const char* section);

extern UIActionButton* g_applyOptions;
extern UIActionButton* g_applyVideo;
extern UIActionButton* g_applyRate;
extern UIActionButton* g_applyGame;
extern UIActionButton* g_cancelBot;
extern UIActionButton* g_BtnAddBotAdd;
extern UIActionButton* g_applyPlayer;
extern UICheckBox* g_ChkNewServerNsps;
extern UICheckBox* g_ChkNewServerWriteDemo;
extern UICheckBox* g_timedemo;
extern UICheckBox* g_ChkMpWriteDemo;
extern UIChoiceControl* g_ChoiceAddBotDifficulty;
extern UIChoiceControl* g_pNewServerModeSelector;
extern UIChoiceControl* g_videoSkyFlatChoice;
extern UIChoiceControl* g_videoSunFlaresChoice;
extern UIChoiceControl* g_videoCoronasChoice;
extern UIChoiceControl* g_videoSkyQualityChoice;
extern UIChoiceControl* g_videoBumpMappingChoice;
extern UIChoiceControl* g_videoPortalsChoice;
extern UIChoiceControl* g_videoLightStylesChoice;
extern UIChoiceControl* g_videoFogChoice;
extern UIChoiceControl* g_videoCurveSubdivisionsChoice;
extern UIChoiceControl* g_videoDetailTexturesChoice;
extern UIChoiceControl* g_videoDynamicLightsChoice;
extern UIChoiceControl* g_videoLightCalculationChoice;
extern UIChoiceControl* g_videoMipMappingChoice;
extern UIChoiceControl* g_videoTextureProceduresChoice;
extern UIChoiceControl* g_videoTextureResolutionChoice;
extern UIChoiceControl* g_videoTextureFilterChoice;
extern UIChoiceControl* g_videoFogTessellationChoice;
extern UIChoiceControl* g_videoSimpleMipmapsChoice;
extern UIChoiceControl* g_videoTextureCompressionChoice;
extern UIChoiceControl* g_videoShadowsChoice;
extern UIChoiceControl* g_videoAnisotropyChoice;
extern UIChoiceControl* g_videoParticlesChoice;
extern UIChoiceControl* g_videoTreesChoice;
extern UIChoiceControl* g_videoHardwareLightsChoice;
extern UIChoiceControl* g_deviceChoice;
extern UIChoiceControl* g_driverChoice;
extern UIChoiceControl* g_extensionsChoice;
extern UIChoiceControl* g_adapterChoice;
extern UIChoiceControl* g_videoModeChoice;
extern UIChoiceControl* g_qualityChoice;
extern UIChoiceControl* g_rateChoice;
extern UIChoiceControl* g_gameIdentityTargetChoice;
extern UIChoiceControl* g_gameMarksChoice;
extern UIChoiceControl* g_gameDrawFpsChoice;
extern UIChoiceControl* g_gameAlwaysRunChoice;
extern UIChoiceControl* g_gameBloodChoice;
extern UIChoiceControl* g_gameIconItemsChoice;
extern UIChoiceControl* g_gameDrawGunChoice;
extern UIChoiceControl* g_gameCartridgeTimeChoice;
extern UIChoiceControl* g_gameGibsChoice;
extern UIChoiceControl* g_gameSplashChoice;
extern UIChoiceControl* g_gameShadowsChoice;
extern UIChoiceControl* g_gameSmokeTrailChoice;
extern UIChoiceControl* g_gameAutoSwitchChoice;
extern UIFramedButton* g_BtnNewServerStartMap;
extern UIFramedButton* g_BtnNewServerAddMap;
extern UIFramedButton* g_BtnServerHostStartMap;
extern UIFramedButton* g_demoPlay;
extern UIFramedButton* g_demoDelete;
extern UIFramedButton* g_BtnMpLanGames;
extern UIFramedButton* g_BtnMpInternetGames;
extern UIFramedButton* g_BtnMpRefresh;
extern UIFramedButton* g_BtnMpServerHost;
extern UIFramedButton* g_BtnMpNewServer;
extern UIFramedButton* g_BtnMpJoinSecondary;
extern UIFramedButton* g_BtnMpJoinPrimary;
extern UIFramedButton* g_BtnInGameResume;
extern UIFramedButton* g_BtnInGameLoad;
extern UIControl* g_pUiBtnInGameIgrab;
extern UIControl* g_pUiBtnInGameIgrdb;
extern UIControl* g_pUiBtnInGameQuit;
extern UIFramedButton* g_BtnInGameIgrc;
extern UIControl* g_pUiBtnInGameIgjr;
extern UIControl* g_pUiBtnInGameIgjb;
extern UIFramedButton* g_BtnVideoRenderOpt;
extern UIFramedButton* g_BtnSettingsControls;
extern UIFramedButton* g_BtnSettingsSound;
extern UIFramedButton* g_BtnSettingsDisplay;
extern UIFramedButton* g_BtnSettingsGameOpt;
extern UIFramedButton* g_BtnSettingsPlayer;
extern UIFramedButton* g_BtnSettingsNetwork;
extern UIFramedButton* g_BtnSettingsCgsb;
extern UIFramedTextEdit* g_timeLimit;
extern UIFramedTextEdit* g_fragLimit;
extern UIFramedTextEdit* g_captureLimit;
extern UIFramedTextEdit* g_pNewServerPointsEdit;
extern UIFramedTextEdit* g_maxPlayers;
extern UIFramedTextEdit* g_hostname;
extern UIFramedTextEdit* g_serverDemoName;
extern UIFramedTextEdit* g_hostName;
extern UIFramedTextEdit* g_hostPort;
extern UIFramedTextEdit* g_clientDemoName;
extern UIFramedTextEdit* g_driverEdit;
extern UIFramedTextEdit* g_playerName;
extern UIHorizontalBar* g_gammaBar;
extern UIHorizontalBar* g_viewBar;
extern UIHorizontalBar* g_skinBar;
extern UIHorizontalBar* g_crosshairBar;
extern UIImageControl* g_ImgAddBotPortrait;
extern UIImageControl* g_ImgAddBotTcp;
extern UIImageControl* g_ImgNewServerMap;
extern UIImageControl* g_ImgMpJoinMap;
extern UIImageControl* g_ImgPlayerSetupSkin;
extern UIImageControl* g_ImgPlayerSetupColor;
extern UILabel* g_LabelAddBotDesc;
extern UILabel* g_LabelAddBotTitle;
extern UILabel* g_LabelNewServerCount;
extern UILabel* g_pNewServerPointsLabel;
extern UILabel* g_LabelMpGameserverStatus;
extern UILabel* g_LabelMpBrowserStatus;
extern UILabel* g_LabelVideoOglInfo;
extern UILabel* g_LabelVideoOglInfo1;
extern UILabel* g_LabelVideoDriver1;
extern UILabel* g_LabelVideoDriver2;
extern UILabel* g_LabelVideoBrightness;
extern UILabel* g_LabelVideoDetailActive;
extern UIMultiColumnList* g_botList;
extern UIMultiColumnList* g_localList;
extern UIMultiColumnList* g_masterList;
extern UITextList* g_ListAddBotNames;
extern UITextList* g_mapList;
extern UITextList* g_demoList;
extern UITextList* g_ListVideoResolutions;
extern UIWindow* g_WinAddBot;
extern UIWindow* g_pNewServerWindow;
extern UIWindow* g_WinServerHost;
extern UIWindow* g_WinDemo;
extern UIWindow* g_pMultiplayerBrowserWindow;
extern UIWindow* g_pUiWinInGameMenu;
extern UIWindow* g_pRendererOptionsWindow;
extern UIWindow* g_pVideoSettingsWindow;
extern UIWindow* g_WinNetworkOptions;
extern UIWindow* g_pGameOptionsWindow;
extern UIWindow* g_WinPlayerSetup;
extern UIWindow* g_WinSettingsMenu;

void ApplyServerHostNameCallback();
void ConnectSelectedLocalServerCallback();
void DisconnectFromInGameMenuCallback();
void OpenControlsSettingsWindowCallback();
void OpenGameOptionsWindowCallback();
void OpenPlayerSetupWindowCallback();
void OpenRendererOptionsWindowCallback();
void OpenSettingsMenuWindowCallback();
void OpenSoundSettingsWindowCallback();
void OpenVideoSettingsWindowCallback();
void ResumeGameFromInGameMenuCallback();
void UIOpenCalibrationWindow();
void UIShowQuitConfirmation();
void UIVideoGammaSliderChanged();
void UIViewSizeSliderChanged();

void RefreshAddBotSelectionCallback() {
    int limit = atoi(g_maxPlayers->text);
    if (g_addedBotCount < limit - 1) {
        g_addedBots[g_addedBotCount++] = Selected(g_ListAddBotNames);
        AppendSetting(g_uiArray1029a350, g_botDifficulty);
        if (g_newServerTeamMode) {
            AppendSetting(g_uiArray1029a360, g_botRed + 1);
            if (g_botRed)
                g_botList->SetColors(UIColor4(.8f, 0, 0, 1), UIColor4(1, 0, 0, 1), UIColor4(1, .2f, 0, 1));
            else
                g_botList->SetColors(UIColor4(0, 0, .8f, 1), UIColor4(0, 0, 1, 1), UIColor4(0, .2f, 1, 1));
        } else {
            g_botList->SetColors(UIColor4(0, 0, 0, 1), UIColor4(0, 0, 0, 1), UIColor4(0, 0, 0, 1));
        }
        switch (g_botDifficulty) {
        case 0:
            g_botList->Append(g_botDescriptions[Selected(g_ListAddBotNames)].description,
                              g_localizer.Label(NameHandle("EASY", 0).index), 0);
            break;
        case 1:
            g_botList->Append(g_botDescriptions[Selected(g_ListAddBotNames)].description,
                              g_localizer.Label(NameHandle("MEDIUM", 0).index), 0);
            break;
        case 2:
            g_botList->Append(g_botDescriptions[Selected(g_ListAddBotNames)].description,
                              g_localizer.Label(NameHandle("HARD", 0).index), 0);
            break;
        case 3:
            g_botList->Append(g_botDescriptions[Selected(g_ListAddBotNames)].description,
                              g_localizer.Label(NameHandle("Impossible", 0).index), 0);
            break;
        }
    }
}

void UIUpdateServerMapPreview() {
    if (g_mapList->lines.count > 0) {
        UIImageDescriptor image;
        image.x = 0;
        image.y = 0;
        image.width = 90;
        image.height = 90;
        image.SetColor(1);
        strcpy(image.name, ((char**)g_newServerMapNames.data)[g_mapList->selected]);
        if (ResolveUIServerMapPreviewResource(&image) & 0x10000)
            strcpy(image.name, "NoMap");
        g_ImgNewServerMap->SetImage(&image);
    }
}

void UIClearServerListAndUpdatePreview() {
    g_addedBotCount = 0;
    g_botList->Clear();
    ClearArray(g_uiArray1029a360);
    ClearArray(g_uiArray1029a350);
    UIUpdateServerMapPreview();
}

void UIUpdateSelectedBotPreview() {
    UIImageDescriptor image;
    image.x = 0;
    image.y = 0;
    image.width = 128;
    image.height = 128;
    strcpy(image.name, g_botDescriptions[g_ListAddBotNames->selected].portrait);
    g_ImgAddBotPortrait->SetImage(&image);
    g_LabelAddBotDesc->SetText(g_botDescriptions[g_ListAddBotNames->selected].description);
}

void ToggleAddBotTeamColorIndicator() {
    g_botRed = !g_botRed;
    UIImageDescriptor image;
    image.x = 0;
    image.y = 0;
    image.width = 100;
    image.height = 100;
    strcpy(image.name, "White");
    if (g_botRed) {
        image.color[0] = 1;
        image.color[1] = 0;
        image.color[2] = 0;
    } else {
        image.color[0] = 0;
        image.color[1] = 0;
        image.color[2] = 1;
    }
    image.color[3] = 1;
    g_ImgAddBotTcp->SetImage(&image);
}

void UIConfigureAddBotDialog() {
    g_BtnAddBotAdd->onClick = RefreshAddBotSelectionCallback;
    g_botRed = 0;
    if (g_newServerTeamMode) {
        g_LabelAddBotTitle->Show();
        g_ImgAddBotTcp->Show();
        g_WinAddBot->SetSize(440, 250);
        ToggleAddBotTeamColorIndicator();
        UIUpdateSelectedBotPreview();
    } else {
        g_LabelAddBotTitle->Hide();
        g_ImgAddBotTcp->Hide();
        g_WinAddBot->SetSize(320, 250);
        UIUpdateSelectedBotPreview();
    }
    g_BtnAddBotAdd->SetPosition(Width(g_WinAddBot) - 141, Height(g_WinAddBot) - 51);
    g_cancelBot->SetPosition(Width(g_WinAddBot) - 71, Height(g_WinAddBot) - 51);
}

void UpdateSelectedBotDifficultyCallback() {
    g_botDifficulty = g_ChoiceAddBotDifficulty->selected;
}

void UIBuildAddBotWindow() {
    g_WinAddBot = UIBuildWindowFromConfig("ABwnd");
    g_WinAddBot->AddChild(UIBuildLabelFromConfig("ABBL"));
    g_ListAddBotNames = UIBuildTextListFromConfig("ABBList");
    g_WinAddBot->AddChild(g_ListAddBotNames);
    g_ListAddBotNames->onPress = UIUpdateSelectedBotPreview;
    g_ImgAddBotPortrait = BuildUIImageControlFromConfig("ABBP");
    g_WinAddBot->AddChild(g_ImgAddBotPortrait);
    g_BtnAddBotAdd = new UIActionButton(Width(g_WinAddBot) - g_leftInset,
        Height(g_WinAddBot) - 51, g_okWidth, 21, g_localizer.Label(NameHandle("ok", 0).index), 3);
    g_BtnAddBotAdd->onClick = RefreshAddBotSelectionCallback;
    g_WinAddBot->AddChild(g_BtnAddBotAdd);
    g_LabelAddBotDesc = UIBuildLabelFromConfig("ABBDesc");
    g_WinAddBot->AddChild(g_LabelAddBotDesc);
    g_cancelBot = new UIActionButton(Width(g_WinAddBot) - g_rightInset,
        Height(g_WinAddBot) - 51, g_cancelWidth, 21, LocalizedLabel(NameHandle("Cancel", 0)), 3);
    g_WinAddBot->AddChild(g_cancelBot);
    for (int i = 0; i < g_totalBots; ++i)
        g_ListAddBotNames->Append(g_botDescriptions[i].description);
    g_ListAddBotNames->Select(0);
    UIUpdateSelectedBotPreview();
    g_LabelAddBotTitle = UIBuildLabelFromConfig("ABTL");
    g_WinAddBot->AddChild(g_LabelAddBotTitle);
    g_ImgAddBotTcp = BuildUIImageControlFromConfig("ABTCP");
    g_ImgAddBotTcp->onPress = ToggleAddBotTeamColorIndicator;
    g_ImgAddBotTcp->SetSize(100, 100);
    g_WinAddBot->AddChild(g_ImgAddBotTcp);
    g_ChoiceAddBotDifficulty = UIBuildChoiceControlFromConfig("ABBS");
    g_ChoiceAddBotDifficulty->Append(LocalizedLabel(NameHandle("EASY", 0)));
    g_ChoiceAddBotDifficulty->Append(LocalizedLabel(NameHandle("MEDIUM", 0)));
    g_ChoiceAddBotDifficulty->Append(LocalizedLabel(NameHandle("Hard", 0)));
    g_ChoiceAddBotDifficulty->Append(LocalizedLabel(NameHandle("Impossible", 0)));
    g_ChoiceAddBotDifficulty->onChange = UpdateSelectedBotDifficultyCallback;
    g_WinAddBot->AddChild(g_ChoiceAddBotDifficulty);
    g_WinAddBot->AddChild(UIBuildLabelFromConfig("ABBSL"));
}

void OpenAddBotDialogCallback() {
    UIConfigureAddBotDialog();
    Menu().SetModal(g_WinAddBot, false);
}

void StartNewServerFromDialogCallback() {
    char command[256];
    ConsoleVariableSetFloatByName("timelimit", (float)atoi(g_timeLimit->text));
    ConsoleVariableSetFloatByName("fraglimit", (float)atoi(g_fragLimit->text));
    ConsoleVariableSetFloatByName("capturelimit", (float)atoi(g_captureLimit->text));
    ConsoleVariableSetStringByName("hostname", g_hostname->text);
    sprintf(command, "maxplayers %s\n", g_maxPlayers->text);
    g_commandBuffer.CommandBufferAppendText(command);
    if (g_ChkNewServerNsps->checked) {
        g_cvar_net_publishmystatus.ConsoleVariableSetStringValue("1");
        g_pConfigIni->SetString("Network", "PublishMyStatus", "1");
    } else {
        g_cvar_net_publishmystatus.ConsoleVariableSetStringValue("0");
        g_pConfigIni->SetString("Network", "PublishMyStatus", "0");
    }
    switch (g_pNewServerModeSelector->selected) {
    case 0:
        g_cvar_sv_GameType.ConsoleVariableSetStringValue("DM");
        ConsoleVariableSetStringByName("sv_RuleProfile", "Arcade");
        break;
    case 1:
        ConsoleVariableSetStringByName("sv_RuleProfile", "Tactical");
        g_cvar_sv_GameType.ConsoleVariableSetStringValue("DM");
        break;
    case 2:
        ConsoleVariableSetStringByName("sv_RuleProfile", "Arcade");
        g_cvar_sv_GameType.ConsoleVariableSetStringValue("Team");
        break;
    case 3:
        ConsoleVariableSetStringByName("sv_RuleProfile", "Tactical");
        g_cvar_sv_GameType.ConsoleVariableSetStringValue("Team");
        break;
    case 4:
        ConsoleVariableSetStringByName("sv_RuleProfile", "Arcade");
        g_cvar_sv_GameType.ConsoleVariableSetStringValue("CTF");
        break;
    case 5:
        ConsoleVariableSetStringByName("sv_RuleProfile", "Tactical");
        g_cvar_sv_GameType.ConsoleVariableSetStringValue("CTF");
        break;
    case 6:
        ConsoleVariableSetStringByName("sv_RuleProfile", "Arcade");
        g_cvar_sv_GameType.ConsoleVariableSetStringValue("Assault");
        break;
    case 7:
        ConsoleVariableSetStringByName("sv_RuleProfile", "Tactical");
        g_cvar_sv_GameType.ConsoleVariableSetStringValue("Assault");
        break;
    case 8:
        ConsoleVariableSetStringByName("sv_RuleProfile", "Arcade");
        g_cvar_sv_GameType.ConsoleVariableSetStringValue("Domination");
        break;
    case 9:
        ConsoleVariableSetStringByName("sv_RuleProfile", "Tactical");
        g_cvar_sv_GameType.ConsoleVariableSetStringValue("Domination");
        break;
    default:
        goto modeReady;
    }
    g_cvar_sv_RuleTask.ConsoleVariableSetStringValue("None");
    ConsoleVariableSetFloatByName("sv_ruletasknum", 0);
    ((RuleServer&)g_serverStorage).GameRulesSelectGameTypeAndTask();
modeReady:
    if (System()->mouse->GetStatus() == 3) {
        g_commandBuffer.CommandBufferAppendText("v_drawgun 0\n");
        g_commandBuffer.CommandBufferAppendText("cl_CrosshaireType 0\n");
        g_commandBuffer.CommandBufferAppendText("cl_Identitytarget 0\n");
    }
    if (g_ChkNewServerWriteDemo->checked)
        sprintf(command, "record %s %s \n", g_serverDemoName->text, ((char**)g_newServerMapNames.data)[g_mapList->selected]);
    else
        sprintf(command, "lev %s \n", ((char**)g_newServerMapNames.data)[g_mapList->selected]);
    g_commandBuffer.CommandBufferAppendText(command);
    ConsoleVariableSetFloatByName("bot_damage_factor", 1);
    // The four difficulty choices share three skill scripts.
    char* skill;
    for (int i = 0; i < g_addedBotCount; ++i) {
        switch (((int*)g_uiArray1029a350.data)[i]) {
        case 0: skill = g_botDescriptions[g_addedBots[i]].skill[0]; break;
        case 1: skill = g_botDescriptions[g_addedBots[i]].skill[1]; break;
        case 3: ConsoleVariableSetFloatByName("bot_damage_factor", 1.5f); // fall through
        case 2: skill = g_botDescriptions[g_addedBots[i]].skill[2]; break;
        }
        if (g_newServerTeamMode && ((int*)g_uiArray1029a360.data)[i])
            sprintf(command, "bot %s s=%s t=%i\n", g_botDescriptions[g_addedBots[i]].script,
                    skill, ((int*)g_uiArray1029a360.data)[i]);
        else
            sprintf(command, "bot %s s=%s\n", g_botDescriptions[g_addedBots[i]].script, skill);
        g_commandBuffer.CommandBufferAppendText(command);
    }
}

void ClearNewServerBotListCallback() {
    g_botList->Clear();
    g_addedBotCount = 0;
    ClearArray(g_uiArray1029a360);
    ClearArray(g_uiArray1029a350);
    switch (g_pNewServerModeSelector->selected) {
    case 0:
    case 1:
        g_newServerTeamMode = 0;
        ParseMapEntitiesForServerWindow(1);
        g_LabelNewServerCount->Hide();
        g_captureLimit->Hide();
        g_pNewServerPointsLabel->Hide();
        g_pNewServerPointsEdit->Hide();
        break;
    case 2:
    case 3:
        g_newServerTeamMode = 1;
        ParseMapEntitiesForServerWindow(1);
        g_LabelNewServerCount->Hide();
        g_captureLimit->Hide();
        g_pNewServerPointsLabel->Hide();
        g_pNewServerPointsEdit->Hide();
        break;
    case 4:
    case 5:
        g_newServerTeamMode = 1;
        ParseMapEntitiesForServerWindow(2);
        g_LabelNewServerCount->Show();
        g_captureLimit->Show();
        g_pNewServerPointsLabel->Hide();
        g_pNewServerPointsEdit->Hide();
        break;
    case 6:
    case 7:
        g_newServerTeamMode = 1;
        ParseMapEntitiesForServerWindow(3);
        g_LabelNewServerCount->Hide();
        g_captureLimit->Hide();
        g_pNewServerPointsLabel->Show();
        g_pNewServerPointsEdit->Show();
        break;
    case 8:
    case 9:
        g_newServerTeamMode = 1;
        ParseMapEntitiesForServerWindow(4);
        g_LabelNewServerCount->Hide();
        g_captureLimit->Hide();
        g_pNewServerPointsLabel->Show();
        g_pNewServerPointsEdit->Show();
        break;
    }
}

void ToggleNewServerCheckboxCallback() {
    if (g_ChkNewServerWriteDemo->checked)
        g_serverDemoName->Show();
    else
        g_serverDemoName->Hide();
}

void UIBuildNewServerWindow() {
    g_pNewServerWindow = UIBuildWindowFromConfig("NSWnd");
    g_pNewServerWindow->AddChild(UIBuildLabelFromConfig("NSTL"));
    g_timeLimit = UIBuildFramedTextEditFromConfig("NSTE");
    g_timeLimit->SetText(ConsoleVariableGetStringByName("timelimit"));
    g_pNewServerWindow->AddChild(g_timeLimit);
    g_pNewServerWindow->AddChild(UIBuildLabelFromConfig("NSFL"));
    g_fragLimit = UIBuildFramedTextEditFromConfig("NSFE");
    if ((int)ConsoleVariableGetNumericValueByName("fraglimit"))
        g_fragLimit->SetText(ConsoleVariableGetStringByName("fraglimit"));
    else
        g_fragLimit->SetText("20");
    g_pNewServerWindow->AddChild(g_fragLimit);
    g_LabelNewServerCount = UIBuildLabelFromConfig("NSCL");
    g_pNewServerWindow->AddChild(g_LabelNewServerCount);
    g_captureLimit = UIBuildFramedTextEditFromConfig("NSCE");
    if ((int)ConsoleVariableGetNumericValueByName("Capturelimit"))
        g_captureLimit->SetText(ConsoleVariableGetStringByName("Capturelimit"));
    else
        g_captureLimit->SetText("5");
    g_pNewServerWindow->AddChild(g_captureLimit);
    g_pNewServerPointsLabel = UIBuildLabelFromConfig("NSPL");
    g_pNewServerWindow->AddChild(g_pNewServerPointsLabel);
    g_pNewServerPointsEdit = UIBuildFramedTextEditFromConfig("NSPE");
    if ((int)ConsoleVariableGetNumericValueByName("pointsofvictory"))
        g_pNewServerPointsEdit->SetText(ConsoleVariableGetStringByName("pointsofvictory"));
    else
        g_pNewServerPointsEdit->SetText("100");
    g_pNewServerWindow->AddChild(g_pNewServerPointsEdit);
    g_pNewServerPointsLabel->Hide();
    g_pNewServerPointsEdit->Hide();
    g_LabelNewServerCount->Hide();
    g_captureLimit->Hide();
    char players[256];
    sprintf(players, "%i", g_nServer_max_clients);
    g_pNewServerWindow->AddChild(UIBuildLabelFromConfig("NSML"));
    g_maxPlayers = UIBuildFramedTextEditFromConfig("NSME");
    g_maxPlayers->SetText(players);
    g_pNewServerWindow->AddChild(g_maxPlayers);
    g_pNewServerWindow->AddChild(UIBuildLabelFromConfig("NSHL"));
    g_hostname = UIBuildFramedTextEditFromConfig("NSHE");
    g_hostname->SetText(ConsoleVariableGetStringByName("hostname"));
    g_pNewServerWindow->AddChild(g_hostname);
    g_ChkNewServerNsps = BuildUIEditOrLabelControlFromConfig("NSPS");
    g_pNewServerWindow->AddChild(g_ChkNewServerNsps);
    SetChecked(g_ChkNewServerNsps, ConsoleVariableGetNumericValueByName("net_publishmystatus") != 0);
    g_ChkNewServerWriteDemo = BuildUIEditOrLabelControlFromConfig("NSWriteDemoCB");
    g_ChkNewServerWriteDemo->onChange = ToggleNewServerCheckboxCallback;
    g_pNewServerWindow->AddChild(g_ChkNewServerWriteDemo);
    g_serverDemoName = UIBuildFramedTextEditFromConfig("NSDemoFileEdit");
    g_pNewServerWindow->AddChild(g_serverDemoName);
    g_serverDemoName->Hide();
    g_BtnNewServerStartMap = BuildUIMessageReceiverFromConfig("NSSM");
    g_BtnNewServerStartMap->onClick = StartNewServerFromDialogCallback;
    g_pNewServerWindow->AddChild(g_BtnNewServerStartMap);
    g_pNewServerWindow->AddChild(UIBuildLabelFromConfig("NSBN1L"));
    g_pNewServerWindow->AddChild(UIBuildLabelFromConfig("NSBSL"));
    g_BtnNewServerAddMap = BuildUIMessageReceiverFromConfig("NSAM");
    g_BtnNewServerAddMap->onClick = OpenAddBotDialogCallback;
    g_pNewServerWindow->AddChild(g_BtnNewServerAddMap);
    g_botList = UIBuildMultiColumnListFromConfig("NSBLB");
    g_botList->AddColumns(0, 110);
    g_pNewServerWindow->AddChild(g_botList);
    g_mapList = UIBuildTextListFromConfig("NSMapsLB");
    g_pNewServerWindow->AddChild(g_mapList);
    g_mapList->onPress = UIUpdateServerMapPreview;
    g_pNewServerWindow->AddChild(UIBuildLabelFromConfig("NSMnL"));
    g_pNewServerWindow->AddChild(UIBuildLabelFromConfig("MSListMap"));
    g_pNewServerWindow->AddChild(UIBuildLabelFromConfig("MSGType"));
    g_pNewServerModeSelector = UIBuildChoiceControlFromConfig("MSGTRB");
    g_pNewServerModeSelector->Append(LocalizedLabel(NameHandle("DA", 0)));
    g_pNewServerModeSelector->Append(LocalizedLabel(NameHandle("DT", 0)));
    g_pNewServerModeSelector->Append(LocalizedLabel(NameHandle("TDA", 0)));
    g_pNewServerModeSelector->Append(LocalizedLabel(NameHandle("TDT", 0)));
    g_pNewServerModeSelector->Append(LocalizedLabel(NameHandle("CTFA", 0)));
    g_pNewServerModeSelector->Append(LocalizedLabel(NameHandle("CTFT", 0)));
    if (g_pConfigIni->GetInteger("Registry", "Code", 0)) {
        g_pNewServerModeSelector->Append(LocalizedLabel(NameHandle("ASSA", 0)));
        g_pNewServerModeSelector->Append(LocalizedLabel(NameHandle("ASST", 0)));
        g_pNewServerModeSelector->Append(LocalizedLabel(NameHandle("DOMA", 0)));
        g_pNewServerModeSelector->Append(LocalizedLabel(NameHandle("DOMT", 0)));
    }
    g_pNewServerModeSelector->onChange = ClearNewServerBotListCallback;
    g_pNewServerWindow->AddChild(g_pNewServerModeSelector);
    g_ImgNewServerMap = BuildUIImageControlFromConfig("NSPicM");
    g_pNewServerWindow->AddChild(g_ImgNewServerMap);
    g_pNewServerWindow->AddChild(new UIActionButton(Width(g_pNewServerWindow) - g_quitInset,
        Height(g_pNewServerWindow) - 51, g_quitWidth, 21, LocalizedLabel(NameHandle("Quit", 0)), 3));
    ParseMapEntitiesForServerWindow(1);
}

void OpenNewServerWindowCallback() {
    UIClearServerListAndUpdatePreview();
    Menu().AddWindow(g_pNewServerWindow, false);
}

void OpenServerHostWindowCallback() {
    Menu().SetModal(g_WinServerHost, false);
}

void UIBuildServerHostWindow() {
    g_WinServerHost = UIBuildWindowFromConfig("SHWnd");
    g_WinServerHost->AddChild(UIBuildLabelFromConfig("SHHL"));
    g_hostName = UIBuildFramedTextEditFromConfig("SHHE");
    g_WinServerHost->AddChild(g_hostName);
    g_WinServerHost->AddChild(UIBuildLabelFromConfig("SHPL"));
    g_hostPort = UIBuildFramedTextEditFromConfig("SHPE");
    g_WinServerHost->AddChild(g_hostPort);
    g_BtnServerHostStartMap = BuildUIMessageReceiverFromConfig("SHSM");
    g_WinServerHost->AddChild(g_BtnServerHostStartMap);
    g_BtnServerHostStartMap->onClick = ApplyServerHostNameCallback;
    g_WinServerHost->AddChild(new UIActionButton(Width(g_WinServerHost) - g_quitInset,
        Height(g_WinServerHost) - 51, g_quitWidth, 21, LocalizedLabel(NameHandle("Quit", 0)), 3));
}

void RefreshLocalServerBrowserDetailsCallback() {
    if (g_localList->rows.count) {
        UIImageDescriptor image;
        image.x = 0;
        image.width = image.height = 90;
        image.y = 0;
        image.SetColor(1);
        strcpy(image.name, NET_STATE.hosts[g_localList->selected].map);
        if (ResolveUIServerMapPreviewResource(&image) & 0x10000)
            strcpy(image.name, "NoMap");
        switch (NET_STATE.hosts[Selected(g_localList)].gameType) {
        case 0:
            if (NET_STATE.hosts[g_localList->selected].tactical == 0)
                g_LabelMpBrowserStatus->SetText(g_localizer.Label(NameHandle("UNA", 0).index));
            else
                g_LabelMpBrowserStatus->SetText(g_localizer.Label(NameHandle("UNT", 0).index));
            break;
        case 1:
            if (NET_STATE.hosts[g_localList->selected].tactical == 0)
                g_LabelMpBrowserStatus->SetText(g_localizer.Label(NameHandle("SA", 0).index));
            else
                g_LabelMpBrowserStatus->SetText(g_localizer.Label(NameHandle("ST", 0).index));
            break;
        case 2:
            if (NET_STATE.hosts[g_localList->selected].tactical == 0)
                g_LabelMpBrowserStatus->SetText(g_localizer.Label(NameHandle("DA", 0).index));
            else
                g_LabelMpBrowserStatus->SetText(g_localizer.Label(NameHandle("DT", 0).index));
            break;
        case 4:
            if (NET_STATE.hosts[g_localList->selected].tactical == 0)
                g_LabelMpBrowserStatus->SetText(g_localizer.Label(NameHandle("TDA", 0).index));
            else
                g_LabelMpBrowserStatus->SetText(g_localizer.Label(NameHandle("TDT", 0).index));
            break;
        case 3:
            if (NET_STATE.hosts[g_localList->selected].tactical == 0)
                g_LabelMpBrowserStatus->SetText(g_localizer.Label(NameHandle("CTFA", 0).index));
            else
                g_LabelMpBrowserStatus->SetText(LocalizedLabel(NameHandle("CTFT", 0)));
            break;
        case 5:
            if (NET_STATE.hosts[g_localList->selected].tactical == 0)
                g_LabelMpBrowserStatus->SetText(LocalizedLabel(NameHandle("DOMA", 0)));
            else
                g_LabelMpBrowserStatus->SetText(LocalizedLabel(NameHandle("DOMT", 0)));
            break;
        case 6:
            if (NET_STATE.hosts[g_localList->selected].tactical == 0)
                g_LabelMpBrowserStatus->SetText(LocalizedLabel(NameHandle("ASSA", 0)));
            else
                g_LabelMpBrowserStatus->SetText(LocalizedLabel(NameHandle("ASST", 0)));
            break;
        }
        g_ImgMpJoinMap->SetImage(&image);
        g_BtnMpJoinSecondary->Show();
    }
}

void SelectTeamTwoCommandCallback() {
    g_commandBuffer.CommandBufferAppendText("color 2");
    g_eKey_dest = 0;
}

void SelectTeamOneCommandCallback() {
    g_commandBuffer.CommandBufferAppendText("color 1");
    g_eKey_dest = 0;
}

void UIServerBrowserUpdateMasterRows() {
    unsigned lo, hi;
    SHINE_READ_COUNTER(lo, hi)
    if (SHINE_COUNTER_SECONDS(lo, hi) - g_lastMasterUpdate > 1 && g_browserTab == 2) {
        char players[256], ping[256];
        for (int i = g_masterRows; i < NET_STATE.masterListCount; ++i) {
            if (NET_STATE.masterListEntries[i].maxPlayers) {
                sprintf(players, "%2u/%2u", NET_STATE.masterListEntries[i].players, NET_STATE.masterListEntries[i].maxPlayers);
                sprintf(ping, "%2u", NET_STATE.masterListEntries[i].ping);
                g_masterList->Append(NET_STATE.masterListEntries[i].host, NET_STATE.masterListEntries[i].map, players, ping, 0);
            }
        }
        unsigned lo2, hi2;
        SHINE_READ_COUNTER(lo2, hi2)
        g_lastMasterUpdate = (float)SHINE_COUNTER_SECONDS(lo2, hi2);
        g_masterRows = NET_STATE.masterListCount;
        for (i = 0; i < g_masterRows; ++i) {
            sprintf(ping, "%2u", NET_STATE.masterListEntries[i].ping);
            g_masterList->SetCell(i, 3, ping);
        }
    }
}

void UIServerBrowserStartMasterRefresh() {
    NET_STATE.NetworkBeginMasterListQuery();
    unsigned lo, hi;
    SHINE_READ_COUNTER(lo, hi)
    g_lastMasterUpdate = (float)SHINE_COUNTER_SECONDS(lo, hi);
    g_masterRows = 0;
    g_masterList->Clear();
}

void UIServerBrowserSelectLocalTab() {
    g_browserTab = 1;
    g_localList->Show();
    g_masterList->Hide();
    g_LabelMpGameserverStatus->SetText(LocalizedLabel(NameHandle("LS", 0)));
    UIServerBrowserRefreshLocalList();
    g_BtnMpJoinSecondary->Hide();
    g_BtnMpJoinPrimary->Hide();
}

void UIServerBrowserSelectMasterTab() {
    g_browserTab = 2;
    g_localList->Hide();
    g_masterList->Show();
    g_LabelMpGameserverStatus->SetText(LocalizedLabel(NameHandle("IS", 0)));
    g_ImgMpJoinMap->Show();
    UIImageDescriptor image;
    image.width = image.height = 0;
    image.x = 0;
    image.y = 0;
    image.SetColor(1);
    strcpy(image.name, "NoMap");
    g_ImgMpJoinMap->SetImage(&image);
    g_LabelMpBrowserStatus->SetText(g_szEmptyString);
    g_masterList->Clear();
    g_BtnMpJoinSecondary->Hide();
    g_BtnMpJoinPrimary->Hide();
    UIServerBrowserStartMasterRefresh();
}

void RefreshMasterServerBrowserDetailsCallback() {
    if (g_masterList->rows.count) {
        UIImageDescriptor image;
        image.x = 0;
        image.width = image.height = 90;
        image.y = 0;
        image.SetColor(1);
        strcpy(image.name, NET_STATE.masterListEntries[g_masterList->selected].map);
        if (ResolveUIServerMapPreviewResource(&image) & 0x10000)
            strcpy(image.name, "NoMap");
        switch (NET_STATE.masterListEntries[Selected(g_masterList)].gameType) {
        case 0:
            if (NET_STATE.masterListEntries[g_masterList->selected].tactical == 0)
                g_LabelMpBrowserStatus->SetText(g_localizer.Label(NameHandle("UNA", 0).index));
            else
                g_LabelMpBrowserStatus->SetText(g_localizer.Label(NameHandle("UNT", 0).index));
            break;
        case 1:
            if (NET_STATE.masterListEntries[g_masterList->selected].tactical == 0)
                g_LabelMpBrowserStatus->SetText(g_localizer.Label(NameHandle("SA", 0).index));
            else
                g_LabelMpBrowserStatus->SetText(g_localizer.Label(NameHandle("ST", 0).index));
            break;
        case 2:
            if (NET_STATE.masterListEntries[g_masterList->selected].tactical == 0)
                g_LabelMpBrowserStatus->SetText(g_localizer.Label(NameHandle("DA", 0).index));
            else
                g_LabelMpBrowserStatus->SetText(g_localizer.Label(NameHandle("DT", 0).index));
            break;
        case 4:
            if (NET_STATE.masterListEntries[g_masterList->selected].tactical == 0)
                g_LabelMpBrowserStatus->SetText(g_localizer.Label(NameHandle("TDA", 0).index));
            else
                g_LabelMpBrowserStatus->SetText(g_localizer.Label(NameHandle("TDT", 0).index));
            break;
        case 3:
            if (NET_STATE.masterListEntries[g_masterList->selected].tactical == 0)
                g_LabelMpBrowserStatus->SetText(g_localizer.Label(NameHandle("CTFA", 0).index));
            else
                g_LabelMpBrowserStatus->SetText(LocalizedLabel(NameHandle("CTFT", 0)));
            break;
        case 5:
            if (NET_STATE.masterListEntries[g_masterList->selected].tactical == 5)
                g_LabelMpBrowserStatus->SetText(LocalizedLabel(NameHandle("DOMA", 0)));
            else
                g_LabelMpBrowserStatus->SetText(LocalizedLabel(NameHandle("DOMT", 0)));
            break;
        case 6:
            if (NET_STATE.masterListEntries[g_masterList->selected].tactical == 6)
                g_LabelMpBrowserStatus->SetText(LocalizedLabel(NameHandle("ASSA", 0)));
            else
                g_LabelMpBrowserStatus->SetText(LocalizedLabel(NameHandle("ASST", 0)));
            break;
        }
        g_ImgMpJoinMap->SetImage(&image);
        g_BtnMpJoinPrimary->Show();
    }
}

void UIServerBrowserConnectMasterEntry(int i) {
    if (NET_STATE.masterListCount > i) {
        char command[128], quote[2];
        quote[0] = '"';
        quote[1] = 0;
        if (System()->mouse->GetStatus() == 3) {
            g_commandBuffer.CommandBufferAppendText("v_drawgun 0\n");
            g_commandBuffer.CommandBufferAppendText("cl_CrosshaireType 0\n");
            g_commandBuffer.CommandBufferAppendText("cl_Identitytarget 0\n");
        }
        if (g_ChkMpWriteDemo->checked)
            sprintf(command, "recordclient %s %s%s%s\n", GetEditText(g_clientDemoName), quote,
                    g_lanDrivers[0]->FormatAddress(&NET_STATE.masterListEntries[i].address), quote);
        else
            sprintf(command, "connect %s%s%s\n", quote,
                    g_lanDrivers[0]->FormatAddress(&NET_STATE.masterListEntries[i].address), quote);
        g_commandBuffer.CommandBufferAppendText(command);
        g_pUiWinControls->SetPosition(Width(g_uiDesktop) / 2 - Width(g_pUiWinControls) / 2,
                                      Height(g_uiDesktop) / 2 - Height(g_pUiWinControls) / 2);
        Menu().SetModal(g_pUiWinControls, false);
    }
}

void ConnectSelectedMasterServerCallback() {
    UIServerBrowserConnectMasterEntry(g_masterList->selected);
}

void RefreshActiveServerBrowserListCallback() {
    if (g_browserTab == 2)
        UIServerBrowserStartMasterRefresh();
    else
        UIServerBrowserRefreshLocalList();
}

void StopMasterDataCommandCallback() {
    g_commandBuffer.CommandBufferAppendText("stopmasterdata\n");
}

void ToggleServerBrowserCheckboxCallback() {
    if (g_ChkMpWriteDemo->checked)
        g_clientDemoName->Show();
    else
        g_clientDemoName->Hide();
}

void UIRefreshDemoFileList() {
    char path[128], row[128];
    DemoFindData file;
    g_demoList->Clear();
    g_pRealShineApp->BuildPath(g_demoPattern, g_demoDirectory, path);
    PathCopyWithBackslashes(path, path);
    int handle = _findfirst(path, &file);
    if (handle == -1) {
        g_demoPlay->Hide();
        g_demoDelete->Hide();
        return;
    }
    int index = 0;
    do {
        if (!(file.attributes & 16) && file.name[0] != '.') {
            PathCopyWithoutExtensionUnbounded(file.name, path);
            sprintf(row, "\\c0/0/0|%s \\t200\\c0/0/7|%iK", path, file.size >> 10);
            g_demoList->Append(row);
            AppendEntry(g_uiArray1029cd58, (char*)AllocateAviObject(strlen(file.name) + 1));
            strcpy(DemoAt(index++), file.name);
        }
    } while (_findnext(handle, &file) != -1);
    if (g_demoList->lines.count > 0) {
        g_demoPlay->Show();
        g_demoDelete->Show();
    } else {
        g_demoPlay->Hide();
        g_demoDelete->Hide();
    }
}

void OpenDemoBrowserWindowCallback() {
    UIRefreshDemoFileList();
    Menu().AddWindow(g_WinDemo, false);
}

void UIOnDemoPlayClicked() {
    char command[128];
    if (g_demoList->lines.count > 0) {
        if (g_timedemo->checked)
            sprintf(command, "timedemo %s\n", ((char**)g_uiArray1029cd58.data)[g_demoList->selected]);
        else
            sprintf(command, "play %s\n", ((char**)g_uiArray1029cd58.data)[g_demoList->selected]);
        g_commandBuffer.CommandBufferAppendText(command);
    }
}

void UIOnDemoDeleteClicked() {
    char path[128];
    sprintf(path, "%s/%s", g_demoDirectory, ((char**)g_uiArray1029cd58.data)[g_demoList->selected]);
    DeleteFileA(path);
    UIRefreshDemoFileList();
}

void UIBuildDemoWindow() {
    g_WinDemo = UIBuildWindowFromConfig("DMWnd");
    g_WinDemo->AddChild(UIBuildLabelFromConfig("DMDLab"));
    g_demoList = UIBuildTextListFromConfig("DMDL");
    g_WinDemo->AddChild(g_demoList);
    g_demoPlay = BuildUIMessageReceiverFromConfig("DMPD");
    g_demoPlay->onClick = UIOnDemoPlayClicked;
    g_WinDemo->AddChild(g_demoPlay);
    g_demoDelete = BuildUIMessageReceiverFromConfig("DMRD");
    g_demoDelete->onClick = UIOnDemoDeleteClicked;
    g_WinDemo->AddChild(g_demoDelete);
    g_timedemo = BuildUIEditOrLabelControlFromConfig("DMTD");
    g_WinDemo->AddChild(g_timedemo);
    g_WinDemo->AddChild(new UIActionButton(Width(g_WinDemo) - g_quitInset,
        Height(g_WinDemo) - 51, g_quitWidth, 21, LocalizedLabel(NameHandle("Quit", 0)), 3));
}

void PlayIntroCommandCallback() {
    g_commandBuffer.CommandExecuteText("playintro", 1);
}

void UIBuildMultiplayerBrowserWindow() {
    g_pMultiplayerBrowserWindow = UIBuildWindowFromConfig("MGWnd");
    g_pMultiplayerBrowserWindow->onClose = StopMasterDataCommandCallback;
    g_pMultiplayerBrowserWindow->AddChild(UIBuildLabelFromConfig("MGMPL"));
    g_pMultiplayerBrowserWindow->AddChild(UIBuildLabelFromConfig("MGLPL"));
    g_pMultiplayerBrowserWindow->AddChild(UIBuildLabelFromConfig("MGH"));
    g_pMultiplayerBrowserWindow->AddChild(UIBuildLabelFromConfig("MGP"));
    g_pMultiplayerBrowserWindow->AddChild(UIBuildLabelFromConfig("MGM"));
    g_pMultiplayerBrowserWindow->AddChild(UIBuildLabelFromConfig("MGPing"));
    g_LabelMpGameserverStatus = UIBuildLabelFromConfig("MGGS");
    g_LabelMpGameserverStatus->font = 1;
    g_pMultiplayerBrowserWindow->AddChild(g_LabelMpGameserverStatus);
    g_ImgMpJoinMap = BuildUIImageControlFromConfig("MGJM");
    g_pMultiplayerBrowserWindow->AddChild(g_ImgMpJoinMap);
    g_localList = UIBuildMultiColumnListFromConfig("MGHL");
    g_localList->onPress = RefreshLocalServerBrowserDetailsCallback;
    g_localList->AddColumns(0, 180, 260, 330, 400, -1);
    g_pMultiplayerBrowserWindow->AddChild(g_localList);
    g_masterList = UIBuildMultiColumnListFromConfig("MGIHL");
    g_masterList->onPress = RefreshMasterServerBrowserDetailsCallback;
    g_masterList->AddColumns(0, 180, 260, 330, 400, -1);
    g_masterList->onDraw = UIServerBrowserUpdateMasterRows;
    g_pMultiplayerBrowserWindow->AddChild(g_masterList);
    g_BtnMpLanGames = BuildUIMessageReceiverFromConfig("MGLG");
    g_BtnMpLanGames->onPress = UIServerBrowserSelectLocalTab;
    g_pMultiplayerBrowserWindow->AddChild(g_BtnMpLanGames);
    g_BtnMpInternetGames = BuildUIMessageReceiverFromConfig("MGIG");
    g_BtnMpInternetGames->onPress = UIServerBrowserSelectMasterTab;
    g_pMultiplayerBrowserWindow->AddChild(g_BtnMpInternetGames);
    g_BtnMpRefresh = BuildUIMessageReceiverFromConfig("MGRB");
    g_pMultiplayerBrowserWindow->AddChild(g_BtnMpRefresh);
    g_BtnMpRefresh->onClick = RefreshActiveServerBrowserListCallback;
    g_BtnMpServerHost = BuildUIMessageReceiverFromConfig("MGSB");
    g_pMultiplayerBrowserWindow->AddChild(g_BtnMpServerHost);
    g_BtnMpServerHost->onClick = OpenServerHostWindowCallback;
    g_BtnMpNewServer = BuildUIMessageReceiverFromConfig("MGNB");
    g_pMultiplayerBrowserWindow->AddChild(g_BtnMpNewServer);
    g_BtnMpNewServer->onClick = OpenNewServerWindowCallback;
    g_LabelMpBrowserStatus = UIBuildLabelFromConfig("MGJGT");
    g_pMultiplayerBrowserWindow->AddChild(g_LabelMpBrowserStatus);
    g_pMultiplayerBrowserWindow->AddChild(new UIActionButton(Width(g_pMultiplayerBrowserWindow) - g_quitInset,
        Height(g_pMultiplayerBrowserWindow) - 51, g_quitWidth, 21, LocalizedLabel(NameHandle("Quit", 0)), 3));
    g_ChkMpWriteDemo = BuildUIEditOrLabelControlFromConfig("MGWriteDemoCB");
    g_ChkMpWriteDemo->onChange = ToggleServerBrowserCheckboxCallback;
    g_pMultiplayerBrowserWindow->AddChild(g_ChkMpWriteDemo);
    g_clientDemoName = UIBuildFramedTextEditFromConfig("MGDemoFileEdit");
    g_pMultiplayerBrowserWindow->AddChild(g_clientDemoName);
    g_clientDemoName->Hide();
    g_BtnMpJoinSecondary = BuildUIMessageReceiverFromConfig("MGJB");
    g_BtnMpJoinSecondary->onClick = ConnectSelectedLocalServerCallback;
    g_pMultiplayerBrowserWindow->AddChild(g_BtnMpJoinSecondary);
    g_BtnMpJoinPrimary = BuildUIMessageReceiverFromConfig("MGJB");
    g_BtnMpJoinPrimary->onClick = ConnectSelectedMasterServerCallback;
    g_pMultiplayerBrowserWindow->AddChild(g_BtnMpJoinPrimary);
}

void AddConfiguredBotCallback() {
    char command[100];
    // The four difficulty choices share three skill scripts.
    char* skill;
    ConsoleVariableSetFloatByName("bot_damage_factor", 1);
    switch (g_botDifficulty) {
    case 0: skill = g_botDescriptions[g_ListAddBotNames->selected].skill[0]; break;
    case 1: skill = g_botDescriptions[g_ListAddBotNames->selected].skill[1]; break;
    case 3: ConsoleVariableSetFloatByName("bot_damage_factor", 1.5f); // fall through
    case 2: skill = g_botDescriptions[g_ListAddBotNames->selected].skill[2]; break;
    }
    if (g_hudGameType != 3 && g_hudGameType != 4 && g_hudGameType != 6 && g_hudGameType != 5)
        sprintf(command, "bot %s s=%s\n", g_botDescriptions[g_ListAddBotNames->selected].script, skill);
    else
        sprintf(command, "bot %s s=%s t=%i\n", g_botDescriptions[g_ListAddBotNames->selected].script, skill, g_botRed + 1);
    g_commandBuffer.CommandBufferAppendText(command);
}

void AddRandomBotFromInGameMenuCallback() {
    g_BtnAddBotAdd->onClick = AddConfiguredBotCallback;
    g_botRed = 0;
    UIImageDescriptor image;
    image.x = 0;
    image.y = 0;
    image.width = 128;
    image.height = 128;
    strcpy(image.name, g_botDescriptions[0].portrait);
    g_ImgAddBotPortrait->SetImage(&image);
    g_LabelAddBotDesc->SetText(g_botDescriptions[0].description);
    if (g_hudGameType >= 3 && g_hudGameType <= 6) {
        g_LabelAddBotTitle->Show();
        g_ImgAddBotTcp->Show();
        g_WinAddBot->SetSize(440, 250);
        ToggleAddBotTeamColorIndicator();
    } else {
        g_LabelAddBotTitle->Hide();
        g_ImgAddBotTcp->Hide();
        g_WinAddBot->SetSize(320, 250);
    }
    g_BtnAddBotAdd->SetPosition(Width(g_WinAddBot) - 141, Height(g_WinAddBot) - 51);
    g_cancelBot->SetPosition(Width(g_WinAddBot) - 71, Height(g_WinAddBot) - 51);
    Menu().SetModal(g_WinAddBot, false);
}

void RemoveBotCommandCallback() {
    g_commandBuffer.CommandBufferAppendText("removebot\n");
}

void UIBuildInGameMenuWindow() {
    g_pUiWinInGameMenu = UIBuildWindowFromConfig("IGWnd");
    g_pUiWinInGameMenu->SetStyle(9);
    g_BtnInGameResume = BuildUIMessageReceiverFromConfig("IGRB");
    g_pUiWinInGameMenu->AddChild(g_BtnInGameResume);
    g_BtnInGameResume->onClick = ResumeGameFromInGameMenuCallback;
    g_BtnInGameLoad = BuildUIMessageReceiverFromConfig("IGRL");
    g_pUiWinInGameMenu->AddChild(g_BtnInGameLoad);
    g_BtnInGameLoad->onClick = DisconnectFromInGameMenuCallback;
    g_pUiBtnInGameIgrab = BuildUIMessageReceiverFromConfig("IGRAB");
    g_pUiWinInGameMenu->AddChild((UIChild*)g_pUiBtnInGameIgrab);
    ((UIFramedButton*)g_pUiBtnInGameIgrab)->onClick = AddRandomBotFromInGameMenuCallback;
    g_pUiBtnInGameIgrdb = BuildUIMessageReceiverFromConfig("IGRDB");
    g_pUiWinInGameMenu->AddChild((UIChild*)g_pUiBtnInGameIgrdb);
    ((UIFramedButton*)g_pUiBtnInGameIgrdb)->onClick = RemoveBotCommandCallback;
    g_pUiBtnInGameQuit = BuildUIMessageReceiverFromConfig("IGRQ");
    g_pUiWinInGameMenu->AddChild((UIChild*)g_pUiBtnInGameQuit);
    ((UIFramedButton*)g_pUiBtnInGameQuit)->onClick = UIShowQuitConfirmation;
    g_BtnInGameIgrc = BuildUIMessageReceiverFromConfig("IGRC");
    g_pUiWinInGameMenu->AddChild(g_BtnInGameIgrc);
    g_BtnInGameIgrc->onClick = OpenSettingsMenuWindowCallback;
    g_pUiBtnInGameIgjr = BuildUIMessageReceiverFromConfig("IGJR");
    g_pUiWinInGameMenu->AddChild((UIChild*)g_pUiBtnInGameIgjr);
    ((UIFramedButton*)g_pUiBtnInGameIgjr)->onClick = SelectTeamTwoCommandCallback;
    g_pUiBtnInGameIgjb = BuildUIMessageReceiverFromConfig("IGJB");
    g_pUiWinInGameMenu->AddChild((UIChild*)g_pUiBtnInGameIgjb);
    ((UIFramedButton*)g_pUiBtnInGameIgjb)->onClick = SelectTeamOneCommandCallback;
}

void VideoSettingsApplySelectedResolutionPreset() {
    int index = g_ListVideoResolutions->selected;
    if (index > 5) {
        ConsoleVariableSetFloatByName("vid_colordepth", 32);
        index -= 6;
    } else {
        ConsoleVariableSetFloatByName("vid_colordepth", 16);
    }
    switch (index) {
    case 0:
        ConsoleVariableSetFloatByName("vid_width", 640);
        ConsoleVariableSetFloatByName("vid_height", 480);
        break;
    case 1:
        ConsoleVariableSetFloatByName("vid_width", 800);
        ConsoleVariableSetFloatByName("vid_height", 600);
        break;
    case 2:
        ConsoleVariableSetFloatByName("vid_width", 1024);
        ConsoleVariableSetFloatByName("vid_height", 768);
        break;
    case 3:
        ConsoleVariableSetFloatByName("vid_width", 1152);
        ConsoleVariableSetFloatByName("vid_height", 864);
        break;
    case 4:
        ConsoleVariableSetFloatByName("vid_width", 1280);
        ConsoleVariableSetFloatByName("vid_height", 1024);
        break;
    case 5:
        ConsoleVariableSetFloatByName("vid_width", 1600);
        ConsoleVariableSetFloatByName("vid_height", 1200);
        break;
    default:
        ConsoleVariableSetFloatByName("vid_width", 640);
        ConsoleVariableSetFloatByName("vid_height", 480);
        break;
    }
}

void VideoSettingsRestoreSavedVariables() {
    if (!g_currentRenderer.type)
        ConsoleVariableSetStringByName("gl_useextensions", g_savedDriverOption);
    else
        ConsoleVariableSetStringByName("d3d_deviceiid", g_savedDriverOption);
    ConsoleVariableSetFloatByName("vid_fullscreen", (float)g_savedFullscreen);
    ConsoleVariableSetFloatByName("vid_colordepth", (float)g_savedDepth);
    ConsoleVariableSetFloatByName("vid_zdepth", (float)g_savedZDepth);
    ConsoleVariableSetFloatByName("vid_width", (float)g_savedWidth);
    ConsoleVariableSetFloatByName("vid_height", (float)g_savedHeight);
}

void VideoSettingsSaveRendererConfig() {
    ConfigWriteConsoleVariableString("Render", "r_SkyFlat", "SkyFlat");
    ConfigWriteConsoleVariableString("Render", "r_SkyQuality", "SkyQuality");
    ConfigWriteConsoleVariableString("Render", "r_SunFlares", "SunFlares");
    ConfigWriteConsoleVariableString("Render", "r_Coronas", "Coronas");
    ConfigWriteConsoleVariableString("Render", "r_UseMultitexture", "UseMultitexture");
    ConfigWriteConsoleVariableString("Render", "r_UseBumpmap", "UseBumpmap");
    ConfigWriteConsoleVariableString("Render", "r_NoPortals", "NoPortals");
    ConfigWriteConsoleVariableString("Render", "r_PortalsRecursive", "PortalsRecursive");
    ConfigWriteConsoleVariableString("Render", "r_NoFog", "NoFog");
    ConfigWriteConsoleVariableString("Render", "r_FogNoTess", "FogNoTess");
    ConfigWriteConsoleVariableString("Render", "r_Shadows", "Shadows");
    ConfigWriteConsoleVariableString("Render", "r_DetailTextures", "DetailTextures");
    ConfigWriteConsoleVariableString("Render", "r_DynamicLights", "DynamicLights");
    ConfigWriteConsoleVariableString("Render", "r_nolightcalc", "nolightcalc");
    ConfigWriteConsoleVariableString("Render", "r_nolightstyles", "nolightstyles");
    ConfigWriteConsoleVariableString("Render", "r_curves", "curves");
    ConfigWriteConsoleVariableString("Render", "r_texprocedures", "texprocedures");
    ConfigWriteConsoleVariableString("Render", "r_texresolution", "texresolution");
    ConfigWriteConsoleVariableString("Render", "r_TextureBits", "TextureBits");
    ConfigWriteConsoleVariableString("Render", "R_CurveSubdivisions", "CurveSubdivisions");
    ConfigWriteConsoleVariableString("Render", "R_CurveLodBias", "CurveLodBias");
    ConfigWriteConsoleVariableString("Render", "r_CompressTextures", "CompressTextures");
    ConfigWriteConsoleVariableString("Render", "r_SimpleMipmaps", "SimpleMipmaps");
    ConfigWriteConsoleVariableString("Render", "r_Texture_Filter_Anisotropic", "Texture_Filter_Anisotropic");
    ConfigWriteConsoleVariableString("Render", "r_NoParticles", "NoParticles");
    ConfigWriteConsoleVariableString("Render", "R_Trees", "Trees");
    ConfigWriteConsoleVariableString("Render", "r_HWLights", "HWLights");
    ConfigWriteConsoleVariableString("ClientGame", "cg_smoketrail", "smoketrail");
    if (!g_currentRenderer.type) {
        ConfigWriteConsoleVariableString("OpenGL", "gl_texturefilter", "texturefilter");
        ConfigWriteConsoleVariableString("OpenGL", "gl_useextensions", "useextensions");
        ConfigWriteConsoleVariableString("OpenGL", "gl_mipprocedures", "mipprocedures");
    } else {
        ConfigWriteConsoleVariableString("Direct3D", "d3d_usetrilinear", "usetrilinear");
        ConfigWriteConsoleVariableString("Direct3D", "d3d_mipprocedures", "mipprocedures");
        ConfigWriteConsoleVariableString("Direct3D", "d3d_usemipmapping", "usemipmapping");
    }
    g_pConfigIni->Save("Shine.ini");
}

void VideoSettingsSaveConfiguration() {
    ConfigWriteConsoleVariableString("Video", "vid_width", "width");
    ConfigWriteConsoleVariableString("Video", "vid_height", "height");
    ConfigWriteConsoleVariableString("Video", "vid_colordepth", "colordepth");
    ConfigWriteConsoleVariableString("Video", "vid_fullscreen", "fullscreen");
    g_pConfigIni->ClearEntry("Engine", "RenderDevice");
    g_pConfigIni->SetString("Engine", "RenderDevice", g_renderDriverName);
    g_pConfigIni->Save("Shine.ini");
}

void RefreshVideoModeChoicesCallback() {
    int device = g_deviceChoice->selected;
    if (device) {
        g_driverChoice->Detach();
        g_extensionsChoice->Detach();
        g_LabelVideoOglInfo->Hide();
        g_LabelVideoOglInfo1->Hide();
        g_driverEdit->Hide();
        g_pVideoSettingsWindow->AddChild(g_adapterChoice);
        g_LabelVideoDriver1->SetText(LocalizedLabel(NameHandle("D3DDev", 0)));
        g_LabelVideoDriver2->SetText(g_szEmptyString);
        if (!g_currentRenderer.type)
            SelectChoice(g_adapterChoice, 0);
    } else {
        VideoSettingsUpdateCustomOpenGlDriverControls();
        g_adapterChoice->Detach();
        g_pVideoSettingsWindow->AddChild(g_driverChoice);
        g_pVideoSettingsWindow->AddChild(g_extensionsChoice);
        g_LabelVideoDriver1->SetText(LocalizedLabel(NameHandle("OGLDev", 0)));
        g_LabelVideoDriver2->SetText(LocalizedLabel(NameHandle("UseExt", 0)));
        SelectChoice(g_extensionsChoice, !g_pConfigIni->GetInteger("OpenGL", "useextensions", 1));
    }
}

void VideoSettingsApplyGraphicsQualityPreset(int preset) {
    switch (preset) {
    case 2:
        ConsoleVariableSetFloatByName("R_NoPortals", 0);
        ConsoleVariableSetFloatByName("R_DetailTextures", 1);
        ConsoleVariableSetFloatByName("R_SkyFlat", 0);
        ConsoleVariableSetFloatByName("R_SkyQuality", 1);
        ConsoleVariableSetFloatByName("R_TexResolution", 1);
        ConsoleVariableSetFloatByName("R_NoFog", 0);
        ConsoleVariableSetFloatByName("R_TexProcedures", 1);
        ConsoleVariableSetFloatByName("R_NoLightStyles", 0);
        ConsoleVariableSetFloatByName("R_NoLightStylesFlare", 1);
        ConsoleVariableSetFloatByName("R_TexResolution", 1);
        ConsoleVariableSetFloatByName("R_CurveSubdivisions", 2);
        ConsoleVariableSetFloatByName("R_CurveLodBias", 200);
        ConsoleVariableSetFloatByName("R_NoLightCalc", 0);
        ConsoleVariableSetFloatByName("R_Coronas", 1);
        ConsoleVariableSetFloatByName("cg_smoketrail", 1);
        ConsoleVariableSetFloatByName("R_Curves", 1);
        ConsoleVariableSetFloatByName("R_NoLightCalc", 0);
        ConsoleVariableSetFloatByName("R_FogNoTess", 0);
        ConsoleVariableSetFloatByName("R_UseBumpMap", 1);
        ConsoleVariableSetFloatByName("R_SimpleMipMaps", 0);
        ConsoleVariableSetFloatByName("R_Texture_Filter_Anisotropic", 1);
        ConsoleVariableSetFloatByName("R_NoParticles", 0);
        ConsoleVariableSetFloatByName("R_Trees", 1);
        ConsoleVariableSetFloatByName("R_HWLIghts", 1);
        if (g_currentRenderer.type) {
            ConsoleVariableSetFloatByName("d3d_mipprocedures", 1);
            ConsoleVariableSetFloatByName("d3d_usetrilinear", 1);
            ConsoleVariableSetFloatByName("d3d_usemipmapping", 1);
        } else {
            ConsoleVariableSetStringByName("GL_texturefilter", "GL_LINEAR_MIPMAP_LINEAR");
            ConsoleVariableSetFloatByName("gl_mipprocedures", 1);
        }
        break;
    case 1:
        ConsoleVariableSetFloatByName("R_NoPortals", 1);
        ConsoleVariableSetFloatByName("R_DetailTextures", 1);
        ConsoleVariableSetFloatByName("R_SkyFlat", 0);
        ConsoleVariableSetFloatByName("R_SkyQuality", 0);
        ConsoleVariableSetFloatByName("R_TexResolution", 1);
        ConsoleVariableSetFloatByName("R_NoFog", 0);
        ConsoleVariableSetFloatByName("R_TexProcedures", 1);
        ConsoleVariableSetFloatByName("R_NoLightStyles", 0);
        ConsoleVariableSetFloatByName("R_NoLightStylesFlare", 1);
        ConsoleVariableSetFloatByName("R_TexResolution", 1);
        ConsoleVariableSetFloatByName("R_CurveSubdivisions", 4);
        ConsoleVariableSetFloatByName("R_CurveLodBias", 300);
        ConsoleVariableSetFloatByName("R_NoLightCalc", 0);
        ConsoleVariableSetFloatByName("R_Coronas", 0);
        ConsoleVariableSetFloatByName("R_Curves", 1);
        ConsoleVariableSetFloatByName("R_NoLightCalc", 0);
        ConsoleVariableSetFloatByName("R_FogNoTess", 1);
        ConsoleVariableSetFloatByName("R_UseBumpMap", 0);
        ConsoleVariableSetFloatByName("R_SimpleMipMaps", 0);
        ConsoleVariableSetFloatByName("R_Texture_Filter_Anisotropic", 0);
        ConsoleVariableSetFloatByName("R_NoParticles", 0);
        ConsoleVariableSetFloatByName("R_Trees", 1);
        ConsoleVariableSetFloatByName("R_HWLIghts", 1);
        ConsoleVariableSetFloatByName("cg_smoketrail", 0);
        if (g_currentRenderer.type) {
            ConsoleVariableSetFloatByName("d3d_mipprocedures", 0);
            ConsoleVariableSetFloatByName("d3d_usetrilinear", 0);
            ConsoleVariableSetFloatByName("d3d_usemipmapping", 1);
        } else {
            ConsoleVariableSetStringByName("GL_texturefilter", "GL_LINEAR_MIPMAP_NEAREST");
            ConsoleVariableSetFloatByName("gl_mipprocedures", 1);
        }
        break;
    case 0:
        ConsoleVariableSetFloatByName("R_NoPortals", 1);
        ConsoleVariableSetFloatByName("R_DetailTextures", 0);
        ConsoleVariableSetFloatByName("R_SkyFlat", 1);
        ConsoleVariableSetFloatByName("R_SkyQuality", 0);
        ConsoleVariableSetFloatByName("R_TexResolution", 0);
        ConsoleVariableSetFloatByName("R_NoFog", 1);
        ConsoleVariableSetFloatByName("R_TexProcedures", 0);
        ConsoleVariableSetFloatByName("R_NoLightStyles", 1);
        ConsoleVariableSetFloatByName("R_NoLightStylesFlare", 1);
        ConsoleVariableSetFloatByName("R_TexResolution", 0);
        ConsoleVariableSetFloatByName("R_CurveSubdivisions", 6);
        ConsoleVariableSetFloatByName("R_CurveLodBias", 350);
        ConsoleVariableSetFloatByName("R_Coronas", 0);
        ConsoleVariableSetFloatByName("R_Curves", 1);
        ConsoleVariableSetFloatByName("R_NoLightCalc", 1);
        ConsoleVariableSetFloatByName("R_FogNoTess", 1);
        ConsoleVariableSetFloatByName("R_UseBumpMap", 0);
        ConsoleVariableSetFloatByName("R_SimpleMipMaps", 1);
        ConsoleVariableSetFloatByName("R_Texture_Filter_Anisotropic", 0);
        ConsoleVariableSetFloatByName("R_NoParticles", 1);
        ConsoleVariableSetFloatByName("R_Trees", 0);
        ConsoleVariableSetFloatByName("R_HWLIghts", 0);
        ConsoleVariableSetFloatByName("cg_smoketrail", 0);
        if (g_currentRenderer.type) {
            ConsoleVariableSetFloatByName("d3d_mipprocedures", 0);
            ConsoleVariableSetFloatByName("d3d_usetrilinear", 0);
            ConsoleVariableSetFloatByName("d3d_usemipmapping", 1);
        } else {
            ConsoleVariableSetStringByName("GL_texturefilter", "GL_LINEAR_MIPMAP_NEAREST");
            ConsoleVariableSetFloatByName("gl_mipprocedures", 0);
        }
        break;
    }
}

void UILoadRendererOptionsIntoControls() {
    UIReadAndSnapshotRendererSelection();
    UIChoiceSetFromConsoleVariable(g_videoSkyFlatChoice, "r_SkyFlat");
    UIChoiceSetFromInvertedConsoleVariable(g_videoSunFlaresChoice, "r_SunFlares");
    UIChoiceSetFromInvertedConsoleVariable(g_videoCoronasChoice, "r_Coronas");
    UIChoiceSetFromInvertedConsoleVariable(g_videoSkyQualityChoice, "R_SkyQuality");
    UIChoiceSetFromInvertedConsoleVariable(g_videoBumpMappingChoice, "r_UseBumpmap");
    UIChoiceSetFromConsoleVariable(g_videoPortalsChoice, "r_NoPortals");
    UIChoiceSetFromConsoleVariable(g_videoLightStylesChoice, "R_NoLightStyles");
    UIChoiceSetFromConsoleVariable(g_videoFogChoice, "r_NoFog");
    g_savedNoFog = (int)ConsoleVariableGetNumericValueByName("r_NoFog");
    if ((int)ConsoleVariableGetNumericValueByName("R_CurveSubdivisions") == 2)
        SelectChoice(g_videoCurveSubdivisionsChoice, 0);
    else if ((int)ConsoleVariableGetNumericValueByName("R_CurveSubdivisions") == 4)
        SelectChoice(g_videoCurveSubdivisionsChoice, 1);
    else if ((int)ConsoleVariableGetNumericValueByName("R_CurveSubdivisions") == 6)
        SelectChoice(g_videoCurveSubdivisionsChoice, 2);
    g_savedCurveChoice = g_videoCurveSubdivisionsChoice->selected;
    UIChoiceSetFromInvertedConsoleVariable(g_videoDetailTexturesChoice, "r_DetailTextures");
    UIChoiceSetFromInvertedConsoleVariable(g_videoDynamicLightsChoice, "r_DynamicLights");
    UIChoiceSetFromConsoleVariable(g_videoLightCalculationChoice, "r_nolightcalc");
    UIChoiceSetFromInvertedConsoleVariable(g_videoTextureProceduresChoice, "r_texprocedures");
    UIChoiceSetFromInvertedConsoleVariable(g_videoTextureResolutionChoice, "r_texresolution");
    UIChoiceSetFromConsoleVariable(g_videoFogTessellationChoice, "r_FogNoTess");
    UIChoiceSetFromInvertedConsoleVariable(g_videoTextureCompressionChoice, "r_CompressTextures");
    UIChoiceSetFromInvertedConsoleVariable(g_videoShadowsChoice, "r_Shadows");
    UIChoiceSetFromConsoleVariable(g_videoSimpleMipmapsChoice, "r_SimpleMipmaps");
    UIChoiceSetFromInvertedConsoleVariable(g_videoAnisotropyChoice, "r_Texture_Filter_Anisotropic");
    UIChoiceSetFromConsoleVariable(g_videoParticlesChoice, "r_NoParticles");
    UIChoiceSetFromInvertedConsoleVariable(g_videoTreesChoice, "r_Trees");
    UIChoiceSetFromInvertedConsoleVariable(g_videoHardwareLightsChoice, "r_HWLights");
    if (!g_currentRenderer.type) {
        char* filter = ConsoleVariableGetStringByName("gl_texturefilter");
        if (!_stricmp(filter, "GL_linear_mipmap_linear"))
            SelectChoice(g_videoTextureFilterChoice, 0);
        else
            SelectChoice(g_videoTextureFilterChoice, 1);
    } else {
        UIChoiceSetFromInvertedConsoleVariable(g_videoTextureFilterChoice, "d3d_usetrilinear");
        UIChoiceSetFromInvertedConsoleVariable(g_videoMipMappingChoice, "d3d_usemipmapping");
    }
}

int VideoSettingsDetectGraphicsQualityPreset() {
    // Preset 3 (custom) survives unless an entire set of checks passes.
    int preset = 3;
    if (ConsoleVariableGetNumericValueByName("R_NoPortals") &&
        !ConsoleVariableGetNumericValueByName("R_DetailTextures") &&
        ConsoleVariableGetNumericValueByName("R_SkyFlat") &&
        !ConsoleVariableGetNumericValueByName("R_SkyQuality") &&
        !ConsoleVariableGetNumericValueByName("R_TexResolution") &&
        ConsoleVariableGetNumericValueByName("R_NoFog") &&
        !ConsoleVariableGetNumericValueByName("R_TexProcedures") &&
        ConsoleVariableGetNumericValueByName("R_NoLightStyles") &&
        !ConsoleVariableGetNumericValueByName("R_TexResolution") &&
        (int)ConsoleVariableGetNumericValueByName("R_CurveSubdivisions") == 6 &&
        (int)ConsoleVariableGetNumericValueByName("R_CurveLodBias") == 350 &&
        ConsoleVariableGetNumericValueByName("R_NoLightCalc") &&
        ConsoleVariableGetNumericValueByName("R_Curves") &&
        ConsoleVariableGetNumericValueByName("R_NoLightCalc") &&
        ConsoleVariableGetNumericValueByName("R_FogNoTess") &&
        !ConsoleVariableGetNumericValueByName("R_UseBumpMap") &&
        ConsoleVariableGetNumericValueByName("R_SimpleMipMaps") &&
        !ConsoleVariableGetNumericValueByName("R_Texture_Filter_Anisotropic") &&
        ConsoleVariableGetNumericValueByName("R_NoParticles") &&
        !ConsoleVariableGetNumericValueByName("R_Trees") &&
        !ConsoleVariableGetNumericValueByName("R_HWLIghts")) {
        if (g_currentRenderer.type) {
            if (!ConsoleVariableGetNumericValueByName("d3d_mipprocedures") &&
                !ConsoleVariableGetNumericValueByName("d3d_usetrilinear") &&
                !ConsoleVariableGetNumericValueByName("d3d_usemipmapping"))
                preset = 0;
        } else {
            if (!_stricmp(ConsoleVariableGetStringByName("GL_texturefilter"), "GL_LINEAR_MIPMAP_NEAREST") &&
                !ConsoleVariableGetNumericValueByName("gl_mipprocedures"))
                preset = 0;
        }
    }
    if (ConsoleVariableGetNumericValueByName("R_NoPortals") &&
        ConsoleVariableGetNumericValueByName("R_DetailTextures") &&
        !ConsoleVariableGetNumericValueByName("R_SkyFlat") &&
        !ConsoleVariableGetNumericValueByName("R_SkyQuality") &&
        ConsoleVariableGetNumericValueByName("R_TexResolution") &&
        !ConsoleVariableGetNumericValueByName("R_NoFog") &&
        ConsoleVariableGetNumericValueByName("R_TexProcedures") &&
        !ConsoleVariableGetNumericValueByName("R_NoLightStyles") &&
        ConsoleVariableGetNumericValueByName("R_TexResolution") &&
        (int)ConsoleVariableGetNumericValueByName("R_CurveSubdivisions") == 4 &&
        (int)ConsoleVariableGetNumericValueByName("R_CurveLodBias") == 300 &&
        !ConsoleVariableGetNumericValueByName("R_NoLightCalc") &&
        ConsoleVariableGetNumericValueByName("R_Curves") &&
        !ConsoleVariableGetNumericValueByName("R_NoLightCalc") &&
        ConsoleVariableGetNumericValueByName("R_FogNoTess") &&
        !ConsoleVariableGetNumericValueByName("R_UseBumpMap") &&
        !ConsoleVariableGetNumericValueByName("R_SimpleMipMaps") &&
        !ConsoleVariableGetNumericValueByName("R_Texture_Filter_Anisotropic") &&
        !ConsoleVariableGetNumericValueByName("R_NoParticles") &&
        ConsoleVariableGetNumericValueByName("R_Trees") &&
        ConsoleVariableGetNumericValueByName("R_HWLIghts")) {
        if (g_currentRenderer.type) {
            if (!ConsoleVariableGetNumericValueByName("d3d_mipprocedures") &&
                !ConsoleVariableGetNumericValueByName("d3d_usetrilinear") &&
                ConsoleVariableGetNumericValueByName("d3d_usemipmapping"))
                preset = 1;
        } else {
            if (!_stricmp(ConsoleVariableGetStringByName("GL_texturefilter"), "GL_LINEAR_MIPMAP_NEAREST") &&
                ConsoleVariableGetNumericValueByName("gl_mipprocedures"))
                preset = 1;
        }
    }
    if (!ConsoleVariableGetNumericValueByName("R_NoPortals") &&
        ConsoleVariableGetNumericValueByName("R_DetailTextures") &&
        !ConsoleVariableGetNumericValueByName("R_SkyFlat") &&
        ConsoleVariableGetNumericValueByName("R_SkyQuality") &&
        ConsoleVariableGetNumericValueByName("R_TexResolution") &&
        !ConsoleVariableGetNumericValueByName("R_NoFog") &&
        ConsoleVariableGetNumericValueByName("R_TexProcedures") &&
        !ConsoleVariableGetNumericValueByName("R_NoLightStyles") &&
        ConsoleVariableGetNumericValueByName("R_TexResolution") &&
        (int)ConsoleVariableGetNumericValueByName("R_CurveSubdivisions") == 2 &&
        (int)ConsoleVariableGetNumericValueByName("R_CurveLodBias") == 200 &&
        !ConsoleVariableGetNumericValueByName("R_NoLightCalc") &&
        ConsoleVariableGetNumericValueByName("R_Curves") &&
        !ConsoleVariableGetNumericValueByName("R_NoLightCalc") &&
        !ConsoleVariableGetNumericValueByName("R_FogNoTess") &&
        ConsoleVariableGetNumericValueByName("R_UseBumpMap") &&
        !ConsoleVariableGetNumericValueByName("R_SimpleMipMaps") &&
        ConsoleVariableGetNumericValueByName("R_Texture_Filter_Anisotropic") &&
        !ConsoleVariableGetNumericValueByName("R_NoParticles") &&
        ConsoleVariableGetNumericValueByName("R_Trees") &&
        ConsoleVariableGetNumericValueByName("R_HWLIghts")) {
        if (g_currentRenderer.type) {
            if (ConsoleVariableGetNumericValueByName("d3d_mipprocedures") &&
                ConsoleVariableGetNumericValueByName("d3d_usetrilinear") &&
                ConsoleVariableGetNumericValueByName("d3d_usemipmapping"))
                preset = 2;
        } else {
            if (!_stricmp(ConsoleVariableGetStringByName("GL_texturefilter"), "GL_LINEAR_MIPMAP_LINEAR") &&
                ConsoleVariableGetNumericValueByName("gl_mipprocedures"))
                preset = 2;
        }
    }
    return preset;
}

void ApplyRendererOptionsCallback() {
    UIChoiceWriteConsoleVariable(g_videoSkyFlatChoice, "r_SkyFlat");
    UIChoiceWriteInvertedConsoleVariable(g_videoSunFlaresChoice, "r_SunFlares");
    UIChoiceWriteInvertedConsoleVariable(g_videoCoronasChoice, "r_Coronas");
    UIChoiceWriteInvertedConsoleVariable(g_videoSkyQualityChoice, "R_SkyQuality");
    UIChoiceWriteInvertedConsoleVariable(g_videoBumpMappingChoice, "r_UseBumpmap");
    UIChoiceWriteConsoleVariable(g_videoPortalsChoice, "r_NoPortals");
    UIChoiceWriteConsoleVariable(g_videoLightStylesChoice, "R_NoLightStyles");
    UIChoiceWriteConsoleVariable(g_videoFogChoice, "r_NoFog");
    switch (g_videoCurveSubdivisionsChoice->selected) {
    case 0: ConsoleVariableSetFloatByName("R_CurveSubdivisions", 2); break;
    case 1: ConsoleVariableSetFloatByName("R_CurveSubdivisions", 4); break;
    case 2: ConsoleVariableSetFloatByName("R_CurveSubdivisions", 6); break;
    }
    UIChoiceWriteInvertedConsoleVariable(g_videoDetailTexturesChoice, "r_DetailTextures");
    UIChoiceWriteInvertedConsoleVariable(g_videoDynamicLightsChoice, "r_DynamicLights");
    UIChoiceWriteConsoleVariable(g_videoLightCalculationChoice, "r_nolightcalc");
    UIChoiceWriteInvertedConsoleVariable(g_videoTextureProceduresChoice, "r_texprocedures");
    UIChoiceWriteInvertedConsoleVariable(g_videoTextureResolutionChoice, "r_texresolution");
    UIChoiceWriteConsoleVariable(g_videoFogTessellationChoice, "r_FogNoTess");
    UIChoiceWriteInvertedConsoleVariable(g_videoTextureCompressionChoice, "r_CompressTextures");
    UIChoiceWriteInvertedConsoleVariable(g_videoShadowsChoice, "r_Shadows");
    UIChoiceWriteConsoleVariable(g_videoSimpleMipmapsChoice, "r_SimpleMipmaps");
    UIChoiceWriteInvertedConsoleVariable(g_videoAnisotropyChoice, "r_Texture_Filter_Anisotropic");
    UIChoiceWriteConsoleVariable(g_videoParticlesChoice, "r_NoParticles");
    UIChoiceWriteInvertedConsoleVariable(g_videoTreesChoice, "r_Trees");
    UIChoiceWriteInvertedConsoleVariable(g_videoHardwareLightsChoice, "r_HWLights");
    if (!g_currentRenderer.type) {
        if (g_videoTextureFilterChoice->selected)
            ConsoleVariableSetStringByName("gl_texturefilter", "GL_LINEAR_MIPMAP_NEAREST");
        else
            ConsoleVariableSetStringByName("gl_texturefilter", "GL_LINEAR_MIPMAP_LINEAR");
    } else {
        UIChoiceWriteConsoleVariable(g_videoTextureFilterChoice, "d3d_usetrilinear");
        UIChoiceWriteInvertedConsoleVariable(g_videoMipMappingChoice, "d3d_usemipmapping");
    }
    char info[1024], key[64];
    ConsoleVariableBuildModifiedInfoString(48, info);
    char* name = strtok(info, "\\");
    int count = 0;
    for (; name; name = strtok(0, "\\")) {
        strcpy(key, name);
        strtok(0, "\\");
        ++count;
    }
    if (count > 0) {
        g_pIRender3D->Shutdown(1);
        System()->mouse->Shutdown();
        System()->mouse = 0;
        if (!g_pIRender3D->Initialize("Hired Team")) {
            g_pEngineHost->ErrorFormatted("Can't init render driver '%s'", g_renderDriverName);
            return;
        }
        g_uiComposite.UpdateCalibrationUiLayout();
        Application()->InitializeInputAndAudioDevices();
        ResetVideoFlags();
    }
    VideoSettingsSaveRendererConfig();
    g_previousQuality = VideoSettingsDetectGraphicsQualityPreset();
    SelectChoice(g_qualityChoice, g_previousQuality);
}

void UIBuildRendererOptionsWindow() {
    g_pRendererOptionsWindow = UIBuildWindowFromConfig("RendWnd");
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL1"));
    g_videoSkyFlatChoice = UIBuildChoiceControlFromConfig("RWR1");
    g_pRendererOptionsWindow->AddChild(g_videoSkyFlatChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL2"));
    g_videoSunFlaresChoice = UIBuildChoiceControlFromConfig("RWR2");
    g_pRendererOptionsWindow->AddChild(g_videoSunFlaresChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL3"));
    g_videoCoronasChoice = UIBuildChoiceControlFromConfig("RWR3");
    g_pRendererOptionsWindow->AddChild(g_videoCoronasChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL4"));
    g_videoSkyQualityChoice = UIBuildChoiceControlFromConfig("RWR4");
    g_videoSkyQualityChoice->Append(LocalizedLabel(NameHandle("VHigh", 0)));
    g_videoSkyQualityChoice->Append(LocalizedLabel(NameHandle("VSmall", 0)));
    g_pRendererOptionsWindow->AddChild(g_videoSkyQualityChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL5"));
    g_videoBumpMappingChoice = UIBuildChoiceControlFromConfig("RWR5");
    g_pRendererOptionsWindow->AddChild(g_videoBumpMappingChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL6"));
    g_videoPortalsChoice = UIBuildChoiceControlFromConfig("RWR6");
    g_pRendererOptionsWindow->AddChild(g_videoPortalsChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL7"));
    g_videoLightStylesChoice = UIBuildChoiceControlFromConfig("RWR7");
    g_pRendererOptionsWindow->AddChild(g_videoLightStylesChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL8"));
    g_videoFogChoice = UIBuildChoiceControlFromConfig("RWR8");
    g_pRendererOptionsWindow->AddChild(g_videoFogChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL9"));
    g_videoCurveSubdivisionsChoice = UIBuildChoiceControlFromConfig("RWR9");
    g_videoCurveSubdivisionsChoice->Append(LocalizedLabel(NameHandle("VH", 0)));
    g_videoCurveSubdivisionsChoice->Append(LocalizedLabel(NameHandle("VM", 0)));
    g_videoCurveSubdivisionsChoice->Append(LocalizedLabel(NameHandle("VS", 0)));
    g_pRendererOptionsWindow->AddChild(g_videoCurveSubdivisionsChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL10"));
    g_videoDetailTexturesChoice = UIBuildChoiceControlFromConfig("RWR10");
    g_pRendererOptionsWindow->AddChild(g_videoDetailTexturesChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL11"));
    g_videoDynamicLightsChoice = UIBuildChoiceControlFromConfig("RWR11");
    g_pRendererOptionsWindow->AddChild(g_videoDynamicLightsChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL12"));
    g_videoLightCalculationChoice = UIBuildChoiceControlFromConfig("RWR12");
    g_pRendererOptionsWindow->AddChild(g_videoLightCalculationChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL13"));
    g_videoMipMappingChoice = UIBuildChoiceControlFromConfig("RWR13");
    g_pRendererOptionsWindow->AddChild(g_videoMipMappingChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL14"));
    g_videoTextureProceduresChoice = UIBuildChoiceControlFromConfig("RWR14");
    g_pRendererOptionsWindow->AddChild(g_videoTextureProceduresChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL15"));
    g_videoTextureResolutionChoice = UIBuildChoiceControlFromConfig("RWR15");
    g_videoTextureResolutionChoice->Append(LocalizedLabel(NameHandle("VHigh", 0)));
    g_videoTextureResolutionChoice->Append(LocalizedLabel(NameHandle("VSmall", 0)));
    g_pRendererOptionsWindow->AddChild(g_videoTextureResolutionChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL16"));
    g_videoTextureFilterChoice = UIBuildChoiceControlFromConfig("RWR16");
    g_videoTextureFilterChoice->Append("Trilinear");
    g_videoTextureFilterChoice->Append("Bilinear");
    g_pRendererOptionsWindow->AddChild(g_videoTextureFilterChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL17"));
    g_videoFogTessellationChoice = UIBuildChoiceControlFromConfig("RWR17");
    g_videoFogTessellationChoice->Append(LocalizedLabel(NameHandle("VHigh", 0)));
    g_videoFogTessellationChoice->Append(LocalizedLabel(NameHandle("VSmall", 0)));
    g_pRendererOptionsWindow->AddChild(g_videoFogTessellationChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL20"));
    g_videoSimpleMipmapsChoice = UIBuildChoiceControlFromConfig("RWR20");
    g_videoSimpleMipmapsChoice->Append(LocalizedLabel(NameHandle("VHigh", 0)));
    g_videoSimpleMipmapsChoice->Append(LocalizedLabel(NameHandle("VSmall", 0)));
    g_pRendererOptionsWindow->AddChild(g_videoSimpleMipmapsChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL18"));
    g_videoTextureCompressionChoice = UIBuildChoiceControlFromConfig("RWR18");
    g_pRendererOptionsWindow->AddChild(g_videoTextureCompressionChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL19"));
    g_videoShadowsChoice = UIBuildChoiceControlFromConfig("RWR19");
    g_pRendererOptionsWindow->AddChild(g_videoShadowsChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL21"));
    g_videoAnisotropyChoice = UIBuildChoiceControlFromConfig("RWR21");
    g_pRendererOptionsWindow->AddChild(g_videoAnisotropyChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL22"));
    g_videoParticlesChoice = UIBuildChoiceControlFromConfig("RWR22");
    g_pRendererOptionsWindow->AddChild(g_videoParticlesChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL23"));
    g_videoTreesChoice = UIBuildChoiceControlFromConfig("RWR23");
    g_pRendererOptionsWindow->AddChild(g_videoTreesChoice);
    g_pRendererOptionsWindow->AddChild(UIBuildLabelFromConfig("RWL24"));
    g_videoHardwareLightsChoice = UIBuildChoiceControlFromConfig("RWR24");
    g_pRendererOptionsWindow->AddChild(g_videoHardwareLightsChoice);
    g_pRendererOptionsWindow->AddChild(new UIActionButton(Width(g_pRendererOptionsWindow) - g_rightInset,
        Height(g_pRendererOptionsWindow) - 51, g_cancelWidth, 21, LocalizedLabel(NameHandle("Cancel", 0)), 3));
    g_applyOptions = new UIActionButton(Width(g_pRendererOptionsWindow) - g_leftInset,
        Height(g_pRendererOptionsWindow) - 51, g_okWidth, 21, LocalizedLabel(NameHandle("Ok", 0)), 3);
    g_applyOptions->onClick = ApplyRendererOptionsCallback;
    g_pRendererOptionsWindow->AddChild(g_applyOptions);
    UILoadRendererOptionsIntoControls();
}

void ApplyVideoSettingsCallback() {
    if (g_viewActive)
        g_eKey_dest = 0;
    g_pUiWinInGameMenu->Close();
    int driver;
    if (!Selected(g_deviceChoice)) {
        g_savedRenderer.type = 0;
        strcpy(g_savedRenderer.name, "RendOGL");
        driver = g_driverChoice->selected;
        switch (driver) {
        case 0: strcpy(g_savedRenderer.suffix, "Auto"); break;
        case 1: strcpy(g_savedRenderer.suffix, "Default"); break;
        case 2: strcpy(g_savedRenderer.suffix, "3dfxOGL"); break;
        case 3: strcpy(g_savedRenderer.suffix, g_driverEdit->text); break;
        }
        if (!ConsoleVariableFindByName("gl_useextensions"))
            SelectChoice(g_extensionsChoice, 0);
        else
            UIChoiceWriteInvertedConsoleVariable(g_extensionsChoice, "gl_UseExtensions");
    } else {
        g_savedRenderer.type = 1;
        strcpy(g_savedRenderer.name, "RendD3D8");
        driver = g_adapterChoice->selected;
        switch (driver) {
        case 0: strcpy(g_savedRenderer.suffix, "Auto"); break;
        case 1: strcpy(g_savedRenderer.suffix, "Primary"); break;
        case 2: strcpy(g_savedRenderer.suffix, "Secondary"); break;
        }
    }
    VideoSettingsApplyGraphicsQualityPreset(Selected(g_qualityChoice));
    VideoSettingsSaveRendererConfig();
    if (!g_currentRenderer.type)
        strcpy(g_savedDriverOption, ConsoleVariableGetStringByName("gl_useextensions"));
    else
        strcpy(g_savedDriverOption, ConsoleVariableGetStringByName("d3d_deviceiid"));
    g_savedFullscreen = (int)ConsoleVariableGetNumericValueByName("vid_fullscreen");
    g_savedDepth = (int)ConsoleVariableGetNumericValueByName("vid_colordepth");
    g_savedZDepth = (int)ConsoleVariableGetNumericValueByName("vid_zdepth");
    g_savedWidth = (int)ConsoleVariableGetNumericValueByName("vid_width");
    g_savedHeight = (int)ConsoleVariableGetNumericValueByName("vid_height");
    strcpy(g_previousDriverName, g_renderDriverName);
    if (g_currentRenderer.type != g_savedRenderer.type) {
        if (g_previousResolution != Selected(g_ListVideoResolutions))
            VideoSettingsApplySelectedResolutionPreset();
        if (g_videoModeChoice->selected)
            ConsoleVariableSetFloatByName("vid_fullscreen", 0);
        else
            ConsoleVariableSetFloatByName("vid_fullscreen", 1);
        g_commandBuffer.CommandExecuteText("disconnect", 1);
        g_commandBuffer.CommandExecuteText("cd off", 1);
        g_uiComposite.UiSetMenuState(1);
        Application()->ClearGameMemory(0);
        g_pIRender3D->Shutdown(0);
        delete g_pIRender3D;
        g_pIRender3D = 0;
        Application()->UnloadDynamicLibraryModule();
        System()->mouse->Shutdown();
        System()->mouse = 0;
        ((CSystemServiceBase*)System()->joystick)->Shutdown();
        System()->joystick = 0;
        strcpy(g_renderDriverName, g_savedRenderer.name);
        strcat(g_renderDriverName, ".");
        strcat(g_renderDriverName, g_savedRenderer.suffix);
        if (!Application()->InitializeSelectedRenderer(0, 0, (int)"Hired Team", 0)) {
            strcpy(g_renderDriverName, g_previousDriverName);
            if (!Application()->InitializeSelectedRenderer(0, 0, (int)"Hired Team", (int)VideoSettingsRestoreSavedVariables))
                g_pEngineHost->ErrorFormatted("Can't open render library '%s'", g_renderDriverName);
            UIBuildModalMessageDialog(440, 90, LocalizedLabel(NameHandle("VidErr", 0)),
                                      LocalizedLabel(NameHandle("VidErrMes", 0)),
                                      CloseModalMessageDialogCallback, 1, 0, MessageBlack(), 1);
        }
        g_screenConsole.ConsoleLoadInterfaceLogo();
        g_screenHud.ClientInitializeHudResources();
        g_uiComposite.UpdateCalibrationUiLayout();
        Application()->InitializeInputAndAudioDevices();
        if (ConsoleVariableGetNumericValueByName("s_cdvolume") > .1)
            g_commandBuffer.CommandExecuteText("cd on", 1);
    } else if (g_previousResolution != Selected(g_ListVideoResolutions) ||
               g_previousQuality != Selected(g_qualityChoice) ||
               g_previousExtensions != Selected(g_extensionsChoice) ||
               g_previousFullscreen == Selected(g_videoModeChoice) ||
               g_previousDriver != driver) {
        VideoSettingsApplySelectedResolutionPreset();
        if (g_videoModeChoice->selected)
            ConsoleVariableSetFloatByName("vid_fullscreen", 0);
        else
            ConsoleVariableSetFloatByName("vid_fullscreen", 1);
        strcpy(g_renderDriverName, g_savedRenderer.name);
        strcat(g_renderDriverName, ".");
        strcat(g_renderDriverName, g_savedRenderer.suffix);
        g_pIRender3D->Shutdown(1);
        System()->mouse->Shutdown();
        System()->mouse = 0;
        ((CSystemServiceBase*)System()->joystick)->Shutdown();
        System()->joystick = 0;
        ((VideoDisplay*)g_pIRender3D)->SetDriver(g_renderDriverName);
        if (!g_pIRender3D->Initialize("Hired Team")) {
            strcpy(g_renderDriverName, g_previousDriverName);
            ((VideoDisplay*)g_pIRender3D)->SetDriver(g_renderDriverName);
            VideoSettingsRestoreSavedVariables();
            if (!g_pIRender3D->Initialize("Hired Team"))
                g_pEngineHost->ErrorFormatted("Can't init render driver '%s'", g_renderDriverName);
            UIBuildModalMessageDialog(440, 90, LocalizedLabel(NameHandle("VidErr", 0)),
                                      LocalizedLabel(NameHandle("VidErrMes", 0)),
                                      CloseModalMessageDialogCallback, 1, 0, MessageBlack(), 1);
        }
        g_screenConsole.ConsoleLoadInterfaceLogo();
        g_screenHud.ClientInitializeHudResources();
        g_uiComposite.UpdateCalibrationUiLayout();
        Application()->InitializeInputAndAudioDevices();
    }
    ResetVideoFlags();
    VideoSettingsSaveConfiguration();
    g_calibrate = false;
    if (System()->mouse->GetStatus() == 3) {
        UIBuildModalMessageDialog(440, 90, "Calibration", "Do you want calibrate your GS?",
                                  UIOpenCalibrationWindow, 0, 1, MessageBlack(), 1);
        if (g_calibrate)
            UIOpenCalibrationWindow();
    }
}

void VideoSettingsUpdateCustomOpenGlDriverControls() {
    if (g_driverChoice->selected != 3) {
        g_LabelVideoOglInfo1->Show();
        g_driverEdit->Hide();
    } else {
        g_LabelVideoOglInfo1->Hide();
        g_driverEdit->Show();
    }
}

void VideoSettingsRefreshRendererControls() {
    UIReadAndSnapshotRendererSelection();
    if (g_currentRenderer.type) {
        SelectChoice(g_deviceChoice, 1);
        g_driverChoice->Detach();
        g_extensionsChoice->Detach();
        g_pVideoSettingsWindow->AddChild(g_adapterChoice);
        g_LabelVideoDriver1->SetText(g_localizer.Label(NameHandle("D3DDev", 0).index));
        g_LabelVideoDriver2->SetText(g_szEmptyString);
        g_LabelVideoOglInfo->Hide();
        g_LabelVideoOglInfo1->Hide();
        g_driverEdit->Hide();
        if (!_stricmp(g_currentRenderer.suffix, "Auto"))
            SelectChoice(g_adapterChoice, 0);
        else if (!_stricmp(g_currentRenderer.suffix, "Primary"))
            SelectChoice(g_adapterChoice, 1);
        if (!_stricmp(g_currentRenderer.suffix, "Secondary"))
            SelectChoice(g_adapterChoice, 2);
        g_previousDriver = g_adapterChoice->selected;
    } else {
        VideoSettingsUpdateCustomOpenGlDriverControls();
        g_adapterChoice->Detach();
        SelectChoice(g_deviceChoice, 0);
        g_pVideoSettingsWindow->AddChild(g_driverChoice);
        g_pVideoSettingsWindow->AddChild(g_extensionsChoice);
        g_LabelVideoDriver1->SetText(LocalizedLabel(NameHandle("OGLDev", 0)));
        g_LabelVideoDriver2->SetText(LocalizedLabel(NameHandle("UseExt", 0)));
        if (!ConsoleVariableFindByName("gl_useextensions"))
            SelectChoice(g_extensionsChoice, 0);
        else
            SelectChoice(g_extensionsChoice, !ConsoleVariableGetNumericValueByName("gl_useextensions"));
        g_previousExtensions = g_extensionsChoice->selected;
        g_LabelVideoOglInfo1->SetText(g_currentRenderer.suffix);
        g_driverEdit->SetText(g_currentRenderer.suffix);
        g_LabelVideoOglInfo->Show();
        g_LabelVideoOglInfo1->Show();
        g_driverEdit->Hide();
        if (!_stricmp(g_currentRenderer.suffix, "Auto"))
            SelectChoice(g_driverChoice, 0);
        else if (!_stricmp(g_currentRenderer.suffix, "OpenGl32"))
            SelectChoice(g_driverChoice, 1);
        else if (!_stricmp(g_currentRenderer.suffix, "3dfxOGL"))
            SelectChoice(g_driverChoice, 2);
        else {
            SelectChoice(g_driverChoice, 3);
            g_LabelVideoOglInfo1->Hide();
            g_driverEdit->Show();
        }
        g_previousDriver = g_driverChoice->selected;
    }
    int index;
    switch ((int)ConsoleVariableGetNumericValueByName("vid_width")) {
    case 640: index = 0; break;
    case 800: index = 1; break;
    case 1024: index = 2; break;
    case 1152: index = 3; break;
    case 1280: index = 4; break;
    case 1600: index = 5; break;
    default: index = 0; break;
    }
    if ((int)ConsoleVariableGetNumericValueByName("vid_colordepth") == 32)
        index += 6;
    g_previousFullscreen = (int)ConsoleVariableGetNumericValueByName("vid_fullscreen");
    g_viewBar->SetValue((int)ConsoleVariableGetNumericValueByName("viewsize"));
    if (g_previousFullscreen)
        SelectChoice(g_videoModeChoice, 0);
    else
        SelectChoice(g_videoModeChoice, 1);
    g_ListVideoResolutions->Select(index);
    g_previousResolution = index;
    g_previousQuality = VideoSettingsDetectGraphicsQualityPreset();
    SelectChoice(g_qualityChoice, g_previousQuality);
}

void VideoSettingsCreateMenu() {
    g_pVideoSettingsWindow = UIBuildWindowFromConfig("VideoWnd");
    g_pVideoSettingsWindow->AddChild(UIBuildLabelFromConfig("VLRD"));
    g_deviceChoice = UIBuildChoiceControlFromConfig("VRBRD");
    g_deviceChoice->Append("OpenGL");
    g_deviceChoice->Append("Direct3D");
    g_pVideoSettingsWindow->AddChild(g_deviceChoice);
    g_deviceChoice->onChange = RefreshVideoModeChoicesCallback;
    g_driverChoice = UIBuildChoiceControlFromConfig("VRBOpenGLDriver");
    g_driverChoice->Append("Auto");
    g_driverChoice->Append("Default");
    g_driverChoice->Append("Voodoo");
    g_driverChoice->Append("Custom");
    g_driverChoice->onChange = VideoSettingsUpdateCustomOpenGlDriverControls;
    g_extensionsChoice = UIBuildChoiceControlFromConfig("RD3");
    g_LabelVideoOglInfo = UIBuildLabelFromConfig("RDOGLL");
    g_pVideoSettingsWindow->AddChild(g_LabelVideoOglInfo);
    g_LabelVideoOglInfo1 = UIBuildLabelFromConfig("RDOGLL1");
    g_pVideoSettingsWindow->AddChild(g_LabelVideoOglInfo1);
    g_driverEdit = UIBuildFramedTextEditFromConfig("RDOGLE");
    g_pVideoSettingsWindow->AddChild(g_driverEdit);
    g_adapterChoice = UIBuildChoiceControlFromConfig("RD4");
    g_adapterChoice->Append("Auto");
    g_adapterChoice->Append("Primary");
    g_adapterChoice->Append("Secondary");
    g_pVideoSettingsWindow->AddChild(UIBuildLabelFromConfig("RDL5"));
    g_videoModeChoice = UIBuildChoiceControlFromConfig("RD5");
    g_pVideoSettingsWindow->AddChild(g_videoModeChoice);
    g_LabelVideoDriver1 = UIBuildLabelFromConfig("RDL1");
    g_pVideoSettingsWindow->AddChild(g_LabelVideoDriver1);
    g_LabelVideoDriver2 = UIBuildLabelFromConfig("RDL2");
    g_pVideoSettingsWindow->AddChild(g_LabelVideoDriver2);
    g_pVideoSettingsWindow->AddChild(UIBuildLabelFromConfig("RDRES"));
    g_ListVideoResolutions = UIBuildTextListFromConfig("VRLB");
    g_ListVideoResolutions->Append("640x480x16");
    g_ListVideoResolutions->Append("800x600x16");
    g_ListVideoResolutions->Append("1024x768x16");
    g_ListVideoResolutions->Append("1152x864x16");
    g_ListVideoResolutions->Append("1280x1024x16");
    g_ListVideoResolutions->Append("1600x1200x16");
    g_ListVideoResolutions->Append("640x480x32");
    g_ListVideoResolutions->Append("800x600x32");
    g_ListVideoResolutions->Append("1024x768x32");
    g_ListVideoResolutions->Append("1152x864x32");
    g_ListVideoResolutions->Append("1280x1024x32");
    g_ListVideoResolutions->Append("1600x1200x32");
    g_pVideoSettingsWindow->AddChild(g_ListVideoResolutions);
    g_ListVideoResolutions->SetColors(BrowserShade(.8f), BrowserShade(1),
                                      UIColor4(.7f, .7f, 1, 1));
    g_pVideoSettingsWindow->AddChild(UIBuildLabelFromConfig("VLRD6"));
    g_qualityChoice = UIBuildChoiceControlFromConfig("RD6");
    g_qualityChoice->Append(LocalizedLabel(NameHandle("VSmall", 0)));
    g_qualityChoice->Append(LocalizedLabel(NameHandle("VMed", 0)));
    g_qualityChoice->Append(LocalizedLabel(NameHandle("VHigh", 0)));
    g_qualityChoice->Append(LocalizedLabel(NameHandle("VCustom", 0)));
    g_pVideoSettingsWindow->AddChild(g_qualityChoice);
    g_pVideoSettingsWindow->AddChild(UIBuildLabelFromConfig("DLBrightness"));
    g_LabelVideoBrightness = UIBuildLabelFromConfig("DLBrig");
    g_pVideoSettingsWindow->AddChild(g_LabelVideoBrightness);
    g_gammaBar = UIBuildWrappedTextScrollbarFromConfig("DSBrig");
    g_gammaBar->SetValue((int)(ConsoleVariableGetNumericValueByName("vid_gamma") * 20));
    UIVideoGammaSliderChanged();
    g_gammaBar->onChange = UIVideoGammaSliderChanged;
    g_gammaBar->SetPageStep(10);
    g_pVideoSettingsWindow->AddChild(g_gammaBar);
    g_pVideoSettingsWindow->AddChild(UIBuildLabelFromConfig("DLSS"));
    g_LabelVideoDetailActive = UIBuildLabelFromConfig("DLSSAct");
    g_pVideoSettingsWindow->AddChild(g_LabelVideoDetailActive);
    g_viewBar = UIBuildWrappedTextScrollbarFromConfig("DSSize");
    g_viewBar->SetValue((int)ConsoleVariableGetNumericValueByName("viewsize"));
    g_viewBar->SetPageStep(10);
    UIViewSizeSliderChanged();
    g_viewBar->onChange = UIViewSizeSliderChanged;
    g_pVideoSettingsWindow->AddChild(g_viewBar);
    g_BtnVideoRenderOpt = BuildUIMessageReceiverFromConfig("DBRenderOpt");
    g_BtnVideoRenderOpt->onClick = OpenRendererOptionsWindowCallback;
    g_pVideoSettingsWindow->AddChild(g_BtnVideoRenderOpt);
    g_pVideoSettingsWindow->AddChild(new UIActionButton(Width(g_pVideoSettingsWindow) - g_rightInset,
        Height(g_pVideoSettingsWindow) - 51, g_cancelWidth, 21, LocalizedLabel(NameHandle("Cancel", 0)), 3));
    g_applyVideo = new UIActionButton(Width(g_pVideoSettingsWindow) - g_leftInset,
        Height(g_pVideoSettingsWindow) - 51, g_okWidth, 21, LocalizedLabel(NameHandle("Ok", 0)), 3);
    g_applyVideo->onClick = ApplyVideoSettingsCallback;
    g_pVideoSettingsWindow->AddChild(g_applyVideo);
    VideoSettingsRefreshRendererControls();
}

void UISaveGameOptionsSettings() {
    if (g_gameMarksChoice->selected) {
        if (g_cfgNoMarks == 0) {
            ConsoleVariableSetStringByName("cg_nomarks", "1");
            ConfigWriteFormattedInteger("ClientGame", "nomarks", 1);
        }
    } else if (g_cfgNoMarks == 1) {
        ConsoleVariableSetStringByName("cg_nomarks", "0");
        ConfigWriteFormattedInteger("ClientGame", "nomarks", 0);
    }
    if (!g_gameDrawFpsChoice->selected) {
        if (g_cfgDrawFps == 0) {
            ConsoleVariableSetStringByName("scr_drawfps", "1");
            ConfigWriteFormattedInteger("Screen", "drawfps", 1);
        }
    } else if (g_cfgDrawFps == 1) {
        ConsoleVariableSetStringByName("scr_drawfps", "0");
        ConfigWriteFormattedInteger("Screen", "drawfps", 0);
    }
    if (!g_gameAlwaysRunChoice->selected) {
        if (g_cfgAlwaysRun == 0) {
            ConsoleVariableSetStringByName("cl_alwaysrun", "1");
            ConfigWriteFormattedInteger("Client", "alwaysrun", 1);
        }
    } else if (g_cfgAlwaysRun == 1) {
        ConsoleVariableSetStringByName("cl_alwaysrun", "0");
        ConfigWriteFormattedInteger("Client", "alwaysrun", 0);
    }
    if (!g_gameBloodChoice->selected) {
        if (g_cfgBlood == 0) {
            ConsoleVariableSetStringByName("cg_blood", "1");
            ConfigWriteFormattedInteger("ClientGame", "blood", 1);
        }
    } else if (g_cfgBlood == 1) {
        ConsoleVariableSetStringByName("cg_blood", "0");
        ConfigWriteFormattedInteger("ClientGame", "blood", 0);
    }
    if (!g_gameIconItemsChoice->selected) {
        if (g_cfgIconItems == 0) {
            ConsoleVariableSetStringByName("cg_iconitems", "1");
            ConfigWriteFormattedInteger("ClientGame", "iconitems", 1);
        }
    } else if (g_cfgIconItems == 1) {
        ConsoleVariableSetStringByName("cg_iconitems", "0");
        ConfigWriteFormattedInteger("ClientGame", "iconitems", 0);
    }
    if (!g_gameIdentityTargetChoice->selected) {
        if (g_cfgIdentityTarget == 0) {
            ConsoleVariableSetStringByName("cl_identitytarget", "1");
            ConfigWriteFormattedInteger("Client", "identitytarget", 1);
        }
    } else if (g_cfgIdentityTarget == 1) {
        ConsoleVariableSetStringByName("cl_identitytarget", "0");
        ConfigWriteFormattedInteger("Client", "identitytarget", 0);
    }
    if (!g_gameDrawGunChoice->selected) {
        if (g_cfgDrawGun == 0) {
            ConsoleVariableSetStringByName("v_drawgun", "1");
            ConfigWriteFormattedInteger("View", "drawgun", 1);
        }
    } else if (g_cfgDrawGun == 1) {
        ConsoleVariableSetStringByName("v_drawgun", "0");
        ConfigWriteFormattedInteger("View", "drawgun", 0);
    }
    if (!g_gameCartridgeTimeChoice->selected) {
        ConsoleVariableSetStringByName("cg_cartridgeCaseTime", "3.5");
        ConfigWriteFormattedFloat("ClientGame", "cartridgeCaseTime", 3.5);
    } else {
        ConsoleVariableSetStringByName("cg_cartridgeCaseTime", "0");
        ConfigWriteFormattedFloat("ClientGame", "cartridgeCaseTime", 0);
    }
    if (!g_gameGibsChoice->selected) {
        if (g_cfgGibs == 0) {
            ConsoleVariableSetStringByName("cg_gibs", "1");
            ConfigWriteFormattedInteger("ClientGame", "gibs", 1);
        }
    } else if (g_cfgGibs == 1) {
        ConsoleVariableSetStringByName("cg_gibs", "0");
        ConfigWriteFormattedInteger("ClientGame", "gibs", 0);
    }
    if (g_gameSplashChoice->selected) {
        if (g_cfgNoSplash == 0) {
            ConsoleVariableSetStringByName("cg_nosplash", "1");
            ConfigWriteFormattedInteger("ClientGame", "nosplash", 1);
        }
    } else if (g_cfgNoSplash == 1) {
        ConsoleVariableSetStringByName("cg_nosplash", "0");
        ConfigWriteFormattedInteger("ClientGame", "nosplash", 0);
    }
    if (g_gameShadowsChoice->selected) {
        if (g_cfgNoShadows == 0) {
            ConsoleVariableSetStringByName("cg_noshadows", "1");
            ConfigWriteFormattedInteger("ClientGame", "noshadows", 1);
        }
    } else if (g_cfgNoShadows == 1) {
        ConsoleVariableSetStringByName("cg_noshadows", "0");
        ConfigWriteFormattedInteger("ClientGame", "noshadows", 0);
    }
    if (!g_gameSmokeTrailChoice->selected) {
        if (g_cfgSmokeTrail == 0) {
            ConsoleVariableSetStringByName("cg_smoketrail", "1");
            ConfigWriteFormattedInteger("ClientGame", "smoketrail", 1);
        }
    } else if (g_cfgSmokeTrail == 1) {
        ConsoleVariableSetStringByName("cg_smoketrail", "0");
        ConfigWriteFormattedInteger("ClientGame", "smoketrail", 0);
    }
    if (!g_gameAutoSwitchChoice->selected) {
        if (g_cfgAutoSwitch == 0) {
            ConsoleVariableSetStringByName("cl_autoswitch", "1");
            ConfigWriteFormattedInteger("Client", "autoswitch", 1);
        }
    } else if (g_cfgAutoSwitch == 1) {
        ConsoleVariableSetStringByName("cl_autoswitch", "0");
        ConfigWriteFormattedInteger("Client", "autoswitch", 0);
    }
    g_pConfigIni->Save("Shine.ini");
}

void UILoadGameOptionsIntoControls() {
    g_cfgIdentityTarget = g_pConfigIni->GetInteger("Client", "identitytarget", 0);
    g_cfgNoMarks = g_pConfigIni->GetInteger("ClientGame", "nomarks", 0);
    g_cfgDrawFps = g_pConfigIni->GetInteger("Screen", "drawfps", 0);
    g_cfgAlwaysRun = g_pConfigIni->GetInteger("Client", "alwaysrun", 0);
    g_cfgBlood = g_pConfigIni->GetInteger("ClientGame", "blood", 0);
    g_cfgIconItems = g_pConfigIni->GetInteger("ClientGame", "iconitems", 0);
    g_cfgDrawGun = g_pConfigIni->GetInteger("View", "drawgun", 0);
    g_cfgCartridgeTime = g_pConfigIni->GetFloat("ClientGame", "cartridgeCaseTime", 0);
    g_cfgGibs = g_pConfigIni->GetInteger("ClientGame", "gibs", 0);
    g_cfgNoSplash = g_pConfigIni->GetInteger("ClientGame", "nosplash", 0);
    g_cfgNoShadows = g_pConfigIni->GetInteger("ClientGame", "noshadows", 0);
    g_cfgSmokeTrail = g_pConfigIni->GetInteger("ClientGame", "smoketrail", 0);
    g_cfgAutoSwitch = g_pConfigIni->GetInteger("Client", "autoswitch", 0);
    SelectChoice(g_gameIdentityTargetChoice, !g_cfgIdentityTarget);
    SelectChoice(g_gameMarksChoice, g_cfgNoMarks);
    SelectChoice(g_gameDrawFpsChoice, !g_cfgDrawFps);
    SelectChoice(g_gameAlwaysRunChoice, !g_cfgAlwaysRun);
    SelectChoice(g_gameBloodChoice, !g_cfgBlood);
    SelectChoice(g_gameIconItemsChoice, !g_cfgIconItems);
    SelectChoice(g_gameDrawGunChoice, !g_cfgDrawGun);
    if ((int)g_cfgCartridgeTime)
        SelectChoice(g_gameCartridgeTimeChoice, 0);
    else
        SelectChoice(g_gameCartridgeTimeChoice, 1);
    SelectChoice(g_gameGibsChoice, !g_cfgGibs);
    SelectChoice(g_gameSplashChoice, g_cfgNoSplash);
    SelectChoice(g_gameShadowsChoice, g_cfgNoShadows);
    SelectChoice(g_gameSmokeTrailChoice, !g_cfgSmokeTrail);
    SelectChoice(g_gameAutoSwitchChoice, !g_cfgAutoSwitch);
}

void UIApplyNetworkRatePreset(int preset) {
    int rate = 2500;
    switch (preset) {
    case 1: rate = 3000; break;
    case 2: rate = 4000; break;
    case 3: rate = 5000; break;
    case 4: rate = 25000; break;
    }
    ConsoleVariableSetFloatByName("rate", (float)rate);
}

void UISelectNetworkRatePreset() {
    int rate = (int)ConsoleVariableGetNumericValueByName("rate");
    if (rate <= 2500) {
        SelectChoice(g_rateChoice, 0);
    } else if (rate <= 3000) {
        SelectChoice(g_rateChoice, 1);
    } else if (rate <= 4000) {
        SelectChoice(g_rateChoice, 2);
    } else if (rate <= 5000) {
        SelectChoice(g_rateChoice, 3);
    } else {
        SelectChoice(g_rateChoice, 4);
    }
}

void ApplySelectedNetworkRatePresetCallback() {
    UIApplyNetworkRatePreset(g_rateChoice->selected);
}

void UIBuildNetworkOptionsWindow() {
    g_WinNetworkOptions = UIBuildWindowFromConfig("NetOptWnd");
    g_WinNetworkOptions->AddChild(UIBuildLabelFromConfig("NetRate"));
    g_rateChoice = UIBuildChoiceControlFromConfig("NetRateRB");
    g_rateChoice->Append("28,800");
    g_rateChoice->Append("33,600");
    g_rateChoice->Append("56K");
    g_rateChoice->Append("ISDN");
    g_rateChoice->Append("LAN/Cable/xDSL");
    g_WinNetworkOptions->AddChild(g_rateChoice);
    g_applyRate = new UIActionButton(Width(g_WinNetworkOptions) - g_leftInset,
        Height(g_WinNetworkOptions) - 51, g_okWidth, 21, g_localizer.Label(NameHandle("Ok", 0).index), 3);
    g_applyRate->onClick = ApplySelectedNetworkRatePresetCallback;
    g_WinNetworkOptions->AddChild(g_applyRate);
    g_WinNetworkOptions->AddChild(new UIActionButton(Width(g_WinNetworkOptions) - g_rightInset,
        Height(g_WinNetworkOptions) - 51, g_cancelWidth, 21, LocalizedLabel(NameHandle("Cancel", 0)), 3));
}

void UIBuildGameOptionsWindow() {
    g_pGameOptionsWindow = UIBuildWindowFromConfig("GameOptWnd");
    g_pGameOptionsWindow->AddChild(UIBuildLabelFromConfig("GOLIT"));
    g_gameIdentityTargetChoice = UIBuildChoiceControlFromConfig("GOITRB");
    g_pGameOptionsWindow->AddChild(g_gameIdentityTargetChoice);
    g_pGameOptionsWindow->AddChild(UIBuildLabelFromConfig("GOLMW"));
    g_gameMarksChoice = UIBuildChoiceControlFromConfig("GOMWRB");
    g_pGameOptionsWindow->AddChild(g_gameMarksChoice);
    g_pGameOptionsWindow->AddChild(UIBuildLabelFromConfig("GOLDF"));
    g_gameDrawFpsChoice = UIBuildChoiceControlFromConfig("GODFRB");
    g_pGameOptionsWindow->AddChild(g_gameDrawFpsChoice);
    g_pGameOptionsWindow->AddChild(UIBuildLabelFromConfig("GOLAR"));
    g_gameAlwaysRunChoice = UIBuildChoiceControlFromConfig("GOARRB");
    g_pGameOptionsWindow->AddChild(g_gameAlwaysRunChoice);
    g_pGameOptionsWindow->AddChild(UIBuildLabelFromConfig("GOLBC"));
    g_gameBloodChoice = UIBuildChoiceControlFromConfig("GOBCRRB");
    g_pGameOptionsWindow->AddChild(g_gameBloodChoice);
    g_pGameOptionsWindow->AddChild(UIBuildLabelFromConfig("GOSIC"));
    g_gameIconItemsChoice = UIBuildChoiceControlFromConfig("GOSIRB");
    g_pGameOptionsWindow->AddChild(g_gameIconItemsChoice);
    g_pGameOptionsWindow->AddChild(UIBuildLabelFromConfig("GOSIH"));
    g_gameDrawGunChoice = UIBuildChoiceControlFromConfig("GOSIRH");
    g_pGameOptionsWindow->AddChild(g_gameDrawGunChoice);
    g_pGameOptionsWindow->AddChild(UIBuildLabelFromConfig("GOSICar"));
    g_gameCartridgeTimeChoice = UIBuildChoiceControlFromConfig("GOSCarRB");
    g_pGameOptionsWindow->AddChild(g_gameCartridgeTimeChoice);
    g_pGameOptionsWindow->AddChild(UIBuildLabelFromConfig("GOSIGib"));
    g_gameGibsChoice = UIBuildChoiceControlFromConfig("GOSGibRB");
    g_pGameOptionsWindow->AddChild(g_gameGibsChoice);
    g_pGameOptionsWindow->AddChild(UIBuildLabelFromConfig("GOSISP"));
    g_gameSplashChoice = UIBuildChoiceControlFromConfig("GOSSPRB");
    g_pGameOptionsWindow->AddChild(g_gameSplashChoice);
    g_pGameOptionsWindow->AddChild(UIBuildLabelFromConfig("GOSISH"));
    g_gameShadowsChoice = UIBuildChoiceControlFromConfig("GOSSHRB");
    g_pGameOptionsWindow->AddChild(g_gameShadowsChoice);
    g_pGameOptionsWindow->AddChild(UIBuildLabelFromConfig("GO13L"));
    g_gameSmokeTrailChoice = UIBuildChoiceControlFromConfig("GO13RB");
    g_pGameOptionsWindow->AddChild(g_gameSmokeTrailChoice);
    g_pGameOptionsWindow->AddChild(UIBuildLabelFromConfig("GO14L"));
    g_gameAutoSwitchChoice = UIBuildChoiceControlFromConfig("GO14RB");
    g_pGameOptionsWindow->AddChild(g_gameAutoSwitchChoice);
    g_pGameOptionsWindow->AddChild(new UIActionButton(Width(g_pGameOptionsWindow) - g_rightInset,
        Height(g_pGameOptionsWindow) - 51, g_cancelWidth, 21, LocalizedLabel(NameHandle("Cancel", 0)), 3));
    g_applyGame = new UIActionButton(Width(g_pGameOptionsWindow) - g_leftInset,
        Height(g_pGameOptionsWindow) - 51, g_okWidth, 21, LocalizedLabel(NameHandle("Ok", 0)), 3);
    g_applyGame->onClick = UISaveGameOptionsSettings;
    g_pGameOptionsWindow->AddChild(g_applyGame);
}

void UILoadSkinDefinitions() {
    CConfigFile* skins = new CConfigFile("skins.ini", ';');
    int count = skins->GetInteger("TotalSkins", "Num", 0);
    for (int i = 0; i < count; ++i) {
        char section[256];
        BrowserSkin skin;
        sprintf(section, "Skin%i", i);
        strcpy(skin.model, skins->GetString(section, "Model", "None"));
        skin.color = skins->GetInteger(section, "Color", 0);
        strcpy(skin.effector, skins->GetString(section, "Effector", "None"));
        AppendEntry(g_skinDefinitions, skin);
    }
    delete skins;
}

void SavePlayerSetupSettings() {
    g_commandBuffer.CommandBufferAppendText(FormatSharedBuffer("name %s\n", g_playerName->text));
    OverwriteConfigSectionString("Client", "name", g_playerName->text);
    if (!(g_hudGameType & 128) || g_hudGameType == 2) {
        g_commandBuffer.CommandBufferAppendText(FormatSharedBuffer("color %d\n", Skin(g_selectedSkin).color));
        ConsoleVariableSetFloatByName("cl_color", (float)g_selectedSkin);
        ConfigWriteFormattedInteger("Client", "color", Skin(g_selectedSkin).color);
    }
    g_commandBuffer.CommandBufferAppendText(FormatSharedBuffer("cl_model %s\n", Skin(g_selectedSkin).model));
    OverwriteConfigSectionString("Client", "model", Skin(g_selectedSkin).model);
    g_commandBuffer.CommandBufferAppendText(FormatSharedBuffer("cl_crosshairetype %d\n", g_crosshairType));
    ConfigWriteFormattedInteger("Client", "crosshairetype", g_crosshairType);
    g_pConfigIni->Save("Shine.ini");
}

void UIUpdateSkinEffectorPreview(int index) {
    UIImageDescriptor image;
    image.x = 0;
    image.y = 0;
    image.width = 128;
    image.height = 128;
    sprintf(image.name, Skin(index).effector, index);
    image.SetColor(1);
    g_ImgPlayerSetupSkin->SetImage(&image);
}

void UIUpdateCrosshairPreview(int index) {
    if (!index) {
        g_ImgPlayerSetupColor->Hide();
        return;
    }
    g_ImgPlayerSetupColor->Show();
    UIImageDescriptor image;
    image.x = (g_crosshairType - 1) * 32;
    image.width = 32;
    image.height = 32;
    image.color[0] = 1;
    image.color[1] = 1;
    image.color[2] = 1;
    image.color[3] = 1;
    image.y = 0;
    strcpy(image.name, "InterCrosshairs");
    g_ImgPlayerSetupColor->SetImage(&image);
}

void UIOnCrosshairScrollbarChanged() {
    g_crosshairType = g_crosshairBar->GetValue();
    UIUpdateCrosshairPreview(g_crosshairType);
}

int UIFindConfiguredSkinIndex() {
    int result = 0;
    for (int i = 0; i < g_skinDefinitions.count; ++i) {
        if (!_stricmp(g_pConfigIni->GetString("Client", "model", g_szEmptyString), Skin(i).model) &&
            g_pConfigIni->GetInteger("Client", "color", -1) == Skin(i).color)
            result = i;
    }
    return result;
}

void UpdateSelectedSkinPreviewCallback() {
    g_selectedSkin = g_skinBar->GetValue();
    UIUpdateSkinEffectorPreview(g_selectedSkin);
}

void RefreshPlayerSetupSkinAndCrosshairCallback() {
    g_selectedSkin = UIFindConfiguredSkinIndex();
    UIUpdateSkinEffectorPreview(g_selectedSkin);
    g_crosshairType = g_pConfigIni->GetInteger("Client", "crosshairetype", 0);
    UIUpdateCrosshairPreview(g_crosshairType);
    g_crosshairBar->SetValue(g_crosshairType);
    g_skinBar->SetValue(g_selectedSkin);
}

void UIBuildPlayerSetupWindow() {
    UILoadSkinDefinitions();
    g_WinPlayerSetup = UIBuildWindowFromConfig("PlayerSetupWnd");
    g_WinPlayerSetup->AddChild(UIBuildLabelFromConfig("PSLPN"));
    g_playerName = UIBuildFramedTextEditFromConfig("PSEPN");
    g_playerName->SetText(g_pConfigIni->GetString("Client", "name", "Player"));
    g_WinPlayerSetup->AddChild(g_playerName);
    g_WinPlayerSetup->AddChild(UIBuildLabelFromConfig("PSLPS"));
    g_ImgPlayerSetupSkin = BuildUIImageControlFromConfig("PSSP");
    g_WinPlayerSetup->AddChild(g_ImgPlayerSetupSkin);
    g_skinBar = UIBuildWrappedTextScrollbarFromConfig("PSSS");
    g_skinBar->onChange = UpdateSelectedSkinPreviewCallback;
    g_skinBar->SetValue(UIFindConfiguredSkinIndex());
    g_skinBar->SetPageStep(1);
    g_WinPlayerSetup->AddChild(g_skinBar);
    g_selectedSkin = UIFindConfiguredSkinIndex();
    g_skinBar->SetRange(0, ((UIPointers&)g_skinDefinitions).Count() - 1);
    UIUpdateSkinEffectorPreview(g_selectedSkin);
    g_WinPlayerSetup->AddChild(UIBuildLabelFromConfig("PSLCP"));
    g_ImgPlayerSetupColor = BuildUIImageControlFromConfig("PSCP");
    g_crosshairBar = UIBuildWrappedTextScrollbarFromConfig("PSCS");
    g_crosshairBar->onChange = UIOnCrosshairScrollbarChanged;
    g_crosshairBar->SetPageStep(1);
    g_WinPlayerSetup->AddChild(g_crosshairBar);
    g_crosshairType = g_pConfigIni->GetInteger("Client", "crosshairetype", 0);
    g_crosshairBar->SetValue(g_crosshairType);
    UIUpdateCrosshairPreview(g_crosshairType);
    g_WinPlayerSetup->AddChild(g_ImgPlayerSetupColor);
    UIActionButton* cancel = new UIActionButton(Width(g_WinPlayerSetup) - g_rightInset,
        Height(g_WinPlayerSetup) - 51, g_cancelWidth, 21, LocalizedLabel(NameHandle("Cancel", 0)), 3);
    cancel->onClick = RefreshPlayerSetupSkinAndCrosshairCallback;
    g_WinPlayerSetup->AddChild(cancel);
    g_applyPlayer = new UIActionButton(Width(g_WinPlayerSetup) - g_leftInset,
        Height(g_WinPlayerSetup) - 51, g_okWidth, 21, LocalizedLabel(NameHandle("Ok", 0)), 3);
    g_applyPlayer->onClick = SavePlayerSetupSettings;
    g_WinPlayerSetup->AddChild(g_applyPlayer);
}

void OpenNetworkOptionsWindowCallback() {
    UISelectNetworkRatePreset();
    Menu().AddWindow(g_WinNetworkOptions, false);
}

void UIBuildSettingsMenu() {
    g_WinSettingsMenu = UIBuildWindowFromConfig("SetWnd");
    g_BtnSettingsControls = BuildUIMessageReceiverFromConfig("SBCont");
    g_WinSettingsMenu->AddChild(g_BtnSettingsControls);
    g_BtnSettingsControls->onClick = OpenControlsSettingsWindowCallback;
    g_BtnSettingsSound = BuildUIMessageReceiverFromConfig("SBSound");
    g_WinSettingsMenu->AddChild(g_BtnSettingsSound);
    g_BtnSettingsSound->onClick = OpenSoundSettingsWindowCallback;
    g_BtnSettingsDisplay = BuildUIMessageReceiverFromConfig("SBDisp");
    g_WinSettingsMenu->AddChild(g_BtnSettingsDisplay);
    g_BtnSettingsDisplay->onClick = OpenVideoSettingsWindowCallback;
    g_BtnSettingsGameOpt = BuildUIMessageReceiverFromConfig("SBGameOpt");
    g_WinSettingsMenu->AddChild(g_BtnSettingsGameOpt);
    g_BtnSettingsGameOpt->onClick = OpenGameOptionsWindowCallback;
    g_BtnSettingsPlayer = BuildUIMessageReceiverFromConfig("SBPlSet");
    g_WinSettingsMenu->AddChild(g_BtnSettingsPlayer);
    g_BtnSettingsPlayer->onClick = OpenPlayerSetupWindowCallback;
    g_BtnSettingsNetwork = BuildUIMessageReceiverFromConfig("NetworkSetup");
    g_WinSettingsMenu->AddChild(g_BtnSettingsNetwork);
    g_BtnSettingsNetwork->onClick = OpenNetworkOptionsWindowCallback;
    g_BtnSettingsCgsb = BuildUIMessageReceiverFromConfig("CGSB");
    g_BtnSettingsCgsb->onClick = UIOpenCalibrationWindow;
    if (System()->mouse->GetStatus() == 3) {
        g_WinSettingsMenu->AddChild(g_BtnSettingsCgsb);
        g_BtnSettingsCgsb->Show();
        g_WinSettingsMenu->SetSize(Width(g_WinSettingsMenu),
            Height(g_WinSettingsMenu) + Height(g_BtnSettingsCgsb));
    }
    g_WinSettingsMenu->AddChild(new UIActionButton(Width(g_WinSettingsMenu) - g_rightInset,
        Height(g_WinSettingsMenu) - 51, g_okWidth, 21, LocalizedLabel(NameHandle("Ok", 0)), 3));
}
