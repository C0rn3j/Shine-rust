#include "startup.h"
#include "console_variables.h"
#include "static_arrays.h"
#include "guard.h"
#include "cycle_timer.h"
#include "factories/server_objects.h"

extern ClientRuntime g_clientRuntime;

// Local views of the HUD call sites. Only the first four viewport words are used.
struct HudRect {
    int x, y, width, height, field10;
};

struct HudColor {
    float r, g, b, a;
    HudColor() {}
    __forceinline HudColor(float red, float green, float blue, float alpha)
        : r(red), g(green), b(blue), a(alpha) {}
    __forceinline HudColor& operator=(const HudColor& other) {
        r = other.r;
        g = other.g;
        b = other.b;
        a = other.a;
        return *this;
    }
};

// The display vtable offsets here are byte offsets in the 32-bit client.
struct HudDisplay {
    int width, height;
    virtual void Slot00();
    virtual void DrawText(const char*, int, int, int);
    virtual void Slot08();
    virtual void Slot0c();
    virtual void SelectFont(int);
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
    virtual void DrawPoints(float (*)[3], int, HudColor*, int);
    virtual void DrawLines(float (*)[3], int, HudColor*, int);
    virtual void Slot6c();
    virtual void Slot70();
    virtual void Slot74();
    virtual void Slot78();
    virtual void Slot7c();
    virtual void DrawAtlas(int, HudRect*, HudRect*, HudColor*, int);
    virtual void DrawSimple(const char*, int, int, int, int, HudColor*);
    virtual void DrawEffect(int, int, int, int, int, HudColor*);
    virtual void Slot8c();
    virtual void Slot90();
    virtual void Slot94();
    virtual void Slot98();
    virtual void Slot9c();
    virtual void BeginIcons();
    virtual void EndIcons(int);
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
    virtual void Slotf0();
    virtual void Slotf4();
    virtual void Slotf8();
    virtual void Slotfc();
    virtual void Slot100();
    virtual void Slot104();
    virtual void Slot108();
    virtual int BlendMode(int);
};

struct ScreenHud {
    int field00, atlas, field08, lastKey, field10, startChat, teamChat;
    int fields1c[2], pickup;
    float pickupStart;
    float crosshairScale;
    void ProcessKeyQueue();
    void DrawCenterStatus();
    void DrawScoreboard();
    void DrawHudAndHandleMenus();
    void DrawDemoStatus();
    void DrawGraph(HudRect*, unsigned char*, int, float, int, int, const char*, HudColor*);
    void DrawVelocity(HudRect*);
    void DrawFrameTime(HudRect*);
    void DrawMessages(HudRect*);
    void DrawCrosshair(HudRect*);
    void DrawTargetNames(HudRect*);
    void DrawStatus(HudRect*);
    void DrawBody(HudRect*, int);
    void AdjustRect(HudRect*, HudRect*);
    int LargeNumber(float, float, int, HudColor*, const char*, ...);
    void SmallNumber(float, float, int, HudColor*, const char*, ...);
    void LoadWeaponIcons();
    void DrawWeaponIcon();
    void DrawChat();
    void DrawJoinMenu();
    void DrawCommandMenu();
    void DrawTauntMenu();
    void DrawTimedIndicators(HudRect*);
    void EnterInputMode();
    void ClearKeyState();
    int ConsumeKeyRelease(int key);
    void LeaveInputMode();
};

// The scoreboard sorts these compact keys separately from the full player records.
struct ScoreKey { float player, score; };
struct HudSnapshot { char fields00[0x58]; float commandTime; };
struct HudMovement { char fields00[0x28]; float velocity[3]; };
struct HudPlayer { char fields00[0x24]; char name[1]; };
struct HudClient {
    int state, active, fields08[7], reliable, unreliable, field2c, objects;
    char fields34[0x2048 - 0x34];
    HudPlayer* player;
    char fields204c[0xf6f8 - 0x204c];
};
struct DigitRect { short x, y, width, height; };

extern CConsole g_console;
extern float g_uiSeconds;
extern "C" {
extern HudDisplay* g_pIRender3D;
extern NetworkCvar g_cvar_vid_Width, g_cvar_vid_Height, g_cvar_v_DrawGun;
extern NetworkCvar g_cvar_scr_GraphVelocity, g_cvar_scr_GraphFrameTime;
extern NetworkCvar g_cvar_scr_GraphNet, g_cvar_scr_GraphNetScale;
extern int g_predictedMoveType, g_hudMatchFlags, g_nScreen_cursor_x, g_nScreen_cursor_y;
extern int g_nDemo_recording, g_nDemo_playing, g_nDemo_timedemo, g_demoBytes, g_demoFrames;
extern char g_demoFileName[], g_szEmptyString[];
extern float g_demoStart, g_flClient_game_time;
extern HudSnapshot* g_hudSnapshot;
extern double g_dEngine_frame_delta_sec;
extern int g_nServer_active, g_nServer_max_clients;
extern HudClient* g_pServer_clients;
extern HudMovement* g_serverHudMovement;
extern float g_clientVelocity[3];
extern unsigned char *g_serverSpeedGraph, *g_clientSpeedGraph, *g_timeGraph;
extern unsigned char* g_netGraphs[2][4];
extern int g_graphIndex, g_graphCycles;
extern short g_hudStats[]; // [0] health, [2] weapon, [4] armor, [7] owned weapons
extern int g_weaponIconsLoaded, g_weaponIcons[9];
extern int g_chatShift, g_chatMode, g_chatBlink, g_skipChatKey;
extern char g_chatText[1024];
void* __cdecl AllocateAviObject(unsigned);
void __cdecl EngineFreeIfNonNull(void*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) int __cdecl vsprintf(char*, const char*, char*);
char* __cdecl strcpy(char*, const char*);
char* __cdecl strcat(char*, const char*);
unsigned __cdecl strlen(const char*);
void* __cdecl memset(void*, int, unsigned);
double __cdecl sqrt(double);
}

int __cdecl CompareScoreboardEntries(const void* a, const void* b) {
    const ScoreKey* left = (const ScoreKey*)a;
    const ScoreKey* right = (const ScoreKey*)b;
    if (left->score < right->score)
        return 1;
    if (left->score > right->score)
        return -1;
    return 0;
}

void ScreenHud::DrawHudAndHandleMenus() {
    SHINE_GUARD("CInterface::mfDraw") {
        ProcessKeyQueue();
        HudRect viewport;
        viewport.height = g_cvar_vid_Height.GetInteger();
        viewport.width = g_cvar_vid_Width.GetInteger();
        viewport.x = viewport.y = 0;
        DrawCenterStatus();
        DrawScoreboard();
        if (g_predictedMoveType == 5 && (g_hudMatchFlags & 4))
            return;
        DrawStatus(&viewport);
        DrawTargetNames(&viewport);
        DrawCrosshair(&viewport);
        DrawVelocity(&viewport);
        DrawFrameTime(&viewport);
        DrawMessages(&viewport);
        DrawChat();
        DrawJoinMenu();
        DrawCommandMenu();
        DrawTauntMenu();
        DrawTimedIndicators(&viewport);
        DrawWeaponIcon();
        DrawDemoStatus();
        lastKey = 0;
    } SHINE_UNGUARD
}

void ScreenHud::DrawDemoStatus() {
    char text[1024];
    if (g_nDemo_recording) {
        g_pIRender3D->SelectFont(2);
        int center = g_pIRender3D->width / 2;
        g_nScreen_cursor_x = center;
        g_nScreen_cursor_y = 20;
        sprintf(text, "Recording demo file \"%s\"...", g_demoFileName);
        g_pIRender3D->DrawText(text, 3, -1, 1);
        g_nScreen_cursor_x = center;
        g_nScreen_cursor_y = 30;
        sprintf(text, "File size: %d kb", g_demoBytes / 1024);
        g_pIRender3D->DrawText(text, 3, -1, 1);
    }
    if (g_nDemo_playing && g_nDemo_timedemo) {
        g_pIRender3D->SelectFont(2);
        int center = g_pIRender3D->width / 2;
        g_nScreen_cursor_x = center;
        g_nScreen_cursor_y = 20;
        sprintf(text, "Playback demo file \"%s\"...", g_demoFileName);
        g_pIRender3D->DrawText(text, 3, -1, 1);
        g_nScreen_cursor_x = center;
        g_nScreen_cursor_y = 30;
        sprintf(text, "Current frame: %d, Avg. FPS: %.2f", g_demoFrames,
                g_demoFrames / (g_uiSeconds - g_demoStart));
        g_pIRender3D->DrawText(text, 3, -1, 1);
    }
    CUserCmd cmd;
    g_clientRuntime.effects.ClientInputGetUserCommand(g_clientRuntime.effects.commandNumber - 63, &cmd);
    if (cmd.serverTime > g_hudSnapshot->commandTime && cmd.serverTime < g_flClient_game_time) {
        g_nScreen_cursor_x = 4;
        g_nScreen_cursor_y = 50;
        g_pIRender3D->SelectFont(1);
        g_pIRender3D->DrawText("Connection interrupted", 3, -1, 1);
    }
}

static inline void SetRect(HudRect& rect, int x, int y, int width, int height) {
    rect.x = x;
    rect.y = y;
    rect.width = width;
    rect.height = height;
}

void ScreenHud::DrawGraph(HudRect* viewport, unsigned char* samples, int y, float scale,
                          int width, int mode, const char* label, HudColor* tint) {
    float points[1024][3];
    HudRect src, dst;
    int height = (int)(256 * scale);
    HudColor color(0, 0, 1, 1);
    if (width > 1024)
        width = 1024;
    int white = g_pIRender3D->LoadImage("T00/white", 2);
    src.x = src.y = 0;
    src.width = src.height = 64;
    SetRect(dst, 0, y, width, 2);
    g_pIRender3D->DrawAtlas(white, &dst, &src, &color, 2);
    SetRect(dst, 0, y + height, width, 2);
    g_pIRender3D->DrawAtlas(white, &dst, &src, &color, 2);
    SetRect(dst, 0, y, 2, height);
    g_pIRender3D->DrawAtlas(white, &dst, &src, &color, 2);
    SetRect(dst, width - 2, y, 2, height);
    g_pIRender3D->DrawAtlas(white, &dst, &src, &color, 2);
    for (int i = 0; i < width; ++i) {
        points[i][0] = (float)i;
        points[i][1] = samples[i] * scale + y;
        points[i][2] = 0;
    }
    if (mode == 1) {
        color = *tint;
        g_pIRender3D->DrawPoints(points, g_graphIndex, &color, 3);
        color = HudColor(1 - color.r, 1 - color.g, 1 - color.b, 1);
        g_pIRender3D->DrawPoints(points + g_graphIndex, width - g_graphIndex, &color, 3);
    } else if (mode == 2) {
        color = *tint;
        g_pIRender3D->DrawLines(points, g_graphIndex, &color, 3);
        color = HudColor(1 - color.r, 1 - color.g, 1 - color.b, 1);
        g_pIRender3D->DrawLines(points + g_graphIndex, width - g_graphIndex, &color, 3);
    }
    color = HudColor(.988235f, .988235f, .988235f, 1);
    g_nScreen_cursor_x = 4;
    g_nScreen_cursor_y = y + 20;
    g_pIRender3D->SelectFont(0);
    g_pIRender3D->DrawText(label, 3, -1, 1);
}

static inline void AllocateGraph(unsigned char*& graph, int width) {
    graph = (unsigned char*)AllocateAviObject(width);
    memset(graph, 255, width);
}

static inline void AdvanceGraph(HudRect* viewport) {
    if (++g_graphIndex == viewport->width) {
        g_graphIndex = 0;
        ++g_graphCycles;
    }
}

static inline float Magnitude(float* v) {
    return (float)sqrt(v[0]*v[0] + v[1]*v[1] + v[2]*v[2]);
}

static inline unsigned Speed(float* v) {
    unsigned value = (unsigned)(Magnitude(v) * 0.5);
    if (value >= 255)
        value = 255;
    return value;
}

void ScreenHud::DrawVelocity(HudRect* viewport) {
    if (!g_cvar_scr_GraphVelocity.integerValue)
        return;
    int width = viewport->width, height = viewport->height;
    if (g_cvar_scr_GraphVelocity.flags & 2) {
        g_cvar_scr_GraphVelocity.flags &= ~2;
        if (g_serverSpeedGraph)
            EngineFreeIfNonNull(g_serverSpeedGraph);
        if (g_clientSpeedGraph)
            EngineFreeIfNonNull(g_clientSpeedGraph);
        g_clientSpeedGraph = 0;
        g_serverSpeedGraph = 0;
        g_graphIndex = 0;
        if (g_nServer_active)
            AllocateGraph(g_serverSpeedGraph, width);
        AllocateGraph(g_clientSpeedGraph, width);
    }
    if (g_serverSpeedGraph) {
        g_serverSpeedGraph[g_graphIndex] = 255 - Speed(g_serverHudMovement->velocity);
        HudColor red(1, 0, 0, 1);
        DrawGraph(viewport, g_serverSpeedGraph, height - 132, .5f, width,
                  g_cvar_scr_GraphVelocity.integerValue, "Server Velocity", &red);
    }
    if (g_clientSpeedGraph) {
        g_clientSpeedGraph[g_graphIndex] = 255 - Speed(g_clientVelocity);
        HudColor red(1, 0, 0, 1);
        DrawGraph(viewport, g_clientSpeedGraph, height - 270, .5f, width,
                  g_cvar_scr_GraphVelocity.integerValue, "Client Velocity", &red);
    }
    AdvanceGraph(viewport);
}

extern "C" {
// Inferred HUD coordinates at 0x1016f748. No direct references identified.
int g_hudRowPoints[9][2] = {
    {6, 22}, {22, 22}, {35, 22}, {49, 22}, {64, 22},
    {77, 22}, {91, 22}, {105, 22}, {119, 22}
};
int g_fpsFrames = 1;
float g_lastFpsTime = -1;
}

static DigitRect largeDigits[] = {
    {172,30,19,16}, {1,30,19,16}, {20,30,19,16}, {39,30,19,16},
    {58,30,19,16}, {77,30,19,16}, {96,30,19,16}, {115,30,19,16},
    {134,30,19,16}, {153,30,19,16}, {194,30,19,16}
};

static DigitRect smallDigits[] = {
    {127,46,14,12}, {1,46,14,12}, {15,46,14,12}, {29,46,14,12},
    {43,46,14,12}, {57,46,14,12}, {71,46,14,12}, {85,46,14,12},
    {99,46,14,12}, {113,46,14,12}, {141,46,14,12}
};

static __forceinline void MeasureDigits(char* text, DigitRect* digits, int& width) {
    int len = strlen(text);
    for (int i = 0; i < len; ++i) {
        char ch = text[i];
        int advance = digits[0].width;
        if (ch >= '0' && ch <= '9')
            advance = digits[ch - '0'].width;
        else if (ch == '-')
            advance = digits[10].width;
        width += advance + 2;
    }
}

static __forceinline void DrawDigits(ScreenHud* hud, char* text, HudRect& dst,
                                     DigitRect* digits, HudColor* tint) {
    HudRect src;
    int len = strlen(text);
    for (int i = 0; i < len; ++i) {
        dst.width = digits[0].width;
        char ch = text[i];
        if (ch >= '0' && ch <= '9') {
            src.x = digits[ch - '0'].x;
            src.y = digits[ch - '0'].y;
            dst.width = src.width = digits[ch - '0'].width;
            dst.height = src.height = digits[ch - '0'].height;
            g_pIRender3D->DrawAtlas(hud->atlas, &dst, &src, tint, 0x10022);
        } else if (ch == '-') {
            src.x = digits[10].x;
            src.y = digits[10].y;
            dst.width = src.width = digits[10].width;
            dst.height = src.height = digits[10].height;
            g_pIRender3D->DrawAtlas(hud->atlas, &dst, &src, tint, 0x10022);
        }
        dst.x += dst.width + 2;
    }
}

int ScreenHud::LargeNumber(float x, float y, int align, HudColor* tint, const char* fmt, ...) {
    SHINE_GUARD("CInterface::mfPrintfAt") {
        char text[1024];
        vsprintf(text, fmt, (char*)(&fmt + 1));
        int width = 0;
        HudRect dst;
        dst.y = (int)y;
        dst.x = (int)x;
        if (align == 2 || align == 0) {
            MeasureDigits(text, largeDigits, width);
            if (align == 2)
                dst.x = (int)(x - width);
            else
                dst.x = ((int)g_cvar_vid_Height.numericValue - width) / 2; // Original uses height.
        }
        DrawDigits(this, text, dst, largeDigits, tint);
        return width;
    } SHINE_UNGUARD
}

void ScreenHud::SmallNumber(float x, float y, int align, HudColor* tint, const char* fmt, ...) {
    SHINE_GUARD("CInterface::mfPrintfAt") {
        char text[1024];
        vsprintf(text, fmt, (char*)(&fmt + 1));
        int width = 0;
        if (align == 2)
            MeasureDigits(text, smallDigits, width);
        HudRect dst;
        dst.x = (int)(x - width);
        dst.y = (int)y;
        DrawDigits(this, text, dst, smallDigits, tint);
    } SHINE_UNGUARD
}

static const char* weaponFiles[] = {
    "pistol.tga", "machineGun.tga", "shotgun.tga", "glauncher.tga", "rifle.tga",
    "rlauncher.tga", "hyperblaster.tga", "elektra.tga", "sonic.tga"
};

void ScreenHud::LoadWeaponIcons() {
    char file[256];
    for (int i = 0; i < 9; ++i) {
        strcpy(file, "iweapon\\");
        strcat(file, weaponFiles[i]);
        g_weaponIcons[i] = g_pIRender3D->LoadImage(file, 0);
    }
    g_weaponIconsLoaded = 1;
}

extern "C" short g_currentHudWeapon;

void ScreenHud::DrawWeaponIcon() {
    if (g_cvar_v_DrawGun.GetInteger())
        return;
    if (!g_weaponIconsLoaded)
        LoadWeaponIcons();
    HudRect src, dst;
    // Bind the two returned values separately to preserve VC6's register allocation.
    const int& h = g_cvar_vid_Height.GetInteger();
    const int& w = g_cvar_vid_Width.GetInteger();
    dst.width = 85;
    dst.height = 64;
    dst.x = w - 85;
    dst.y = h - 64;
    src.height = 64;
    src.x = src.y = 0;
    src.width = 85;
    HudColor tint(.752941f, .752941f, .752941f, 1);
    g_pIRender3D->DrawAtlas(g_weaponIcons[g_currentHudWeapon], &dst, &src, &tint, 3);
}

char __cdecl TranslateChatKey(int key) {
    if (key == 8)
        return (char)key;
    if (g_chatShift && key >= 'a' && key <= 'z')
        return (char)(key - 32);
    if (key < 32 || key > 256)
        return 0;
    return (char)key;
}

struct HudTranslation { int fields00[3]; const char* text; };

static inline const char* Prompt(NameHandle name) {
    HudTranslation* entry;
    if (name.index < Localization::overrides.count &&
        (entry = ((HudTranslation**)Localization::overrides.data)[name.index]) != 0)
        return entry->text;
    return name.Text();
}

void ScreenHud::DrawChat() {
    char line[1024];
    g_pIRender3D->SelectFont(1);
    if (g_chatBlink > 0)
        --g_chatBlink;
    else
        g_chatBlink = 20;
    if (g_chatMode == 0) {
        if (startChat) {
            g_chatMode = 1;
            memset(g_chatText, 0, sizeof(g_chatText));
            startChat = 0;
            EnterInputMode();
            ClearKeyState();
            g_skipChatKey = 1;
        }
    } else if (g_chatMode == 1) {
        if (!startChat) {
            if (ConsumeKeyRelease(10)) {
                strcpy(line, "say ");
                if (teamChat)
                    strcpy(line, "say_team ");
                strcat(line, g_chatText);
                g_console.CConsole::Execute(line);
                g_chatMode = 0;
                LeaveInputMode();
                return;
            }
            char ch = 0;
            for (int i = 0; i < 256; ++i) {
                if (ConsumeKeyRelease(i)) {
                    ch = TranslateChatKey(i);
                    break;
                }
            }
            if (g_skipChatKey)
                g_skipChatKey = 0;
            else if (ch) {
                int len = strlen(g_chatText);
                // Preserve the original backspace path, including its empty-line behavior.
                if (ch == 8)
                    g_chatText[len - 1] = 0;
                else if (len < 100) {
                    g_chatText[len] = ch;
                    g_chatText[len + 1] = 0;
                }
                lastKey = 0;
            }
            if (g_chatMode != 1)
                return;
        }
        g_nScreen_cursor_y = g_nScreen_cursor_x = 200;
        strcpy(line, Prompt(NameHandle("Say", 0)));
        strcat(line, g_chatText);
        if (g_chatBlink < 10) {
            int len = strlen(line);
            line[len] = '_';
            line[len + 1] = 0;
        }
        g_pIRender3D->DrawText(line, 1, -1, 1);
    }
}

static inline unsigned char GraphSample(float value) {
    if (value < 0)
        value = 0;
    else if (value >= 255)
        value = 255;
    return (unsigned char)(255 - value);
}

void ScreenHud::DrawFrameTime(HudRect* viewport) {
    if (!g_cvar_scr_GraphFrameTime.integerValue)
        return;
    int width = viewport->width, height = viewport->height;
    if (g_cvar_scr_GraphFrameTime.flags & 2) {
        g_cvar_scr_GraphFrameTime.flags &= ~2;
        if (g_timeGraph)
            EngineFreeIfNonNull(g_timeGraph);
        g_timeGraph = 0;
        AllocateGraph(g_timeGraph, width);
    }
    float value = (float)((g_dEngine_frame_delta_sec - .01) * 10.0);
    value *= 255;
    if (value < 0)
        value = 0;
    else if (value >= 255)
        value = 255;
    if (g_timeGraph) {
        g_timeGraph[g_graphIndex] = (unsigned char)(255 - value);
        HudColor green(0, 1, 0, 1);
        DrawGraph(viewport, g_timeGraph, height - 402, .5f, width,
                  g_cvar_scr_GraphFrameTime.integerValue, "Frame Time", &green);
    }
    if (!g_cvar_scr_GraphVelocity.integerValue)
        AdvanceGraph(viewport);
}

void ScreenHud::DrawMessages(HudRect* viewport) {
    if (!g_cvar_scr_GraphNet.integerValue || !g_nServer_active)
        return;
    int width = viewport->width, height = viewport->height;
    if (g_cvar_scr_GraphNet.flags & 2) {
        g_cvar_scr_GraphFrameTime.ConsoleVariableSetFloatValue(0);
        g_cvar_scr_GraphVelocity.ConsoleVariableSetFloatValue(0);
        g_cvar_scr_GraphNet.flags &= ~2;
        if (g_cvar_scr_GraphNet.integerValue) {
            g_graphIndex = 0;
            for (int i = 0; i < 4; ++i) {
                if (g_netGraphs[0][i])
                    EngineFreeIfNonNull(g_netGraphs[0][i]);
                AllocateGraph(g_netGraphs[0][i], width);
                if (g_netGraphs[1][i])
                    EngineFreeIfNonNull(g_netGraphs[1][i]);
                AllocateGraph(g_netGraphs[1][i], width);
            }
        }
    }
    char label[512];
    float scale = g_cvar_scr_GraphNetScale.numericValue;
    int row = 0, offset = 132;
    HudClient* client = g_pServer_clients;
    for (int n = 0; n < g_nServer_max_clients; ++n, ++client) {
        if (row == 4)
            break;
        if (!client->state || !client->active)
            continue;
        if (g_cvar_scr_GraphNet.integerValue == 1) {
            g_netGraphs[0][row][g_graphIndex] = GraphSample(client->reliable / scale * 255);
            sprintf(label, "%s (Client: %s)", "Reliable/Unreliable Msg", client->player->name);
            HudColor green(0, 1, 0, 1);
            DrawGraph(viewport, g_netGraphs[0][row], height - offset, .5f, width, 2, label, &green);
            g_netGraphs[1][row][g_graphIndex] = GraphSample(client->unreliable / scale * 255);
            HudColor red(1, 0, 0, 1);
            DrawGraph(viewport, g_netGraphs[1][row], height - offset, .5f, width, 2, g_szEmptyString, &red);
        } else if (g_cvar_scr_GraphNet.integerValue == 2) {
            g_netGraphs[1][row][g_graphIndex] = GraphSample(client->objects / scale * 255);
            sprintf(label, "%s (Client: %s)", "Objects Msg", client->player->name);
            HudColor red(1, 0, 0, 1);
            DrawGraph(viewport, g_netGraphs[1][row], height - offset, .5f, width, 2, g_szEmptyString, &red);
        }
        ++row;
        offset += 132;
    }
    AdvanceGraph(viewport);
}

extern "C" {
extern float g_lastFire, g_previousGameTime;
extern int g_lastWeapon, g_hasTarget, g_crosshairImage, g_ringImage;
extern NetworkCvar g_crosshairSize, g_crosshairType, g_cvar_w_rifle_delay;
}

void ScreenHud::DrawCrosshair(HudRect* viewport) {
    float size = g_crosshairSize.numericValue;
    if (size <= 0)
        size = 32;
    float elapsed = g_flClient_game_time - g_lastFire;
    float delay = g_cvar_w_rifle_delay.numericValue;
    int firing = 0;
    HudRect src, dst;
    HudColor tint;
    tint.r = tint.g = tint.b = tint.a = 1;
    switch (g_lastWeapon) {
    case 2: if (g_lastFire && elapsed < 1.5f) firing = 1; break;
    case 3: if (g_lastFire && elapsed < .8f) firing = 1; break;
    case 4: if (g_lastFire && elapsed < delay) firing = 1; break;
    case 5: if (g_lastFire && elapsed < .5f) firing = 1; break;
    case 8: if (g_lastFire && elapsed < 2.8f) firing = 1; break;
    }
    if (g_currentHudWeapon == 4 && !firing) {
        src.width = 32;
        src.height = 32;
        src.x = src.y = 0;
        dst.width = (int)size;
        dst.height = (int)size;
        dst.x = (int)(float)((viewport->width - dst.width) / 2);
        dst.y = (int)(float)((viewport->height - dst.height) / 2);
        tint = HudColor(0, 1, 0, .75f);
        g_pIRender3D->DrawAtlas(g_ringImage, &dst, &src, &tint, 0x10022);
        tint.r = tint.g = tint.b = tint.a = 1;
    } else if (firing)
        tint = HudColor(1, 0, 0, 1);
    int type = g_crosshairType.integerValue;
    if (type >= 1 && type <= 12) {
        src.width = 32;
        src.height = 32;
        src.y = 0;
        src.x = (type - 1) * 32;
        dst.width = (int)size;
        dst.height = (int)size;
        float target = .5f;
        if (g_hasTarget)
            target = 1;
        float dt = g_flClient_game_time - g_previousGameTime;
        if (target > crosshairScale) crosshairScale += dt * 6;
        if (target < crosshairScale) crosshairScale -= dt * 6;
        if (crosshairScale < .5) crosshairScale = .5f;
        if (crosshairScale > 1) crosshairScale = 1;
        dst.width = (int)(dst.width * crosshairScale);
        dst.height = (int)(dst.height * crosshairScale);
        dst.x = (int)(float)((viewport->width - dst.width) / 2);
        dst.y = (int)(float)((viewport->height - dst.height) / 2);
        AdjustRect(&dst, viewport);
        g_pIRender3D->DrawAtlas(g_crosshairImage, &dst, &src, &tint, 0x10022);
    }
}

struct HudObject {
    int number;
    char fields04[0x90];
    unsigned char model;
    char fields95[0x17];
    int flags;
    char fieldsb0[0xb0];
    float origin[3];
};
struct HudScore {
    char name[256];
    int field100;
    float lastSeen;
    int fields108[4], client;
};
struct HudTrace {
    int solid, startSolid;
    float fraction;
    int fields0c[11];
    HudObject* hit;
};
extern "C" {
extern HudObject** g_hudObjects;
extern HudScore* g_hudScores;
extern int g_nClient_player_entity_num, g_maxPlayers, g_maxBots;
extern float g_eyeOrigin[3], g_eyeAngles[3], g_hudZero[3];
extern NetworkCvar g_showTargetNames;
HudTrace __cdecl HudTraceWorld(float*, float*, float*, float*, HudObject*, int, int);
double __cdecl fabs(double);
}
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

void ScreenHud::DrawTargetNames(HudRect* viewport) {
    g_hasTarget = 0;
    if (!g_showTargetNames.integerValue)
        return;
    HudObject* self = g_hudObjects[g_nClient_player_entity_num];
    float range = 0;
    int count = g_maxPlayers + g_maxBots;
    for (int i = 0; i < count; ++i) {
        HudScore* player = &g_hudScores[i];
        if (!player->name[0])
            continue;
        int id = player->client;
        if (id == g_nClient_player_entity_num)
            continue;
        HudObject* obj = g_hudObjects[id];
        if (obj) {
            float delta[3];
            delta[0] = self->origin[0] - obj->origin[0];
            delta[1] = self->origin[1] - obj->origin[1];
            delta[2] = self->origin[2] - obj->origin[2];
            float distance = Magnitude(delta);
            if (range < distance)
                range = distance;
        }
    }
    if (range != 0) {
        float forward[3], end[3];
        AnglesToForwardRightUpVectors(g_eyeAngles, forward, 0, 0);
        range += 50;
        end[0] = g_eyeOrigin[0] + forward[0] * range;
        end[1] = g_eyeOrigin[1] + forward[1] * range;
        end[2] = g_eyeOrigin[2] + forward[2] * range;
        HudTrace trace;
        trace = HudTraceWorld(g_eyeOrigin, g_hudZero, g_hudZero, end, self, 0x2010103, 0);
        if (trace.fraction != 1 && trace.hit->number) {
            int n;
            for (n = 0; n < g_maxPlayers + g_maxBots; ++n)
                if (g_hudScores[n].name[0] && trace.hit->number == g_hudScores[n].client)
                    break;
            if (n != g_maxPlayers + g_maxBots) {
                g_hudScores[n].lastSeen = g_uiSeconds;
                g_hasTarget = 1;
            }
        }
    }
    for (int n = 0; n < g_maxPlayers + g_maxBots; ++n) {
        HudScore* entry = &g_hudScores[n];
        if (!entry->name[0])
            continue;
        if (fabs(entry->lastSeen - g_uiSeconds) < .1 || entry->lastSeen + 1 > g_uiSeconds) {
            char text[1024];
            g_nScreen_cursor_x = 0;
            g_nScreen_cursor_y = -120;
            g_pIRender3D->SelectFont(1);
            float opacity = 1;
            float alpha = entry->lastSeen + 1 - g_uiSeconds;
            if (!(alpha > 1))
                opacity = alpha;
            sprintf(text, "\\b255/255/255/%i|%s", (int)(opacity * 255), entry->name);
            g_pIRender3D->DrawText(text, 5, -1, 1);
        }
    }
}

extern "C" int g_bodyX, g_bodyY, g_organState, g_hudGameMode;

static __forceinline void BodyTint(HudColor& tint, int state) {
    tint = HudColor(.3f, .3f, .3f, .4f);
    if (state & 1)
        tint = HudColor(.3f, .3f, 0, .4f);
    else if (state & 2)
        tint = HudColor(.3f, 0, 0, .4f);
}

void ScreenHud::DrawBody(HudRect* viewport, int blink) {
    HudRect src, dst;
    HudColor tint;
    g_bodyX = viewport->width - 60;
    g_bodyY = 100;
    if (g_hudGameMode == 1)
        return;
    SetRect(src, 194, 63, 19, 22);
    SetRect(dst, g_bodyX + 19, g_bodyY, 19, 22);
    int state = (g_organState >> 9) & 7;
    BodyTint(tint, state);
    if (blink || state < 4)
        g_pIRender3D->DrawAtlas(atlas, &dst, &src, &tint, 0x10022);
    AdjustRect(&dst, viewport);
    SetRect(src, 180, 85, 47, 39);
    SetRect(dst, g_bodyX + 5, g_bodyY + 20, 47, 39);
    state = g_organState & 7;
    BodyTint(tint, state);
    if (blink || state < 4)
        g_pIRender3D->DrawAtlas(atlas, &dst, &src, &tint, 0x10022);
    SetRect(src, 189, 125, 29, 19);
    SetRect(dst, g_bodyX + 14, g_bodyY + 59, 29, 19);
    if (blink || state < 4)
        g_pIRender3D->DrawAtlas(atlas, &dst, &src, &tint, 0x10022);
    SetRect(src, 158, 102, 12, 57);
    SetRect(dst, g_bodyX, g_bodyY + 34, 12, 57);
    state = (g_organState >> 3) & 7;
    BodyTint(tint, state);
    if (blink || state < 4)
        g_pIRender3D->DrawAtlas(atlas, &dst, &src, &tint, 0x10022);
    SetRect(src, 243, 102, 12, 57);
    SetRect(dst, g_bodyX + 43, g_bodyY + 34, 12, 57);
    if (blink || state < 4)
        g_pIRender3D->DrawAtlas(atlas, &dst, &src, &tint, 0x10022);
    SetRect(src, 170, 134, 19, 87);
    SetRect(dst, g_bodyX + 8, g_bodyY + 66, 19, 87);
    state = (g_organState >> 6) & 7;
    BodyTint(tint, state);
    if (blink || state < 4)
        g_pIRender3D->DrawAtlas(atlas, &dst, &src, &tint, 0x10022);
    SetRect(src, 220, 134, 23, 87);
    SetRect(dst, g_bodyX + 29, g_bodyY + 66, 23, 87);
    if (blink || state < 4)
        g_pIRender3D->DrawAtlas(atlas, &dst, &src, &tint, 0x10022);
    if (g_organState & 0x4000) {
        SetRect(src, 21, 125, 18, 18);
        SetRect(dst, 21, viewport->height - 130, 18, 18);
        tint = HudColor(205.f/255, 50.f/255, 0, .85f);
        g_pIRender3D->DrawAtlas(atlas, &dst, &src, &tint, 0x10022);
    }
}

struct HudEffect { int fields00[28], blend; };
struct HudModel { int field00; char name[1]; };
extern "C" {
extern int g_pickupFrames, g_pickupIcon;
extern HudEffect*** g_hudEffects;
extern HudModel*** g_hudModels;
extern float g_fatality, g_boomerang, g_protector;
extern int g_fatalityOn, g_boomerangOn, g_protectorOn;
extern int g_hadFatality, g_hadBoomerang, g_hadProtector;
extern float g_fatalityEnd, g_boomerangEnd, g_protectorEnd;
extern int g_hudGameType;
extern NetworkCvar g_cvar_sv_DomPoints, g_cvar_sv_DomStat;
extern short g_hudTeam;
int __cdecl FindPlayerIcon(const char*);
}

// The item table has a 100-byte stride and the ammo index is at +0x3c.
struct HudWeaponInfo { int fields00[15], ammo, fields40[9]; };
extern "C" {
extern HudWeaponInfo g_hudWeaponInfo[];
extern short g_hudAmmo[], g_hudFrags;
extern int g_hudBlink;
extern float g_blinkTime, g_hudFps, g_matchStart;
extern NetworkCvar g_cvar_TimeLimit, g_cvar_FragLimit, g_cvar_CaptureLimit;
extern NetworkCvar g_cvar_PointsOfVictory, g_cvar_sv_ScoreBlue, g_cvar_sv_ScoreRed;
extern NetworkCvar g_cvar_scr_drawfps;
}

static __forceinline void DrawTeamTotals(ScreenHud* hud, HudColor& tint, float& x,
                                        int team, int blue, int red) {
    if (team == 1) {
        tint = HudColor(0, 0, 1, 1);
        hud->LargeNumber(x, 7, 2, &tint, "%i", blue);
        x -= 88;
        tint = HudColor(1, 0, 0, 1);
        hud->LargeNumber(x, 7, 2, &tint, "%i", red);
    } else if (team == 2) {
        tint = HudColor(1, 0, 0, 1);
        hud->LargeNumber(x, 7, 2, &tint, "%i", red);
        x -= 88;
        tint = HudColor(0, 0, 1, 1);
        hud->LargeNumber(x, 7, 2, &tint, "%i", blue);
    }
}

void ScreenHud::DrawStatus(HudRect* viewport) {
    float x;
    HudRect dst, src;
    HudColor tint;
    tint.r = tint.g = tint.b = tint.a = 1;
    SetRect(dst, 0, viewport->height - 110, 155, 110);
    SetRect(src, 1, 144, 155, 110);
    AdjustRect(&dst, viewport);
    g_pIRender3D->DrawAtlas(atlas, &dst, &src, &tint, 0x10022);
    if (g_hudStats[2] >= 0) {
        int x = 10;
        float y = (float)(viewport->height - 22);
        for (int i = 0; i < 9; ++i) {
            tint = HudColor(50.f/255, 13.f/255, 0, .2f);
            if (g_hudStats[7] & (1 << i))
                tint = HudColor(205.f/255, 50.f/255, 0, .85f);
            SmallNumber((float)x, y, 1, &tint, "%1.0f", (float)(i + 1));
            x += 16;
        }
    }
    float health = (float)g_hudStats[0];
    HudColor life;
    life.r = life.g = life.b = life.a = 1;
    unsigned lo, hi;
    SHINE_READ_COUNTER(lo, hi)
    float now = (float)SHINE_COUNTER_SECONDS(lo, hi);
    if (g_blinkTime == 0)
        g_blinkTime = now;
    if (now - g_blinkTime > .3f) {
        g_hudBlink = !g_hudBlink;
        g_blinkTime = now;
    }
    if (health > 100) {
        life = HudColor(1, 82.f/255, 27.f/255, .85f);
        LargeNumber(7, (float)(viewport->height - 95), 1, &life, "%3.0f", health);
    } else if (health < 25) {
        life.r = 1;
        life.g = 12.f/255;
        life.b = 0;
        if (g_hudBlink)
            LargeNumber(7, (float)(viewport->height - 95), 1, &life, "%3.0f", health);
    } else {
        life = HudColor(205.f/255, 50.f/255, 0, .85f);
        LargeNumber(7, (float)(viewport->height - 95), 1, &life, "%3.0f", health);
    }
    if (g_hudStats[2] >= 0) {
        int weapon = g_hudStats[2];
        HudWeaponInfo* item = &g_hudWeaponInfo[weapon];
        float ammo = (float)g_hudAmmo[item->ammo];
        tint.r = 205.f/255;
        tint.g = 50.f/255;
        tint.b = 0;
        tint.a = .85f;
        if (ammo < 10) {
            tint.r = 1;
            tint.g = 12.f/255;
            tint.b = 0;
            if (g_hudBlink)
                SmallNumber(20, (float)(viewport->height - 57), 1, &tint, "%3.0f", ammo);
        } else
            SmallNumber(20, (float)(viewport->height - 57), 1, &tint, "%3.0f", ammo);
    }
    float armor = (float)g_hudStats[4];
    if (armor > 100) {
        tint = HudColor(1, 82.f/255, 27.f/255, .85f);
        LargeNumber(83, (float)(viewport->height - 60), 1, &tint, "%3.0f", armor);
    } else if (armor < 25) {
        tint.r = 1;
        tint.g = 12.f/255;
        tint.b = 0;
        if (g_hudBlink && armor > 0)
            LargeNumber(83, (float)(viewport->height - 60), 1, &tint, "%3.0f", armor);
    } else {
        tint = HudColor(205.f/255, 50.f/255, 0, .85f);
        LargeNumber(83, (float)(viewport->height - 60), 1, &tint, "%3.0f", armor);
    }
    int game = g_hudGameType & 127;
    int team = g_hudTeam;
    int frags = g_hudFrags;
    int points = g_cvar_sv_DomPoints.integerValue;
    int limit = g_cvar_TimeLimit.integerValue;
    int fragLimit = g_cvar_FragLimit.integerValue;
    int captureLimit = g_cvar_CaptureLimit.integerValue;
    int victory = g_cvar_PointsOfVictory.integerValue;
    int blue = g_cvar_sv_ScoreBlue.integerValue;
    int red = g_cvar_sv_ScoreRed.integerValue;
    char pad[2];
    if (limit) {
        tint = HudColor(0, 1, 0, 1);
        int left = limit * 60 - (int)(g_flClient_game_time - g_matchStart);
        if (left > 0) {
            int minutes = left / 60, seconds = left - minutes * 60;
            g_pIRender3D->SelectFont(1);
            char text[64];
            pad[0] = pad[1] = 0;
            g_nScreen_cursor_x = viewport->width / 2;
            g_nScreen_cursor_y = 23;
            if (seconds < 10)
                pad[0] = '0';
            sprintf(text, "\\b0/255/0|%i:%s%i", minutes, pad, seconds);
            g_pIRender3D->DrawText(text, 9, -1, 1);
        }
    }
    switch (game) {
    case 2: // Deathmatch reuses sv_DomPoints for the leading frag count.
        x = (float)(viewport->width - 12);
        tint = HudColor(205.f/255, 50.f/255, 0, .85f);
        LargeNumber(x, 7, 2, &tint, "%i", frags);
        x -= 88;
        LargeNumber(x, 7, 2, &tint, "%i", points);
        if (fragLimit) {
            tint = HudColor(0, 1, 0, 1);
            x -= 88;
            LargeNumber(x, 7, 2, &tint, "%i", fragLimit);
        }
        break;
    case 4: // Team deathmatch
        if (team == 1)
            tint = HudColor(0, 0, 1, 1);
        else if (team == 2)
            tint = HudColor(1, 0, 0, 1);
        x = (float)(viewport->width - 12);
        LargeNumber(x, 7, 2, &tint, "%i", frags);
        x -= 88;
        DrawTeamTotals(this, tint, x, team, blue, red);
        if (fragLimit) {
            tint = HudColor(0, 1, 0, 1);
            x -= 88;
            LargeNumber(x, 7, 2, &tint, "%i", fragLimit);
        }
        break;
    case 3: // Capture the flag
        x = (float)(viewport->width - 12);
        DrawTeamTotals(this, tint, x, team, blue, red);
        if (captureLimit) {
            tint = HudColor(0, 1, 0, 1);
            x -= 88;
            LargeNumber(x, 7, 2, &tint, "%i", captureLimit);
        }
        break;
    case 5: // Domination
    case 6: // Assault
        x = (float)(viewport->width - 12);
        DrawTeamTotals(this, tint, x, team, blue, red);
        if (victory) {
            tint = HudColor(0, 1, 0, 1);
            x -= 88;
            LargeNumber(x, 7, 2, &tint, "%i", victory);
        }
        break;
    }
    tint = HudColor(205.f/255, 50.f/255, 0, .85f);
    if (g_cvar_scr_drawfps.integerValue) {
        if (g_fpsFrames <= 0) {
            unsigned fpsLo, fpsHi;
            SHINE_READ_COUNTER(fpsLo, fpsHi)
            float tick = (float)SHINE_COUNTER_SECONDS(fpsLo, fpsHi);
            if (g_lastFpsTime != -1) {
                if (tick != g_lastFpsTime)
                    g_hudFps = (tick - g_lastFpsTime) * .1f;
                if (g_hudFps != 0)
                    g_hudFps = 1 / g_hudFps;
            }
            g_lastFpsTime = tick;
            g_fpsFrames = 10;
        }
        --g_fpsFrames;
        if ((int)g_hudFps) {
            if (g_hudFps > 100)
                SmallNumber(2, 2, 1, &tint, "%3.0f", g_hudFps);
            else
                SmallNumber(2, 2, 1, &tint, "%2.0f", g_hudFps);
        }
    }
    DrawBody(viewport, g_hudBlink);
}

void ScreenHud::DrawTimedIndicators(HudRect* viewport) {
    if (!g_pickupFrames && pickup != -1) {
        g_pickupIcon = pickup;
        g_pickupFrames = 1;
        pickup = -1;
        pickupStart = g_flClient_game_time;
    }
    HudColor tint;
    float x, y;
    float now;
    tint.r = tint.g = tint.b = tint.a = 1;
    if (g_pickupFrames) {
        float elapsed = g_flClient_game_time - pickupStart;
        // The second half of the two-second interval uses 1 - elapsed.
        float light = elapsed >= 2 ? 0 : (elapsed < 1 ? elapsed : 1 - elapsed);
        tint.r = tint.g = tint.b = tint.a = light;
        y = (float)(viewport->height - 48);
        HudEffect* effect = (*g_hudEffects)[g_pickupIcon];
        if (effect) {
            g_pIRender3D->BeginIcons();
            int saved = effect->blend;
            effect->blend = g_pIRender3D->BlendMode(4);
            g_pIRender3D->DrawEffect(g_pickupIcon, 160, (int)y, 48, 48, &tint);
            g_pIRender3D->EndIcons(0);
            effect->blend = saved;
            ++g_pickupFrames;
        }
        if (elapsed >= 2)
            g_pickupFrames = 0;
    }
    g_fatalityOn = (int)g_fatality;
    g_boomerangOn = (int)g_boomerang;
    g_protectorOn = (int)g_protector;
    now = g_flClient_game_time;
    if (g_fatalityOn) {
        if (!g_hadFatality)
            g_fatalityEnd = now + 20;
        x = (float)(viewport->width - 64);
        y = (float)(viewport->height / 2 + 20);
        tint.r = tint.g = tint.b = tint.a = 1;
        g_pIRender3D->BeginIcons();
        g_pIRender3D->DrawSimple("si_fatality", (int)x, (int)y, 64, 64, &tint);
        g_pIRender3D->EndIcons(0);
        tint.r = tint.g = tint.b = tint.a = 1;
        LargeNumber(x - 20, y + 16, 2, &tint, "%3.0f", g_fatalityEnd - now + 1);
    }
    if (g_boomerangOn) {
        if (!g_hadBoomerang)
            g_boomerangEnd = now + 20;
        x = (float)(viewport->width - 64);
        y = (float)(viewport->height / 2 + 95);
        tint.r = tint.g = tint.b = tint.a = 1;
        g_pIRender3D->BeginIcons();
        g_pIRender3D->DrawSimple("si_boomerang", (int)x, (int)y, 64, 64, &tint);
        g_pIRender3D->EndIcons(0);
        LargeNumber(x - 20, y + 16, 2, &tint, "%3.0f", g_boomerangEnd - now + 1);
    }
    if (g_protectorOn) {
        if (!g_hadProtector)
            g_protectorEnd = now + 20;
        x = (float)(viewport->width - 64);
        y = (float)(viewport->height / 2 + 170);
        tint.r = tint.g = tint.b = tint.a = 1;
        g_pIRender3D->BeginIcons();
        g_pIRender3D->DrawSimple("si_protector", (int)x, (int)y, 64, 64, &tint);
        g_pIRender3D->EndIcons(0);
        tint.r = tint.g = tint.b = tint.a = 1;
        LargeNumber(x - 20, y + 16, 2, &tint, "%3.0f", g_protectorEnd - now + 1);
    }
    g_hadFatality = g_fatalityOn;
    g_hadBoomerang = g_boomerangOn;
    g_hadProtector = g_protectorOn;
    int red = -1, blue = -1;
    for (int i = 0; i < g_maxPlayers + g_maxBots; ++i) {
        if (!g_hudScores[i].name[0])
            continue;
        HudObject* obj = g_hudObjects[g_hudScores[i].client];
        if (obj) {
            if (obj->flags & 8)
                red = g_hudScores[i].client;
            else if (obj->flags & 4)
                blue = g_hudScores[i].client;
        }
    }
    HudRect src, dst;
    dst.width = 29;
    dst.height = 28;
    src.x = 7;
    src.y = 94;
    src.width = 29;
    src.height = 28;
    int visible = 0;
    now = g_flClient_game_time;
    if (now - (int)now < .5)
        visible = 1;
    tint = HudColor(1, 0, 0, 1);
    dst.x = viewport->width - 128;
    dst.y = 48;
    if (red != -1) {
        if (red == g_nClient_player_entity_num)
            visible = 1;
        if (visible)
            g_pIRender3D->DrawAtlas(atlas, &dst, &src, &tint, 0x22);
    }
    tint = HudColor(0, 0, 1, 1);
    dst.x = viewport->width - 40;
    dst.y = 48;
    if (blue != -1 && (blue == g_nClient_player_entity_num || visible))
        g_pIRender3D->DrawAtlas(atlas, &dst, &src, &tint, 0x22);
    int points = g_cvar_sv_DomPoints.integerValue, owners = g_cvar_sv_DomStat.integerValue;
    if ((g_hudGameType & 127) == 5 && points >= 1 && points <= 16) {
        dst.width = 29;
        dst.height = 28;
        src.width = 29;
        src.x = 37;
        src.y = 94;
        src.height = 28;
        dst.x = viewport->width - 40;
        dst.y = 48;
        for (int n = 0; n < points; ++n) {
            int team = owners & 3;
            owners >>= 2;
            if (team == 1)
                tint = HudColor(0, 0, 1, 1);
            else if (team == 2)
                tint = HudColor(1, 0, 0, 1);
            else
                tint = HudColor(.988235f, .988235f, .988235f, 1);
            g_pIRender3D->DrawAtlas(atlas, &dst, &src, &tint, 0x22);
            dst.x -= 30;
        }
    }
    g_nScreen_cursor_x = g_pIRender3D->width / 2 - 98;
    g_nScreen_cursor_y = g_pIRender3D->height - 70;
    HudObject* self = g_hudObjects[g_nClient_player_entity_num];
    if (!self)
        return;
    HudModel* model = (*g_hudModels)[self->model];
    int portrait = FindPlayerIcon(model->name);
    if (portrait == -1)
        return;
    src.y = src.x = 0;
    dst.height = dst.width = 64;
    src.height = src.width = 64;
    dst.x = g_nScreen_cursor_x;
    dst.y = g_nScreen_cursor_y;
    tint = HudColor(.988235f, .988235f, .988235f, 1);
    g_pIRender3D->DrawAtlas(portrait, &dst, &src, &tint, 0x12);
    int game = g_hudGameType & 127;
    if (game == 4 || game == 3 || game == 5 || game == 6) {
        int team = g_hudTeam;
        if (team == 1)
            tint = HudColor(0, 0, 1, 1);
        else if (team == 2)
            tint = HudColor(1, 0, 0, 1);
        dst.height = dst.width = 68;
        src.height = src.width = 68;
        dst.x = g_nScreen_cursor_x - 2;
        dst.y = g_nScreen_cursor_y - 2;
        src.x = 66;
        src.y = 70;
        g_pIRender3D->DrawAtlas(atlas, &dst, &src, &tint, 0x22);
    }
}
