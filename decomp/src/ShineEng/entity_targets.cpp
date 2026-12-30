#include "startup.h"
#include "network_schedule.h"

extern ShineNamedCallbackNode* g_namedCallbacks;
extern CNet g_networkMessages;
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

extern "C" {
extern ShineEngineHost* g_pEngineHost;
extern CEntity** g_ppServer_entities;
extern CClient* g_pServer_clients;
extern int g_nNum_server_entities, g_serverState, g_nServer_max_clients;
extern CEntity* g_activeMonsterThinkTarget;
extern char* g_apszServer_lightstyle_strings[];
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl rand();
__declspec(dllimport) int __cdecl sprintf(char*, const char*, ...);
double __cdecl fabs(double);
double __cdecl sqrt(double);
double __cdecl atan2(double, double);
CEntity* __cdecl ServerAllocateGenericIndexedObject();

// These fields hold saved callback pointers registered at startup.
void* __cdecl FindEntityFieldEntryByName(char* name) {
    if (name) {
        for (ShineNamedCallbackNode* n = g_namedCallbacks; n; n = n->next)
            if (!_stricmp(n->name, name)) return n->callback;
    }
    return 0;
}

char* __cdecl FindEntityFieldNameByOffset(void* callback) {
    if (callback) {
        for (ShineNamedCallbackNode* n = g_namedCallbacks; n; n = n->next)
            if (callback == n->callback) return (char*)n->name;
    }
    return 0;
}

void __cdecl ProjectWeaponOffsetToWorld(float* origin, float* offset, float* forward, float* right, float* out) {
    out[0] = origin[0] + forward[0] * offset[0] + right[0] * offset[1];
    out[1] = origin[1] + forward[1] * offset[0] + right[1] * offset[1];
    out[2] = origin[2] + forward[2] * offset[0] + right[2] * offset[1] + offset[2];
}

CEntity* __cdecl SpawnGenericEntity() {
    return ServerAllocateGenericIndexedObject();
}

CEntity* __cdecl FindNextEntityByStringField(CEntity* from, int offset, char* value) {
    int i;
    if (!from) i = 0;
    else i = from->number + 1;
    for (; i < g_nNum_server_entities; ++i) {
        CEntity* e = g_ppServer_entities[i];
        if (!e || e->removedOrInvalid) continue;
        char* field = *(char**)((char*)e + offset);
        if (field && !_stricmp(field, value)) return e;
    }
    return 0;
}

CEntity* __cdecl PickRandomEntityByTargetName(char* name) {
    CEntity* candidates[8];
    CEntity* e = 0;
    int count = 0;
    if (!name) {
        g_pEngineHost->PrintFormatted(5, "G_PickTarget called with NULL targetname\n");
        return 0;
    }
    while (1) {
        e = FindNextEntityByStringField(e, 0x90, name);
        if (!e) break;
        candidates[count++] = e;
        if (count == 8) break;
    }
    if (!count) {
        g_pEngineHost->PrintFormatted(5, "G_PickTarget: target %s not found\n", name);
        return 0;
    }
    return candidates[rand() % count];
}

CEntity* __cdecl BuildTargetNameEntityChain(char* name) {
    CEntity *e = 0, *last = 0, *first = 0;
    if (!name) {
        g_pEngineHost->PrintFormatted(5, "G_PickAllTarget called with NULL targetname\n");
        return 0;
    }
    while (1) {
        e = FindNextEntityByStringField(e, 0x90, name);
        if (!e) break;
        if (!first) {
            first = e;
            last = e;
            last->chain = 0;
        } else {
            last->chain = e;
            last = e;
            last->chain = 0;
        }
    }
    return first;
}

void __cdecl TriggerTargetEntitiesUse(CEntity* source, CEntity* activator) {
    if (!source->targetName) return;
    CEntity* e = 0;
    while ((e = FindNextEntityByStringField(e, 0x90, source->targetName)) != 0) {
        if (e == source)
            g_pEngineHost->PrintFormatted(5, "WARNING: Object used itself.\n");
        else
            e->OnUse(source, activator);
        if (source->removedOrInvalid) {
            g_pEngineHost->PrintFormatted(5, "Object was removed while using targets\n");
            return;
        }
    }
}

void __cdecl TriggerEntityAreaTouches(CEntity* e) {
    CEntity* triggers[1024];
    int count = g_sServerCollisionWorld.ServerWorldQueryAreaObjects(e->absMin, e->absMax, triggers, 1024, 2);
    for (int i = 0; i < count; ++i) {
        CEntity* t = triggers[i];
        if (t->removedOrInvalid) continue;
        if ((e->spawnFlags & 0x20000) && (e->movementType == 7 || e->movementType == 12) &&
            e->target && t->targetName && !_stricmp(e->target, t->targetName)) continue;
        t->OnTouch(e, 0, 0);
    }
}

Vector3 g_upAngles = {0, -1, 0}, g_upDirection = {0, 0, 1};
Vector3 g_downAngles = {0, -2, 0}, g_downDirection = {0, 0, -1};

static inline bool SameAngles(float* a, float* b) {
    return !(fabs(a[0] - b[0]) > 0.031 || fabs(a[1] - b[1]) > 0.031 ||
             fabs(a[2] - b[2]) > 0.031);
}

void __cdecl FastAnglesToForwardVector(float* angles, float* out) {
    if (SameAngles(angles, g_upAngles)) {
        out[0] = g_upDirection[0];
        out[1] = g_upDirection[1];
        out[2] = g_upDirection[2];
    } else if (SameAngles(angles, g_downAngles)) {
        out[0] = g_downDirection[0];
        out[1] = g_downDirection[1];
        out[2] = g_downDirection[2];
    } else {
        AnglesToForwardRightUpVectors(angles, out, 0, 0);
    }
    angles[0] = angles[1] = angles[2] = 0;
}

char* __cdecl FormatVector3IntToRingBuffer(float* p) {
    static int cursor;
    static char strings[8][32];
    char* out = strings[cursor];
    cursor = (cursor + 1) & 7;
    sprintf(out, "(%i %i %i)", (int)p[0], (int)p[1], (int)p[2]);
    return out;
}

float* __cdecl PushDebugVector3ToRingBuffer(float x, float y, float z) {
    static int cursor;
    static Vector3 vectors[8];
    float* out = vectors[cursor];
    cursor = (cursor + 1) & 7;
    out[0] = x;
    out[1] = y;
    out[2] = z;
    return out;
}

void __cdecl VectorToEulerAngles(float* dir, float* out) {
    float yaw, pitch;
    if (dir[1] == 0 && dir[0] == 0) {
        yaw = 0;
        if (dir[2] > 0) pitch = 90;
        else pitch = 270;
    } else {
        yaw = (int)(atan2(dir[1], dir[0]) * (180.0 / 3.14159265358979323846));
        if (yaw < 0) yaw += 360;
        float forward = (float)sqrt(dir[0] * dir[0] + dir[1] * dir[1]);
        pitch = (int)(atan2(dir[2], forward) * (180.0 / 3.14159265358979323846));
        if (pitch < 0) pitch += 360;
    }
    out[0] = -pitch;
    out[1] = yaw;
    out[2] = 0;
}

void __cdecl ServerSetAndBroadcastIndexedString(int index, char* value) {
    g_apszServer_lightstyle_strings[index] = value;
    if (g_serverState != 2) return;
    CClient* client = g_pServer_clients;
    for (int i = 0; i < g_nServer_max_clients; ++i, ++client) {
        if (!client->state || !client->active) continue;
        ShineSizeBuffer* msg = &client->connection->channel.queuedReliable;
        g_networkMessages.NetworkMessageWriteByte(msg, 7);
        g_networkMessages.NetworkMessageWriteByte(msg, index);
        g_networkMessages.NetworkMessageWriteString(msg, value);
    }
}

void __cdecl AdvanceActiveMonsterThinkCursor() {
    int start;
    if (!g_activeMonsterThinkTarget) start = 1;
    else start = g_activeMonsterThinkTarget->number;
    int i = start;
    CEntity** entities = g_ppServer_entities;
    while (1) {
        if (++i >= g_nServer_max_clients) i = 1;
        CEntity* e = entities[i];
        if (e && !e->removedOrInvalid && e->health > 0 && !(e->flags & 0x80)) {
            g_activeMonsterThinkTarget = e;
            return;
        }
        if (i == start) {
            g_activeMonsterThinkTarget = 0;
            return;
        }
    }
}
}
