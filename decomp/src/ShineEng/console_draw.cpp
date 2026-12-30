#include "console_draw.h"
#include "guard.h"
#include "path_host.h"
#include "image_pixels.h"
#include "cycle_timer.h"

struct _iobuf;
extern ClientRuntime g_clientRuntime;
extern int g_eKey_dest;
extern float g_uiSeconds;
extern char g_savePath[];
void CreateDirectoryTreeForPath(char*);

extern "C" {
extern ConsoleDisplay* g_pIRender3D;
extern int g_nScreen_cursor_x, g_nScreen_cursor_y;
extern NetworkCvar g_cvar_vid_Width, g_cvar_vid_Height;
extern NetworkCvar g_cvar_con_Enable, g_cvar_con_ScreenStatFont;
extern void* g_worldBsp;
extern int g_notificationTimes[];
extern int g_consoleValueWidth, g_consoleValueX;
extern char *g_consoleDownFrames[], *g_consoleUpFrames[];
void* __cdecl AllocateAviObject(unsigned);
void __cdecl EngineFreeIfNonNull(void*);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
void* __cdecl memcpy(void*, const void*, unsigned);
__declspec(dllimport) int __cdecl strncmp(const char*, const char*, unsigned);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) int __cdecl vsprintf(char*, const char*, char*);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
__declspec(dllimport) double __cdecl floor(double);
__declspec(dllimport) double __cdecl ceil(double);
}

static inline int DisplayWidth() { return g_pIRender3D->width; }
static inline int DisplayHeight() { return g_pIRender3D->height; }
static inline float FloatValue(NetworkCvar& variable) { return variable.numericValue; }

extern "C" void HandleScreenshotCommand() {
    char name[80], path[128];
    strcpy(name, "Shine00.tga");
    for (int i = 0; i <= 99; ++i) {
        name[5] = '0' + i / 10;
        name[6] = '0' + i % 10;
        g_pRealShineApp->BuildPath(name, g_savePath, path);
        if (!i)
            CreateDirectoryTreeForPath(g_savePath);
        _iobuf* file = fopen(path, "r");
        if (!file)
            break;
        fclose(file);
    }
    if (i == 100) {
        g_pEngineHost->PrintFormatted(3, "ScreenShot: Couldn't create a TGA (too many files)\n");
        return;
    }
    unsigned char* pixels = (unsigned char*)AllocateAviObject(DisplayWidth() * DisplayHeight() * 4);
    if (!pixels)
        g_pEngineHost->ErrorFormatted("CRealShineApp::mfScreenShot_f: Couldn't alloc buffer");
    g_pIRender3D->Capture(pixels);
    WriteTgaImageFile24(pixels, g_pIRender3D->width, g_pIRender3D->height, path);
    EngineFreeIfNonNull(pixels);
}

extern "C" int DrawFormattedRendererText(int flags, char* format, ...) {
    char text[512];
    vsprintf(text, format, (char*)(&format + 1));
    int result;
    if (!*text)
        result = g_pIRender3D->DrawText("\n", flags, -1, 1);
    else
        result = g_pIRender3D->DrawText(text, flags, -1, 1);
    if (g_nScreen_cursor_y < -20)
        result = 0;
    return result;
}

void CConsole::ClearAndInitialize() {
    if (g_pIRender3D)
        g_pIRender3D->Clear(ConsoleColor(0, 0, 0, 1), 0);
    if (!drawBackground)
        active = 0;
}

void CConsole::ResetViewport() {
    notifyCount = 0;
    lineCount = 0;
    scrollLine = 0;
    inputCursor = 0;
    for (int i = 0; i < maxNotifyLines; ++i)
        notifyLines[i][0] = 0;
}

void CConsole::ConsoleLoadInterfaceLogo() {
    if (g_pIRender3D)
        logoTexture = g_pIRender3D->LoadTexture("Interface/logo", 0);
}

void ConsoleDraw::RenderConsoleBackgroundPanel(float percent) {
    if (logoTexture == -1)
        ConsoleLoadInterfaceLogo();
    if (percent != 100.0f && drawBackground) {
        ConsoleColor color(0, 0, 0, 1);
        color.r = backColor[0];
        color.g = backColor[1];
        color.b = backColor[2];
        g_pIRender3D->Clear(color, 1);
    }
    g_pIRender3D->DrawLogo(logoTexture, 0,
        (float)(int)(g_cvar_vid_Height.numericValue * percent * 0.01f - g_cvar_vid_Height.numericValue),
        g_cvar_vid_Width.integerValue, g_cvar_vid_Height.integerValue, 0);
}

// The first pass measures the columns. The second draws text over the tiled panel.
void ConsoleDraw::RenderConsoleAutocompletePopup(int x, int y, int first, int end, int selected, int* width) {
    char text[128], tab[128];
    g_nScreen_cursor_y = y;
    int texture = g_pIRender3D->LoadTexture("T00/white", 101);
    for (int i = first; i < end; ++i) {
        g_nScreen_cursor_x = x;
        if (selected == i) {
            ConsoleColor color(0, 0, 1, 0.5f);
            UIRect dest, source;
            dest.x = x - 1;
            dest.y = g_nScreen_cursor_y;
            dest.width = *width - 8;
            dest.height = g_pIRender3D->GlyphHeight('0');
            source.x = source.y = 0;
            source.width = source.height = 64;
            g_pIRender3D->DrawImage(texture, &dest, &source, &color, 3);
        }
        unsigned r, g, b;
        ConsoleCompletion* item = &matches[i];
        GetConsoleAutocompleteItemColor(item, &r, &g, &b);
        sprintf(text, "\\b%i/%i/%i/%i|", r, g, b, 255);
        strcat(text, (item->type & 1) ? item->variable->name : item->command->name);
        if (selected >= 0 && (item->type & 1) && g_consoleValueX >= 0) {
            sprintf(tab, "\\t%i ", g_consoleValueX);
            strcat(text, tab);
            strcat(text, item->variable->stringValue);
        }
        strcat(text, "\n");
        g_pIRender3D->DrawText(text, 1, -1, 1);
        if (selected < 0 && g_nScreen_cursor_x > *width)
            *width = g_nScreen_cursor_x;
    }
    if (selected < 0 && g_cvar_vid_Width.numericValue >= 512.0f) {
        g_consoleValueX = *width + 16;
        g_consoleValueWidth = 0;
        for (i = first; i < end; ++i) {
            if (matches[i].type & 1) {
                g_nScreen_cursor_x = x;
                g_nScreen_cursor_y = y;
                strcpy(text, matches[i].variable->stringValue);
                g_pIRender3D->DrawText(text, 1, -1, 1);
                if (g_nScreen_cursor_x - x > g_consoleValueWidth)
                    g_consoleValueWidth = g_nScreen_cursor_x - x;
            }
        }
        *width += g_consoleValueWidth + 16;
    } else {
        g_consoleValueWidth = 0;
        g_consoleValueX = -1;
    }
}

static inline void DrawWithWhite(int texture, UIRect* dest, UIRect* source, int flags) {
    ConsoleColor white;
    white.r = white.g = white.b = white.a = 1;
    g_pIRender3D->DrawImage(texture, dest, source, &white, flags);
}

void ConsoleDraw::RenderConsoleWrappedLine(int left, int top, int right, int bottom, int first, int end,
                                            int lineHeight, int width) {
    UIRect dest, source;
    int x = left;
    int columns = (int)ceil((right - left) / 64.0);
    int rows = (int)ceil((bottom - top) / 64.0);
    if (columns < 2)
        columns = 2;
    if (rows < 2)
        rows = 2;
    int y = bottom - rows * 64;
    int rowY = y;
    int height = rows * 64;
    dest.width = dest.height = 64;
    source.width = source.height = 64;
    int texture = g_pIRender3D->LoadTexture("Interface/hintbox", 0);
    for (int row = 0; row < rows; rowY += 64, ++row) {
        int colX = left;
        for (int col = 0; col < columns; colX += 64, ++col) {
            if (col == 0) {
                source.x = 0;
                if (row == 0)
                    source.y = 0;
                else
                    source.y = row == rows - 1 ? 128 : 64;
            } else if (row == 0) {
                source.y = 0;
                source.x = col == columns - 1 ? 128 : 64;
            } else if (row == rows - 1) {
                if (col == columns - 1)
                    source.x = source.y = 128;
                else {
                    source.y = 128;
                    source.x = 64;
                }
            } else if (col == columns - 1) {
                source.x = 128;
                source.y = 64;
            } else {
                source.x = source.y = 64;
            }
            dest.x = colX;
            dest.y = rowY;
            DrawWithWhite(texture, &dest, &source, 0);
        }
    }
    top = y + (height - (end - first) * lineHeight) / 2 - 8;
    int panelWidth = columns * 64;
    left += (panelWidth - width) / 2 + 10;
    if (g_consoleValueX >= 0)
        g_consoleValueX += (left - right + panelWidth) / 4;
    RenderConsoleAutocompletePopup(left, top, first, end, selectedIndex, &width);
    char path[64];
    if (end < matchCount) {
        unsigned lo, hi;
        SHINE_READ_COUNTER(lo, hi)
        strcpy(path, "Interface/");
        strcat(path, g_consoleDownFrames[(int)(SHINE_COUNTER_SECONDS(lo, hi) * 1000.0) / 100 % 13]);
        texture = g_pIRender3D->LoadTexture(path, 0);
        source.x = source.y = 0;
        source.width = source.height = -1;
        dest.x = panelWidth + x - 40;
        dest.y = y + height - 40;
        dest.width = 26;
        dest.height = 28;
        DrawWithWhite(texture, &dest, &source, 1);
    }
    if (scrollOffset) {
        unsigned lo, hi;
        SHINE_READ_COUNTER(lo, hi)
        strcpy(path, "Interface/");
        strcat(path, g_consoleUpFrames[(int)(SHINE_COUNTER_SECONDS(lo, hi) * 1000.0) / 100 % 13]);
        texture = g_pIRender3D->LoadTexture(path, 0);
        source.x = source.y = 0;
        source.width = source.height = -1;
        dest.x = panelWidth + x - 40;
        dest.y = y + 8;
        dest.width = 26;
        dest.height = 28;
        DrawWithWhite(texture, &dest, &source, 1);
    }
    texture = g_pIRender3D->LoadTexture("T00/white", 101);
    ConsoleColor shadow(0, 0, 0, 0.4f);
    dest.x = panelWidth + x;
    dest.y = y + 16;
    source.x = source.y = 0;
    source.width = source.height = 64;
    dest.width = 16;
    dest.height = height;
    g_pIRender3D->DrawImage(texture, &dest, &source, &shadow, 3);
    dest.x = x + 16;
    dest.y = height + y;
    dest.width = panelWidth - 16;
    dest.height = 16;
    g_pIRender3D->DrawImage(texture, &dest, &source, &shadow, 3);
}

void ConsoleDraw::RenderConsoleOutputLines(int percent) {
    int width = 0;
    if (!predictEnabled || matchCount <= 1)
        return;
    int height = (int)floor(percent * FloatValue(g_cvar_vid_Height) * 0.01f);
    g_nScreen_cursor_y = height - 40;
    g_nScreen_cursor_x = 10;
    int bottom = height - 40;
    int top = height - 40;
    g_pIRender3D->SelectFont(0);
    int lineHeight = g_pIRender3D->GlyphHeight('A');
    if (lineHeight <= 1)
        return;
    int size = matchCount * lineHeight;
    int first = 0;
    int end = matchCount;
    if (size >= height - 80) {
        int rows = (height - 144) / lineHeight;
        size = rows * lineHeight;
        if (selectedIndex >= scrollOffset + rows)
            scrollOffset = selectedIndex - rows + 1;
        else if (selectedIndex < scrollOffset)
            scrollOffset = selectedIndex;
        first = scrollOffset;
        end = scrollOffset + rows;
        if (end > matchCount)
            end = matchCount;
    } else {
        scrollOffset = 0;
        if (selectedIndex >= matchCount)
            selectedIndex = 0;
    }
    top -= size;
    RenderConsoleAutocompletePopup(20, top, first, end, -1, &width);
    RenderConsoleWrappedLine(10, top - 10, width + 20, bottom, first, end, lineHeight, width);
}

void ConsoleDraw::RenderConsoleInputPrompt(int percent) {
    if (!initialized)
        return;
    char prefix[128], text[128];
    g_nScreen_cursor_y = (int)floor(percent * FloatValue(g_cvar_vid_Height) * 0.01f) - 8;
    g_nScreen_cursor_x = 4;
    int y = g_nScreen_cursor_y;
    char* format = blinkOn ? "sh> %s_\n" : "sh> %s\n";
    if (!*input) {
        sprintf(text, format, input);
        g_pIRender3D->DrawText(text, 3, -1, 1);
    } else {
        g_pIRender3D->DrawText("sh> ", 3, -1, 1);
        g_nScreen_cursor_y = y;
        if (cursorPosition) {
            memcpy(prefix, input, cursorPosition);
            prefix[cursorPosition] = 0;
            g_pIRender3D->DrawText(prefix, 3, -1, 1);
        }
        int x = g_nScreen_cursor_x;
        if (input[cursorPosition]) {
            g_nScreen_cursor_y = y;
            strcpy(text, input + cursorPosition);
            g_pIRender3D->DrawText(text, 3, -1, 1);
        }
        if (blinkOn) {
            g_nScreen_cursor_x = x;
            g_nScreen_cursor_y = y + 4;
            g_pIRender3D->DrawText("_", 3, -1, 1);
            g_nScreen_cursor_y -= 4;
        }
    }
    if (scrollLine == lineCount && *partialLine) {
        g_nScreen_cursor_x = 4;
        sprintf(prefix, "%s\n", partialLine);
        if (!DrawFormattedRendererText(3, prefix))
            return;
    }
    for (int i = scrollLine - 1; i >= 0; --i) {
        g_nScreen_cursor_x = 4;
        if (!DrawFormattedRendererText(3, lines[i]))
            return;
    }
}

void CConsole::Draw() {
    if (!initialized)
        return;

    int percent;
    if (g_clientRuntime.enabled == 1 || (g_eKey_dest == 1 && !g_worldBsp))
        percent = 100;
    else if (g_eKey_dest != 1) {
        if (g_eKey_dest || g_worldBsp)
            percent = 0;
        else
            percent = 100;
    } else
        percent = 50;

    if (!percent) {
        int start = scrollLine - maxGameStrings;
        g_nScreen_cursor_y = 5;
        if (!g_cvar_con_ScreenStatFont.integerValue)
            g_pIRender3D->SelectFont(0);
        else
            g_pIRender3D->SelectFont(1);
        for (int i = 0; i < maxGameStrings; ++start, ++i) {
            g_nScreen_cursor_x = 4;
            if (g_notificationTimes[i] + gameStringDelay > g_uiSeconds &&
                strncmp("sh>", lines[start], 3))
                g_pIRender3D->DrawText(lines[start], 1, -1, 1);
        }
        return;
    }

    if (!g_cvar_con_Enable.integerValue)
        return;
    g_pIRender3D->SelectFont(0);
    if ((int)g_pEngineHost->GetTimeMs() > nextBlinkTime) {
        blinkOn = !blinkOn;
        nextBlinkTime = g_pEngineHost->GetTimeMs() + 333;
    }
    ConsoleDraw* panel = static_cast<ConsoleDraw*>(this);
    panel->RenderConsoleBackgroundPanel((float)percent);
    panel->RenderConsoleInputPrompt(percent);
    if (scrollLine != lineCount) {
        unsigned lo, hi;
        SHINE_READ_COUNTER(lo, hi)
        char path[64];
        strcpy(path, "Interface/");
        strcat(path, g_consoleDownFrames[(int)(SHINE_COUNTER_SECONDS(lo, hi) * 1000.0) / 100 % 13]);
        int texture = g_pIRender3D->LoadTexture(path, 0);
        UIRect dest, source;
        source.x = source.y = 0;
        source.width = source.height = -1;
        dest.x = (int)g_cvar_vid_Width.numericValue - 40;
        dest.y = -40 - (int)(FloatValue(g_cvar_vid_Height) * percent * -0.01f);
        dest.width = 26;
        dest.height = 28;
        DrawWithWhite(texture, &dest, &source, 1);
    }
    panel->RenderConsoleOutputLines(percent);
}
