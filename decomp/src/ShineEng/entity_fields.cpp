#include "entity_client.h"
#include "startup.h"

extern "C" {
extern ShineEngineHost* g_pEngineHost;
int g_allowMapCvarOverrides = 1;
extern CClient* g_pServer_clients;
extern int g_nServer_max_clients;
extern int g_nLevel_freeze_players, g_nLink_entities_on_move;
extern CEntity* g_pCurrent_moving_entity;
extern double g_dEngine_frame_delta_sec;
extern float g_flServer_game_time;

unsigned __cdecl strlen(const char*);
char* __cdecl strcpy(char*, const char*);
int __cdecl strcmp(const char*, const char*);
void* __cdecl memset(void*, int, unsigned);
#pragma intrinsic(strlen, strcpy, strcmp, memset)
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl atoi(const char*);
__declspec(dllimport) int __cdecl sscanf(const char*, const char*, ...);
__declspec(dllimport) int __cdecl fprintf(_iobuf*, const char*, ...);

ShineConsoleVariable* __cdecl ConsoleVariableFindByName(char*);
void* __cdecl AllocateAviObject(unsigned);
void* __cdecl FindEntityFieldEntryByName(char*);
char* __cdecl FindEntityFieldNameByOffset(void*);
CEntity* __cdecl PickRandomEntityByTargetName(char*);
void __cdecl UpdateServerModelAnimationFrame(CEntity*, void*, int);
}

extern ShineTypedFieldDescriptor g_entityMapFields[];
extern RuleCvarList g_rulePairs2;

enum {
    DTYPE_FLOAT = 2,
    DTYPE_SHORT_INT = 18,
    DTYPE_OTHER_GLOBAL_ID = 34,
    DTYPE_FUNCTION = 38,
    DTYPE_CLIENT_NUM = 39,
    DTYPE_IGNORE = 41
};

static char sellStartTime[] = "StartTime";
static char sellReflection[] = "nReflection";
static ShineTypedFieldDescriptor sellSaveFields[] = {
    {sellStartTime, (int)&((CSBaseSellObject*)0)->spawnTime, DTYPE_FLOAT, 0, 0},
    {sellReflection, (int)&((CSBaseSellObject*)0)->reflectionCount, DTYPE_SHORT_INT, 0, 0},
    {0, 0, DTYPE_IGNORE, 0, 0}
};

struct RulePair {
    char *name, *value;
};

static inline void* ResizeRulePairs(void* data, unsigned bytes) {
    return g_pMemoryAllocator->Reallocate(data, bytes, (unsigned)"TArray");
}

int __cdecl ServerRecordMapConsoleVariableOverride(CEntity*, char*, char*);

int CEntity::ParseKeyValue(char* key, char* value) {
    if (!FindCaseInsensitiveEntry(key, value, g_entityMapFields, 0))
        return 0;
    return ServerRecordMapConsoleVariableOverride(this, key, value);
}

int __cdecl ServerRecordMapConsoleVariableOverride(CEntity*, char* key, char* value) {
    if (g_allowMapCvarOverrides) {
        ShineConsoleVariable* variable = ConsoleVariableFindByName(key);
        if (variable) {
            int i;
            for (i = 0; i < g_rulePairs2.count; ++i)
                if (!_stricmp(((RulePair*)g_rulePairs2.data)[i].name, variable->name))
                    break;
            if (i == g_rulePairs2.count) {
                char* savedName = (char*)AllocateAviObject(strlen(variable->name) + 1);
                strcpy(savedName, variable->name);
                char* savedValue = (char*)AllocateAviObject(strlen(value) + 1);
                strcpy(savedValue, value);
                int slot = g_rulePairs2.count++;
                if (g_rulePairs2.count > g_rulePairs2.capacity) {
                    g_rulePairs2.capacity = g_rulePairs2.count + (g_rulePairs2.count >> 2) + 32;
                    g_rulePairs2.data = ResizeRulePairs(g_rulePairs2.data,
                        g_rulePairs2.capacity * sizeof(RulePair));
                }
                ((RulePair*)g_rulePairs2.data)[slot].name = savedName;
                ((RulePair*)g_rulePairs2.data)[slot].value = savedValue;
            }
            return 0;
        }
        g_pEngineHost->PrintFormatted(5, "%s is not a field\n", key);
    }
    return -1;
}

struct CWorld {
    void ServerWorldLinkObject(CEntity*);
    void ServerWorldUnlinkObject(CEntity*);
};
struct ServerMovement {
    void EntityMoveClientLinked(CEntity*);
    void EntityMoveThinkOnly(CEntity*);
    void EntityMovePusherChain(CEntity*);
    void EntityMoveIntegrateWithoutCollision(CEntity*);
    void EntityMoveWithGravityAndCollision(CEntity*);
    void EntityMovePhysicsIterative(CSMovedObject*);
    void EntityRunRotatingMovement(CSMovedObject*);
};
extern CWorld g_sServerCollisionWorld;
extern ServerMovement g_serverMovement;

// 1005b3a0. A think time inside this frame splits the movement step.
// Both globals are restored before the deferred removal check.
void CEntity::RunMovement() {
    double frame = g_dEngine_frame_delta_sec;
    double elapsed = 0;
    float time = g_flServer_game_time;
    if (g_nLevel_freeze_players) {
        if (!client || !playerState)
            return;
        movementType = 5;
    }
    do {
        if (modelIndex && actions[0].action > 0)
            UpdateServerModelAnimationFrame(this, &model, modelIndex);
        if (removedOrInvalid)
            break;
        if (nextThinkTime > 0 && nextThinkTime < time) {
            g_flServer_game_time = nextThinkTime;
            g_dEngine_frame_delta_sec = frame - (time - g_flServer_game_time) - elapsed;
            if (g_dEngine_frame_delta_sec <= 0) {
                g_flServer_game_time = time;
                g_dEngine_frame_delta_sec = frame - elapsed;
            }
            elapsed += g_dEngine_frame_delta_sec;
        } else {
            g_flServer_game_time = time;
            g_dEngine_frame_delta_sec = frame - elapsed;
        }
        g_pCurrent_moving_entity = this;
        int type = movementType;
        if (g_nLink_entities_on_move)
            g_sServerCollisionWorld.ServerWorldLinkObject(this);
        if (playerState) {
            g_serverMovement.EntityMoveClientLinked(this);
        } else {
            switch (type) {
            case 0: case 14:
                g_serverMovement.EntityMoveThinkOnly(this);
                break;
            case 7: case 12:
                g_serverMovement.EntityMovePusherChain(this);
                break;
            case 8:
                g_serverMovement.EntityMoveIntegrateWithoutCollision(this);
                break;
            case 5: case 6: case 9: case 10: case 11: case 25:
                g_serverMovement.EntityMoveWithGravityAndCollision(this);
                break;
            case 15:
                g_serverMovement.EntityMovePhysicsIterative((CSMovedObject*)this);
                break;
            case 16:
                g_serverMovement.EntityRunRotatingMovement((CSMovedObject*)this);
                break;
            case 17: case 18:
                break;
            default:
                g_pEngineHost->ErrorFormatted("CSObject::mfMove: bad movetype %i", movementType);
            }
        }
    } while (!removedOrInvalid && time != g_flServer_game_time);
    g_dEngine_frame_delta_sec = frame;
    g_flServer_game_time = time;
    if (removedOrInvalid)
        ServerDestroyIndexedObject();
}

void CEntity::UnlinkFromWorld() {
    g_sServerCollisionWorld.ServerWorldUnlinkObject(this);
}

void CEntity::OnThink() {
    if (think)
        think(this);
}

void CEntity::OnSpawn() {
    ServerObjectDispatchSpawnByClassName();
}

void CEntity::OnTouch(CEntity* other, ShineCollisionPlane* plane, ShineCollisionSurface* surface) {
    if (touch)
        touch(this, other, plane, surface);
}

void CEntity::OnUse(CEntity* other, CEntity* source) {
    if (use)
        use(this, other, source);
}

void CEntity::ResolveTarget() {
    if (targetName) {
        targetObject = PickRandomEntityByTargetName(targetName);
        if (targetObject && !strcmp(className, targetObject->className))
            targetObject->backTargetObject = this;
    }
}

// The server stores one allocated player slot and a current state pointer
// per client. Keep these views local until the full client type is shared.
struct ClientPlayerSlots {
    CPlayerState* allocated[1];
    CPlayerState* current;
};

static inline CClient* ServerClient(int index) {
    return (CClient*)((char*)g_pServer_clients + index * 0xf6f8);
}

static inline ClientPlayerSlots* PlayerSlots(CClient* client) {
    return (ClientPlayerSlots*)((char*)client + 0x2044);
}

void CEntity::ReadTypedFieldFromString(void* base, ShineTypedFieldDescriptor* field, char* value) {
    if (!base || !field || !value)
        return;
    int clientIndex = 0, playerIndex = 0;
    switch (field->type) {
    case DTYPE_OTHER_GLOBAL_ID:
        *(int*)((char*)base + field->offset) = atoi(value);
        break;
    case DTYPE_FUNCTION:
        *(void**)((char*)base + field->offset) = FindEntityFieldEntryByName(value);
        break;
    case DTYPE_CLIENT_NUM:
        sscanf(value, "%i %i", &clientIndex, &playerIndex);
        if (g_pServer_clients && clientIndex >= 0 && clientIndex < g_nServer_max_clients) {
            *(CClient**)((char*)base + field->offset) = ServerClient(clientIndex);
            if (!playerState) {
                playerState = new CPlayerState;
                memset(playerState, 0, sizeof(CPlayerState));
            }
            PlayerSlots(ServerClient(clientIndex))->allocated[playerIndex] = playerState;
            PlayerSlots(ServerClient(clientIndex))->current = playerState;
        }
        break;
    default:
        CShineObject::ReadTypedFieldFromString(base, field, value);
    }
}

void* CEntity::GetFieldBase(ShineTypedFieldDescriptor* field, void*) {
    if (field) {
        if (!field->base)
            return this;
        if (field->base == 2) {
            if (!playerState) {
                playerState = new CPlayerState;
                memset(playerState, 0, sizeof(CPlayerState));
            }
            return playerState;
        }
    }
    return 0;
}

void CEntity::WriteNonDefaultFields(_iobuf* file, void* base, ShineTypedFieldDescriptor* field) {
    if (!base || !field || !file)
        return;
    switch (field->type) {
    case DTYPE_OTHER_GLOBAL_ID: {
        CEntity* object = *(CEntity**)((char*)base + field->offset);
        if (object)
            fprintf(file, " \"%s\" \"%i\"\n", field->name, object->uniqueId);
        break;
    }
    case DTYPE_FUNCTION: {
        void* callback = *(void**)((char*)base + field->offset);
        if (callback) {
            char* name = FindEntityFieldNameByOffset(callback);
            if (!name)
                g_pEngineHost->PrintFormatted(3,
                    "Unknown %10s function on the object #%4i, class %10s, type %3i\n",
                    field->name, number, className, entityType);
            else
                fprintf(file, " \"%s\" \"%s\"\n", field->name, name);
        }
        break;
    }
    case DTYPE_CLIENT_NUM: {
        CClient* ownerClient = *(CClient**)((char*)base + field->offset);
        if (ownerClient && g_pServer_clients) {
            int clientIndex = -1, playerIndex = -1;
            for (int i = 0; i < g_nServer_max_clients; ++i) {
                clientIndex = playerIndex = -1;
                if (ownerClient == ServerClient(i)) {
                    clientIndex = i;
                    for (int j = 0; j < 1; ++j) {
                        CPlayerState* ps = PlayerSlots(ownerClient)->allocated[j];
                        if (ps && ps->clientEntityIndex == number) {
                            playerIndex = j;
                            break;
                        }
                    }
                    if (playerIndex >= 0)
                        break;
                }
            }
            if (playerIndex >= 0 && clientIndex >= 0)
                fprintf(file, " \"%s\" \"%i %i\"\n", field->name, clientIndex, playerIndex);
        }
        break;
    }
    default:
        CShineObject::WriteNonDefaultFields(file, base, field);
    }
}

void CSBaseSellObject::WriteFields(void* file) {
    CSMovedObject::WriteFields(file);
    WriteFieldTable((_iobuf*)file, sellSaveFields, 0);
}

int CSBaseSellObject::ReadFields(char* key, char* value) {
    if (!FindCaseInsensitiveEntry(key, value, sellSaveFields, 0))
        return 0;
    return CSMovedObject::ReadFields(key, value);
}

void CSBaseSellObject::ResolveSavedFields() {
    ServerObjectResolveSavedObjectIdFields(sellSaveFields);
    CSMovedObject::ResolveSavedFields();
}
