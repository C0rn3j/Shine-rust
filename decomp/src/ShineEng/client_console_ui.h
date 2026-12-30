#ifndef SHINE_ENGINE_CLIENT_CONSOLE_UI_H
#define SHINE_ENGINE_CLIENT_CONSOLE_UI_H

#include "ui_credits.h"
#include "commands.h"
#include "system_win32.h"
#include "input_direct.h"
#include "sound_dispatch.h"

extern "C" {
__declspec(dllimport) char* __cdecl _strtime(char*);
void __cdecl ConsoleVariableSetFloatByName(char*, float);
}

inline void* UIControl::operator new(unsigned size) {
    void* memory = g_pMemoryAllocator->Allocate(size, (unsigned)"new CMessageReceiver");
    memset(memory, 0, size);
    return memory;
}

// Menu labels reserve 0x178 bytes, including one word beyond the known layout.
inline void* UILabel::operator new(unsigned size) {
    return UIControl::operator new(size == sizeof(UILabel) ? 0x178 : size);
}

struct UIWrappedBar;
struct UIWrappedTextList : UIChild {
    UIWrappedTextList(int x, int y, int width, int height);
    virtual ~UIWrappedTextList();
    virtual void Draw();
    virtual void SetSize(int width, int height);
    virtual void Attached();
    virtual void Detached();
    virtual void Update();
    virtual void Append(const char* text);
    void SetStart(int index);
    void AppendLines(int index);
    void Rebuild();
    void UpdateRange();
    void Clear();
    UIStrings lines, sources;
    int first, end, visibleRows, lineHeight;
    UIWrappedBar* bar;
    UIImageDescriptor border, background;
};
typedef char CheckWrappedList[sizeof(UIWrappedTextList) == 0x220 ? 1 : -1];

struct UIMessageColor {
    float r, g, b, a;
};
bool UIBuildModalMessageDialog(int, int, const char*, const char*, void (*)(), bool, bool,
                               UIMessageColor, bool);
struct MenuLocalizedText {
    int fields00[3];
    const char* text;
};

static inline UIFontContainer& Menu() {
    return static_cast<UIFontContainer&>(g_uiComposite.first);
}

extern ClientRuntime g_clientRuntime;
extern int g_eKey_dest;
extern ShineArray g_inputKeyBindings;
extern float g_uiPointerScale;
extern UIWindow *g_pConsole_window, *g_pUiWinControls, *g_pUiWinInGameMenu;
extern UIWindow *g_WinSettingsMenu, *g_pControlsSettingsWindow;
extern UIWindow *g_pVideoSettingsWindow, *g_pRendererOptionsWindow, *g_pGameOptionsWindow;
extern UIWindow *g_WinPlayerSetup, *g_pUiWinCalibration, *g_axisWindow, *g_modalDialog;
extern UIWindow *g_missionWindow, *g_pMultiplayerBrowserWindow;
extern UIWrappedTextList* g_consoleOutput;
extern UIFramedTextEdit* g_consoleInput;
extern UITextList* g_consoleMatches;
extern UIHorizontalBar *g_mouseSensitivity, *g_menuSensitivity, *g_gammaBar, *g_viewBar;
extern UIHorizontalBar *g_soundSlider, *g_musicSlider;
extern UILabel *g_mouseValue, *g_menuValue, *g_LabelVideoBrightness, *g_LabelVideoDetailActive;
extern UILabel *g_soundVolume, *g_musicVolume;
extern UILabel *g_menuClock, *g_menuEditLabel, *g_mouseCaption, *g_menuCaption, *g_controlsDescription;
extern UICheckBox *g_invertMouse, *g_filterMouse;
extern UIChoiceControl *g_soundDriver, *g_soundQuality, *g_inputChoice;
extern int g_previousBackend, g_previousSoundQuality, g_previousInput;
extern int g_currentMission, g_lastMission, g_uiCalibrationCount;
extern bool g_secondaryAxis, g_uiCalibrating;
extern UIImageControl* g_uiCalibrationTarget;
extern UILabel *g_uiCalibrationLabel, *g_primaryAxisLabel, *g_secondaryAxisLabel;
extern UIFramedButton *g_primaryAxisButton, *g_secondaryAxisButton, *g_axisCancel, *g_axisConfirm;
extern UIFramedButton* g_menuConsoleButton;
extern UIMultiColumnList* g_localList;
extern char* g_settingKeys[512];
extern int g_settingKeyCount;

void ConfigWriteConsoleVariableString(const char*, const char*, const char*);
void VideoSettingsRefreshRendererControls();
void UILoadRendererOptionsIntoControls();
void UILoadGameOptionsIntoControls();
void UIRefreshPlayerSetupPreviews();
void UIServerBrowserSelectLocalTab();
void UIRefreshSinglePlayerMissionSelection();
void UIServerBrowserConnectLocalEntry(int);
void UpdateConsoleWindowChildLayout();
void UIConsoleHandleCompletionAndHistory(int);
void UIUpdateCalibrationLabels();
void CloseModalMessageDialogCallback();

static inline void SelectChoice(UIChoiceControl* control, int i) {
    if (i < control->count)
        control->selected = i;
}
static inline int Width(UIControl* control) { return control->bounds.width; }
static inline int Height(UIControl* control) { return control->bounds.height; }
static inline int Selection(UIChoiceControl* control) { return control->selected; }

static inline CSystemServiceBase* Mouse() {
    return static_cast<CSystemInterface*>(g_pEngineHost)->mouse;
}

struct CalibrationDevice : CDirectInputLightGunDevice {
    void CalibrationEvent(bool secondary, int event);
};


extern UIKeyBindingControl *g_bindingP1, *g_bindingP2, *g_bindingP3, *g_bindingP4;
extern UIKeyBindingControl *g_bindingP5, *g_bindingP6, *g_bindingP7, *g_bindingP8;
extern UIKeyBindingControl *g_bindingP9, *g_bindingP10, *g_bindingP11, *g_bindingP12;
extern UIKeyBindingControl *g_bindingP13, *g_bindingP14, *g_bindingP15, *g_bindingP16;
extern UIKeyBindingControl *g_bindingP17, *g_bindingP18, *g_bindingP19, *g_bindingP20;
extern UIKeyBindingControl *g_bindingP29, *g_bindingP30, *g_bindingP31, *g_bindingP32;
extern UIKeyBindingControl *g_bindingP33, *g_bindingP34, *g_bindingP35, *g_bindingP36;
extern UIKeyBindingControl *g_bindingP37, *g_bindingP38, *g_bindingP39, *g_bindingP40;
extern UIKeyBindingControl *g_bindingP41, *g_bindingP42, *g_bindingP43, *g_bindingP44;
extern UIKeyBindingControl *g_bindingP45, *g_bindingP46, *g_bindingP47, *g_bindingP48;
extern UILabel *g_taunt1, *g_taunt2, *g_taunt3, *g_taunt4, *g_taunt5;
extern UIFramedTextEdit *g_taunt6, *g_taunt7, *g_taunt8, *g_taunt9;
extern UIFramedTextEdit *g_taunt10;

#include "network_schedule.h"
#include "console_variables.h"
#include "rules_profile.h"
#include "app_win32.h"

extern "C" {
extern NetworkCvar g_cvar_sv_GameType, g_cvar_sv_RuleTask, g_cvar_sv_RuleProfile;
extern NetworkCvar g_cvar_net_publishmystatus, g_cvar_Skill;
extern WinsockLanDriver* g_lanDrivers[];
void __cdecl NetworkStartServerDiscoveryCommand();
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl _strcmpi(const char*, const char*) throw();
__declspec(dllimport) char* __cdecl strtok(char*, const char*);
}
extern CNet g_networkMessages, g_net;
extern CServer g_server;
extern EngineObjectTable g_objectTable;
extern char g_mouseDriverName[];
extern UIChoiceControl* g_missionLevel;
extern UILabel *g_missionName, *g_missionBrief, *g_LabelMpBrowserStatus;
extern UIImageControl *g_missionPreview, *g_ImgMpJoinMap;
extern UIFramedButton *g_prevMission, *g_nextMission, *g_startMission;
extern UIFramedTextEdit *g_hostName, *g_hostPort, *g_clientDemoName;
extern UICheckBox* g_ChkMpWriteDemo;
extern int g_missionCount;
UIFramedButton* BuildUIMessageReceiverControlType1(const char*);
UIKeyBindingControl* UIBuildKeyBindingControlFromConfig(const char*);
UIFramedTextEdit* UIBuildFramedTextEditFromConfig(const char*);

// Same view as ui_server_browser.cpp. The script area holds both the
// 50-byte RunName and the 255-byte Desc string read from bots.ini.
struct BrowserBot {
    char description[50], script[305], portrait[20], skill[3][100];
};
typedef char CheckBrowserBot[sizeof(BrowserBot) == 675 ? 1 : -1];
extern BrowserBot g_botDescriptions[];
extern int g_totalBots;

extern CommandEntry* g_commandPrefixMatch;
extern "C" {
extern NetworkCvar* g_lastCvarMatch;
char* __cdecl ConsoleVariableFindNextPrefixMatch(char*);
void __cdecl UIConsoleAppendFormattedText(UiComposite*, const char*, ...);
}
extern ShineArray g_uiArray1029c670, g_uiArray1029c680;
extern char g_lastCompletionText[256];
extern int g_historyPosition;

struct ConsoleStrings : UIStrings {
    void Reset() {
        if (data) {
            g_pMemoryAllocator->Free(data);
            data = 0;
        }
        count = capacity = 0;
    }
    void Grow() {
        void* old = data;
        unsigned size = capacity * sizeof(char*);
        data = g_pMemoryAllocator->Reallocate(old, size, (unsigned)"TArray");
    }
    void Push(char* text) {
        int i = count++;
        if (count > capacity) {
            capacity = count + (count >> 2) + 32;
            Grow();
        }
        (*this)[i] = text;
    }
};

static inline ConsoleStrings& MatchList() {
    return static_cast<ConsoleStrings&>(g_uiArray1029c680);
}

extern UIBinding g_layoutBindings[];
extern UIFramedButton *g_tabMouse, *g_tabWeapons, *g_tabMisc, *g_tabTaunts, *g_tabAdvanced;
extern UIFramedButton* g_controlsApply;
extern UIActionButton* g_returnToMenu;
void AppendDisconnectCommandOnClick();

static inline void CheckOption(UICheckBox* box) {
    if (box->checked != true) {
        box->checked = true;
        if (box->onChange)
            box->onChange();
    }
}

struct BrowserLocalizer {
    MenuLocalizedText* Lookup(int index);
    __forceinline const char* Label(int index) {
        MenuLocalizedText* entry = Lookup(index);
        return entry ? entry->text : ((char**)NameTable::entries.data)[index] + 12;
    }
};
extern "C" BrowserLocalizer g_localizer;
static inline const char* LookupDifficulty(const NameHandle& name) {
    return g_localizer.Label(name.index);
}
static inline void SetAutoSize(UILabel* label, bool enabled) {
    label->autoSize = enabled;
    label->Rebuild();
}
static inline void SetAlignment(UILabel* label, int alignment) {
    label->alignment = alignment;
    label->Rebuild();
}
static inline const char* LookupLabel(NameHandle name) {
    MenuLocalizedText* entry = g_localizer.Lookup(name.index);
    return entry ? entry->text : name.Text();
}
static inline const char* ButtonLabel(NameHandle name) {
    MenuLocalizedText* entry = g_localizer.Lookup(name.index);
    if (entry)
        return entry->text;
    return name.Text();
}

// The frame constructor takes a snapshot of each extent before converting it
// to pixels. The two background images also sample the display independently.
struct UIExtent {
    float value;
    UIExtent(float v) : value(v) {}
};
struct ScreenSize {
    float width, height;
    ScreenSize() : width(g_uiWidth), height(g_uiHeight) {}
};
static inline float GetWidthOfScreen() {
    const ScreenSize& size = ScreenSize();
    return size.width;
}
static inline float GetHeightOfScreen() {
    const ScreenSize& size = ScreenSize();
    return size.height;
}
static inline void SetFrameSize(UIWindow* window, int width, int height, int margin) {
    window->SetSize(width + margin, height + margin);
}


#include "factories/entity.h"
#include "server_movement.h"
#include "path_host.h"
#include "resource_file.h"

struct CommandFindData {
    unsigned attributes;
    long created, accessed, written;
    unsigned size;
    char name[260];
};
extern "C" {
__declspec(dllimport) long __cdecl _findfirst(const char*, CommandFindData*);
__declspec(dllimport) int __cdecl _findnext(long, CommandFindData*);
__declspec(dllimport) int __cdecl fseek(_iobuf*, long, int);
__declspec(dllimport) long __cdecl ftell(_iobuf*);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
char* __cdecl strcat(char*, const char*);
void __cdecl PathCopyWithBackslashes(char*, const char*);
CEntity* __cdecl ServerAllocateGenericIndexedObject();
extern float* g_entityFreeTimes;
extern float g_flServer_game_time;
extern int g_allowMapCvarOverrides;
extern int (__cdecl* g_pfnLittle_long)(int);
}
extern char g_mapsPath[];
extern char* g_menuMapPatterns[];
extern ShineArray g_newServerMapNames;
extern UITextList* g_mapList;
void UIUpdateServerMapPreview();

#endif
