#include "startup.h"
#include "entity_client.h"
#include "rules_profile.h"
#include "client_snapshot.h"
#include "guard.h"
#include "entity_geometry.h"

extern CNet g_networkMessages;
extern CClient* g_currentServerClient;
extern ShineArray g_soundEntries;
extern RuleCvarList g_rulePairs1, g_rulePairs2;
extern float g_uiSeconds;
extern "C" {
extern CEntity** g_ppServer_entities;
extern char*** g_modelTable;
extern float g_flServer_sim_time;
extern int g_nGameMemoryResetMode;
extern NetworkCvar g_cvar_sv_RuleModGame, g_cvar_sv_maxRate;
void __cdecl ConsoleVariableBuildInfoString(int, char*);
void __cdecl ConsoleVariableSetStringByName(char*, char*);
void* __cdecl AllocateAviObject(unsigned);
unsigned __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
void* __cdecl memcpy(void*, const void*, unsigned);
int __cdecl CompareSnapshotEntities(const void*, const void*);
__declspec(dllimport) void __cdecl qsort(void*, unsigned, unsigned, int (__cdecl*)(const void*, const void*));
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
}

struct SnapshotEffector {
    int fields00[8], flags;
    char name[1];
};

static inline void* ResizePairs(void* data, int bytes) {
    return g_pMemoryAllocator->Reallocate(data, bytes, (unsigned)"TArray");
}

static inline void CopySnapshotVector(float* dst, const float* src) {
    dst[0] = src[0];
    dst[1] = src[1];
    dst[2] = src[2];
}

void CServer::ServerBuildClientSnapshot(CEntity* entity, ShineSizeBuffer* msg) {
    SHINE_GUARD("CServer::mfWriteSnapshot") {
        CClient* client = g_currentServerClient;
        if (!g_worldCollision.bsp) return;
        ++snapshotCount;
        CPlayerState* ps = entity->playerState;
        CClientFrame* to = &client->frames[client->frameSequence & 31];
        ps->modelIndex = entity->modelIndex;
        ps->modelIndex2 = entity->modelIndex2;
        ps->effectCount = entity->effectCount;
        ps->boneEffectCount = entity->boneEffectCount;
        // The entity byte at +0x343 is named loopSound in the shared layout.
        ps->weapon = entity->loopSound;
        memcpy(ps->modelGroupEffects, entity->modelGroupEffects, 8);
        memcpy(to->playerState, ps, sizeof(*ps));
        if (((CPlayerState*)to->playerState)->clientEntityIndex < 0 ||
            ((CPlayerState*)to->playerState)->clientEntityIndex >= 1024)
            g_pEngineHost->ErrorFormatted("CServer::mfWriteSnapshot: invalid Object Id");
        entity->snapshotFrame = snapshotCount;
        float eye[3];
        CopySnapshotVector(eye, ps->origin);
        eye[2] += ps->viewHeight;
        ServerVisibleObjects list;
        list.count = 0;
        ServerCollectVisibleSnapshotObjects(eye, to, &list);
        qsort(list.objects, list.count, sizeof(CEntity*), CompareSnapshotEntities);
        to->entityCount = 0;
        to->firstEntity = nextSnapshotEntity;
        for (int i = 0; i < list.count; ++i) {
            snapshotEntities[nextSnapshotEntity & 2047] = *(ServerSnapshotEntity*)&list.objects[i]->number;
            ++nextSnapshotEntity;
            ++to->entityCount;
        }
        CClientFrame* from;
        int delta;
        if (client->deltaSequence > 0 && client->active) {
            delta = client->frameSequence - client->deltaSequence;
            if (delta >= 29) {
                g_pEngineHost->PrintFormatted(8, "%s: Delta request from out of date packet\n", client->playerState->netName);
                from = 0;
                delta = 0;
            } else {
                from = &client->frames[client->deltaSequence & 31];
                if (from->firstEntity <= nextSnapshotEntity - 2048) {
                    g_pEngineHost->PrintFormatted(8, "%s: Delta request from out of date objects\n", client->playerState->netName);
                    from = 0;
                    delta = 0;
                }
            }
        } else {
            from = 0;
            delta = 0;
        }
        const unsigned prolongedNoDelta = 8;
        if (!delta) {
            client->suppressCount += 1;
            if (client->suppressCount > 50) client->playerState->renderFlags |= prolongedNoDelta;
            else client->playerState->renderFlags &= ~prolongedNoDelta;
        } else {
            client->suppressCount = 0;
            client->playerState->renderFlags &= ~prolongedNoDelta;
        }
        g_networkMessages.NetworkMessageWriteByte(msg, 26);
        g_networkMessages.NetworkMessageWrite32Bits_100011b0(msg, client->frameSequence);
        g_networkMessages.NetworkMessageWrite32Bits_100011d0(msg, g_flServer_sim_time);
        g_networkMessages.NetworkMessageWriteByte(msg, delta);
        int flags = 4;
        if (!from) flags |= 16;
        if (client->messageOverflow) flags |= 2;
        g_networkMessages.NetworkMessageWriteByte(msg, flags);
        int before = msg->used;
        if (from)
            ((NetworkDelta&)g_networkMessages).NetworkWritePlayerStateDelta(msg,
                (PlayerDeltaState*)from->playerState, (PlayerDeltaState*)to->playerState);
        else
            ((NetworkDelta&)g_networkMessages).NetworkWritePlayerStateDelta(msg, 0, (PlayerDeltaState*)to->playerState);
        client->lastPlayerBytes = msg->used - before;
        before = msg->used;
        ServerWriteSnapshotObjectDeltas(msg, from, to);
        g_networkMessages.NetworkMessageWriteByte(msg, to->areaBytes);
        for (i = 0; i < to->areaBytes; ++i)
            g_networkMessages.NetworkMessageWriteByte(msg, to->areaMask[i]);
        client->lastEntityBytes = msg->used - before;
        client->frames[client->frameSequence & 31].messageSize = msg->used;
        client->frames[client->frameSequence & 31].sentTime = g_flServer_sim_time;
        client->frames[client->frameSequence & 31].ackTime = -1;
        if (client->connection->channel.loopback == 1) {
            client->nextSendTime = (float)(g_uiSeconds - 0.001);
        } else {
            int rate = client->maxMessageSize;
            if (g_cvar_sv_maxRate.integerValue) {
                if (g_cvar_sv_maxRate.integerValue < 1000) g_cvar_sv_maxRate.ConsoleVariableSetFloatValue(1000);
                if (g_cvar_sv_maxRate.integerValue < client->maxMessageSize) rate = g_cvar_sv_maxRate.integerValue;
            }
            int delay = ((msg->used + 48) * 1000) / rate;
            if (delay < client->snapshotMsec) {
                delay = client->snapshotMsec;
                client->messageOverflow = 0;
            } else client->messageOverflow = 1;
            client->nextSendTime = g_uiSeconds + delay * 0.001f;
            if (!client->active && client->nextSendTime < g_uiSeconds + 1)
                client->nextSendTime = g_uiSeconds + 1;
        }
        if (msg->bit_offset) {
            msg->bit_offset = 0;
            ++msg->used;
        }
    } SHINE_UNGUARD
}

void CServer::ServerQueueClientInitialState(CClient* client) {
    SHINE_GUARD("CServer::mfSendGameContext") {
        char text[2048];
        ShineSizeBuffer* msg = &client->connection->channel.fragment;
        client->baselineSequence = client->frameSequence;
        g_networkMessages.NetworkMessageWriteByte(msg, 4);
        g_networkMessages.NetworkMessageWriteByte(msg, 0);
        g_networkMessages.NetworkMessageWriteByte(msg, 5);
        sprintf(text, "\nVersion %4.2f Server\n", 7.0);
        g_networkMessages.NetworkMessageWriteString(msg, text);
        g_networkMessages.NetworkMessageWriteByte(msg, 6);
        g_networkMessages.NetworkMessageWrite32Bits_100011d0(msg, 7.0f);
        g_networkMessages.NetworkMessageWrite16Bits(msg, g_nGameMemoryResetMode);
        g_networkMessages.NetworkMessageWriteByte(msg, maxClients);
        CServerRules* rules = ((RuleServer*)this)->state.active;
        int type = rules->gameType;
        if (rules->task) {
            int taskType = rules->task->type;
            type = taskType + 128;
        }
        g_networkMessages.NetworkMessageWriteByte(msg, type);
        char* mode = g_cvar_sv_RuleModGame.stringValue;
        if (!_stricmp(mode, "arcade"))
            g_networkMessages.NetworkMessageWrite32Bits_100011b0(msg, 1);
        else if (!_stricmp(mode = g_cvar_sv_RuleModGame.stringValue, "tactical"))
            g_networkMessages.NetworkMessageWrite32Bits_100011b0(msg, 2);
        else g_networkMessages.NetworkMessageWrite32Bits_100011b0(msg, 0);
        if (objectTable[0]->message)
            sprintf(text, "\\b0/255/255/255|%s\n\n", objectTable[0]->message);
        else sprintf(text, "\\b255/40/40/255|%s\n\n", "No Name");
        g_networkMessages.NetworkMessageWriteString(msg, text);
        for (int i = 0; i < modelCount; ++i)
            g_networkMessages.NetworkMessageWriteString(msg, (*g_modelTable)[modelIndices[i]] + 4);
        g_networkMessages.NetworkMessageWriteByte(msg, 0);
        for (i = 0; i < soundCount; ++i)
            g_networkMessages.NetworkMessageWriteString(msg, ((char**)g_soundEntries.data)[soundIndices[i]]);
        g_networkMessages.NetworkMessageWriteByte(msg, 0);
        g_networkMessages.NetworkMessageWrite32Bits_100011b0(msg, effectorCount);
        for (i = 0; i < effectorCount; ++i) {
            g_networkMessages.NetworkMessageWriteString(msg, ((SnapshotEffector*)effectors[i])->name);
            g_networkMessages.NetworkMessageWrite32Bits_100011b0(msg, ((SnapshotEffector*)effectors[i])->flags);
        }
        for (i = 0; i < g_rulePairs1.count; ++i) {
            RuleCvarPair* pair = &((RuleCvarPair*)g_rulePairs1.data)[i];
            if (ConsoleVariableFindByName(pair->name))
                ConsoleVariableSetStringByName(pair->name, pair->value);
        }
        g_networkMessages.NetworkMessageWrite16Bits(msg, g_rulePairs2.Count());
        for (i = 0; i < g_rulePairs2.count; ++i) {
            RuleCvarPair* pair = &((RuleCvarPair*)g_rulePairs2.data)[i];
            NetworkCvar* var = ConsoleVariableFindByName(pair->name);
            if (var) {
                for (int j = 0; j < g_rulePairs1.count; ++j)
                    if (!_stricmp(((RuleCvarPair*)g_rulePairs1.data)[j].name, var->name)) break;
                if (j == g_rulePairs1.count) {
                    void* (__cdecl* allocate)(unsigned) = AllocateAviObject;
                    RuleCvarPair old;
                    old.name = (char*)allocate(strlen(var->name) + 1);
                    strcpy(old.name, var->name);
                    old.value = (char*)allocate(strlen(var->stringValue) + 1);
                    strcpy(old.value, var->stringValue);
                    int slot = g_rulePairs1.count++;
                    if (g_rulePairs1.count > g_rulePairs1.capacity) {
                        g_rulePairs1.capacity = g_rulePairs1.count + (g_rulePairs1.count >> 2) + 32;
                        g_rulePairs1.data = ResizePairs(g_rulePairs1.data, g_rulePairs1.capacity * sizeof(RuleCvarPair));
                    }
                    ((RuleCvarPair*)g_rulePairs1.data)[slot].name = old.name;
                    ((RuleCvarPair*)g_rulePairs1.data)[slot].value = old.value;
                }
                ConsoleVariableSetStringByName(pair->name, pair->value);
            }
            g_networkMessages.NetworkMessageWriteString(msg, pair->name);
            g_networkMessages.NetworkMessageWriteString(msg, pair->value);
        }
        CWorldspawn* world = (CWorldspawn*)g_ppServer_entities[0];
        g_networkMessages.NetworkMessageWriteString(msg, world->fogType);
        g_networkMessages.NetworkMessageWriteThree32BitValues(msg, world->fogColor);
        g_networkMessages.NetworkMessageWrite32Bits_100011d0(msg, world->fogDensity);
        ConsoleVariableBuildInfoString(0x804, text);
        if (*text) {
            g_networkMessages.NetworkMessageWriteByte(msg, 16);
            g_networkMessages.NetworkMessageWriteString(msg, text);
        }
        g_networkMessages.NetworkMessageWriteByte(msg, 19);
        g_networkMessages.NetworkMessageWriteByte(msg, 1);
        client->active = 0;
    } SHINE_UNGUARD
}

struct SnapshotClusterMethods : EngineSlvBspCollisionFields::Methods {
    EngineSlvBspCollisionFields::ClusterPvs clusterPhs;
};

void CServer::ServerCollectVisibleSnapshotObjects(float* point, CClientFrame* frame, ServerVisibleObjects* list) {
    leaf = g_worldCollision.WorldFindPointLeaf(point);
    int area = g_worldCollision.WorldGetLeafArea(leaf);
    int cluster = g_worldCollision.WorldGetLeafCluster(leaf);
    unsigned char* phs = (unsigned char*)(g_worldCollision.bsp->*
        ((SnapshotClusterMethods*)g_worldCollision.bsp->vtable)->clusterPhs)(cluster);
    unsigned char* pvs = (unsigned char*)(g_worldCollision.bsp->*g_worldCollision.bsp->vtable->clusterPvs)(cluster);
    frame->areaBytes = g_worldCollision.WorldBuildAreaConnectivityMask(frame->areaMask, area);
    int i;
    CEntity* obj;
    for (i = 1, obj = objectTable[i]; i < edictCount; ++i, obj = objectTable[i]) {
        if (!obj || (obj->serverFlags & 1)) continue;
        if (!obj->modelIndex && !obj->clefIndex && !obj->renderEffects && !obj->loopSound &&
            obj->eventId <= 32 && !obj->tempEventType) continue;
        if (obj->snapshotFrame == snapshotCount) continue;
        if (!(obj->serverFlags & 0x20)) {
            if (!g_worldCollision.WorldAreAreasConnected(area, obj->areaNumber) &&
                (obj->areaNumber2 == -1 || !g_worldCollision.WorldAreAreasConnected(area, obj->areaNumber2)))
                continue;
            int j;
            if (obj->serverFlags & 0x40) {
                if (obj->clusterCount == -1) {
                    if (!g_worldCollision.WorldBspSubtreeIntersectsLeafMaskDuplicate(obj->headNode, phs)) continue;
                } else {
                    for (j = 0; j < obj->clusterCount; ++j) {
                        int c = obj->clusters[j];
                        if (phs[c >> 3] & (1 << (c & 7))) break;
                    }
                    if (j == obj->clusterCount) continue;
                }
            } else {
                if (obj->clusterCount == -1) {
                    if (!g_worldCollision.WorldBspSubtreeIntersectsLeafMask(obj->headNode, pvs)) continue;
                } else {
                    for (j = 0; j < obj->clusterCount; ++j) {
                        int c = obj->clusters[j];
                        if (pvs[c >> 3] & (1 << (c & 7))) break;
                    }
                    if (j == obj->clusterCount) continue;
                }
            }
        }
        obj->snapshotFrame = snapshotCount;
        if (list->count >= 1024) continue;
        if (!(obj->serverFlags & 8)) {
            obj->netOrigin[0] = obj->origin[0];
            obj->netOrigin[1] = obj->origin[1];
            obj->netOrigin[2] = obj->origin[2];
        }
        if (!(obj->serverFlags & 16)) {
            obj->netAngles[0] = obj->angles[0];
            obj->netAngles[1] = obj->angles[1];
            obj->netAngles[2] = obj->angles[2];
        }
        list->objects[list->count] = obj;
        ++list->count;
        if (obj->renderEffects & 0x20) {
            // A portal view reuses the BSP's two scratch masks.
            int savedLeaf = leaf;
            unsigned char savedPhs[32000], savedPvs[32000];
            memcpy(savedPhs, phs, (g_worldCollision.bsp->clusterCount + 7) >> 3);
            memcpy(savedPvs, pvs, (g_worldCollision.bsp->clusterCount + 7) >> 3);
            ServerCollectVisibleSnapshotObjects(obj->origin2, frame, list);
            memcpy(phs, savedPhs, (g_worldCollision.bsp->clusterCount + 7) >> 3);
            memcpy(pvs, savedPvs, (g_worldCollision.bsp->clusterCount + 7) >> 3);
            leaf = savedLeaf;
            area = g_worldCollision.WorldGetLeafArea(leaf);
            cluster = g_worldCollision.WorldGetLeafCluster(leaf);
        }
    }
}
