#include "entity_client.h"
#include "input_direct.h"
#include "network_schedule.h"
#include "path_host.h"
#include "video_avi.h"

struct ClientInputHost : UIPathHost {
    void *field04, *input;
    CWin32JoystickBase* joystick;
    CWin32TrackerDriver *head, *weapon;
};
struct DemoDisplay {
    void* vtable;
    int width, height, field0c, bits;
};
typedef char CheckClientInputSize[sizeof(ClientEffectGroup) == 0x8fc ? 1 : -1];
typedef char CheckClientRuntimeSize[sizeof(ClientRuntime) == 0xa42c8 ? 1 : -1];
typedef char CheckUserCommandSize[sizeof(CUserCmd) == 16 ? 1 : -1];

extern "C" {
extern NetworkCvar g_cvar_cl_upspeed, g_cvar_cl_forwardspeed, g_cvar_cl_backspeed;
extern NetworkCvar g_cvar_cl_sidespeed, g_cvar_cl_movespeedkey, g_cvar_cl_yawspeed;
extern NetworkCvar g_cvar_cl_pitchspeed, g_cvar_cl_anglespeedkey, g_cvar_cl_alwaysrun;
extern NetworkCvar g_cvar_vr_InitTracker, g_cvar_maxFPS;
extern int g_nGame_paused, g_nDemo_fps_override, g_nClient_game_mode;
extern float g_clientAngleScale, g_flClient_pending_fall_speed;
extern short g_nClientRecoilWeapon;
extern CPlayerState g_sClient_predicted_ps;
extern int (__cdecl *g_pfnLittle_long)(int);
extern CAviRecorder* g_aviRecorder;
extern DemoDisplay* g_pIRender3D;
extern char g_demoDirectory[];
void __cdecl SizeBufferResetExtended(ShineSizeBuffer*);
void __cdecl SizeBufferWrite(ShineSizeBuffer*, const void*, int);
void __cdecl FileOpenReadIntoOutputWrapper(char*, _iobuf**);
void __cdecl PathCopyWithForwardSlashes(char*, const char*);
void __cdecl PathCopyWithoutExtensionUnbounded(const char*, char*);
void __cdecl PathAppendDefaultExtensionUnbounded(char*, const char*);
char* __cdecl FormatSharedBuffer(char*, ...);
__declspec(dllimport) int __cdecl atoi(const char*);
__declspec(dllimport) int __cdecl rand();
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
__declspec(dllimport) _iobuf* __cdecl fopen(const char*, const char*);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
__declspec(dllimport) int __cdecl fflush(_iobuf*);
__declspec(dllimport) unsigned __cdecl fread(void*, unsigned, unsigned, _iobuf*);
__declspec(dllimport) unsigned __cdecl fwrite(const void*, unsigned, unsigned, _iobuf*);
char* __cdecl strcpy(char*, const char*);
unsigned __cdecl strlen(const char*);
void* __cdecl memset(void*, int, unsigned);
double __cdecl fabs(double);
}
#pragma intrinsic(strcpy, strlen, memset, fabs)

extern ClientRuntime g_clientRuntime;
extern float g_uiSeconds;
extern CNet g_networkMessages;
extern ShineSizeBuffer g_netReceiveMessage;
extern int g_eKey_dest, g_gameStateFlag;
extern unsigned g_demoBytesWritten;
extern char g_demoName[64], g_aviName[128];
extern float g_savedDemoMaxFPS;
void CreateDirectoryTreeForPath(char*);
void NormalizeThreeAngles(float*);

void ClientRuntime::ClientWriteDemoMessage() {
    unsigned length = g_pfnLittle_long(g_netReceiveMessage.used);
    fwrite(&length, 4, 1, demoFile);
    fwrite(g_netReceiveMessage.data, g_netReceiveMessage.used, 1, demoFile);
    fflush(demoFile);
    g_demoBytesWritten += 4 + length;
}

int ClientRuntime::ClientReceiveNetworkOrDemoMessage() {
    if (playing) {
        SizeBufferResetExtended(&g_netReceiveMessage);
        unsigned count = fread(&g_netReceiveMessage.used, 4, 1, demoFile);
        g_netReceiveMessage.used = g_pfnLittle_long(g_netReceiveMessage.used);
        if (g_netReceiveMessage.used > 8192) {
            g_pEngineHost->PrintFormatted(13, "CClient::mfGetMessage: Demo message > MAX_MSGLEN");
            return 0;
        }
        if (count != 1) {
            ClientStopDemoPlayback();
            return 0;
        }
        if (!g_netReceiveMessage.used) return 0;
        if (fread(g_netReceiveMessage.data, g_netReceiveMessage.used, 1, demoFile) != 1) {
            ClientStopDemoPlayback();
            return 0;
        }
        SizeBufferResetExtended(&connection->channel.incoming);
        SizeBufferWrite(&connection->channel.incoming, g_netReceiveMessage.data, g_netReceiveMessage.used);
        g_networkMessages.NetworkMessageRead32(&connection->channel.incoming);
        g_networkMessages.NetworkMessageRead32(&connection->channel.incoming);
        g_networkMessages.NetworkMessageReadSigned16(&connection->channel.incoming);
        return g_netReceiveMessage.used;
    }
    int received = reinterpret_cast<CNetworkSubsystem*>(&g_networkMessages)->NetworkReceiveSocketMessage(connection);
    if (recording) {
        SizeBufferResetExtended(&g_netReceiveMessage);
        SizeBufferWrite(&g_netReceiveMessage, connection->channel.incoming.data, connection->channel.incoming.used);
        ClientWriteDemoMessage();
    }
    return received;
}

void ClientStopDemoRecording() {
    if (g_commandBuffer.source != 1) return;
    if (!g_clientRuntime.recording) {
        g_pEngineHost->AppendConsoleEdit("Not recording a demo.\n");
        return;
    }
    SizeBufferResetExtended(&g_netReceiveMessage);
    g_networkMessages.NetworkMessageWriteByte(&g_netReceiveMessage, 2);
    g_clientRuntime.ClientWriteDemoMessage();
    fclose(g_clientRuntime.demoFile);
    g_clientRuntime.demoFile = 0;
    g_clientRuntime.recording = 0;
    g_pEngineHost->PrintFormatted(5, "Completed demo\n");
}

static inline void GetDemoPath(char* path) {
    strncpy(g_demoName, g_commandBuffer.CommandArgumentsGetByIndex(1), 63);
    g_demoName[63] = 0;
    g_pRealShineApp->BuildPath(g_commandBuffer.CommandArgumentsGetByIndex(1), g_demoDirectory, path);
}

static inline void RecordDemo(bool client) {
    if (g_commandBuffer.source != 1) return;
    if (g_clientRuntime.recording) {
        g_pEngineHost->PrintFormatted(3, "Already recording\n");
        return;
    }
    int count = g_commandBuffer.CommandArgumentsGetCount();
    if (count != 3) {
        if (count != 4) {
            g_pEngineHost->PrintFormatted(5, client ? "RecordClient <demoname> <Serv addr> [fps]\n"
                                                   : "Record <demoname> <map> [fps]\n");
            return;
        }
        g_nDemo_fps_override = atoi(g_commandBuffer.CommandArgumentsGetByIndex(3));
        g_pEngineHost->PrintFormatted(5, "Forcing FPS to %i\n", g_nDemo_fps_override);
    } else {
        g_nDemo_fps_override = 0;
    }
    char path[128];
    GetDemoPath(path);
    g_commandBuffer.CommandExecuteText(FormatSharedBuffer(client ? "connect %s" : "lev %s",
                                        g_commandBuffer.CommandArgumentsGetByIndex(2)), 1);
    if (!client && !g_gameStateFlag) return;
    PathCopyWithoutExtensionUnbounded(path, path);
    PathAppendDefaultExtensionUnbounded(path, ".sdm");
    g_pEngineHost->PrintFormatted(5, "Recording to '%s'.\n", path);
    g_clientRuntime.demoFile = fopen(path, "wb");
    if (!g_clientRuntime.demoFile) {
        char dir[1024];
        strcpy(dir, g_demoDirectory);
        PathCopyWithForwardSlashes(dir, dir);
        int length = strlen(dir);
        if (dir[length - 1] != '/') dir[length] = '/';
        CreateDirectoryTreeForPath(dir);
        g_clientRuntime.demoFile = fopen(path, "wb");
        if (!g_clientRuntime.demoFile) {
            g_pEngineHost->PrintFormatted(3, "ERROR: Couldn't open for writing '%s'.\n", path);
            return;
        }
    }
    g_clientRuntime.demoHeader = ~0u;
    fwrite(&g_clientRuntime.demoHeader, 4, 1, g_clientRuntime.demoFile);
    g_demoBytesWritten = 0;
    g_clientRuntime.recording = 1;
}

void ClientRecordDemoCommand() { RecordDemo(false); }
void ClientRecordClientDemoCommand() { RecordDemo(true); }

// This argument order keeps the width live across VC6's scanline calculation.
static inline void SetDemoBitmap(AviBitmapHeader& header, int bits, int height, int bytes, int width) {
    header.size = sizeof(header);
    header.width = width;
    header.height = height;
    header.planes = 1;
    header.bits = bits;
    header.compression = 0;
    header.imageSize = bytes;
    header.xPixelsPerMeter = 0;
    header.yPixelsPerMeter = 0;
    header.colorsUsed = bits <= 8 ? 1 << bits : 0;
    header.importantColors = 0;
}

void ClientPlayDemoCommand() {
    if (g_commandBuffer.source != 1) return;
    if (g_commandBuffer.CommandArgumentsGetCount() < 2 || g_commandBuffer.CommandArgumentsGetCount() > 3) {
        g_pEngineHost->PrintFormatted(5, "Play <demoname> [aviname]: plays a demo\n");
        return;
    }
    if (g_clientRuntime.recording) ClientStopDemoRecording();
    g_clientRuntime.ClientDisconnectAndReset("Play demo", 0);
    char path[256];
    GetDemoPath(path);
    PathCopyWithoutExtensionUnbounded(path, path);
    PathAppendDefaultExtensionUnbounded(path, ".sdm");
    g_pEngineHost->PrintFormatted(5, "Playing demo from '%s'.\n", path);
    FileOpenReadIntoOutputWrapper(path, &g_clientRuntime.demoFile);
    if (!g_clientRuntime.demoFile) {
        g_pEngineHost->PrintFormatted(5, "ERROR: couldn't open.\n");
        g_clientRuntime.demoPlaybackIndex = -1;
        return;
    }
    g_clientRuntime.playing = 1;
    g_clientRuntime.enabled = 2;
    g_eKey_dest = 0;
    fread(&g_clientRuntime.demoHeader, 4, 1, g_clientRuntime.demoFile);
    g_clientRuntime.connection = reinterpret_cast<CNetworkSubsystem*>(&g_networkMessages)->NetworkAllocateSocketRecord();
    g_clientRuntime.connection->inactive = 1;
    if (g_commandBuffer.CommandArgumentsGetCount() != 3) return;
    g_pRealShineApp->BuildPath(g_commandBuffer.CommandArgumentsGetByIndex(2), g_demoDirectory, path);
    PathCopyWithoutExtensionUnbounded(path, path);
    PathAppendDefaultExtensionUnbounded(path, ".avi");
    if (g_aviRecorder) {
        if (!_stricmp(path, g_aviName)) return;
        g_aviRecorder->AviRecorderCloseAndExitLibrary();
        delete g_aviRecorder;
    }
    g_aviRecorder = new CAviRecorder;
    AviBitmapHeader header;
    SetDemoBitmap(header, g_pIRender3D->bits, g_pIRender3D->height,
                  ((g_pIRender3D->bits * g_pIRender3D->width + 31) / 32 << 2) * g_pIRender3D->height,
                  g_pIRender3D->width);
    g_aviRecorder->AviRecorderInitializeLibrary();
    if (!g_aviRecorder->AviRecorderOpenCompressedStream(path, 30, &header)) {
        delete g_aviRecorder;
        g_aviRecorder = 0;
    }
}

void ClientRuntime::ClientFinishTimedemoAndPrintFps() {
    timedemo = 0;
    g_cvar_maxFPS.ConsoleVariableSetFloatValue(g_savedDemoMaxFPS);
    int frames = demoFrame - 1;
    float seconds = g_uiSeconds - timedemoStartTime;
    if (seconds == 0) seconds = 1;
    g_pEngineHost->PrintFormatted(5, "%i Frames, %5.1f Seconds, %5.1f FPS\n\n", frames, seconds, frames / seconds);
}

static inline float CvarValue(NetworkCvar& var) { return var.numericValue; }

void ClientTimeDemoCommand() {
    if (g_commandBuffer.source != 1) return;
    if (g_commandBuffer.CommandArgumentsGetCount() < 2 || g_commandBuffer.CommandArgumentsGetCount() > 3) {
        g_pEngineHost->PrintFormatted(5, "Timedemo <demoname> [aviname]: plays a demo\n");
        return;
    }
    ClientPlayDemoCommand();
    g_savedDemoMaxFPS = CvarValue(g_cvar_maxFPS);
    g_cvar_maxFPS.ConsoleVariableSetFloatValue(999);
    g_clientRuntime.timedemo = 1;
    g_clientRuntime.field8e0 = 0;
    g_clientRuntime.timedemoStartTime = 0;
    g_clientRuntime.demoFrame = 0;
}

void RenderEffectParams::StepViewWeaponBobOrSpring(float delta) {
    double time;
    if (delta == 0) {
        time = g_uiSeconds - field34;
        field34 = g_uiSeconds;
        if (time > 1.0) time = 1.0;
        else if (time < 0.0) time = 0.01;
    } else {
        time = delta;
        if (time > 1.0) time = 1.0;
        else if (time < 0.001) time = 0.001;
        field34 += time;
    }
    while (time > 0) {
        if (time > 0.02) StepDampedSpringVector3(0.02f);
        else StepDampedSpringVector3((float)time);
        time -= 0.02;
    }
}

void RenderEffectParams::InitializeVectorRecordDefaults() {
    v04[0] = v04[1] = v04[2] = 0;
    v10[0] = v10[1] = v10[2] = 0;
    v1c[0] = v1c[1] = v1c[2] = 1;
    v28[0] = v28[1] = v28[2] = 0;
    field34 = 0;
    v38[0] = v38[1] = v38[2] = 0.5f;
    v44[0] = v44[1] = v44[2] = 0.2f;
    v50[0] = v50[1] = v50[2] = 0;
    v5c[0] = v5c[1] = v5c[2] = 0.5f;
}

void ClientEffectGroup::InitializeClientVariableBatchAndRecords() {
    g_cvar_cl_upspeed.ConsoleVariableRegister();
    g_cvar_cl_forwardspeed.ConsoleVariableRegister();
    g_cvar_cl_backspeed.ConsoleVariableRegister();
    g_cvar_cl_sidespeed.ConsoleVariableRegister();
    g_cvar_cl_movespeedkey.ConsoleVariableRegister();
    g_cvar_cl_yawspeed.ConsoleVariableRegister();
    g_cvar_cl_pitchspeed.ConsoleVariableRegister();
    g_cvar_cl_anglespeedkey.ConsoleVariableRegister();
    g_cvar_cl_alwaysrun.ConsoleVariableRegister();
    first.InitializeVectorRecordDefaults();
    second.InitializeVectorRecordDefaults();
}

enum ClientButton {
    MouseLook, TurnLeft, TurnRight, Forward, Back, LookUp, LookDown,
    MoveLeft, MoveRight, Strafe, Speed, Medipack, Jump, Attack, MoveUp, MoveDown
};
enum ClientButtonBits { Held = 1, Pressed = 2, Released = 4 };

float ClientEffectGroup::ClientInputConsumeButtonFraction(InputButton* button) {
    int pressed = button->flags & Pressed;
    int released = button->flags & Released;
    int down = button->flags & Held;
    float value = 0;
    if (pressed && !released) value = down ? 0.5f : 0;
    // Both release-only outcomes are zero. VC6 retains the held-state test.
    if (released && !pressed) {
        if (down) value = 0;
        else value = 0;
    }
    if (!pressed && !released) value = down ? 1.0f : 0.0f;
    if (pressed && released) value = down ? 0.75f : 0.25f;
    button->flags &= Held;
    if (button->value != 0) {
        value += button->value * 0.0005 / frameDelta;
        button->value = 0;
    }
    return value;
}

void ClientEffectGroup::ClientInputUpdateViewAnglesForCommand(CUserCmd* cmd) {
    double delta[3];
    ClientUpdateViewBobAndAngles(delta);
    previousPitch = viewAngles[0];
    previousYaw = viewAngles[1];
    if (!g_cvar_vr_InitTracker.integerValue) {
        float speed;
        if (buttons[Speed].flags & Held) {
            speed = frameDelta * g_cvar_cl_anglespeedkey.numericValue;
            // VC6 narrows this signed short mask to an AND on the low byte.
            reinterpret_cast<short&>(cmd->buttons) &= ~16;
        } else {
            speed = frameDelta;
            cmd->buttons |= 16;
        }
        speed *= g_clientAngleScale;
        if (!(buttons[Strafe].flags & Held)) {
            viewAngles[1] -= speed * CvarValue(g_cvar_cl_yawspeed) * ClientInputConsumeButtonFraction(&buttons[TurnRight]);
            viewAngles[1] += speed * CvarValue(g_cvar_cl_yawspeed) * ClientInputConsumeButtonFraction(&buttons[TurnLeft]);
        }
        if (buttons[MouseLook].flags & Held) {
            viewAngles[0] -= speed * CvarValue(g_cvar_cl_pitchspeed) * ClientInputConsumeButtonFraction(&buttons[Forward]);
            viewAngles[0] += speed * CvarValue(g_cvar_cl_pitchspeed) * ClientInputConsumeButtonFraction(&buttons[Back]);
        }
        float up = ClientInputConsumeButtonFraction(&buttons[LookUp]);
        float down = ClientInputConsumeButtonFraction(&buttons[LookDown]);
        viewAngles[0] -= speed * CvarValue(g_cvar_cl_pitchspeed) * up;
        viewAngles[0] += speed * CvarValue(g_cvar_cl_pitchspeed) * down;
    }
    viewAngles[0] += delta[0];
    viewAngles[1] += delta[1];
    viewAngles[2] += delta[2];
    if (viewAngles[0] - previousPitch > 90) viewAngles[0] = previousPitch + 90;
    else if (previousPitch - viewAngles[0] > 90) viewAngles[0] = previousPitch - 90;
    for (int i = 0; i < 3; ++i)
        cmd->angles[i] = (short)(viewAngles[i] * (65536.0f / 360.0f));
}

void ClientEffectGroup::ClientInputBuildUserCommand(CUserCmd* cmd) {
    if (g_clientRuntime.signonStage != 4) return;
    memset(cmd, 0, sizeof(*cmd));
    if (!g_nGame_paused) {
        ClientApplyInputRecoilJitter();
        ClientInputUpdateViewAnglesForCommand(cmd);
        float forward = 0, right = 0, up = 0;
        if (buttons[Strafe].flags & Held) {
            right += CvarValue(g_cvar_cl_sidespeed) * ClientInputConsumeButtonFraction(&buttons[TurnRight]);
            right -= CvarValue(g_cvar_cl_sidespeed) * ClientInputConsumeButtonFraction(&buttons[TurnLeft]);
        }
        right += CvarValue(g_cvar_cl_sidespeed) * ClientInputConsumeButtonFraction(&buttons[MoveRight]);
        right -= CvarValue(g_cvar_cl_sidespeed) * ClientInputConsumeButtonFraction(&buttons[MoveLeft]);
        up += CvarValue(g_cvar_cl_upspeed) * ClientInputConsumeButtonFraction(&buttons[MoveUp]);
        up -= CvarValue(g_cvar_cl_upspeed) * ClientInputConsumeButtonFraction(&buttons[MoveDown]);
        if (!(buttons[MouseLook].flags & Held)) {
            forward += CvarValue(g_cvar_cl_forwardspeed) * ClientInputConsumeButtonFraction(&buttons[Forward]);
            forward -= CvarValue(g_cvar_cl_backspeed) * ClientInputConsumeButtonFraction(&buttons[Back]);
        }
        if (((buttons[Speed].flags & Held) && !g_cvar_cl_alwaysrun.integerValue) ||
            (!(buttons[Speed].flags & Held) && g_cvar_cl_alwaysrun.integerValue)) {
            forward *= g_cvar_cl_movespeedkey.numericValue;
            right *= g_cvar_cl_movespeedkey.numericValue;
            up *= g_cvar_cl_movespeedkey.numericValue;
        }
        if (forward > 127) forward = 127; else if (forward < -128) forward = -128;
        cmd->forward = (char)forward;
        if (right > 127) right = 127; else if (right < -128) right = -128;
        cmd->right = (char)right;
        if (up > 127) up = 127; else if (up < -128) up = -128;
        cmd->up = (char)up;
        if (buttons[Attack].flags & (Held | Pressed)) cmd->buttons |= 1;
        buttons[Attack].flags &= ~Pressed;
        if (buttons[Jump].flags & (Held | Pressed)) cmd->buttons |= 2;
        buttons[Jump].flags &= ~Pressed;
    } else {
        for (int i = 0; i < 3; ++i)
            cmd->angles[i] = (short)(viewAngles[i] * (65536.0f / 360.0f));
    }
    cmd->serverTime = g_clientRuntime.clientTime;
}

#define COPY_VECTOR(out, in) do { (out)[0] = (in)[0]; (out)[1] = (in)[1]; (out)[2] = (in)[2]; } while (0)

void ClientEffectGroup::ClientInputGenerateAndSendCommands() {
    if (g_clientRuntime.enabled != 2) return;
    if (g_clientRuntime.signonStage == 4) {
        frameDelta = g_uiSeconds - lastInputTime;
        if (frameDelta > 0.2) frameDelta = 0.2f;
        lastInputTime = g_uiSeconds;
        int index = ++commandNumber & 63;
        static_cast<ClientInputHost*>(g_pRealShineApp)->weapon->Slot10();
        if (static_cast<ClientInputHost*>(g_pRealShineApp)->head->enabled) {
            static_cast<ClientInputHost*>(g_pRealShineApp)->head->Slot10();
            if (!static_cast<ClientInputHost*>(g_pRealShineApp)->weapon->enabled)
                COPY_VECTOR(viewAngles, savedViewAngles);
        } else COPY_VECTOR(savedViewAngles, viewAngles);
        CUserCmd cmd;
        ClientInputBuildUserCommand(&cmd);
        static_cast<ClientInputHost*>(g_pRealShineApp)->joystick->Slot0c(&cmd);
        reinterpret_cast<CUserCmd*>(commandHistory)[index] = cmd;
    }
    g_clientRuntime.ClientBuildAndSendMoveCommands();
}

static inline void SubtractVector(float* out, const float* a, const float* b) {
    out[0] = a[0] - b[0];
    out[1] = a[1] - b[1];
    out[2] = a[2] - b[2];
}

static inline void ScaleVector(float* out, const float* a, float scale) {
    out[0] = a[0] * scale;
    out[1] = a[1] * scale;
    out[2] = a[2] * scale;
}

// v04 follows the target v10 at rate v1c. The spring acts on offset v50
// through velocity v28, with impulse scale v5c, friction v38 and damping v44.
void RenderEffectParams::StepDampedSpringVector3(float dt) {
    float change[3], impulse[3], cube[3], factor[3];
    int i;
    SubtractVector(change, v10, v04);
    for (i = 0; i < 3; ++i) change[i] *= v1c[i];
    ScaleVector(change, change, dt);
    v04[0] += change[0];
    v04[1] += change[1];
    v04[2] += change[2];
    impulse[0] = v04[0] - v50[0];
    impulse[1] = v04[1] - v50[1];
    impulse[2] = v04[2] - v50[2];
    ScaleVector(impulse, impulse, dt);
    for (i = 0; i < 3; ++i) impulse[i] *= v5c[i];
    // Keep the old velocity for trapezoidal integration.
    COPY_VECTOR(change, v28);
    v28[0] += impulse[0];
    v28[1] += impulse[1];
    v28[2] += impulse[2];
    ScaleVector(impulse, v44, dt);
    for (i = 0; i < 3; ++i) {
        cube[i] = impulse[i] * (impulse[i] * impulse[i]);
        factor[i] = 1.0f / (cube[i] + impulse[i] + 1.0f);
        v28[i] *= factor[i];
    }
    for (i = 0; i < 3; ++i) {
        if (v28[i] > 0) {
            v28[i] -= (v38[i] + 0.00001) * dt;
            if (v28[i] < 0) v28[i] = 0;
        } else {
            v28[i] += (v38[i] + 0.00001) * dt;
            if (v28[i] > 0) v28[i] = 0;
        }
    }
    change[0] += v28[0];
    change[1] += v28[1];
    change[2] += v28[2];
    ScaleVector(change, change, 0.5f);
    float step = dt * 50;
    v50[0] = step * change[0] + v50[0];
    v50[1] = step * change[1] + v50[1];
    v50[2] = step * change[2] + v50[2];
}

#define RandomFraction() ((rand() & 32767) * (1.0f / 32767.0f))
#define CenteredRandom() ((RandomFraction() - 0.5) * 2)

void ClientEffectGroup::ClientApplyInputRecoilJitter() {
    if (g_flClient_pending_fall_speed != 0) {
        float dip = g_flClient_pending_fall_speed * -0.01;
        if (dip < -7) dip = -7;
        // The last two springs in the runtime control view origin and weapon.
        g_clientRuntime.fourth.v28[2] += dip;
        if (g_clientRuntime.fourth.v28[2] < dip) g_clientRuntime.fourth.v28[2] = dip;
        float weapon = 0;
        if (fabs(dip) > 1.5) {
            if (fabs(dip) < 4.5) weapon = (dip - 1.5) * 0.125;
            else weapon = (dip - 3) * 0.25;
        }
        if (g_sClient_predicted_ps.stats[2] == 5) weapon *= 0.25;
        g_clientRuntime.fifth.v28[2] += weapon;
        if (g_clientRuntime.fifth.v28[2] < weapon) g_clientRuntime.fifth.v28[2] = weapon;
        if (g_nClient_game_mode != 1) {
            float speed = g_flClient_pending_fall_speed;
            if (speed > 1200) speed = 1200;
            if (speed > 300) {
                float kick = (speed - 300) * 0.003;
                kick += RandomFraction() * (kick + 0.1);
                float sign = RandomFraction();
                if (sign + sign > 1) kick = -kick;
                kick *= 0.6;
                third.v28[0] += (-3.2 - RandomFraction()) * kick;
                third.v28[2] += kick;
                third.v04[0] += (-2.5 - RandomFraction()) * kick;
                third.v04[2] -= kick;
            }
        }
        g_flClient_pending_fall_speed = 0;
    }
    if (!g_nClientRecoilWeapon) return;
    if (g_nClient_game_mode != 1) {
        switch (g_nClientRecoilWeapon) {
        case 1:
            second.v28[0] -= 0.5 + RandomFraction() * 0.25;
            second.v28[1] -= 0.2 + RandomFraction() * 0.15;
            break;
        case 2:
            second.v28[0] = second.v28[0] + RandomFraction() * 0.22 - 0.55;
            second.v28[1] = second.v28[1] + RandomFraction() * 0.1 - 0.4;
            second.v28[2] -= 0.6 + RandomFraction() * 0.12;
            break;
        case 3:
            second.v28[0] -= 2.5 + RandomFraction() * 0.5;
            second.v28[1] -= 1.3 + RandomFraction() * 1.2;
            second.v28[2] += 3.0 - RandomFraction() * 1.5;
            break;
        case 4:
            second.v28[0] += 4.0 - RandomFraction() * 1.5;
            second.v28[1] -= 2.5 + RandomFraction() * 0.5;
            second.v28[2] += 3.0 - RandomFraction() * 1.5;
            break;
        case 5:
            second.v28[0] -= 4.0 + RandomFraction() * 1.5;
            second.v28[1] -= 1.1 + RandomFraction() * 0.4;
            break;
        case 6:
            second.v28[0] -= 0.5 + RandomFraction() * 0.2;
            second.v28[1] += 0.3 - RandomFraction() * 0.5;
            break;
        case 7:
            second.v28[0] = second.v28[0] + RandomFraction() * 0.4 - 0.2;
            second.v28[1] = second.v28[1] + RandomFraction() * 0.4 - 0.2;
            second.v28[2] += 0.5 - RandomFraction();
            break;
        }
    }
    g_nClientRecoilWeapon = 0;
}

#define SET_VECTOR(v, value) ((v)[0] = (v)[1] = (v)[2] = (value))
#define SetSpring(s, follow, impulse, friction, damping) do { \
    SET_VECTOR(s.v1c, follow); SET_VECTOR(s.v5c, impulse); \
    SET_VECTOR(s.v38, friction); SET_VECTOR(s.v44, damping); \
} while (0)
#define ClearSpring(s) do { \
    SET_VECTOR(s.v10, 0); SET_VECTOR(s.v50, 0); SET_VECTOR(s.v28, 0); \
} while (0)

static inline void AddOffsets(double* out, const float* a, const float* b) {
    out[0] = a[0] + b[0];
    out[1] = a[1] + b[1];
    out[2] = a[2] + b[2];
}

void ClientEffectGroup::ClientUpdateViewBobAndAngles(double* delta) {
    int health = g_sClient_predicted_ps.stats[0];
    int head = (g_sClient_predicted_ps.organState >> 9) & 3;
    int legs = (g_sClient_predicted_ps.organState >> 6) & 3;
    delta[0] = delta[1] = delta[2] = 0;
    SetSpring(first, 0.4f, 0.2f, 0.01f, 1.5f);
    SET_VECTOR(second.v1c, 0.7f);
    second.v5c[1] = second.v5c[2] = 1.15f;
    second.v5c[0] = 0.8f;
    SET_VECTOR(second.v38, 0.03f);
    second.v44[2] = 5.52f;
    second.v44[1] = 5.52f;
    second.v44[0] = 5.17f;
    SetSpring(third, 0.9f, 6.1f, 0.03f, 2.55f);
    if ((float)health > 0) {
        if (head) {
            if (RandomFraction() > 0.97) {
                float scale = 12;
                if (head != 1) scale = 30;
                first.v10[0] = scale * CenteredRandom() * 1.5;
                first.v10[1] = scale * CenteredRandom() * 1.5;
                first.v10[2] = scale * CenteredRandom();
            }
        } else {
            first.v10[0] = first.v10[2] = first.v10[1] = 0;
            SET_VECTOR(first.v50, 0);
            SET_VECTOR(first.v28, 0);
        }
        switch (legs) {
        case 0: SetSpring(third, 1.5f, 1, 0.04f, 5.95f); break;
        case 1: SetSpring(third, 1.5f, 0.8f, 0.015f, 4.2f); break;
        case 2: SetSpring(third, 1.5f, 0.6f, 0.015f, 3.8f); break;
        }
        SubtractVector(viewAngles, viewAngles, viewDelta);
        NormalizeThreeAngles(viewDelta);
        for (int i = 0; i < 3; ++i) {
            if (viewDelta[i] > 180) viewDelta[i] -= 360;
            else if (viewDelta[i] < -180) viewDelta[i] += 360;
        }
        double residual[3];
        residual[0] = viewDelta[0] - first.v50[0];
        residual[1] = viewDelta[1] - first.v50[1];
        residual[2] = viewDelta[2] - first.v50[2];
        residual[0] -= third.v50[0];
        residual[1] -= third.v50[1];
        residual[2] -= third.v50[2];
        second.v50[0] = (float)residual[0];
        second.v50[1] = (float)residual[1];
        second.v50[2] = (float)residual[2];
        first.StepViewWeaponBobOrSpring(0);
        second.StepViewWeaponBobOrSpring(0);
        third.StepViewWeaponBobOrSpring(0);
        AddOffsets(delta, second.v50, first.v50);
        delta[0] += third.v50[0];
        delta[1] += third.v50[1];
        delta[2] += third.v50[2];
        viewDelta[0] = (float)delta[0];
        viewDelta[1] = (float)delta[1];
        viewDelta[2] = (float)delta[2];
    } else {
        first.v10[0] = first.v10[2] = first.v10[1] = 0;
        SET_VECTOR(first.v50, 0);
        SET_VECTOR(first.v28, 0);
        ClearSpring(second);
        ClearSpring(third);
        viewDelta[0] = viewDelta[1] = viewDelta[2] = 0;
    }
}
