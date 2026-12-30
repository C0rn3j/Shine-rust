#include "console_variables.h"
#include "animation_defs.h"

// Initial values in writable storage, before the client and server start.
long __stdcall Win32WindowProc(void*, unsigned, unsigned, unsigned);
void* g_windowCallbacks[] = {(void*)Win32WindowProc, 0};
char* g_menuMapPatterns[] = {"*.slv", "*.sdm"};

// Default ASCII 32..127 to Windows-1251 keyboard translation. The client
// can replace this table one byte at a time from the configured key map.
unsigned char g_characterMap[96] = {
    ' ', '!', 0xdd, '#', '$', '%', '&', 0xfd, '(', ')', '*', '+', 0xe1, '_', 0xfe, '?',
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 0xc6, 0xe6, 0xc1, '+', 0xde, '?',
    '@', 0xd4, 0xc8, 0xd1, 0xc2, 0xd3, 0xc0, 0xcf, 0xd0, 0xd8, 0xce, 0xcb, 0xc4, 0xdc, 0xd2, 0xd9,
    0xc7, 0xc9, 0xca, 0xdb, 0xc5, 0xc3, 0xcc, 0xd6, 0xd7, 0xcd, 0xdf, 0xf5, '/', 0xfa, '^', '_',
    '`', 0xf4, 0xe8, 0xf1, 0xe2, 0xf3, 0xe0, 0xef, 0xf0, 0xf8, 0xee, 0xeb, 0xe4, 0xfc, 0xf2, 0xf9,
    0xe7, 0xe9, 0xea, 0xfb, 0xe5, 0xe3, 0xec, 0xf6, 0xf7, 0xed, 0xff, 0xd5, '|', 0xda, '~', 0x7f
};

int g_nWaypoint_search_gen = 121;
int g_nMarkedWaypointGeneration = 1;
int g_eKey_dest = 1;
float g_effectEpsilon = 0.00001f;
float g_effectIdentity[3][3] = {{1,0,0}, {0,1,0}, {0,0,1}};

struct WaypointVar {
    NetworkCvar* variable;
    float value;
    int flags;
};

extern "C" {
extern NetworkCvar g_cvar_sv_gravity, g_cvar_pl_maxairspeed, g_cvar_pl_AirAccelerate;
WaypointVar g_waypointVars[] = {
    {&g_cvar_sv_gravity, 0, 3},
    {&g_cvar_pl_maxairspeed, 0, 3},
    {&g_cvar_pl_AirAccelerate, 0, 3},
    {0}
};

NetworkCvar g_cvar_pl_slicfriction = {"pl_slicfriction", "0.25"};
NetworkCvar g_cvar_pl_edgefriction = {"pl_edgefriction", "2"};
NetworkCvar g_cvar_joy_YawThreshold = {"joy_YawThreshold", "0.15"};
NetworkCvar g_cvar_Paused = {"Paused", "0"};

int g_nApp_active = 1;
int g_ringImage = -1, g_crosshairImage = -1;
// Inferred coordinate pairs in the HUD data. No direct code references
// identified for these two tables or the index between the chat globals.
int g_hudPanelPoints[4][3][2] = {
    {{4, 8}, {230, 10}, {210, 10}},
    {{4, 98}, {230, 100}, {210, 100}},
    {{-23, 8}, {230, 10}, {210, 10}},
    {{-23, 98}, {230, 100}, {210, 100}}
};
int g_hudRowPoints[9][2] = {
    {6, 22}, {22, 22}, {35, 22}, {49, 22}, {64, 22},
    {77, 22}, {91, 22}, {105, 22}, {119, 22}
};
int g_fpsFrames = 1;
float g_lastFpsTime = -1;
int g_skipChatKey = 1, g_hudIndex16f870 = -1, g_radioRecipient = -1;
char g_loadingAreaMask[] = {-1,-1,-1,-1,-1,-1,-1,-1};

float g_afWaist_fire_rotation_angles[3] = {32.76f, 0, 0};
float g_afServer_waist_fire_rotation_angles[3] = {32.76f, 0, 0};
CClientAnimDescriptor g_shockwaveAnimation = {"shockwave_2", 0, 49, -1, -1, 0, 0x801, 0, 0};

// The radial effects walk the ring in order, starting at its top.
float g_afRadial_trail_ring_points[14][2] = {
    {0, 1}, {0.43388f, 0.901f}, {0.78183f, 0.6235f}, {0.97493f, 0.2225f},
    {0.97493f, -0.2225f}, {0.78183f, -0.6235f}, {0.43388f, -0.901f},
    {0, -1}, {-0.43388f, -0.901f}, {-0.78183f, -0.6235f}, {-0.97493f, -0.2225f},
    {-0.97493f, 0.2225f}, {-0.78183f, 0.6235f}, {-0.43388f, 0.901f}
};

float g_spawnMins[3] = {-15, -15, 0}, g_spawnMaxs[3] = {15, 15, 64};
float g_playerHullMins[3] = {-16, -16, 0}, g_playerHullMaxs[3] = {16, 16, 64};
float g_narrowHullMins[3] = {-4, -4, 0}, g_narrowHullMaxs[3] = {4, 4, 64};
float g_cameraMins[3] = {-4, -4, -4}, g_cameraMaxs[3] = {4, 4, 4};
unsigned g_dwFloat_nan_exponent_mask = 0x7f800000;

char* g_matchStartSounds[] = {"coment/fight.wav", "coment/gamebegin.wav", "coment/start.wav"};
char* g_eeManModels[] = {
    "baster", "fatman.smd", "lr300.smd", "paul.smd", "RD_600M.smd", "ron.smd", "soldier.smd", 0
};
}
