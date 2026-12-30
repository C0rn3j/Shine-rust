#include "ui_label.h"
#include "cycle_timer.h"
#include "commands.h"
#include "config.h"

struct UIResource {
    int fields00[7];
    unsigned handle;
};

struct UIMenuDisplay {
    virtual void Slot00();
    virtual void Slot04();
    virtual void Slot08();
    virtual void Slot0c();
    virtual void SelectFont(int font);
    virtual void Slot14();
    virtual void Slot18();
    virtual void Slot1c();
    virtual void Slot20();
    virtual void Slot24();
    virtual void Slot28();
    virtual void Slot2c();
    virtual void Slot30();
    virtual void Slot34();
    virtual void Slot38();
    virtual void Slot3c();
    virtual void Slot40();
    virtual void Slot44();
    virtual void Slot48();
    virtual void Slot4c();
    virtual void Slot50();
    virtual void Slot54();
    virtual void Slot58();
    virtual void Slot5c();
    virtual void Slot60();
    virtual void Slot64();
    virtual void Slot68();
    virtual void Slot6c();
    virtual void Slot70();
    virtual void Slot74();
    virtual void Slot78();
    virtual void Slot7c();
    virtual void Slot80();
    virtual void Slot84();
    virtual void Slot88();
    virtual void Slot8c();
    virtual void DrawImage(const char*, UIRect*, UIRect*, float*);
    virtual void Slot94();
    virtual void Slot98();
    virtual void Slot9c();
    virtual void Begin2D();
    virtual void End2D(int);
    virtual void SlotA8();
    virtual void SlotAc();
    virtual void SlotB0();
    virtual void SlotB4();
    virtual void SlotB8();
    virtual void SlotBc();
    virtual void SlotC0();
    virtual void SlotC4();
    virtual void SlotC8();
    virtual void SlotCc();
    virtual void SlotD0();
    virtual void SlotD4();
    virtual void SlotD8();
    virtual void SlotDc();
    virtual void SlotE0();
    virtual void SlotE4();
    virtual void SlotE8();
    virtual void SlotEc();
    virtual void SlotF0();
    virtual UIResource* LoadImage(const char*, int, int, int);
};

extern "C" {
extern UIMenuDisplay* g_pIRender3D;
extern int g_serverState, g_nServer_active, g_nClient_game_type;
}

extern UiComposite g_uiComposite;
extern ClientRuntime g_clientRuntime;
extern CConfigFile* g_pConfigIni;
extern float g_uiWidth, g_uiHeight, g_uiPointerScale, g_uiLastInput, g_uiMarkTime;
extern int g_eKey_dest, g_uiDrawing, g_uiInputActive, g_uiMarkX, g_uiMarkY, g_uiCalibrationCount;
extern bool g_uiShowMark, g_uiCalibrating, g_uiMoveTarget;
extern UIWindow *g_uiMessageWindow, *g_pConsole_window, *g_pUiWinControls, *g_pUiWinInGameMenu;
extern UIWindow *g_pUiWinWelcome, *g_uiDesktop;
extern UIImageControl* g_uiCalibrationTarget;
extern UIControl* g_pUiBtnInGameQuit;
extern UIControl *g_pUiBtnInGameIgrab, *g_pUiBtnInGameIgrdb, *g_pUiBtnInGameIgjr, *g_pUiBtnInGameIgjb;
extern UILabel* g_uiCalibrationLabel;
extern "C" int firstMenu = 1;

struct UIMessageColor {
    float r, g, b, a;
};
void CloseModalMessageDialogCallback();
bool UIBuildModalMessageDialog(int, int, const char*, const char*, void (*)(), bool, bool,
                               UIMessageColor, bool);

struct UILocalizedText {
    int fields00[3];
    const char* text;
};

static inline const char* Localized(NameHandle name) {
    UILocalizedText* entry;
    if (name.index < Localization::overrides.count &&
        (entry = ((UILocalizedText**)Localization::overrides.data)[name.index]) != 0)
        return entry->text;
    return name.Text();
}

enum { MenuMain = 1, MenuInGame = 2, MenuConsole = 3, KeyDestMenu = 3 };

void UiComposite::UIMenuDispatchPointerMove(int x, int y) {
    int width = (int)g_uiWidth;
    int height = (int)g_uiHeight;
    pointerX += x * g_uiPointerScale;
    pointerY += y * g_uiPointerScale;
    if (pointerX < 0) pointerX = 0;
    if (pointerY < 0) pointerY = 0;
    if (pointerX > width) pointerX = width;
    if (pointerY > height) pointerY = height;
    if (menuState == MenuConsole)
        ((UIComponentContainer&)second).PointerMove(pointerX, pointerY);
    else
        ((UIComponentContainer&)first).PointerMove(pointerX, pointerY);
    if (x && y) {
        unsigned lo, hi;
        SHINE_READ_COUNTER(lo, hi)
        g_uiLastInput = SHINE_COUNTER_SECONDS(lo, hi);
        g_uiMessageWindow->Close();
        g_uiInputActive = 1;
    }
}

void UIDrawMenuOverlayFade() {
    UIRect dest, src;
    dest.x = g_uiMarkX;
    dest.y = g_uiMarkY;
    dest.width = src.width = 32;
    dest.height = src.height = 32;
    src.y = src.x = 0;
    g_pIRender3D->Begin2D();
    {
        float color[4];
        color[0] = color[1] = color[2] = color[3] = 1;
        g_pIRender3D->DrawImage("Mark", &dest, &src, color);
    }
    g_pIRender3D->End2D(0);
    if (g_uiCalibrating && g_uiMoveTarget) {
        unsigned lo, hi;
        SHINE_READ_COUNTER(lo, hi)
        if (SHINE_COUNTER_SECONDS(lo, hi) - g_uiMarkTime > 1.0) {
            if (g_uiCalibrationTarget->bounds.x > g_uiCalibrationTarget->bounds.y) {
                float width = g_uiWidth, height = g_uiHeight;
                g_uiCalibrationTarget->SetPosition((int)(width * .25f) - 64,
                                                    (int)(height * .75f) - 64);
            } else {
                float width = g_uiWidth, height = g_uiHeight;
                g_uiCalibrationTarget->SetPosition((int)(width * .75f) - 64,
                                                    (int)(height * .25f) - 64);
            }
            g_uiMoveTarget = false;
        }
    }
}

void UiComposite::UIMenuDispatchPointerPress(int x, int y, int button) {
    if (button == 0x407 || button == 0x408) {
        g_uiMarkX = x;
        g_uiMarkY = y;
        g_uiShowMark = true;
        if (g_uiCalibrating) {
            g_uiMoveTarget = true;
            ++g_uiCalibrationCount;
            unsigned lo, hi;
            SHINE_READ_COUNTER(lo, hi)
            g_uiMarkTime = SHINE_COUNTER_SECONDS(lo, hi);
            if (g_uiCalibrationCount > 5) {
                g_uiCalibrationLabel->SetText(Localized(NameHandle("CalDone", 0)));
            }
        }
    }
    if (menuState == MenuConsole)
        ((UIComponentContainer&)second).PointerDown(pointerX, pointerY, button);
    else
        ((UIComponentContainer&)first).PointerDown(pointerX, pointerY, button);
    // Keep this second sample scoped separately from the calibration name's cleanup.
    {
        unsigned lo, hi;
        SHINE_READ_COUNTER(lo, hi)
        g_uiLastInput = SHINE_COUNTER_SECONDS(lo, hi);
    }
    g_uiMessageWindow->Close();
    g_uiInputActive = 1;
}

void UiComposite::UIMenuDispatchPointerRelease(int x, int y, int button) {
    if (menuState == MenuConsole)
        ((UIComponentContainer&)second).PointerUp(pointerX, pointerY, button);
    else
        ((UIComponentContainer&)first).PointerUp(pointerX, pointerY, button);
    unsigned lo, hi;
    SHINE_READ_COUNTER(lo, hi)
    g_uiLastInput = SHINE_COUNTER_SECONDS(lo, hi);
    g_uiMessageWindow->Close();
    g_uiInputActive = 1;
}

void UiComposite::UIMenuDrawIfActive() {
    if (g_eKey_dest != KeyDestMenu || g_uiDrawing)
        return;
    g_uiDrawing = 1;
    if (g_uiShowMark)
        UIDrawMenuOverlayFade();
    if (menuState == MenuConsole)
        ((UIComponentContainer&)second).DrawWindowsAndCursor();
    else
        ((UIComponentContainer&)first).DrawWindowsAndCursor();
    g_uiDrawing = 0;
}

void UiComposite::UIMenuDispatchCharacter(int key) {
    if (g_serverState == 1)
        return;
    if (menuState == MenuConsole)
        ((UIComponentContainer&)second).Character(key);
    else
        ((UIComponentContainer&)first).Character(key);
    unsigned lo, hi;
    SHINE_READ_COUNTER(lo, hi)
    g_uiLastInput = SHINE_COUNTER_SECONDS(lo, hi);
    g_uiMessageWindow->Close();
    g_uiInputActive = 1;
}

void UiComposite::UiShowStatusMessage(const char* message) {
    if (!field45c)
        return;
    g_pIRender3D->SelectFont(3);
    int width = ((UIComponentContainer&)first).TextWidth(message) + 20;
    UIMessageColor red = { 1, 0, 0, 1 };
    UIBuildModalMessageDialog(width, 90, Localized(NameHandle("Status", 0)), message,
                              CloseModalMessageDialogCallback, 1, 0, red, 0);
}

void UiComposite::UIMenuDispatchKey(int key, int modifiers) {
    if (g_serverState == 1)
        return;
    unsigned lo, hi;
    SHINE_READ_COUNTER(lo, hi)
    g_uiLastInput = SHINE_COUNTER_SECONDS(lo, hi);
    g_uiMessageWindow->Close();
    if (menuState == MenuConsole)
        ((UIComponentContainer&)second).Key(key, modifiers);
    else
        ((UIComponentContainer&)first).Key(key, modifiers);
    g_uiInputActive = 1;
}

void UiComposite::UiSetMenuState(int state) {
    menuState = state;
    if (!field45c)
        return;
    if (g_eKey_dest == KeyDestMenu && state == MenuConsole)
        g_pConsole_window->Close();
    g_eKey_dest = KeyDestMenu;
    g_pUiWinControls->Close();
    if (menuState == MenuInGame) {
        if (g_clientRuntime.enabled != 2) {
            menuState = MenuMain;
            g_pUiWinInGameMenu->Close();
            return;
        }
        ((UIComponentContainer&)first).AddWindow(g_pUiWinInGameMenu, false);
        g_pUiWinInGameMenu->SetPosition(0, 0);
        g_pUiWinInGameMenu->SetSize(g_uiDesktop->bounds.width, g_uiDesktop->bounds.height);
        g_pUiBtnInGameQuit->SetPosition(
            g_pUiWinInGameMenu->bounds.width - g_pUiBtnInGameQuit->bounds.width - 10,
            g_pUiWinInGameMenu->bounds.height - g_pUiBtnInGameQuit->bounds.height - 30);
        if (g_nClient_game_type & 0x80) {
            g_pUiBtnInGameIgjr->Hide();
            g_pUiBtnInGameIgjb->Hide();
            g_pUiBtnInGameIgrab->Hide();
            g_pUiBtnInGameIgrdb->Hide();
            return;
        }
        if (g_nServer_active) {
            g_pUiBtnInGameIgrab->Show();
            g_pUiBtnInGameIgrdb->Show();
        } else {
            g_pUiBtnInGameIgrab->Hide();
            g_pUiBtnInGameIgrdb->Hide();
        }
        if (g_nClient_game_type >= 3 && g_nClient_game_type <= 6) {
            g_pUiBtnInGameIgjr->Show();
            g_pUiBtnInGameIgjb->Show();
        } else {
            g_pUiBtnInGameIgjr->Hide();
            g_pUiBtnInGameIgjb->Hide();
        }
    } else if (menuState == MenuConsole) {
        ((UIComponentContainer&)second).AddWindow(g_pConsole_window, false);
        g_pUiWinInGameMenu->Close();
    } else {
        if (firstMenu) {
            firstMenu = 0;
            if (g_pConfigIni->GetInteger("Player", "WelcomeWin", 1))
                ((UIComponentContainer&)g_uiComposite.first).SetModal(g_pUiWinWelcome, false);
            g_commandBuffer.CommandBufferAppendText("cd play 2\n");
        }
        g_pUiWinInGameMenu->Close();
    }
}

// The original leaves EAX unspecified when the display is unavailable.
#pragma warning(push)
#pragma warning(disable: 4715)
unsigned ResolveImage(UIImageDescriptor* image) {
    if (g_pIRender3D) {
        UIResource* resource = g_pIRender3D->LoadImage(image->name, -1, 6, 0);
        image->handle = resource->handle;
        return resource->handle;
    }
}
#pragma warning(pop)
