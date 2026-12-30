#ifndef SHINE_CLIENT_SNAPSHOT_H
#define SHINE_CLIENT_SNAPSHOT_H

#include "startup.h"
#include "network_schedule.h"

struct EntityDeltaState;
struct PlayerDeltaState;
struct NetworkDelta : CNet {
    void NetworkMessageParseDeltaObject(ShineSizeBuffer*, EntityDeltaState*, EntityDeltaState*, int);
    void NetworkMessageWriteDeltaObject(ShineSizeBuffer*, EntityDeltaState*, EntityDeltaState*, int);
    void NetworkWritePlayerStateDelta(ShineSizeBuffer*, PlayerDeltaState*, PlayerDeltaState*);
    void NetworkReadPlayerStateDelta(ShineSizeBuffer*, PlayerDeltaState*, PlayerDeltaState*);
    void NetworkWriteCompactRecordDelta(ShineSizeBuffer*, CUserCmd*, CUserCmd*);
    void NetworkReadCompactRecordDelta(ShineSizeBuffer*, CUserCmd*, CUserCmd*);
};

struct SnapshotEntity {
    int number;
    unsigned char state[0xac];
};
struct SnapshotPlayer {
    unsigned char state[0x67c];
};
struct SnapshotPacket {
    int valid, flags;
    float serverTime;
    int messageNum, deltaNum, ping, field18;
    unsigned char areas[64];
    SnapshotPlayer player;
    int objectCount, firstObject, field6e0;
};
struct ClientSnapshot {
    int flags;
    float serverTime;
    int ping;
    unsigned char areas[64];
    SnapshotPlayer player;
    int objectCount;
    SnapshotEntity objects[256];
};
struct ClientParser {
    int messageSequence, objectIndex;
    SnapshotPacket lastPacket, packets[32];
    SnapshotEntity objects[2048], baselines[1024];

    void ClientParseObjectBaseline();
    void ClientParseSnapshotAreas(SnapshotPacket*, SnapshotPacket*);
    void ClientParseSnapshotObjects(SnapshotPacket*, SnapshotPacket*);
    void ClientParseSnapshotMessage();
    int ClientParseGameContextAndPrecache();
    void ClientParsePositionalSoundMessage();
    void ClientParseNamedSoundMessage();
    void ClientParseSoundControlMessage();
    void ClientParseServerVariablePairs();
    int ClientGetSnapshotBySequence(int, ClientSnapshot*);
    void CClientParse_mfParseServerMessage();
};

struct SnapshotAudio {
    int SoundDispatchLoadedEntryToBackend(int, int, int, int, float*, float*, float*, int, int);
};
struct SnapshotGame {
    void* ClientGetOrCreateObjectByNumber(int);
    void ClientGameResetAndPrecache();
};
struct ClientScoreEntry {
    char name[256];
    float joined, field104, lastRequest;
    int score, team, ping, entity;
};
struct ScoreColumnRect {
    int x, y, width, height, field10;
};
struct ScoreColumnColor {
    float r, g, b, a;
};
struct ClientSky;
struct SnapshotHudDisplay {
    virtual void Slot00();
    virtual void DrawText(char*, int, int, int);
    virtual void Slot08(); virtual void Slot0c();
    virtual void SetFont(int);
    virtual void Slot14(); virtual void Slot18(); virtual void Slot1c();
    virtual void Slot20(); virtual void Slot24(); virtual void Slot28(); virtual void Slot2c();
    virtual void Slot30(); virtual void Slot34(); virtual void Slot38(); virtual void Slot3c();
    virtual void Slot40(); virtual void SetSky(ClientSky*); virtual void Slot48(); virtual void Slot4c();
    virtual void Slot50(); virtual void Slot54(); virtual void Slot58(); virtual void Slot5c();
    virtual void Slot60(); virtual void Slot64(); virtual void Slot68(); virtual void Slot6c();
    virtual void Slot70(); virtual void Slot74(); virtual void Slot78(); virtual void Slot7c();
    virtual void DrawRect(int, ScoreColumnRect*, ScoreColumnRect*, ScoreColumnColor*, int);
    virtual void Slot84(); virtual void Slot88(); virtual void Slot8c();
    virtual void Slot90(); virtual void Slot94(); virtual void Slot98(); virtual void Slot9c();
    virtual void SlotA0(); virtual void SlotA4(); virtual void SlotA8();
    virtual int LoadTexture(char*, int);
    virtual void SlotB0(); virtual void SlotB4(); virtual void SlotB8(); virtual void SlotBC();
    virtual void SlotC0(); virtual void SlotC4(); virtual void SlotC8(); virtual void SlotCC();
    virtual void SlotD0(); virtual void SlotD4(); virtual void SlotD8(); virtual void SlotDC();
    virtual void SlotE0(); virtual void SlotE4(); virtual void SlotE8(); virtual void SlotEC();
    virtual void SlotF0(); virtual int LoadEffector(char*, int, int, int);
};
struct HudState {
    int initialized, interfaceTexture, scores, lastKey, field10, field14[3];
    int field20, selection;
    float field28;
    float scale;
    unsigned char field30[0x634 - 0x30];
    int field634;
};
// Same HUD receiver as input_events.cpp.
struct InputHudView {
    int fields00[3], lastKey;
    unsigned char fields10[0x638 - 0x10];
    int tauntMenuActive;
    void CommandMenuHandleKeyDown(int key, int flags);
    void CommandMenuHandleKeyUp(int key, int flags);
    void ClientHudSetField08(int pressed);
};

typedef char CheckPacketSize[sizeof(SnapshotPacket) == 0x6e4 ? 1 : -1];
typedef char CheckParserSize[sizeof(ClientParser) == sizeof(((ClientRuntime*)0)->parser) ? 1 : -1];
typedef char CheckRuntimeSize[sizeof(ClientRuntime) == 0xa42c8 ? 1 : -1];
typedef char CheckScoreSize[sizeof(ClientScoreEntry) == 0x11c ? 1 : -1];

#endif
