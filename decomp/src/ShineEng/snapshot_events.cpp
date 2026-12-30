#include "startup.h"
#include "player_move.h"
#include "server_services.h"

extern CServer g_server;
extern float g_vectorOrigin[3];
extern "C" {
extern ShineEngineHost* g_pEngineHost;
extern float g_flServer_game_time, g_flServer_sim_time;
extern int g_nClient_predict_active;
CEntity* __cdecl ServerSpawnTemporaryEvent(int, float*);
CEntity* __cdecl ServerAllocateGenericIndexedObject();
}

void CEntity::RecordPlayerItemPickupEvent(int event, int item) {
    if (client) {
        g_playerMoveLocals.PushPlayerStateEvent(event, item, playerState);
        eventTime = g_flServer_sim_time;
    }
}

void CEntity::ServerObjectAddNetworkEvent(int event, int param) {
    if (g_nClient_predict_active) return;
    if (event <= 32) {
        g_pEngineHost->PrintFormatted(3, "CSObject::mfAddEvent: invalid event %i added for object %i\n",
                                      event, number);
        return;
    }
    // Bits 8 and 9 distinguish consecutive instances of the same event.
    if (playerState) {
        playerState->externalEvent = (((playerState->externalEvent & ~255) + 256) & 0x300) | event;
        playerState->externalEventParam = param;
        playerState->externalEventTime = (int)g_flServer_game_time;
    } else {
        eventId = (((eventId & ~255) + 256) & 0x300) | event;
        tempEventParam = param;
    }
    eventTime = g_flServer_game_time;
}

void CEntity::ServerCreatePositionalSoundEvent(unsigned, char* sample, float* position, float volume) {
    if (g_nClient_predict_active) return;
    CEntity* e = ServerSpawnTemporaryEvent(62, position);
    e->tempEventParam = g_serverServices.ServerFindOrPrecacheSoundIndex(sample);
    e->lightStyle = (unsigned char)(volume * 255);
}

void CEntity::ServerObjectAddSoundEvent(int, char* sample, float volume) {
    if (g_nClient_predict_active) return;
    ServerObjectAddNetworkEvent(62, g_serverServices.ServerFindOrPrecacheSoundIndex(sample));
    lightStyle = (unsigned char)(volume * 255);
}

extern "C" void __cdecl ServerCreateGlobalSoundEvent(int, char* sample, float volume) {
    if (g_nClient_predict_active) return;
    CEntity* e = ServerSpawnTemporaryEvent(63, g_vectorOrigin);
    e->tempEventParam = g_serverServices.ServerFindOrPrecacheSoundIndex(sample);
    e->lightStyle = (unsigned char)(volume * 255);
    e->serverFlags = 0x20;
}

static inline void SetEventPosition(CEntity* e, float* position) {
    float p[3];
    p[0] = position[0];
    p[1] = position[1];
    p[2] = position[2];
    for (int i = 0; i < 3; ++i) {
        if (p[i] < 0) p[i] = (float)(int)(p[i] - 0.5f);
        else p[i] = (float)(int)(p[i] + 0.5f);
    }
    e->SetOriginAndResetTrajectory(p);
    e->LinkToWorld();
}

extern "C" CEntity* __cdecl ServerSpawnTemporaryEvent(int event, float* position) {
    if (g_nClient_predict_active) return 0;
    CEntity* e = ServerAllocateGenericIndexedObject();
    e->tempEventType = event;
    e->className = "tempEvent";
    e->eventTime = g_flServer_sim_time;
    e->freeOnEventExpire = 1;
    SetEventPosition(e, position);
    return e;
}

extern "C" CEntity* __cdecl ServerSpawnTemporaryEventWithParameter(int event, float* position, int param) {
    if (g_nClient_predict_active) return 0;
    CEntity* e = ServerAllocateGenericIndexedObject();
    e->tempEventType = event;
    e->tempEventParam = param;
    e->className = "tempEvent";
    e->eventTime = g_flServer_sim_time;
    e->freeOnEventExpire = 1;
    SetEventPosition(e, position);
    return e;
}

void CEntity::SetOriginAndResetTrajectory(float* p) {
    netOrigin[0] = p[0];
    netOrigin[1] = p[1];
    netOrigin[2] = p[2];
    physicsMode = 0;
    positionTime = 0;
    positionDuration = 0;
    positionDelta[0] = positionDelta[1] = positionDelta[2] = 0;
    origin[0] = p[0];
    origin[1] = p[1];
    origin[2] = p[2];
}

extern "C" CEntity* __cdecl ServerAllocateGenericIndexedObject() {
    return g_server.ServerAllocateIndexedObjectByType(0, 0, 0);
}
