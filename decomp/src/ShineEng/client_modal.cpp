#include "client_console_ui.h"

extern UICheckBox* g_layoutCheckBox;
extern UILabel* g_layoutLabel;
extern bool g_modalFlag;

// The config builder requests and clears 0x5b4 bytes. Only the inherited
// toggle fields are known, so keep the allocation extent separate from them.
inline void* UICheckBox::operator new(unsigned size) {
    return UIControl::operator new(size == sizeof(UICheckBox) ? 0x5b4 : size);
}

UICheckBox* BuildUIEditOrLabelControlFromConfig(const char* section) {
    g_layoutCheckBox = new UICheckBox(
        g_uiLayout->GetInteger(section, "X", 0), g_uiLayout->GetInteger(section, "Y", 0),
        g_uiLayout->GetInteger(section, "W", 0), g_uiLayout->GetInteger(section, "H", 0),
        g_uiLayout->GetString(section, "Text", "None"));
    return g_layoutCheckBox;
}

static inline UIColor4 LabelColor(const char* section) {
    float r = (float)g_uiLayout->GetInteger(section, "R", 0);
    float g = (float)g_uiLayout->GetInteger(section, "G", 0);
    float b = (float)g_uiLayout->GetInteger(section, "B", 0);
    float a = (float)g_uiLayout->GetInteger(section, "A", 1);
    return UIColor4(r, g, b, a);
}

UILabel* UIBuildLabelFromConfig(const char* section) {
    g_layoutLabel = new UILabel(
        g_uiLayout->GetInteger(section, "X", 0), g_uiLayout->GetInteger(section, "Y", 0),
        g_uiLayout->GetString(section, "Text", "None"), LabelColor(section), true);
    g_layoutLabel->SetSize(g_uiLayout->GetInteger(section, "W", 0),
                           g_uiLayout->GetInteger(section, "H", 0));
    g_layoutLabel->font = g_uiLayout->GetInteger(section, "Font", 2);
    return g_layoutLabel;
}

void ClearModalMessageDialogState() {
    g_modalDialog = 0;
}

static inline const char* DialogLabel(const NameHandle& name) {
    AppLocalizedText* entry;
    if (name.index < Localization::overrides.count &&
        (entry = ((AppLocalizedText**)Localization::overrides.data)[name.index]) != 0)
        return entry->text;
    return name.Text();
}

bool UIBuildModalMessageDialog(int width, int height, const char* title, const char* message,
                               void (*callback)(), bool modal, bool cancel, UIMessageColor color,
                               bool closeOnEscape) {
    g_modalFlag = false;
    if (g_modalDialog)
        return false;
    g_pIRender3D->SelectFont(3);
    g_modalDialog = new UIFrameWindow((int)GetWidthOfScreen() / 2 - width / 2,
        (int)GetHeightOfScreen() / 2 - height / 2, width, height, title, false);
    g_modalDialog->closeOnEscape = closeOnEscape;
    UILabel* label = new UILabel(width / 2 - Menu().TextWidth(message) / 2,
        height / 2 - Menu().GlyphWidth(message) / 2 - 20, message, &color.r, true);
    label->font = 3;
    g_modalDialog->onDestroy = ClearModalMessageDialogState;
    g_modalDialog->AddChild(label);

    UIActionButton* ok;
    if (cancel)
        ok = new UIActionButton(Width(g_modalDialog) - g_leftInset, Height(g_modalDialog) - 51,
                                g_okWidth, 0, ButtonLabel(NameHandle("Ok", 0)), 3);
    else
        ok = new UIActionButton(Width(g_modalDialog) - g_rightInset, Height(g_modalDialog) - 51,
                                g_cancelWidth, 0, DialogLabel(NameHandle("Ok", 0)), 3);
    ok->onClick = callback;
    g_modalDialog->AddChild(ok);
    if (cancel) {
        UIActionButton* back = new UIActionButton(Width(g_modalDialog) - g_rightInset,
            Height(g_modalDialog) - 51, g_cancelWidth, 21, DialogLabel(NameHandle("Cancel", 0)), 3);
        back->onClick = CloseModalMessageDialogCallback;
        g_modalDialog->AddChild(back);
    }
    if (modal)
        Menu().SetModal(g_modalDialog, false);
    else
        Menu().AddWindow(g_modalDialog, false);
    return true;
}

void AppendDisconnectCommandOnClick() {
    g_commandBuffer.CommandBufferAppendText("disconnect");
}

extern "C" void __cdecl UIConsoleAppendFormattedText(UiComposite*, const char* format, ...) {
    char text[1024];
    if (g_consoleOutput) {
        vsprintf(text, format, (char*)(&format + 1));
        g_consoleOutput->Append(text);
    }
}

void UpdateConsoleWindowChildLayout() {
    g_consoleOutput->SetSize(Width(g_pConsole_window) - 24, Height(g_pConsole_window) - 55);
    g_consoleInput->SetSize(Width(g_pConsole_window) - 10, 18);
    g_consoleInput->SetPosition(0, Height(g_pConsole_window) - 50);
    g_consoleMatches->SetPosition(0, Height(g_pConsole_window) - 150);
}
