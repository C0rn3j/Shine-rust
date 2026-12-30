#ifndef SHINE_UI_CREDITS_H
#define SHINE_UI_CREDITS_H

#include "ui_lists.h"
#include "config.h"
#include "loading_text.h"

struct MissionMenu : UiComposite {
    void UiShowMissionResult(int result);
};

struct UIFontContainer : UIComponentContainer {
    int UIFontGenerateGlyphOffsetFile(int index);
};

struct UIFontMetrics {
    char fields00[0x54];
    int spacing, field58, spaceWidth;
};

struct UIPrintDisplay {
    virtual void Slot00();
    virtual void Slot04();
    virtual void Slot08();
    virtual void Glyph(int ch, int x, int y, float* color, float sx, float sy);
    virtual void SelectFont(int font);
    virtual void Slot14();
    virtual UIFontMetrics* Font();
    virtual void Slot1c();
    virtual int Advance(int ch);
    virtual int Width(int ch);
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
    virtual void Slot90();
    virtual void DrawImage(unsigned handle, UIRect* dest, UIRect* source, float* color);
    virtual void Slot98();
    virtual void Slot9c();
    virtual void BeginUI();
    virtual void EndUI(int);
    virtual void SlotA8();
    virtual int LoadFontImage(const char*, int);
    virtual int GetImageData(int handle, int** pixels, int* width, int* height, int* format);
};

extern "C" {
struct _iobuf;
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
__declspec(dllimport) unsigned __cdecl fwrite(const void*, unsigned, unsigned, _iobuf*);
extern UIPrintDisplay* g_pIRender3D;
extern char g_szEmptyString[];
void* __cdecl memset(void*, int, unsigned);
void* __cdecl memcpy(void*, const void*, unsigned);
int __cdecl strcmp(const char*, const char*);
char* __cdecl strcpy(char*, const char*);
unsigned __cdecl strlen(const char*);
__declspec(dllimport) long __cdecl strtol(const char*, char**, int);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) int __cdecl vsprintf(char*, const char*, char*);
__declspec(dllimport) int __cdecl sscanf(const char*, const char*, ...);
void* __cdecl AllocateAviObject(unsigned);
float __cdecl ConsoleVariableGetNumericValueByName(char*);
char* __cdecl ConsoleVariableGetStringByName(char*);
}

extern UiComposite g_uiComposite;
extern float g_uiWidth, g_uiHeight;
extern CConfigFile *g_pConfigIni, *g_uiLayout;
extern UIWindow *g_uiDesktop, *g_pUiWinWelcome, *g_uiMessageWindow;
extern UIWindow *g_pUiWinCredits, *g_pUiWinMapRules, *g_pUiWinSoundOptions;
extern UILabel *g_creditName, *g_creditJob1, *g_creditJob2, *g_mapRulesLabel;
extern UIImageControl* g_pUiImgMapRulesMap;
extern UICheckBox* g_welcomeCheck;
extern int g_okWidth, g_rightInset, g_cancelWidth, g_leftInset, g_quitWidth, g_quitInset;
extern int g_creditIndex, g_creditCount, g_creditFadeOut, g_creditStep;
extern float g_creditAlpha, g_creditTime;
extern ShineArray g_creditsStrings;

UIFrameWindow* UIBuildWindowFromConfig(const char*);
UILabel* UIBuildLabelFromConfig(const char*);
UIImageControl* BuildUIImageControlFromConfig(const char*);
UICheckBox* BuildUIEditOrLabelControlFromConfig(const char*);
UIFramedButton* BuildUIMessageReceiverFromConfig(const char*);
UIChoiceControl* UIBuildChoiceControlFromConfig(const char*);
UIHorizontalBar* UIBuildWrappedTextScrollbarFromConfig(const char*);
void ConfigWriteFormattedInteger(const char*, const char*, int);
void UIDrawFormattedTextUnclipped(UIComponentContainer*, float, float, float*,
                                  float, float, const char*, ...);
void UIDrawFormattedTextClipped(UIComponentContainer*, float, float, float*, UIRect*,
                                float, float, const char*, ...);

#endif
