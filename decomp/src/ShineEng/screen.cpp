#include "startup.h"
#include "commands.h"
#include "console_variables.h"
#include "path_host.h"

struct ScreenDisplay {
    virtual void Slot00();
    virtual void DrawText(const char* text, int flags, int color, int mode);
    virtual void Slot08();
    virtual void Slot0c();
    virtual void SelectFont(int font);
    virtual int GetFont();
    virtual void Slot18();
    virtual void Slot1c();
    virtual void Slot20();
    virtual void Slot24();
    virtual void Slot28();
    virtual void Slot2c();
    virtual void Slot30();
    virtual void Slot34();
    virtual void Slot38();
    virtual int BeginFrame(int, int flags, float engineTime, float gameTime);
};

struct ScreenHost : UIPathHost {
    int fields04[9];
    double engineTime;
};

struct CAviRecorder {
    unsigned AviRecorderWriteVideoFrame(int* frame);
};

struct LogScreen {
    void RenderGameFrame(int flags);
    void SetSystemOverlayStatusMessage(char* message);
};

struct ScreenState {
    int initialized, drawing;
    void Initialize();
    int BeginFrame(int flags);
};

struct ClientRect {
    long left, top, right, bottom;
};

struct Bitmap {
    long type, width, height, stride;
    unsigned short planes, bits;
    void* pixels;
};

struct DibHeader {
    unsigned size;
    long width, height;
    unsigned short planes, bits;
    unsigned compression, imageBytes;
    long xResolution, yResolution;
    unsigned used, important;
};

extern CConsole g_console;
extern int g_eKey_dest;
extern "C" {
extern void* ghWnd;
extern CAviRecorder* g_aviRecorder;
extern ScreenDisplay* g_pIRender3D;
extern NetworkCvar g_cvar_fov, g_cvar_viewsize, g_cvar_scr_showpause, g_cvar_scr_centertime;
extern NetworkCvar g_cvar_scr_printspeed, g_cvar_scr_drawinterface, g_cvar_scr_printrenderstatus;
extern NetworkCvar g_cvar_scr_drawfps, g_cvar_scr_GraphVelocity, g_cvar_scr_GraphFrameTime;
extern NetworkCvar g_cvar_scr_GraphNet, g_cvar_scr_GraphNetScale, g_cvar_vid_ColorDepth;
extern int g_nScreen_cursor_x, g_nScreen_cursor_y, g_nGame_paused, g_predictedMoveType;
extern float g_flClient_game_time;
extern double g_dEngine_frame_delta_sec;
extern int g_overlayFont;
extern float g_overlayTime, g_overlayStart;
extern char g_overlayText[2048];
void __cdecl ConsoleVariableSetFloatByName(char*, float);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
__declspec(dllimport) void* __stdcall GetDC(void*);
__declspec(dllimport) int __stdcall GetClientRect(void*, ClientRect*);
__declspec(dllimport) void* __stdcall SelectPalette(void*, void*, int);
__declspec(dllimport) unsigned __stdcall RealizePalette(void*);
__declspec(dllimport) int __stdcall UpdateColors(void*);
__declspec(dllimport) void* __stdcall CreateCompatibleDC(void*);
__declspec(dllimport) void* __stdcall CreateCompatibleBitmap(void*, int, int);
__declspec(dllimport) void* __stdcall SelectObject(void*, void*);
__declspec(dllimport) int __stdcall BitBlt(void*, int, int, int, int, void*, int, int, unsigned);
__declspec(dllimport) int __stdcall DeleteDC(void*);
__declspec(dllimport) int __stdcall ReleaseDC(void*, void*);
__declspec(dllimport) int __stdcall GetObjectA(void*, int, void*);
__declspec(dllimport) void* __stdcall GlobalAlloc(unsigned, unsigned);
__declspec(dllimport) void* __stdcall GlobalLock(void*);
__declspec(dllimport) void* __stdcall GlobalHandle(void*);
__declspec(dllimport) int __stdcall GlobalUnlock(void*);
__declspec(dllimport) void* __stdcall GlobalFree(void*);
__declspec(dllimport) int __stdcall GetDIBits(void*, void*, unsigned, unsigned, void*, DibHeader*, unsigned);
}

void IncreaseViewSizeCommand();
void DecreaseViewSizeCommand();
void* CreateDIBFromBitmap(void* bitmap, unsigned bits);

void ScreenState::Initialize() {
    g_cvar_fov.ConsoleVariableRegister();
    g_cvar_viewsize.ConsoleVariableRegister();
    g_cvar_scr_showpause.ConsoleVariableRegister();
    g_cvar_scr_centertime.ConsoleVariableRegister();
    g_cvar_scr_printspeed.ConsoleVariableRegister();
    g_cvar_scr_drawinterface.ConsoleVariableRegister();
    g_cvar_scr_printrenderstatus.ConsoleVariableRegister();
    g_cvar_scr_drawfps.ConsoleVariableRegister();
    g_cvar_scr_GraphVelocity.ConsoleVariableRegister();
    g_cvar_scr_GraphFrameTime.ConsoleVariableRegister();
    g_cvar_scr_GraphNet.ConsoleVariableRegister();
    g_cvar_scr_GraphNetScale.ConsoleVariableRegister();
    g_commandBuffer.CommandRegister("sizeup", IncreaseViewSizeCommand);
    g_commandBuffer.CommandRegister("sizedown", DecreaseViewSizeCommand);
    initialized = 1;
    drawing = 0;
}

void* CaptureWindowClientBitmap(void* window, void* palette) {
    void* dc = GetDC(window);
    ClientRect rect;
    GetClientRect(window, &rect);
    if (palette) {
        SelectPalette(dc, palette, 0);
        if (RealizePalette(dc))
            UpdateColors(dc);
    }
    void* copy = CreateCompatibleDC(dc);
    if (palette) {
        SelectPalette(copy, palette, 0);
        RealizePalette(copy);
    }
    void* bitmap = CreateCompatibleBitmap(dc, rect.right - rect.left, rect.bottom - rect.top);
    void* old = SelectObject(copy, bitmap);
    BitBlt(copy, 0, 0, rect.right - rect.left, rect.bottom - rect.top, dc, 0, 0, 0xcc0020);
    bitmap = SelectObject(copy, old);
    DeleteDC(copy);
    ReleaseDC(window, dc);
    return bitmap;
}

void AviRecorderCaptureWindowFrame() {
    int* frame = (int*)GlobalLock(CreateDIBFromBitmap(CaptureWindowClientBitmap(ghWnd, 0),
                                                       (int)g_cvar_vid_ColorDepth.numericValue));
    g_aviRecorder->AviRecorderWriteVideoFrame(frame);
    GlobalUnlock(GlobalHandle(frame));
    GlobalFree(GlobalHandle(frame));
}

void* CreateDIBFromBitmap(void* bitmap, unsigned bits) {
    Bitmap source;
    GetObjectA(bitmap, sizeof(source), &source);
    unsigned stride = ((source.width * bits + 31) >> 5) * 4;
    unsigned palette = (bits <= 8 ? 1 << bits : 0) * 4;
    unsigned size = sizeof(DibHeader) + palette + source.height * stride;
    void* memory = GlobalAlloc(0x42, size);
    if (!memory)
        return 0;
    DibHeader* header = (DibHeader*)GlobalLock(memory);
    header->size = sizeof(DibHeader);
    header->width = source.width;
    header->height = source.height;
    header->planes = 1;
    header->bits = (unsigned short)bits;
    header->compression = 0;
    header->imageBytes = size - palette - sizeof(DibHeader);
    header->xResolution = 0;
    header->yResolution = 0;
    header->used = bits <= 8 ? 1 << bits : 0;
    header->important = 0;
    void* dc = CreateCompatibleDC(0);
    GetDIBits(dc, bitmap, 0, source.height, (char*)(header + 1) + palette, header, 0);
    header->used = bits <= 8 ? 1 << bits : 0;
    DeleteDC(dc);
    // The original returns the handle with this lock outstanding.
    return memory;
}

void LogScreen::SetSystemOverlayStatusMessage(char* message) {
    strncpy(g_overlayText, message, sizeof(g_overlayText) - 1);
    g_overlayStart = g_flClient_game_time;
    float duration = g_cvar_scr_centertime.numericValue;
    g_overlayTime = duration;
    g_overlayFont = g_pIRender3D->GetFont();
}

void ClientDrawTimedOverlayText() {
    g_nScreen_cursor_x = g_nScreen_cursor_y = 0;
    g_pIRender3D->SelectFont(g_overlayFont);
    g_pIRender3D->DrawText(g_overlayText, 13, -1, 1);
}

void ClientUpdateAndDrawTimedOverlayText() {
    g_overlayTime -= g_dEngine_frame_delta_sec;
    if (g_overlayTime > 0 && g_predictedMoveType != 5 && !g_eKey_dest)
        ClientDrawTimedOverlayText();
}

void DrawPauseOverlayIfActive() {
    if (g_cvar_scr_showpause.integerValue && g_nGame_paused) {
        g_nScreen_cursor_x = 0;
        g_nScreen_cursor_y = 20;
        g_pIRender3D->SelectFont(1);
        g_pIRender3D->DrawText("PAUSE", 13, -1, 1);
    }
}

void IncreaseViewSizeCommand() {
    ConsoleVariableSetFloatByName("viewsize", g_cvar_viewsize.numericValue + 10);
}

void DecreaseViewSizeCommand() {
    ConsoleVariableSetFloatByName("viewsize", g_cvar_viewsize.numericValue - 10);
}

int ScreenState::BeginFrame(int flags) {
    if (drawing)
        return 0;
    drawing = 1;
    if (!g_pIRender3D->BeginFrame(0, flags, (float)static_cast<ScreenHost*>(g_pRealShineApp)->engineTime,
                                 g_flClient_game_time)) {
        drawing = 0;
        return 0;
    }
    g_console.UpdateConsoleActiveVisibility();
    return 1;
}
