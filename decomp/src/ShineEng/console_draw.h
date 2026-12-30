#ifndef SHINE_ENGINE_CONSOLE_DRAW_H
#define SHINE_ENGINE_CONSOLE_DRAW_H

#include "startup.h"
#include "console_variables.h"
#include "ui_control.h"

// Private view of the nonvirtual drawing helpers. All storage is in CConsole.
struct ConsoleDraw : CConsole {
    void RenderConsoleBackgroundPanel(float percent);
    void RenderConsoleAutocompletePopup(int x, int y, int first, int end, int selected, int* width);
    void RenderConsoleWrappedLine(int left, int top, int right, int bottom, int first, int end,
                                  int lineHeight, int width);
    void RenderConsoleOutputLines(int percent);
    void RenderConsoleInputPrompt(int percent);
};
typedef char CheckConsoleDraw[sizeof(ConsoleDraw) == sizeof(CConsole) ? 1 : -1];

struct CommandEntry {
    CommandEntry* next;
    char* name;
    void (__cdecl* handler)();
};

struct ConsoleColor {
    float r, g, b, a;
    ConsoleColor() {}
    ConsoleColor(float red, float green, float blue, float alpha)
        : r(red), g(green), b(blue), a(alpha) {}
};

// Calls through ShineEng's display interface at 1046cbe8.
struct ConsoleDisplay {
    virtual void Slot00();
    virtual int DrawText(const char*, int flags, int color, int mode);
    virtual void Slot08(); virtual void Slot0c();
    virtual void SelectFont(int font);
    virtual void Slot14(); virtual void Slot18(); virtual void Slot1c();
    virtual void Slot20();
    virtual int GlyphHeight(int ch);
    virtual void Slot28(); virtual void Slot2c();
    virtual void Slot30(); virtual void Slot34(); virtual void Slot38(); virtual void Slot3c();
    virtual void Slot40(); virtual void Slot44(); virtual void Slot48(); virtual void Slot4c();
    virtual void Slot50(); virtual void Slot54();
    virtual void Clear(ConsoleColor, int);
    virtual void Slot5c();
    virtual void Slot60(); virtual void Slot64(); virtual void Slot68(); virtual void Slot6c();
    virtual void DrawLogo(int texture, int x, int y, int width, int height, int flags);
    virtual void Slot74(); virtual void Slot78(); virtual void Slot7c();
    virtual void DrawImage(int texture, UIRect* dest, UIRect* source, const ConsoleColor*, int mode);
    virtual void Slot84(); virtual void Slot88(); virtual void Slot8c();
    virtual void Slot90(); virtual void Slot94(); virtual void Slot98(); virtual void Slot9c();
    virtual void SlotA0(); virtual void SlotA4(); virtual void SlotA8();
    virtual int LoadTexture(const char* name, int flags);
    virtual void SlotB0();
    virtual void Capture(unsigned char* pixels);
    int width, height;
};

#endif
