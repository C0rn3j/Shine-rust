#include "ui_credits.h"
#include "cycle_timer.h"
#include "commands.h"

inline void* UIControl::operator new(unsigned size) {
    void* memory = g_pMemoryAllocator->Allocate(size, (unsigned)"new CMessageReceiver");
    memset(memory, 0, size);
    return memory;
}

static inline UIComponentContainer& MainContainer() {
    return (UIComponentContainer&)g_uiComposite.first;
}

// Both menu builders request 0x178 bytes for a label. Only 0x174 bytes of
// the label layout have been identified.
inline void* UILabel::operator new(unsigned size) {
    return UIControl::operator new(size == sizeof(UILabel) ? 0x178 : size);
}

static inline UIColor4 Black(float alpha) {
    return UIColor4(0, 0, 0, alpha);
}

static inline int WindowWidth(UIWindow* window) { return window->bounds.width; }
static inline int WindowHeight(UIWindow* window) { return window->bounds.height; }
static inline int ControlY(UIControl* control) { return control->bounds.y; }
static inline void SetFixedSize(UILabel* label) {
    label->autoSize = false;
    label->Rebuild();
}

static inline void SetChecked(UIToggle* toggle, bool checked) {
    if (toggle->checked != checked) {
        toggle->checked = checked;
        if (toggle->onChange)
            toggle->onChange();
    }
}

static inline void SetCreditLabels() {
    UIStrings& strings = (UIStrings&)g_creditsStrings;
    g_creditName->SetText(strings[3 * g_creditIndex]);
    g_creditName->SetPosition((WindowWidth(g_pUiWinCredits) -
        MainContainer().TextWidth(strings[3 * g_creditIndex])) / 2, ControlY(g_creditName));
    g_creditJob1->SetText(strings[3 * g_creditIndex + 1]);
    g_creditJob1->SetPosition((WindowWidth(g_pUiWinCredits) -
        MainContainer().TextWidth(strings[3 * g_creditIndex + 1])) / 2, ControlY(g_creditJob1));
    g_creditJob2->SetText(strings[3 * g_creditIndex + 2]);
    g_creditJob2->SetPosition((WindowWidth(g_pUiWinCredits) -
        MainContainer().TextWidth(strings[3 * g_creditIndex + 2])) / 2, ControlY(g_creditJob2));
}

void UIUpdateCreditsFadeAndEntry() {
    unsigned lo, hi;
    SHINE_READ_COUNTER(lo, hi)
    float now = (float)SHINE_COUNTER_SECONDS(lo, hi);
    if (g_creditTime == 0)
        g_creditTime = now;
    if (now - g_creditTime > 0.1f) {
        if (g_creditFadeOut)
            g_creditAlpha = (20.0 - g_creditStep) * 0.05;
        else
            g_creditAlpha = g_creditStep * 0.05;
        g_creditName->SetColor(Black(g_creditAlpha));
        g_creditJob1->SetColor(Black(g_creditAlpha));
        g_creditJob2->SetColor(Black(g_creditAlpha));
        if (++g_creditStep > 20) {
            g_creditStep = 0;
            if (g_creditFadeOut) {
                if (++g_creditIndex >= g_creditCount)
                    g_creditIndex = 0;
                g_creditFadeOut = 0;
                SetCreditLabels();
            } else
                g_creditFadeOut = 1;
        }
        g_creditTime = now;
    }
}

void OpenCreditsWindowCallback() {
    g_creditIndex = 0;
    MainContainer().AddWindow(g_pUiWinCredits, false);
}

static inline void* ResizeArray(void* data, unsigned size) {
    return g_pMemoryAllocator->Reallocate(data, size, (unsigned)"TArray");
}

struct TransparentBlack : UIColor4 {
    TransparentBlack() { r = g = b = a = 0; }
};

void UIBuildCreditsWindow() {
    CConfigFile* credits = new CConfigFile("credits.ini", ';');
    g_pUiWinCredits = UIBuildWindowFromConfig("AboutWnd");
    g_creditCount = credits->GetInteger("Total", "Nums", 0);
    UIStrings& strings = (UIStrings&)g_creditsStrings;
    strings.capacity = g_creditCount * 3;
    strings.data = ResizeArray(strings.data, strings.capacity * sizeof(char*));
    char section[10];
    for (int i = 0; i < g_creditCount; ++i) {
        sprintf(section, "%i", i);
        const char* text = credits->GetString(section, "Name", "John Doe");
        strings.Append(AllocateAviObject(strlen(text) + 1));
        strcpy(strings[i * 3], text);
        text = credits->GetString(section, "J1", "Something");
        strings.Append(AllocateAviObject(strlen(text) + 1));
        strcpy(strings[i * 3 + 1], text);
        text = credits->GetString(section, "J2", "Sometimes");
        strings.Append(AllocateAviObject(strlen(text) + 1));
        strcpy(strings[i * 3 + 2], text);
    }
    g_creditName = UIBuildLabelFromConfig("ABF");
    g_creditName->onDraw = UIUpdateCreditsFadeAndEntry;
    g_creditName->font = 3;
    g_pUiWinCredits->AddChild(g_creditName);
    g_creditJob1 = UIBuildLabelFromConfig("ABW1");
    g_pUiWinCredits->AddChild(g_creditJob1);
    g_creditJob2 = UIBuildLabelFromConfig("ABW2");
    g_pUiWinCredits->AddChild(g_creditJob2);
    SetCreditLabels();
    g_creditName->SetColor(TransparentBlack());
    g_creditJob1->SetColor(TransparentBlack());
    g_creditJob2->SetColor(TransparentBlack());
    g_pUiWinCredits->AddChild(new UIActionButton(
        WindowWidth(g_pUiWinCredits) - g_quitInset, WindowHeight(g_pUiWinCredits) - 51,
        g_quitWidth, 21, Localized(NameHandle("Quit", 0)), 3));
    delete credits;
}

extern UIWindow* g_pUiWinMainMenu;
extern UILabel *g_menuClock, *g_menuEditLabel;
extern UIFramedButton *g_mainSingle, *g_mainMulti, *g_mainSettings, *g_mainUsers;
extern UIFramedButton *g_mainDemos, *g_mainIntro, *g_mainQuit;
void UpdateMainMenuClockLabel();
void SyncMainMenuTextEditToLabelCallback();
void OpenSinglePlayerMissionWindowCallback();
void OpenLocalServerBrowserCallback();
void OpenSettingsMenuWindowCallback();
void OpenDemoBrowserWindowCallback();
void PlayIntroCommandCallback();
void UIShowQuitConfirmation();

void UIBuildMainMenu() {
    g_uiDesktop = new UIDesktopWindow;
    g_pUiWinMainMenu = UIBuildWindowFromConfig("MainWnd");
    g_pUiWinMainMenu->SetStyle(1);
    g_menuClock = new UILabel(WindowWidth(g_uiDesktop) - 60, WindowHeight(g_uiDesktop) - 20,
                              g_szEmptyString, Black(1), true);
    g_menuClock->font = 3;
    g_menuClock->SetColor(UIColor4(1, 1, 1, 1));
    g_menuClock->onDraw = UpdateMainMenuClockLabel;
    g_uiDesktop->AddChild(g_menuClock);
    g_menuEditLabel = new UILabel(WindowWidth(g_uiDesktop) - 100, WindowHeight(g_uiDesktop) - 20,
                                  g_szEmptyString, Black(1), true);
    g_menuEditLabel->font = 3;
    g_menuEditLabel->SetColor(UIColor4(1, 1, 1, 1));
    g_menuEditLabel->onDraw = SyncMainMenuTextEditToLabelCallback;
    g_uiDesktop->AddChild(g_menuEditLabel);
    MainContainer().AddWindow(g_uiDesktop, false);
    g_uiDesktop->SetString64c("DWB");
    MainContainer().AddWindow(g_pUiWinMainMenu, false);
    g_mainSingle = BuildUIMessageReceiverFromConfig("MBSingle");
    g_pUiWinMainMenu->AddChild(g_mainSingle);
    g_mainSingle->onClick = OpenSinglePlayerMissionWindowCallback;
    g_mainMulti = BuildUIMessageReceiverFromConfig("MBMulti");
    g_pUiWinMainMenu->AddChild(g_mainMulti);
    g_mainMulti->onClick = OpenLocalServerBrowserCallback;
    g_mainSettings = BuildUIMessageReceiverFromConfig("MBSET");
    g_pUiWinMainMenu->AddChild(g_mainSettings);
    g_mainSettings->onClick = OpenSettingsMenuWindowCallback;
    g_mainUsers = BuildUIMessageReceiverFromConfig("MBUsers");
    g_pUiWinMainMenu->AddChild(g_mainUsers);
    g_mainUsers->onClick = OpenCreditsWindowCallback;
    g_mainDemos = BuildUIMessageReceiverFromConfig("MBDemos");
    if (!strcmp(g_mainDemos->text, "None"))
        delete g_mainDemos;
    else {
        g_pUiWinMainMenu->AddChild(g_mainDemos);
        g_mainDemos->onClick = OpenDemoBrowserWindowCallback;
    }
    g_mainIntro = BuildUIMessageReceiverFromConfig("MBIntro");
    if (!strcmp(g_mainIntro->text, "None"))
        delete g_mainIntro;
    else {
        g_pUiWinMainMenu->AddChild(g_mainIntro);
        g_mainIntro->onClick = PlayIntroCommandCallback;
    }
    g_mainQuit = BuildUIMessageReceiverFromConfig("MBQuit");
    g_pUiWinMainMenu->AddChild(g_mainQuit);
    g_mainQuit->onClick = UIShowQuitConfirmation;
}

extern int g_crosshairType, g_selectedSkin;
void UIUpdateCrosshairPreview(int);
void UIUpdateSkinEffectorPreview(int);

void UIRefreshPlayerSetupPreviews() {
    UIUpdateCrosshairPreview(g_crosshairType);
    UIUpdateSkinEffectorPreview(g_selectedSkin);
}

extern UIActionButton* g_soundApply;
extern UIChoiceControl *g_soundDriver, *g_soundQuality;
extern UILabel *g_soundVolume, *g_musicVolume;
extern UIHorizontalBar *g_soundSlider, *g_musicSlider;
void ApplySoundSettingsAndCloseCallback();
void UIEffectsVolumeSliderChanged();
void UICdVolumeSliderChanged();

void UIBuildSoundOptionsWindow() {
    g_pUiWinSoundOptions = UIBuildWindowFromConfig("SWindow");
    g_pUiWinSoundOptions->AddChild(UIBuildLabelFromConfig("SLDriver"));
    g_pUiWinSoundOptions->AddChild(UIBuildLabelFromConfig("SLVolume"));
    g_pUiWinSoundOptions->AddChild(UIBuildLabelFromConfig("SLMVolume"));
    g_pUiWinSoundOptions->AddChild(UIBuildLabelFromConfig("SLSFXQ"));
    g_soundApply = new UIActionButton(
        WindowWidth(g_pUiWinSoundOptions) - g_leftInset, WindowHeight(g_pUiWinSoundOptions) - 51,
        g_okWidth, 21, Localized(NameHandle("OK", 0)), 3);
    g_soundApply->onClick = ApplySoundSettingsAndCloseCallback;
    g_pUiWinSoundOptions->AddChild(g_soundApply);
    g_pUiWinSoundOptions->AddChild(new UIActionButton(
        WindowWidth(g_pUiWinSoundOptions) - g_rightInset, WindowHeight(g_pUiWinSoundOptions) - 51,
        g_cancelWidth, 21, Localized(NameHandle("Cancel", 0)), 3));
    g_soundDriver = UIBuildChoiceControlFromConfig("SRB");
    g_soundDriver->Append("No Sound");
    g_soundDriver->Append("WaveMapper");
    g_soundDriver->Append("A3D");
    g_soundDriver->Append("DirectSound");
    g_soundDriver->Append("DirectSound3D");
    g_soundDriver->Append("EAX");
    g_pUiWinSoundOptions->AddChild(g_soundDriver);
    g_soundVolume = UIBuildLabelFromConfig("SLVData");
    g_soundVolume->SetText(ConsoleVariableGetStringByName("s_sfxvolume"));
    g_pUiWinSoundOptions->AddChild(g_soundVolume);
    g_soundSlider = UIBuildWrappedTextScrollbarFromConfig("SVolume");
    g_soundSlider->SetValue((int)(ConsoleVariableGetNumericValueByName("s_sfxvolume") * 100));
    g_soundSlider->SetPageStep(10);
    UIEffectsVolumeSliderChanged();
    g_soundSlider->onChange = UIEffectsVolumeSliderChanged;
    g_pUiWinSoundOptions->AddChild(g_soundSlider);
    g_musicVolume = UIBuildLabelFromConfig("SMLVData");
    g_pUiWinSoundOptions->AddChild(g_musicVolume);
    g_musicSlider = UIBuildWrappedTextScrollbarFromConfig("SMVolume");
    g_musicSlider->SetValue((int)(ConsoleVariableGetNumericValueByName("s_cdvolume") * 100));
    g_musicSlider->SetPageStep(10);
    UICdVolumeSliderChanged();
    g_musicSlider->onChange = UICdVolumeSliderChanged;
    g_pUiWinSoundOptions->AddChild(g_musicSlider);
    g_soundQuality = UIBuildChoiceControlFromConfig("SMSQ");
    g_soundQuality->Append(Localized(NameHandle("VSmall", 0)));
    g_soundQuality->Append(Localized(NameHandle("VMed", 0)));
    g_soundQuality->Append(Localized(NameHandle("VHigh", 0)));
    g_pUiWinSoundOptions->AddChild(g_soundQuality);
}

void UIBuildMapRulesWindow() {
    g_pUiWinMapRules = UIBuildWindowFromConfig("MRWindow");
    g_mapRulesLabel = UIBuildLabelFromConfig("MRMRL");
    SetFixedSize(g_mapRulesLabel);
    g_pUiWinMapRules->AddChild(g_mapRulesLabel);
    g_pUiImgMapRulesMap = BuildUIImageControlFromConfig("MRMRP");
    g_pUiWinMapRules->AddChild(g_pUiImgMapRulesMap);
    g_pUiWinMapRules->AddChild(new UIActionButton(
        WindowWidth(g_pUiWinMapRules) - g_rightInset, WindowHeight(g_pUiWinMapRules) - 51,
        g_okWidth, 21, Localized(NameHandle("OK", 0)), 3));
}

void UIWriteWelcomeWindowPreference() {
    ConfigWriteFormattedInteger("Player", "WelcomeWin", g_welcomeCheck->checked);
    g_pConfigIni->Save("Shine.ini");
}

void UIBuildWelcomeWindow() {
    g_pUiWinWelcome = UIBuildWindowFromConfig("WelWindow");
    g_pUiWinWelcome->AddChild(UIBuildLabelFromConfig("WelWel"));
    UILabel* label = UIBuildLabelFromConfig("WelText1");
    label->autoSize = false;
    label->Rebuild();
    label->alignment = 1;
    label->Rebuild();
    g_pUiWinWelcome->AddChild(label);
    label = UIBuildLabelFromConfig("WelText2");
    label->autoSize = false;
    label->Rebuild();
    label->alignment = 1;
    label->Rebuild();
    g_pUiWinWelcome->AddChild(label);
    g_welcomeCheck = BuildUIEditOrLabelControlFromConfig("WWCB");
    g_welcomeCheck->onChange = UIWriteWelcomeWindowPreference;
    g_pUiWinWelcome->AddChild(g_welcomeCheck);
    SetChecked(g_welcomeCheck, g_pConfigIni->GetInteger("Player", "WelcomeWin", 1) != 0);
    g_pUiWinWelcome->AddChild(new UIActionButton(
        WindowWidth(g_pUiWinWelcome) - g_rightInset, WindowHeight(g_pUiWinWelcome) - 51,
        g_okWidth, 21, Localized(NameHandle("OK", 0)), 3));
}

struct MenuLocalizedText {
    int fields00[3];
    const char* text;
};

// These callers pass the localizer in ECX to 10024fd0.
struct BrowserLocalizer {
    MenuLocalizedText* Lookup(int index);
    __forceinline const char* Label(int index) {
        MenuLocalizedText* entry = Lookup(index);
        return entry ? entry->text : ((char**)NameTable::entries.data)[index] + 12;
    }
};
extern "C" BrowserLocalizer g_localizer;

extern UILabel *g_messageTitle, *g_message1, *g_message2, *g_message3, *g_message4;

void UIInitializePlayerMessageDisplay() {
    g_uiMessageWindow = new UIFrameWindow(-2, -22, 2000, 2000, g_szEmptyString, true);
    g_messageTitle = new UILabel(100, 100, g_localizer.Label(NameHandle("PMess", 0).index),
                                 UIColor4(1, 1, 1, 1), true);
    g_messageTitle->font = 3;
    g_uiMessageWindow->AddChild(g_messageTitle);
    g_message1 = new UILabel(100, 100, g_localizer.Label(NameHandle("PMess1", 0).index),
                             UIColor4(1, 1, 1, 1), true);
    g_message1->font = 3;
    g_uiMessageWindow->AddChild(g_message1);
    g_message2 = new UILabel(100, 100, g_localizer.Label(NameHandle("PMess2", 0).index),
                             UIColor4(1, 1, 1, 1), true);
    g_message2->font = 3;
    g_uiMessageWindow->AddChild(g_message2);
    g_message3 = new UILabel(100, 100, g_localizer.Label(NameHandle("PMess3", 0).index),
                             UIColor4(1, 1, 1, 1), true);
    g_message3->font = 3;
    g_uiMessageWindow->AddChild(g_message3);
    g_message4 = new UILabel(100, 100, g_localizer.Label(NameHandle("PMess4", 0).index),
                             UIColor4(1, 1, 1, 1), true);
    g_message4->font = 3;
    g_uiMessageWindow->AddChild(g_message4);
}

void UIBuildConsoleWindow();
void UILoadBotDefinitions();
void UIBuildInGameMenuWindow();
void UIBuildControlsSettingsWindow();
void UIBuildSettingsMenu();
extern "C" void SPI_jnmInit();
void UIBuildRendererOptionsWindow();
void VideoSettingsCreateMenu();
void UIBuildSinglePlayerMissionWindow();
void UIBuildMultiplayerBrowserWindow();
void UIBuildGameOptionsWindow();
void UIBuildPlayerSetupWindow();
void UIBuildControlsWindow();
void UIBuildCalibrationWindows();
void UIBuildServerHostWindow();
void UIBuildNewServerWindow();
void UIBuildAddBotWindow();
void UIBuildNetworkOptionsWindow();
void UIBuildDemoWindow();
void OpenConsoleAndGenerateFontOffsetsCallback();
extern "C" int firstMenu;
extern UIFramedButton* g_menuConsoleButton;

static inline float ScreenHeight() { return g_uiHeight; }

void UiComposite::UIInitializeMenuSystem() {
    field45c = 1;
    pointerY = pointerX = 0;
    firstMenu = 1;
    g_uiLayout = new CConfigFile("Interface.ini", ';');
    g_cancelWidth = g_uiLayout->GetInteger("Standart", "CS", 60);
    g_okWidth = g_uiLayout->GetInteger("Standart", "OS", 60);
    g_rightInset = g_uiLayout->GetInteger("Standart", "CO", 71);
    g_leftInset = g_uiLayout->GetInteger("Standart", "OO", 141);
    g_quitWidth = g_uiLayout->GetInteger("Standart", "QS", 60);
    g_quitInset = g_uiLayout->GetInteger("Standart", "QO", 71);
    ((UIComponentContainer&)first).ResetCursor();
    ((UIComponentContainer&)first).LoadLanguage();
    ((UIComponentContainer&)second).ResetCursor();
    ((UIComponentContainer&)second).LoadLanguage();
    g_menuConsoleButton = 0;
    UIBuildConsoleWindow();
    UILoadBotDefinitions();
    UIBuildInGameMenuWindow();
    UIBuildMainMenu();
    UIBuildControlsSettingsWindow();
    UIBuildSettingsMenu();
    SPI_jnmInit();
    UIBuildRendererOptionsWindow();
    VideoSettingsCreateMenu();
    UIBuildSinglePlayerMissionWindow();
    UIBuildMultiplayerBrowserWindow();
    UIBuildSoundOptionsWindow();
    UIBuildGameOptionsWindow();
    UIBuildPlayerSetupWindow();
    UIBuildControlsWindow();
    UIBuildCalibrationWindows();
    UIBuildMapRulesWindow();
    UIInitializePlayerMessageDisplay();
    UIBuildServerHostWindow();
    UIBuildNewServerWindow();
    UIBuildCreditsWindow();
    UIBuildWelcomeWindow();
    UIBuildAddBotWindow();
    UIBuildNetworkOptionsWindow();
    UIBuildDemoWindow();
    UpdateCalibrationUiLayout();
    g_menuConsoleButton = new UIFramedButton(20, (int)ScreenHeight() - 51, 100, 21,
        g_uiLayout->GetString("p41", "Name", "Comnsole"), 0, 0);
    g_menuConsoleButton->SetTint(UIColor4(1, 1, 1, 1));
    g_menuConsoleButton->onClick = OpenConsoleAndGenerateFontOffsetsCallback;
    g_uiDesktop->AddChild(g_menuConsoleButton);
    delete g_uiLayout;
}

extern UIWindow *g_pUiWinControls, *g_pUiWinInGameMenu, *g_missionWindow;
extern UIChoiceControl* g_missionLevel;
extern int g_currentMission, g_missionCount, g_lastMission;
void UIRefreshSinglePlayerMissionSelection();

static inline int Selected(UIChoiceControl* control) { return control->selected; }

void MissionMenu::UiShowMissionResult(int result) {
    pointerX = pointerY = 10;
    UiSetMenuState(1);
    UIImageDescriptor image;
    if (result) {
        g_commandBuffer.CommandBufferAppendText("disconnect\n");
        g_commandBuffer.CommandBufferAppendText("cd stop\n");
        g_pUiWinControls->Close();
        g_pUiWinInGameMenu->Close();
        ConfigWriteFormattedInteger("Player", "MissionLevel", Selected(g_missionLevel));
        g_pConfigIni->Save("shine.ini");
        if (g_currentMission == g_missionCount - 1) {
            g_commandBuffer.CommandBufferAppendText("aviplay outrohtt.avi full");
            return;
        }
        if (++g_currentMission > g_lastMission) {
            ConfigWriteFormattedInteger("Player", "Mission", g_currentMission);
            g_pConfigIni->Save("shine.ini");
        }
        if (g_currentMission >= g_missionCount)
            return;
        UIRefreshSinglePlayerMissionSelection();
        g_mapRulesLabel->SetText(Localized(NameHandle("WINMISS", 0)));
        g_mapRulesLabel->SetColor(UIColor4(0, 0, 0, 1));
        image.y = image.x = 0;
        image.height = image.width = 90;
        image.SetColor(1);
        strcpy(image.name, "WinMiss");
        g_pUiImgMapRulesMap->SetImage(&image);
        ((UIComponentContainer&)first).AddWindow(g_missionWindow, false);
        ((UIComponentContainer&)first).AddWindow(g_pUiWinMapRules, false);
    } else {
        ConfigWriteFormattedInteger("Player", "MissionLevel", Selected(g_missionLevel));
        g_pConfigIni->Save("shine.ini");
        g_commandBuffer.CommandBufferAppendText("disconnect\n");
        g_mapRulesLabel->SetText(Localized(NameHandle("FAILMISS", 0)));
        g_mapRulesLabel->SetColor(UIColor4(1, 0, 0, 1));
        UIRefreshSinglePlayerMissionSelection();
        image.y = image.x = 0;
        image.height = image.width = 90;
        image.SetColor(1);
        strcpy(image.name, "FailMiss");
        g_pUiImgMapRulesMap->SetImage(&image);
        ((UIComponentContainer&)first).AddWindow(g_missionWindow, false);
        ((UIComponentContainer&)first).AddWindow(g_pUiWinMapRules, false);
    }
}

void UIComponentContainer::DrawText(int index, int x, int y, float* color, const char* text,
                                    UIRect* rect, int font, bool unclipped, float scaleX, float scaleY) {
    x += Window(index)->bounds.x;
    y += Window(index)->bounds.y;
    rect->x = x;
    rect->y = y;
    g_pIRender3D->SelectFont(font);
    if (unclipped)
        UIDrawFormattedTextUnclipped(this, (float)x, (float)y, color, scaleX, scaleY, "%s", text);
    else
        UIDrawFormattedTextClipped(this, (float)x, (float)y, color, rect, scaleX, scaleY, "%s", text);
}

void UIComponentContainer::DrawWindowsAndCursor() {
    g_pIRender3D->BeginUI();
    for (int i = 0; i < count; ++i)
        Window(order[i])->Draw();
    Cursor()->Draw();
    g_pIRender3D->EndUI(0);
}

struct GlyphOffset {
    short x, y, width, height;
};

int UIFontContainer::UIFontGenerateGlyphOffsetFile(int index) {
    // OpenConsoleAndGenerateFontOffsetsCallback passes 2 and 3.
    // The original leaves the handle and output path unset outside 0..3.
    int handle, *pixels, width, height, format;
    if (index == 0)
        handle = g_pIRender3D->LoadFontImage("Interface/font_menu", 101);
    else if (index == 1)
        handle = g_pIRender3D->LoadFontImage("Interface/font_large", 101);
    else if (index == 2)
        handle = g_pIRender3D->LoadFontImage("Interface/STFontT2", 101);
    else if (index == 3)
        handle = g_pIRender3D->LoadFontImage("Interface/STFontT1", 101);
    if (!g_pIRender3D->GetImageData(handle, &pixels, &width, &height, &format))
        return 0;
    GlyphOffset glyphs[255];
    int count = 0, y = 0, previous = -1, maxHeight = 0;
    while (true) {
        if (y == height)
            break;
        if (previous == -1) {
            int* column = pixels + y * width + 1;
            for (int i = 0; i < height; ++i) {
                if (*column == 0xff0000)
                    break;
                ++y;
                column += width;
            }
            if (y == height)
                break;
            previous = y;
            continue;
        }
        {
            y = previous + 1;
            int top = y;
            int* column = pixels + y * width + 1;
            for (int bottom = y; bottom < height; ++bottom) {
                if (*column == 0xff0000)
                    break;
                ++y;
                column += width;
            }
            if (y == height)
                break;
            previous = bottom;
            if (maxHeight < bottom - top)
                maxHeight = bottom - top;
            int left = -1;
            for (int x = 0; x < width; ++x) {
                if (pixels[(top + 1) * width + x] == 0xff0000) {
                    if (left == -1)
                        left = x;
                    else {
                        int start = left + 1;
                        glyphs[count].x = start;
                        glyphs[count].y = top + 2;
                        left = x;
                        glyphs[count].width = x - start;
                        glyphs[count].height = bottom - top - 4;
                        ++count;
                    }
                }
            }
        }
    }
    if (pixels)
        g_pMemoryAllocator->Free(pixels);
    char name[256];
    if (index == 0)
        strcpy(name, "c:\\font_medium.ofs");
    else if (index == 1)
        strcpy(name, "c:\\font_large.ofs");
    else if (index == 2)
        strcpy(name, "c:\\font_menu.ofs");
    else if (index == 3)
        strcpy(name, "c:\\font_boldmenu.ofs");
    _iobuf* file = fopen(name, "wb");
    fwrite(&count, sizeof(count), 1, file);
    for (int i = 0; i < count; ++i)
        fwrite(&glyphs[i], sizeof(GlyphOffset), 1, file);
    fclose(file);
    return 1;
}

int UIComponentContainer::TextWidth(const char* text) {
    int width = 0;
    UIFontMetrics* font = g_pIRender3D->Font();
    const char* p = text;
    unsigned ch;
    while ((ch = (unsigned char)*p++) != 0) {
        if (ch == '\\' && (*p == 'b' || *p == 'c')) {
            char code[64];
            ++p;
            for (int i = 0; p[i]; ++i) {
                if (p[i] == '|') {
                    memcpy(code, p, i);
                    code[i] = 0;
                    break;
                }
            }
            p += i + 1;
            continue;
        }
        if (ch == '\\' && *p == 't') {
            int tab = strtol(++p, (char**)&text, 10);
            if (tab > 0)
                width += tab;
            p = text;
            continue;
        }
        if (ch == '\r')
            continue;
        if (ch == ' ') {
            width += font->spaceWidth;
            continue;
        }
        width += g_pIRender3D->Advance((unsigned char)ch) + font->spacing;
    }
    return width;
}

int UIComponentContainer::GlyphWidth(const char* text) {
    return g_pIRender3D->Width((unsigned char)*text);
}

void UIComponentContainer::DrawImage(int index, int x, int y, UIImageDescriptor* image) {
    UIRect dest, source;
    dest.x = Window(index)->bounds.x + x;
    dest.y = Window(index)->bounds.y + y;
    dest.width = source.width = image->width;
    dest.height = source.height = image->height;
    source.x = image->x;
    source.y = image->y;
    g_pIRender3D->DrawImage(image->handle, &dest, &source, image->color);
}

void UIComponentContainer::DrawRect(int index, UIRect* rect, UIImageDescriptor* image) {
    UIRect dest, source;
    dest.x = Window(index)->bounds.x + rect->x;
    dest.y = Window(index)->bounds.y + rect->y;
    dest.width = rect->width;
    dest.height = rect->height;
    source.width = image->width;
    source.height = image->height;
    source.x = image->x;
    source.y = image->y;
    g_pIRender3D->DrawImage(image->handle, &dest, &source, image->color);
}

extern "C" ShineEngineHost* g_pEngineHost;

void UIDrawFormattedTextClipped(UIComponentContainer*, float x, float y, float* color,
                                UIRect* rect, float sx, float sy, const char* format, ...) {
    try {
        char text[1024], code[64];
        vsprintf(text, format, (char*)(&format + 1));
        int r, g, b, a, r7, g7, b7, a7;
        r = g = b = a = 255;
        r7 = g7 = b7 = a7 = 7;
        float top = y, left = x;
        UIFontMetrics* font = g_pIRender3D->Font();
        char* p = text;
        unsigned ch;
        while ((ch = (unsigned char)*p++) != 0) {
            if (ch == '\\' && (*p == 'b' || *p == 'c')) {
                int bytes = *p == 'b';
                ++p;
                for (int i = 0; p[i]; ++i) {
                    if (p[i] == '|') {
                        memcpy(code, p, i);
                        code[i] = 0;
                        if (bytes) {
                            sscanf(code, "%i/%i/%i/%i", &r, &g, &b, &a);
                            *(UIColor4*)color = UIColor4(r / 255.0, g / 255.0, b / 255.0, a / 255.0);
                        } else {
                            sscanf(code, "%i/%i/%i/%i", &r7, &g7, &b7, &a7);
                            *(UIColor4*)color = UIColor4(r7 / 7.0, g7 / 7.0, b7 / 7.0, a7 / 7.0);
                        }
                        break;
                    }
                }
                p += i + 1;
                continue;
            }
            if (ch == '\\' && *p == 't') {
                char* end;
                int tab = strtol(++p, &end, 10);
                if (tab > 0)
                    left = x + tab;
                p = end;
                continue;
            }
            if (ch == '\r')
                continue;
            if (ch <= ' ') {
                left += font->spaceWidth;
                continue;
            }
            if (left < rect->x + rect->width - font->spacing - g_pIRender3D->Advance((unsigned char)ch)
                && left >= rect->x && top < rect->y + rect->height && top >= rect->y)
                g_pIRender3D->Glyph(ch, (int)left, (int)top, color, sx, sy);
            left += g_pIRender3D->Advance((unsigned char)ch) + font->spacing;
        }
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s", "CWindowDispatcher::mfPrintfAt");
        throw;
    }
}

void UIDrawFormattedTextUnclipped(UIComponentContainer*, float x, float y, float* color,
                                  float sx, float sy, const char* format, ...) {
    char text[1024], code[64];
    vsprintf(text, format, (char*)(&format + 1));
    int r, g, b, a, r7, g7, b7, a7;
    r = g = b = a = 255;
    r7 = g7 = b7 = a7 = 7;
    float left = x, top = y;
    UIFontMetrics* font = g_pIRender3D->Font();
    char* p = text;
    unsigned ch;
    while ((ch = (unsigned char)*p++) != 0) {
        if (ch == '\\' && (*p == 'b' || *p == 'c')) {
            int bytes = *p == 'b';
            ++p;
            for (int i = 0; p[i]; ++i) {
                if (p[i] == '|') {
                    memcpy(code, p, i);
                    code[i] = 0;
                    if (bytes) {
                        sscanf(code, "%i/%i/%i/%i", &r, &g, &b, &a);
                        *(UIColor4*)color = UIColor4(r / 255.0, g / 255.0, b / 255.0, a / 255.0);
                    } else {
                        sscanf(code, "%i/%i/%i/%i", &r7, &g7, &b7, &a7);
                        *(UIColor4*)color = UIColor4(r7 / 7.0, g7 / 7.0, b7 / 7.0, a7 / 7.0);
                    }
                    break;
                }
            }
            p += i + 1;
            continue;
        }
        if (ch == '\\' && *p == 't') {
            char* end;
            int tab = strtol(++p, &end, 10);
            if (tab > 0)
                left = x + tab;
            p = end;
            continue;
        }
        if (ch == '\r')
            continue;
        if (ch <= ' ') {
            left += font->spaceWidth;
            continue;
        }
        g_pIRender3D->Glyph(ch, (int)left, (int)top, color, sx, sy);
        left += g_pIRender3D->Advance((unsigned char)ch) + font->spacing;
    }
}

UIControl::UIControl() throw() {
    visible = true;
    onPress = 0;
    onAttach = 0;
    onDraw = 0;
    onKey = 0;
    captureKeys = false;
}

void UIControl::PointerDown(int, int, int) {
    if (onPress)
        onPress();
}

void UIControl::Character(unsigned) {}

void UIControl::Key(int key, int) {
    if (onKey)
        onKey(key);
}

void UIControl::Attached() {
    if (onAttach)
        onAttach();
}

void UIControl::Draw() {
    if (onDraw)
        onDraw();
}

void UIControl::SetPosition(int x, int y) {
    bounds.x = x;
    bounds.y = y;
}

void UIControl::SetSize(int width, int height) {
    bounds.height = height;
    bounds.width = width;
}

UIDesktopWindow::UIDesktopWindow() {
    style = 8;
    SetPosition(0, 0);
    SetSize((int)g_uiWidth, (int)g_uiHeight);
}

UIDesktopWindow::~UIDesktopWindow() {}
