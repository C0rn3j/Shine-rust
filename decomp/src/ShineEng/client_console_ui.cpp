#include "client_console_ui.h"

void SubmitConsoleInputLine() {
    UIConsoleHandleCompletionAndHistory(10);
}

void ClearConsoleFlagOnStateThree() {
    if (g_uiComposite.menuState == 3)
        g_eKey_dest = 0;
}

void RefreshConsoleWrappedTextList() {
    g_consoleOutput->Rebuild();
    g_consoleOutput->UpdateRange();
}

void UIBuildConsoleWindow() {
    g_pConsole_window = new UIFrameWindow(10, 10, 400, 300,
        g_uiLayout->GetString("p41", "Name", "Comnsole"), true);
    g_pConsole_window->closeOnEscape = true;
    g_pConsole_window->onClose = ClearConsoleFlagOnStateThree;
    g_pConsole_window->SetStyle(23);
    g_pConsole_window->onResize = UpdateConsoleWindowChildLayout;

    g_consoleOutput = new UIWrappedTextList(0, 0, 396, 270);
    g_pConsole_window->AddChild(g_consoleOutput);
    g_consoleInput = new UIFramedTextEdit(0, 375, 300, 18, g_szEmptyString);
    g_consoleInput->onKey = UIConsoleHandleCompletionAndHistory;
    g_consoleInput->showSupplemental = true;
    g_pConsole_window->AddChild(g_consoleInput);
    g_consoleMatches = new UITextList(0, 250, 370, 100);
    g_pConsole_window->AddChild(g_consoleMatches);
    g_consoleMatches->Hide();
    g_consoleMatches->onPress = SubmitConsoleInputLine;
    g_consoleMatches->onKey = UIConsoleHandleCompletionAndHistory;
    g_pConsole_window->Key(9, 0);
    g_pConsole_window->onAttach = RefreshConsoleWrappedTextList;
}

void UpdateControlsSensitivityLabel() {
    char text[256];
    sprintf(text, "%.2f", g_mouseSensitivity->GetValue() * .1f);
    g_mouseValue->SetText(text);
}

void UpdateMenuSensitivityLabelAndCvar() {
    char text[256];
    float value = g_menuSensitivity->GetValue() * .1f + 1;
    sprintf(text, "%.2f", value);
    g_uiPointerScale = value;
    g_menuValue->SetText(text);
}

void UIVideoGammaSliderChanged() {
    char text[256];
    float value = g_gammaBar->GetValue() * .05f;
    sprintf(text, "%.2f", value);
    g_LabelVideoBrightness->SetText(text);
    ConsoleVariableSetFloatByName("vid_gamma", value);
    ConfigWriteConsoleVariableString("Video", "vid_gamma", "gamma");
    g_pConfigIni->Save("Shine.ini");
}

void UIEffectsVolumeSliderChanged() {
    // Both volume callbacks retain the threshold test and identical setter calls.
    char text[256];
    float value = g_soundSlider->GetValue() * .01f;
    sprintf(text, "%.2f", value);
    g_soundVolume->SetText(text);
    if (value < 0.1)
        ConsoleVariableSetFloatByName("s_Sfxvolume", value);
    else
        ConsoleVariableSetFloatByName("s_Sfxvolume", value);
}

void UICdVolumeSliderChanged() {
    char text[256];
    float value = g_musicSlider->GetValue() * .01f;
    sprintf(text, "%.2f", value);
    g_musicVolume->SetText(text);
    if (value < 0.1)
        ConsoleVariableSetFloatByName("s_cdvolume", value);
    else
        ConsoleVariableSetFloatByName("s_cdvolume", value);
}

void UIViewSizeSliderChanged() {
    char text[256];
    int value = g_viewBar->GetValue();
    sprintf(text, "%d%", value);  // Original format, including the final percent sign.
    g_LabelVideoDetailActive->SetText(text);
    ConsoleVariableSetFloatByName("viewsize", (float)value);
    ConfigWriteConsoleVariableString("Host", "viewsize", "viewsize");
    g_pConfigIni->Save("Shine.ini");
}

void UiComposite::UpdateCalibrationUiLayout() {
    if (!field45c)
        return;
    static_cast<UIComponentContainer&>(first).Update();
    static_cast<UIComponentContainer&>(second).Update();
    SetFrameSize(g_uiDesktop, GetWidthOfScreen(), GetHeightOfScreen(), 0);
    g_menuClock->SetPosition(Width(g_uiDesktop) - 80, Height(g_uiDesktop) - 20);
    g_menuEditLabel->SetPosition(Width(g_uiDesktop) - 120, Height(g_uiDesktop) - 20);
    if (g_menuConsoleButton)
        g_menuConsoleButton->SetPosition(20, (int)g_uiHeight - 51);
    SetFrameSize(g_axisWindow, GetWidthOfScreen(), GetHeightOfScreen(), 40);
    UIImageDescriptor image;
    strcpy(image.name, "White");
    image.x = 0;
    image.y = 0;
    image.width = (int)g_uiWidth;
    image.height = (int)g_uiHeight;
    image.color[0] = 0;
    image.color[1] = 0;
    image.color[2] = 0;
    image.color[3] = 1;
    g_axisWindow->SetImages(&image, &image);
    g_axisCancel->SetPosition(Width(g_axisWindow) - 131, Height(g_axisWindow) - 80);
    g_axisConfirm->SetPosition(Width(g_axisWindow) - 201, Height(g_axisWindow) - 80);
    g_uiCalibrationLabel->SetText(Localized(NameHandle("CalDone", 0)));
    g_uiCalibrationLabel->font = 1;
    UILabel* label = g_uiCalibrationLabel;
    label->SetPosition((int)g_uiWidth / 2 - Width(label) / 2 - 60,
        (int)g_uiHeight / 2 - Height(label) / 2 - 20);
    g_uiCalibrationLabel->SetText(g_szEmptyString);
}

void UIApplySoundQualityPreset(int preset) {
    switch (preset) {
    case 0:
        ConsoleVariableSetFloatByName("s_frequency", 11025);
        ConsoleVariableSetFloatByName("s_bits", 8);
        break;
    case 1:
        ConsoleVariableSetFloatByName("s_frequency", 11025);
        ConsoleVariableSetFloatByName("s_bits", 16);
        break;
    case 2:
        ConsoleVariableSetFloatByName("s_frequency", 22050);
        ConsoleVariableSetFloatByName("s_bits", 16);
        break;
    }
}

int UIGetSoundQualityPreset() {
    if ((int)ConsoleVariableGetNumericValueByName("s_frequency") == 11025)
        return (int)ConsoleVariableGetNumericValueByName("s_bits") != 8;
    if ((int)ConsoleVariableGetNumericValueByName("s_frequency") == 22050)
        return 2;
    return 0;
}

void UISyncSoundQualityChoice() {
    g_previousSoundQuality = UIGetSoundQualityPreset();
    SelectChoice(g_soundQuality, g_previousSoundQuality);
}

void OpenSoundSettingsWindowCallback() {
    UISyncSoundQualityChoice();
    switch (g_sound.SoundGetBackendTypeIfEnabled()) {
    case 0: SelectChoice(g_soundDriver, 0); break;
    case 4: SelectChoice(g_soundDriver, 1); break;
    case 1: SelectChoice(g_soundDriver, 2); break;
    case 3: SelectChoice(g_soundDriver, 3); break;
    case 2:
        if (ConsoleVariableGetNumericValueByName("ds3d_useeax"))
            SelectChoice(g_soundDriver, 5);
        else
            SelectChoice(g_soundDriver, 4);
        break;
    }
    if (ConsoleVariableGetNumericValueByName("s_nosound"))
        SelectChoice(g_soundDriver, 0);
    g_previousBackend = g_soundDriver->selected;
    Menu().AddWindow(g_pUiWinSoundOptions, false);
}

void UpdateMainMenuClockLabel() {
    char time[128];
    _strtime(time);
    g_menuClock->SetText(time);
}

void OpenSettingsMenuWindowCallback() {
    Menu().AddWindow(g_WinSettingsMenu, false);
}

void OpenControlsSettingsWindowCallback() {
    InputBinding* binding = static_cast<InputBinding**>(g_inputKeyBindings.data)[1025];
    if (binding)
        g_mouseSensitivity->SetValue((int)(binding->scale * 10));
    else
        g_mouseSensitivity->SetValue(50);
    g_menuSensitivity->SetValue((int)((int)(g_uiPointerScale - 1) * 10.f));
    UpdateControlsSensitivityLabel();
    g_previousInput = Mouse()->GetStatus();
    switch (g_previousInput) {
    case 1: SelectChoice(g_inputChoice, 0); break;
    case 2: SelectChoice(g_inputChoice, 1); break;
    case 3: SelectChoice(g_inputChoice, 2); break;
    case 4: SelectChoice(g_inputChoice, 3); break;
    }
    Menu().AddWindow(g_pControlsSettingsWindow, false);
}

void ConfirmQuitAndCloseDialog() {
    g_commandBuffer.CommandBufferAppendText("quit");
    CloseModalMessageDialogCallback();
}

void UIShowQuitConfirmation() {
    UIMessageColor color;
    color.r = 1;
    color.g = 0;
    color.b = 0;
    color.a = 1;
    UIBuildModalMessageDialog(440, 90, Localized(NameHandle("QuitC", 0)),
        Localized(NameHandle("QuitMes", 0)), ConfirmQuitAndCloseDialog, 1, 1, color, 1);
}

void CloseModalMessageDialogCallback() {
    if (g_modalDialog) {
        g_modalDialog->Close();
        g_modalDialog = 0;
    }
}

int UIAppendAllocatedStringToList512(void*, char* key, unsigned, char*) {
    g_settingKeys[g_settingKeyCount] = (char*)AllocateAviObject(strlen(key) + 1);
    strcpy(g_settingKeys[g_settingKeyCount], key);
    return ++g_settingKeyCount > 511;
}

void UIUpdateLocalizedStringAndSave(const char* key, const char* value) {
    int index = NameHandle(key, 0).index;
    if (index < Localization::overrides.count) {
        MenuLocalizedText* entry = ((MenuLocalizedText**)Localization::overrides.data)[index];
        if (entry && entry->text) {
            delete [] const_cast<char*>(entry->text);
            entry->text = (char*)AllocateAviObject(strlen(value) + 1);
            if (entry->text)
                strcpy((char*)entry->text, value);
        }
    }
    CConfigFile* strings = new CConfigFile("strings.ini", ';');
    const char* language = g_pConfigIni->GetString("Engine", "Language", "English");
    strings->SetString(language, key, value);
    strings->Save("strings.ini");
    delete strings;
}

void OpenVideoSettingsWindowCallback() {
    VideoSettingsRefreshRendererControls();
    Menu().AddWindow(g_pVideoSettingsWindow, false);
}

void OpenRendererOptionsWindowCallback() {
    UILoadRendererOptionsIntoControls();
    Menu().AddWindow(g_pRendererOptionsWindow, false);
}

void OpenGameOptionsWindowCallback() {
    UILoadGameOptionsIntoControls();
    Menu().AddWindow(g_pGameOptionsWindow, false);
}

void OpenPlayerSetupWindowCallback() {
    UIRefreshPlayerSetupPreviews();
    Menu().AddWindow(g_WinPlayerSetup, false);
}

void ResumeGameFromInGameMenuCallback() {
    if (g_clientRuntime.enabled != 2) {
        g_uiComposite.UiSetMenuState(1);
        g_pUiWinInGameMenu->Close();
    } else {
        g_eKey_dest = 0;
    }
}

void DisconnectFromInGameMenuCallback() {
    g_commandBuffer.CommandBufferAppendText("disconnect");
    g_uiComposite.UiSetMenuState(1);
    g_pUiWinInGameMenu->Close();
    reinterpret_cast<LogAppView*>(g_pRealShineApp)->ClearGameMemory(0);
}

static inline void SetCalibrationMode(int event) {
    if (Mouse()->GetStatus() == 3)
        static_cast<CalibrationDevice*>(Mouse())->CalibrationEvent(g_secondaryAxis, event);
}

static inline void StartCalibration() {
    SetCalibrationMode(32);
    g_uiCalibrating = true;
    float width = g_uiWidth, height = g_uiHeight;
    g_uiCalibrationTarget->SetPosition((int)width / 4 - 64, (int)(height * .75f) - 64);
    Menu().AddWindow(g_axisWindow, false);
    g_uiCalibrationCount = 0;
}

void StartPrimaryAxisCalibrationCallback() {
    g_secondaryAxis = false;
    StartCalibration();
}

void StartSecondaryAxisCalibrationCallback() {
    g_secondaryAxis = true;
    StartCalibration();
}

void UIUpdateCalibrationLabels() {
    if (Mouse()->GetStatus() != 3)
        return;
    CDirectInputLightGunDevice* gun = static_cast<CDirectInputLightGunDevice*>(Mouse());
    if (gun->active[0]) {
        g_primaryAxisLabel->SetText(Localized(NameHandle("G1C", 0)));
        g_primaryAxisButton->onClick = StartPrimaryAxisCalibrationCallback;
        g_primaryAxisButton->Show();
    } else {
        g_primaryAxisLabel->SetText(Localized(NameHandle("G1NC", 0)));
        g_primaryAxisButton->onClick = 0;
        g_primaryAxisButton->Hide();
    }
    if (gun->active[1]) {
        g_secondaryAxisLabel->SetText(Localized(NameHandle("G2C", 0)));
        g_secondaryAxisButton->onClick = StartSecondaryAxisCalibrationCallback;
        g_secondaryAxisButton->Show();
    } else {
        g_secondaryAxisLabel->SetText(Localized(NameHandle("G2NC", 0)));
        g_secondaryAxisButton->onClick = 0;
        g_secondaryAxisButton->Hide();
    }
}

void CancelAxisCalibrationCallback() {
    SetCalibrationMode(0);
    g_uiCalibrating = false;
}

void ConfirmAxisCalibrationCallback() {
    SetCalibrationMode(16);
    g_uiCalibrating = false;
}

void UIOpenCalibrationWindow() {
    UIUpdateCalibrationLabels();
    Menu().AddWindow(g_pUiWinCalibration, false);
}

void OpenSinglePlayerMissionWindowCallback() {
    g_currentMission = g_pConfigIni->GetInteger("Player", "Mission", 0);
    UIRefreshSinglePlayerMissionSelection();
    Menu().AddWindow(g_missionWindow, false);
}

void OpenConsoleAndGenerateFontOffsetsCallback() {
    Menu().AddWindow(g_pConsole_window, false);
    Menu().UIFontGenerateGlyphOffsetFile(2);
    Menu().UIFontGenerateGlyphOffsetFile(3);
}

void OpenLocalServerBrowserCallback() {
    UIServerBrowserSelectLocalTab();
    Menu().AddWindow(g_pMultiplayerBrowserWindow, false);
}

void SyncMainMenuTextEditToLabelCallback() {
    g_menuEditLabel->SetText(Menu().Language());
}

void SelectNextSinglePlayerMissionCallback() {
    if (++g_currentMission > g_lastMission)
        g_currentMission = g_lastMission;
    UIRefreshSinglePlayerMissionSelection();
}

void SelectPrevSinglePlayerMissionCallback() {
    if (--g_currentMission < 0)
        g_currentMission = 0;
    UIRefreshSinglePlayerMissionSelection();
}

void ConnectSelectedLocalServerCallback() {
    UIServerBrowserConnectLocalEntry(g_localList->selected);
}

void LoadAllKeyBindingControlsCallback(int) {
    g_bindingP1->LoadBindings();
    g_bindingP2->LoadBindings();
    g_bindingP3->LoadBindings();
    g_bindingP4->LoadBindings();
    g_bindingP5->LoadBindings();
    g_bindingP6->LoadBindings();
    g_bindingP7->LoadBindings();
    g_bindingP8->LoadBindings();
    g_bindingP9->LoadBindings();
    g_bindingP10->LoadBindings();
    g_bindingP11->LoadBindings();
    g_bindingP12->LoadBindings();
    g_bindingP13->LoadBindings();
    g_bindingP14->LoadBindings();
    g_bindingP15->LoadBindings();
    g_bindingP16->LoadBindings();
    g_bindingP17->LoadBindings();
    g_bindingP18->LoadBindings();
    g_bindingP19->LoadBindings();
    g_bindingP20->LoadBindings();
    g_bindingP29->LoadBindings();
    g_bindingP30->LoadBindings();
    g_bindingP31->LoadBindings();
    g_bindingP32->LoadBindings();
    g_bindingP33->LoadBindings();
    g_bindingP34->LoadBindings();
    g_bindingP35->LoadBindings();
    g_bindingP36->LoadBindings();
    g_bindingP37->LoadBindings();
    g_bindingP38->LoadBindings();
    g_bindingP39->LoadBindings();
    g_bindingP40->LoadBindings();
    g_bindingP41->LoadBindings();
    g_bindingP42->LoadBindings();
    g_bindingP43->LoadBindings();
    g_bindingP44->LoadBindings();
    g_bindingP45->LoadBindings();
    g_bindingP46->LoadBindings();
    g_bindingP47->LoadBindings();
    g_bindingP48->LoadBindings();
}

void UIShowPrimaryControlBindingsPage() {
    g_bindingP1->Show();
    g_bindingP2->Show();
    g_bindingP3->Show();
    g_bindingP4->Show();
    g_bindingP5->Show();
    g_bindingP6->Show();
    g_bindingP7->Show();
    g_bindingP8->Show();
    g_bindingP9->Show();
    g_bindingP10->Show();
    g_bindingP11->Show();
    g_bindingP13->Show();
    g_bindingP14->Show();
    g_mouseCaption->Show();
    g_mouseValue->Show();
    g_mouseSensitivity->Show();
    g_invertMouse->Show();
    g_filterMouse->Show();
    g_bindingP12->Hide();
    g_bindingP29->Hide();
    g_bindingP30->Hide();
    g_bindingP31->Hide();
    g_bindingP32->Hide();
    g_bindingP33->Hide();
    g_bindingP34->Hide();
    g_bindingP35->Hide();
    g_bindingP36->Hide();
    g_bindingP37->Hide();
    g_bindingP38->Hide();
    g_bindingP39->Hide();
    g_bindingP40->Hide();
    g_taunt1->Hide();
    g_taunt2->Hide();
    g_taunt3->Hide();
    g_taunt4->Hide();
    g_taunt5->Hide();
    g_taunt6->Hide();
    g_taunt7->Hide();
    g_taunt8->Hide();
    g_taunt9->Hide();
    g_taunt10->Hide();
    g_bindingP15->Hide();
    g_bindingP16->Hide();
    g_bindingP17->Hide();
    g_bindingP18->Hide();
    g_bindingP19->Hide();
    g_bindingP20->Hide();
    g_bindingP41->Hide();
    g_bindingP42->Hide();
    g_bindingP43->Hide();
    g_bindingP44->Hide();
    g_bindingP45->Hide();
    g_bindingP46->Hide();
    g_bindingP47->Hide();
    g_bindingP48->Hide();
    g_menuCaption->Hide();
    g_menuValue->Hide();
    g_menuSensitivity->Hide();
    g_inputChoice->Hide();
    g_controlsDescription->Hide();
}

void SwitchControlsTabOneCallback() {
    g_bindingP1->Hide();
    g_bindingP2->Hide();
    g_bindingP3->Hide();
    g_bindingP4->Hide();
    g_bindingP5->Hide();
    g_bindingP6->Hide();
    g_bindingP7->Hide();
    g_bindingP8->Hide();
    g_bindingP9->Hide();
    g_bindingP10->Hide();
    g_bindingP11->Hide();
    g_bindingP13->Hide();
    g_bindingP14->Hide();
    g_mouseCaption->Hide();
    g_mouseValue->Hide();
    g_mouseSensitivity->Hide();
    g_invertMouse->Hide();
    g_filterMouse->Hide();
    g_bindingP12->Hide();
    g_bindingP29->Hide();
    g_bindingP30->Hide();
    g_bindingP31->Hide();
    g_bindingP32->Hide();
    g_bindingP33->Hide();
    g_bindingP34->Hide();
    g_bindingP35->Hide();
    g_bindingP36->Hide();
    g_bindingP37->Hide();
    g_bindingP38->Hide();
    g_bindingP39->Hide();
    g_bindingP40->Hide();
    g_taunt1->Show();
    g_taunt2->Show();
    g_taunt3->Show();
    g_taunt4->Show();
    g_taunt5->Show();
    g_taunt6->Show();
    g_taunt7->Show();
    g_taunt8->Show();
    g_taunt9->Show();
    g_taunt10->Show();
    g_bindingP15->Hide();
    g_bindingP16->Hide();
    g_bindingP17->Hide();
    g_bindingP18->Hide();
    g_bindingP19->Hide();
    g_bindingP20->Hide();
    g_bindingP41->Hide();
    g_bindingP42->Hide();
    g_bindingP43->Hide();
    g_bindingP44->Hide();
    g_bindingP45->Hide();
    g_bindingP46->Hide();
    g_bindingP47->Hide();
    g_bindingP48->Hide();
    g_menuCaption->Hide();
    g_menuValue->Hide();
    g_menuSensitivity->Hide();
    g_inputChoice->Hide();
    g_controlsDescription->Hide();
}

void SwitchControlsTabTwoCallback() {
    g_bindingP1->Hide();
    g_bindingP2->Hide();
    g_bindingP3->Hide();
    g_bindingP4->Hide();
    g_bindingP5->Hide();
    g_bindingP6->Hide();
    g_bindingP7->Hide();
    g_bindingP8->Hide();
    g_bindingP9->Hide();
    g_bindingP10->Hide();
    g_bindingP11->Hide();
    g_bindingP13->Hide();
    g_bindingP14->Hide();
    g_mouseCaption->Hide();
    g_mouseValue->Hide();
    g_mouseSensitivity->Hide();
    g_invertMouse->Hide();
    g_filterMouse->Hide();
    g_bindingP12->Show();
    g_bindingP29->Show();
    g_bindingP30->Show();
    g_bindingP31->Show();
    g_bindingP32->Show();
    g_bindingP33->Show();
    g_bindingP34->Show();
    g_bindingP35->Show();
    g_bindingP36->Show();
    g_bindingP37->Show();
    g_bindingP38->Show();
    g_bindingP39->Show();
    g_bindingP40->Show();
    g_bindingP46->Show();
    g_menuCaption->Hide();
    g_menuValue->Hide();
    g_menuSensitivity->Hide();
    g_taunt1->Hide();
    g_taunt2->Hide();
    g_taunt3->Hide();
    g_taunt4->Hide();
    g_taunt5->Hide();
    g_taunt6->Hide();
    g_taunt7->Hide();
    g_taunt8->Hide();
    g_taunt9->Hide();
    g_taunt10->Hide();
    g_bindingP15->Hide();
    g_bindingP16->Hide();
    g_bindingP17->Hide();
    g_bindingP18->Hide();
    g_bindingP19->Hide();
    g_bindingP20->Hide();
    g_bindingP41->Hide();
    g_bindingP42->Hide();
    g_bindingP43->Hide();
    g_bindingP44->Hide();
    g_bindingP45->Hide();
    g_bindingP47->Hide();
    g_bindingP48->Hide();
    g_inputChoice->Hide();
    g_controlsDescription->Hide();
}

void SwitchControlsTabThreeCallback() {
    g_bindingP1->Hide();
    g_bindingP2->Hide();
    g_bindingP3->Hide();
    g_bindingP4->Hide();
    g_bindingP5->Hide();
    g_bindingP6->Hide();
    g_bindingP7->Hide();
    g_bindingP8->Hide();
    g_bindingP9->Hide();
    g_bindingP10->Hide();
    g_bindingP11->Hide();
    g_bindingP13->Hide();
    g_bindingP14->Hide();
    g_mouseCaption->Hide();
    g_mouseValue->Hide();
    g_mouseSensitivity->Hide();
    g_invertMouse->Hide();
    g_filterMouse->Hide();
    g_bindingP12->Hide();
    g_bindingP29->Hide();
    g_bindingP30->Hide();
    g_bindingP31->Hide();
    g_bindingP32->Hide();
    g_bindingP33->Hide();
    g_bindingP34->Hide();
    g_bindingP35->Hide();
    g_bindingP36->Hide();
    g_bindingP37->Hide();
    g_bindingP38->Hide();
    g_bindingP39->Hide();
    g_bindingP40->Hide();
    g_bindingP46->Hide();
    g_taunt1->Hide();
    g_taunt2->Hide();
    g_taunt3->Hide();
    g_taunt4->Hide();
    g_taunt5->Hide();
    g_taunt6->Hide();
    g_taunt7->Hide();
    g_taunt8->Hide();
    g_taunt9->Hide();
    g_taunt10->Hide();
    g_bindingP15->Show();
    g_bindingP16->Show();
    g_bindingP17->Show();
    g_bindingP18->Show();
    g_bindingP19->Show();
    g_bindingP20->Show();
    g_bindingP41->Show();
    g_bindingP42->Show();
    g_bindingP43->Show();
    g_bindingP44->Show();
    g_bindingP45->Show();
    g_bindingP47->Show();
    g_bindingP48->Show();
    g_menuCaption->Show();
    g_menuValue->Show();
    g_menuSensitivity->Show();
    g_inputChoice->Hide();
    g_controlsDescription->Hide();
}

void SwitchControlsTabFourCallback() {
    g_bindingP1->Hide();
    g_bindingP2->Hide();
    g_bindingP3->Hide();
    g_bindingP4->Hide();
    g_bindingP5->Hide();
    g_bindingP6->Hide();
    g_bindingP7->Hide();
    g_bindingP8->Hide();
    g_bindingP9->Hide();
    g_bindingP10->Hide();
    g_bindingP11->Hide();
    g_bindingP13->Hide();
    g_bindingP14->Hide();
    g_mouseCaption->Hide();
    g_mouseValue->Hide();
    g_mouseSensitivity->Hide();
    g_invertMouse->Hide();
    g_filterMouse->Hide();
    g_bindingP12->Hide();
    g_bindingP29->Hide();
    g_bindingP30->Hide();
    g_bindingP31->Hide();
    g_bindingP32->Hide();
    g_bindingP33->Hide();
    g_bindingP34->Hide();
    g_bindingP35->Hide();
    g_bindingP36->Hide();
    g_bindingP37->Hide();
    g_bindingP38->Hide();
    g_bindingP39->Hide();
    g_bindingP40->Hide();
    g_taunt1->Hide();
    g_taunt2->Hide();
    g_taunt3->Hide();
    g_taunt4->Hide();
    g_taunt5->Hide();
    g_taunt6->Hide();
    g_taunt7->Hide();
    g_taunt8->Hide();
    g_taunt9->Hide();
    g_taunt10->Hide();
    g_bindingP15->Hide();
    g_bindingP16->Hide();
    g_bindingP17->Hide();
    g_bindingP18->Hide();
    g_bindingP19->Hide();
    g_bindingP20->Hide();
    g_bindingP41->Hide();
    g_bindingP42->Hide();
    g_bindingP43->Hide();
    g_bindingP44->Hide();
    g_bindingP45->Hide();
    g_bindingP46->Hide();
    g_bindingP47->Hide();
    g_bindingP48->Hide();
    g_menuCaption->Hide();
    g_menuValue->Hide();
    g_menuSensitivity->Hide();
    g_inputChoice->Show();
    g_controlsDescription->Show();
}

void ApplySoundSettingsAndCloseCallback() {
    char oldDevice[256];
    strcpy(oldDevice, g_pConfigIni->GetString("Engine", "AudioDevice", "WaveMapper"));
    if (g_previousBackend != Selection(g_soundDriver) ||
        Selection(g_soundQuality) != g_previousSoundQuality) {
        UIApplySoundQualityPreset(Selection(g_soundQuality));
        g_pConfigIni->ClearEntry("Engine", "AudioDevice");
        switch (Selection(g_soundDriver)) {
        case 0:
            g_pConfigIni->SetString("Engine", "AudioDevice", "Auto");
            g_pConfigIni->SetString("Sound", "nosound", "1");
            ConsoleVariableSetFloatByName("s_nosound", 1);
            break;
        case 1:
            g_pConfigIni->SetString("Engine", "AudioDevice", "WaveMapper");
            g_pConfigIni->SetString("Sound", "nosound", "0");
            ConsoleVariableSetFloatByName("s_nosound", 0);
            break;
        case 2:
            g_pConfigIni->SetString("Engine", "AudioDevice", "A3D");
            g_pConfigIni->SetString("Sound", "nosound", "0");
            ConsoleVariableSetFloatByName("s_nosound", 0);
            break;
        case 3:
            g_pConfigIni->SetString("Engine", "AudioDevice", "DirectSound");
            g_pConfigIni->SetString("Sound", "nosound", "0");
            ConsoleVariableSetFloatByName("s_nosound", 0);
            break;
        case 4:
            g_pConfigIni->SetString("Engine", "AudioDevice", "DirectSound3D");
            g_pConfigIni->SetString("Sound", "nosound", "0");
            ConsoleVariableSetFloatByName("ds3d_useeax", 0);
            ConsoleVariableSetFloatByName("s_nosound", 0);
            g_pConfigIni->SetString("DirectSound3D", "useeax", "0");
            break;
        case 5:
            g_pConfigIni->SetString("Engine", "AudioDevice", "DirectSound3D");
            g_pConfigIni->SetString("Sound", "nosound", "0");
            ConsoleVariableSetFloatByName("ds3d_useeax", 1);
            ConsoleVariableSetFloatByName("s_nosound", 0);
            g_pConfigIni->SetString("DirectSound3D", "useeax", "1");
            break;
        }
        g_pConfigIni->Save("Shine.ini");
        g_sound.SoundShutdownBackend();
        g_sound.SoundInitializeConfiguredBackend();
        if (!g_sound.initialized) {
            g_pConfigIni->ClearEntry("Engine", "AudioDevice");
            g_pConfigIni->SetString("Engine", "AudioDevice", oldDevice);
            if (!ConsoleVariableGetNumericValueByName("s_nosound")) {
                UIMessageColor color;
                color.r = 0;
                color.g = 0;
                color.b = 0;
                color.a = 1;
                UIBuildModalMessageDialog(440, 90, Localized(NameHandle("MusErr", 0)),
                    Localized(NameHandle("MusErrMes", 0)), CloseModalMessageDialogCallback, 1, 0, color, 1);
            }
            g_pConfigIni->Save("Shine.ini");
            g_sound.SoundInitializeConfiguredBackend();
            if (!g_sound.initialized)
                g_pEngineHost->PrintFormatted(3, "Can't open audio library ");
        }
    }
    ConfigWriteConsoleVariableString("Sound", "s_frequency", "frequency");
    ConfigWriteConsoleVariableString("Sound", "s_bits", "bits");
    ConfigWriteConsoleVariableString("Sound", "s_sfxvolume", "sfxvolume");
    ConfigWriteConsoleVariableString("Sound", "s_cdvolume", "cdvolume");
    g_pConfigIni->Save("Shine.ini");
}

static inline void SetGunOptions() {
    if (Mouse()->GetStatus() == 3) {
        g_commandBuffer.CommandBufferAppendText("v_drawgun 0\n");
        g_commandBuffer.CommandBufferAppendText("cl_CrosshaireType 0\n");
        g_commandBuffer.CommandBufferAppendText("cl_Identitytarget 0\n");
    }
}

static inline void ShowConnectionWindow() {
    g_pUiWinControls->SetPosition(g_uiDesktop->bounds.width / 2 - g_pUiWinControls->bounds.width / 2,
                                 g_uiDesktop->bounds.height / 2 - g_pUiWinControls->bounds.height / 2);
    Menu().SetModal(g_pUiWinControls, false);
}

static inline CNetworkSubsystem& Browser() {
    return reinterpret_cast<CNetworkSubsystem&>(g_networkMessages);
}

void UIServerBrowserConnectLocalEntry(int index) {
    if (Browser().hostCount <= index)
        return;
    char quote[2];
    quote[0] = '"';
    quote[1] = 0;
    char address[128], command[128];
    SetGunOptions();
    strcpy(address, g_lanDrivers[0]->FormatAddress(&Browser().hosts[index].address));
    strtok(address, ":");
    if (g_ChkMpWriteDemo->checked)
        sprintf(command, "recordclient %s %s%s%s\n", g_clientDemoName->text, quote, address, quote);
    else
        sprintf(command, "connect %s%s%s\n", quote, address, quote);
    g_commandBuffer.CommandBufferAppendText(command);
    ShowConnectionWindow();
}

void ApplyServerHostNameCallback() {
    if (!_stricmp(g_hostName->text, g_szEmptyString) ||
        !_stricmp(g_hostPort->text, g_szEmptyString))
        return;
    char quote[2];
    quote[0] = '"';
    quote[1] = 0;
    char command[128];
    SetGunOptions();
    sprintf(command, "connect %s%s:%s%s\n", quote, g_hostName->text, g_hostPort->text, quote);
    g_commandBuffer.CommandBufferAppendText(command);
    ShowConnectionWindow();
}

void UIServerBrowserRefreshLocalList() {
    g_net.field04 = 1;
    NetworkStartServerDiscoveryCommand();
    while (Browser().discoveryActive)
        Browser().NetworkRunScheduledCallbacks();
    g_ImgMpJoinMap->Show();
    UIImageDescriptor image;
    image.width = image.height = 0;
    image.y = image.x = 0;
    image.SetColor(1);
    strcpy(image.name, "NoMap");
    g_ImgMpJoinMap->SetImage(&image);
    g_LabelMpBrowserStatus->SetText(g_szEmptyString);
    g_localList->Clear();
    for (int i = 0; i < Browser().hostCount; i++) {
        ShineServerListEntry* entry = &Browser().hosts[i];
        char count[12], message[256];
        if (entry->maxPlayers) {
            sprintf(count, "%2u/%2u", entry->players, entry->maxPlayers);
            g_localList->Append(entry->host, entry->map, count, 0);
        } else {
            g_pEngineHost->AppendConsoleEdit(message, "\t50 %s\t300 %s\n", entry->host, entry->map);
        }
        if (i > 9)
            break;
    }
    g_net.field04 = 0;
}

void UILoadBotDefinitions() {
    char section[256];
    CConfigFile* bots = new CConfigFile("bots.ini", ';');
    g_totalBots = bots->GetInteger("Bots", "TotalBots", 0);
    for (int i = 0; (i < g_totalBots) & (i < 10); i++) {
        sprintf(section, "Bot%i", i);
        strcpy(g_botDescriptions[i].script + 50, bots->GetString(section, "Desc", "None"));
        strcpy(g_botDescriptions[i].description, bots->GetString(section, "Name", "None"));
        strcpy(g_botDescriptions[i].script, bots->GetString(section, "RunName", "None"));
        strcpy(g_botDescriptions[i].portrait, bots->GetString(section, "Picture", "None"));
        strcpy(g_botDescriptions[i].skill[0], bots->GetString(section, "Easy", g_szEmptyString));
        strcpy(g_botDescriptions[i].skill[1], bots->GetString(section, "Medium", g_szEmptyString));
        strcpy(g_botDescriptions[i].skill[2], bots->GetString(section, "Hard", g_szEmptyString));
    }
    delete bots;
}

static inline RuleServer& MissionServer() {
    return reinterpret_cast<RuleServer&>(g_server);
}

void StartSinglePlayerMissionCallback() {
    char command[256];
    g_cvar_sv_GameType.ConsoleVariableSetStringValue("Single");
    g_cvar_sv_RuleTask.ConsoleVariableSetStringValue("None");
    g_cvar_net_publishmystatus.ConsoleVariableSetStringValue("0");
    MissionServer().GameRulesSelectGameTypeAndTask();
    CServerRules* rules = reinterpret_cast<CServerRules*>(g_pServer_game_rules);
    if (!rules->task)
        return;
    int skill = g_cvar_Skill.integerValue;
    if (skill < 0)
        skill = 0;
    if (skill >= rules->task->profiles.count)
        skill = rules->task->profiles.count - 1;
    g_cvar_sv_RuleProfile.ConsoleVariableSetStringValue(((char**)rules->task->profiles.data)[skill]);
    MissionServer().GameRulesApplyProfileAndAnnounceMode();
    const char* map = rules->task->map;
    SetGunOptions();
    sprintf(command, "lev %s \n", map);
    g_commandBuffer.CommandBufferAppendText(command);
    ConsoleVariableSetFloatByName("bot_damage_factor", 1);
    g_commandBuffer.CommandBufferAppendText("color 1\n");
    int i;
    switch (g_missionLevel->selected) {
    case 0:
        for (i = 0; i < rules->task->easy.count; ++i) {
            sprintf(command, "bot %s\n", ((char**)rules->task->easy.data)[i]);
            g_commandBuffer.CommandBufferAppendText(command);
        }
        break;
    case 1:
        for (i = 0; i < rules->task->medium.count; ++i) {
            sprintf(command, "bot %s\n", ((char**)rules->task->medium.data)[i]);
            g_commandBuffer.CommandBufferAppendText(command);
        }
        break;
    case 2:
        for (i = 0; i < rules->task->hard.count; ++i) {
            sprintf(command, "bot %s\n", ((char**)rules->task->hard.data)[i]);
            g_commandBuffer.CommandBufferAppendText(command);
        }
        break;
    case 3:
        ConsoleVariableSetFloatByName("bot_damage_factor", 1.5f);
        for (i = 0; i < rules->task->hard.count; ++i) {
            sprintf(command, "bot %s\n", ((char**)rules->task->hard.data)[i]);
            g_commandBuffer.CommandBufferAppendText(command);
        }
        break;
    }
}

static inline const char* TaskMap(CRuleTask* task) { return task->map; }

void UIRefreshSinglePlayerMissionSelection() {
    g_cvar_sv_GameType.ConsoleVariableSetStringValue("Single");
    g_cvar_sv_RuleTask.ConsoleVariableSetStringValue("None");
    ConsoleVariableSetFloatByName("sv_ruletasknum", (float)g_currentMission);
    MissionServer().GameRulesSelectGameTypeAndTask();
    g_lastMission = g_pConfigIni->GetInteger("Player", "Mission", 0);
    SelectChoice(g_missionLevel, g_pConfigIni->GetInteger("Player", "MissionLevel", 0));
    CServerRules* rules = reinterpret_cast<CServerRules*>(g_pServer_game_rules);
    if (rules->task) {
        g_missionName->SetText(rules->task->mapDescription);
        if (rules->task->historicDescription)
            g_missionBrief->SetText(rules->task->historicDescription);
        UIImageDescriptor image;
        image.height = image.width = 90;
        image.y = image.x = 0;
        if (TaskMap(rules->task))
            strcpy(image.name, TaskMap(rules->task));
        else
            strcpy(image.name, "NoMap");
        g_missionPreview->SetImage(&image);
        g_missionCount = rules->tasks.count;
    }
    if (g_currentMission > 0)
        g_prevMission->Show();
    else
        g_prevMission->Hide();
    if (g_currentMission < g_lastMission && g_currentMission != g_missionCount)
        g_nextMission->Show();
    else
        g_nextMission->Hide();
}

void UIConsoleHandleCompletionAndHistory(int key) {
    char text[256];
    ConsoleStrings& matches = static_cast<ConsoleStrings&>(g_uiArray1029c680);
    ConsoleStrings& history = static_cast<ConsoleStrings&>(g_uiArray1029c670);
    if (strcmp(g_lastCompletionText, g_consoleInput->text)) {
        g_consoleMatches->Clear();
        for (int i = 0; i < matches.Count(); i++)
            delete [] matches[i];
        matches.Reset();
        strcpy(g_lastCompletionText, g_consoleInput->text);
        g_commandPrefixMatch = 0;
        while (1) {
            char* next = CommandFindNextPrefixMatch(g_consoleInput->text);
            if (!next)
                break;
            g_consoleMatches->Append(g_commandPrefixMatch->name);
            MatchList().Append(AllocateAviObject(strlen(g_commandPrefixMatch->name) + 1));
            strcpy(matches[matches.Count() - 1], g_commandPrefixMatch->name);
        }
        g_lastCvarMatch = 0;
        while (1) {
            char* next = ConsoleVariableFindNextPrefixMatch(g_consoleInput->text);
            if (!next)
                break;
            sprintf(text, "\\b0/0/0/255|%s \\t300\\b0/0/255/255|%s\n",
                    g_lastCvarMatch->name, g_lastCvarMatch->stringValue);
            g_consoleMatches->Append(text);
            MatchList().Append(AllocateAviObject(strlen(g_lastCvarMatch->name) + 1));
            strcpy(matches[matches.Count() - 1], g_lastCvarMatch->name);
        }
    }
    if (key == '`') {
        g_pConsole_window->Key(8, 0);
        g_pConsole_window->Key(27, 0);
    } else if (key == 1000) {
        if (g_consoleMatches->visible)
            g_consoleMatches->Select(g_consoleMatches->selected - 1);
        else if (g_historyPosition > 0 && history.Count() > 0)
            g_consoleInput->SetText(history[--g_historyPosition]);
    } else if (key == 1001) {
        if (g_consoleMatches->visible)
            g_consoleMatches->Select(g_consoleMatches->selected + 1);
        else if (g_historyPosition < history.Count() - 1 && history.Count() > 0)
            g_consoleInput->SetText(history[++g_historyPosition]);
    } else if (key == 1007 && g_consoleMatches->lines.count > 0) {
        sprintf(text, "%s ", matches[g_consoleMatches->selected]);
        g_consoleInput->SetText(text);
    }
    if (g_consoleMatches->lines.count > 0) {
        memset(text, 0, 255);
        strcpy(text, matches[g_consoleMatches->selected]);
        if (strlen(g_consoleInput->text) != strlen(text))
            g_consoleInput->SetSupplemental(text + strlen(g_consoleInput->text));
        if (g_consoleMatches->lines.count > 1)
            g_consoleMatches->Show();
        else
            g_consoleMatches->Hide();
    } else {
        g_consoleMatches->Hide();
    }
    if (key == 10) {
        if (g_consoleMatches->visible || g_consoleMatches->lines.count == 1)
            g_consoleInput->SetText(matches[g_consoleMatches->selected]);
        history.Push((char*)AllocateAviObject(strlen(g_consoleInput->text) + 1));
        strcpy(history[history.Count() - 1], g_consoleInput->text);
        g_consoleMatches->Hide();
        g_historyPosition = history.Count();
        g_commandBuffer.CommandBufferAppendText(g_consoleInput->text);
        UIConsoleAppendFormattedText(&g_uiComposite, ">%s", g_consoleInput->text);
        g_consoleInput->SetText(g_szEmptyString);
    }
}

static __forceinline void SaveInputDevice(int device) {
    switch (device) {
    case 0:
        g_pConfigIni->SetString("Engine", "InputDevice", "Win32");
        strcpy(g_mouseDriverName, "Win32");
        break;
    case 1:
        g_pConfigIni->SetString("Engine", "InputDevice", "DirectInput");
        strcpy(g_mouseDriverName, "DirectInput");
        break;
    case 2:
        g_pConfigIni->SetString("Engine", "InputDevice", "GS");
        strcpy(g_mouseDriverName, "GS");
        break;
    case 3:
        g_pConfigIni->SetString("Engine", "InputDevice", "Joystick");
        strcpy(g_mouseDriverName, "Joystick");
        break;
    }
}

void ApplyControlsSettingsCallback() {
    int i;
    g_settingKeyCount = 0;
    for (i = 0; i < 512; i++) {
        if (g_settingKeys[i]) {
            delete [] g_settingKeys[i];
            g_settingKeys[i] = 0;
        }
    }
    g_pConfigIni->ForEachKey("Input", UIAppendAllocatedStringToList512, 0);
    for (i = 0; i < g_settingKeyCount; i++)
        g_pConfigIni->ClearEntry("Input", g_settingKeys[i]);
    g_bindingP1->WriteConfig();
    g_bindingP2->WriteConfig();
    g_bindingP3->WriteConfig();
    g_bindingP4->WriteConfig();
    g_bindingP5->WriteConfig();
    g_bindingP6->WriteConfig();
    g_bindingP7->WriteConfig();
    g_bindingP8->WriteConfig();
    g_bindingP9->WriteConfig();
    g_bindingP10->WriteConfig();
    g_bindingP11->WriteConfig();
    g_bindingP12->WriteConfig();
    g_bindingP13->WriteConfig();
    g_bindingP14->WriteConfig();
    g_bindingP15->WriteConfig();
    g_bindingP16->WriteConfig();
    g_bindingP17->WriteConfig();
    g_bindingP18->WriteConfig();
    g_bindingP19->WriteConfig();
    g_bindingP20->WriteConfig();
    g_bindingP29->WriteConfig();
    g_bindingP30->WriteConfig();
    g_bindingP31->WriteConfig();
    g_bindingP32->WriteConfig();
    g_bindingP33->WriteConfig();
    g_bindingP34->WriteConfig();
    g_bindingP35->WriteConfig();
    g_bindingP36->WriteConfig();
    g_bindingP37->WriteConfig();
    g_bindingP38->WriteConfig();
    g_bindingP39->WriteConfig();
    g_bindingP40->WriteConfig();
    g_bindingP41->WriteConfig();
    g_bindingP42->WriteConfig();
    g_bindingP43->WriteConfig();
    g_bindingP44->WriteConfig();
    g_bindingP45->WriteConfig();
    g_bindingP46->WriteConfig();
    g_bindingP47->WriteConfig();
    g_bindingP48->WriteConfig();
    if (_strcmpi(Localized(NameHandle("TAU_STR1", 0)), g_taunt6->text))
        UIUpdateLocalizedStringAndSave("TAU_STR1", g_taunt6->text);
    if (_strcmpi(Localized(NameHandle("TAU_STR2", 0)), g_taunt7->text))
        UIUpdateLocalizedStringAndSave("TAU_STR2", g_taunt7->text);
    if (_strcmpi(Localized(NameHandle("TAU_STR3", 0)), g_taunt8->text))
        UIUpdateLocalizedStringAndSave("TAU_STR3", g_taunt8->text);
    if (_strcmpi(Localized(NameHandle("TAU_STR4", 0)), g_taunt9->text))
        UIUpdateLocalizedStringAndSave("TAU_STR4", g_taunt9->text);
    if (_strcmpi(Localized(NameHandle("TAU_STR5", 0)), g_taunt10->text))
        UIUpdateLocalizedStringAndSave("TAU_STR5", g_taunt10->text);
    char text[256], menuScale[8];
    float scale = g_mouseSensitivity->GetValue() * .1f;
    g_objectTable.InputClearKeyBindingChain(1025);
    strcpy(text, "TurnRight");
    g_objectTable.InputRegisterKeyBinding(1025, 0x140, text, scale, g_szEmptyString);
    sprintf(text, "TurnRight(Control: AnalogDevice, Scale=%.2f; Context: Game)", scale);
    g_pConfigIni->SetString("Input", "MouseX", text);
    ((InputBinding**)g_inputKeyBindings.data)[1025]->scale = scale;
    g_objectTable.InputClearKeyBindingChain(1026);
    strcpy(text, "TurnUp");
    g_objectTable.InputRegisterKeyBinding(1026, 0x140, text, scale, g_szEmptyString);
    if (g_invertMouse->checked)
        scale = -scale;
    sprintf(text, "TurnUp(Control: AnalogDevice, Scale=%.2f; Context: Game)", scale);
    g_pConfigIni->SetString("Input", "MouseY", text);
    if (g_filterMouse->checked)
        g_pConfigIni->SetString("Mouse", "Filter", "1");
    else
        g_pConfigIni->SetString("Mouse", "Filter", "0");
    ((InputBinding**)g_inputKeyBindings.data)[1026]->scale = scale;
    sprintf(menuScale, "%.2f", g_uiPointerScale);
    g_pConfigIni->SetString("Player", "MenuSens", menuScale);
    g_pConfigIni->Save("Shine.ini");
    if (g_inputChoice->selected != g_previousInput - 1) {
        Mouse()->Shutdown();
        static_cast<CSystemInterface*>(g_pEngineHost)->mouse = 0;
        SaveInputDevice(g_inputChoice->selected);
        if (!reinterpret_cast<CRealShineApp*>(g_pRealShineApp)->InitializeInputAndAudioDevices()) {
            SaveInputDevice(g_previousInput);
            if (!reinterpret_cast<CRealShineApp*>(g_pRealShineApp)->InitializeInputAndAudioDevices())
                g_pEngineHost->ErrorFormatted("Can't init input driver '%s'", g_mouseDriverName);
        } else {
            g_pConfigIni->Save("Shine.ini");
        }
    }
}

void UIBuildControlsSettingsWindow() {
    g_pControlsSettingsWindow = UIBuildWindowFromConfig("CSWnd");
    g_uiPointerScale = g_pConfigIni->GetFloat("Player", "MenuSens", 1);
    if (g_uiPointerScale < 1)
        g_uiPointerScale = 1;
    g_controlsDescription = UIBuildLabelFromConfig("CSDL");
    g_pControlsSettingsWindow->AddChild(g_controlsDescription);
    g_inputChoice = UIBuildChoiceControlFromConfig("CSDCB");
    g_inputChoice->Append("Standart");
    g_inputChoice->Append("DirectInput");
    g_inputChoice->Append("Act-Labs GS");
    g_pControlsSettingsWindow->AddChild(g_inputChoice);
    g_tabMouse = BuildUIMessageReceiverFromConfig("CSMB");
    g_pControlsSettingsWindow->AddChild(g_tabMouse);
    g_tabMouse->onClick = UIShowPrimaryControlBindingsPage;
    g_tabWeapons = BuildUIMessageReceiverFromConfig("CSWB");
    g_pControlsSettingsWindow->AddChild(g_tabWeapons);
    g_tabWeapons->onClick = SwitchControlsTabTwoCallback;
    g_tabMisc = BuildUIMessageReceiverFromConfig("CSMiscB");
    g_pControlsSettingsWindow->AddChild(g_tabMisc);
    g_tabMisc->onClick = SwitchControlsTabThreeCallback;
    g_tabTaunts = BuildUIMessageReceiverFromConfig("TauntsB");
    g_pControlsSettingsWindow->AddChild(g_tabTaunts);
    g_tabTaunts->onClick = SwitchControlsTabOneCallback;
    g_tabAdvanced = BuildUIMessageReceiverFromConfig("CSAdvB");
    g_pControlsSettingsWindow->AddChild(g_tabAdvanced);
    g_tabAdvanced->onClick = SwitchControlsTabFourCallback;
    g_bindingP1 = UIBuildKeyBindingControlFromConfig("P1");
    g_bindingP1->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP1);
    g_bindingP2 = UIBuildKeyBindingControlFromConfig("P2");
    g_bindingP2->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP2);
    g_bindingP3 = UIBuildKeyBindingControlFromConfig("P3");
    g_bindingP3->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP3);
    g_bindingP4 = UIBuildKeyBindingControlFromConfig("P4");
    g_bindingP4->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP4);
    g_bindingP5 = UIBuildKeyBindingControlFromConfig("P5");
    g_bindingP5->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP5);
    g_bindingP6 = UIBuildKeyBindingControlFromConfig("P6");
    g_bindingP6->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP6);
    g_bindingP7 = UIBuildKeyBindingControlFromConfig("P7");
    g_bindingP7->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP7);
    g_bindingP8 = UIBuildKeyBindingControlFromConfig("P8");
    g_bindingP8->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP8);
    g_bindingP9 = UIBuildKeyBindingControlFromConfig("P9");
    g_bindingP9->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP9);
    g_bindingP10 = UIBuildKeyBindingControlFromConfig("P10");
    g_bindingP10->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP10);
    g_bindingP11 = UIBuildKeyBindingControlFromConfig("P11");
    g_bindingP11->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP11);
    g_bindingP12 = UIBuildKeyBindingControlFromConfig("P12");
    g_bindingP12->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP12);
    g_bindingP13 = UIBuildKeyBindingControlFromConfig("P13");
    g_bindingP13->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP13);
    g_bindingP14 = UIBuildKeyBindingControlFromConfig("P14");
    g_bindingP14->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP14);
    g_bindingP15 = UIBuildKeyBindingControlFromConfig("P15");
    g_bindingP15->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP15);
    g_bindingP16 = UIBuildKeyBindingControlFromConfig("P16");
    g_bindingP16->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP16);
    g_bindingP17 = UIBuildKeyBindingControlFromConfig("P17");
    g_bindingP17->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP17);
    g_bindingP18 = UIBuildKeyBindingControlFromConfig("P18");
    g_bindingP18->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP18);
    g_bindingP19 = UIBuildKeyBindingControlFromConfig("P19");
    g_bindingP19->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP19);
    g_bindingP20 = UIBuildKeyBindingControlFromConfig("P20");
    g_bindingP20->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP20);
    g_mouseCaption = UIBuildLabelFromConfig("MSC");
    g_pControlsSettingsWindow->AddChild(g_mouseCaption);
    g_menuCaption = UIBuildLabelFromConfig("MenSC");
    g_pControlsSettingsWindow->AddChild(g_menuCaption);
    g_mouseValue = UIBuildLabelFromConfig("MSL");
    g_pControlsSettingsWindow->AddChild(g_mouseValue);
    g_mouseSensitivity = UIBuildWrappedTextScrollbarFromConfig("MSS");
    InputBinding* binding = ((InputBinding**)g_inputKeyBindings.data)[1025];
    if (binding)
        g_mouseSensitivity->SetValue((int)(binding->scale * 10));
    else
        g_mouseSensitivity->SetValue(1);
    UpdateControlsSensitivityLabel();
    g_mouseSensitivity->onChange = UpdateControlsSensitivityLabel;
    g_mouseSensitivity->SetPageStep(1);
    g_pControlsSettingsWindow->AddChild(g_mouseSensitivity);
    g_menuValue = UIBuildLabelFromConfig("MenSL");
    g_pControlsSettingsWindow->AddChild(g_menuValue);
    g_menuSensitivity = UIBuildWrappedTextScrollbarFromConfig("MenSS");
    g_menuSensitivity->SetValue((int)((g_uiPointerScale - 1) * 10));
    UpdateMenuSensitivityLabelAndCvar();
    g_menuSensitivity->onChange = UpdateMenuSensitivityLabelAndCvar;
    g_menuSensitivity->SetPageStep(1);
    g_pControlsSettingsWindow->AddChild(g_menuSensitivity);
    g_invertMouse = BuildUIEditOrLabelControlFromConfig("IM");
    binding = ((InputBinding**)g_inputKeyBindings.data)[1026];
    if (binding && binding->scale < 0.0)
        CheckOption(g_invertMouse);
    g_pControlsSettingsWindow->AddChild(g_invertMouse);
    g_filterMouse = BuildUIEditOrLabelControlFromConfig("FM");
    if ((int)ConsoleVariableGetNumericValueByName("m_filter"))
        CheckOption(g_filterMouse);
    g_pControlsSettingsWindow->AddChild(g_filterMouse);
    g_bindingP29 = UIBuildKeyBindingControlFromConfig("P29");
    g_bindingP29->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP29);
    g_bindingP30 = UIBuildKeyBindingControlFromConfig("P30");
    g_bindingP30->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP30);
    g_bindingP31 = UIBuildKeyBindingControlFromConfig("P31");
    g_bindingP31->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP31);
    g_bindingP32 = UIBuildKeyBindingControlFromConfig("P32");
    g_bindingP32->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP32);
    g_bindingP33 = UIBuildKeyBindingControlFromConfig("P33");
    g_bindingP33->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP33);
    g_bindingP34 = UIBuildKeyBindingControlFromConfig("P34");
    g_bindingP34->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP34);
    g_bindingP35 = UIBuildKeyBindingControlFromConfig("P35");
    g_bindingP35->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP35);
    g_bindingP36 = UIBuildKeyBindingControlFromConfig("P36");
    g_bindingP36->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP36);
    g_bindingP37 = UIBuildKeyBindingControlFromConfig("P37");
    g_bindingP37->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP37);
    g_bindingP38 = UIBuildKeyBindingControlFromConfig("P38");
    g_bindingP38->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP38);
    g_bindingP39 = UIBuildKeyBindingControlFromConfig("P39");
    g_bindingP39->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP39);
    g_bindingP40 = UIBuildKeyBindingControlFromConfig("P40");
    g_bindingP40->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP40);
    g_bindingP41 = UIBuildKeyBindingControlFromConfig("P41");
    g_bindingP41->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP41);
    g_bindingP42 = UIBuildKeyBindingControlFromConfig("P42");
    g_bindingP42->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP42);
    g_bindingP43 = UIBuildKeyBindingControlFromConfig("P43");
    g_bindingP43->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP43);
    g_bindingP44 = new UIKeyBindingControl(
        g_uiLayout->GetInteger("P44", "X", 0), g_uiLayout->GetInteger("P44", "Y", 0),
        g_uiLayout->GetInteger("P44", "H", 0),
        &g_layoutBindings[g_uiLayout->GetInteger("P44", "Action", 100)],
        g_uiLayout->GetString("P44", "Name", "None"),
        g_uiLayout->GetString("P44", "Text", "None"), "message");
    g_bindingP44->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP44);
    g_bindingP45 = new UIKeyBindingControl(
        g_uiLayout->GetInteger("P45", "X", 0), g_uiLayout->GetInteger("P45", "Y", 0),
        g_uiLayout->GetInteger("P45", "H", 0),
        &g_layoutBindings[g_uiLayout->GetInteger("P45", "Action", 100)],
        g_uiLayout->GetString("P45", "Name", "None"),
        g_uiLayout->GetString("P45", "Text", "None"), "teammessage");
    g_bindingP45->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP45);
    g_bindingP46 = UIBuildKeyBindingControlFromConfig("P46");
    g_bindingP46->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP46);
    g_bindingP47 = new UIKeyBindingControl(
        g_uiLayout->GetInteger("P47", "X", 0), g_uiLayout->GetInteger("P47", "Y", 0),
        g_uiLayout->GetInteger("P47", "H", 0),
        &g_layoutBindings[g_uiLayout->GetInteger("P47", "Action", 100)],
        g_uiLayout->GetString("P47", "Name", "None"),
        g_uiLayout->GetString("P47", "Text", "None"), "botcommand");
    g_bindingP47->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP47);
    g_bindingP48 = new UIKeyBindingControl(
        g_uiLayout->GetInteger("P48", "X", 0), g_uiLayout->GetInteger("P48", "Y", 0),
        g_uiLayout->GetInteger("P48", "H", 0),
        &g_layoutBindings[g_uiLayout->GetInteger("P48", "Action", 100)],
        g_uiLayout->GetString("P48", "Name", "None"),
        g_uiLayout->GetString("P48", "Text", "None"), "taunt");
    g_bindingP48->onChange = LoadAllKeyBindingControlsCallback;
    g_pControlsSettingsWindow->AddChild(g_bindingP48);
    g_pControlsSettingsWindow->AddChild(new UIActionButton(
        Width(g_pControlsSettingsWindow) - g_rightInset,
        Height(g_pControlsSettingsWindow) - 51, g_cancelWidth, 21,
        Localized(NameHandle("Cancel", 0)), 3));
    g_controlsApply = new UIActionButton(Width(g_pControlsSettingsWindow) - g_leftInset,
        Height(g_pControlsSettingsWindow) - 51, g_okWidth, 21,
        Localized(NameHandle("Ok", 0)), 3);
    g_controlsApply->onClick = ApplyControlsSettingsCallback;
    g_pControlsSettingsWindow->AddChild(g_controlsApply);
    g_taunt1 = UIBuildLabelFromConfig("TAU1L");
    g_pControlsSettingsWindow->AddChild(g_taunt1);
    g_taunt2 = UIBuildLabelFromConfig("TAU2L");
    g_pControlsSettingsWindow->AddChild(g_taunt2);
    g_taunt3 = UIBuildLabelFromConfig("TAU3L");
    g_pControlsSettingsWindow->AddChild(g_taunt3);
    g_taunt4 = UIBuildLabelFromConfig("TAU4L");
    g_pControlsSettingsWindow->AddChild(g_taunt4);
    g_taunt5 = UIBuildLabelFromConfig("TAU5L");
    g_pControlsSettingsWindow->AddChild(g_taunt5);
    g_taunt6 = UIBuildFramedTextEditFromConfig("TAU1E");
    g_pControlsSettingsWindow->AddChild(g_taunt6);
    g_taunt6->SetText(Localized(NameHandle("TAU_STR1", 0)));
    g_taunt7 = UIBuildFramedTextEditFromConfig("TAU2E");
    g_pControlsSettingsWindow->AddChild(g_taunt7);
    g_taunt7->SetText(Localized(NameHandle("TAU_STR2", 0)));
    g_taunt8 = UIBuildFramedTextEditFromConfig("TAU3E");
    g_pControlsSettingsWindow->AddChild(g_taunt8);
    g_taunt8->SetText(Localized(NameHandle("TAU_STR3", 0)));
    g_taunt9 = UIBuildFramedTextEditFromConfig("TAU4E");
    g_pControlsSettingsWindow->AddChild(g_taunt9);
    g_taunt9->SetText(Localized(NameHandle("TAU_STR4", 0)));
    g_taunt10 = UIBuildFramedTextEditFromConfig("TAU5E");
    g_pControlsSettingsWindow->AddChild(g_taunt10);
    g_taunt10->SetText(Localized(NameHandle("TAU_STR5", 0)));
    UIShowPrimaryControlBindingsPage();
}

void UIBuildSinglePlayerMissionWindow() {
    g_currentMission = 0;
    g_missionWindow = UIBuildWindowFromConfig("SGWnd");
    g_missionWindow->AddChild(UIBuildLabelFromConfig("MM"));
    g_missionWindow->AddChild(UIBuildLabelFromConfig("GL"));
    g_missionLevel = UIBuildChoiceControlFromConfig("GLRB");
    g_missionLevel->Append(LookupDifficulty(NameHandle("EASY", 0)));
    g_missionLevel->Append(LookupDifficulty(NameHandle("MEDIUM", 0)));
    g_missionLevel->Append(LookupDifficulty(NameHandle("HARD", 0)));
    g_missionLevel->Append(Localized(NameHandle("Impossible", 0)));
    g_missionWindow->AddChild(g_missionLevel);
    g_missionPreview = BuildUIImageControlFromConfig("MP");
    g_missionWindow->AddChild(g_missionPreview);
    g_missionName = UIBuildLabelFromConfig("MN");
    g_missionWindow->AddChild(g_missionName);
    g_missionBrief = UIBuildLabelFromConfig("MMiss");
    SetAutoSize(g_missionBrief, false);
    SetAlignment(g_missionBrief, 1);
    g_missionWindow->AddChild(g_missionBrief);
    g_prevMission = BuildUIMessageReceiverControlType1("PM");
    g_missionWindow->AddChild(g_prevMission);
    g_prevMission->onClick = SelectPrevSinglePlayerMissionCallback;
    g_nextMission = BuildUIMessageReceiverControlType1("NM");
    g_missionWindow->AddChild(g_nextMission);
    g_nextMission->onClick = SelectNextSinglePlayerMissionCallback;
    g_missionWindow->AddChild(new UIActionButton(Width(g_missionWindow) - g_quitInset,
        Height(g_missionWindow) - 51, g_quitWidth, 21,
        Localized(NameHandle("Quit", 0)), 3));
    g_startMission = BuildUIMessageReceiverFromConfig("SGSB");
    g_startMission->onClick = StartSinglePlayerMissionCallback;
    g_missionWindow->AddChild(g_startMission);
}

void UIBuildControlsWindow() {
    char text[256];
    strcpy(text, LookupLabel(NameHandle("CPW", 0)));
    g_pUiWinControls = UIBuildWindowFromConfig("ConWnd");
    UILabel* caption = new UILabel((Width(g_pUiWinControls) - Menu().TextWidth(text)) / 2,
                                    20, text, UIColor4(0, 0, 0, 1), true);
    caption->font = 3;
    g_pUiWinControls->AddChild(caption);
    g_returnToMenu = new UIActionButton(Width(g_pUiWinControls) - g_rightInset,
        Height(g_pUiWinControls) - 51, g_cancelWidth, 21,
        Localized(NameHandle("OTM", 0)), 3);
    g_pUiWinControls->AddChild(g_returnToMenu);
    g_returnToMenu->onClick = AppendDisconnectCommandOnClick;
}

void UIBuildCalibrationWindows() {
    g_pUiWinCalibration = UIBuildWindowFromConfig("CalWnd");
    g_primaryAxisLabel = UIBuildLabelFromConfig("CalG1C");
    g_secondaryAxisLabel = UIBuildLabelFromConfig("CalG2C");
    g_primaryAxisButton = BuildUIMessageReceiverFromConfig("CalB1");
    g_secondaryAxisButton = BuildUIMessageReceiverFromConfig("CalB2");
    g_pUiWinCalibration->AddChild(g_primaryAxisButton);
    g_pUiWinCalibration->AddChild(g_secondaryAxisButton);
    g_pUiWinCalibration->AddChild(g_primaryAxisLabel);
    g_pUiWinCalibration->AddChild(g_secondaryAxisLabel);
    UIActionButton* ok = new UIActionButton(Width(g_pUiWinCalibration) - g_leftInset,
        Height(g_pUiWinCalibration) - 51, g_okWidth, 21,
        ButtonLabel(NameHandle("Ok", 0)), 3);
    g_pUiWinCalibration->AddChild(ok);
    g_axisWindow = new UIFrameWindow(-60, -20, (int)UIExtent(g_uiWidth).value + 80,
        (int)UIExtent(g_uiHeight).value + 40, g_szEmptyString, true);
    UIImageDescriptor outside, inside, target;
    strcpy(outside.name, "White");
    strcpy(inside.name, "White");
    outside.x = 0;
    outside.y = 0;
    outside.width = (int)g_uiWidth;
    outside.height = (int)g_uiHeight;
    outside.color[0] = 0;
    outside.color[1] = 0;
    outside.color[2] = 0;
    outside.color[3] = 1;
    inside.x = 0;
    inside.y = 0;
    inside.width = (int)ScreenSize().width;
    inside.height = (int)ScreenSize().height;
    inside.color[0] = 0;
    inside.color[1] = 0;
    inside.color[2] = 0;
    inside.color[3] = 1;
    g_axisWindow->SetImages(&outside, &inside);
    strcpy(target.name, "Target");
    target.x = 0;
    target.y = 0;
    target.width = target.height = 128;
    target.SetColor(1);
    g_uiCalibrationTarget = new UIImageControl(0, 0, &target);
    // Both buttons are added twice, with the click handler set between calls.
    UIFramedButton* cancel = g_axisCancel = new UIFramedButton(Width(g_axisWindow) - 131,
        Height(g_axisWindow) - 80, 0, 0, Localized(NameHandle("Cancel", 0)), 3, 0);
    g_axisWindow->AddChild(cancel);
    cancel->onClick = CancelAxisCalibrationCallback;
    g_axisWindow->AddChild(cancel);
    UIFramedButton* confirm = g_axisConfirm = new UIFramedButton(Width(g_axisWindow) - 201,
        Height(g_axisWindow) - 80, 0, 0, Localized(NameHandle("Ok", 0)), 3, 0);
    g_axisWindow->AddChild(confirm);
    confirm->onClick = ConfirmAxisCalibrationCallback;
    g_axisWindow->AddChild(confirm);
    g_axisWindow->AddChild(g_uiCalibrationTarget);
    UILabel* text = UIBuildLabelFromConfig("CalText");
    text->font = 0;
    text->autoSize = false;
    text->Rebuild();
    g_axisWindow->AddChild(text);
    g_uiCalibrationLabel = new UILabel(20, 200, Localized(NameHandle("CalDone", 0)),
                                         UIColor4(1, 0, 0, 1), true);
    g_axisWindow->AddChild(g_uiCalibrationLabel);
}

void ParseMapEntitiesForServerWindow(int filter) {
    char path[128], title[128], pattern[128];
    CommandFindData file;
    int assault = 0, controlPoint = 0, flags;
    for (int i = 0; i < 256; i++)
        g_server.objectBuckets[i].Reset();
    ConsoleStrings& names = static_cast<ConsoleStrings&>(g_newServerMapNames);
    names.Reset();
    g_mapList->Clear();
    g_pRealShineApp->BuildPath(g_menuMapPatterns[0], g_mapsPath, pattern);
    PathCopyWithBackslashes(pattern, pattern);
    long search = _findfirst(pattern, &file);
    if (search == -1)
        return;
    int index = 0;
    do {
        if ((file.attributes & 16) || file.name[0] == '.')
            continue;
        g_idealFallbackPool.ServerInitializeGameImportsAndItemCount();
        strcpy(path, g_mapsPath);
        // The original checks the terminator and appends the slash in either case.
        if (path[strlen(path)] != '\\' || path[strlen(path)] != '/')
            strcat(path, "/");
        strcat(path, file.name);
        _iobuf* fp = fopen(path, "r");
        if (!fp)
            continue;
        fseek(fp, 0, 2);
        long length = ftell(fp);
        if (!length) {
            fclose(fp);
            continue;
        }
        fclose(fp);
        CResourceFile* map = new CResourceFile(path);
        strcpy(title, "\b255 255 0 255| {No name}");
        int header[2];
        if (!map->ResourceFileOpenAndReadDirectory(1))
            strcpy(title, "\b255 0 0 255| (Isn't map file)");
        else {
            if (map->ReadNamedIntoBuffer("SHeader", header) != 8) {
                strcpy(title, "Isn't slv file");
                goto cleanup;
            }
            for (int j = 0; j < 2; ++j)
                header[j] = g_pfnLittle_long(header[j]);
            if (header[0] != 0x50534253) {
                strcpy(title, "Isn't slv file");
                goto cleanup;
            }
            if (header[1] != 50 && header[1] != 51) {
                strcpy(title, "Wrong version");
                goto cleanup;
            }
            map->ReadNamedToCache("SObjects");
            char* data = (char*)map->GetNamedBuffer("SObjects");
            g_allowMapCvarOverrides = 0;
            flags = 0;
            controlPoint = 0;
            assault = 0;
            CSObjectParser parser;
            while (1) {
                if (!data)
                    break;
                CEntity* entity = ServerAllocateGenericIndexedObject();
                parser.Reset();
                data = parser.Parse(data);
                entity->ApplyMapKeyValuePairs(&parser);
                if (entity->className && !_stricmp(entity->className, "worldspawn")) {
                    if (entity->message)
                        strcpy(title, entity->message);
                    ++flags;
                } else if ((entity->className && !_stricmp(entity->className, "team_CTF_blueflag")) ||
                           (entity->className && !_stricmp(entity->className, "team_CTF_redflag"))) {
                    ++flags;
                }
                if (entity->className && !_stricmp(entity->className, "team_cpoint"))
                    controlPoint = 1;
                if (entity->className && !_stricmp(entity->className, "item_assault"))
                    assault = 1;
                int number = entity->number;
                entity->ServerDestroyIndexedObject();
                g_entityFreeTimes[number] = g_flServer_game_time - 2.1;
            }
            g_allowMapCvarOverrides = 1;
        }
        if ((filter == 1 && flags == 1 && !controlPoint) ||
            (filter == 2 && flags >= 3) || (filter == 3 && assault == 1) ||
            (filter == 4 && controlPoint == 1)) {
            names.Push((char*)AllocateAviObject(strlen(file.name) + 1));
            strncpy(names[index], file.name, strlen(file.name) - 4);
            names[index][strlen(file.name) - 4] = 0;
            // VC6 keeps both branches even though title is a local array.
            if (title)
                g_mapList->Append(title);
            else
                g_mapList->Append(file.name);
            ++index;
        }
cleanup:
        map->Clear();
        if (map) {
            map->Release();
            operator delete(map);
        }
    } while (_findnext(search, &file) != -1);
    UIUpdateServerMapPreview();
}
