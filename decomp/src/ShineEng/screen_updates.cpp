#include "startup.h"
#include "console_variables.h"
#include "cycle_timer.h"
#include "guard.h"

// The loading screen fills only the fields used for an empty scene.
struct ScreenFrame {
    int x, y, width, height, field10;
    float fovX, fovY;
    float origin[3], angles[3], forward[3], right[3], up[3];
    int fields58[6];
    int frame;
    float delta, time;
    int flags;
    void* areaMask;
    void* lightStyles;
    int field88, entityCount;
    void** entities;
    int spriteCount;
    void** sprites;
    int lightCount;
    void* lights;
    int fieldsA4[7];
};
typedef char CheckScreenFrame[sizeof(ScreenFrame) == 0xc0 ? 1 : -1];

struct FrameDisplay {
    int width, height;
    virtual void Slot00();
    virtual void DrawText(const char*, int, int, int);
    virtual void MeasureText(const char*, int, int*, int*);
    virtual void Slot0c();
    virtual void SelectFont(int);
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
    virtual void Slot3c();
    virtual void EndFrame();
    virtual void Slot44();
    virtual void Slot48();
    virtual void RenderView(ScreenFrame*);
    virtual void Slot50();
    virtual int Ready();
    virtual void Slot58();
    virtual void PrintStatus(int);
    virtual void Slot60();
    virtual void Slot64();
    virtual void Slot68();
    virtual void Slot6c();
    virtual void DrawImage(int, int, int, int, int, int);
    virtual void Slot74();
    virtual void Slot78();
    virtual void Slot7c();
    virtual void Slot80();
    virtual void Slot84();
    virtual void Slot88();
    virtual void Slot8c();
    virtual void Slot90();
    virtual void Slot94();
    virtual void Slot98();
    virtual void Slot9c();
    virtual void Slota0();
    virtual void Slota4();
    virtual void Slota8();
    virtual int LoadImage(const char*, int);
    virtual void Slotb0();
    virtual void Slotb4();
    virtual void Slotb8();
    virtual void Slotbc();
    virtual void Slotc0();
    virtual void Slotc4();
    virtual void Slotc8();
    virtual void Slotcc();
    virtual void Slotd0();
    virtual void Slotd4();
    virtual void Slotd8();
    virtual void Slotdc();
    virtual void Slote0();
    virtual void Slote4();
    virtual void Slote8();
    virtual void Slotec();
    virtual void Precache();
};

// These member calls all pass the screen in ECX, including the overlay
// helpers whose bodies do not read it.
struct ScreenState {
    int initialized, drawing;
    int BeginFrame(int);
    void EndFrame();
    void ClientUpdateAndDrawTimedOverlayText();
    void DrawPauseOverlayIfActive();
    void SetSystemOverlayStatusMessage(char*);
    void RenderFrameLayers(int layers, int frameFlags);
    void SetAndDrawLoadingText(const char*, int, int, int, int);
};
struct LogScreen : ScreenState {
    void RenderGameFrame(int flags);
};
struct ScreenConsole : CConsole { void UpdatePopupVisibility(); };
struct ScreenMenu : UiComposite { void DrawIfActive(); };
struct ScreenHud { void DrawHudAndHandleMenus(); };
struct MoviePlayer { int Update(); };
struct CAviRecorder;

extern ClientRuntime g_clientRuntime;
extern int g_eKey_dest;
extern float g_vectorOrigin[3];
void AviRecorderCaptureWindowFrame();
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

extern "C" {
extern ScreenConsole g_screenConsole;
extern ScreenMenu g_screenMenu;
extern ScreenHud g_screenHud;
extern FrameDisplay* g_pIRender3D;
extern ScreenFrame g_screenFrame;
extern NetworkCvar g_cvar_con_Enable, g_cvar_scr_drawinterface, g_cvar_scr_printrenderstatus;
extern int g_clientSignonStage, g_nGame_paused, g_nEngine_frame_counter;
extern int g_nScreen_cursor_x, g_nScreen_cursor_y;
extern float g_flClient_game_time;
extern double g_dEngine_frame_delta_sec, g_dClient_frame_delta_sec;
extern int g_overlayFont;
extern float g_overlayTime, g_overlayStart;
extern char g_overlayText[2048], g_szEmptyString[];
extern int g_loadingScreen, g_screenLine, g_loadingView, g_viewActive, g_forceView, g_precacheStep;
extern int g_nEnable_rdtsc_profiling;
extern MoviePlayer* g_activeMovie;
extern CAviRecorder* g_aviRecorder;
extern void* g_worldBsp;
extern void** g_ppClient_queued_objects;
extern void** g_frameSprites;
extern void* g_frameLights;
extern char g_loadingAreaMask[], g_frameLightStyles[];
extern char g_loadingText[16][128];
extern int g_loadingX[16], g_loadingY[16], g_loadingFont[16];
void __cdecl ClientWriteFormattedDebugLog(const char*, ...);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
char* __cdecl strcpy(char*, const char*);
double __cdecl atan2(double, double);
double __cdecl tan(double);
}

void ScreenState::EndFrame() {
    g_screenConsole.UpdatePopupVisibility();
    g_pIRender3D->EndFrame();
    drawing = 0;
}

void UpdateUiStateAfterMovie() {
    if (!g_clientRuntime.enabled)
        g_eKey_dest = 1;
    else if (g_clientSignonStage == 4)
        g_eKey_dest = 0;
    else if (g_cvar_con_Enable.integerValue && g_eKey_dest != 3)
        g_eKey_dest = 1;
    else
        g_screenMenu.UiSetMenuState(1);
}

static __forceinline float ProfileTime() {
    if (g_nEnable_rdtsc_profiling) {
        unsigned lo, hi;
        SHINE_READ_COUNTER(lo, hi)
        return (float)SHINE_COUNTER_SECONDS(lo, hi);
    }
    return 0;
}

enum ScreenLayers { World = 1, Console = 2, Interface = 4, Menu = 8, Movie = 16 };

void LogScreen::RenderGameFrame(int flags) {
    SHINE_GUARD("CScreen::mfUpdate") {
        if (g_loadingScreen || !g_pIRender3D || !g_pIRender3D->Ready())
            return;
        if (g_viewActive && !(flags & World))
            return;
        float start = ProfileTime();
        // The exception reporter uses the original source line numbers.
        g_screenLine = 387;
        int ready = BeginFrame(0);
        ClientWriteFormattedDebugLog("  PreRender time: %f sec\n", ProfileTime() - start);
        if (!ready)
            return;
        if ((flags & Movie) && g_activeMovie) {
            g_screenLine = 396;
            if (!g_activeMovie->Update()) {
                g_screenLine = 398;
                UpdateUiStateAfterMovie();
            }
        }
        if (g_forceView || ((flags & World) && g_screenFrame.frame == g_nEngine_frame_counter &&
                            !g_screenConsole.drawBackground)) {
            start = ProfileTime();
            g_screenLine = 405;
            g_pIRender3D->RenderView(&g_screenFrame);
            g_screenLine = 406;
            if (g_aviRecorder)
                AviRecorderCaptureWindowFrame();
            ClientWriteFormattedDebugLog("  Render view time: %f sec\n", ProfileTime() - start);
        }
        if (g_forceView || ((flags & Interface) && g_worldBsp && g_clientSignonStage == 4 &&
                            g_clientRuntime.enabled != 1)) {
            if (g_forceView || g_cvar_scr_drawinterface.integerValue) {
                start = ProfileTime();
                g_screenLine = 417;
                g_screenHud.DrawHudAndHandleMenus();
                ClientWriteFormattedDebugLog("  Draw interface time: %f sec\n", ProfileTime() - start);
            }
            g_screenLine = 421;
            if (g_cvar_scr_printrenderstatus.integerValue)
                g_pIRender3D->PrintStatus(0);
        }
        if (flags & Console) {
            start = ProfileTime();
            g_screenLine = 428;
            g_screenConsole.CConsole::Draw();
            ClientWriteFormattedDebugLog("  Draw console time: %f sec\n", ProfileTime() - start);
        }
        if (flags & Menu) {
            start = ProfileTime();
            g_screenLine = 435;
            g_screenMenu.DrawIfActive();
            ClientWriteFormattedDebugLog("  Draw menu time: %f sec\n", ProfileTime() - start);
        }
        g_screenLine = 439;
        if (!g_nGame_paused)
            ClientUpdateAndDrawTimedOverlayText();
        else
            DrawPauseOverlayIfActive();
        start = ProfileTime();
        g_screenLine = 446;
        EndFrame();
        ClientWriteFormattedDebugLog("  PostRender time: %f sec\n", ProfileTime() - start);
    } catch (char* message) {
        throw message;
    } catch (...) {
        g_pEngineHost->ReportContext("%s at line %i", functionName, g_screenLine);
        throw;
    }
}

void ScreenState::RenderFrameLayers(int layers, int frameFlags) {
    SHINE_GUARD("CScreen::mfUpdateStereoFrame") {
        if (!g_pIRender3D || !g_pIRender3D->Ready())
            return;
        if (g_loadingScreen && !(layers & World))
            return;
        g_loadingScreen = 0;
        float start = ProfileTime();
        int ready = BeginFrame(frameFlags);
        ClientWriteFormattedDebugLog("  PreRender time: %f sec\n", ProfileTime() - start);
        if (!ready)
            return;
        if ((layers & World) && g_viewActive) {
            start = ProfileTime();
            g_pIRender3D->RenderView(&g_screenFrame);
            if (g_aviRecorder)
                AviRecorderCaptureWindowFrame();
            else if (g_precacheStep < 3) {
                if (!g_precacheStep)
                    SetSystemOverlayStatusMessage("Precache data...");
                else if (g_precacheStep == 1)
                    g_pIRender3D->Precache();
                else
                    SetSystemOverlayStatusMessage(g_szEmptyString);
                ++g_precacheStep;
            }
            ClientWriteFormattedDebugLog("  Render view time: %f sec\n", ProfileTime() - start);
        }
        if ((layers & Interface) && g_viewActive) {
            if (g_cvar_scr_drawinterface.integerValue) {
                start = ProfileTime();
                g_screenHud.DrawHudAndHandleMenus();
                ClientWriteFormattedDebugLog("  Draw interface time: %f sec\n", ProfileTime() - start);
            }
            if (g_cvar_scr_printrenderstatus.integerValue)
                g_pIRender3D->PrintStatus(0);
        }
        if (layers & Console) {
            start = ProfileTime();
            g_screenConsole.CConsole::Draw();
            ClientWriteFormattedDebugLog("  Draw console time: %f sec\n", ProfileTime() - start);
        }
        if (layers & Menu) {
            start = ProfileTime();
            g_screenMenu.DrawIfActive();
            ClientWriteFormattedDebugLog("  Draw menu time: %f sec\n", ProfileTime() - start);
        }
        if (!g_nGame_paused)
            ClientUpdateAndDrawTimedOverlayText();
        else
            DrawPauseOverlayIfActive();
        start = ProfileTime();
        EndFrame();
        ClientWriteFormattedDebugLog("  PostRender time: %f sec\n", ProfileTime() - start);
    } SHINE_UNGUARD
}

void ScreenState::SetAndDrawLoadingText(const char* text, int slot, int font, int x, int y) {
    if (g_cvar_con_Enable.integerValue)
        return;
    g_loadingScreen = 1;
    if (!text) {
        for (int i = 0; i < 16; ++i)
            g_loadingText[i][0] = 0;
        g_loadingView = 0;
        return;
    }
    // The original relies on the caller for slot and string bounds.
    strcpy(g_loadingText[slot], text);
    g_loadingFont[slot] = font;
    g_loadingX[slot] = x;
    g_loadingY[slot] = y;
    if (!g_loadingView && g_worldBsp) {
        float right[3];
        AnglesToForwardRightUpVectors(g_screenFrame.angles, g_screenFrame.forward, right, g_screenFrame.up);
        g_screenFrame.right[0] = g_vectorOrigin[0] - right[0];
        g_screenFrame.right[1] = g_vectorOrigin[1] - right[1];
        g_screenFrame.right[2] = g_vectorOrigin[2] - right[2];
        g_screenFrame.frame = g_nEngine_frame_counter;
        g_screenFrame.delta = (float)g_dEngine_frame_delta_sec;
        g_screenFrame.time = (float)g_dClient_frame_delta_sec;
        g_screenFrame.x = 0;
        g_screenFrame.y = 0;
        g_screenFrame.width = g_pIRender3D->width;
        g_screenFrame.height = g_pIRender3D->height;
        g_screenFrame.fovX = 90;
        float distance = (float)(g_screenFrame.width / tan(3.141592653589793f / 4));
        float angle = (float)atan2(g_screenFrame.height, distance);
        g_screenFrame.fovY = (float)(angle * 360 / 3.141592653589793);
        g_screenFrame.flags = 0;
        g_screenFrame.entityCount = 0;
        g_screenFrame.entities = g_ppClient_queued_objects;
        g_screenFrame.lightCount = 0;
        g_screenFrame.lights = g_frameLights;
        g_screenFrame.areaMask = g_loadingAreaMask;
        g_screenFrame.lightStyles = g_frameLightStyles;
        g_screenFrame.spriteCount = 0;
        g_screenFrame.sprites = g_frameSprites;
    }
    if (!g_pIRender3D || !g_pIRender3D->Ready() || !BeginFrame(0))
        return;
    if (!g_worldBsp) {
        int width = g_pIRender3D->width, height = g_pIRender3D->height;
        int logo = g_pIRender3D->LoadImage("Interface/logo", 0);
        g_pIRender3D->DrawImage(logo, 0, 0, width, height, 0);
    } else {
        g_flClient_game_time += 1;
        ++g_screenFrame.frame;
        g_screenFrame.time += 1;
        g_pIRender3D->RenderView(&g_screenFrame);
    }
    for (int row = 0; row < 16; ++row) {
        if (g_loadingText[row][0]) {
            g_pIRender3D->SelectFont(g_loadingFont[row]);
            // Only the sign of the horizontal position selects centering.
            int flags = 1;
            if (g_loadingX[row] < 0)
                flags = 9;
            int screenWidth = g_pIRender3D->width;
            int left = 0;
            int top = (int)((double)g_loadingY[row] * g_pIRender3D->height * 0.01);
            if (flags & 8) {
                int w, h;
                g_pIRender3D->MeasureText(g_loadingText[row], g_loadingFont[row], &w, &h);
                left = screenWidth / 2 - w / 2;
                flags &= ~8;
            }
            char shadow[128];
            sprintf(shadow, "\\b0/0/0/185|%s", g_loadingText[row]);
            g_nScreen_cursor_x = left + 2;
            g_nScreen_cursor_y = top + 2;
            g_pIRender3D->DrawText(shadow, flags, -1, 1);
            g_nScreen_cursor_x = left;
            g_nScreen_cursor_y = top;
            g_pIRender3D->DrawText(g_loadingText[row], flags, -1, 1);
        }
    }
    EndFrame();
}

void __stdcall ClientSetTimedOverlayText(const char* text, float duration) {
    strncpy(g_overlayText, text, sizeof(g_overlayText) - 1);
    g_overlayTime = duration;
    g_overlayStart = g_flClient_game_time;
    g_overlayFont = g_pIRender3D->GetFont();
}
