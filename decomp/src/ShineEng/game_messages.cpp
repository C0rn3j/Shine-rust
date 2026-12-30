#include "network_schedule.h"
#include "console_variables.h"

extern int g_lanSocketActive;
extern "C" {
extern NetworkCvar g_cvar_net_crypt;
extern int (__cdecl* g_pfnLittle_long)(int);
void* __cdecl memset(void*, int, unsigned);
void* __cdecl memcpy(void*, const void*, unsigned);
#pragma intrinsic(memset, memcpy)
void __cdecl SizeBufferResetExtended(ShineSizeBuffer*);
void __cdecl SizeBufferWrite(ShineSizeBuffer*, const void*, int);
void __cdecl NetworkCopyToLoopbackBufferD2A8(ShineSizeBuffer*);
void __cdecl NetworkCopyToLoopbackBufferF2C8(ShineSizeBuffer*);
}

// The channel and the message helpers receive the same ECX.
struct GameMessageCodec : CNet {
    void NetworkObfuscateOutgoingGameMessage(ShineSizeBuffer*);
    void NetworkDecodeGameMessagePayload(ShineSizeBuffer*);
};

int CNetworkSubsystem::NetworkBuildAndSendGameMessage(ShineNetworkSocket* socket, int length, unsigned char* data) {
    GameMessageCodec* codec = reinterpret_cast<GameMessageCodec*>(this);
    int reliable = NetworkHasPendingReliableData(socket);
    if (!socket->channel.unacknowledgedSize && socket->channel.queuedReliable.used) {
        memcpy(socket->channel.unacknowledgedData, socket->channel.queuedStorage, socket->channel.queuedReliable.used);
        socket->channel.unacknowledgedSize = socket->channel.queuedReliable.used;
        SizeBufferResetExtended(&socket->channel.queuedReliable);
        socket->channel.outgoingReliableSequence ^= 1;
    }

    ShineSizeBuffer message;
    unsigned char storage[8192];
    memset(&message, 0, sizeof(message));
    message.data = storage;
    message.capacity = sizeof(storage);
    int sequence = (socket->channel.outgoingSequence & 0x3fffffff) | (reliable << 31);
    int ack = (socket->channel.incomingReliableSequence << 31) | (socket->channel.incomingSequence & 0x3fffffff);
    ++socket->channel.outgoingSequence;
    codec->NetworkMessageWrite32Bits_100011b0(&message, sequence);
    codec->NetworkMessageWrite32Bits_100011b0(&message, ack);
    codec->NetworkMessageWrite16Bits(&message, (short)socket->channel.localPort);
    if (reliable) {
        SizeBufferWrite(&message, socket->channel.unacknowledgedData, socket->channel.unacknowledgedSize);
        socket->channel.lastReliableSendSequence = socket->channel.outgoingSequence;
    }
    SizeBufferWrite(&message, data, length);
    if (socket->channel.obfuscationConfigured && ((!socket->channel.field00 && socket->channel.peerSetting) ||
        (socket->channel.field00 && g_cvar_net_crypt.integerValue)))
        codec->NetworkObfuscateOutgoingGameMessage(&message);
    if (!g_lanSocketActive) {
        if (socket->channel.localPort == 0x302)
            NetworkCopyToLoopbackBufferF2C8(&message);
        else if (socket->channel.localPort == 0x303)
            NetworkCopyToLoopbackBufferD2A8(&message);
        return 1;
    }
    return g_networkDrivers[socket->transportDriver]->Send(socket, &message);
}

int CNetworkSubsystem::NetworkValidateGameMessageHeader(ShineNetworkSocket* socket, ShineSizeBuffer* message) {
    GameMessageCodec* codec = reinterpret_cast<GameMessageCodec*>(this);
    codec->NetworkDecodeGameMessagePayload(message);
    codec->NetworkMessageResetReadCursor(message);
    int sequence = codec->NetworkMessageRead32(message);
    int ack = codec->NetworkMessageRead32(message);
    int reliable = (sequence >> 31) & 1;
    int reliableAck = (ack >> 31) & 1;
    sequence &= 0x3fffffff;
    ack &= 0x3fffffff;
    if (sequence <= socket->channel.incomingSequence) return 0;
    if ((unsigned short)codec->NetworkMessageReadSigned16(message) != socket->channel.peerPort) return 0;
    socket->channel.droppedPackets = sequence - socket->channel.incomingSequence - 1;
    if (reliableAck == socket->channel.outgoingReliableSequence)
        socket->channel.unacknowledgedSize = 0;
    socket->channel.incomingSequence = sequence;
    socket->channel.incomingAcknowledged = ack;
    socket->channel.incomingReliableAck = reliableAck;
    if (reliable) socket->channel.incomingReliableSequence ^= 1;
    return 1;
}

void GameMessageCodec::NetworkObfuscateOutgoingGameMessage(ShineSizeBuffer* message) {
    // The local declaration order determines the VC6 addressing modes.
    int* header = (int*)message->data;
    int length = message->used;
    if (length <= 6 || length > 1400) return;
    int word = *header | 0x40000000;
    *header = word;
    unsigned sequence = g_pfnLittle_long(word);
    unsigned stream[1400];
    unsigned state = sequence * 3 ^ length * 123 ^ 0x8a253987;
    for (int i = 0; i < length; ++i)
        stream[i] = state = state * 69069 + 1;
    for (i = 6; i < length; ++i)
        message->data[i] ^= (unsigned char)stream[i];
    int mask = 1, remaining = length - 6;
    while (mask < remaining) mask = mask * 2 + 1;
    mask >>= 1;
    for (i = 6; i < length; ++i) {
        int j = (mask & stream[i]) + 6;
        unsigned char temp = message->data[i];
        message->data[i] = message->data[j];
        message->data[j] = temp;
    }
}

void GameMessageCodec::NetworkDecodeGameMessagePayload(ShineSizeBuffer* message) {
    int* header = (int*)message->data;
    if (!(*header & 0x40000000)) return;
    unsigned sequence = g_pfnLittle_long(*header);
    int length = message->used;
    if (length <= 6 || length > 1400) return;
    unsigned stream[1400];
    unsigned state = sequence * 3 ^ length * 123 ^ 0x8a253987;
    for (int i = 0; i < length; ++i)
        stream[i] = state = state * 69069 + 1;
    int mask = 1;
    while (mask < length - 6) mask = mask * 2 + 1;
    mask >>= 1;
    for (i = length - 1; i >= 6; --i) {
        int j = (stream[i] & mask) + 6;
        unsigned char temp = message->data[j];
        message->data[j] = message->data[i];
        message->data[i] = temp;
    }
    for (i = 6; i < length; ++i)
        message->data[i] ^= (unsigned char)stream[i];
}
