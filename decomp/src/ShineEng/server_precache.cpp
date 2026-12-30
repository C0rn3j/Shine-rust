#include "startup.h"
#include "server_services.h"
#include "class_metadata.h"
#include "network_schedule.h"
#include "sound_dispatch.h"
#include "guard.h"

struct ServerEffector {
    unsigned char fields00[0x24];
    char name[1];
};

struct ServerRenderServices {
    typedef ServerEffector* (ServerRenderServices::*LoadEffector)(char*, int, unsigned, int);
    struct Methods {
        void (*slots[61])();
        LoadEffector loadEffector;
    } *methods;
};

extern CNet g_networkMessages;
extern ShineArray g_soundEntries;
unsigned char __fastcall HashDwordByteSum(unsigned);

extern "C" {
extern char*** g_modelTable;
extern int (__cdecl* g_pfnModel_load_callback)(char*);
extern int g_serverState, g_nClient_predict_active;
extern ServerRenderServices* g_pIRender3D;
int __cdecl strcmp(const char*, const char*);
void* __cdecl memset(void*, int, unsigned);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl vsprintf(char*, const char*, char*);
__declspec(dllimport) int __cdecl atoi(const char*);
}

void CServer::ResetGameStateTables() {
    SHINE_GUARD("CServer::mfResetServer") {
        events.Reset();
        for (int i = 0; i < 256; ++i)
            objectBuckets[i].Reset();
        if (freeIndices.capacity && objectCapacity) {
            for (i = 0; i < 1024; ++i) {
                freeIndices[i] = maxClients + 1 + i;
                objectTable[i] = 0;
            }
        }
        freeCursor = 0;
        nextUniqueId = 0;
        world.InitializeSevenListSentinels();
        snapshotCount = 0;
        nextSnapshotEntity = 0;
        memset(snapshotEntities, 0, sizeof(snapshotEntities));
        memset(baselineEntities, 0, sizeof(baselineEntities));
    } SHINE_UNGUARD
}

CEntity* CServer::ServerAllocateIndexedObjectByType(int type, int subtype, int spawnParam) {
    ServerGameServices* services = (ServerGameServices*)this;
    int index = services->ServerAllocateObjectIndex();
    // Capture the destination before the factory call, then re-read the table.
    CEntity*& slot = objectTable[index];
    slot = services->ServerCreateAndLinkObjectByType(type, subtype, spawnParam);
    if (!objectTable[index]) {
        freeIndices[--freeCursor] = index;
        return 0;
    }
    CEntity* entity = objectTable[index];
    entity->number = index;
    return entity;
}

CEntity* CServer::ServerAllocateIndexedObjectByClassName(char* name) {
    if (!name)
        return 0;
    ServerGameServices* services = (ServerGameServices*)this;
    int index = services->ServerAllocateObjectIndex();
    CEntity*& slot = objectTable[index];
    slot = services->ServerCreateAndLinkObjectByClassName(name);
    if (!objectTable[index]) {
        freeIndices[--freeCursor] = index;
        return 0;
    }
    CEntity* entity = objectTable[index];
    entity->number = index;
    return entity;
}

void CServer::ClearObjectPointerTable() {
    if (objectCapacity)
        for (int i = 0; i < 1024; ++i)
            if (objectTable[i])
                objectTable[i]->ServerDestroyIndexedObject();
}

void ServerGameServices::ServerPrecacheModel(char* name) {
    CServer* server = (CServer*)this;
    for (int i = 0; i < server->modelCount; ++i)
        if (!_stricmp(((EngineInlineModel*)(*g_modelTable)[server->modelIndices[i]])->name, name))
            return;
    int index = g_pfnModel_load_callback(name);
    server->modelIndices[server->modelCount] = index;
    server->modelSlots[index] = (unsigned char)server->modelCount;
    ++server->modelCount;
    if (g_serverState == 2) {
        g_networkMessages.NetworkMessageWriteByte(&server->reliableMulticast, 0x1c);
        g_networkMessages.NetworkMessageWriteString(&server->reliableMulticast, name);
    }
}

int ServerGameServices::ServerFindOrPrecacheModelIndex(char* name) {
    CServer* server = (CServer*)this;
    for (;;) {
        for (int i = 0; i < server->modelCount; ++i)
            if (!_stricmp(((EngineInlineModel*)(*g_modelTable)[server->modelIndices[i]])->name, name))
                return i;
        ServerPrecacheModel(name);
    }
}

void ServerGameServices::ServerPrecacheSound(char* name) {
    CServer* server = (CServer*)this;
    if (!name)
        return;
    if (g_serverState != 1)
        g_pEngineHost->ErrorFormatted("Precache can only be done in spawn functions\n");
    for (int i = 0; i < server->soundCount; ++i)
        if (!_stricmp(((SoundEntry**)g_soundEntries.data)[server->soundIndices[i]]->name, name))
            return;
    int index = SoundRegisterAndLoadByName(name, 0);
    server->soundIndices[server->soundCount] = index;
    ++server->soundCount;
    if (g_serverState == 2) {
        g_networkMessages.NetworkMessageWriteByte(&server->reliableMulticast, 0x1d);
        g_networkMessages.NetworkMessageWriteString(&server->reliableMulticast, name);
    }
}

int ServerGameServices::ServerFindOrPrecacheSoundIndex(char* name) {
    CServer* server = (CServer*)this;
    if (g_nClient_predict_active)
        return 0;
    for (;;) {
        for (int i = 0; i < server->soundCount; ++i)
            if (!_stricmp(((SoundEntry**)g_soundEntries.data)[server->soundIndices[i]]->name, name))
                return i;
        ServerPrecacheSound(name);
    }
}

void ServerGameServices::ServerPrecacheEffector(char* name, unsigned flags) {
    CServer* server = (CServer*)this;
    if (g_serverState != 1)
        g_pEngineHost->ErrorFormatted("Precache can only be done in spawn functions\n");
    for (int i = 0; i < server->effectorCount; ++i)
        if (!_stricmp(server->effectors[i]->name, name))
            return;
    ServerEffector* effect = (g_pIRender3D->*g_pIRender3D->methods->loadEffector)(name, -1, flags, 0);
    server->effectors[server->effectorCount] = effect;
    ++server->effectorCount;
}

int ServerGameServices::ServerFindPrecachedEffectorIndex(char* name) {
    CServer* server = (CServer*)this;
    if (g_nClient_predict_active)
        return 0;
    for (int i = 0; i < server->effectorCount; ++i)
        if (!_stricmp(server->effectors[i]->name, name))
            return i;
    g_pEngineHost->ErrorFormatted("Effector \"%s\" not precached\n", name);
    return -1;
}

extern "C" void __cdecl ServerQueueClientFormattedMessage14(CServer*, CClient* client, char* fmt, ...) {
    char text[1024];
    vsprintf(text, fmt, (char*)(&fmt + 1));
    ShineSizeBuffer* msg = &client->connection->channel.queuedReliable;
    g_networkMessages.NetworkMessageWriteByte(msg, 0x14);
    g_networkMessages.NetworkMessageWriteString(msg, text);
}

extern "C" void __cdecl ServerQueueClientTimedFormattedMessage15(CServer*, CClient* client,
                                                                  float duration, char* fmt, ...) {
    char text[1024];
    vsprintf(text, fmt, (char*)(&fmt + 1));
    ShineSizeBuffer* msg = &client->connection->channel.queuedReliable;
    g_networkMessages.NetworkMessageWriteByte(msg, 0x15);
    g_networkMessages.NetworkMessageWrite32Bits_100011d0(msg, duration);
    g_networkMessages.NetworkMessageWriteString(msg, text);
}

static char* inlineModelNames[] = {
    "*0",  "*1",  "*2",  "*3",  "*4",  "*5",  "*6",  "*7",  "*8",  "*9",
    "*10", "*11", "*12", "*13", "*14", "*15", "*16", "*17", "*18", "*19",
    "*20", "*21", "*22", "*23", "*24", "*25", "*26", "*27", "*28", "*29",
    "*30", "*31", "*32", "*33", "*34", "*35", "*36", "*37", "*38", "*39", 0
};

char* ServerGameServices::ResolveEntityModelOrInlineName(char* name) {
    // VC6 shares the null-input return with failed inline-name lookups.
    if (!name)
        goto missing;
    if (!*name)
        return 0;
    if (*name == '*') {
        char digit = name[1];
        if (digit >= '0' && digit <= '9') {
            for (int i = 0; inlineModelNames[i]; ++i)
                if (inlineModelNames[i][1] == digit && !strcmp(name, inlineModelNames[i]))
                    return inlineModelNames[i];
        }
        return 0;
    }
    return (char*)ServerFactories::registry.FindName(name);
missing:
    return 0;
}

int CServer::ServerLoadSerializedObjects(char* stream, char* directory) {
    maxEdicts = 1024;
    CSObjectParser* parser = new CSObjectParser;
    while (stream) {
        parser->Reset();
        stream = parser->Parse(stream);
        if (!parser->className[0])
            continue;
        int type = 0, subtype = 0;
        bool haveType = false, haveSubtype = false;
        for (int i = 0; i < parser->count; ++i) {
            if (!haveType && !_stricmp(parser->pairs[i].key, "ObjectType")) {
                type = atoi(parser->pairs[i].value);
                haveType = true;
            } else if (!haveSubtype && !_stricmp(parser->pairs[i].key, "ObjectSubType")) {
                subtype = atoi(parser->pairs[i].value);
                haveSubtype = true;
            } else if (haveType && haveSubtype)
                break;
        }
        CEntity* entity = ((ServerGameServices*)this)->ServerCreateAndLinkObjectByNameAndType(
            parser->className, type, subtype);
        if (entity) {
            if (entity->entityType != 6) // worldspawn keeps its original number
                entity->number = -1;
            entity->ApplyFields(parser);
            if (entity->number == -1)
                delete entity;
            else if (!objectTable[entity->number])
                objectTable[entity->number] = entity;
        }
    }
    delete parser;
    for (int i = 0; i < maxEdicts; ++i)
        if (objectTable[i])
            edictCount = i + 1;
    for (i = 0; i < edictCount; ++i) {
        if (objectTable[i]) {
            objectTable[i]->ResolveSavedFields();
            objectTable[i]->LinkToWorld();
        }
    }
    for (i = 0; i < edictCount; ++i)
        if (objectTable[i])
            objectTable[i]->Slot18((int)directory);
    ServerRebuildFreeObjectIndexList();
    return 0;
}

void CServer::ServerRebuildFreeObjectIndexList() {
    // Leave the occupied prefix alone; only the suffix contains usable indices.
    freeCursor = 0;
    for (int i = maxClients + 1; i < 1024; ++i)
        if (objectTable[i])
            ++freeCursor;
    int slot = freeCursor;
    for (i = maxClients + 1; i < 1024; ++i)
        if (!objectTable[i])
            freeIndices[slot++] = i;
}

bool ServerGameServices::ServerObjectHashContainsPointer(CEntity* entity) {
    if (!entity)
        return false;
    CServer* server = (CServer*)this;
    ShineIntrusiveLink* head = &server->objectBuckets[HashDwordByteSum((unsigned)entity)];
    for (ShineIntrusiveLink* link = head->next; link != head; link = link->next)
        if (entity == (CEntity*)((char*)link - 4))
            return true;
    return false;
}

CWorld::CWorld() {
    InitializeSevenListSentinels();
}
