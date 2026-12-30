#include "client_snapshot.h"
#include "app_win32.h"
#include "cd_audio.h"
#include "cycle_timer.h"
#include "entity_client.h"
#include "guard.h"
#include "loading_text.h"
#include "resource_file.h"
#include "sound_dispatch.h"
#include "video_avi.h"
#include "world_collision.h"

extern "C" {
extern NetworkCvar g_cvar_cl_Name, g_cvar_cl_Color, g_cvar_cl_Model, g_cvar_cl_Menu;
extern NetworkCvar g_cvar_cl_Console, g_cvar_cl_TimeNudge, g_cvar_cl_TimeOut, g_cvar_cl_ShowNet;
extern NetworkCvar g_cvar_cl_AutoSwitch, g_cvar_cl_IdentityTarget, g_cvar_cl_CrosshaireType;
extern NetworkCvar g_cvar_cl_CrosshaireSize, g_cvar_cl_PacketDup, g_cvar_cl_MaxPackets;
extern NetworkCvar g_cvar_cl_Stereo_Separation, g_cvar_net_crypt;
extern int g_nServer_active, g_clientSignonStage, g_demoPlaybackIndex, g_nDemo_fps_override;
extern int g_viewActive, g_connectAttemptActive, g_nSound_last_channel_index, g_clientSounds[];
extern int g_nScoreboard_max_clients, g_nScoreboard_max_bots, g_nDeferred_scoreboard_queue_count;
extern int g_ringImage, g_crosshairImage, g_predictedMoveType;
extern int g_hudMatchFlags, g_nScreen_cursor_y, g_nScreen_cursor_x;
extern float g_flClient_game_time;
extern char g_demoNames[][16], *g_szClient_center_status_text;
extern unsigned char g_abScoreboard_received_flags[];
extern ClientScoreEntry *g_pScoreboard_entries, g_deferredScores[];
extern ShineNetworkSocket* g_pClientConnection;
extern int g_nDemo_playing;
extern int g_nEnable_rdtsc_profiling, g_nClient_predict_active;
extern double g_dEngine_frame_delta_sec;
extern ShineSizeBuffer g_sClientMsgBuffer;
extern CAviRecorder* g_aviRecorder;
extern SnapshotHudDisplay* g_pIRender3D;
void __cdecl SizeBufferInitialize(ShineSizeBuffer*, int);
void __cdecl SizeBufferResetExtended(ShineSizeBuffer*);
void __cdecl ConsoleVariableSetStringByName(char*, char*);
char* __cdecl FormatSharedBuffer(char*, ...);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) int __cdecl fclose(_iobuf*);
__declspec(dllimport) char* __cdecl strtok(char*, const char*);
char* __cdecl strcpy(char*, const char*);
void* __cdecl memset(void*, int, unsigned);
void* __cdecl memcpy(void*, const void*, unsigned);
double __cdecl fabs(double);
}
extern CNet g_networkMessages;
extern float g_uiSeconds;
void ClientWriteFormattedDebugLog(const char*, ...);
extern ClientRuntime g_clientRuntime;
extern CClientGame g_clientGame;
extern int g_eKey_dest, g_lanSocketActive;
extern float g_vectorOrigin[3];
void ClientRecordDemoCommand();
void ClientRecordClientDemoCommand();
void ClientStopDemoRecording();
void ClientPlayDemoCommand();
void ClientTimeDemoCommand();
void ClientLoadWeaponHudIcons();
void __fastcall InitializeHudCommandMenu(AppHud*);

#define NET_STATE (*reinterpret_cast<CNetworkSubsystem*>(&g_networkMessages))
#define DELTA (*reinterpret_cast<NetworkDelta*>(&g_networkMessages))
#define INCOMING (&g_pClientConnection->channel.incoming)
#define CLIENT_PARSER (*reinterpret_cast<ClientParser*>(parser))
#define SNAPSHOT_GAME (*reinterpret_cast<SnapshotGame*>(&g_clientGame))
// Both sound messages pass pointers in stack slots six and seven.
#define SNAPSHOT_AUDIO (*reinterpret_cast<SnapshotAudio*>(&g_sound))

void ClientRuntime::ClientInitialize() {
    SizeBufferInitialize(&reliable, 1024);
    g_clientGame.ClientStateInitialize();
    effects.InitializeClientVariableBatchAndRecords();
    g_cvar_cl_Name.ConsoleVariableRegister();
    g_cvar_cl_Color.ConsoleVariableRegister();
    g_cvar_cl_Model.ConsoleVariableRegister();
    g_cvar_cl_Menu.ConsoleVariableRegister();
    g_cvar_cl_Console.ConsoleVariableRegister();
    g_cvar_cl_TimeNudge.ConsoleVariableRegister();
    g_cvar_cl_TimeOut.ConsoleVariableRegister();
    g_cvar_cl_ShowNet.ConsoleVariableRegister();
    g_cvar_cl_AutoSwitch.ConsoleVariableRegister();
    g_cvar_cl_IdentityTarget.ConsoleVariableRegister();
    g_cvar_cl_CrosshaireType.ConsoleVariableRegister();
    g_cvar_cl_CrosshaireSize.ConsoleVariableRegister();
    g_cvar_cl_PacketDup.ConsoleVariableRegister();
    g_cvar_cl_MaxPackets.ConsoleVariableRegister();
    g_cvar_cl_Stereo_Separation.ConsoleVariableRegister();
    g_commandBuffer.CommandRegister("record", ClientRecordDemoCommand);
    g_commandBuffer.CommandRegister("recordclient", ClientRecordClientDemoCommand);
    g_commandBuffer.CommandRegister("stop", ClientStopDemoRecording);
    g_commandBuffer.CommandRegister("play", ClientPlayDemoCommand);
    g_commandBuffer.CommandRegister("timedemo", ClientTimeDemoCommand);
    gameInitialized = 1;
    messageNumbers[0] = -9999999;
    messageNumbers[1] = -9999999;
    messageTimes[0] = -9999999.0f;
    messageTimes[1] = -9999999.0f;
    messageTimes[2] = -9999999.0f;
    messageTimes[3] = -9999999.0f;
    messageTimes[4] = -9999999.0f;
    messageTimes[5] = -9999999.0f;
}

void ClientRuntime::ClientShutdownSoundAndMemory(int mode) {
    if (gameInitialized) {
        g_sound.SoundDispatchControlEvent(-1, -2, 0, -1);
        if (!g_nServer_active)
            ((CRealShineApp*)g_pRealShineApp)->ClearGameMemory(mode);
        SizeBufferResetExtended(&reliable);
    }
}

void ClientRuntime::ClientFreeGameAndStopAviRecording() {
    gameInitialized = 0;
    g_clientGame.ClientFreeGameArraysAndObjects();
    if (g_aviRecorder) {
        g_pEngineHost->PrintFormatted(5, "Stop recording AVI file\n");
        g_aviRecorder->AviRecorderCloseAndExitLibrary();
        delete g_aviRecorder;
        g_aviRecorder = 0;
    }
}

void ClientRuntime::ClientUpdateServerTimeFromSnapshots() {
    if (g_clientRuntime.enabled != 2) {
        clientTime = 0;
        return;
    }
    if (g_clientSignonStage == 3) {
        if (!newSnapshot)
            return;
        newSnapshot = 0;
        if (!(CLIENT_PARSER.lastPacket.flags & 1)) {
            signonStage = 4;
            g_eKey_dest = 0;
            ClientSendSignonStageCommands();
            serverTimeDelta = CLIENT_PARSER.lastPacket.serverTime - g_clientRuntime.realtime;
            previousTime = CLIENT_PARSER.lastPacket.serverTime;
            firstServerTime = CLIENT_PARSER.lastPacket.serverTime;
        }
    }
    if (g_clientSignonStage != 4)
        return;
    if (!CLIENT_PARSER.lastPacket.valid)
        g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
            "mClParse.mLastPacket.bValid", "F:\\prejects\\shine2\\ShineDll\\Engine\\Client\\Client.cpp", 195);
    if (CLIENT_PARSER.lastPacket.serverTime < oldFrameServerTime)
        g_pEngineHost->PrintFormatted(3, "mClParse.mLastPacket.serverTime < mSnapOldFrameServerTime\n");
    oldFrameServerTime = CLIENT_PARSER.lastPacket.serverTime;
    float nudge = g_cvar_cl_TimeNudge.numericValue;
    clientTime = realtime + (serverTimeDelta - nudge);
    if (clientTime < previousTime)
        clientTime = previousTime;
    previousTime = clientTime;
    if (realtime + serverTimeDelta >= CLIENT_PARSER.lastPacket.serverTime - 0.01)
        extrapolated = 1;
    if (newSnapshot)
        ClientAdjustServerTimeDelta();
}

void ClientRuntime::ClientAdjustServerTimeDelta() {
    newSnapshot = 0;
    if (playing)
        return;
    float delta = CLIENT_PARSER.lastPacket.serverTime - realtime;
    float error = (float)fabs(delta - serverTimeDelta);
    if (error > 0.5) {
        serverTimeDelta = delta;
        clientTime = CLIENT_PARSER.lastPacket.serverTime;
        previousTime = CLIENT_PARSER.lastPacket.serverTime;
    } else if (error > 0.1) {
        serverTimeDelta = (serverTimeDelta + delta) * 0.5;
    } else if (extrapolated) {
        extrapolated = 0;
        serverTimeDelta -= 0.002;
    } else {
        serverTimeDelta += 0.001;
    }
}

int ClientRuntime::ClientShouldSendMoveCommands() {
    if (playing)
        return 0;
    if (g_pClientConnection->channel.loopback == 1)
        return 1;
    if (g_cvar_cl_MaxPackets.integerValue < 15)
        g_cvar_cl_MaxPackets.ConsoleVariableSetStringValue("15");
    else if (g_cvar_cl_MaxPackets.integerValue > 100)
        g_cvar_cl_MaxPackets.ConsoleVariableSetStringValue("100");
    int index = (connection->channel.outgoingSequence - 1) & 63;
    float rate = g_cvar_cl_MaxPackets.numericValue;
    if (realtime - effects.outgoingPackets[index].realtime >= (1000.0f / rate) * 0.001f)
        return 1;
    return 0;
}

void ClientRuntime::ClientBuildAndSendMoveCommands() {
    if (!ClientShouldSendMoveCommands())
        return;
    unsigned char buffer[4096];
    CUserCmd blank;
    ShineSizeBuffer msg;
    msg.data = buffer;
    msg.capacity = sizeof(buffer);
    msg.used = 0;
    msg.bit_offset = 0;
    memset(&blank, 0, sizeof(blank));
    CUserCmd* cmd = &blank;
    ClientParser* parse = (ClientParser*)parser;
    g_networkMessages.NetworkMessageWriteByte(&msg, 7);
    g_networkMessages.NetworkMessageWrite32Bits_100011b0(&msg, outgoingSequence);
    g_networkMessages.NetworkMessageWrite32Bits_100011b0(&msg, parse->messageSequence);
    g_networkMessages.NetworkMessageWrite32Bits_100011b0(&msg, serverCommand);
    for (int seq = lastAckCommand + 1; seq <= commandSequence; ++seq) {
        g_networkMessages.NetworkMessageWriteByte(&msg, 5);
        g_networkMessages.NetworkMessageWrite32Bits_100011b0(&msg, seq);
        g_networkMessages.NetworkMessageWriteString(&msg, reliableCommands[seq & 63]);
    }
    if (g_cvar_cl_PacketDup.integerValue < 0)
        g_cvar_cl_PacketDup.ConsoleVariableSetStringValue("0");
    else if (g_cvar_cl_PacketDup.integerValue > 5)
        g_cvar_cl_PacketDup.ConsoleVariableSetStringValue("5");
    int index = (connection->channel.outgoingSequence - 1 - g_cvar_cl_PacketDup.GetInteger()) & 63;
    int count = effects.commandNumber - effects.outgoingPackets[index].commandNumber;
    if (count > 64)
        g_pEngineHost->ErrorFormatted("MAX_SNAPUCMDS");
    if (count >= 1) {
        if (parse->lastPacket.valid && parse->messageSequence == parse->lastPacket.messageNum)
            g_networkMessages.NetworkMessageWriteByte(&msg, 3);
        else
            g_networkMessages.NetworkMessageWriteByte(&msg, 4);
        g_networkMessages.NetworkMessageWriteByte(&msg, count);
        for (int i = 0; i < count; ++i) {
            int number = effects.commandNumber - count + 1;
            CUserCmd* next = &((CUserCmd*)effects.commandHistory)[(number + i) & 63];
            DELTA.NetworkWriteCompactRecordDelta(&msg, cmd, next);
            cmd = next;
        }
    }
    index = connection->channel.outgoingSequence & 63;
    effects.outgoingPackets[index].realtime = realtime;
    effects.outgoingPackets[index].serverTime = cmd->serverTime;
    effects.outgoingPackets[index].commandNumber = effects.commandNumber;
    lastCommandTime = realtime;
    if (g_nDemo_playing) {
        SizeBufferResetExtended(&g_sClientMsgBuffer);
        SizeBufferResetExtended(&g_pClientConnection->channel.outgoing);
        SizeBufferResetExtended(&g_pClientConnection->channel.queuedReliable);
        SizeBufferResetExtended(INCOMING);
        return;
    }
    NET_STATE.NetworkSocketAppendBuffer4114(g_pClientConnection, &msg);
    if (g_sClientMsgBuffer.used &&
        NET_STATE.NetworkSocketAppendBuffer6134(g_pClientConnection, &g_sClientMsgBuffer) == -1)
        g_pEngineHost->PrintFormatted(13, "lost server connection\n");
    SizeBufferResetExtended(&g_sClientMsgBuffer);
    if (NET_STATE.NetworkHasPendingReliableData(g_pClientConnection) || g_pClientConnection->channel.outgoing.used) {
        NET_STATE.NetworkBuildAndSendGameMessage(g_pClientConnection,
            g_pClientConnection->channel.outgoing.used, g_pClientConnection->channel.outgoing.data);
        SizeBufferResetExtended(&g_pClientConnection->channel.outgoing);
        SizeBufferResetExtended(&g_pClientConnection->channel.queuedReliable);
    }
}

static __forceinline float ClientProfileTime() {
    if (g_nEnable_rdtsc_profiling) {
        unsigned lo, hi;
        SHINE_READ_COUNTER(lo, hi)
        return (float)SHINE_COUNTER_SECONDS(lo, hi);
    }
    return 0;
}

void ClientRuntime::ClientRunFrameAndPollServer() {
    float start;
    float delta = (float)g_dEngine_frame_delta_sec;
    g_nClient_predict_active = 1;
    if (g_clientRuntime.enabled == 2 && (!g_nDemo_playing || g_clientSignonStage != 4)) {
        start = ClientProfileTime();
        ClientPollAndParseServerMessages();
        ClientWriteFormattedDebugLog("  Read from server time: %f sec\n", ClientProfileTime() - start);
    }
    frameDelta = delta;
    gameDelta = delta;
    realtime += delta;
    float timeout = g_cvar_cl_TimeOut.numericValue;
    if (g_clientRuntime.enabled == 2 && g_clientSignonStage >= 3 &&
        realtime - lastPacketTime > timeout) {
        ++timeoutCount;
        g_pEngineHost->PrintFormatted(3, "\nServer connection timed out\n");
        if (timeoutCount > 5) {
            g_pEngineHost->PrintFormatted(5, "\nDisconnecting from Server (Timed out)\n");
            g_pEngineHost->PrintFormatted(13, "Server connection timed out");
            return;
        }
    } else {
        timeoutCount = 0;
    }
    effects.ClientInputGenerateAndSendCommands();
    ClientFrameHook();
    ClientUpdateServerTimeFromSnapshots();
    if (playing) {
        if (timedemo && g_clientSignonStage == 4) {
            if (g_clientRuntime.timedemoStartTime == 0)
                timedemoStartTime = g_uiSeconds;
            ++demoFrame;
            clientTime = firstServerTime + demoFrame * 0.05f;
        }
        while (clientTime >= CLIENT_PARSER.lastPacket.serverTime)
            if (!ClientPollAndParseServerMessages())
                break;
    }
    start = ClientProfileTime();
    g_clientGame.ClientGameUpdateFrame(clientTime);
    ClientWriteFormattedDebugLog("  Client game time: %f sec\n", ClientProfileTime() - start);
    ++frameCount;
    g_nClient_predict_active = 0;
}

void ClientRuntime::ClientDisconnectAndReset(const char* reason, int notify) {
    if (!notify)
        g_sound.SoundDispatchControlEvent(-1, -2, 0, -1);
    g_flClient_game_time = 0;
    g_viewActive = 0;
    if (g_connectAttemptActive)
        g_connectAttemptActive = 0;
    if (playing) {
        ClientStopDemoPlayback();
    } else if (enabled == 2) {
        if (recording)
            ClientStopDemoRecording();
        SizeBufferResetExtended(&reliable);
        g_networkMessages.NetworkMessageWriteByte(&reliable, 2);
        g_networkMessages.NetworkMessageWriteByte(&reliable, notify);
        g_networkMessages.NetworkMessageWriteString(&reliable, (char*)reason);
        NET_STATE.NetworkSocketAppendBuffer4114(connection, &reliable);
        NET_STATE.NetworkBuildAndSendGameMessage(g_pClientConnection,
            g_pClientConnection->channel.outgoing.used, g_pClientConnection->channel.outgoing.data);
        SizeBufferResetExtended(&reliable);
        NET_STATE.NetworkCloseSocketRecord(connection);
        enabled = 1;
    }
    timedemo = 0;
    recording = 0;
    playing = 0;
    signonStage = 0;
}

void ClientRuntime::ClientDisconnectAndScheduleNetworkRequest(char* address) {
    if (!enabled || playing)
        return;
    g_clientRuntime.ClientDisconnectAndReset("Remove", 0);
    if (!g_lanSocketActive) {
        SizeBufferResetExtended(&NET_STATE.connectRequest);
        SizeBufferResetExtended(&NET_STATE.connectReply);
        SizeBufferResetExtended(&NET_STATE.clientMessage);
        SizeBufferResetExtended(&NET_STATE.serverMessage);
    }
    NET_STATE.NetworkScheduleConnectionAttempt(address);
    demoPlaybackIndex = -1;
}

void ClientRuntime::ClientQueueNextDemoPlayback() {
    char command[1024];
    if (g_demoPlaybackIndex == -1)
        return;
    if (!g_demoNames[g_demoPlaybackIndex][0] || g_demoPlaybackIndex == 8) {
        g_demoPlaybackIndex = 0;
        if (!g_demoNames[0][0]) {
            g_pEngineHost->PrintFormatted(5, "No demos listed with startdemos\n");
            g_demoPlaybackIndex = -1;
            return;
        }
    }
    sprintf(command, "play %s\n", g_demoNames[g_demoPlaybackIndex]);
    g_commandBuffer.CommandBufferPrependText(command);
    ++g_demoPlaybackIndex;
}

int ClientRuntime::ClientPollAndParseServerMessages() {
    int result;
    do {
        result = ClientReceiveNetworkOrDemoMessage();
        if (result == -1)
            g_pEngineHost->PrintFormatted(13, "lost server connection\n");
        else if (!result)
            break;
        ((ClientParser*)parser)->CClientParse_mfParseServerMessage();
    } while (result && enabled == 2);
    return g_clientRuntime.enabled != 1;
}

static inline char* ClientVariableString(NetworkCvar& variable) {
    return variable.stringValue;
}

void ClientRuntime::ClientSendSignonStageCommands() {
    char command[8192];
    switch (signonStage) {
    case 1:
        g_networkMessages.NetworkMessageWriteByte(&reliable, 5);
        g_networkMessages.NetworkMessageWriteString(&reliable, "prespawn");
        break;
    case 2:
        g_networkMessages.NetworkMessageWriteByte(&reliable, 5);
        g_networkMessages.NetworkMessageWriteString(&reliable,
            FormatSharedBuffer("name %s\n", ClientVariableString(g_cvar_cl_Name)));
        g_networkMessages.NetworkMessageWriteByte(&reliable, 5);
        g_networkMessages.NetworkMessageWriteString(&reliable, FormatSharedBuffer("color %i\n", g_cvar_cl_Color.GetInteger()));
        g_networkMessages.NetworkMessageWriteByte(&reliable, 5);
        sprintf(command, "spawn %s", spawnParameters);
        g_networkMessages.NetworkMessageWriteString(&reliable, command);
        break;
    case 3:
        g_networkMessages.NetworkMessageWriteByte(&reliable, 5);
        g_networkMessages.NetworkMessageWriteString(&reliable, "begin");
        break;
    case 4:
        CResourceFile::ClearAll();
        break;
    }
}

void ClientRuntime::ClientStopDemoPlayback() {
    if (!playing)
        return;
    fclose(demoFile);
    demoFile = 0;
    playing = 0;
    enabled = 1;
    if (g_nDemo_fps_override)
        g_nDemo_fps_override = 0;
    if (timedemo)
        ClientFinishTimedemoAndPrintFps();
    if (g_demoPlaybackIndex != -1)
        g_clientRuntime.ClientQueueNextDemoPlayback();
    else
        g_pEngineHost->PrintFormatted(13, "Stop demo");
}

void ClientEffectGroup::ClientInputGetUserCommand(int number, CUserCmd* cmd) {
    if (number > (int)commandNumber) {
        g_pEngineHost->PrintFormatted(3, "CClientInput::mfGetUCmd: numCmd (%i) > mNumUCmd (%i)\n",
                                      number, commandNumber);
        memset(cmd, 0, sizeof(*cmd));
        return;
    }
    if (number <= (int)commandNumber - 64) {
        memset(cmd, 0, sizeof(*cmd));
        return;
    }
    *cmd = ((CUserCmd*)commandHistory)[number & 63];
}

void ClientParser::ClientParseObjectBaseline() {
    SHINE_GUARD("CClientParse::mfParseBaseState") {
        ShineSizeBuffer* msg = INCOMING;
        int number = g_networkMessages.NetworkMessageReadBits(msg, 10);
        if (number < 0)
            g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
                "numObj >= 0", "F:\\prejects\\shine2\\ShineDll\\Engine\\Client\\ClParse.cpp", 370);
        if (number >= 1024)
            g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
                "numObj < MAX_COBJECTS", "F:\\prejects\\shine2\\ShineDll\\Engine\\Client\\ClParse.cpp", 371);
        SnapshotEntity blank;
        memset(&blank, 0, sizeof(blank));
        blank.number = number;
        baselines[number].number = number;
        DELTA.NetworkMessageParseDeltaObject(msg, (EntityDeltaState*)&blank,
            (EntityDeltaState*)&baselines[number], number);
    } SHINE_UNGUARD
}

void ClientParser::ClientParsePositionalSoundMessage() {
    ShineSizeBuffer* msg = INCOMING;
    float origin[3], velocity[3], angles[3];
    origin[0] = origin[1] = origin[2] = 0;
    velocity[0] = velocity[1] = velocity[2] = 0;
    angles[0] = angles[1] = angles[2] = 0;
    int flags = g_networkMessages.NetworkMessageReadUnsignedByte(msg);
    int sound = g_clientSounds[g_networkMessages.NetworkMessageReadSigned16(msg)];
    int entity = (flags & 128) ? g_networkMessages.NetworkMessageReadSigned16(msg) : -1;
    int i;
    if (flags & 1)
        for (i = 0; i < 3; ++i) origin[i] = g_networkMessages.NetworkMessageReadFixed24(msg);
    if (flags & 2)
        for (i = 0; i < 3; ++i) velocity[i] = g_networkMessages.NetworkMessageReadFixed24(msg);
    if (flags & 4)
        for (i = 0; i < 3; ++i) angles[i] = g_networkMessages.NetworkMessageReadScaledSigned16(msg);
    int channel = -1, volume = -1, mask = -1;
    if (flags & 8) channel = g_networkMessages.NetworkMessageReadUnsignedByte(msg);
    if (flags & 32) volume = g_networkMessages.NetworkMessageReadUnsignedByte(msg);
    if (flags & 64) mask = g_networkMessages.NetworkMessageReadUnsignedByte(msg);
    if (sound) {
        if (entity > 0 && entity < 1024)
            SNAPSHOT_GAME.ClientGetOrCreateObjectByNumber(entity);
        SNAPSHOT_AUDIO.SoundDispatchLoadedEntryToBackend(sound, channel, entity, flags,
            origin, velocity, angles, mask, volume);
    }
}

void ClientParser::ClientParseSnapshotAreas(SnapshotPacket* old, SnapshotPacket* packet) {
    int count = g_networkMessages.NetworkMessageReadUnsignedByte(INCOMING);
    if (count >= 64)
        g_pEngineHost->ErrorFormatted("CClientParse::mfParseAreas: bad area numbers");
    if (old)
        packet->flags &= ~8;
    else
        packet->flags |= 8;
    for (int i = 0; i < count; ++i) {
        packet->areas[i] = g_networkMessages.NetworkMessageReadUnsignedByte(INCOMING);
        if (old && packet->areas[i] != old->areas[i])
            packet->flags |= 8;
    }
}

int ClientParser::ClientGetSnapshotBySequence(int number, ClientSnapshot* out) {
    if (number > lastPacket.messageNum)
        g_pEngineHost->PrintFormatted(3, "CClientParse::mfGetSnapshot: snapshotNumber > mLastPacket.messageNum\n");
    if (lastPacket.messageNum - number >= 32)
        return 0;
    SnapshotPacket* packet = &packets[number & 31];
    if (!packet->valid)
        return 0;
    if (objectIndex - packet->firstObject > 2048)
        return 0;
    out->serverTime = packet->serverTime;
    out->ping = packet->ping;
    memcpy(out->areas, packet->areas, sizeof(out->areas));
    out->flags = packet->flags;
    out->player = packet->player;
    out->objectCount = packet->objectCount;
    if (out->objectCount > 256) {
        g_pEngineHost->PrintFormatted(3, "CClientParse::mfGetSnapshot: truncated %i objects to %i\n",
                                      out->objectCount, 256);
        out->objectCount = 256;
    }
    for (int i = 0; i < out->objectCount; ++i)
        out->objects[i] = objects[(packet->firstObject + i) & 2047];
    return 1;
}

void ClientParser::ClientParseSnapshotObjects(SnapshotPacket* old, SnapshotPacket* packet) {
    ShineSizeBuffer* msg = INCOMING;
    SnapshotEntity* from = 0;
    packet->firstObject = objectIndex;
    packet->objectCount = 0;
    int oldIndex = 0, oldNumber;
    if (!old) {
        oldNumber = 99999;
    } else if (oldIndex >= old->objectCount) {
        oldNumber = 99999;
    } else {
        from = &objects[(old->firstObject + oldIndex) & 2047];
        oldNumber = from->number;
    }
    for (;;) {
        int number = g_networkMessages.NetworkMessageReadBits(msg, 10);
        if (number && msg->read_byte_position > msg->used)
            g_pEngineHost->ErrorFormatted("CClientParse::mfParseObjects: End of message\n");
        if (!number)
            break;
        while (oldNumber < number) {
            if (g_cvar_cl_ShowNet.integerValue == 1)
                g_pEngineHost->PrintFormatted(5, "%3i: unchanged : %i\n", msg->read_byte_position - 1, oldNumber);
            SnapshotEntity* dest = &objects[objectIndex & 2047];
            *dest = *from;
            if (dest->number) {
                ++objectIndex;
                ++packet->objectCount;
            }
            if (++oldIndex >= old->objectCount) {
                oldNumber = 99999;
            } else {
                from = &objects[(old->firstObject + oldIndex) & 2047];
                oldNumber = from->number;
            }
        }
        if (oldNumber == number) {
            if (g_cvar_cl_ShowNet.integerValue == 1)
                g_pEngineHost->PrintFormatted(5, "%3i: delta : %i\n", msg->read_byte_position - 1, number);
            SnapshotEntity* dest = &objects[objectIndex & 2047];
            DELTA.NetworkMessageParseDeltaObject(msg, (EntityDeltaState*)from, (EntityDeltaState*)dest, number);
            if (dest->number) {
                ++objectIndex;
                ++packet->objectCount;
            }
            if (++oldIndex >= old->objectCount) {
                oldNumber = 99999;
            } else {
                from = &objects[(old->firstObject + oldIndex) & 2047];
                oldNumber = from->number;
            }
            continue;
        }
        if (oldNumber > number) {
            if (g_cvar_cl_ShowNet.integerValue == 1)
                g_pEngineHost->PrintFormatted(5, "%3i: basestate : %i\n", msg->read_byte_position - 1, number);
            SnapshotEntity* dest = &objects[objectIndex & 2047];
            DELTA.NetworkMessageParseDeltaObject(msg, (EntityDeltaState*)&baselines[number],
                                                (EntityDeltaState*)dest, number);
            if (dest->number) {
                ++objectIndex;
                ++packet->objectCount;
            }
        }
    }
    while (oldNumber != 99999) {
        if (g_cvar_cl_ShowNet.integerValue == 1)
            g_pEngineHost->PrintFormatted(5, "%3i: unchanged : %i\n", msg->read_byte_position - 1, oldNumber);
        SnapshotEntity* dest = &objects[objectIndex & 2047];
        *dest = *from;
        if (dest->number) {
            ++objectIndex;
            ++packet->objectCount;
        }
        if (++oldIndex >= old->objectCount) {
            oldNumber = 99999;
        } else {
            from = &objects[(old->firstObject + oldIndex) & 2047];
            oldNumber = from->number;
        }
    }
}

void ClientParser::ClientParseSnapshotMessage() {
    SHINE_GUARD("CClientParse::mfParseSnapshot") {
        ShineSizeBuffer* msg = INCOMING;
        SnapshotPacket packet, *old;
        memset(&packet, 0, sizeof(packet));
        packet.field6e0 = g_clientRuntime.serverCommand;
        packet.serverTime = g_networkMessages.NetworkMessageReadFloat32(msg);
        packet.messageNum = messageSequence;
        int delta = g_networkMessages.NetworkMessageReadUnsignedByte(msg);
        if (!delta)
            packet.deltaNum = -1;
        else
            packet.deltaNum = packet.messageNum - delta;
        packet.flags = g_networkMessages.NetworkMessageReadUnsignedByte(msg);
        if (packet.deltaNum <= 0) {
            packet.valid = 1;
            old = 0;
        } else {
            old = &packets[packet.deltaNum & 31];
            if (!old->valid)
                g_pEngineHost->PrintFormatted(3, "Delta from invalid frame (not supposed to happen)\n");
            if (old->messageNum != packet.deltaNum)
                g_pEngineHost->PrintFormatted(3, "Delta frame too old\n");
            if (objectIndex - old->firstObject > 2048 - 32)
                g_pEngineHost->PrintFormatted(3, "Delta parseObjectsNum too old\n");
            packet.valid = 1;
        }
        if (g_cvar_cl_ShowNet.integerValue == 1)
            g_pEngineHost->PrintFormatted(5, " %3i: *** Parse PlayerState ***\n", msg->read_byte_position);
        if (old)
            DELTA.NetworkReadPlayerStateDelta(msg, (PlayerDeltaState*)&old->player, (PlayerDeltaState*)&packet.player);
        else
            DELTA.NetworkReadPlayerStateDelta(msg, 0, (PlayerDeltaState*)&packet.player);
        if (g_cvar_cl_ShowNet.integerValue == 1)
            g_pEngineHost->PrintFormatted(5, " %3i: *** Parse Objects Pack ***\n", msg->read_byte_position);
        ClientParseSnapshotObjects(old, &packet);
        if (g_cvar_cl_ShowNet.integerValue == 1)
            g_pEngineHost->PrintFormatted(5, " %3i: *** Parse Areas ***\n", msg->read_byte_position);
        ClientParseSnapshotAreas(old, &packet);
        if (packet.valid) {
            int seq = lastPacket.messageNum + 1;
            if (packet.messageNum - seq >= 32)
                seq = packet.messageNum - 31;
            for (; seq < packet.messageNum; ++seq)
                packets[seq & 31].valid = 0;
            memcpy(&lastPacket, &packet, sizeof(packet));
            memcpy(&packets[lastPacket.messageNum & 31], &lastPacket, sizeof(packet));
            g_clientRuntime.newSnapshot = 1;
        }
        if (msg->bit_offset) {
            msg->bit_offset = 0;
            ++msg->read_byte_position;
        }
    } SHINE_UNGUARD
}

void ClientParser::ClientParseSoundControlMessage() {
    ShineSizeBuffer* msg = INCOMING;
    int flags = g_networkMessages.NetworkMessageReadUnsignedByte(msg);
    int entity = (flags & 128) ? g_networkMessages.NetworkMessageReadSigned16(msg) : -1;
    int mask = -1;
    if (flags & 64)
        mask = g_networkMessages.NetworkMessageReadUnsignedByte(msg);
    g_sound.SoundDispatchControlEvent(0, entity, flags, mask);
}

void ClientParser::ClientParseNamedSoundMessage() {
    ShineSizeBuffer* msg = INCOMING;
    int flags = g_networkMessages.NetworkMessageReadUnsignedByte(msg);
    int sound = SoundRegisterAndLoadByName(g_networkMessages.NetworkMessageReadString(msg), 1);
    int volume = (flags & 32) ? g_networkMessages.NetworkMessageReadUnsignedByte(msg) : 255;
    if (sound)
        SNAPSHOT_AUDIO.SoundDispatchLoadedEntryToBackend(sound, g_nSound_last_channel_index, 0,
            flags | 0x2008, g_vectorOrigin, g_vectorOrigin, g_vectorOrigin, -1, volume);
}

void ClientParser::ClientParseServerVariablePairs() {
    char name[128];
    char* text = g_networkMessages.NetworkMessageReadString(INCOMING);
    float saved = g_cvar_net_crypt.numericValue;
    g_cvar_net_crypt.ConsoleVariableSetFloatValue(99999);
    g_cvar_net_crypt.flags &= ~2;
    int flags = g_cvar_net_crypt.flags;
    for (char* key = strtok(text, "\\"); key; key = strtok(0, "\\")) {
        strcpy(name, key);
        char* value = strtok(0, "\\");
        if (!value) {
            g_pEngineHost->PrintFormatted(3, "Can't parse vars (Missing value for variable '%s')\n", name);
            return;
        }
        ConsoleVariableSetStringByName(name, value);
    }
    if (g_cvar_net_crypt.flags != flags)
        g_pClientConnection->channel.obfuscationConfigured = 1;
    g_cvar_net_crypt.ConsoleVariableSetFloatValue(saved);
    g_cvar_net_crypt.flags &= ~2;
}

ClientScoreEntry* ClientFindOrAllocateScoreboardEntry(int number) {
    if (g_nScoreboard_max_clients && g_pScoreboard_entries) {
        if (number >= g_nScoreboard_max_clients + g_nScoreboard_max_bots)
            g_pEngineHost->ErrorFormatted("CClientParse::mfParseServerMessage: MAX_SCOREBOARD");
        return g_pScoreboard_entries + number;
    }
    for (int i = 0; i < g_nDeferred_scoreboard_queue_count; ++i)
        if (g_abScoreboard_received_flags[i] == number)
            return &g_deferredScores[i];
    if (i == 128)
        g_pEngineHost->ErrorFormatted("Overflow Clients ScoreBoard Que");
    g_abScoreboard_received_flags[i] = number;
    ++g_nDeferred_scoreboard_queue_count;
    return &g_deferredScores[i];
}

void AppHud::ClientInitializeHudResources() {
    HudState* hud = (HudState*)this;
    hud->interfaceTexture = g_pIRender3D->LoadTexture("Interface/iface", 101);
    g_ringImage = g_pIRender3D->LoadTexture("crosshairs/outer_ring32_1.tga", 0);
    g_crosshairImage = g_pIRender3D->LoadTexture("crosshairs/cross.tga", 0);
    ClientLoadWeaponHudIcons();
    InitializeHudCommandMenu(this);
    hud->scores = 0;
    hud->lastKey = 0;
    hud->field10 = 0;
    hud->field20 = 0;
    hud->field634 = 0;
    hud->field28 = 0;
    hud->selection = -1;
    hud->scale = 1;
}

void AppHud::ClientInitializeHud() {
    ((HudState*)this)->initialized = 0;
    ClientInitializeHudResources();
    ((HudState*)this)->initialized = 1;
}

void ClientDrawCenterStatusString() {
    if ((g_predictedMoveType == 2 || g_predictedMoveType == 5) &&
        g_szClient_center_status_text && (g_hudMatchFlags & 2)) {
        g_nScreen_cursor_y = 0;
        g_nScreen_cursor_x = 0;
        g_pIRender3D->SetFont(1);
        g_pIRender3D->DrawText(g_szClient_center_status_text, 13, -1, 1);
    }
}

void InputHudView::ClientHudSetField08(int pressed) {
    fields00[2] = pressed;
}

void ClientDrawScoreboardColumnBars(int x1, int x2, int x3, int x4, int x5, int y, int width, ScoreColumnColor color) {
    int texture = g_pIRender3D->LoadTexture("T00/white", 101);
    ScoreColumnRect dest, src;
    src.x = src.y = 0;
    src.width = src.height = 64;
    dest.y = y;
    dest.width = x2 - x1 - 8;
    dest.height = 22;
    dest.x = x1;
    g_pIRender3D->DrawRect(texture, &dest, &src, &color, 3);
    dest.x = x2;
    dest.width = x3 - x2 - 8;
    g_pIRender3D->DrawRect(texture, &dest, &src, &color, 3);
    dest.x = x3;
    dest.width = x4 - x3 - 8;
    g_pIRender3D->DrawRect(texture, &dest, &src, &color, 3);
    dest.x = x4;
    dest.width = x5 - x4 - 8;
    g_pIRender3D->DrawRect(texture, &dest, &src, &color, 3);
    dest.x = x5;
    dest.width = 100;
    g_pIRender3D->DrawRect(texture, &dest, &src, &color, 3);
}

extern "C" {
extern int g_nClient_player_entity_num, g_nGame_paused, g_clientPredictedGrounded;
extern int g_pendingModelCount, g_pendingSoundCount;
extern char *g_pendingModelNames[], *g_pendingSoundNames[];
extern int (__cdecl* g_pfnModel_load_callback)(char*);
extern short g_hudFrags;
__declspec(dllimport) char* __cdecl strstr(const char*, const char*);
__declspec(dllimport) char* __cdecl strncpy(char*, const char*, unsigned);
unsigned __cdecl strlen(const char*);
char* __cdecl strcat(char*, const char*);
void* __cdecl AllocateAviObject(unsigned);
void __cdecl EngineFreeIfNonNull(void*);
void __cdecl SizeBufferWrite(ShineSizeBuffer*, const void*, int);
}
extern UiComposite g_uiComposite;
struct ClientPrecache {
    int count, handles[256];
};
extern ClientPrecache g_modelCache, g_soundCache;

// Keep the fragment writes separate from the final copy back to the incoming buffer.
typedef void (__cdecl* WriteBytes)(ShineSizeBuffer*, const void*, int);
static inline void WriteFragment(ShineSizeBuffer* dst, const void* src, int size) {
    WriteBytes write = SizeBufferWrite;
    write(dst, src, size);
}

struct LogScreen {
    void RenderGameFrame(int flags);
    void SetSystemOverlayStatusMessage(char* message);
    void ClientSetTimedOverlayText(const char*, float);
};
extern LogScreen g_logScreen;
struct MissionMenu {
    void UiShowMissionResult(int);
};

void ClientParser::CClientParse_mfParseServerMessage() {
    SHINE_GUARD("CClientParse::mfParseServerMessage") {
        if (g_cvar_cl_ShowNet.numericValue == 1)
            g_pEngineHost->PrintFormatted(5, "---------------------------------\n");
        g_clientPredictedGrounded = 0;
        for (;;) {
            if (INCOMING->read_overflow) {
                g_pEngineHost->PrintFormatted(14, "Bad server message\n");
                g_clientRuntime.ClientDisconnectAndReset("Bad server message", 0);
                return;
            }
            int op = g_networkMessages.NetworkMessageReadUnsignedByte(INCOMING);
            if (op == -1) {
                if (g_cvar_cl_ShowNet.integerValue == 1)
                    g_pEngineHost->PrintFormatted(5, " %3i: END OF MESSAGE\n\n", INCOMING->read_byte_position);
                return;
            }
            char marker[2];
            marker[0] = -2;
            marker[1] = 0;
            switch (op) {
            case 1:
                break;
            case 26:
                if (g_cvar_cl_ShowNet.integerValue == 1)
                    g_pEngineHost->PrintFormatted(5, " %3i: $$$$ eSVcom_snapshot $$$$\n", INCOMING->read_byte_position);
                g_clientRuntime.lastPacketTime = g_clientRuntime.realtime;
                messageSequence = g_networkMessages.NetworkMessageRead32(INCOMING);
                ClientParseSnapshotMessage();
                break;
            case 3: {
                int version = g_networkMessages.NetworkMessageRead32(INCOMING);
                if (version != 7.0)
                    g_pEngineHost->ErrorFormatted("CClientParse::mfParseServerMessage: Server is protocol %i instead of %i\n", version, 7.0);
                break;
            }
            case 2:
                g_pEngineHost->PrintFormatted(5, "Server disconnected\n");
                ((LogAppView*)g_pRealShineApp)->ShutdownServerClients(0);
                g_clientRuntime.ClientDisconnectAndReset("Disconnect", 0);
                ((CRealShineApp*)g_pRealShineApp)->ClearGameMemory(0);
                g_demoPlaybackIndex = -1;
                g_uiComposite.UiSetMenuState(1);
                g_nScoreboard_max_clients = g_nScoreboard_max_bots = 0;
                break;
            case 4: {
                int font = g_networkMessages.NetworkMessageReadUnsignedByte(INCOMING);
                int level = g_networkMessages.NetworkMessageReadUnsignedByte(INCOMING);
                g_pIRender3D->SetFont(font);
                char* text = g_networkMessages.NetworkMessageReadString(INCOMING);
                char* tail = strstr(text, marker);
                if (tail) {
                    *tail = '\n';
                    tail[1] = 0;
                }
                char line[1024];
                char* cursor = text;
                line[0] = 0;
                int length = 0;
                char* token = 0;
                char ch;
                while ((ch = *cursor++) != 0) {
                    if (ch == '$') {
                        if (!token) {
                            token = cursor;
                        } else {
                            cursor[-1] = 0;
                            strcat(line, Localized(NameHandle(token, 0)));
                            length = strlen(line);
                            token = 0;
                        }
                    } else if (!token) {
                        line[length++] = ch;
                        line[length] = 0;
                    }
                }
                if (token)
                    strcat(line, token);
                g_pEngineHost->PrintFormatted(level, line);
                break;
            }
            case 20:
                g_logScreen.SetSystemOverlayStatusMessage(g_networkMessages.NetworkMessageReadString(INCOMING));
                break;
            case 21: {
                float seconds = g_networkMessages.NetworkMessageReadFloat32(INCOMING);
                g_logScreen.ClientSetTimedOverlayText(g_networkMessages.NetworkMessageReadString(INCOMING), seconds);
                break;
            }
            case 5:
                g_commandBuffer.CommandBufferAppendText(g_networkMessages.NetworkMessageReadString(INCOMING));
                break;
            case 6:
                if (!ClientParseGameContextAndPrecache())
                    return;
                break;
            case 7: {
                int index = g_networkMessages.NetworkMessageReadUnsignedByte(INCOMING);
                if (index >= 256)
                    g_pEngineHost->ErrorFormatted("CClientParse::mfParseServerMessage: bad lightstyle number");
                CLightStyle* style = &((CLightStyle*)g_clientGame.lightStyles.data)[index];
                g_clientGame.ParsePipeDelimitedFloatVectors(style, g_networkMessages.NetworkMessageReadString(INCOMING));
                break;
            }
            case 11:
                ClientParsePositionalSoundMessage();
                break;
            case 13:
                ClientParseNamedSoundMessage();
                break;
            case 12:
                ClientParseSoundControlMessage();
                break;
            case 8: {
                ClientScoreEntry* entry = ClientFindOrAllocateScoreboardEntry(g_networkMessages.NetworkMessageReadUnsignedByte(INCOMING));
                strncpy(entry->name, g_networkMessages.NetworkMessageReadString(INCOMING), 255);
                break;
            }
            case 9: {
                ClientScoreEntry* entry = ClientFindOrAllocateScoreboardEntry(g_networkMessages.NetworkMessageReadUnsignedByte(INCOMING));
                const float& joined = g_networkMessages.NetworkMessageReadFloat32(INCOMING);
                entry->joined = joined;
                break;
            }
            case 10: {
                int entity = g_networkMessages.NetworkMessageReadSigned16(INCOMING);
                int index = g_networkMessages.NetworkMessageReadUnsignedByte(INCOMING);
                int score = g_networkMessages.NetworkMessageReadSigned16(INCOMING);
                ClientScoreEntry* entry = ClientFindOrAllocateScoreboardEntry(index);
                if (entity == g_nClient_player_entity_num)
                    g_hudFrags = (short)score;
                entry->entity = entity;
                entry->score = score;
                float ping = g_networkMessages.NetworkMessageReadFloat32(INCOMING);
                entry->ping = (int)(ping * 1000.0);
                g_abScoreboard_received_flags[index] = 1;
                break;
            }
            case 15: {
                ClientScoreEntry* entry = ClientFindOrAllocateScoreboardEntry(g_networkMessages.NetworkMessageReadUnsignedByte(INCOMING));
                entry->team = g_networkMessages.NetworkMessageReadUnsignedByte(INCOMING);
                entry->entity = g_networkMessages.NetworkMessageReadSigned16(INCOMING);
                break;
            }
            case 17:
                ClientParseObjectBaseline();
                break;
            case 16:
                ClientParseServerVariablePairs();
                break;
            case 18:
                g_nGame_paused = g_networkMessages.NetworkMessageReadUnsignedByte(INCOMING);
                if (g_nGame_paused)
                    g_cdAudio.MciPausePlayback();
                else
                    g_cdAudio.MciResumePlayback();
                break;
            case 19: {
                int stage = g_networkMessages.NetworkMessageReadUnsignedByte(INCOMING);
                if (INCOMING->read_overflow) {
                    g_pEngineHost->PrintFormatted(14, "CClientParse::mfParseServerMessage: bad read\n");
                    return;
                }
                if (stage > g_clientSignonStage) {
                    g_clientSignonStage = stage;
                    g_clientRuntime.ClientSendSignonStageCommands();
                }
                break;
            }
            case 22: {
                char* text = g_networkMessages.NetworkMessageReadString(INCOMING);
                if (g_szClient_center_status_text)
                    EngineFreeIfNonNull(g_szClient_center_status_text);
                g_szClient_center_status_text = (char*)AllocateAviObject(strlen(text) + 1);
                strcpy(g_szClient_center_status_text, text);
                g_hudMatchFlags = g_networkMessages.NetworkMessageReadSigned16(INCOMING);
                if (g_hudMatchFlags == 16)
                    ((MissionMenu*)&g_uiComposite)->UiShowMissionResult(1);
                else if (g_hudMatchFlags == 32)
                    ((MissionMenu*)&g_uiComposite)->UiShowMissionResult(0);
                break;
            }
            case 23:
                g_commandBuffer.CommandExecuteText("help", 1);
                break;
            case 24: {
                int size = g_networkMessages.NetworkMessageReadSigned16(INCOMING);
                WriteFragment(&g_pClientConnection->channel.fragment, INCOMING->data + INCOMING->read_byte_position, size);
                INCOMING->read_byte_position += size;
                break;
            }
            case 25: {
                int size = g_networkMessages.NetworkMessageReadSigned16(INCOMING);
                WriteFragment(&g_pClientConnection->channel.fragment, INCOMING->data + INCOMING->read_byte_position, size);
                INCOMING->read_byte_position += size;
                WriteBytes copy = SizeBufferWrite;
                copy(INCOMING, g_pClientConnection->channel.fragment.data, g_pClientConnection->channel.fragment.used);
                SizeBufferResetExtended(&g_pClientConnection->channel.fragment);
                break;
            }
            case 27: {
                ShineSizeBuffer* msg = INCOMING;
                if (msg->bit_offset) {
                    msg->bit_offset = 0;
                    ++msg->read_byte_position;
                }
                break;
            }
            case 28: {
                char* name = g_networkMessages.NetworkMessageReadString(INCOMING);
                if (*name) {
                    if (!g_modelCache.count) {
                        if (g_pendingModelCount < 128) {
                            int len = strlen(name) + 1;
                            if (g_pendingModelNames[g_pendingModelCount])
                                EngineFreeIfNonNull(g_pendingModelNames[g_pendingModelCount]);
                            g_pendingModelNames[g_pendingModelCount] = (char*)AllocateAviObject(len);
                            strcpy(g_pendingModelNames[g_pendingModelCount], name);
                            ++g_pendingModelCount;
                        }
                    } else {
                        g_modelCache.handles[g_modelCache.count] = g_pfnModel_load_callback(name);
                        ++g_modelCache.count;
                    }
                }
                break;
            }
            case 29: {
                char* name = g_networkMessages.NetworkMessageReadString(INCOMING);
                if (*name) {
                    if (!g_soundCache.count) {
                        if (g_pendingSoundCount < 128) {
                            int len = strlen(name) + 1;
                            if (g_pendingSoundNames[g_pendingSoundCount])
                                EngineFreeIfNonNull(g_pendingSoundNames[g_pendingSoundCount]);
                            g_pendingSoundNames[g_pendingSoundCount] = (char*)AllocateAviObject(len);
                            strcpy(g_pendingSoundNames[g_pendingSoundCount], name);
                            ++g_pendingSoundCount;
                        }
                    } else {
                        g_soundCache.handles[g_soundCache.count] = SoundRegisterAndLoadByName(name, 0);
                        ++g_soundCache.count;
                    }
                }
                break;
            }
            default:
                g_pEngineHost->PrintFormatted(13, "Illegible server message\n");
                return;
            }
        }
    } SHINE_UNGUARD
}

extern "C" {
extern int g_nClient_game_type, g_nClient_game_mode, g_noClip;
extern char g_gameContextName[];
extern EngineInlineModel*** g_modelTable;
extern EngineInlineModel* g_worldBsp;
__declspec(dllimport) int __cdecl rand();
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
}
extern RuleCvarList g_rulePairs1;
extern ClientPrecache g_effectorCache;
struct RuleCvarPair {
    char* name;
    char* value;
};
struct ClientSky {
    char* name;
    float axis[3], speed;
};
void ServerExtractMapNameAndIntermissionSpawn(char*);

static inline const char* LoadingLabel(const NameHandle& name) {
    AppLocalizedText* entry;
    if (name.index < Localization::overrides.count &&
        (entry = ((AppLocalizedText**)Localization::overrides.data)[name.index]) != 0)
        return entry->text;
    return name.Text();
}
#define LABEL(key) LoadingLabel(NameHandle(key, 0))
typedef void* (__cdecl* AllocateBytes)(unsigned);
static inline void* ResizeArray(void* data, int bytes) {
    return g_pMemoryAllocator->Reallocate(data, bytes, (unsigned)"TArray");
}
static inline void Loading(int slot, const char* text) {
    g_appScreen.ClientSetAndDrawLoadingText(text, slot, 1, -1, g_loadingProgress);
}

int ClientParser::ClientParseGameContextAndPrecache() {
    SHINE_GUARD("CClientParse::mfParseGameContext") {
        ShineSizeBuffer* msg = INCOMING;
        g_pEngineHost->PrintFormatted(14, "GameContext packet received.\n");
        float version = g_networkMessages.NetworkMessageReadFloat32(msg);
        if (version != 7.0f) {
            g_pEngineHost->PrintFormatted(13, "Server returned version %f, not %f", version, 7.0);
            return 0;
        }
        if (((SocketAddress*)&g_pClientConnection->peerAddress)->address == 0x0100007f)
            g_pClientConnection->channel.loopback = 1;
        else
            g_pClientConnection->channel.loopback = 2;
        g_pClientConnection->channel.field00 = 1;
        g_clientRuntime.ClientShutdownSoundAndMemory(g_networkMessages.NetworkMessageReadSigned16(msg));
        g_nScoreboard_max_clients = g_networkMessages.NetworkMessageReadUnsignedByte(msg);
        if (!g_nScoreboard_max_clients)
            g_pEngineHost->ErrorFormatted("Bad maxclients from server");
        g_nClient_game_type = g_networkMessages.NetworkMessageReadUnsignedByte(msg);
        g_nClient_game_mode = g_networkMessages.NetworkMessageRead32(msg);
        char* name = g_networkMessages.NetworkMessageReadString(msg);
        strncpy(g_gameContextName, name, 39);
        g_pEngineHost->PrintFormatted(5, "%s\n", name);
        if (!g_nServer_active) {
            g_worldBsp = 0;
            g_loadingProgress = 20;
            g_appScreen.ClientSetAndDrawLoadingText(0, 0, 0, 0, 0);
            Loading(8, LABEL("LoadingClient"));
            g_loadingProgress += 5;
            Loading(9, FormatSharedBuffer("%s '%s'", LABEL("ClientName"), name));
            g_loadingProgress += 5;
            Loading(9, FormatSharedBuffer("%s %d", LABEL("ClientsLimit"), g_nScoreboard_max_clients));
            g_loadingProgress += 5;
            const char* type;
            if (g_nClient_game_type & 128)
                type = Localized(NameHandle("GameType_Single", 0));
            else if (g_nClient_game_type == 2)
                type = Localized(NameHandle("GameType_Deathmatch", 0));
            else if (g_nClient_game_type == 3)
                type = Localized(NameHandle("GameType_CTF", 0));
            else if (g_nClient_game_type == 4)
                type = Localized(NameHandle("GameType_TeamDeathmatch", 0));
            else if (g_nClient_game_type == 5)
                type = Localized(NameHandle("GameType_Domination", 0));
            else if (g_nClient_game_type == 6)
                type = Localized(NameHandle("GameType_Assault", 0));
            else
                type = Localized(NameHandle("GameType_Unknown", 0));
            Loading(11, FormatSharedBuffer("%s '%s'", LABEL("ServerRules"), type));
            g_loadingProgress += 5;
            if (g_nClient_game_mode == 1)
                Loading(12, FormatSharedBuffer("%s '%s'", LABEL("GameMode"), LABEL("GameMode_Arcade")));
            else if (g_nClient_game_mode == 2)
                Loading(12, FormatSharedBuffer("%s '%s'", LABEL("GameMode"), LABEL("GameMode_Tactical")));
            else
                Loading(12, FormatSharedBuffer("%s '%s'", LABEL("GameMode"), LABEL("GameMode_Unknown")));
        } else {
            Loading(6, LABEL("ConnectionAccepted"));
            g_loadingProgress += 10;
            Loading(8, LABEL("LoadingClient"));
            g_loadingProgress += 5;
            Loading(9, FormatSharedBuffer("%s %d", LABEL("ClientsLimit"), g_nScoreboard_max_clients));
        }
        g_loadingProgress += 8;
        if (g_cdAudio.discValid && g_cdAudio.maxTrack > 1)
            g_cdAudio.MciPlayAudioTrack(rand() % (g_cdAudio.maxTrack - 1) + 2, 1);
        SNAPSHOT_GAME.ClientGameResetAndPrecache();
        if (!g_nDemo_playing && (g_nClient_game_type == 3 || g_nClient_game_type == 5 || g_nClient_game_type == 6))
            g_commandBuffer.CommandBufferAppendText("joinmenu\n");
        Loading(13, LABEL("PrecacheModels"));
        while (*(name = g_networkMessages.NetworkMessageReadString(msg))) {
            g_modelCache.handles[g_modelCache.count] = g_pfnModel_load_callback(name);
            ++g_modelCache.count;
            if (g_modelCache.count == 2) {
                g_worldBsp = (*g_modelTable)[g_modelCache.handles[1]];
                if (g_worldBsp->type != 5)
                    g_pEngineHost->ErrorFormatted("Assert: Shine fatal error <%s>. Module: <%s>. Line: %d",
                        "WM->mType == eMOD_bsp", "F:\\prejects\\shine2\\ShineDll\\Engine\\Client\\ClParse.cpp", 239);
                if (!g_worldBsp->loaded) {
                    g_pEngineHost->PrintFormatted(13, "NULL world model", 0);
                    return 0;
                }
                if (!g_nServer_active) {
                    char mapName[128];
                    ServerExtractMapNameAndIntermissionSpawn(mapName);
                }
                Loading(13, LABEL("PrecacheModels"));
            }
        }
        for (int i = 0; i < g_pendingModelCount; ++i) {
            if (g_pendingModelNames[i]) {
                g_modelCache.handles[g_modelCache.count] = g_pfnModel_load_callback(g_pendingModelNames[i]);
                ++g_modelCache.count;
            }
        }
        Loading(13, LABEL("PrecacheSounds"));
        while (*(name = g_networkMessages.NetworkMessageReadString(msg))) {
            g_soundCache.handles[g_soundCache.count] = SoundRegisterAndLoadByName(name, 0);
            ++g_soundCache.count;
        }
        g_soundCache.handles[0] = 0;
        for (i = 0; i < g_pendingSoundCount; ++i) {
            if (g_pendingSoundNames[i]) {
                g_soundCache.handles[g_soundCache.count] = SoundRegisterAndLoadByName(g_pendingSoundNames[i], 0);
                ++g_soundCache.count;
            }
        }
        int count = g_networkMessages.NetworkMessageRead32(msg);
        Loading(13, LABEL("PrecacheEffectors"));
        for (i = 0; i < count; ++i) {
            name = g_networkMessages.NetworkMessageReadString(msg);
            int flags = g_networkMessages.NetworkMessageRead32(msg);
            g_effectorCache.handles[g_effectorCache.count] = g_pIRender3D->LoadEffector(name, -1, flags, 0);
            ++g_effectorCache.count;
        }
        Loading(13, "Awaiting for join to game...");
        g_loadingProgress += 9;
        Loading(14, "Press ESC for interrupting...");
        for (i = 0; i < g_rulePairs1.count; ++i) {
            RuleCvarPair* pair = &((RuleCvarPair*)g_rulePairs1.data)[i];
            if (ConsoleVariableFindByName(pair->name))
                ConsoleVariableSetStringByName(pair->name, pair->value);
        }
        count = g_networkMessages.NetworkMessageReadSigned16(msg);
        for (i = 0; i < count; ++i) {
            NetworkCvar* var = ConsoleVariableFindByName(g_networkMessages.NetworkMessageReadString(msg));
            char* value = g_networkMessages.NetworkMessageReadString(msg);
            if (var) {
                for (int j = 0; j < g_rulePairs1.count; ++j)
                    if (!_stricmp(((RuleCvarPair*)g_rulePairs1.data)[j].name, var->name))
                        break;
                if (j == g_rulePairs1.count) {
                    AllocateBytes allocate = AllocateAviObject;
                    RuleCvarPair old;
                    old.name = (char*)allocate(strlen(var->name) + 1);
                    strcpy(old.name, var->name);
                    old.value = (char*)allocate(strlen(var->stringValue) + 1);
                    strcpy(old.value, var->stringValue);
                    int slot = g_rulePairs1.count++;
                    if (g_rulePairs1.count > g_rulePairs1.capacity) {
                        g_rulePairs1.capacity = g_rulePairs1.count + (g_rulePairs1.count >> 2) + 32;
                        g_rulePairs1.data = ResizeArray(g_rulePairs1.data, g_rulePairs1.capacity * sizeof(RuleCvarPair));
                    }
                    ((RuleCvarPair*)g_rulePairs1.data)[slot].name = old.name;
                    ((RuleCvarPair*)g_rulePairs1.data)[slot].value = old.value;
                }
                var->ConsoleVariableSetStringValue(value);
            }
        }
        g_worldCollision.WorldInitializeInlineModels(1);
        ClientSky sky;
        sky.name = g_networkMessages.NetworkMessageReadString(msg);
        g_networkMessages.NetworkMessageReadVector3Float(msg, sky.axis);
        const float& speed = g_networkMessages.NetworkMessageReadFloat32(msg);
        sky.speed = speed;
        g_pIRender3D->SetSky(&sky);
        g_noClip = 0;
        return 1;
    } SHINE_UNGUARD
}
#undef LABEL
