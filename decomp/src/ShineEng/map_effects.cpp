#include "entity_client.h"
#include "class_metadata.h"
#include "server_services.h"

struct CServer;
extern CServer g_server;
extern float g_vectorOrigin[3];
void AnglesToForwardRightUpVectors(const float*, float*, float*, float*);

extern "C" {
extern NetworkCvar g_cvar_sv_gravity, g_cvar_sv_ambient_volume;
extern double g_dEngine_frame_delta_sec;
extern float g_flServer_game_time;
void __cdecl ServerSetAndBroadcastIndexedString(int, char*);
CEntity* __cdecl BuildTargetNameEntityChain(char*);
void __cdecl ServerQueueClientFormattedMessage14(CServer*, CClient*, char*, ...);
__declspec(dllimport) int __cdecl _stricmp(const char*, const char*);
__declspec(dllimport) int __cdecl rand();
double __cdecl sqrt(double);
double __cdecl fabs(double);
}
#pragma intrinsic(sqrt, fabs)

static ShineTypedFieldDescriptor lightFields[] = {
    {"light", 0, 41}, {"blur", 0, 41}, {"radius", 0, 41},
    {"coneangle", 0, 41}, {"_cone", 0, 41}, {"ambient", 0, 41},
    {"type", 0, 41}, {"length", 0, 41}, {"lightstylename", 0x468, 3},
    {0, 0, 41}
};
static ShineTypedFieldDescriptor lightSaveFields[] = {
    {"lightstylename", 0x468, 3}, {0, 0, 41}
};
static ShineTypedFieldDescriptor speakerFields[] = {
    {"volume", 0x47c, 2}, {"attenuation", 0x480, 2},
    {"noise", 0x484, 3}, {"noise0", 0x484, 3}, {"noise1", 0x488, 3},
    {"noise2", 0x48c, 3}, {"noise3", 0x490, 3}, {"noise4", 0x494, 3},
    {"noise5", 0x498, 3}, {"noise6", 0x49c, 3}, {"noise7", 0x4a0, 3},
    {"sound", 0x484, 3}, {"randomwait", 0x478, 3}, {0, 0, 41}
};
static ShineTypedFieldDescriptor gravityFields[] = {
    {"gravity", 0x7a8, 2}, {"run", 0x7a4, 0}, {0, 0, 41}
};
static ShineTypedFieldDescriptor voiceFields[] = {
    {"voice", 0x468, 3}, {0, 0, 41}
};
extern "C" {
extern ShineTypedFieldDescriptor serviceFields[], triggerFields[], moverFields[];
}

#define MAP_HIERARCHY(T, M) \
    ShineClassHierarchyNode* T::GetNode() { return &M##Metadata::node; } \
    void T::PrintHierarchy(_iobuf* file) { M##Metadata::node.PrintTree(file, g_szEmptyString); }

#define SAVE_FIELDS(T, Base, fields) \
    void T::WriteFields(void* file) { \
        Base::WriteFields(file); \
        WriteFieldTable((_iobuf*)file, fields, 0); \
    } \
    int T::ReadFields(char* key, char* value) { \
        if (!FindCaseInsensitiveEntry(key, value, fields, 0)) return 0; \
        return Base::ReadFields(key, value); \
    } \
    void T::ResolveSavedFields() { \
        ServerObjectResolveSavedObjectIdFields(fields); \
        Base::ResolveSavedFields(); \
    }

MAP_HIERARCHY(CSLightObject, CS_Light_Object)
MAP_HIERARCHY(CSSoundEmitter, CS_Target_Speaker_Object)
MAP_HIERARCHY(CSTriggerGravityObject, CS_Trigger_Gravity_Object)
MAP_HIERARCHY(CSViewVoiceObject, CS_ViewVoice_Object)
SAVE_FIELDS(CSLightObject, CEntity, lightSaveFields)
SAVE_FIELDS(CSTriggerGravityObject, CSMovedGeomModelObject, gravityFields)
SAVE_FIELDS(CSViewVoiceObject, CEntity, voiceFields)
#undef SAVE_FIELDS
#undef MAP_HIERARCHY

CSLightObject::CSLightObject() { lightStyleName = 0; }
CSLightObject::~CSLightObject() {}

int CSLightObject::ParseKeyValue(char* key, char* value) {
    if (!key || !value || !FindCaseInsensitiveEntry(key, value, lightFields, 0)) return 0;
    return CEntity::ParseKeyValue(key, value);
}

void CSLightObject::PrintFieldDescriptors(_iobuf* file) {
    if (!file) return;
    PrintTypedFieldDescriptors(file, lightFields);
    CEntity::PrintFieldDescriptors(file);
}

void CSLightObject::OnSpawn() {
    if (!lightStyle && !target && !lightStyleName && !model) {
        removedOrInvalid = 1;
        return;
    }
    if (model) {
        ServerObjectSetModelByName(model);
        solidType = 4;
        LinkToWorld();
        movementType = 0;
    }
    if (lightStyle >= 32) {
        if (spawnFlags & 1) ServerSetAndBroadcastIndexedString(lightStyle, "|0|");
        else ServerSetAndBroadcastIndexedString(lightStyle, "|1|");
    }
}

void CSLightObject::OnUse(CEntity*, CEntity*) {
    if (lightStyle < 32) return;
    if (spawnFlags & 1) {
        ServerSetAndBroadcastIndexedString(lightStyle, "|1|");
        spawnFlags &= ~1;
    } else {
        ServerSetAndBroadcastIndexedString(lightStyle, "|0|");
        spawnFlags |= 1;
    }
}

void CSLightObject::ResolveTarget() {
    if (!lightStyle && lightStyleName) {
        for (CEntity* e = BuildTargetNameEntityChain(lightStyleName); e; e = e->chain) {
            if (e->GetNode() == &CS_LightStyle_ObjectMetadata::node) {
                lightStyle = e->lightStyle;
                return;
            }
        }
        removedOrInvalid = 1;
    }
}

CSSoundEmitter::CSSoundEmitter() {
    volume = 0;
    attenuation = 0;
    for (int i = 0; i < 8; ++i) soundNames[i] = 0;
    loopActive = 0;
    randomWait = 0;
    soundCount = 0;
    lastSelected = 0;
}
CSSoundEmitter::~CSSoundEmitter() {}
int CSSoundEmitter::GetClassSize() { return sizeof(*this); }

int CSSoundEmitter::ParseKeyValue(char* key, char* value) {
    if (!key || !value || !FindCaseInsensitiveEntry(key, value, speakerFields, 0) ||
        !FindCaseInsensitiveEntry(key, value, serviceFields, 0)) return 0;
    return CEntity::ParseKeyValue(key, value);
}

void CSSoundEmitter::PrintFieldDescriptors(_iobuf* file) {
    if (!file) return;
    PrintTypedFieldDescriptors(file, speakerFields);
    PrintTypedFieldDescriptors(file, serviceFields);
    CEntity::PrintFieldDescriptors(file);
}

#define RANDOM_FRACTION() ((rand() & 32767) * (1.0f / 32767.0f))

void CSSoundEmitter::OnUse(CEntity*, CEntity*) {
    if (spawnFlags & 3) {
        if (loopActive) {
            loopSound = 0;
            lightStyle = 0;
            loopActive = 0;
        } else {
            loopSound = g_serverServices.ServerFindOrPrecacheSoundIndex(soundNames[0]);
            lightStyle = (unsigned char)(g_cvar_sv_ambient_volume.numericValue * volume);
            loopActive = 1;
        }
    } else {
        int flags;
        if ((int)spawnFlags & 4)
            flags = 18;
        else
            flags = 2;
        char* sample = SelectWeightedSound();
        ServerCreatePositionalSoundEvent(flags, sample, origin, g_cvar_sv_ambient_volume.numericValue * volume);
    }
}

void CSSoundEmitter::OnSpawn() {
    // The base damage slot holds the delay for target_speaker.
    if (damage == 0) damage = 10;
    int i;
    for (i = 0; i < 8 && soundNames[i]; ++i) soundCount = i + 1;
    if (!soundCount) return;
    if (volume == 0) volume = 1;
    if (volume < 0) volume = 1;
    if (volume > 1.0) volume /= 256.0;
    volume *= 255;
    if (attenuation == 0) attenuation = 1;
    else if (attenuation == -1) attenuation = 0;
    for (i = 0; i < soundCount; ++i) g_serverServices.ServerPrecacheSound(soundNames[i]);
    if (spawnFlags & 1) {
        loopSound = g_serverServices.ServerFindOrPrecacheSoundIndex(soundNames[0]);
        lightStyle = (unsigned char)(g_cvar_sv_ambient_volume.numericValue * volume);
    }
    serverFlags = 0x40;
    LinkToWorld();
    if (!(spawnFlags & 3))
        nextThinkTime = g_flServer_game_time + (RANDOM_FRACTION() * damage + RANDOM_FRACTION() * randomWait);
}

void CSSoundEmitter::OnThink() {
    int flags;
    if ((int)spawnFlags & 4)
        flags = 18;
    else
        flags = 2;
    char* sample = SelectWeightedSound();
    ServerCreatePositionalSoundEvent(flags, sample, origin, g_cvar_sv_ambient_volume.numericValue * volume);
    if (!loopActive)
        nextThinkTime = g_flServer_game_time + (damage + RANDOM_FRACTION() * randomWait);
}

char* CSSoundEmitter::SelectWeightedSound() {
    float cumulative[8], total = 0;
    int selected = 0, i;
    for (i = 0; i < soundCount; ++i) {
        if (i == lastSelected) total += 0.25;
        else total += 1;
        cumulative[i] = total;
    }
    total *= RANDOM_FRACTION();
    // The original keeps the last index below the draw.
    for (i = 0; i < soundCount; ++i) {
        if (cumulative[i] >= total) break;
        selected = i;
    }
    lastSelected = selected;
    return soundNames[selected];
}
#undef RANDOM_FRACTION

CSTriggerGravityObject::CSTriggerGravityObject() {
    gravity = 0;
    enabled = 1;
}
CSTriggerGravityObject::~CSTriggerGravityObject() {}

int CSTriggerGravityObject::ParseKeyValue(char* key, char* value) {
    if (!key || !value || !FindCaseInsensitiveEntry(key, value, gravityFields, 0) ||
        !FindCaseInsensitiveEntry(key, value, triggerFields, 0) ||
        !FindCaseInsensitiveEntry(key, value, moverFields, 0)) return 0;
    return CEntity::ParseKeyValue(key, value);
}

void CSTriggerGravityObject::PrintFieldDescriptors(_iobuf* file) {
    if (!file) return;
    PrintTypedFieldDescriptors(file, gravityFields);
    PrintTypedFieldDescriptors(file, triggerFields);
    PrintTypedFieldDescriptors(file, moverFields);
    CEntity::PrintFieldDescriptors(file);
}

void CSTriggerGravityObject::OnSpawn() {
    solidType = 1;
    movementType = 0;
    serverFlags |= 1;
    ServerObjectSetModelByName(model);
    if (gravity == 0) gravity = 400;
    LinkToWorld();
}

void CSTriggerGravityObject::OnTouch(CEntity* other, ShineCollisionPlane*, ShineCollisionSurface*) {
    if (!enabled) return;
    unsigned char m = other->movementType;
    if (m == 0 || m == 1 || m == 2 || m == 7 || m == 9 ||
        m == 11 || m == 12 || m == 13 || m == 14) return;
    other->velocity[2] += (g_cvar_sv_gravity.numericValue - gravity) * g_dEngine_frame_delta_sec;
    other->flags |= 0x2000000;
}

void CSTriggerGravityObject::OnUse(CEntity*, CEntity*) {
    if (enabled) {
        solidType = 0;
        enabled = 0;
    } else {
        solidType = 1;
        enabled = 1;
    }
    LinkToWorld();
}

CSViewVoiceObject::CSViewVoiceObject() {
    mins[0] = mins[1] = mins[2] = -64;
    maxs[0] = maxs[1] = maxs[2] = 64;
    solidType = 1;
    voice = 0;
}
CSViewVoiceObject::~CSViewVoiceObject() {}

int CSViewVoiceObject::ParseKeyValue(char* key, char* value) {
    if (!key || !value || !FindCaseInsensitiveEntry(key, value, voiceFields, 0)) return 0;
    return CEntity::ParseKeyValue(key, value);
}

void CSViewVoiceObject::PrintFieldDescriptors(_iobuf* file) {
    if (!file) return;
    PrintTypedFieldDescriptors(file, voiceFields);
    CEntity::PrintFieldDescriptors(file);
}

static inline float Dot(const float* a, const float* b) {
    return a[0]*b[0] + a[1]*b[1] + a[2]*b[2];
}

void CSViewVoiceObject::OnTouch(CEntity* player, ShineCollisionPlane*, ShineCollisionSurface*) {
    if (!player->client || !player->playerState || g_flServer_game_time < style ||
        _stricmp(player->className, "player")) return;
    float delta[3], forward[3];
    delta[0] = player->origin[0] - origin[0];
    delta[1] = player->origin[1] - origin[1];
    delta[2] = player->origin[2] - origin[2];
    delta[2] += 55.0;
    if (Dot(delta, delta) < 1000 && fabs(delta[2]) < 16.0) delta[2] = 0;
    float length = (float)sqrt(Dot(delta, delta));
    if (length) {
        float scale = 1.0f / length;
        delta[0] *= scale;
        delta[1] *= scale;
        delta[2] *= scale;
    }
    AnglesToForwardRightUpVectors(player->playerState->viewAngles, forward, 0, 0);
    if (Dot(forward, delta) >= -0.82) return;
    float* direction = angles;
    if (fabs(direction[0] - g_vectorOrigin[0]) > 0.031 ||
        fabs(direction[1] - g_vectorOrigin[1]) > 0.031 ||
        fabs(direction[2] - g_vectorOrigin[2]) > 0.031) {
        AnglesToForwardRightUpVectors(angles, forward, 0, 0);
        if (Dot(forward, delta) < 0.2) return;
    }
    if (message) ServerQueueClientFormattedMessage14(&g_server, player->client, message);
    if (voice) ServerCreatePositionalSoundEvent(2, voice, player->origin, 1);
    if (damage > 0) style = g_flServer_game_time + damage;
    else removedOrInvalid = 1;
}

void CSViewVoiceObject::OnSpawn() {
    if (voice) g_serverServices.ServerPrecacheSound(voice);
    LinkToWorld();
}
