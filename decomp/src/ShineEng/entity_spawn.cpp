#include "startup.h"
#include "entity_client.h"
#include "server_services.h"
#include "server_trace.h"
#include "network_schedule.h"
#include "item_defs.h"

extern float g_vectorOrigin[3];
extern "C" {
extern ShineEngineHost* g_pEngineHost;
extern CEntity** g_ppServer_entities;
extern int g_nServer_max_clients, g_freeSlotCursor, g_nItem_def_count;
extern int* g_freeEntitySlots;
extern float* g_entityFreeTimes;
extern float g_flServer_game_time, g_flServer_sim_time;
extern char*** g_modelTable;
extern int (__cdecl* g_pfnModel_load_callback)(char*);
void __cdecl DropCarriedCtfFlag(CEntity*);
void __cdecl FinishSpawnItemEntity(CSBaseItemObject*, CItemDef*);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
void* __cdecl memset(void*, int, unsigned);
double __cdecl fabs(double);
double __cdecl sqrt(double);
}
#pragma intrinsic(memset, fabs, sqrt)

void CEntity::ServerDestroyIndexedObject() {
    list.Unlink();
    list.Reset();
    if (attachment.next && attachment.prev)
        attachment.Unlink();
    if (children.next && children.prev) {
        while (children.next != &children) {
            ShineIntrusiveLink* link = children.next;
            link->Unlink();
            link->Reset();
        }
    }
    UnlinkFromWorld();
    int index = number;
    removedOrInvalid = 1;
    modelIndex = 0;
    clefName = 0;
    clefIndex = 0;
    nextThinkTime = -1;
    solidType = 0;
    serverFlags |= 1;
    freeTime = g_flServer_sim_time;
    if (playerState) {
        DropCarriedCtfFlag(this);
        if (client) {
            if (client->allocatedPlayerState == playerState)
                client->allocatedPlayerState = 0;
            if (client->playerState == playerState)
                client->playerState = 0;
        }
        delete playerState;
        playerState = 0;
    }
    if (index >= g_nServer_max_clients + 1) {
        g_freeEntitySlots[--g_freeSlotCursor] = index;
        g_entityFreeTimes[index] = g_flServer_game_time;
    }
    g_ppServer_entities[index] = 0;
    delete this;
}

void CEntity::ServerObjectDispatchSpawnByClassName() {
    if (!className) {
        g_pEngineHost->PrintFormatted(14, "CSObject::mfCallSpawn: NULL classname\n");
        return;
    }
    CItemDef* item = g_items;
    for (int i = 0; i < g_nItem_def_count; ++i, ++item) {
        if (item->className && !_stricmp(item->className, className)) {
            FinishSpawnItemEntity((CSBaseItemObject*)this, item);
            return;
        }
    }
    for (SpawnEntry* entry = g_spawnTable; entry->name; ++entry) {
        if (!_stricmp(entry->name, className)) {
            entry->spawn(this);
            return;
        }
    }
}

int CEntity::ServerObjectSetModelByName(char* name) {
    if (!name || !*name) return 0;
    memset(&model, 0, sizeof(CSmdModelAnimState) + sizeof(boneOverrides));
    modelIndex = (unsigned char)g_pfnModel_load_callback(name);
    g_serverServices.ServerPrecacheModel(name);
    if (!modelIndex) return 0;
    EngineInlineModel* m = (EngineInlineModel*)(*g_modelTable)[modelIndex];
    if (!m) {
        ServerObjectSetBoundsAndRadius(g_vectorOrigin, g_vectorOrigin);
        return 0;
    }
    if (!m->loaded) {
        m->mins[0] = m->mins[1] = m->mins[2] = 0;
        m->maxs[0] = m->maxs[1] = m->maxs[2] = 0;
    }
    ServerObjectSetBoundsAndRadius(m->mins, m->maxs);
    model = name;
    return 1;
}

void CEntity::ServerObjectSetBoundsAndRadius(float* low, float* high) {
    int i;
    for (i = 0; i < 3; ++i)
        if (low[i] > high[i])
            g_pEngineHost->ErrorFormatted("CSObject::mfSetMinMax: backwards mins/maxs");
    mins[0] = low[0];
    mins[1] = low[1];
    mins[2] = low[2];
    maxs[0] = high[0];
    maxs[1] = high[1];
    maxs[2] = high[2];
    float corner[3] = {0, 0, 0};
    for (i = 0; i < 3; ++i) {
        double extent = fabs(mins[i]);
        if (corner[i] < (float)extent) corner[i] = (float)fabs(mins[i]);
        extent = fabs(maxs[i]);
        if (corner[i] < (float)extent) corner[i] = (float)fabs(maxs[i]);
    }
    radius = (float)sqrt(corner[0]*corner[0] + corner[1]*corner[1] + corner[2]*corner[2]);
    LinkToWorld();
}

void CEntity::LinkToWorld() {
    g_sServerCollisionWorld.ServerWorldLinkObject(this);
}

void CEntity::ApplyMapKeyValuePairs(CSObjectParser* parser) {
    if (!parser) return;
    for (int i = 0; i < parser->count; ++i) {
        int result = ParseKeyValue(parser->pairs[i].key, parser->pairs[i].value);
        if (this == g_ppServer_entities[0] && result) {
            char text[256];
            sprintf(text, "%s %s\n", parser->pairs[i].key, parser->pairs[i].value);
            g_commandBuffer.CommandBufferAppendText(text);
        }
    }
}
